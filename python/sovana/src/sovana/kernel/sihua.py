"""Thin PyO3 wrapper for multi-layer Zi Wei Sihua & Bắc Phái Phi Tinh."""

from __future__ import annotations

import json
import re
from collections.abc import Sequence
from typing import Any

from sovana.geo_time.ephemeris import floor_mod
from sovana.geo_time.geo import strip_accents
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.data import load_ziwei_axiom
from sovana.kernel.models import (
    GengSihuaVariant,
    NhamSihuaVariant,
    SihuaTransform,
    ZiweiChartIR,
    ZiweiDongHanEntryIR,
    ZiweiDongHanIR,
    ZiweiLaiNhanCungIR,
    ZiweiMultiLayerSihuaIR,
    ZiweiPalaceGroup,
    ZiweiPalaceIR,
    ZiweiPalaceTuHoaIR,
    ZiweiPhiCungMatrixIR,
    ZiweiPhiTinhFlightIR,
    ZiweiSihuaPlacementIR,
    ZiweiSilo,
)
from sovana.rust_bridge import get_rust_engine, to_rust_json

_SIHUA: tuple[SihuaTransform, ...] = ("Hóa Lộc", "Hóa Quyền", "Hóa Khoa", "Hóa Kỵ")
_PALACE_NAMES = (
    "Mệnh",
    "Huynh Đệ",
    "Phu Thê",
    "Tử Tức",
    "Tài Bạch",
    "Tật Ách",
    "Thiên Di",
    "Nô Bộc",
    "Quan Lộc",
    "Điền Trạch",
    "Phúc Đức",
    "Phụ Mẫu",
    "Thân",
)
_LUC_NOI = frozenset(("Mệnh", "Tài Bạch", "Tật Ách", "Quan Lộc", "Điền Trạch", "Phúc Đức"))
_CANON_MAP: dict[str, str] = {"giao huu": "Nô Bộc"}
for _p in _PALACE_NAMES:
    _CANON_MAP[_p] = _p
    _CANON_MAP[strip_accents(_p).lower()] = _p

_GENG_VARIANTS: dict[str, tuple[str, str]] = {
    "duong-vu-am-dong": ("Thái Âm", "Thiên Đồng"),
    "duong-vu-dong-am": ("Thiên Đồng", "Thái Âm"),
    "duong-vu-phu-dong": ("Thiên Phủ", "Thiên Đồng"),
    "duong-vu-phu-tuong": ("Thiên Phủ", "Thiên Tướng"),
    "duong-vu-dong-tuong": ("Thiên Đồng", "Thiên Tướng"),
}
_NHAM_VARIANTS: dict[str, str] = {
    "luong-tu-ta-vu": "Tả Phù",
    "luong-tu-phu-vu": "Thiên Phủ",
}
_DONG_HAN_OFFSET = {1: 0, 2: 4, 3: 5, 4: 2, 5: 7}


def normalize_palace_key(name: str) -> str:
    t = name.strip()
    if t in _CANON_MAP:
        return _CANON_MAP[t]
    key = re.sub(r"\s+", " ", strip_accents(t).lower())
    return _CANON_MAP.get(key, t)


def find_ziwei_palace(ziwei: ZiweiChartIR, palace_query: str) -> ZiweiPalaceIR | None:
    t = normalize_palace_key(palace_query)
    if t == "Thân":
        return next(
            (p for p in ziwei.palaces if p.is_than or p.branch_index == ziwei.than_branch), None
        )
    return next((p for p in ziwei.palaces if normalize_palace_key(p.palace_name) == t), None)


def get_palace_group(palace_name: str) -> ZiweiPalaceGroup:
    return "LUC_NOI_CUNG" if normalize_palace_key(palace_name) in _LUC_NOI else "LUC_NGOAI_CUNG"


def get_sihua_tuple_by_stem(
    stem_index: int,
    silo: ZiweiSilo,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
) -> tuple[str, str, str, str]:
    s = floor_mod(int(stem_index), 10)
    if s == 6 and geng_variant != "default":
        if geng_variant not in _GENG_VARIANTS:
            raise ValueError(f"Unknown Geng Sihua variant: {geng_variant}")
        k, ky = _GENG_VARIANTS[geng_variant]
        return ("Thái Dương", "Vũ Khúc", k, ky)
    if s == 8 and nham_variant != "default":
        if nham_variant not in _NHAM_VARIANTS:
            raise ValueError(f"Unknown Nham Sihua variant: {nham_variant}")
        return ("Thiên Lương", "Tử Vi", _NHAM_VARIANTS[nham_variant], "Vũ Khúc")
    t = load_ziwei_axiom(silo).sihua_by_stem[str(s)]
    return (t[0], t[1], t[2], t[3])


def get_luu_nguyet_stem_index(
    year_stem_index: int,
    lunar_month: int,
    *,
    is_leap_month: bool = False,
    lunar_day: int = 1,
    next_year_stem_index: int | None = None,
) -> int:
    opts: dict[str, Any] = {"isLeapMonth": is_leap_month, "lunarDay": lunar_day}
    if next_year_stem_index is not None:
        opts["nextYearStemIndex"] = next_year_stem_index
    payload = {
        "yearStemIndex": int(year_stem_index),
        "lunarMonth": int(lunar_month),
        "options": opts,
    }
    return int(json.loads(get_rust_engine().get_luu_nguyet_stem_index(to_rust_json(payload))))


def get_luu_thoi_stem_index(day_stem_index: int, hour_branch: int) -> int:
    payload = {"dayStemIndex": int(day_stem_index), "hourBranch": int(hour_branch)}
    return int(json.loads(get_rust_engine().get_luu_thoi_stem_index(to_rust_json(payload))))


def resolve_sihua_placements(
    chart: ZiweiChartIR,
    stem_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
) -> list[ZiweiSihuaPlacementIR]:
    tup = get_sihua_tuple_by_stem(stem_index, chart.silo, geng_variant, nham_variant)
    out: list[ZiweiSihuaPlacementIR] = []
    for i, star_name in enumerate(tup):
        host = next(
            (
                p
                for p in chart.palaces
                if any(s.name == star_name for s in p.major_stars)
                or any(s.name == star_name for s in p.minor_stars)
            ),
            chart.palaces[chart.menh_branch],
        )
        out.append(
            ZiweiSihuaPlacementIR(
                transform=_SIHUA[i],
                star_name=star_name,
                branch_index=host.branch_index,
                branch_vi=host.branch_vi,
                palace_name=host.palace_name,
            )
        )
    return out


def resolve_dong_han(
    chart: ZiweiChartIR,
    lunar_birth_year: int,
    target_year: int | None = None,
) -> ZiweiDongHanIR:
    end_age = max(0, chart.cuc_number - 1)
    if end_age < 1:
        return ZiweiDongHanIR(
            has_dong_han=False,
            start_age=1,
            end_age=0,
            entries=[],
            is_target_year_in_dong_han=False,
            active_entry=None,
        )
    entries = [
        ZiweiDongHanEntryIR(
            nominal_age=idx + 1,
            year=lunar_birth_year + idx,
            branch_index=(b := floor_mod(chart.menh_branch + _DONG_HAN_OFFSET.get(idx + 1, 0), 12)),
            branch_vi=chart.palaces[b].branch_vi,
            palace_name=chart.palaces[b].palace_name,
            stem_index=chart.palaces[b].stem_index,
            stem_vi=chart.palaces[b].stem_vi,
        )
        for idx in range(end_age)
    ]
    ty = (
        target_year
        if target_year is not None
        else (chart.luu_nien.target_year if chart.luu_nien else None)
    )
    active = next(
        (e for e in entries if ty is not None and e.nominal_age == int(ty) - lunar_birth_year + 1),
        None,
    )
    return ZiweiDongHanIR(
        has_dong_han=bool(entries),
        start_age=1,
        end_age=end_age,
        entries=entries,
        is_target_year_in_dong_han=active is not None,
        active_entry=active,
    )


def detect_palace_tu_hoa(
    chart: ZiweiChartIR,
    branch_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
) -> ZiweiPalaceTuHoaIR:
    payload = {
        "chart": chart,
        "branchIndex": int(branch_index),
        "gengVariant": geng_variant,
        "nhamVariant": nham_variant,
    }
    return ZiweiPalaceTuHoaIR.model_validate_json(
        get_rust_engine().detect_palace_tu_hoa(to_rust_json(payload))
    )


def build_phi_cung_matrix(
    chart: ZiweiChartIR,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
) -> ZiweiPhiCungMatrixIR:
    _ = tu_hoa_by_branch
    payload = {"chart": chart, "gengVariant": geng_variant, "nhamVariant": nham_variant}
    return ZiweiPhiCungMatrixIR.model_validate_json(
        get_rust_engine().build_phi_cung_matrix(to_rust_json(payload))
    )


def resolve_lai_nhan_cung(
    chart: ZiweiChartIR,
    year_stem_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
    outbound_by_branch: Sequence[Sequence[ZiweiPhiTinhFlightIR]] | None = None,
) -> ZiweiLaiNhanCungIR:
    _ = (tu_hoa_by_branch, outbound_by_branch)
    payload = {
        "chart": chart,
        "yearStemIndex": int(year_stem_index),
        "gengVariant": geng_variant,
        "nhamVariant": nham_variant,
    }
    return ZiweiLaiNhanCungIR.model_validate_json(
        get_rust_engine().resolve_lai_nhan_cung(to_rust_json(payload))
    )


def analyze_ziwei_multi_layer_sihua(
    chart: ZiweiChartIR,
    temporal: NormalizedBirthTemporal,
    *,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    target_year: int | None = None,
    inquiry_day_stem_index: int | None = None,
    inquiry_hour_branch: int | None = None,
) -> ZiweiMultiLayerSihuaIR:
    opts: dict[str, Any] = {"gengVariant": geng_variant, "nhamVariant": nham_variant}
    if target_year is not None:
        opts["targetYear"] = target_year
    if inquiry_day_stem_index is not None:
        opts["inquiryDayStemIndex"] = inquiry_day_stem_index
    if inquiry_hour_branch is not None:
        opts["inquiryHourBranch"] = inquiry_hour_branch
    payload = {"chart": chart, "temporal": temporal, "options": opts}
    return ZiweiMultiLayerSihuaIR.model_validate_json(
        get_rust_engine().analyze_ziwei_multi_layer_sihua(to_rust_json(payload))
    )
