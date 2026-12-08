"""Stage B6 1,024-vector offline differential oracle verifying Node 22 WASM `sovana-west`
against live Skyfield JPL DE440s + unquantized NASA Horizons Small-Body SPK kernels + IAU 2000B/2006.

Usage:
    uv run python -m ephemeris_compiler.verify_west_oracle_1000
"""

from __future__ import annotations

import datetime as dt
import json
import math
import random
import subprocess
from typing import Any

import numpy as np
from jplephem.spk import SPK
from skyfield.api import Loader
from skyfield.framelib import ecliptic_frame
from skyfield.nutationlib import iau2000b_radians

from ephemeris_compiler.compile_ephemeris import ensure_de440s, repo_root
from ephemeris_compiler.compile_svneph02 import (
    DEG2RAD,
    EMRAT,
    SMALL_BODIES,
    _iso_to_jd_ut,
    apparent_ecliptic_from_provider,
    ensure_small_body_spk,
    eval_raw_body_ssb,
    moon_osculating_nodes_and_lilith,
    p03_bias_precession_matrix,
)
from ephemeris_compiler.verify_jpl_sweep import delta_t_seconds

POLAR_THRESHOLD_DEG = 66.55

HOUSE_SYSTEMS = [
    "placidus",
    "whole_sign",
    "koch",
    "porphyry",
    "equal",
    "regiomontanus",
    "campanus",
    "alcabitius",
    "topocentric",
]
POLAR_FALLBACKS = ["whole_sign", "equal", "porphyry"]
SEMI_ARC_SYSTEMS = {
    "placidus",
    "koch",
    "regiomontanus",
    "campanus",
    "alcabitius",
    "topocentric",
}

SF_BODY_MAP = {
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

STATION_AND_EDGE_ISOS = [
    "2024-04-01T22:14:00Z",
    "2024-04-25T12:54:00Z",
    "2025-03-02T00:36:00Z",
    "2025-04-13T01:02:00Z",
    "2024-12-06T23:33:00Z",
    "2025-02-24T02:00:00Z",
    "2025-03-08T00:00:00Z",
    "2025-03-22T04:00:00Z",
    "2024-03-20T03:06:21Z",
    "2024-06-20T20:50:56Z",
    "2024-09-22T12:43:36Z",
    "2024-12-21T09:20:30Z",
    "1900-01-03T00:00:00Z",
    "1959-01-02T12:37:37Z",
    "2000-01-01T12:00:00Z",
    "2100-12-29T23:59:59Z",
]


def _wrap_arcsec_diff(a_deg: float, b_deg: float) -> float:
    return abs(((a_deg - b_deg + 180.0) % 360.0) - 180.0) * 3600.0


def _ref_mc_asc(lst_deg: float, lat_deg: float, eps_rad: float) -> tuple[float, float, float]:
    ramc = lst_deg * DEG2RAD
    phi = lat_deg * DEG2RAD
    mc_deg = math.degrees(math.atan2(math.sin(ramc), math.cos(ramc) * math.cos(eps_rad))) % 360.0
    if abs(phi) >= math.radians(89.9999):
        return mc_deg, (mc_deg + 90.0) % 360.0, 1.0
    y = math.cos(ramc) * math.cos(phi)
    x = -(math.sin(ramc) * math.cos(eps_rad) * math.cos(phi) + math.sin(phi) * math.sin(eps_rad))
    asc_deg = math.degrees(math.atan2(y, x)) % 360.0
    if abs(lat_deg) >= POLAR_THRESHOLD_DEG:
        signed_diff = ((asc_deg - mc_deg + 180.0) % 360.0) - 180.0
        if signed_diff <= 0.0:
            asc_deg = (asc_deg + 180.0) % 360.0
    return mc_deg, asc_deg, math.hypot(x, y)


def _build_1024_requests(vector_count: int = 1024) -> list[dict[str, Any]]:
    rng = random.Random(20261208)
    start_dt = dt.datetime(1900, 1, 3, 0, 0, 0, tzinfo=dt.timezone.utc)
    end_dt = dt.datetime(2100, 12, 29, 23, 59, 59, tzinfo=dt.timezone.utc)
    total_seconds = int((end_dt - start_dt).total_seconds())

    reqs: list[dict[str, Any]] = []
    for idx in range(vector_count):
        if idx < 800:
            sec = rng.randrange(0, total_seconds)
            stamp = (start_dt + dt.timedelta(seconds=sec)).strftime("%Y-%m-%dT%H:%M:%SZ")
            lat = round(rng.uniform(-66.50, 66.50), 6)
        elif idx < 928:
            sec = rng.randrange(0, total_seconds)
            stamp = (start_dt + dt.timedelta(seconds=sec)).strftime("%Y-%m-%dT%H:%M:%SZ")
            polar_choices = [66.55, -66.55, 68.4, -71.2, 78.2232, -85.5, 89.9999, -90.0]
            if idx - 800 < len(polar_choices) * 2:
                lat = polar_choices[(idx - 800) % len(polar_choices)]
            else:
                sign = 1.0 if idx % 2 == 0 else -1.0
                lat = round(sign * rng.uniform(66.56, 89.8), 6)
        else:
            stamp = STATION_AND_EDGE_ISOS[(idx - 928) % len(STATION_AND_EDGE_ISOS)]
            lat = round(rng.uniform(-64.0, 64.0), 6)

        lon = round(rng.uniform(-180.0, 180.0), 6)
        house_sys = HOUSE_SYSTEMS[idx % len(HOUSE_SYSTEMS)]
        polar_fb = POLAR_FALLBACKS[idx % len(POLAR_FALLBACKS)]
        reqs.append(
            {
                "birth": {
                    "utcIso": stamp,
                    "latitudeDeg": lat,
                    "longitudeDeg": lon,
                    "elevationMeters": 0.0,
                },
                "options": {
                    "zodiac": "tropical",
                    "ayanamsa": "none",
                    "houseSystem": house_sys,
                    "polarFallback": polar_fb,
                    "includeAsteroids": True,
                    "includeMinorAspects": False,
                    "includeHellenistic": True,
                    "profectionTargetAge": idx % 100,
                },
            }
        )
    return reqs


def _run_node_wasm_batch(reqs: list[dict[str, Any]]) -> list[dict[str, Any]]:
    js_driver = r"""
import * as fs from 'node:fs';
import { createSovanaWasmEngine } from './rust/crates/sovana-wasm/loader.mjs';
import { sha256Canonical } from './packages/geo-time/dist/index.js';

const reqs = JSON.parse(fs.readFileSync(0, 'utf8'));
const engine = createSovanaWasmEngine();
const results = new Array(reqs.length);
for (let i = 0; i < reqs.length; i++) {
  const resp = JSON.parse(engine.castWesternNatal(JSON.stringify(reqs[i])));
  const expectedSha = resp.sha256;
  const copy = { ...resp };
  delete copy.sha256;
  const actualSha = sha256Canonical(copy);
  results[i] = {
    ephemerisSource: resp.ephemerisSource,
    julianDayUt: resp.julianDayUt,
    julianDayTt: resp.julianDayTt,
    deltaTSeconds: resp.deltaTSeconds,
    gmstDeg: resp.gmstDeg,
    lstDeg: resp.lstDeg,
    obliquityTrueDeg: resp.obliquityTrueDeg,
    ascDeg: resp.angles.ascDeg,
    mcDeg: resp.angles.mcDeg,
    houseFallbackApplied: resp.houses.houseFallbackApplied,
    effectiveSystem: resp.houses.effectiveSystem,
    cuspsDeg: resp.houses.cuspsDeg,
    sha256Match: expectedSha === actualSha && typeof actualSha === 'string' && actualSha.length === 64,
    bodies: resp.bodies.map((b) => ({
      id: b.id,
      longitudeDeg: b.longitudeDeg,
      latitudeDeg: b.latitudeDeg,
      distanceAu: b.distanceAu,
      speedLonDegPerDay: b.speedLonDegPerDay,
      declinationDeg: b.declinationDeg,
      isRetrograde: b.isRetrograde,
      isStationary: b.isStationary,
      isOutOfBounds: b.isOutOfBounds,
    })),
  };
}
process.stdout.write(JSON.stringify(results));
"""
    proc = subprocess.run(
        ["node", "--input-type=module", "-e", js_driver],
        cwd=str(repo_root()),
        input=json.dumps(reqs),
        text=True,
        capture_output=True,
        check=True,
    )
    return json.loads(proc.stdout)


def run_west_oracle_1000(vector_count: int = 1024) -> dict[str, Any]:
    root = repo_root()
    cache_dir = root / ".cache" / "skyfield"
    de440s_path = ensure_de440s(cache_dir)
    small_spks = {
        name: SPK.open(str(ensure_small_body_spk(cache_dir, name, des)))
        for name, des in SMALL_BODIES.items()
    }
    de440s_spk = SPK.open(str(de440s_path))

    reqs = _build_1024_requests(vector_count=vector_count)
    wasm_resps = _run_node_wasm_batch(reqs)
    assert len(wasm_resps) == vector_count

    try:
        jd_uts = np.array([_iso_to_jd_ut(r["birth"]["utcIso"]) for r in reqs], dtype=np.float64)
        approx_years = 2000.0 + (jd_uts - 2451545.0) / 365.2425
        delta_ts = np.array([delta_t_seconds(float(y)) for y in approx_years], dtype=np.float64)
        jd_tts = jd_uts + delta_ts / 86400.0

        load = Loader(str(cache_dir))
        ts = load.timescale()
        eph_sf = load("de440s.bsp")
        earth_sf = eph_sf["earth"]

        t_sf = ts.tt_jd(jd_tts)
        dpsi_arr, deps_arr = iau2000b_radians(t_sf)
        t_sf._nutation_angles_radians = (dpsi_arr, deps_arr)

        t_ut = ts.ut1_jd(jd_uts)
        t_ut._nutation_angles_radians = (dpsi_arr, deps_arr)

        gmst_sf_deg = (np.asarray(t_ut.gmst, dtype=np.float64) * 15.0) % 360.0
        gast_sf_deg = (np.asarray(t_ut.gast, dtype=np.float64) * 15.0) % 360.0

        # Vectorized apparent ecliptic & equatorial positions across all 1,024 vectors for Sun..Pluto
        sf_results: dict[str, tuple[np.ndarray, np.ndarray, np.ndarray]] = {}
        observer = earth_sf.at(t_sf)
        for bname, sf_key in SF_BODY_MAP.items():
            app = observer.observe(eph_sf[sf_key]).apparent()
            lat_sf, lon_sf, _ = app.frame_latlon(ecliptic_frame)
            _ra_sf, dec_sf, _ = app.radec(epoch="date")
            sf_results[bname] = (
                np.asarray(lon_sf.degrees, dtype=np.float64) % 360.0,
                np.asarray(lat_sf.degrees, dtype=np.float64),
                np.asarray(dec_sf.degrees, dtype=np.float64),
            )

        def _raw_ssb(key: Any, jd: float) -> tuple[np.ndarray, np.ndarray]:
            jarr = np.array([jd], dtype=np.float64)
            if key == "earth":
                p_emb, v_emb = eval_raw_body_ssb("emb", jarr, de440s_spk, small_spks, with_velocity=True)
                p_mg, v_mg = eval_raw_body_ssb("moon_geo", jarr, de440s_spk, small_spks, with_velocity=True)
                inv = 1.0 / (1.0 + EMRAT)
                return p_emb[:, 0] - p_mg[:, 0] * inv, v_emb[:, 0] - v_mg[:, 0] * inv
            p, v = eval_raw_body_ssb(key, jarr, de440s_spk, small_spks, with_velocity=True)
            return p[:, 0], v[:, 0]

        nan_inf_count = 0
        sha256_mismatch_count = 0
        polar_fallback_mismatch_count = 0
        source_mismatch_count = 0
        max_jd_ut_err_ms = 0.0
        max_body_err_by_id: dict[str, float] = {k: 0.0 for k in [*SF_BODY_MAP.keys(), *SMALL_BODIES.keys(), "mean_north_node", "true_north_node", "mean_lilith", "true_lilith"]}
        max_angle_err_arcsec = 0.0

        # Precompute Moon geocentric states across all 1,024 dates for vectorized Node/Lilith comparison
        p_mg_all, v_mg_all = eval_raw_body_ssb("moon_geo", jd_tts, de440s_spk, small_spks, with_velocity=True)

        for idx, (req, resp) in enumerate(zip(reqs, wasm_resps, strict=True)):
            if resp["ephemerisSource"] != "SVNEPH02_JPL_DE440S":
                source_mismatch_count += 1
            if not resp["sha256Match"]:
                sha256_mismatch_count += 1

            jd_ut_err_ms = abs(float(resp["julianDayUt"]) - float(jd_uts[idx])) * 86_400_000.0
            max_jd_ut_err_ms = max(max_jd_ut_err_ms, jd_ut_err_ms)
            assert jd_ut_err_ms < 1.0, f"JD UT mismatch {jd_ut_err_ms} ms at idx={idx}"

            lat_deg = float(req["birth"]["latitudeDeg"])
            lon_deg = float(req["birth"]["longitudeDeg"])
            req_sys = req["options"]["houseSystem"]
            polar_fb = req["options"]["polarFallback"]
            expect_fb = abs(lat_deg) >= POLAR_THRESHOLD_DEG and req_sys in SEMI_ARC_SYSTEMS
            if bool(resp["houseFallbackApplied"]) != expect_fb:
                polar_fallback_mismatch_count += 1
            if expect_fb and resp["effectiveSystem"] != polar_fb:
                polar_fallback_mismatch_count += 1

            scalars = [
                resp["julianDayUt"],
                resp["julianDayTt"],
                resp["deltaTSeconds"],
                resp["gmstDeg"],
                resp["lstDeg"],
                resp["obliquityTrueDeg"],
                resp["ascDeg"],
                resp["mcDeg"],
                *resp["cuspsDeg"],
            ]
            if not all(math.isfinite(float(x)) for x in scalars):
                nan_inf_count += 1

            jd_tt = float(jd_tts[idx])
            T = (jd_tt - 2451545.0) / 36525.0
            _, eps_mean_rad = p03_bias_precession_matrix(T)
            eps_true_rad = eps_mean_rad + float(deps_arr[idx])
            lst_ref = (float(gast_sf_deg[idx]) + lon_deg) % 360.0
            mc_ref, asc_ref, xy_hypot = _ref_mc_asc(lst_ref, lat_deg, eps_true_rad)
            _mc_exact, asc_exact, _ = _ref_mc_asc(float(resp["lstDeg"]), lat_deg, eps_true_rad)

            asc_err = (
                _wrap_arcsec_diff(float(resp["ascDeg"]), asc_ref)
                if xy_hypot > 0.05
                else _wrap_arcsec_diff(float(resp["ascDeg"]), asc_exact)
            )
            angle_err = max(
                _wrap_arcsec_diff(float(resp["gmstDeg"]), float(gmst_sf_deg[idx])),
                _wrap_arcsec_diff(float(resp["lstDeg"]), lst_ref),
                abs(float(resp["obliquityTrueDeg"]) - math.degrees(eps_true_rad)) * 3600.0,
                _wrap_arcsec_diff(float(resp["mcDeg"]), mc_ref),
                _wrap_arcsec_diff(float(resp["ascDeg"]), asc_exact),
                asc_err,
            )
            max_angle_err_arcsec = max(max_angle_err_arcsec, angle_err)

            by_id = {b["id"]: b for b in resp["bodies"]}
            assert len(by_id) == 19
            for b in resp["bodies"]:
                vals = [
                    b["longitudeDeg"],
                    b["latitudeDeg"],
                    b["distanceAu"],
                    b["speedLonDegPerDay"],
                    b["declinationDeg"],
                ]
                if not all(math.isfinite(float(x)) for x in vals) or b["distanceAu"] <= 0.0:
                    nan_inf_count += 1

            # 1. Sun..Pluto (all 1,024 dates vs Skyfield DE440s)
            for bname, (lon_arr, lat_arr, dec_arr) in sf_results.items():
                b = by_id[bname]
                err = max(
                    _wrap_arcsec_diff(float(b["longitudeDeg"]), float(lon_arr[idx])),
                    abs(float(b["latitudeDeg"]) - float(lat_arr[idx])) * 3600.0,
                    abs(float(b["declinationDeg"]) - float(dec_arr[idx])) * 3600.0,
                )
                max_body_err_by_id[bname] = max(max_body_err_by_id[bname], err)

            # 2. Lunar Nodes & Lilith (all 1,024 dates vs DE440s osculating elements)
            nl_ref = moon_osculating_nodes_and_lilith(
                p_mg_all[:, idx],
                v_mg_all[:, idx],
                jd_tt,
                float(dpsi_arr[idx]),
                float(deps_arr[idx]),
            )
            for nl_name, (rlon, rlat, _rdist, _rra, rdec) in nl_ref.items():
                b = by_id[nl_name]
                err = max(
                    _wrap_arcsec_diff(float(b["longitudeDeg"]), rlon),
                    abs(float(b["latitudeDeg"]) - rlat) * 3600.0,
                    abs(float(b["declinationDeg"]) - rdec) * 3600.0,
                )
                max_body_err_by_id[nl_name] = max(max_body_err_by_id[nl_name], err)

            # 3. Chiron, Ceres, Pallas, Juno, Vesta (256 stratified dates vs unquantized Horizons SPK)
            if idx % 4 == 0:
                for sname in SMALL_BODIES:
                    rlon, rlat, _rdist, _rra, rdec = apparent_ecliptic_from_provider(
                        _raw_ssb,
                        sname,
                        "earth",
                        "sun",
                        jd_tt,
                        float(dpsi_arr[idx]),
                        float(deps_arr[idx]),
                        apply_deflection=True,
                    )
                    b = by_id[sname]
                    err = max(
                        _wrap_arcsec_diff(float(b["longitudeDeg"]), rlon),
                        abs(float(b["latitudeDeg"]) - rlat) * 3600.0,
                        abs(float(b["declinationDeg"]) - rdec) * 3600.0,
                    )
                    max_body_err_by_id[sname] = max(max_body_err_by_id[sname], err)
    finally:
        for spk_obj in small_spks.values():
            spk_obj.close()
        de440s_spk.close()

    max_body_err = max(max_body_err_by_id.values())
    return {
        "vectorCount": vector_count,
        "maxJdUtErrMs": round(max_jd_ut_err_ms, 6),
        "maxBodyErrArcsec": round(max_body_err, 6),
        "maxAngleErrArcsec": round(max_angle_err_arcsec, 6),
        "maxBodyErrByIdArcsec": {k: round(v, 6) for k, v in max_body_err_by_id.items()},
        "nanInfCount": nan_inf_count,
        "sha256MismatchCount": sha256_mismatch_count,
        "polarFallbackMismatchCount": polar_fallback_mismatch_count,
        "sourceMismatchCount": source_mismatch_count,
    }


def main() -> None:
    report = run_west_oracle_1000(vector_count=1024)
    print(json.dumps(report, indent=2))
    assert report["nanInfCount"] == 0, report
    assert report["sha256MismatchCount"] == 0, report
    assert report["polarFallbackMismatchCount"] == 0, report
    assert report["sourceMismatchCount"] == 0, report
    assert report["maxBodyErrArcsec"] < 1.0, report
    assert report["maxAngleErrArcsec"] < 1.0, report


if __name__ == "__main__":
    main()
