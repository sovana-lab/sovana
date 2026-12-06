"""Multi-Layer Si Hua, Phi Cung 12x12 Matrix, Tự Hóa, and Lai Nhân Cung."""

from __future__ import annotations

from collections.abc import Sequence
from typing import cast

from sovana.geo_time.ephemeris import BRANCHES_VI, STEMS_VI, floor_mod
from sovana.geo_time.geo import strip_accents
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.data import load_ziwei_axiom
from sovana.kernel.models import (
    GengSihuaVariant,
    NhamSihuaVariant,
    SihuaTransform,
    ZiweiCentripetalTuHoaEntryIR,
    ZiweiChartIR,
    ZiweiDaiHanSihuaIR,
    ZiweiDongHanEntryIR,
    ZiweiDongHanIR,
    ZiweiFlowRelation,
    ZiweiIncomingPhiTinhEntryIR,
    ZiweiLaiNhanCungIR,
    ZiweiLaiNhanTheDungIR,
    ZiweiLaiNhanTheDungTargetIR,
    ZiweiLuuNguyetSihuaIR,
    ZiweiLuuNhatSihuaIR,
    ZiweiLuuThoiSihuaIR,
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
    ZiweiTuHoaEntryKind,
)

_SIHUA_TRANSFORMS: tuple[SihuaTransform, SihuaTransform, SihuaTransform, SihuaTransform] = (
    "Hóa Lộc",
    "Hóa Quyền",
    "Hóa Khoa",
    "Hóa Kỵ",
)

_GENG_VARIANT_TUPLES: dict[str, tuple[str, str, str, str]] = {
    "duong-vu-am-dong": ("Thái Dương", "Vũ Khúc", "Thái Âm", "Thiên Đồng"),
    "duong-vu-dong-am": ("Thái Dương", "Vũ Khúc", "Thiên Đồng", "Thái Âm"),
    "duong-vu-phu-dong": ("Thái Dương", "Vũ Khúc", "Thiên Phủ", "Thiên Đồng"),
    "duong-vu-phu-tuong": ("Thái Dương", "Vũ Khúc", "Thiên Phủ", "Thiên Tướng"),
    "duong-vu-dong-tuong": ("Thái Dương", "Vũ Khúc", "Thiên Đồng", "Thiên Tướng"),
}

_NHAM_VARIANT_TUPLES: dict[str, tuple[str, str, str, str]] = {
    "luong-tu-ta-vu": ("Thiên Lương", "Tử Vi", "Tả Phụ", "Vũ Khúc"),
    "luong-tu-phu-vu": ("Thiên Lương", "Tử Vi", "Thiên Phủ", "Vũ Khúc"),
}

_LUC_NOI_PALACES = frozenset(
    {"Mệnh", "Tài Bạch", "Tật Ách", "Quan Lộc", "Điền Trạch", "Phúc Đức"}
)

_THE_ROLE_VI: dict[ZiweiPalaceGroup, str] = {
    "LUC_NOI_CUNG": "Tự lập nội lực (Lục Nội / Ngã Cung)",
    "LUC_NGOAI_CUNG": "Nhân duyên ngoại cảnh (Lục Ngoại / Tha Cung)",
}

_DONG_HAN_MING_OFFSETS: dict[int, int] = {
    1: 0,
    2: -4,
    3: -5,
    4: -2,
    5: 2,
}


_PALACE_NAMES: tuple[str, ...] = (
    "Mệnh",
    "Phụ Mẫu",
    "Phúc Đức",
    "Điền Trạch",
    "Quan Lộc",
    "Nô Bộc",
    "Thiên Di",
    "Tật Ách",
    "Tài Bạch",
    "Tử Tức",
    "Phu Thê",
    "Huynh Đệ",
    "Thân",
)
_PALACE_CANON: dict[str, str] = {"giao huu": "Nô Bộc"}
for _p in _PALACE_NAMES:
    _PALACE_CANON[_p] = _p
    _PALACE_CANON[strip_accents(_p).lower()] = _p


def normalize_palace_key(name: str) -> str:
    t = name.strip()
    if t in _PALACE_CANON:
        return _PALACE_CANON[t]
    k = " ".join(strip_accents(t).lower().split())
    return _PALACE_CANON.get(k, t)


def find_ziwei_palace(ziwei: ZiweiChartIR, palace_query: str) -> ZiweiPalaceIR | None:
    target = normalize_palace_key(palace_query)
    if target == "Thân":
        return next(
            (p for p in ziwei.palaces if p.is_than or p.branch_index == ziwei.than_branch),
            None,
        )
    return next(
        (p for p in ziwei.palaces if normalize_palace_key(p.palace_name) == target),
        None,
    )


def get_palace_group(palace_name: str) -> ZiweiPalaceGroup:
    is_noi = normalize_palace_key(palace_name) in _LUC_NOI_PALACES
    return "LUC_NOI_CUNG" if is_noi else "LUC_NGOAI_CUNG"


def get_sihua_tuple_by_stem(
    stem_index: int,
    silo: ZiweiSilo,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
) -> tuple[str, str, str, str]:
    s = floor_mod(int(stem_index), 10)
    if s == 6 and geng_variant != "default":
        return _GENG_VARIANT_TUPLES[geng_variant]
    if s == 8 and nham_variant != "default":
        return _NHAM_VARIANT_TUPLES[nham_variant]
    return load_ziwei_axiom(silo).sihua_by_stem[str(s)]


def get_luu_nguyet_stem_index(
    year_stem_index: int,
    lunar_month: int,
    *,
    is_leap_month: bool = False,
    lunar_day: int = 1,
    next_year_stem_index: int | None = None,
) -> int:
    clamped_month = max(1, min(12, int(lunar_month)))
    effective_month = clamped_month
    effective_year_stem = floor_mod(int(year_stem_index), 10)

    if is_leap_month and int(lunar_day) > 15:
        if clamped_month >= 12:
            effective_month = 1
            effective_year_stem = (
                floor_mod(int(next_year_stem_index), 10)
                if next_year_stem_index is not None
                else floor_mod(effective_year_stem + 1, 10)
            )
        else:
            effective_month = clamped_month + 1

    return (((effective_year_stem % 5) * 2 + 2) % 10 + (effective_month - 1)) % 10


def get_luu_thoi_stem_index(day_stem_index: int, hour_branch: int) -> int:
    return ((floor_mod(int(day_stem_index), 10) % 5) * 2 + floor_mod(int(hour_branch), 12)) % 10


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
            (p for p in chart.palaces if _has_star(p, star_name)),
            chart.palaces[chart.menh_branch],
        )
        out.append(
            ZiweiSihuaPlacementIR(
                transform=_SIHUA_TRANSFORMS[i],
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
    end_age = max(0, int(chart.cuc_number) - 1)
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
    for age in range(1, end_age + 1):
        branch = floor_mod(chart.menh_branch + _DONG_HAN_MING_OFFSETS.get(age, 0), 12)
        pal = chart.palaces[branch]
        entries.append(
            ZiweiDongHanEntryIR(
                nominal_age=age,
                year=lunar_birth_year + age - 1,
                branch_index=branch,
                branch_vi=pal.branch_vi,
                palace_name=pal.palace_name,
                stem_index=pal.stem_index,
                stem_vi=pal.stem_vi,
            )
        )

    effective_target_year = (
        target_year
        if target_year is not None
        else (chart.luu_nien.target_year if chart.luu_nien is not None else None)
    )
    active_entry: ZiweiDongHanEntryIR | None = None
    if effective_target_year is not None:
        nominal_age = int(effective_target_year) - lunar_birth_year + 1
        active_entry = next((e for e in entries if e.nominal_age == nominal_age), None)

    return ZiweiDongHanIR(
        has_dong_han=len(entries) > 0,
        start_age=1,
        end_age=end_age,
        entries=entries,
        is_target_year_in_dong_han=active_entry is not None,
        active_entry=active_entry,
    )


def _mk_tu_entry(
    transform: SihuaTransform,
    star_name: str,
    kind: ZiweiTuHoaEntryKind,
    tu_hoa_direction: ZiweiTuHoaDirection,
    tgt: ZiweiPalaceIR,
) -> ZiweiTuHoaEntryIR:
    return ZiweiTuHoaEntryIR(
        transform=transform,
        star_name=star_name,
        kind=kind,
        tu_hoa_direction=tu_hoa_direction,
        target_branch_index=tgt.branch_index,
        target_branch_vi=tgt.branch_vi,
        target_palace_name=tgt.palace_name,
    )


def detect_palace_tu_hoa(
    chart: ZiweiChartIR,
    branch_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
) -> ZiweiPalaceTuHoaIR:
    b = floor_mod(int(branch_index), 12)
    palace = chart.palaces[b]
    opp_palace = chart.palaces[(b + 6) % 12]
    tup = get_sihua_tuple_by_stem(palace.stem_index, chart.silo, geng_variant, nham_variant)
    opp_tup = get_sihua_tuple_by_stem(
        opp_palace.stem_index, chart.silo, geng_variant, nham_variant
    )

    self_transforms: list[ZiweiTuHoaEntryIR] = []
    opposite_outward_transforms: list[ZiweiTuHoaEntryIR] = []
    centripetal_transforms: list[ZiweiCentripetalTuHoaEntryIR] = []

    for i in range(4):
        transform = _SIHUA_TRANSFORMS[i]
        star_name = tup[i]
        if _has_star(palace, star_name):
            self_transforms.append(
                _mk_tu_entry(transform, star_name, "TU_HOA_BAN_CUNG", "LY_TAM", palace)
            )
        elif _has_star(opp_palace, star_name):
            opposite_outward_transforms.append(
                _mk_tu_entry(transform, star_name, "HOA_XUAT_DOI_CUNG", "HUONG_TAM", opp_palace)
            )

        opp_star = opp_tup[i]
        if _has_star(palace, opp_star):
            centripetal_transforms.append(
                ZiweiCentripetalTuHoaEntryIR(
                    transform=transform,
                    star_name=opp_star,
                    kind="TU_HOA_HUONG_TAM",
                    tu_hoa_direction="HUONG_TAM",
                    target_branch_index=palace.branch_index,
                    target_branch_vi=palace.branch_vi,
                    target_palace_name=palace.palace_name,
                    source_branch_index=opp_palace.branch_index,
                    source_branch_vi=opp_palace.branch_vi,
                    source_palace_name=opp_palace.palace_name,
                )
            )

    ly_cnt = len(self_transforms)
    ht_cnt = len(centripetal_transforms)
    if ly_cnt >= 1 and ht_cnt >= 1:
        song_kind: ZiweiSongTuHoaKind = "LY_TAM_VA_HUONG_TAM"
    elif ly_cnt >= 2:
        song_kind = "SONG_LY_TAM"
    elif ht_cnt >= 2:
        song_kind = "SONG_HUONG_TAM"
    else:
        song_kind = "NONE"

    has_song = song_kind != "NONE"
    if has_song:
        tu_hoa_class: ZiweiPalaceTuHoaClass = "SONG_TU_HOA"
    elif ly_cnt == 1:
        tu_hoa_class = "LY_TAM"
    elif ht_cnt == 1:
        tu_hoa_class = "HUONG_TAM"
    else:
        tu_hoa_class = "NONE"

    return ZiweiPalaceTuHoaIR(
        branch_index=palace.branch_index,
        branch_vi=palace.branch_vi,
        stem_index=palace.stem_index,
        stem_vi=palace.stem_vi,
        palace_name=palace.palace_name,
        self_transforms=self_transforms,
        opposite_outward_transforms=opposite_outward_transforms,
        centripetal_transforms=centripetal_transforms,
        tu_hoa_class=tu_hoa_class,
        has_song_tu_hoa=has_song,
        song_tu_hoa_kind=song_kind,
    )


def _build_palace_flights(
    chart: ZiweiChartIR,
    src_branch: int,
    geng_variant: GengSihuaVariant,
    nham_variant: NhamSihuaVariant,
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
) -> list[ZiweiPhiTinhFlightIR]:
    src_palace = chart.palaces[src_branch]
    placements = resolve_sihua_placements(
        chart, src_palace.stem_index, geng_variant, nham_variant
    )
    out: list[ZiweiPhiTinhFlightIR] = []
    for pl in placements:
        tgt = pl.branch_index
        tgt_palace = chart.palaces[tgt]
        opp_branch = (tgt + 6) % 12
        opp_palace = chart.palaces[opp_branch]
        delta = floor_mod(tgt - src_branch, 12)
        if delta == 0:
            flow_relation: ZiweiFlowRelation = "SELF_PALACE"
        elif delta == 6:
            flow_relation = "OPPOSITE_PALACE"
        elif delta in (4, 8):
            flow_relation = "TAM_HOP"
        else:
            flow_relation = "OTHER"

        is_ky = pl.transform == "Hóa Kỵ"
        in_tu_mo = tgt % 3 == 1
        in_dien_trach = tgt_palace.palace_name == "Điền Trạch"
        is_nhap_kho = in_tu_mo or in_dien_trach
        if in_tu_mo and in_dien_trach:
            nhap_kho_kind: ZiweiNhapKhoKind = "BOTH"
        elif in_tu_mo:
            nhap_kho_kind = "TU_MO_BRANCH"
        elif in_dien_trach:
            nhap_kho_kind = "DIEN_TRACH_KHO"
        else:
            nhap_kho_kind = "NONE"

        is_kho_leaking = False
        if is_nhap_kho:
            tgt_th = (
                tu_hoa_by_branch[tgt]
                if tu_hoa_by_branch is not None
                else detect_palace_tu_hoa(chart, tgt, geng_variant, nham_variant)
            )
            is_kho_leaking = any(
                t.star_name == pl.star_name or t.transform == pl.transform
                for t in tgt_th.self_transforms
            )

        out.append(
            ZiweiPhiTinhFlightIR(
                from_branch_index=src_branch,
                from_branch_vi=src_palace.branch_vi,
                from_stem_index=src_palace.stem_index,
                from_stem_vi=src_palace.stem_vi,
                from_palace_name=src_palace.palace_name,
                transform=pl.transform,
                star_name=pl.star_name,
                target_branch_index=tgt,
                target_branch_vi=tgt_palace.branch_vi,
                target_palace_name=tgt_palace.palace_name,
                opposite_branch_index=opp_branch,
                opposite_branch_vi=opp_palace.branch_vi,
                opposite_palace_name=opp_palace.palace_name,
                flow_relation=flow_relation,
                is_self_transform=(tgt == src_branch),
                is_xung_menh=(is_ky and opp_branch == chart.menh_branch),
                is_xung_doi_cung=(is_ky and tgt == (src_branch + 6) % 12),
                is_nhap_menh=(is_ky and tgt == chart.menh_branch),
                is_nhap_kho=is_nhap_kho,
                nhap_kho_kind=nhap_kho_kind,
                is_kho_leaking=is_kho_leaking,
            )
        )
    return out


def build_phi_cung_matrix(
    chart: ZiweiChartIR,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
) -> ZiweiPhiCungMatrixIR:
    resolved_tu_hoa = (
        list(tu_hoa_by_branch)
        if tu_hoa_by_branch is not None
        else [detect_palace_tu_hoa(chart, b, geng_variant, nham_variant) for b in range(12)]
    )
    outbound_by_branch: list[list[ZiweiPhiTinhFlightIR]] = []
    inbound_by_branch: list[list[ZiweiIncomingPhiTinhEntryIR]] = [[] for _ in range(12)]
    matrix_12x12: list[list[list[ZiweiPhiTinhFlightIR]]] = [
        [[] for _ in range(12)] for _ in range(12)
    ]

    for src_branch in range(12):
        flights = _build_palace_flights(
            chart, src_branch, geng_variant, nham_variant, resolved_tu_hoa
        )
        outbound_by_branch.append(flights)
        for fl in flights:
            matrix_12x12[src_branch][fl.target_branch_index].append(fl)
            if fl.target_branch_index != src_branch:
                inbound_by_branch[fl.target_branch_index].append(
                    ZiweiIncomingPhiTinhEntryIR(
                        from_branch_index=fl.from_branch_index,
                        from_branch_vi=fl.from_branch_vi,
                        from_stem_index=fl.from_stem_index,
                        from_stem_vi=fl.from_stem_vi,
                        from_palace_name=fl.from_palace_name,
                        transform=fl.transform,
                        star_name=fl.star_name,
                        relation="NHAP_CUNG",
                        landing_branch_index=fl.target_branch_index,
                        landing_branch_vi=fl.target_branch_vi,
                        landing_palace_name=fl.target_palace_name,
                        is_xung_menh=fl.is_xung_menh,
                        is_xung_doi_cung=fl.is_xung_doi_cung,
                        is_nhap_kho=fl.is_nhap_kho,
                    )
                )
            if fl.opposite_branch_index != src_branch:
                inbound_by_branch[fl.opposite_branch_index].append(
                    ZiweiIncomingPhiTinhEntryIR(
                        from_branch_index=fl.from_branch_index,
                        from_branch_vi=fl.from_branch_vi,
                        from_stem_index=fl.from_stem_index,
                        from_stem_vi=fl.from_stem_vi,
                        from_palace_name=fl.from_palace_name,
                        transform=fl.transform,
                        star_name=fl.star_name,
                        relation="XUNG_CHIEU",
                        landing_branch_index=fl.target_branch_index,
                        landing_branch_vi=fl.target_branch_vi,
                        landing_palace_name=fl.target_palace_name,
                        is_xung_menh=fl.is_xung_menh,
                        is_xung_doi_cung=fl.is_xung_doi_cung,
                        is_nhap_kho=fl.is_nhap_kho,
                    )
                )

    return ZiweiPhiCungMatrixIR(
        outbound_by_branch=outbound_by_branch,
        inbound_by_branch=inbound_by_branch,
        matrix12x12=matrix_12x12,
    )


def _get_lai_nhan_primary_branch(
    chart: ZiweiChartIR, year_stem_index: int
) -> tuple[int, list[int], int]:
    y_stem = floor_mod(int(year_stem_index), 10)
    matching_branches = [p.branch_index for p in chart.palaces if p.stem_index == y_stem]
    primary_branch = next(
        (b for b in matching_branches if b >= 2),
        matching_branches[0] if matching_branches else chart.menh_branch,
    )
    return y_stem, matching_branches, primary_branch


def resolve_lai_nhan_cung(
    chart: ZiweiChartIR,
    year_stem_index: int,
    geng_variant: GengSihuaVariant = "default",
    nham_variant: NhamSihuaVariant = "default",
    tu_hoa_by_branch: Sequence[ZiweiPalaceTuHoaIR] | None = None,
    outbound_by_branch: Sequence[Sequence[ZiweiPhiTinhFlightIR]] | None = None,
) -> ZiweiLaiNhanCungIR:
    y_stem, matching_branches, primary_branch = _get_lai_nhan_primary_branch(
        chart, year_stem_index
    )
    pal = chart.palaces[primary_branch]
    palace_group = get_palace_group(pal.palace_name)
    tu_hoa = (
        tu_hoa_by_branch[primary_branch]
        if tu_hoa_by_branch is not None
        else detect_palace_tu_hoa(chart, primary_branch, geng_variant, nham_variant)
    )
    flights = (
        list(outbound_by_branch[primary_branch])
        if outbound_by_branch is not None
        else _build_palace_flights(
            chart, primary_branch, geng_variant, nham_variant, tu_hoa_by_branch
        )
    )

    has_ly_tam = len(tu_hoa.self_transforms) > 0
    has_huong_tam = len(tu_hoa.centripetal_transforms) > 0
    is_tu_hoa = has_ly_tam or has_huong_tam

    noi_count = 0
    ngoai_count = 0
    dung_targets: list[ZiweiLaiNhanTheDungTargetIR] = []
    for fl in flights:
        t_group = get_palace_group(fl.target_palace_name)
        if t_group == "LUC_NOI_CUNG":
            noi_count += 1
        else:
            ngoai_count += 1
        dung_targets.append(
            ZiweiLaiNhanTheDungTargetIR(
                transform=fl.transform,
                star_name=fl.star_name,
                target_branch_index=fl.target_branch_index,
                target_branch_vi=fl.target_branch_vi,
                target_palace_name=fl.target_palace_name,
                target_palace_group=t_group,
                opposite_branch_index=fl.opposite_branch_index,
                opposite_palace_name=fl.opposite_palace_name,
                is_self_transform=fl.is_self_transform,
                is_xung_menh=fl.is_xung_menh,
                is_xung_doi_cung=fl.is_xung_doi_cung,
                is_nhap_kho=fl.is_nhap_kho,
            )
        )

    the_role_vi = _THE_ROLE_VI[palace_group]
    if chart.silo == "bac-phai-phi-tinh":
        meta = load_ziwei_axiom("bac-phai-phi-tinh").phi_tinh_meta
        if meta is not None and palace_group in meta.the_role_vi:
            the_role_vi = meta.the_role_vi[palace_group]

    group_label = (
        "Lục Nội / Ngã Cung" if palace_group == "LUC_NOI_CUNG" else "Lục Ngoại / Tha Cung"
    )
    tu_hoa_suffix = " (có Tự Hóa trên trục Thể)" if is_tu_hoa else ""
    summary_vi = (
        f"Lai Nhân Cung tại {pal.palace_name} ({group_label}): "
        f"{noi_count} hóa nhập Lục Nội, {ngoai_count} hóa nhập Lục Ngoại{tu_hoa_suffix}."
    )

    return ZiweiLaiNhanCungIR(
        stem_index=y_stem,
        stem_vi=STEMS_VI[y_stem],
        primary_branch_index=primary_branch,
        primary_branch_vi=pal.branch_vi,
        primary_palace_name=pal.palace_name,
        all_matching_branches=matching_branches,
        palace_group=palace_group,
        flights=flights,
        has_ly_tam_on_lai_nhan=has_ly_tam,
        has_huong_tam_on_lai_nhan=has_huong_tam,
        is_tu_hoa_on_lai_nhan=is_tu_hoa,
        tu_hoa_class=tu_hoa.tu_hoa_class,
        the_dung=ZiweiLaiNhanTheDungIR(
            the_palace_name=pal.palace_name,
            the_palace_group=palace_group,
            the_role_vi=the_role_vi,
            dung_targets=dung_targets,
            noi_cung_flight_count=noi_count,
            ngoai_cung_flight_count=ngoai_count,
            summary_vi=summary_vi,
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
    y_stem = temporal.pillars.lunar_year_pillar.stem_index
    lunar_birth_year = temporal.lunar_active.lunar_year
    effective_target_year = (
        target_year
        if target_year is not None
        else (chart.luu_nien.target_year if chart.luu_nien is not None else None)
    )

    dong_han = resolve_dong_han(chart, lunar_birth_year, effective_target_year)
    ban_menh_sihua = resolve_sihua_placements(chart, y_stem, geng_variant, nham_variant)

    dai_han_sihua: ZiweiDaiHanSihuaIR | None = None
    luu_nien_sihua: list[ZiweiSihuaPlacementIR] = []
    luu_nguyet_sihua: list[ZiweiLuuNguyetSihuaIR] = []

    if effective_target_year is not None:
        nominal_age = int(effective_target_year) - lunar_birth_year + 1
        if dong_han.active_entry is not None:
            dh = dong_han.active_entry
            dai_han_sihua = ZiweiDaiHanSihuaIR(
                source_kind="DONG_HAN",
                palace_branch_index=dh.branch_index,
                palace_branch_vi=dh.branch_vi,
                palace_name=dh.palace_name,
                stem_index=dh.stem_index,
                stem_vi=dh.stem_vi,
                start_age=dh.nominal_age,
                end_age=dh.nominal_age,
                transforms=resolve_sihua_placements(
                    chart, dh.stem_index, geng_variant, nham_variant
                ),
            )
        else:
            dx_palace = next(
                (
                    p
                    for p in chart.palaces
                    if p.dai_han_start_age <= nominal_age <= p.dai_han_end_age
                ),
                None,
            )
            if (
                dx_palace is None
                and chart.luu_nien is not None
                and chart.luu_nien.active_dai_han_palace_branch is not None
            ):
                dx_palace = chart.palaces[chart.luu_nien.active_dai_han_palace_branch]
            if dx_palace is not None:
                dai_han_sihua = ZiweiDaiHanSihuaIR(
                    source_kind="DAI_HAN",
                    palace_branch_index=dx_palace.branch_index,
                    palace_branch_vi=dx_palace.branch_vi,
                    palace_name=dx_palace.palace_name,
                    stem_index=dx_palace.stem_index,
                    stem_vi=dx_palace.stem_vi,
                    start_age=dx_palace.dai_han_start_age,
                    end_age=dx_palace.dai_han_end_age,
                    transforms=resolve_sihua_placements(
                        chart, dx_palace.stem_index, geng_variant, nham_variant
                    ),
                )

        ty_stem = floor_mod(int(effective_target_year) - 4, 10)
        luu_nien_sihua = resolve_sihua_placements(chart, ty_stem, geng_variant, nham_variant)
        nguyet_entries = chart.luu_nien.nguyet_han if chart.luu_nien is not None else []
        for m in range(1, 13):
            m_stem = get_luu_nguyet_stem_index(ty_stem, m)
            nh = next((e for e in nguyet_entries if e.lunar_month == m), None)
            b_idx = (
                nh.branch_index
                if nh is not None
                else floor_mod(chart.menh_branch + (m - 1), 12)
            )
            pal = chart.palaces[b_idx]
            luu_nguyet_sihua.append(
                ZiweiLuuNguyetSihuaIR(
                    lunar_month=m,
                    stem_index=m_stem,
                    stem_vi=STEMS_VI[m_stem],
                    nguyet_han_branch_index=b_idx,
                    nguyet_han_branch_vi=pal.branch_vi,
                    nguyet_han_palace_name=pal.palace_name,
                    transforms=resolve_sihua_placements(
                        chart, m_stem, geng_variant, nham_variant
                    ),
                )
            )

    luu_nhat_sihua: ZiweiLuuNhatSihuaIR | None = None
    luu_thoi_sihua: ZiweiLuuThoiSihuaIR | None = None
    if inquiry_day_stem_index is not None:
        d_stem = floor_mod(int(inquiry_day_stem_index), 10)
        luu_nhat_sihua = ZiweiLuuNhatSihuaIR(
            stem_index=d_stem,
            stem_vi=STEMS_VI[d_stem],
            transforms=resolve_sihua_placements(chart, d_stem, geng_variant, nham_variant),
        )
        if inquiry_hour_branch is not None:
            h_branch = floor_mod(int(inquiry_hour_branch), 12)
            h_stem = get_luu_thoi_stem_index(d_stem, h_branch)
            luu_thoi_sihua = ZiweiLuuThoiSihuaIR(
                stem_index=h_stem,
                stem_vi=STEMS_VI[h_stem],
                hour_branch=h_branch,
                hour_branch_vi=BRANCHES_VI[h_branch],
                transforms=resolve_sihua_placements(chart, h_stem, geng_variant, nham_variant),
            )

    tu_hoa_by_branch = [
        detect_palace_tu_hoa(chart, b, geng_variant, nham_variant) for b in range(12)
    ]
    phi_matrix = build_phi_cung_matrix(
        chart, geng_variant, nham_variant, tu_hoa_by_branch
    )
    lai_nhan_cung = resolve_lai_nhan_cung(
        chart,
        y_stem,
        geng_variant,
        nham_variant,
        tu_hoa_by_branch,
        phi_matrix.outbound_by_branch,
    )

    return ZiweiMultiLayerSihuaIR(
        silo=cast(ZiweiSilo, chart.silo),
        geng_variant=geng_variant,
        nham_variant=nham_variant,
        lai_nhan_cung=lai_nhan_cung,
        dong_han=dong_han,
        ban_menh_sihua=ban_menh_sihua,
        dai_han_sihua=dai_han_sihua,
        luu_nien_sihua=luu_nien_sihua,
        luu_nguyet_sihua=luu_nguyet_sihua,
        luu_nhat_sihua=luu_nhat_sihua,
        luu_thoi_sihua=luu_thoi_sihua,
        tu_hoa_by_branch=tu_hoa_by_branch,
        incoming_phi_tinh_by_branch=phi_matrix.inbound_by_branch,
        outbound_phi_tinh_by_branch=phi_matrix.outbound_by_branch,
        phi_cung_matrix=phi_matrix.matrix12x12,
    )
