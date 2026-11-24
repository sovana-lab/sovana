"""Deterministic Finite-Ring (Z_10 x Z_12) Multi-Silo Ziwei Dou Shu engine."""

from __future__ import annotations

from sovana.geo_time.ephemeris import BRANCHES_VI, STEMS_VI, floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.data import load_bazi_axiom, load_ziwei_axiom
from sovana.kernel.models import (
    CucNumber,
    Direction,
    Gender,
    SihuaTransform,
    ZiweiChartIR,
    ZiweiLuuNienIR,
    ZiweiPalaceIR,
    ZiweiSilo,
    ZiweiStarCategory,
    ZiweiStarIR,
)

_CUC_NAME_BY_NUMBER: dict[CucNumber, str] = {
    2: "Thủy nhị cục",
    3: "Mộc tam cục",
    4: "Kim tứ cục",
    5: "Thổ ngũ cục",
    6: "Hỏa lục cục",
}

_SIHUA_LABELS: tuple[SihuaTransform, SihuaTransform, SihuaTransform, SihuaTransform] = (
    "Hóa Lộc",
    "Hóa Quyền",
    "Hóa Khoa",
    "Hóa Kỵ",
)

_TU_VI_OFFSETS: tuple[tuple[str, int], ...] = (
    ("Tử Vi", 0),
    ("Thiên Cơ", -1),
    ("Thái Dương", -3),
    ("Vũ Khúc", -4),
    ("Thiên Đồng", -5),
    ("Liêm Trinh", 4),
)

_THIEN_PHU_OFFSETS: tuple[tuple[str, int], ...] = (
    ("Thiên Phủ", 0),
    ("Thái Âm", 1),
    ("Tham Lang", 2),
    ("Cự Môn", 3),
    ("Thiên Tướng", 4),
    ("Thiên Lương", 5),
    ("Thất Sát", 6),
    ("Phá Quân", 10),
)


def sexagenary_index(stem_index: int, branch_index: int) -> int:
    return floor_mod(6 * stem_index - 5 * branch_index, 60)


def compare_code_point(a: str, b: str) -> int:
    return -1 if a < b else (1 if a > b else 0)


def _compute_hoa_linh_starts(y_branch: int) -> tuple[int, int]:
    if y_branch in (2, 6, 10):
        return (1, 3)
    if y_branch in (8, 0, 4):
        return (2, 10)
    if y_branch in (5, 9, 1):
        return (3, 10)
    return (9, 10)


def _compute_thien_ma_branch(y_branch: int) -> int:
    r = y_branch % 4
    if r == 2:
        return 8
    if r == 0:
        return 2
    if r == 1:
        return 11
    return 5


def cast_ziwei_chart(
    temporal: NormalizedBirthTemporal,
    gender: Gender,
    silo: ZiweiSilo,
    target_year: int | None = None,
) -> ZiweiChartIR:
    if gender not in ("male", "female"):
        raise ValueError(f"Invalid gender: {gender!r}")
    if silo not in ("nam-phai", "toan-thu"):
        raise ValueError(f"Invalid Ziwei silo: {silo!r}")

    axiom = load_ziwei_axiom(silo)
    bazi_axiom = load_bazi_axiom()

    m = temporal.lunar_active.effective_lunar_month
    d = temporal.lunar_active.lunar_day
    y_stem = temporal.pillars.lunar_year_pillar.stem_index
    y_branch = temporal.pillars.lunar_year_pillar.branch_index
    h_branch = temporal.true_solar_time.shichen_branch

    is_yang_stem = y_stem % 2 == 0
    direction: Direction = 1 if is_yang_stem == (gender == "male") else -1
    yin_yang_label_vi = f"{'Dương' if is_yang_stem else 'Âm'} {'Nam' if gender == 'male' else 'Nữ'}"

    menh_branch = floor_mod(2 + (m - 1) - h_branch, 12)
    than_branch = floor_mod(2 + (m - 1) + h_branch, 12)
    tiger_stem = ((y_stem % 5) * 2 + 2) % 10

    def palace_stem(b: int) -> int:
        return (tiger_stem + floor_mod(b - 2, 12)) % 10

    menh_sex_idx = sexagenary_index(palace_stem(menh_branch), menh_branch)
    cuc_entry = bazi_axiom.nap_am60[menh_sex_idx]
    cuc_number = cuc_entry.cuc_number
    cuc_name_vi = _CUC_NAME_BY_NUMBER[cuc_number]

    year_sex_idx = sexagenary_index(y_stem, y_branch)
    ban_menh_nap_am_vi = bazi_axiom.nap_am60[year_sex_idx].nap_am_vi

    rem = d % cuc_number
    x = 0 if rem == 0 else cuc_number - rem
    q = (d + x) // cuc_number
    tu_vi_branch = (
        floor_mod(2 + q - 1 + x, 12) if x % 2 == 0 else floor_mod(2 + q - 1 - x, 12)
    )
    thien_phu_branch = floor_mod(4 - tu_vi_branch, 12)

    sihua_tuple = axiom.sihua_by_stem[str(y_stem)]
    sihua_map: dict[str, SihuaTransform] = {
        sihua_tuple[i]: _SIHUA_LABELS[i] for i in range(4)
    }

    major_buckets: list[list[ZiweiStarIR]] = [[] for _ in range(12)]
    minor_buckets: list[list[ZiweiStarIR]] = [[] for _ in range(12)]

    def add_major(star_name: str, branch: int) -> None:
        brightness_row = axiom.major_star_brightness_by_branch.get(star_name)
        brightness = (
            brightness_row[branch]
            if brightness_row is not None and branch < len(brightness_row)
            else None
        )
        major_buckets[branch].append(
            ZiweiStarIR(
                name=star_name,
                category="major",
                brightness=brightness,
                sihua_transform=sihua_map.get(star_name),
            )
        )

    def add_minor(star_name: str, branch: int, category: ZiweiStarCategory) -> None:
        minor_buckets[branch].append(
            ZiweiStarIR(
                name=star_name,
                category=category,
                brightness=None,
                sihua_transform=sihua_map.get(star_name),
            )
        )

    for star_name, offset in _TU_VI_OFFSETS:
        add_major(star_name, floor_mod(tu_vi_branch + offset, 12))
    for star_name, offset in _THIEN_PHU_OFFSETS:
        add_major(star_name, floor_mod(thien_phu_branch + offset, 12))

    # Deterministic auxiliary & sha stars
    add_minor("Tả Phụ", floor_mod(4 + (m - 1), 12), "auxiliary")
    add_minor("Hữu Bật", floor_mod(10 - (m - 1), 12), "auxiliary")
    add_minor("Văn Khúc", floor_mod(4 + h_branch, 12), "auxiliary")
    add_minor("Văn Xương", floor_mod(10 - h_branch, 12), "auxiliary")

    loc_ton_branch = axiom.loc_ton_by_stem[y_stem]
    add_minor("Lộc Tồn", loc_ton_branch, "auxiliary")
    add_minor("Kình Dương", floor_mod(loc_ton_branch + 1, 12), "sha")
    add_minor("Đà La", floor_mod(loc_ton_branch - 1, 12), "sha")

    khoi_branch, viet_branch = axiom.thien_khoi_viet_by_stem[y_stem]
    add_minor("Thiên Khôi", khoi_branch, "auxiliary")
    add_minor("Thiên Việt", viet_branch, "auxiliary")

    add_minor("Địa Kiếp", floor_mod(11 + h_branch, 12), "sha")
    add_minor("Địa Không", floor_mod(11 - h_branch, 12), "sha")

    hoa_start, linh_start = _compute_hoa_linh_starts(y_branch)
    add_minor("Hỏa Tinh", floor_mod(hoa_start + direction * h_branch, 12), "sha")
    add_minor("Linh Tinh", floor_mod(linh_start + direction * h_branch, 12), "sha")

    add_minor("Thiên Mã", _compute_thien_ma_branch(y_branch), "auxiliary")
    hong_loan_branch = floor_mod(3 - y_branch, 12)
    add_minor("Hồng Loan", hong_loan_branch, "auxiliary")
    add_minor("Thiên Hỷ", floor_mod(hong_loan_branch + 6, 12), "auxiliary")
    add_minor("Thiên Hình", floor_mod(9 + (m - 1), 12), "sha")
    add_minor("Thiên Riêu", floor_mod(1 + (m - 1), 12), "sha")

    # Tuần Trung & Triệt Lộ
    end_branch = floor_mod(y_branch + (9 - y_stem), 12)
    tuan_trung_branches: tuple[int, int] = (
        floor_mod(end_branch + 1, 12),
        floor_mod(end_branch + 2, 12),
    )
    triet_lo_branches = axiom.triet_by_stem_pair[str(y_stem % 5)]

    # Tiểu Hạn & 3 Rings
    khoi_tieu_han = floor_mod(10 - 3 * y_branch, 12)
    gender_sign = 1 if gender == "male" else -1
    trang_sinh_start = axiom.trang_sinh_start_by_cuc[str(cuc_number)]

    palaces: list[ZiweiPalaceIR] = []
    for b in range(12):
        s_idx = palace_stem(b)
        ccw_idx = floor_mod(menh_branch - b, 12)
        palace_name = axiom.palace_order_counter_clockwise[ccw_idx]

        dai_han_step = floor_mod(direction * (b - menh_branch), 12)
        dai_han_start_age = cuc_number + dai_han_step * 10
        dai_han_end_age = dai_han_start_age + 9

        tieu_han_branch_index = floor_mod(
            y_branch + gender_sign * floor_mod(b - khoi_tieu_han, 12),
            12,
        )

        thai_tue_star = axiom.thai_tue_ring[floor_mod(b - y_branch, 12)]
        trang_sinh_star = axiom.trang_sinh_stages[
            floor_mod(direction * (b - trang_sinh_start), 12)
        ]
        bac_sy_star = axiom.bac_sy_ring[floor_mod(direction * (b - loc_ton_branch), 12)]

        add_minor(thai_tue_star, b, "ring")
        add_minor(trang_sinh_star, b, "ring")
        add_minor(bac_sy_star, b, "ring")

        sorted_major = sorted(major_buckets[b], key=lambda s: s.name)
        sorted_minor = sorted(minor_buckets[b], key=lambda s: s.name)

        palaces.append(
            ZiweiPalaceIR(
                branch_index=b,
                branch_vi=BRANCHES_VI[b],
                stem_index=s_idx,
                stem_vi=STEMS_VI[s_idx],
                palace_name=palace_name,
                is_menh=(b == menh_branch),
                is_than=(b == than_branch),
                tuan_trung=(b in tuan_trung_branches),
                triet_lo=(b in triet_lo_branches),
                dai_han_start_age=dai_han_start_age,
                dai_han_end_age=dai_han_end_age,
                tieu_han_branch_index=tieu_han_branch_index,
                tieu_han_branch_vi=BRANCHES_VI[tieu_han_branch_index],
                thai_tue_star=thai_tue_star,
                trang_sinh_star=trang_sinh_star,
                bac_sy_star=bac_sy_star,
                major_stars=sorted_major,
                minor_stars=sorted_minor,
            )
        )

    luu_nien: ZiweiLuuNienIR | None = None
    if target_year is not None:
        if isinstance(target_year, bool) or not isinstance(target_year, int):
            raise ValueError(f"target_year must be an integer; received {target_year!r}")
        ty_stem = floor_mod(target_year - 4, 10)
        ty_branch = floor_mod(target_year - 4, 12)
        nominal_age = target_year - temporal.lunar_active.lunar_year + 1
        tieu_han_palace_branch = floor_mod(
            khoi_tieu_han + gender_sign * floor_mod(ty_branch - y_branch, 12),
            12,
        )
        active_dai_han = next(
            (
                p
                for p in palaces
                if p.dai_han_start_age <= nominal_age <= p.dai_han_end_age
            ),
            None,
        )
        luu_nien = ZiweiLuuNienIR(
            target_year=target_year,
            year_stem_index=ty_stem,
            year_branch_index=ty_branch,
            year_can_chi_vi=f"{STEMS_VI[ty_stem]} {BRANCHES_VI[ty_branch]}",
            nominal_age=nominal_age,
            luu_nien_palace_branch=ty_branch,
            tieu_han_palace_branch=tieu_han_palace_branch,
            active_dai_han_palace_branch=(
                active_dai_han.branch_index if active_dai_han is not None else None
            ),
        )

    return ZiweiChartIR(
        silo=silo,
        silo_name_vi=axiom.name_vi,
        gender=gender,
        yin_yang_label_vi=yin_yang_label_vi,
        direction=direction,
        menh_branch=menh_branch,
        than_branch=than_branch,
        menh_chu_star=axiom.menh_chu_by_branch[menh_branch],
        than_chu_star=axiom.than_chu_by_branch[y_branch],
        cuc_number=cuc_number,
        cuc_name_vi=cuc_name_vi,
        ban_menh_nap_am_vi=ban_menh_nap_am_vi,
        tu_vi_branch=tu_vi_branch,
        thien_phu_branch=thien_phu_branch,
        tuan_trung_branches=tuan_trung_branches,
        triet_lo_branches=triet_lo_branches,
        palaces=palaces,
        luu_nien=luu_nien,
    )
