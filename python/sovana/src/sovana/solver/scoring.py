"""Unified deterministic 12-palace Zi Wei scoring SSOT (bit-exact lockstep with sovana-solver).

SPDX-License-Identifier: AGPL-3.0-only
Copyright (c) 2026 Nguyễn Thanh Thế — Sovana Lab
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from typing import Any

from sovana.geo_time.ephemeris import js_round
from sovana.kernel.models import ZiweiChartIR, ZiweiPalaceIR, ZiweiStarIR
from sovana.solver.models import ExpertPalaceScore, ExpertScoreTierVi

CAT_AUX_STARS: frozenset[str] = frozenset(
    {
        "Lộc Tồn",
        "Thiên Mã",
        "Tả Phụ",
        "Hữu Bật",
        "Văn Xương",
        "Văn Khúc",
        "Thiên Khôi",
        "Thiên Việt",
        "Hồng Loan",
        "Thiên Hỷ",
        "Thiên Quan",
        "Thiên Phúc",
        "Long Trì",
        "Phượng Các",
        "Quốc Ấn",
        "Đường Phù",
        "Hóa Lộc",
        "Hóa Quyền",
        "Hóa Khoa",
        "Ân Quang",
        "Thiên Quý",
        "Tam Thai",
        "Bát Tọa",
        "Thai Phụ",
        "Phong Cáo",
        "Thiên Tài",
        "Thiên Thọ",
        "Giải Thần",
        "Thiên Giải",
        "Địa Giải",
    }
)

SAT_AUX_STARS: frozenset[str] = frozenset(
    {
        "Kình Dương",
        "Đà La",
        "Hỏa Tinh",
        "Linh Tinh",
        "Địa Không",
        "Địa Kiếp",
        "Thiên Hình",
        "Thiên Riêu",
        "Đại Hao",
        "Tiểu Hao",
        "Cô Thần",
        "Quả Tú",
        "Phục Binh",
        "Kiếp Sát",
        "Thiên Không",
        "Bạch Hổ",
        "Tang Môn",
        "Thiên Khốc",
        "Thiên Hư",
        "Quan Phù",
        "Điếu Khách",
        "Phá Toái",
        "Hóa Kỵ",
    }
)

STRONG_SAT_STARS: frozenset[str] = frozenset(
    {
        "Kình Dương",
        "Đà La",
        "Hỏa Tinh",
        "Linh Tinh",
        "Địa Không",
        "Địa Kiếp",
        "Thiên Hình",
        "Đại Hao",
    }
)

_TOP_CAT_STARS: frozenset[str] = frozenset(
    {"Lộc Tồn", "Tả Phụ", "Hữu Bật", "Thiên Khôi", "Thiên Việt"}
)


@dataclass(frozen=True)
class _RawPalaceDelta:
    natal_delta: float
    transit_delta: float
    cat_stars: list[str]
    sat_stars: list[str]
    has_ham_major: bool


def _clamp(v: float, lo: int, hi: int) -> int:
    return max(lo, min(hi, js_round(v)))


def _brightness_weight(brightness: str | None) -> int:
    if brightness == "Miếu":
        return 14
    if brightness == "Vượng":
        return 10
    if brightness == "Đắc":
        return 6
    if brightness == "Hãm":
        return -10
    return 0


def get_effective_major_stars(palace: ZiweiPalaceIR) -> list[ZiweiStarIR]:
    """Return borrowed major stars for Vô Chính Diệu palaces, otherwise native major stars."""
    return list(palace.borrowed_major_stars if palace.vo_chinh_dieu else palace.major_stars)


def score_tier_from_number(score: int | float) -> ExpertScoreTierVi:
    """Map numeric palace score to its Vietnamese tier label."""
    if score >= 82:
        return "Đại Cát"
    if score >= 70:
        return "Thuận Lợi"
    if score >= 56:
        return "Trung Hòa"
    if score >= 45:
        return "Cần Lưu Tâm"
    return "Báo Động"


def _fmt_star(star: ZiweiStarIR) -> str:
    return f"{star.name} ({star.brightness})" if star.brightness else star.name


def _raw_palace_delta(
    palace: ZiweiPalaceIR,
    active_sihua_by_branch: dict[int, list[str]],
) -> _RawPalaceDelta:
    effective_majors = get_effective_major_stars(palace)
    major_sum = 0.0
    has_ham_major = False

    if effective_majors:
        for st in effective_majors:
            if st.brightness == "Hãm":
                has_ham_major = True
            major_sum += _brightness_weight(st.brightness)
        major_sum = major_sum / len(effective_majors)
        if palace.vo_chinh_dieu:
            major_sum *= 0.8
            major_sum += 3 if len(palace.tam_khong_types) > 0 else -4
    else:
        major_sum = -4.0

    aux_delta = 0.0
    cat_stars: list[str] = []
    sat_stars: list[str] = []

    for st in (*palace.major_stars, *palace.minor_stars):
        tr = st.sihua_transform
        if tr == "Hóa Lộc":
            aux_delta += 9
        elif tr == "Hóa Khoa":
            aux_delta += 7
        elif tr == "Hóa Quyền":
            aux_delta += 6
        elif tr == "Hóa Kỵ":
            aux_delta -= 11

        if st.category == "major":
            continue

        if st.name in CAT_AUX_STARS:
            cat_stars.append(st.name)
            aux_delta += 5 if st.name in _TOP_CAT_STARS else 3
        elif st.name in SAT_AUX_STARS:
            sat_stars.append(st.name)
            mitigated = st.brightness == "Miếu" or st.brightness == "Đắc"
            if st.name in STRONG_SAT_STARS:
                aux_delta -= 3 if mitigated else 6.5
            else:
                aux_delta -= 1.5 if mitigated else 3

    aux_delta = max(-22.0, min(22.0, aux_delta))

    transit_delta = 0
    for ln_tr in active_sihua_by_branch.get(palace.branch_index, ()):
        if ln_tr == "Hóa Lộc":
            transit_delta += 4
        elif ln_tr == "Hóa Khoa":
            transit_delta += 3
        elif ln_tr == "Hóa Quyền":
            transit_delta += 2
        elif ln_tr == "Hóa Kỵ":
            transit_delta -= 6

    tt_delta = 0
    if palace.tuan_trung or palace.triet_lo:
        strong_sat_count = sum(1 for s in sat_stars if s in STRONG_SAT_STARS)
        if has_ham_major or strong_sat_count >= 2:
            tt_delta += 4
        elif major_sum >= 8:
            tt_delta -= 5
        else:
            tt_delta -= 2

    return _RawPalaceDelta(
        natal_delta=major_sum + aux_delta + tt_delta,
        transit_delta=float(transit_delta),
        cat_stars=list(dict.fromkeys(cat_stars)),
        sat_stars=list(dict.fromkeys(sat_stars)),
        has_ham_major=has_ham_major,
    )


def _build_palace_short_summary(
    palace: ZiweiPalaceIR,
    tier_vi: ExpertScoreTierVi,
    effective_majors: list[ZiweiStarIR],
    cat_stars: list[str],
    sat_stars: list[str],
) -> str:
    star_text = (
        " – ".join(_fmt_star(s) for s in effective_majors)
        if effective_majors
        else "Vô Chính Diệu"
    )
    vcd_prefix = f"Vô Chính Diệu (mượn {star_text})" if palace.vo_chinh_dieu else star_text
    if palace.tuan_trung and palace.triet_lo:
        tt_note = ", gặp cả Tuần lẫn Triệt nên khởi đầu chậm mà chắc"
    elif palace.triet_lo:
        tt_note = ", có Triệt án ngữ nên cần kiên nhẫn trước tuổi 30"
    elif palace.tuan_trung:
        tt_note = ", có Tuần điều tiết nên vận tiến từng bước"
    else:
        tt_note = ""

    good_note = f" · Cát: {', '.join(cat_stars[:2])}" if cat_stars else ""
    risk_note = f" · Lưu tâm: {', '.join(sat_stars[:2])}" if sat_stars else ""

    if tier_vi in ("Đại Cát", "Thuận Lợi"):
        return f"{vcd_prefix}{tt_note}{good_note}{risk_note} — nền tảng sáng, dễ phát huy."
    if tier_vi in ("Báo Động", "Cần Lưu Tâm"):
        return f"{vcd_prefix}{tt_note}{risk_note}{good_note} — dễ có biến động, cần đi chậm."
    return f"{vcd_prefix}{tt_note}{good_note}{risk_note} — vận khí cân bằng."


def compute_expert_palace_scores(
    sheet: ZiweiChartIR | Mapping[str, Any],
) -> list[ExpertPalaceScore]:
    """Compute deterministic 12-palace scores (25..98) bit-exact with sovana-solver."""
    ziwei = sheet if isinstance(sheet, ZiweiChartIR) else ZiweiChartIR.model_validate(sheet)

    active_sihua_by_branch: dict[int, list[str]] = {}
    if ziwei.luu_nien is not None:
        for sh in ziwei.luu_nien.luu_nien_sihua:
            active_sihua_by_branch.setdefault(sh.branch_index, []).append(sh.transform)

    base_raw = [_raw_palace_delta(p, active_sihua_by_branch) for p in ziwei.palaces]
    results: list[ExpertPalaceScore] = []

    for idx, palace in enumerate(ziwei.palaces):
        opp_idx = (idx + 6) % 12
        tri1_idx = (idx + 4) % 12
        tri2_idx = (idx + 8) % 12

        self_natal = base_raw[idx].natal_delta
        opp_natal = base_raw[opp_idx].natal_delta
        tri_natal = (base_raw[tri1_idx].natal_delta + base_raw[tri2_idx].natal_delta) / 2.0

        score = _clamp(64 + self_natal + opp_natal * 0.25 + tri_natal * 0.18, 25, 98)
        tier_vi = score_tier_from_number(score)

        annual_year = ziwei.luu_nien.target_year if ziwei.luu_nien is not None else None
        self_transit = base_raw[idx].transit_delta
        opp_transit = base_raw[opp_idx].transit_delta
        tri_transit = (base_raw[tri1_idx].transit_delta + base_raw[tri2_idx].transit_delta) / 2.0
        annual_delta = (
            int(js_round(self_transit + opp_transit * 0.25 + tri_transit * 0.18))
            if ziwei.luu_nien is not None
            else 0
        )
        annual_score = _clamp(score + annual_delta, 25, 98)

        external_supports: list[str] = []
        external_pressures: list[str] = []

        for neighbor_idx, rel_label in (
            (opp_idx, "Xung chiếu"),
            (tri1_idx, "Tam hợp"),
            (tri2_idx, "Tam hợp"),
        ):
            np = ziwei.palaces[neighbor_idx]
            good = base_raw[neighbor_idx].cat_stars[:2]
            bad = [
                s
                for s in base_raw[neighbor_idx].sat_stars
                if s in STRONG_SAT_STARS or s == "Hóa Kỵ"
            ][:2]
            if good:
                external_supports.append(f"{rel_label} {np.branch_vi}: {', '.join(good)}")
            if bad:
                external_pressures.append(f"{rel_label} {np.branch_vi}: {', '.join(bad)}")

        effective_majors = get_effective_major_stars(palace)
        tuan_triet_flags: list[str] = []
        if palace.tuan_trung:
            tuan_triet_flags.append("Tuần")
        if palace.triet_lo:
            tuan_triet_flags.append("Triệt")

        results.append(
            ExpertPalaceScore(
                branch_index=palace.branch_index,
                branch_vi=palace.branch_vi,
                palace_name=palace.palace_name,
                score=score,
                tier_vi=tier_vi,
                annual_year=annual_year,
                annual_delta=annual_delta,
                annual_score=annual_score,
                is_vo_chinh_dieu=palace.vo_chinh_dieu,
                effective_major_stars=[_fmt_star(s) for s in effective_majors],
                cat_stars=base_raw[idx].cat_stars[:4],
                sat_stars=base_raw[idx].sat_stars[:4],
                external_supports=external_supports[:2],
                external_pressures=external_pressures[:2],
                tuan_triet_flags=tuan_triet_flags,
                summary_vi=_build_palace_short_summary(
                    palace,
                    tier_vi,
                    effective_majors,
                    base_raw[idx].cat_stars,
                    base_raw[idx].sat_stars,
                ),
            )
        )

    return results
