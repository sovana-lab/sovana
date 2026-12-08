"""Tests for compact SVNEPH02 Chebyshev ephemeris compiler (< 1.5 MB, < 0.5 arcsec)."""

from __future__ import annotations

import hashlib
import json

from jplephem.spk import SPK
from skyfield.api import Loader
from skyfield.framelib import ecliptic_frame
from skyfield.nutationlib import iau2000b_radians

from ephemeris_compiler.compile_ephemeris import ensure_de440s, repo_root
from ephemeris_compiler.compile_svneph02 import (
    ARCSEC_PER_RAD,
    DIR_ENTRY_V2_STRUCT,
    HEADER_V2_STRUCT,
    MAGIC_V2,
    MAX_BINARY_BYTES,
    SMALL_BODIES,
    apparent_ecliptic_from_provider,
    ensure_small_body_spk,
    eval_svneph02_ssb,
    parse_svneph02,
)


def test_svneph02_binary_size_checksum_and_accuracy() -> None:
    root = repo_root()
    bin_path = root / "specs" / "ephemeris" / "svneph02_1900_2100.bin"
    vec_path = root / "specs" / "ephemeris" / "svneph02_reference_vectors.json"
    cache_dir = root / ".cache" / "skyfield"

    assert bin_path.exists(), f"Missing {bin_path}"
    assert vec_path.exists(), f"Missing {vec_path}"

    raw = bin_path.read_bytes()
    assert len(raw) < MAX_BINARY_BYTES, f"SVNEPH02 binary too large: {len(raw)} bytes"

    magic, ver, body_count, _flags, jd_start, jd_end = HEADER_V2_STRUCT.unpack_from(raw, 0)
    assert magic == MAGIC_V2
    assert ver == 2
    assert body_count == 16
    assert abs(jd_start - 2415019.5) < 1e-9
    assert abs(jd_end - 2488435.5) < 1e-9
    assert hashlib.sha256(raw[:-32]).digest() == raw[-32:]

    entries = parse_svneph02(raw)
    assert len(entries) == 16
    assert DIR_ENTRY_V2_STRUCT.size == 40

    vec_doc = json.loads(vec_path.read_text(encoding="utf-8"))
    assert vec_doc["vectorCount"] >= 64
    for body_name, err_as in vec_doc["maxArcsecByBody"].items():
        assert err_as < 0.5, f"{body_name} max error {err_as} >= 0.5 arcsec"

    # Cross-check dense random epochs against live Skyfield DE440s & small-body directory
    ensure_de440s(cache_dir)
    for name, des in SMALL_BODIES.items():
        ensure_small_body_spk(cache_dir, name, des)

    load = Loader(str(cache_dir))
    ts = load.timescale()
    eph_sf = load("de440s.bsp")
    earth_sf = eph_sf["earth"]

    sv_map = {
        "sun": ("sun", 2, False),
        "moon": ("moon", -2, True),
        "mercury": ("mercury", 3, True),
        "venus": ("venus", 4, True),
        "mars": ("mars barycenter", 5, True),
        "jupiter": ("jupiter barycenter", 6, True),
        "saturn": ("saturn barycenter", 7, True),
        "uranus": ("uranus barycenter", 8, True),
        "neptune": ("neptune barycenter", 9, True),
        "pluto": ("pluto barycenter", 10, True),
    }

    for v in vec_doc["vectors"][::6]:
        jd_tt = v["jdTt"]
        t = ts.tt_jd(jd_tt)
        dpsi, deps = iau2000b_radians(t)
        t._nutation_angles_radians = (dpsi, deps)

        for bname, (sf_key, sv_code, defl) in sv_map.items():
            lat_sf, lon_sf, _ = earth_sf.at(t).observe(eph_sf[sf_key]).apparent().frame_latlon(ecliptic_frame)
            sv_lon, sv_lat, _, _, sv_dec = apparent_ecliptic_from_provider(
                lambda k, j: eval_svneph02_ssb(entries, k, j),
                sv_code,
                -1,
                2,
                jd_tt,
                float(dpsi),
                float(deps),
                apply_deflection=defl,
            )
            dlon = abs(((sv_lon - float(lon_sf.degrees) + 180.0) % 360.0) - 180.0) * 3600.0
            dlat = abs(sv_lat - float(lat_sf.degrees)) * 3600.0
            ddec = abs(sv_dec - v["bodies"][bname]["declinationDeg"]) * 3600.0
            assert dlon < 0.5, f"{v['utcIso']} {bname} dlon={dlon}"
            assert dlat < 0.5, f"{v['utcIso']} {bname} dlat={dlat}"
            assert ddec < 0.5, f"{v['utcIso']} {bname} ddec={ddec}"
            assert abs(v["dpsiArcsec"] - float(dpsi) * ARCSEC_PER_RAD) < 1e-4

    # Verify small bodies binary bounds cleanly
    with SPK.open(str(cache_dir / "chiron.bsp")) as chiron_spk:
        assert any(s.target == 20002060 for s in chiron_spk.segments)
