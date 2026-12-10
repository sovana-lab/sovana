"""Thin PyO3 wrapper for Chu Dịch (Lục Hào & Mai Hoa Dịch Số)."""

from __future__ import annotations

import json
from collections.abc import Sequence
from typing import Any, cast

from sovana.geo_time.ephemeris import floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.bazi import ELEMENTS_VI
from sovana.kernel.models import (
    LiuyaoCastMethod,
    LiuyaoChartIR,
    LiuyaoDungThanAnalysisIR,
    LiuyaoFocusRelative,
    LiuyaoHexagramSummaryIR,
    LiuyaoLineIR,
    LiuyaoLineValue,
    LiuyaoPhucThanIR,
)
from sovana.rust_bridge import get_rust_engine, to_rust_json

_EL_IDX = {e: i for i, e in enumerate(ELEMENTS_VI)}
_RELS_DIFF = ("Huynh Đệ", "Tử Tôn", "Thê Tài", "Quan Quỷ", "Phụ Mẫu")
_VALID_FOCUS = frozenset((*_RELS_DIFF, "Thế", "Ứng"))


def compute_liuyao_relative_vi(house_element_vi: str, line_element_vi: str) -> str:
    h = _EL_IDX.get(house_element_vi)
    l_idx = _EL_IDX.get(line_element_vi)
    if h is None or l_idx is None:
        raise ValueError(f"Unknown element: {house_element_vi} / {line_element_vi}")
    return _RELS_DIFF[floor_mod(l_idx - h, 5)]


def derive_mai_hoa_lines(temporal: NormalizedBirthTemporal) -> list[LiuyaoLineValue]:
    raw = json.loads(get_rust_engine().derive_mai_hoa_lines(to_rust_json(temporal)))
    return [cast(LiuyaoLineValue, int(v)) for v in raw]


def _check_focus(f: LiuyaoFocusRelative | None) -> LiuyaoFocusRelative | None:
    if f is None:
        return None
    if not isinstance(f, str) or f not in _VALID_FOCUS:
        raise ValueError(f"Invalid focusRelative: {f!r}")
    return f


def analyze_liuyao_focus_target(
    primary_hexagram: LiuyaoHexagramSummaryIR,
    month_branch_index: int,
    nhat_than_branch: int,
    lines: Sequence[LiuyaoLineIR],
    phuc_than: Sequence[LiuyaoPhucThanIR],
    focus_relative: LiuyaoFocusRelative | None = None,
    branch_elements_vi: Sequence[str] | None = None,
) -> LiuyaoDungThanAnalysisIR:
    _ = branch_elements_vi
    valid_focus = _check_focus(focus_relative)
    payload: dict[str, Any] = {
        "primaryHexagram": primary_hexagram,
        "monthBranchIndex": int(month_branch_index),
        "nhatThanBranch": int(nhat_than_branch),
        "lines": list(lines),
        "phucThan": list(phuc_than),
    }
    if valid_focus is not None:
        payload["focusRelative"] = valid_focus
    return LiuyaoDungThanAnalysisIR.model_validate_json(
        get_rust_engine().analyze_liuyao_focus_target(to_rust_json(payload))
    )


def cast_liuyao_chart(
    temporal: NormalizedBirthTemporal,
    line_values: Sequence[int],
    method: LiuyaoCastMethod = "manual-lines",
    focus_relative: LiuyaoFocusRelative | None = None,
) -> LiuyaoChartIR:
    vals = [int(v) for v in line_values]
    if len(vals) != 6:
        raise ValueError(f"Liuyao requires 6 lines; got {len(vals)}")
    for idx, v in enumerate(vals, start=1):
        if v not in (6, 7, 8, 9):
            raise ValueError(f"Invalid line {idx}: {v}")
    valid_focus = _check_focus(focus_relative)
    payload: dict[str, Any] = {
        "temporal": temporal,
        "lineValues": vals,
        "method": method,
    }
    if valid_focus is not None:
        payload["focusRelative"] = valid_focus
    return LiuyaoChartIR.model_validate_json(
        get_rust_engine().cast_liuyao_chart(to_rust_json(payload))
    )
