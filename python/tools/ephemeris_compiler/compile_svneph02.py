"""Compile NASA JPL DE440s + Small-Body SPK kernels into compact SVNEPH02 Chebyshev binary.

Usage:
    uv run python -m ephemeris_compiler.compile_svneph02

Produces:
    - specs/ephemeris/svneph02_1900_2100.bin (< 1.5 MB, < 0.5 arcsec error across 19 bodies)
    - specs/ephemeris/svneph02_reference_vectors.json (Skyfield/JPL offline verification suite)
"""

from __future__ import annotations

import base64
import datetime as dt
import hashlib
import json
import math
import pathlib
import struct
import time
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any

import numpy as np
from jplephem.spk import SPK
from skyfield.api import Loader
from skyfield.framelib import ecliptic_frame
from skyfield.nutationlib import iau2000b_radians

from ephemeris_compiler.compile_ephemeris import ensure_de440s, repo_root
from ephemeris_compiler.verify_jpl_sweep import delta_t_seconds

MAGIC_V2 = b"SVNEPH02"
HEADER_V2_STRUCT = struct.Struct("<8sHHIdd")  # 32 bytes
DIR_ENTRY_V2_STRUCT = struct.Struct("<HHIIIIIdd")  # 40 bytes

JD_START = 2415019.5  # 1899-12-31 00:00:00 TT
JD_END = 2488435.5  # 2101-01-02 00:00:00 TT (73,416 days)
TOTAL_DAYS = JD_END - JD_START
MAX_BINARY_BYTES = 1_500_000

AU_KM = 149_597_870.7
C_AU_DAY = 173.14463267424034
EMRAT = 81.3005682214972154
# GM_earth + GM_moon from DE440 (398600.435507 + 4902.800118 km^3/s^2) in AU^3/day^2
MU_EARTH_MOON = (398600.435507 + 4902.800118) * (86400.0**2) / (AU_KM**3)
ARCSEC_PER_RAD = 206264.80624709636
RAD_PER_ARCSEC = math.pi / (180.0 * 3600.0)
DEG2RAD = math.pi / 180.0
RAD2DEG = 180.0 / math.pi

HORIZONS_API_URL = "https://ssd.jpl.nasa.gov/api/horizons.api"

BODY_NAMES = [
    "emb",       # 0: Earth-Moon Barycenter SSB
    "moon_geo",  # 1: Geocentric Moon (Moon - Earth)
    "sun",       # 2: Sun SSB
    "mercury",   # 3: Mercury SSB
    "venus",     # 4: Venus SSB
    "mars",      # 5: Mars Barycenter SSB
    "jupiter",   # 6: Jupiter Barycenter SSB
    "saturn",    # 7: Saturn Barycenter SSB
    "uranus",    # 8: Uranus Barycenter SSB
    "neptune",   # 9: Neptune Barycenter SSB
    "pluto",     # 10: Pluto Barycenter SSB
    "chiron",    # 11: 2060 Chiron SSB
    "ceres",     # 12: 1 Ceres SSB
    "pallas",    # 13: 2 Pallas SSB
    "juno",      # 14: 3 Juno SSB
    "vesta",     # 15: 4 Vesta SSB
]

SMALL_BODIES = {
    "chiron": "DES=2002060;",
    "ceres": "DES=2000001;",
    "pallas": "DES=2000002;",
    "juno": "DES=2000003;",
    "vesta": "DES=2000004;",
}


@dataclass(frozen=True)
class BodyTuning:
    code: int
    name: str
    span_days: float
    degree: int
    target_arcsec: float
    r_min_au: float | None = None
    vel_weight: bool = False


TUNINGS: list[BodyTuning] = [
    BodyTuning(0, "emb", 64.0, 9, 0.08, 0.98),
    BodyTuning(1, "moon_geo", 18.0, 21, 0.025, 0.00238, vel_weight=True),
    BodyTuning(2, "sun", 256.0, 7, 0.08, 0.98),
    BodyTuning(3, "mercury", 40.0, 16, 0.09, 0.50),
    BodyTuning(4, "venus", 64.0, 11, 0.08, 0.25),
    BodyTuning(5, "mars", 96.0, 10, 0.09, 0.37),
    BodyTuning(6, "jupiter", 365.0, 9, 0.09),
    BodyTuning(7, "saturn", 512.0, 8, 0.09),
    BodyTuning(8, "uranus", 1024.0, 8, 0.09),
    BodyTuning(9, "neptune", 1024.0, 7, 0.09),
    BodyTuning(10, "pluto", 1024.0, 7, 0.09),
    BodyTuning(11, "chiron", 512.0, 8, 0.12, 7.4),
    BodyTuning(12, "ceres", 256.0, 9, 0.12, 1.5),
    BodyTuning(13, "pallas", 240.0, 10, 0.12, 1.1),
    BodyTuning(14, "juno", 240.0, 10, 0.12, 1.0),
    BodyTuning(15, "vesta", 240.0, 10, 0.12, 1.1),
]


def ensure_small_body_spk(cache_dir: pathlib.Path, name: str, des_cmd: str) -> pathlib.Path:
    cache_dir.mkdir(parents=True, exist_ok=True)
    bsp_path = cache_dir / f"{name}.bsp"
    if bsp_path.exists() and bsp_path.stat().st_size > 50_000:
        with SPK.open(str(bsp_path)) as existing:
            max_end = max(s.end_jd for s in existing.segments)
            min_start = min(s.start_jd for s in existing.segments)
        if min_start <= JD_START and max_end >= 2488800.0:
            return bsp_path

    params = urllib.parse.urlencode(
        {
            "format": "json",
            "COMMAND": f"'{des_cmd}'",
            "OBJ_DATA": "'NO'",
            "MAKE_EPHEM": "'YES'",
            "EPHEM_TYPE": "'SPK'",
            "START_TIME": "'1899-12-01'",
            "STOP_TIME": "'2102-06-01'",
        }
    )
    url = f"{HORIZONS_API_URL}?{params}"
    last_err: Exception | None = None
    for attempt in range(3):
        try:
            print(f"Downloading JPL Horizons SPK for {name} ({des_cmd})...")
            req = urllib.request.Request(url, headers={"User-Agent": "SovanaEphemerisCompiler/0.2"})
            with urllib.request.urlopen(req, timeout=90) as resp:
                payload = json.loads(resp.read().decode("utf-8"))
            spk_b64 = payload.get("spk")
            if not spk_b64:
                raise RuntimeError(
                    f"Horizons API omitted SPK for {name}: {payload.get('error') or payload.get('result', '')[:200]}"
                )
            raw = base64.b64decode(spk_b64)
            tmp_path = cache_dir / f"{name}.bsp.tmp"
            tmp_path.write_bytes(raw)
            tmp_path.replace(bsp_path)
            print(f"Saved {bsp_path} ({len(raw):,} bytes)")
            return bsp_path
        except Exception as exc:  # noqa: BLE001
            last_err = exc
            time.sleep(1.5 * (attempt + 1))
    raise RuntimeError(f"Failed to download Horizons SPK for {name}: {last_err}")


T0_J2000 = 2451545.0
S_PER_DAY = 86400.0


def _eval_spk21_segment(
    seg: Any,
    jds: np.ndarray,
    with_velocity: bool,
) -> tuple[np.ndarray, np.ndarray | None]:
    """Evaluate a NASA NAIF SPK Data Type 21 segment (Extended Modified Difference Arrays)."""
    raw = seg.daf.read_array(seg.start_i, seg.end_i)
    maxdim = int(round(raw[-2]))
    nrec = int(round(raw[-1]))
    rec_size = 4 * maxdim + 11
    epochs = raw[nrec * rec_size : nrec * rec_size + nrec]

    n = jds.size
    pos_out = np.empty((3, n), dtype=np.float64)
    vel_out = np.empty((3, n), dtype=np.float64) if with_velocity else None

    for idx_pt, jd_val in enumerate(jds.tolist()):
        et = (jd_val - T0_J2000) * S_PER_DAY
        rec_idx = int(np.searchsorted(epochs, et, side="left"))
        if rec_idx >= nrec:
            rec_idx = nrec - 1
        rec = raw[rec_idx * rec_size : (rec_idx + 1) * rec_size]

        tl = rec[0]
        g = rec[1 : 1 + maxdim]
        refpos = rec[1 + maxdim : 7 + maxdim : 2]
        refvel = rec[2 + maxdim : 7 + maxdim : 2]
        dt_arr = rec[7 + maxdim : 7 + 4 * maxdim].reshape(3, maxdim)
        kqmax1 = int(round(rec[7 + 4 * maxdim]))
        kq = (
            int(round(rec[8 + 4 * maxdim])),
            int(round(rec[9 + 4 * maxdim])),
            int(round(rec[10 + 4 * maxdim])),
        )

        delta = et - tl
        tp = delta
        ks = kqmax1 - 1

        fc = [0.0] * (maxdim + 2)
        wc = [0.0] * (maxdim + 2)
        fc[1] = 1.0
        for j in range(1, ks + 1):
            fc[j + 1] = tp / g[j - 1]
            wc[j] = delta / g[j - 1]
            tp = delta + g[j - 1]

        w = [0.0] * (maxdim + 4)
        for j in range(1, kqmax1 + 1):
            w[j] = 1.0 / float(j)

        jx = 0
        ks1 = ks - 1
        while ks >= 2:
            jx += 1
            for j in range(1, jx + 1):
                w[j + ks] = fc[j + 1] * w[j + ks1] - wc[j] * w[j + ks]
            ks = ks1
            ks1 -= 1

        for axis in range(3):
            kqq = kq[axis]
            s = 0.0
            for j in range(kqq, 0, -1):
                s = dt_arr[axis, j - 1] * w[j + ks] + s
            pos_out[axis, idx_pt] = (refpos[axis] + delta * (refvel[axis] + delta * s)) / AU_KM

        if with_velocity and vel_out is not None:
            for j in range(1, jx + 1):
                w[j + ks] = fc[j + 1] * w[j + ks1] - wc[j] * w[j + ks]
            ks -= 1
            for axis in range(3):
                kqq = kq[axis]
                s = 0.0
                for j in range(kqq, 0, -1):
                    s = dt_arr[axis, j - 1] * w[j + ks] + s
                vel_out[axis, idx_pt] = ((refvel[axis] + delta * s) * S_PER_DAY) / AU_KM

    return pos_out, vel_out


def eval_spk_multiseg(
    spk: SPK,
    jds: np.ndarray,
    with_velocity: bool = False,
) -> np.ndarray | tuple[np.ndarray, np.ndarray]:
    """Evaluate position (and optional velocity) in AU (and AU/day) across multiple contiguous SPK segments."""
    jds_arr = np.atleast_1d(np.asarray(jds, dtype=np.float64))
    segs = sorted(spk.segments, key=lambda s: s.start_jd)
    n = jds_arr.size
    pos = np.empty((3, n), dtype=np.float64)
    vel = np.empty((3, n), dtype=np.float64) if with_velocity else None

    min_jd = segs[0].start_jd
    max_jd = segs[-1].end_jd
    if float(np.min(jds_arr)) < min_jd - 1e-6 or float(np.max(jds_arr)) > max_jd + 1e-6:
        raise RuntimeError(
            f"Timestamps [{np.min(jds_arr)}, {np.max(jds_arr)}] exceed SPK coverage [{min_jd}, {max_jd}]"
        )
    jds_clamped = np.clip(jds_arr, min_jd, max_jd)

    assigned = np.zeros(n, dtype=bool)
    for seg in segs:
        mask = (~assigned) & (jds_clamped >= seg.start_jd - 1e-9) & (jds_clamped <= seg.end_jd + 1e-9)
        if not np.any(mask):
            continue
        sub = jds_clamped[mask]
        if seg.data_type == 21:
            p_au, v_au = _eval_spk21_segment(seg, sub, with_velocity)
            pos[:, mask] = p_au
            if with_velocity and vel is not None and v_au is not None:
                vel[:, mask] = v_au
        elif with_velocity and vel is not None:
            p_km, v_km = seg.compute_and_differentiate(sub)
            pos[:, mask] = p_km / AU_KM
            vel[:, mask] = v_km / AU_KM
        else:
            p_km = seg.compute(sub)
            pos[:, mask] = p_km / AU_KM
        assigned |= mask

    if not np.all(assigned):
        raise RuntimeError(f"Unassigned timestamps in multi-segment SPK evaluation: {jds_arr[~assigned][:5]}")

    if with_velocity and vel is not None:
        return pos, vel
    return pos


def eval_raw_body_ssb(
    name: str,
    jds: np.ndarray,
    de440s: SPK,
    small_spks: dict[str, SPK],
    with_velocity: bool = False,
) -> np.ndarray | tuple[np.ndarray, np.ndarray]:
    jds_arr = np.atleast_1d(np.asarray(jds, dtype=np.float64))

    def _compute(c: int, t: int) -> Any:
        if with_velocity:
            p, v = de440s[c, t].compute_and_differentiate(jds_arr)
            return p / AU_KM, v / AU_KM
        return de440s[c, t].compute(jds_arr) / AU_KM

    if name == "emb":
        return _compute(0, 3)
    if name == "moon_geo":
        if with_velocity:
            p1, v1 = _compute(3, 301)
            p0, v0 = _compute(3, 399)
            return p1 - p0, v1 - v0
        return _compute(3, 301) - _compute(3, 399)
    if name == "sun":
        return _compute(0, 10)
    if name == "mercury":
        if with_velocity:
            p1, v1 = _compute(0, 1)
            p2, v2 = _compute(1, 199)
            return p1 + p2, v1 + v2
        return _compute(0, 1) + _compute(1, 199)
    if name == "venus":
        if with_velocity:
            p1, v1 = _compute(0, 2)
            p2, v2 = _compute(2, 299)
            return p1 + p2, v1 + v2
        return _compute(0, 2) + _compute(2, 299)
    de_map = {"mars": 4, "jupiter": 5, "saturn": 6, "uranus": 7, "neptune": 8, "pluto": 9}
    if name in de_map:
        return _compute(0, de_map[name])
    if name in small_spks:
        if with_velocity:
            p_helio, v_helio = eval_spk_multiseg(small_spks[name], jds_arr, with_velocity=True)
            p_sun, v_sun = _compute(0, 10)
            return p_helio + p_sun, v_helio + v_sun
        p_helio = eval_spk_multiseg(small_spks[name], jds_arr, with_velocity=False)
        p_sun = _compute(0, 10)
        return p_helio + p_sun
    raise KeyError(f"Unknown body name: {name}")


def quantize_body(
    tuning: BodyTuning,
    de440s: SPK,
    small_spks: dict[str, SPK],
) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Fit Chebyshev polynomials over 1900..2100 and quantize to uniform signed ints."""
    deg = tuning.degree
    span = tuning.span_days
    n_gran = int(math.ceil(TOTAL_DAYS / span))

    k = np.arange(deg + 1)
    theta = np.pi * (2 * k + 1) / (2 * (deg + 1))
    nodes = np.cos(theta)
    t_fit = np.cos(np.outer(k, theta))

    g_idx = np.arange(n_gran)
    tm = JD_START + (g_idx + 0.5) * span
    th = 0.5 * span
    jds_fit = (tm[:, None] + th * nodes[None, :]).ravel()

    pts_raw = eval_raw_body_ssb(tuning.name, jds_fit, de440s, small_spks, with_velocity=False)
    assert isinstance(pts_raw, np.ndarray)
    # Transpose to (n_gran, 3, deg+1)
    pts = pts_raw.reshape(3, n_gran, deg + 1).transpose(1, 0, 2)
    coeffs = (2.0 / (deg + 1)) * np.einsum("gaj,nj->gan", pts, t_fit)
    coeffs[:, :, 0] *= 0.5

    if tuning.r_min_au is not None:
        r_min = tuning.r_min_au
    else:
        r_min = max(0.25, float(np.min(np.linalg.norm(pts, axis=1))) - 1.02)

    tol_base = r_min * (tuning.target_arcsec / ARCSEC_PER_RAD) / (deg + 1)
    max_abs = np.max(np.abs(coeffs), axis=(0, 1))

    widths = np.empty(deg + 1, dtype=np.uint8)
    scales = np.empty(deg + 1, dtype=np.float64)
    q_max_table = {1: 127, 2: 32767, 3: 8388607, 4: 2147483647}

    # Pack into (n_gran, stride) byte buffer
    chosen_q: list[tuple[int, np.ndarray]] = []
    stride_per_axis = 0
    for j in range(deg + 1):
        tol = tol_base / max(1.0, (j * j) / 2.0) if tuning.vel_weight else tol_base
        m = float(max_abs[j])
        if m == 0.0:
            w = 1
            sc = 1.0
            q_arr = np.zeros((n_gran, 3), dtype=np.int64)
        else:
            w = 4
            sc = m / q_max_table[4]
            for cand_w in (1, 2, 3, 4):
                qmax = q_max_table[cand_w]
                if m / qmax <= tol:
                    w = cand_w
                    sc = m / qmax
                    break
            qmax = q_max_table[w]
            q_arr = np.clip(np.rint(coeffs[:, :, j] / sc), -qmax, qmax).astype(np.int64)
        widths[j] = w
        scales[j] = sc
        chosen_q.append((w, q_arr))
        stride_per_axis += w

    stride = 3 * stride_per_axis
    packed = np.empty((n_gran, stride), dtype=np.uint8)
    for axis in range(3):
        col = axis * stride_per_axis
        for w, q_arr in chosen_q:
            vals = q_arr[:, axis]
            if w == 1:
                packed[:, col : col + 1] = vals.astype("<i1").view(np.uint8).reshape(n_gran, 1)
            elif w == 2:
                packed[:, col : col + 2] = vals.astype("<i2").view(np.uint8).reshape(n_gran, 2)
            elif w == 3:
                raw32 = vals.astype("<i4").view(np.uint8).reshape(n_gran, 4)
                packed[:, col : col + 3] = raw32[:, :3]
            else:
                packed[:, col : col + 4] = vals.astype("<i4").view(np.uint8).reshape(n_gran, 4)
            col += w

    # Reconstruct quantized coefficients for quick return diagnostics if needed
    coeffs_q = np.empty_like(coeffs)
    for j, (_, q_arr) in enumerate(chosen_q):
        coeffs_q[:, :, j] = q_arr.astype(np.float64) * scales[j]

    return widths, scales, packed, coeffs_q


def parse_svneph02(raw: bytes) -> dict[int, dict[str, Any]]:
    """Pure-Python decoder matching the Rust SVNEPH02 reader bit-for-bit."""
    if len(raw) < HEADER_V2_STRUCT.size + 32:
        raise ValueError("SVNEPH02 buffer too short")
    magic, version, body_count, _flags, jd_start, jd_end = HEADER_V2_STRUCT.unpack_from(raw, 0)
    if magic != MAGIC_V2 or version != 2:
        raise ValueError(f"Bad header: magic={magic!r}, version={version}")
    if hashlib.sha256(raw[:-32]).digest() != raw[-32:]:
        raise ValueError("SVNEPH02 SHA-256 trailer mismatch")

    entries: dict[int, dict[str, Any]] = {}
    dir_off = HEADER_V2_STRUCT.size
    for i in range(body_count):
        (
            body_code,
            degree,
            num_granules,
            granule_stride,
            widths_off,
            scales_off,
            data_off,
            b_jd_start,
            granule_days,
        ) = DIR_ENTRY_V2_STRUCT.unpack_from(raw, dir_off + i * DIR_ENTRY_V2_STRUCT.size)
        n_coeff = degree + 1
        widths = list(raw[widths_off : widths_off + n_coeff])
        scales = list(struct.unpack_from(f"<{n_coeff}d", raw, scales_off))
        entries[body_code] = {
            "body_code": body_code,
            "degree": degree,
            "num_granules": num_granules,
            "granule_stride": granule_stride,
            "widths": widths,
            "scales": scales,
            "data_off": data_off,
            "jd_start": b_jd_start,
            "jd_end": jd_end,
            "granule_days": granule_days,
            "raw": raw,
        }
    return entries


def _decode_signed_le(buf: bytes, offset: int, width: int) -> int:
    if width == 1:
        b = buf[offset]
        return b - 256 if b >= 128 else b
    if width == 2:
        return int.from_bytes(buf[offset : offset + 2], "little", signed=True)
    if width == 3:
        v = buf[offset] | (buf[offset + 1] << 8) | (buf[offset + 2] << 16)
        return v - 0x1000000 if (v & 0x800000) else v
    return int.from_bytes(buf[offset : offset + 4], "little", signed=True)


def eval_svneph02_raw(entries: dict[int, dict[str, Any]], body_code: int, jd_tt: float) -> tuple[np.ndarray, np.ndarray]:
    e = entries[body_code]
    g_days = e["granule_days"]
    n_gran = e["num_granules"]
    rel = jd_tt - e["jd_start"]
    g = int(math.floor(rel / g_days))
    if g < 0:
        g = 0
    elif g >= n_gran:
        g = n_gran - 1

    t0 = e["jd_start"] + g * g_days
    th = 0.5 * g_days
    tm = t0 + th
    u = (jd_tt - tm) / th

    deg = e["degree"]
    widths: list[int] = e["widths"]
    scales: list[float] = e["scales"]
    raw: bytes = e["raw"]
    base = e["data_off"] + g * e["granule_stride"]

    axis_stride = sum(widths)
    pos = np.empty(3, dtype=np.float64)
    vel = np.empty(3, dtype=np.float64)
    for axis in range(3):
        off = base + axis * axis_stride
        coeffs = []
        for j in range(deg + 1):
            w = widths[j]
            coeffs.append(_decode_signed_le(raw, off, w) * scales[j])
            off += w

        b1 = b2 = 0.0
        d1 = d2 = 0.0
        for j in range(deg, 0, -1):
            b0 = 2.0 * u * b1 - b2 + coeffs[j]
            d0 = 2.0 * b1 + 2.0 * u * d1 - d2
            b2, b1 = b1, b0
            d2, d1 = d1, d0
        pos[axis] = u * b1 - b2 + coeffs[0]
        vel[axis] = (b1 + u * d1 - d2) / th
    return pos, vel


def eval_svneph02_ssb(entries: dict[int, dict[str, Any]], body_code: int, jd_tt: float) -> tuple[np.ndarray, np.ndarray]:
    """Return SSB (pos AU, vel AU/day) for body_code or special code -1 = Earth SSB, -2 = Moon SSB."""
    inv_one_plus_em = 1.0 / (1.0 + EMRAT)
    if body_code == -1:  # Earth SSB = EMB - Moon_geo / (1 + EMRAT)
        p_emb, v_emb = eval_svneph02_raw(entries, 0, jd_tt)
        p_mg, v_mg = eval_svneph02_raw(entries, 1, jd_tt)
        return p_emb - p_mg * inv_one_plus_em, v_emb - v_mg * inv_one_plus_em
    if body_code == -2:  # Moon SSB = Earth_SSB + Moon_geo
        p_emb, v_emb = eval_svneph02_raw(entries, 0, jd_tt)
        p_mg, v_mg = eval_svneph02_raw(entries, 1, jd_tt)
        p_earth = p_emb - p_mg * inv_one_plus_em
        v_earth = v_emb - v_mg * inv_one_plus_em
        return p_earth + p_mg, v_earth + v_mg
    return eval_svneph02_raw(entries, body_code, jd_tt)


def _rot_x(a: float) -> np.ndarray:
    c, s = math.cos(a), math.sin(a)
    return np.array([[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]])


def _rot_z(a: float) -> np.ndarray:
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]])


def p03_bias_precession_matrix(t_centuries: float) -> tuple[np.ndarray, float]:
    T = t_centuries
    gamb = (-0.052928 + 10.556378 * T + 0.4932044 * T**2 - 0.00031238 * T**3 - 0.000002788 * T**4 + 0.0000000260 * T**5) * RAD_PER_ARCSEC
    phib = (84381.412819 - 46.811016 * T + 0.0511268 * T**2 + 0.00053289 * T**3 - 0.000000440 * T**4 - 0.0000000176 * T**5) * RAD_PER_ARCSEC
    psib = (-0.041775 + 5038.481484 * T + 1.5584175 * T**2 - 0.00018522 * T**3 - 0.000026452 * T**4 - 0.0000000148 * T**5) * RAD_PER_ARCSEC
    epsa = (84381.406 - 46.836769 * T - 0.0001831 * T**2 + 0.00200340 * T**3 - 0.000000576 * T**4 - 0.0000000434 * T**5) * RAD_PER_ARCSEC
    return _rot_x(-epsa) @ _rot_z(-psib) @ _rot_x(phib) @ _rot_z(gamb), epsa


def apparent_ecliptic_from_provider(
    ssb_fn: Any,
    target_key: Any,
    earth_key: Any,
    sun_key: Any,
    jd_tt: float,
    dpsi_rad: float,
    deps_rad: float,
    apply_deflection: bool = True,
) -> tuple[float, float, float, float, float]:
    """Compute apparent (lon_deg, lat_deg, dist_au, ra_deg, dec_deg) of date."""
    re, ve = ssb_fn(earth_key, jd_tt)
    rs, _ = ssb_fn(sun_key, jd_tt)
    tau = 0.0
    u = np.zeros(3)
    rb = np.zeros(3)
    for _ in range(3):
        rb, _ = ssb_fn(target_key, jd_tt - tau)
        u = rb - re
        tau = float(np.linalg.norm(u)) / C_AU_DAY

    dist_au = float(np.linalg.norm(u))
    u_hat = u / dist_au

    if apply_deflection:
        pe = re - rs
        rs_tau, _ = ssb_fn(sun_key, jd_tt - tau)
        qb = rb - rs_tau
        e_norm = float(np.linalg.norm(pe))
        q_norm = float(np.linalg.norm(qb))
        if e_norm > 1e-12 and q_norm > 1e-12:
            e_hat = pe / e_norm
            q_hat = qb / q_norm
            denom = 1.0 + float(np.dot(q_hat, e_hat))
            if denom > 1e-6:
                g1 = 1.97412574336e-8 / e_norm
                u_hat = u_hat + (g1 / denom) * (
                    float(np.dot(u_hat, q_hat)) * e_hat - float(np.dot(u_hat, e_hat)) * q_hat
                )
                u_hat = u_hat / float(np.linalg.norm(u_hat))

    v = ve / C_AU_DAY
    v2 = float(np.dot(v, v))
    beta_inv = math.sqrt(max(0.0, 1.0 - v2))
    udv = float(np.dot(u_hat, v))
    p_app = (beta_inv * u_hat + (1.0 + udv / (1.0 + beta_inv)) * v) / (1.0 + udv)
    p_app = p_app / float(np.linalg.norm(p_app))

    T = (jd_tt - 2451545.0) / 36525.0
    pb, epsa = p03_bias_precession_matrix(T)
    eps_true = epsa + deps_rad
    n_mat = _rot_x(-eps_true) @ _rot_z(-dpsi_rad) @ _rot_x(epsa)
    p_tod = n_mat @ pb @ p_app

    ra_deg = (math.degrees(math.atan2(p_tod[1], p_tod[0]))) % 360.0
    dec_deg = math.degrees(math.asin(max(-1.0, min(1.0, float(p_tod[2])))))

    p_ecl = _rot_x(eps_true) @ p_tod
    lon_deg = (math.degrees(math.atan2(p_ecl[1], p_ecl[0]))) % 360.0
    lat_deg = math.degrees(math.asin(max(-1.0, min(1.0, float(p_ecl[2])))))
    return lon_deg, lat_deg, dist_au, ra_deg, dec_deg


def moon_osculating_nodes_and_lilith(
    r_geo: np.ndarray,
    v_geo: np.ndarray,
    jd_tt: float,
    dpsi_rad: float,
    deps_rad: float,
) -> dict[str, tuple[float, float, float, float, float]]:
    """Compute Mean & True Lunar Nodes and Mean & True Lilith in True Ecliptic/Equatorial of Date."""
    T = (jd_tt - 2451545.0) / 36525.0
    pb, epsa = p03_bias_precession_matrix(T)
    eps_true = epsa + deps_rad

    # Mean North Node (Meeus Ch. 47) referred to Mean Equinox of Date, plus nutation dpsi for True Equinox of Date
    mean_node_mean = (
        125.0445479
        - 1934.1362891 * T
        + 0.0020754 * T**2
        + (T**3) / 467441.0
        - (T**4) / 60616000.0
    )
    mean_node_lon = (mean_node_mean + dpsi_rad * RAD2DEG) % 360.0

    # Mean Lunar Apogee / Mean Lilith (Meeus Ch. 47 Eq. 47.7 / Chapront ELP2000-82B perigee + 180)
    mean_perigee = (
        83.3532465
        + 4069.0137287 * T
        - 0.0103200 * T**2
        - (T**3) / 80053.0
        + (T**4) / 18999000.0
    )
    mean_lilith_lon = (mean_perigee + 180.0 + dpsi_rad * RAD2DEG) % 360.0

    # Osculating Moon elements rotated from ICRF to Mean Ecliptic of Date (Rx(epsa) * PB)
    m_mean_ecl = _rot_x(epsa) @ pb
    re = m_mean_ecl @ r_geo
    ve = m_mean_ecl @ v_geo
    h = np.cross(re, ve)
    true_node_mean = math.degrees(math.atan2(float(h[0]), -float(h[1])))
    true_node_lon = (true_node_mean + dpsi_rad * RAD2DEG) % 360.0

    e_vec = np.cross(ve, h) / MU_EARTH_MOON - re / float(np.linalg.norm(re))
    true_lilith_mean = math.degrees(math.atan2(-float(e_vec[1]), -float(e_vec[0])))
    true_lilith_lon = (true_lilith_mean + dpsi_rad * RAD2DEG) % 360.0

    def _ecl_lon_to_eq(lon_deg: float) -> tuple[float, float, float, float, float]:
        rad = lon_deg * DEG2RAD
        dec = math.degrees(math.asin(max(-1.0, min(1.0, math.sin(eps_true) * math.sin(rad)))))
        ra = math.degrees(math.atan2(math.cos(eps_true) * math.sin(rad), math.cos(rad))) % 360.0
        return lon_deg, 0.0, 0.00256955529, ra, dec

    return {
        "mean_north_node": _ecl_lon_to_eq(mean_node_lon),
        "true_north_node": _ecl_lon_to_eq(true_node_lon),
        "mean_lilith": _ecl_lon_to_eq(mean_lilith_lon),
        "true_lilith": _ecl_lon_to_eq(true_lilith_lon),
    }


def _iso_to_jd_ut(iso: str) -> float:
    parsed = dt.datetime.fromisoformat(iso.replace("Z", "+00:00")).astimezone(dt.timezone.utc)
    hour_frac = (parsed.hour + parsed.minute / 60.0 + (parsed.second + parsed.microsecond / 1e6) / 3600.0) / 24.0
    y, m = parsed.year, parsed.month
    d = parsed.day + hour_frac
    if m <= 2:
        y -= 1
        m += 12
    a = y // 100
    b = 2 - a + (a // 4)
    return int(365.25 * (y + 4716)) + int(30.6001 * (m + 1)) + d + b - 1524.5


def _wrap_diff_arcsec(a_deg: float, b_deg: float) -> float:
    return abs(((a_deg - b_deg + 180.0) % 360.0) - 180.0) * 3600.0


def verify_and_export_vectors(
    bin_bytes: bytes,
    out_vec_path: pathlib.Path,
    de440s: SPK,
    small_spks: dict[str, SPK],
    cache_dir: pathlib.Path,
) -> dict[str, Any]:
    entries = parse_svneph02(bin_bytes)

    load = Loader(str(cache_dir))
    ts = load.timescale()
    eph_sf = load("de440s.bsp")
    earth_sf = eph_sf["earth"]

    sf_body_map = {
        "sun": "sun",
        "moon": "moon",
        "mercury": "mercury",
        "venus": "venus",
        "mars": "mars barycenter",
        "jupiter": "jupiter barycenter",
        "saturn": "saturn barycenter",
        "uranus": "uranus barycenter",
        "neptune": "neptune barycenter",
        "pluto": "pluto barycenter",
    }
    sv_code_map = {
        "sun": 2,
        "moon": -2,
        "mercury": 3,
        "venus": 4,
        "mars": 5,
        "jupiter": 6,
        "saturn": 7,
        "uranus": 8,
        "neptune": 9,
        "pluto": 10,
        "chiron": 11,
        "ceres": 12,
        "pallas": 13,
        "juno": 14,
        "vesta": 15,
    }

    def _raw_ssb(key: Any, jd: float) -> tuple[np.ndarray, np.ndarray]:
        jarr = np.array([jd], dtype=np.float64)
        if key == "earth":
            p_emb, v_emb = eval_raw_body_ssb("emb", jarr, de440s, small_spks, with_velocity=True)
            p_mg, v_mg = eval_raw_body_ssb("moon_geo", jarr, de440s, small_spks, with_velocity=True)
            inv = 1.0 / (1.0 + EMRAT)
            return (p_emb[:, 0] - p_mg[:, 0] * inv, v_emb[:, 0] - v_mg[:, 0] * inv)
        p, v = eval_raw_body_ssb(key, jarr, de440s, small_spks, with_velocity=True)
        return p[:, 0], v[:, 0]

    # Diverse test dates (equinoxes, solstices, Mercury Rx/station, lunar OOB, historical/future boundaries)
    iso_dates = [
        "1900-01-02T00:00:00Z", "1905-06-21T12:34:56Z", "1911-03-21T06:00:00Z",
        "1918-11-11T11:00:00Z", "1924-07-15T18:22:10Z", "1930-02-18T00:00:00Z",
        "1936-09-23T05:15:00Z", "1942-12-22T11:40:00Z", "1948-05-09T03:00:00Z",
        "1954-02-19T04:31:18Z", "1959-01-02T12:37:37Z", "1960-06-14T16:00:00Z",
        "1965-10-04T09:12:00Z", "1968-01-29T18:00:00Z", "1972-08-12T21:45:00Z",
        "1975-04-30T04:30:00Z", "1979-03-01T14:20:00Z", "1984-10-22T01:05:00Z",
        "1989-11-09T17:53:00Z", "1994-05-20T07:10:00Z", "1999-08-11T11:03:00Z",
        "2000-01-01T12:00:00Z", "2000-03-20T07:35:00Z", "2003-08-27T09:51:00Z",
        "2007-12-21T00:00:00Z", "2012-06-05T22:09:00Z", "2016-05-09T14:57:00Z",
        "2020-03-20T03:49:00Z", "2020-12-21T18:20:00Z", "2024-04-01T22:14:00Z",
        "2024-04-12T00:00:00Z", "2024-04-25T12:54:00Z", "2024-09-18T02:34:00Z",
        "2025-03-08T12:00:00Z", "2025-03-22T04:00:00Z", "2026-07-04T15:00:00Z",
        "2030-02-02T17:00:00Z", "2035-06-21T08:00:00Z", "2040-09-08T12:00:00Z",
        "2048-01-15T19:30:00Z", "2055-11-28T06:45:00Z", "2062-04-07T10:15:00Z",
        "2068-12-21T04:00:00Z", "2075-08-03T13:25:00Z", "2082-05-19T20:10:00Z",
        "2090-07-27T01:55:00Z", "2095-03-10T23:00:00Z", "2100-12-30T23:59:59Z",
    ]
    # Add 24 extra uniform dates across 1900..2100 so total = 72
    for idx in range(24):
        day_offset = int((idx + 0.37) * (73380 / 24))
        d_utc = dt.datetime(1900, 1, 5, 3 + (idx * 7) % 19, (idx * 13) % 60, 0, tzinfo=dt.timezone.utc) + dt.timedelta(days=day_offset)
        iso_dates.append(d_utc.strftime("%Y-%m-%dT%H:%M:%SZ"))

    max_err_by_body: dict[str, float] = {name: 0.0 for name in [
        "sun", "moon", "mercury", "venus", "mars", "jupiter", "saturn", "uranus", "neptune", "pluto",
        "chiron", "ceres", "pallas", "juno", "vesta",
        "mean_north_node", "true_north_node", "mean_lilith", "true_lilith",
    ]}
    vectors: list[dict[str, Any]] = []
    dt_speed = 1.0 / 96.0  # 15 minutes

    for iso in iso_dates:
        jd_ut = _iso_to_jd_ut(iso)
        approx_year = 2000.0 + (jd_ut - 2451545.0) / 365.2425
        dt_sec = delta_t_seconds(approx_year)
        jd_tt = jd_ut + dt_sec / 86400.0

        t_sf = ts.tt_jd(jd_tt)
        dpsi, deps = iau2000b_radians(t_sf)
        t_sf._nutation_angles_radians = (dpsi, deps)

        t_ut = ts.ut1_jd(jd_ut)
        t_ut._nutation_angles_radians = (dpsi, deps)

        T = (jd_tt - 2451545.0) / 36525.0
        _, eps_mean_rad = p03_bias_precession_matrix(T)
        eps_true_rad = eps_mean_rad + float(deps)

        gmst_deg_sf = float(t_ut.gmst) * 15.0
        gast_deg_sf = float(t_ut.gast) * 15.0

        bodies_out: dict[str, dict[str, Any]] = {}

        # 1. Major DE440s bodies via Skyfield reference + SVNEPH02 comparison
        for bname, sf_key in sf_body_map.items():
            app = earth_sf.at(t_sf).observe(eph_sf[sf_key]).apparent()
            lat_sf, lon_sf, dist_sf = app.frame_latlon(ecliptic_frame)
            ra_sf, dec_sf, _ = app.radec(epoch="date")

            # Central diff for reference ecliptic longitude speed
            tm = ts.tt_jd(jd_tt - dt_speed)
            tp = ts.tt_jd(jd_tt + dt_speed)
            tm._nutation_angles_radians = iau2000b_radians(tm)
            tp._nutation_angles_radians = iau2000b_radians(tp)
            _, lon_m, _ = earth_sf.at(tm).observe(eph_sf[sf_key]).apparent().frame_latlon(ecliptic_frame)
            _, lon_p, _ = earth_sf.at(tp).observe(eph_sf[sf_key]).apparent().frame_latlon(ecliptic_frame)
            dlon = ((float(lon_p.degrees) - float(lon_m.degrees) + 180.0) % 360.0) - 180.0
            spd = dlon / (2.0 * dt_speed)

            sv_lon, sv_lat, _sv_d, _sv_ra, sv_dec = apparent_ecliptic_from_provider(
                lambda k, j: eval_svneph02_ssb(entries, k, j),
                sv_code_map[bname],
                -1,
                2,
                jd_tt,
                float(dpsi),
                float(deps),
                apply_deflection=(bname != "sun"),
            )
            err = max(
                _wrap_diff_arcsec(sv_lon, float(lon_sf.degrees)),
                abs(sv_lat - float(lat_sf.degrees)) * 3600.0,
                abs(sv_dec - float(dec_sf.degrees)) * 3600.0,
            )
            max_err_by_body[bname] = max(max_err_by_body[bname], err)

            bodies_out[bname] = {
                "longitudeDeg": round(float(lon_sf.degrees) % 360.0, 9),
                "latitudeDeg": round(float(lat_sf.degrees), 9),
                "distanceAu": round(float(dist_sf.au), 9),
                "rightAscensionDeg": round(float(ra_sf._degrees) % 360.0, 9),
                "declinationDeg": round(float(dec_sf.degrees), 9),
                "speedLonDegPerDay": round(spd, 8),
            }

        # 2. Small bodies (Chiron, Ceres, Pallas, Juno, Vesta) direct unquantized SPK vs SVNEPH02
        for sname in SMALL_BODIES:
            ref_lon, ref_lat, ref_d, ref_ra, ref_dec = apparent_ecliptic_from_provider(
                _raw_ssb, sname, "earth", "sun", jd_tt, float(dpsi), float(deps), apply_deflection=True
            )
            lon_m, _, _, _, _ = apparent_ecliptic_from_provider(
                _raw_ssb, sname, "earth", "sun", jd_tt - dt_speed, float(dpsi), float(deps), apply_deflection=True
            )
            lon_p, _, _, _, _ = apparent_ecliptic_from_provider(
                _raw_ssb, sname, "earth", "sun", jd_tt + dt_speed, float(dpsi), float(deps), apply_deflection=True
            )
            spd = (((lon_p - lon_m + 180.0) % 360.0) - 180.0) / (2.0 * dt_speed)

            sv_lon, sv_lat, _sv_d, _sv_ra, sv_dec = apparent_ecliptic_from_provider(
                lambda k, j: eval_svneph02_ssb(entries, k, j),
                sv_code_map[sname],
                -1,
                2,
                jd_tt,
                float(dpsi),
                float(deps),
                apply_deflection=True,
            )
            err = max(
                _wrap_diff_arcsec(sv_lon, ref_lon),
                abs(sv_lat - ref_lat) * 3600.0,
                abs(sv_dec - ref_dec) * 3600.0,
            )
            max_err_by_body[sname] = max(max_err_by_body[sname], err)

            bodies_out[sname] = {
                "longitudeDeg": round(ref_lon % 360.0, 9),
                "latitudeDeg": round(ref_lat, 9),
                "distanceAu": round(ref_d, 9),
                "rightAscensionDeg": round(ref_ra % 360.0, 9),
                "declinationDeg": round(ref_dec, 9),
                "speedLonDegPerDay": round(spd, 8),
            }

        # 3. Mean & True Lunar Nodes and Mean & True Lilith
        jarr = np.array([jd_tt, jd_tt - dt_speed, jd_tt + dt_speed], dtype=np.float64)
        p_mg_ref, v_mg_ref = eval_raw_body_ssb("moon_geo", jarr, de440s, small_spks, with_velocity=True)
        nl_ref = moon_osculating_nodes_and_lilith(p_mg_ref[:, 0], v_mg_ref[:, 0], jd_tt, float(dpsi), float(deps))
        nl_m = moon_osculating_nodes_and_lilith(p_mg_ref[:, 1], v_mg_ref[:, 1], jd_tt - dt_speed, float(dpsi), float(deps))
        nl_p = moon_osculating_nodes_and_lilith(p_mg_ref[:, 2], v_mg_ref[:, 2], jd_tt + dt_speed, float(dpsi), float(deps))

        p_mg_sv, v_mg_sv = eval_svneph02_raw(entries, 1, jd_tt)
        nl_sv = moon_osculating_nodes_and_lilith(p_mg_sv, v_mg_sv, jd_tt, float(dpsi), float(deps))

        for nl_name in ("mean_north_node", "true_north_node", "mean_lilith", "true_lilith"):
            rlon, rlat, rdist, rra, rdec = nl_ref[nl_name]
            slon, slat, _sdist, _sra, sdec = nl_sv[nl_name]
            err = max(
                _wrap_diff_arcsec(slon, rlon),
                abs(slat - rlat) * 3600.0,
                abs(sdec - rdec) * 3600.0,
            )
            max_err_by_body[nl_name] = max(max_err_by_body[nl_name], err)
            dlon = (((nl_p[nl_name][0] - nl_m[nl_name][0] + 180.0) % 360.0) - 180.0)
            spd = dlon / (2.0 * dt_speed)
            bodies_out[nl_name] = {
                "longitudeDeg": round(rlon % 360.0, 9),
                "latitudeDeg": round(rlat, 9),
                "distanceAu": round(rdist, 9),
                "rightAscensionDeg": round(rra % 360.0, 9),
                "declinationDeg": round(rdec, 9),
                "speedLonDegPerDay": round(spd, 8),
            }

        vectors.append(
            {
                "utcIso": iso,
                "jdUt": round(jd_ut, 10),
                "jdTt": round(jd_tt, 10),
                "deltaTSeconds": round(dt_sec, 6),
                "dpsiArcsec": round(float(dpsi) * ARCSEC_PER_RAD, 6),
                "depsArcsec": round(float(deps) * ARCSEC_PER_RAD, 6),
                "obliquityMeanDeg": round(eps_mean_rad * RAD2DEG, 9),
                "obliquityTrueDeg": round(eps_true_rad * RAD2DEG, 9),
                "gmstDeg": round(gmst_deg_sf % 360.0, 8),
                "gastDeg": round(gast_deg_sf % 360.0, 8),
                "bodies": bodies_out,
            }
        )

    for bname, max_err in max_err_by_body.items():
        if max_err >= 0.5:
            raise AssertionError(f"Body {bname} max error {max_err:.4f} arcsec exceeded 0.5 arcsec threshold")

    doc = {
        "schemaVersion": "1.0.0",
        "source": "NASA JPL DE440s + Horizons SPK (Chiron, Ceres, Pallas, Juno, Vesta)",
        "binarySizeBytes": len(bin_bytes),
        "vectorCount": len(vectors),
        "maxArcsecByBody": {k: round(v, 5) for k, v in max_err_by_body.items()},
        "vectors": vectors,
    }
    out_vec_path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    return doc


def compile_svneph02(
    out_dir: pathlib.Path | None = None,
    cache_dir: pathlib.Path | None = None,
) -> tuple[pathlib.Path, pathlib.Path, dict[str, Any]]:
    root = repo_root()
    if out_dir is None:
        out_dir = root / "specs" / "ephemeris"
    if cache_dir is None:
        cache_dir = root / ".cache" / "skyfield"
    out_dir.mkdir(parents=True, exist_ok=True)

    de440s_path = ensure_de440s(cache_dir)
    small_paths = {
        name: ensure_small_body_spk(cache_dir, name, des) for name, des in SMALL_BODIES.items()
    }

    de440s = SPK.open(str(de440s_path))
    small_spks = {name: SPK.open(str(p)) for name, p in small_paths.items()}

    try:
        # Serialize header + placeholder directory + payload chunks + SHA-256 trailer
        header_size = HEADER_V2_STRUCT.size
        dir_size = len(TUNINGS) * DIR_ENTRY_V2_STRUCT.size
        payload = bytearray(header_size + dir_size)
        HEADER_V2_STRUCT.pack_into(payload, 0, MAGIC_V2, 2, len(TUNINGS), 0, JD_START, JD_END)

        for idx, tuning in enumerate(TUNINGS):
            widths, scales, packed, _ = quantize_body(tuning, de440s, small_spks)
            n_gran, stride = packed.shape

            widths_off = len(payload)
            payload.extend(widths.tobytes())
            # Pad scales_off to 8-byte alignment for clean alignment
            while len(payload) % 8 != 0:
                payload.append(0)
            scales_off = len(payload)
            payload.extend(struct.pack(f"<{len(scales)}d", *scales.tolist()))
            data_off = len(payload)
            payload.extend(packed.tobytes())

            DIR_ENTRY_V2_STRUCT.pack_into(
                payload,
                header_size + idx * DIR_ENTRY_V2_STRUCT.size,
                tuning.code,
                tuning.degree,
                n_gran,
                stride,
                widths_off,
                scales_off,
                data_off,
                JD_START,
                tuning.span_days,
            )

        digest = hashlib.sha256(payload).digest()
        payload.extend(digest)
        bin_bytes = bytes(payload)

        if len(bin_bytes) >= MAX_BINARY_BYTES:
            raise RuntimeError(
                f"SVNEPH02 size {len(bin_bytes):,} bytes exceeds hard budget {MAX_BINARY_BYTES:,} bytes"
            )

        bin_path = out_dir / "svneph02_1900_2100.bin"
        bin_path.write_bytes(bin_bytes)

        vec_path = out_dir / "svneph02_reference_vectors.json"
        summary = verify_and_export_vectors(bin_bytes, vec_path, de440s, small_spks, cache_dir)
        print(
            f"Wrote {bin_path} ({len(bin_bytes):,} bytes / {len(bin_bytes)/1024:.1f} KB) and {vec_path} "
            f"({summary['vectorCount']} vectors; max error across 19 bodies = "
            f"{max(summary['maxArcsecByBody'].values()):.4f} arcsec)"
        )
        return bin_path, vec_path, summary
    finally:
        de440s.close()
        for spk in small_spks.values():
            spk.close()


if __name__ == "__main__":
    compile_svneph02()
