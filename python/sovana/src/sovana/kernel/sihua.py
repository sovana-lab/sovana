"""Thin PyO3 wrapper for multi-layer Zi Wei Sihua & Bắc Phái Phi Tinh."""

from __future__ import annotations

import json
import re
from collections.abc import Sequence
from typing import Any, Literal

from sovana.geo_time.ephemeris import STEMS_VI, floor_mod
from sovana.geo_time.geo import strip_accents
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.data import load_ziwei_axiom
from sovana.kernel.models import (
    GengSihuaVariant,
    NhamSihuaVariant,
    SihuaTransform,
    ZiweiCentripetalTuHoaEntryIR,
    ZiweiChartIR,
    ZiweiDongHanEntryIR,
    ZiweiDongHanIR,
    ZiweiFlowRelation,
    ZiweiIncomingPhiTinhEntryIR,
    ZiweiLaiNhanCungIR,
    ZiweiLaiNhanTheDungIR,
    ZiweiLaiNhanTheDungTargetIR,
    ZiweiMultiLayerSihuaIR,
    ZiweiNhapKhoKind,
    ZiweiPalaceGroup,
    ZiweiPalaceIR,
    ZiweiPalaceTuHoaClass,
    ZiweiPalaceTuHoaIR,
    ZiweiPhiCungMatrixIR,
    ZiweiPhiTinhFlightIR,
    ZiweiSihuaPlacementIR,
    ZiweiSilo,
    ZiweiSongTuHoaKind,
    ZiweiTuHoaDirection,
    ZiweiTuHoaEntryIR,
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
_ROLE_VI: dict[ZiweiPalaceGroup, str] = {
    "LUC_NOI_CUNG": "Tự lực thành bại (Ngã cung chủ động)",
    "LUC_NGOAI_CUNG": "Nhờ ngoại duyên, quý nhân hoặc hoàn cảnh bên ngoài thúc đẩy",
}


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


def _has_star(pal: ZiweiPalaceIR, name: str) -> bool:
    return any(s.name == name for s in pal.major_stars) or any(
        s.name == name for s in pal.minor_stars
    )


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
            (p for p in chart.palaces if _has_star(p, star_name)), chart.palaces[chart.menh_branch]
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
    entries: list[ZiweiDongHanEntryIR] = []
    for idx in range(end_age):
        age = idx + 1
        b = floor_mod(chart.menh_branch + _DONG_HAN_OFFSET.get(age, 0), 12)
        pal = chart.palaces[b]
        entries.append(
            ZiweiDongHanEntryIR(
                nominal_age=age,
                year=lunar_birth_year + idx,
                branch_index=b,
                branch_vi=pal.branch_vi,
                palace_name=pal.palace_name,
                stem_index=pal.stem_index,
                stem_vi=pal.stem_vi,
            )
        )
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
    b = floor_mod(int(branch_index), 12)
    pal = chart.palaces[b]
    opp = chart.palaces[(b + 6) % 12]
    tup = get_sihua_tuple_by_stem(pal.stem_index, chart.silo, geng_variant, nham_variant)
    opp_tup = get_sihua_tuple_by_stem(opp.stem_index, chart.silo, geng_variant, nham_variant)
    self_t: list[ZiweiTuHoaEntryIR] = []
    opp_out: list[ZiweiTuHoaEntryIR] = []
    centri: list[ZiweiCentripetalTuHoaEntryIR] = []
    for i in range(4):
        tr, st, os_star = _SIHUA[i], tup[i], opp_tup[i]
        ly_dir: ZiweiTuHoaDirection = "LY_TAM"
        ht_dir: ZiweiTuHoaDirection = "HUONG_TAM"
        if _has_star(pal, st):
            self_t.append(
                ZiweiTuHoaEntryIR(
                    transform=tr,
                    star_name=st,
                    kind="TU_HOA_BAN_CUNG",
                    tu_hoa_direction=ly_dir,
                    target_branch_index=pal.branch_index,
                    target_branch_vi=pal.branch_vi,
                    target_palace_name=pal.palace_name,
                )
            )
        elif _has_star(opp, st):
            opp_out.append(
                ZiweiTuHoaEntryIR(
                    transform=tr,
                    star_name=st,
                    kind="HOA_XUAT_DOI_CUNG",
                    tu_hoa_direction=ht_dir,
                    target_branch_index=opp.branch_index,
                    target_branch_vi=opp.branch_vi,
                    target_palace_name=opp.palace_name,
                )
            )
        if _has_star(pal, os_star):
            centri.append(
                ZiweiCentripetalTuHoaEntryIR(
                    transform=tr,
                    star_name=os_star,
                    kind="TU_HOA_HUONG_TAM",
                    tu_hoa_direction=ht_dir,
                    target_branch_index=pal.branch_index,
                    target_branch_vi=pal.branch_vi,
                    target_palace_name=pal.palace_name,
                    source_branch_index=opp.branch_index,
                    source_branch_vi=opp.branch_vi,
                    source_palace_name=opp.palace_name,
                )
            )
    lc, hc = len(self_t), len(centri)
    song: ZiweiSongTuHoaKind = (
        "LY_TAM_VA_HUONG_TAM"
        if (lc >= 1 and hc >= 1)
        else "SONG_LY_TAM"
        if lc >= 2
        else "SONG_HUONG_TAM"
        if hc >= 2
        else "NONE"
    )
    has_song = song != "NONE"
    cls: ZiweiPalaceTuHoaClass = (
        "SONG_TU_HOA"
        if has_song
        else ("LY_TAM" if lc == 1 else ("HUONG_TAM" if hc == 1 else "NONE"))
    )
    return ZiweiPalaceTuHoaIR(
        branch_index=pal.branch_index,
        branch_vi=pal.branch_vi,
        stem_index=pal.stem_index,
        stem_vi=pal.stem_vi,
        palace_name=pal.palace_name,
        self_transforms=self_t,
        opposite_outward_transforms=opp_out,
        centripetal_transforms=centri,
        tu_hoa_class=cls,
        has_song_tu_hoa=has_song,
        song_tu_hoa_kind=song,
    )


def _build_flights(
    chart: ZiweiChartIR,
    src_b: int,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
    by_br: Sequence[ZiweiPalaceTuHoaIR],
) -> list[ZiweiPhiTinhFlightIR]:
    src = chart.palaces[src_b]
    flights: list[ZiweiPhiTinhFlightIR] = []
    for pl in resolve_sihua_placements(chart, src.stem_index, gv, nv):
        tgt = pl.branch_index
        t_pal = chart.palaces[tgt]
        opp_b = (tgt + 6) % 12
        opp = chart.palaces[opp_b]
        d = floor_mod(tgt - src_b, 12)
        flow: ZiweiFlowRelation = (
            "SELF_PALACE"
            if d == 0
            else ("OPPOSITE_PALACE" if d == 6 else ("TAM_HOP" if d in (4, 8) else "OTHER"))
        )
        is_ky = pl.transform == "Hóa Kỵ"
        in_tm, in_dt = (tgt % 3 == 1), (t_pal.palace_name == "Điền Trạch")
        is_nk = in_tm or in_dt
        nk_kind: ZiweiNhapKhoKind = (
            "BOTH"
            if (in_tm and in_dt)
            else ("TU_MO_BRANCH" if in_tm else ("DIEN_TRACH_KHO" if in_dt else "NONE"))
        )
        leaking = bool(
            is_nk
            and any(
                t.star_name == pl.star_name or t.transform == pl.transform
                for t in by_br[tgt].self_transforms
            )
        )
        flights.append(
            ZiweiPhiTinhFlightIR(
                from_branch_index=src.branch_index,
                from_branch_vi=src.branch_vi,
                from_stem_index=src.stem_index,
                from_stem_vi=src.stem_vi,
                from_palace_name=src.palace_name,
                transform=pl.transform,
                star_name=pl.star_name,
                target_branch_index=tgt,
                target_branch_vi=t_pal.branch_vi,
                target_palace_name=t_pal.palace_name,
                opposite_branch_index=opp_b,
                opposite_branch_vi=opp.branch_vi,
                opposite_palace_name=opp.palace_name,
                flow_relation=flow,
                is_self_transform=(tgt == src_b),
                is_xung_menh=(is_ky and opp_b == chart.menh_branch),
                is_xung_doi_cung=(is_ky and tgt == (src_b + 6) % 12),
                is_nhap_menh=(is_ky and tgt == chart.menh_branch),
                is_nhap_kho=is_nk,
                nhap_kho_kind=nk_kind,
                is_kho_leaking=leaking,
            )
        )
    return flights


def build_phi_cung_matrix(
    chart: ZiweiChartIR,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
) -> ZiweiPhiCungMatrixIR:
    by_br = (
        list(tu_hoa_by_branch)
        if tu_hoa_by_branch is not None
        else [detect_palace_tu_hoa(chart, b, geng_variant, nham_variant) for b in range(12)]
    )
    outbound: list[list[ZiweiPhiTinhFlightIR]] = []
    inbound: list[list[ZiweiIncomingPhiTinhEntryIR]] = [[] for _ in range(12)]
    mat: list[list[list[ZiweiPhiTinhFlightIR]]] = [[[] for _ in range(12)] for _ in range(12)]
    for sb in range(12):
        fls = _build_flights(chart, sb, geng_variant, nham_variant, by_br)
        outbound.append(fls)
        src = chart.palaces[sb]
        for fl in fls:
            mat[sb][fl.target_branch_index].append(fl)
            for tgt_b, rel in (
                (fl.target_branch_index, "NHAP_CUNG"),
                (fl.opposite_branch_index, "XUNG_CHIEU"),
            ):
                if tgt_b != sb:
                    r_lit: Literal["NHAP_CUNG", "XUNG_CHIEU"] = (
                        "NHAP_CUNG" if rel == "NHAP_CUNG" else "XUNG_CHIEU"
                    )
                    inbound[tgt_b].append(
                        ZiweiIncomingPhiTinhEntryIR(
                            from_branch_index=src.branch_index,
                            from_branch_vi=src.branch_vi,
                            from_stem_index=src.stem_index,
                            from_stem_vi=src.stem_vi,
                            from_palace_name=src.palace_name,
                            transform=fl.transform,
                            star_name=fl.star_name,
                            relation=r_lit,
                            landing_branch_index=fl.target_branch_index,
                            landing_branch_vi=fl.target_branch_vi,
                            landing_palace_name=fl.target_palace_name,
                            is_xung_menh=fl.is_xung_menh,
                            is_xung_doi_cung=fl.is_xung_doi_cung,
                            is_nhap_kho=fl.is_nhap_kho,
                        )
                    )
    return ZiweiPhiCungMatrixIR(
        outbound_by_branch=outbound, inbound_by_branch=inbound, matrix12x12=mat
    )


def resolve_lai_nhan_cung(
    chart: ZiweiChartIR,
    year_stem_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
    outbound_by_branch: Sequence[Sequence[ZiweiPhiTinhFlightIR]] | None = None,
) -> ZiweiLaiNhanCungIR:
    ys = floor_mod(int(year_stem_index), 10)
    match = [p.branch_index for p in chart.palaces if p.stem_index == ys]
    pb = next((b for b in match if b >= 2), match[0] if match else chart.menh_branch)
    pal = chart.palaces[pb]
    pg = get_palace_group(pal.palace_name)
    by_br = (
        list(tu_hoa_by_branch)
        if tu_hoa_by_branch is not None
        else [detect_palace_tu_hoa(chart, b, geng_variant, nham_variant) for b in range(12)]
    )
    th = by_br[pb]
    fls = (
        list(outbound_by_branch[pb])
        if outbound_by_branch is not None
        else _build_flights(chart, pb, geng_variant, nham_variant, by_br)
    )
    has_ly, has_ht = bool(th.self_transforms), bool(th.centripetal_transforms)
    is_tu = has_ly or has_ht
    noi = ngoai = 0
    targets: list[ZiweiLaiNhanTheDungTargetIR] = []
    for fl in fls:
        tpg = get_palace_group(fl.target_palace_name)
        if tpg == "LUC_NOI_CUNG":
            noi += 1
        else:
            ngoai += 1
        targets.append(
            ZiweiLaiNhanTheDungTargetIR(
                transform=fl.transform,
                star_name=fl.star_name,
                target_branch_index=fl.target_branch_index,
                target_branch_vi=fl.target_branch_vi,
                target_palace_name=fl.target_palace_name,
                target_palace_group=tpg,
                opposite_branch_index=fl.opposite_branch_index,
                opposite_palace_name=fl.opposite_palace_name,
                is_self_transform=fl.is_self_transform,
                is_xung_menh=fl.is_xung_menh,
                is_xung_doi_cung=fl.is_xung_doi_cung,
                is_nhap_kho=fl.is_nhap_kho,
            )
        )
    the_role = _ROLE_VI[pg]
    if chart.silo == "bac-phai-phi-tinh":
        meta = load_ziwei_axiom("bac-phai-phi-tinh").phi_tinh_meta
        if meta and pg in meta.the_role_vi:
            the_role = meta.the_role_vi[pg]
    pg_lbl = "Lục Nội / Ngã Cung" if pg == "LUC_NOI_CUNG" else "Lục Ngoại / Tha Cung"
    suffix = " (có Tự Hóa trên trục Thể)" if is_tu else ""
    return ZiweiLaiNhanCungIR(
        stem_index=ys,
        stem_vi=STEMS_VI[ys],
        primary_branch_index=pb,
        primary_branch_vi=pal.branch_vi,
        primary_palace_name=pal.palace_name,
        all_matching_branches=match,
        palace_group=pg,
        flights=fls,
        has_ly_tam_on_lai_nhan=has_ly,
        has_huong_tam_on_lai_nhan=has_ht,
        is_tu_hoa_on_lai_nhan=is_tu,
        tu_hoa_class=th.tu_hoa_class,
        the_dung=ZiweiLaiNhanTheDungIR(
            the_palace_name=pal.palace_name,
            the_palace_group=pg,
            the_role_vi=the_role,
            dung_targets=targets,
            noi_cung_flight_count=noi,
            ngoai_cung_flight_count=ngoai,
            summary_vi=(
                f"Lai Nhân Cung tại {pal.palace_name} ({pg_lbl}): "
                f"{noi} hóa nhập Lục Nội, {ngoai} hóa nhập Lục Ngoại{suffix}."
            ),
        ),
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
