"""Thin PyO3 wrapper for Zi Wei Dou Shu (Tử Vi Đẩu Số) chart compilation."""

from __future__ import annotations

from typing import Any

from sovana.geo_time.ephemeris import floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.models import Gender, ZiweiChartIR, ZiweiSilo
from sovana.rust_bridge import get_rust_engine, to_rust_json


def sexagenary_index(stem_index: int, branch_index: int) -> int:
    s = floor_mod(stem_index, 10)
    b = floor_mod(branch_index, 12)
    return floor_mod(6 * s - 5 * b, 60)


def compare_code_point(a: str, b: str) -> int:
    return -1 if a < b else (1 if a > b else 0)


def cast_ziwei_chart(
    temporal: NormalizedBirthTemporal,
    gender: Gender,
    silo: ZiweiSilo,
    target_year: int | None = None,
) -> ZiweiChartIR:
    payload: dict[str, Any] = {
        "temporal": temporal,
        "gender": gender,
        "silo": silo,
    }
    if target_year is not None:
        payload["targetYear"] = target_year
    return ZiweiChartIR.model_validate_json(
        get_rust_engine().cast_ziwei_chart(to_rust_json(payload))
    )
