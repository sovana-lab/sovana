"""Thin PyO3 wrapper for Chu Dịch (Lục Hào & Mai Hoa Dịch Số)."""

from __future__ import annotations

import json
from collections.abc import Sequence
from typing import Any, cast

from sovana.geo_time.ephemeris import floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.bazi import ELEMENTS_VI
from sovana.kernel.data import load_liuyao_axiom
from sovana.kernel.models import (
    LiuyaoCastMethod,
    LiuyaoChartIR,
    LiuyaoDungThanAnalysisIR,
    LiuyaoDungThanSource,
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
    f_rel = _check_focus(focus_relative)
    tgt: LiuyaoFocusRelative = f_rel if f_rel is not None else "Thế"
    ax = load_liuyao_axiom()
    els = (
        list(branch_elements_vi) if branch_elements_vi is not None else list(ax.branch_elements_vi)
    )
    m_el = _EL_IDX[els[month_branch_index]]
    d_el = _EL_IDX[els[nhat_than_branch]]
    ax_s = ax.season_strength_labels

    if tgt == "Thế":
        match = [ln for ln in lines if ln.is_the]
    elif tgt == "Ứng":
        match = [ln for ln in lines if ln.is_ung]
    else:
        match = [ln for ln in lines if ln.relative_vi == tgt]

    prim: int | None = None
    nums: list[int] = []
    luong_hien = False
    if match:
        src: LiuyaoDungThanSource = "HEXAGRAM_LINE"
        nums = [ln.line_number for ln in match]
        luong_hien = len(match) > 1

        def _rank(ln: LiuyaoLineIR) -> tuple[int, int]:
            score = (
                (0 if ln.is_moving else 16)
                + (0 if ln.is_the else (4 if ln.is_ung else 8))
                + (
                    2
                    if (
                        ln.nguyet_pha_status == "NGUYET_PHA_BROKEN"
                        or ln.is_nhat_pha
                        or ln.tuan_khong_kind == "CHAN_KHONG"
                    )
                    else 0
                )
                + (0 if (len(ax_s) >= 2 and ln.season_strength in (ax_s[0], ax_s[1])) else 1)
            )
            return (score, ln.line_number)

        top = min(match, key=_rank)
        prim = top.line_number
        d_el_vi = top.element_vi
    else:
        diff = _RELS_DIFF.index(tgt) if tgt in _RELS_DIFF else 0
        t_el = (_EL_IDX[primary_hexagram.house_element_vi] + diff) % 5
        d_el_vi = ELEMENTS_VI[t_el]
        if m_el == t_el or d_el == t_el:
            src = "NHAT_NGUYET"
        else:
            src = "PHUC_THAN"
            prim = next((p.line_number for p in phuc_than if p.missing_relative_vi == tgt), None)

    ed = _EL_IDX[d_el_vi]
    h_el = primary_hexagram.house_element_vi
    de, ne, ke, ce = (
        ELEMENTS_VI[ed],
        ELEMENTS_VI[(ed + 4) % 5],
        ELEMENTS_VI[(ed + 3) % 5],
        ELEMENTS_VI[(ed + 2) % 5],
    )
    return LiuyaoDungThanAnalysisIR(
        focus_relative=f_rel,
        effective_target_vi=tgt,
        dung_than_source=src,
        primary_dung_than_line=prim,
        dung_than_line_numbers=nums,
        is_luong_hien=luong_hien,
        dung_than_element_vi=de,
        nguyen_than_element_vi=ne,
        ky_than_element_vi=ke,
        cuu_than_element_vi=ce,
        dung_than_relative_vi=compute_liuyao_relative_vi(h_el, de),
        nguyen_than_relative_vi=compute_liuyao_relative_vi(h_el, ne),
        ky_than_relative_vi=compute_liuyao_relative_vi(h_el, ke),
        cuu_than_relative_vi=compute_liuyao_relative_vi(h_el, ce),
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
