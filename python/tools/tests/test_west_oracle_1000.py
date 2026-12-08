"""Pytest entry point for the Stage B6 1,024-vector differential Western astrology oracle."""

from __future__ import annotations

from ephemeris_compiler.verify_west_oracle_1000 import run_west_oracle_1000


def test_west_1024_vectors_sub_one_arcsec_and_zero_nan() -> None:
    report = run_west_oracle_1000(vector_count=1024)
    assert report["vectorCount"] == 1024
    assert report["maxBodyErrArcsec"] < 1.0, report
    assert report["maxAngleErrArcsec"] < 1.0, report
    assert report["nanInfCount"] == 0, report
    assert report["sha256MismatchCount"] == 0, report
    assert report["polarFallbackMismatchCount"] == 0, report
