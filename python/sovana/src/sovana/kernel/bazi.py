"""Thin PyO3 wrapper for Four Pillars (Bát Tự / Tứ Trụ) chart compilation."""

from __future__ import annotations

from typing import Any

from sovana.geo_time.ephemeris import floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.models import BaziChartIR, Gender
from sovana.rust_bridge import get_rust_engine, to_rust_json

ELEMENTS_VI: tuple[str, ...] = ("Mộc", "Hỏa", "Thổ", "Kim", "Thủy")
_TRANG_SINH_12: tuple[str, ...] = (
    "Trường Sinh",
    "Mộc Dục",
    "Quan Đới",
    "Lâm Quan",
    "Đế Vượng",
    "Suy",
    "Bệnh",
    "Tử",
    "Mộ",
    "Tuyệt",
    "Thai",
    "Dưỡng",
)
_TRANG_SINH_START: tuple[int, ...] = (11, 6, 2, 9, 2, 9, 5, 0, 8, 3)


def stem_element_index(stem_index: int) -> int:
    return floor_mod(stem_index, 10) // 2


def compute_ten_god_index(day_master_stem: int, target_stem: int) -> int:
    dm_el = stem_element_index(day_master_stem)
    tgt_el = stem_element_index(target_stem)
    rel = floor_mod(tgt_el - dm_el, 5)
    same_pol = floor_mod(day_master_stem, 2) == floor_mod(target_stem, 2)
    return rel * 2 + (0 if same_pol else 1)


def compute_bazi_trang_sinh(day_master_stem: int, branch_index: int) -> str:
    s = floor_mod(day_master_stem, 10)
    b = floor_mod(branch_index, 12)
    start = _TRANG_SINH_START[s]
    step = 1 if s % 2 == 0 else -1
    return _TRANG_SINH_12[floor_mod((b - start) * step, 12)]


def cast_bazi_chart(
    temporal: NormalizedBirthTemporal,
    gender: Gender,
    target_year: int | None = None,
) -> BaziChartIR:
    payload: dict[str, Any] = {
        "temporal": temporal,
        "gender": gender,
    }
    if target_year is not None:
        payload["targetYear"] = target_year
    return BaziChartIR.model_validate_json(get_rust_engine().cast_bazi_chart(to_rust_json(payload)))
