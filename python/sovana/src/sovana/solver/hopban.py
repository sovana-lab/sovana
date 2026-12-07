"""Deterministic 3-mode 2-Chart Synastry (Hợp Bàn) engine (bit-exact lockstep with sovana-solver).

SPDX-License-Identifier: AGPL-3.0-only
Copyright (c) 2026 Nguyễn Thanh Thế — Sovana Lab
"""

from __future__ import annotations

import re
import time
from collections.abc import Mapping
from datetime import UTC, datetime
from typing import Any, cast

from sovana.geo_time.ephemeris import BRANCHES_VI, STEMS_VI, floor_mod, js_round
from sovana.kernel.models import (
    BaziChartIR,
    ChartIR,
    SihuaTransform,
    ZiweiChartIR,
    ZiweiPalaceIR,
    ZiweiSilo,
    ZiweiStarIR,
)
from sovana.kernel.sihua import get_sihua_tuple_by_stem
from sovana.kernel.ziwei import cast_ziwei_chart
from sovana.solver.data import load_terminology_vi
from sovana.solver.models import (
    HopBanArchetypeId,
    HopBanBondType,
    HopBanCrossPhiHoaFlightIR,
    HopBanFlightDirection,
    HopBanFlightImpact,
    HopBanMode,
    HopBanModeEvaluationIR,
    HopBanPersonSummaryIR,
    HopBanPillarId,
    HopBanPillarScoreIR,
    HopBanReportIR,
    HopBanStarRating,
)

_SIHUA: tuple[SihuaTransform, ...] = ("Hóa Lộc", "Hóa Quyền", "Hóa Khoa", "Hóa Kỵ")
_SAT: frozenset[str] = frozenset(
    {"Kình Dương", "Đà La", "Hỏa Tinh", "Linh Tinh", "Địa Không", "Địa Kiếp"}
)
_CAT: frozenset[str] = frozenset(
    {"Tả Phụ", "Hữu Bật", "Văn Xương", "Văn Khúc", "Thiên Khôi", "Thiên Việt", "Lộc Tồn"}
)
_DAO: frozenset[str] = frozenset({"Hồng Loan", "Thiên Hỷ", "Đào Hoa"})
_GEN: dict[str, str] = {
    "Mộc": "Hỏa",
    "Hỏa": "Thổ",
    "Thổ": "Kim",
    "Kim": "Thủy",
    "Thủy": "Mộc",
}
_GBY: dict[str, str] = {
    "Hỏa": "Mộc",
    "Thổ": "Hỏa",
    "Kim": "Thổ",
    "Thủy": "Kim",
    "Mộc": "Thủy",
}
_EL_ORD: tuple[str, ...] = ("Mộc", "Hỏa", "Thổ", "Kim", "Thủy")
_JS_WS: str = (
    "\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008"
    "\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff"
)
_KEY_ALL: frozenset[str] = frozenset(
    {"Mệnh", "Phu Thê", "Phúc Đức", "Quan Lộc", "Tài Bạch", "Điền Trạch", "Phụ Mẫu", "Tử Tức"}
)
_KY_WARN_PALACES: frozenset[str] = frozenset(
    {"Mệnh", "Phu Thê", "Quan Lộc", "Tài Bạch", "Phụ Mẫu", "Tử Tức"}
)
_KY_WARN_OPP: frozenset[str] = frozenset({"Mệnh", "Phu Thê", "Phụ Mẫu", "Tử Tức"})
_PLACEHOLDER_RE = re.compile(r"\{(\d+)\}", re.ASCII)


def _get_catalog() -> dict[str, Any]:
    raw = load_terminology_vi().get("hopBanCatalog")
    if (
        isinstance(raw, dict)
        and isinstance(raw.get("templates"), list)
        and isinstance(raw.get("ratings"), list)
    ):
        return raw
    return {
        "ratings": [[82, 5, "5/5"], [70, 4, "4/5"], [56, 3, "3/5"], [42, 2, "2/5"], [0, 1, "1/5"]],
        "archetypes": {
            "SAT_PHA_THAM": "Sát Phá Tham",
            "TU_PHU_VU_TUONG": "Tử Phủ Vũ Tướng",
            "CO_NGUYET_DONG_LUONG": "Cơ Nguyệt Đồng Lương",
            "CU_NHAT": "Cự Nhật",
            "HON_HOP": "Hỗn Hợp",
        },
        "bondTypes": {
            "BINH_HOA_DONG_HANH": "BINH_HOA_DONG_HANH",
            "NGHICH_DUYEN_CAN_TU": "NGHICH_DUYEN_CAN_TU",
            "SONG_LOC_GIAO_DUYEN": "SONG_LOC_GIAO_DUYEN",
            "KHOA_LOC_TUONG_TRO": "KHOA_LOC_TUONG_TRO",
            "QUYEN_LOC_BO_KHUYET": "QUYEN_LOC_BO_KHUYET",
        },
        "modeLabels": {
            "HON_NHAN": "HON_NHAN",
            "HOP_TAC": "HOP_TAC",
            "CHA_ME_CON_CAI": "CHA_ME_CON_CAI",
        },
        "pillarMeta": {},
        "templates": [],
    }


def _fmt(cat: dict[str, Any], idx: int, *args: str | int) -> str:
    templates = cat.get("templates", [])
    s = str(templates[idx]) if 0 <= idx < len(templates) else f"#{idx}"
    if not args:
        return s
    return _PLACEHOLDER_RE.sub(
        lambda m: str(args[int(m.group(1))]) if int(m.group(1)) < len(args) else "",
        s,
    )


def _clamp(n: int | float, lo: int, hi: int) -> int:
    return max(lo, min(hi, js_round(float(n))))


def _pal_of(z: ZiweiChartIR, name: str) -> ZiweiPalaceIR:
    target = "Nô Bộc" if name == "Giao Hữu" else name
    for p in z.palaces:
        if p.palace_name == target:
            return p
    return z.palaces[z.menh_branch]


def _majors(p: ZiweiPalaceIR) -> list[str]:
    src = p.borrowed_major_stars if p.vo_chinh_dieu else p.major_stars
    return [s.name for s in src]


def _all_st(p: ZiweiPalaceIR) -> list[ZiweiStarIR]:
    return [*p.major_stars, *p.minor_stars]


def _cnt(p: ZiweiPalaceIR, star_set: frozenset[str]) -> int:
    return sum(1 for x in _all_st(p) if x.name in star_set)


def _has_sh(p: ZiweiPalaceIR, transform: SihuaTransform) -> bool:
    return any(x.sihua_transform == transform for x in _all_st(p))


def _host_of(z: ZiweiChartIR, star: str) -> ZiweiPalaceIR:
    for p in z.palaces:
        if any(x.name == star for x in _all_st(p)):
            return p
    return z.palaces[z.menh_branch]


def _triad(z: ZiweiChartIR, b: int, opp: bool = True) -> set[str]:
    out: set[str] = set()
    offsets: tuple[int, ...] = (0, 4, 8, 6) if opp else (0, 4, 8)
    for d in offsets:
        for n in _majors(z.palaces[floor_mod(b + d, 12)]):
            out.add(n)
    return out


def _infer_dung_hy(b: BaziChartIR) -> tuple[str, str]:
    if b.phu_uc_dung_than is not None:
        return (b.phu_uc_dung_than.dung_than_element_vi, b.phu_uc_dung_than.hy_than_element_vi)
    dm = b.day_master_element_vi
    if b.strength_class == "THAN_NHUOC":
        return (_GBY.get(dm, "Thủy"), dm)
    o = _GEN.get(dm, "Mộc")
    return (o, _GEN.get(o, "Hỏa"))


def _arch_of(z: ZiweiChartIR, cat: dict[str, Any]) -> tuple[HopBanArchetypeId, str]:
    s = _triad(z, z.menh_branch, False)
    arch_id: HopBanArchetypeId
    if "Thất Sát" in s or "Phá Quân" in s or "Tham Lang" in s:
        arch_id = "SAT_PHA_THAM"
    elif sum(1 for x in ("Tử Vi", "Thiên Phủ", "Vũ Khúc", "Thiên Tướng") if x in s) >= 2:
        arch_id = "TU_PHU_VU_TUONG"
    elif sum(1 for x in ("Thiên Cơ", "Thái Âm", "Thiên Đồng", "Thiên Lương") if x in s) >= 3:
        arch_id = "CO_NGUYET_DONG_LUONG"
    elif "Cự Môn" in s or "Thái Dương" in s:
        arch_id = "CU_NHAT"
    else:
        arch_id = "HON_HOP"
    archetypes = cat.get("archetypes", {})
    label = str(archetypes.get(arch_id, arch_id)) if isinstance(archetypes, dict) else arch_id
    return arch_id, label


def _summarize(
    c: ChartIR,
    z: ZiweiChartIR,
    label: str,
    yr: int,
    cat: dict[str, Any],
) -> HopBanPersonSummaryIR:
    age = yr - c.temporal.lunar_active.lunar_year + 1
    dx = next(
        (p for p in z.palaces if p.dai_han_start_age <= age <= p.dai_han_end_age),
        z.palaces[z.menh_branch],
    )
    dung_than, hy_than = _infer_dung_hy(c.bazi)
    arch_id, arch_label = _arch_of(z, cat)
    active_range = (
        _fmt(cat, 2, max(1, age))
        if age < z.cuc_number
        else f"{dx.dai_han_start_age}–{dx.dai_han_end_age}t"
    )
    return HopBanPersonSummaryIR(
        label=label,
        gender=c.gender,
        lunar_year_can_chi_vi=c.temporal.pillars.lunar_year_pillar.label_vi,
        cuc_name_vi=z.cuc_name_vi,
        nap_am_vi=z.ban_menh_nap_am_vi,
        archetype_id=arch_id,
        archetype_label_vi=arch_label,
        menh_branch_vi=z.palaces[z.menh_branch].branch_vi,
        menh_major_stars=_majors(z.palaces[z.menh_branch]),
        phu_the_major_stars=_majors(_pal_of(z, "Phu Thê")),
        phuc_duc_major_stars=_majors(_pal_of(z, "Phúc Đức")),
        quan_loc_major_stars=_majors(_pal_of(z, "Quan Lộc")),
        tai_bach_major_stars=_majors(_pal_of(z, "Tài Bạch")),
        phu_mau_major_stars=_majors(_pal_of(z, "Phụ Mẫu")),
        tu_tuc_major_stars=_majors(_pal_of(z, "Tử Tức")),
        day_master_vi=c.bazi.day_master_stem_vi,
        day_master_element_vi=c.bazi.day_master_element_vi,
        dung_than_element_vi=dung_than,
        hy_than_element_vi=hy_than,
        active_dai_han_range=active_range,
        active_dai_han_palace_name=dx.palace_name,
    )


def _build_flights(
    c_a: ChartIR,
    z_a: ZiweiChartIR,
    l_a: str,
    c_b: ChartIR,
    z_b: ZiweiChartIR,
    l_b: str,
    cat: dict[str, Any],
) -> list[HopBanCrossPhiHoaFlightIR]:
    out: list[HopBanCrossPhiHoaFlightIR] = []

    def emit(
        direction: HopBanFlightDirection,
        from_label: str,
        to_label: str,
        stem: int,
        dst: ZiweiChartIR,
    ) -> None:
        tup = get_sihua_tuple_by_stem(stem, dst.silo)
        stem_vi = STEMS_VI[stem]
        for i in range(4):
            tr = _SIHUA[i]
            star = tup[i]
            h = _host_of(dst, star)
            opp = dst.palaces[(h.branch_index + 6) % 12].palace_name
            is_key = h.palace_name in _KEY_ALL
            impact: HopBanFlightImpact = "TRUNG"
            note_vi = _fmt(cat, 3, from_label, stem_vi, tr, star, h.palace_name, to_label)
            if tr in ("Hóa Lộc", "Hóa Khoa") and is_key:
                impact = "CAT"
                note_vi = _fmt(cat, 4, from_label, tr, star, h.palace_name, to_label)
            elif tr == "Hóa Kỵ" and (h.palace_name in _KY_WARN_PALACES or opp in _KY_WARN_OPP):
                impact = "CANH_BAO"
                note_vi = _fmt(cat, 5, from_label, star, h.palace_name, opp, to_label)
            out.append(
                HopBanCrossPhiHoaFlightIR(
                    direction=direction,
                    from_person_label=from_label,
                    to_person_label=to_label,
                    stem_index=stem,
                    stem_vi=stem_vi,
                    transform=tr,
                    star_name=star,
                    target_branch_index=h.branch_index,
                    target_branch_vi=h.branch_vi,
                    target_palace_name=h.palace_name,
                    impact=impact,
                    note_vi=note_vi,
                )
            )

    emit("A_TO_B", l_a, l_b, c_a.temporal.pillars.lunar_year_pillar.stem_index, z_b)
    emit("B_TO_A", l_b, l_a, c_b.temporal.pillars.lunar_year_pillar.stem_index, z_a)
    return out


def _dx_grade(z: ZiweiChartIR, birth_yr: int, yr: int) -> int:
    age = max(1, yr - birth_yr + 1)
    dx = next(
        (p for p in z.palaces if p.dai_han_start_age <= age <= p.dai_han_end_age),
        z.palaces[z.menh_branch],
    )
    m = dx.borrowed_major_stars if dx.vo_chinh_dieu else dx.major_stars
    bright = any(s.brightness in ("Miếu", "Vượng", "Đắc") for s in m)
    sat = _cnt(dx, _SAT)
    ky = _has_sh(dx, "Hóa Kỵ")
    cat = (
        _cnt(dx, _CAT) >= 1
        or _has_sh(dx, "Hóa Lộc")
        or _has_sh(dx, "Hóa Quyền")
        or _has_sh(dx, "Hóa Khoa")
    )
    if (bright or cat) and sat <= 1 and not ky:
        return 2
    if ky or sat >= 2:
        return 0
    return 1


def _strong_els(b: BaziChartIR) -> set[str]:
    ordered = sorted(
        b.element_scores_bps.items(),
        key=lambda kv: (-kv[1], _EL_ORD.index(kv[0]) if kv[0] in _EL_ORD else -1),
    )
    out = {b.day_master_element_vi}
    for el, score in ordered[:2]:
        if score >= 2200:
            out.add(el)
    return out


def _eval_mode(
    mode: HopBanMode,
    c_a: ChartIR,
    z_a: ZiweiChartIR,
    s_a: HopBanPersonSummaryIR,
    c_b: ChartIR,
    z_b: ZiweiChartIR,
    s_b: HopBanPersonSummaryIR,
    flights: list[HopBanCrossPhiHoaFlightIR],
    yr: int,
    cat: dict[str, Any],
) -> HopBanModeEvaluationIR:
    mar = mode == "HON_NHAN"
    fam = mode == "CHA_ME_CON_CAI"
    t_a = _triad(z_a, z_a.menh_branch)
    t_b = _triad(z_b, z_b.menh_branch)
    a_a, a_b = s_a.archetype_id, s_b.archetype_id

    def t(idx: int, *args: str | int) -> str:
        return _fmt(cat, idx, *args)

    pillar_meta = cat.get("pillarMeta", {})

    def mk(
        pid: HopBanPillarId,
        meta_key: str,
        score: int,
        max_score: int,
        th: tuple[int, int],
        highlights: list[str],
        cautions: list[str],
        fixed_title: str | None = None,
        fixed_verdict: str | None = None,
    ) -> HopBanPillarScoreIR:
        raw_m = pillar_meta.get(meta_key) if isinstance(pillar_meta, dict) else None
        m = list(raw_m) if isinstance(raw_m, list) else [pid, pid, pid, pid]
        title_vi = fixed_title if fixed_title is not None else (str(m[0]) if len(m) > 0 else pid)
        if fixed_verdict is not None:
            verdict_vi = fixed_verdict
        elif score >= th[0]:
            verdict_vi = str(m[1]) if len(m) > 1 else ""
        elif score >= th[1]:
            verdict_vi = str(m[2]) if len(m) > 2 else ""
        else:
            verdict_vi = str(m[3]) if len(m) > 3 else ""
        return HopBanPillarScoreIR(
            id=pid,
            title_vi=title_vi,
            score=score,
            max_score=max_score,
            verdict_vi=verdict_vi,
            highlights_vi=highlights,
            cautions_vi=cautions,
        )

    # Pillar 1: Cốt Cách Mệnh - Phúc Đức (/20)
    p1 = 15
    p1_h: list[str] = []
    p1_c: list[str] = []
    if a_a == a_b:
        if a_a == "SAT_PHA_THAM":
            p1 = 11 if mar else (13 if fam else 15)
            (p1_c if (mar or fam) else p1_h).append(t(6 if mar else (50 if fam else 7)))
        else:
            p1 = 17
            p1_h.append(t(8, s_a.archetype_label_vi.split(" (", 1)[0]))
    elif (a_a == "TU_PHU_VU_TUONG" and a_b == "CO_NGUYET_DONG_LUONG") or (
        a_b == "TU_PHU_VU_TUONG" and a_a == "CO_NGUYET_DONG_LUONG"
    ):
        p1 = 18
        p1_h.append(t(9))
    elif a_a == "SAT_PHA_THAM" or a_b == "SAT_PHA_THAM":
        p1 = 16
        p1_h.append(t(10))
    else:
        p1_h.append(t(11, s_a.label, s_b.label))

    def ph(z: ZiweiChartIR) -> int:
        pd = _pal_of(z, "Phúc Đức")
        return _cnt(pd, _SAT) + (1 if _has_sh(pd, "Hóa Kỵ") else 0)

    pl_a, pl_b = ph(z_a), ph(z_b)
    if pl_a <= 1 and pl_b <= 1:
        p1 += 2
        p1_h.append(t(12))
    elif pl_a >= 2 and pl_b >= 2:
        p1 -= 2
        p1_c.append(t(13))
    p1 = _clamp(p1, 4, 20)

    # Pillar 2: Đối Chiếu Cung Chuyên Trách (/25)
    p2 = 14
    p2_h: list[str] = []
    p2_c: list[str] = []
    if mar:
        m_a = set(s_a.menh_major_stars)
        m_b = set(s_b.menh_major_stars)
        ab_m = any(s in m_b for s in s_a.phu_the_major_stars)
        ba_m = any(s in m_a for s in s_b.phu_the_major_stars)
        ab_t = any(s in t_b for s in s_a.phu_the_major_stars)
        ba_t = any(s in t_a for s in s_b.phu_the_major_stars)
        if ab_m and ba_m:
            p2 += 9
            p2_h.append(t(14))
        elif ab_m or ba_m:
            p2 += 6
            p2_h.append(t(15))
        elif ab_t and ba_t:
            p2 += 5
            p2_h.append(t(16))
        elif ab_t or ba_t:
            p2 += 2
            p2_h.append(t(17))
        for c, z, lb in ((c_a, z_a, s_a.label), (c_b, z_b, s_b.label)):
            tg = "Thái Dương" if c.gender == "female" else "Thái Âm"
            st = next((x for x in _all_st(_host_of(z, tg)) if x.name == tg), None)
            if st is not None and st.brightness in ("Miếu", "Vượng"):
                p2 += 1
                p2_h.append(t(18, tg, lb, st.brightness))
            elif st is not None and st.sihua_transform == "Hóa Kỵ" and st.brightness == "Hãm":
                p2 -= 2
                p2_c.append(t(19, tg, lb))
            pt = _pal_of(z, "Phu Thê")
            if _has_sh(pt, "Hóa Kỵ") or _cnt(pt, _SAT) >= 2:
                p2 -= 2
                p2_c.append(t(20, lb))
    elif fam:
        m_a = set(s_a.menh_major_stars)
        m_b = set(s_b.menh_major_stars)
        a_tu_m = any(s in m_b for s in s_a.tu_tuc_major_stars)
        b_ph_m = any(s in m_a for s in s_b.phu_mau_major_stars)
        b_tu_m = any(s in m_a for s in s_b.tu_tuc_major_stars)
        a_ph_m = any(s in m_b for s in s_a.phu_mau_major_stars)
        a_tu_t = any(s in t_b for s in s_a.tu_tuc_major_stars)
        b_ph_t = any(s in t_a for s in s_b.phu_mau_major_stars)
        b_tu_t = any(s in t_a for s in s_b.tu_tuc_major_stars)
        a_ph_t = any(s in t_b for s in s_a.phu_mau_major_stars)
        if (a_tu_m and b_ph_m) or (b_tu_m and a_ph_m):
            p2 += 9
            p2_h.append(t(51))
        elif a_tu_m or b_ph_m or b_tu_m or a_ph_m:
            p2 += 6
            p2_h.append(t(52))
        elif (a_tu_t and b_ph_t) or (b_tu_t and a_ph_t):
            p2 += 5
            p2_h.append(t(53))
        elif a_tu_t or b_ph_t or b_tu_t or a_ph_t:
            p2 += 2
            p2_h.append(t(54))
        for z, lb in ((z_a, s_a.label), (z_b, s_b.label)):
            pm = _pal_of(z, "Phụ Mẫu")
            tt = _pal_of(z, "Tử Tức")
            ky = _has_sh(pm, "Hóa Kỵ") or _has_sh(tt, "Hóa Kỵ")
            warm = any(x in ("Thiên Đồng", "Thiên Lương") for x in (*_majors(pm), *_majors(tt)))
            if (_cnt(pm, _CAT) + _cnt(tt, _CAT) >= 2 or warm) and not ky:
                p2 += 2
                p2_h.append(t(55, lb))
            if ky or _cnt(pm, _SAT) >= 2 or _cnt(tt, _SAT) >= 2:
                p2 -= 2
                p2_c.append(t(56, lb))
    else:
        ab = any(s in t_b for s in (*s_a.quan_loc_major_stars, *s_a.tai_bach_major_stars))
        ba = any(s in t_a for s in (*s_b.quan_loc_major_stars, *s_b.tai_bach_major_stars))
        if ab and ba:
            p2 += 7
            p2_h.append(t(21))
        elif ab or ba:
            p2 += 4
            p2_h.append(t(22))
        for z, lb in ((z_a, s_a.label), (z_b, s_b.label)):
            nb = _pal_of(z, "Nô Bộc")
            hd = _pal_of(z, "Huynh Đệ")
            ky = _has_sh(nb, "Hóa Kỵ") or _has_sh(hd, "Hóa Kỵ")
            if _cnt(nb, _CAT) + _cnt(hd, _CAT) >= 2 and not ky:
                p2 += 2
                p2_h.append(t(23, lb))
            if ky or ("Cự Môn" in _majors(nb) and _cnt(nb, _SAT) >= 1):
                p2 -= 2
                p2_c.append(t(24, lb))
    p2 = _clamp(p2, 5, 25)

    # Pillar 3: Phi Hóa Tương Tác Chéo (/25)
    p3 = 15
    p3_h: list[str] = []
    p3_c: list[str] = []
    if mar:
        k_pal = frozenset({"Mệnh", "Phu Thê", "Phúc Đức", "Điền Trạch", "Tài Bạch"})
    elif fam:
        k_pal = frozenset({"Mệnh", "Phụ Mẫu", "Tử Tức", "Phúc Đức", "Điền Trạch"})
    else:
        k_pal = frozenset({"Mệnh", "Quan Lộc", "Tài Bạch", "Thiên Di", "Nô Bộc"})
    lk_ab = 0
    lk_ba = 0
    qn = 0
    ky_ab = False
    ky_ba = False
    for fl in flights:
        dst_z = z_b if fl.direction == "A_TO_B" else z_a
        opp = dst_z.palaces[(fl.target_branch_index + 6) % 12].palace_name
        if fl.transform in ("Hóa Lộc", "Hóa Khoa") and fl.target_palace_name in k_pal:
            p3 += 4 if fl.transform == "Hóa Lộc" else 3
            if fl.direction == "A_TO_B":
                lk_ab += 1
            else:
                lk_ba += 1
            p3_h.append(fl.note_vi)
        elif fl.transform == "Hóa Quyền" and fl.target_palace_name in k_pal:
            p3 += 2
            qn += 1
            p3_h.append(fl.note_vi)
        elif fl.transform == "Hóa Kỵ" and (
            fl.target_palace_name in k_pal
            or opp == "Mệnh"
            or (
                opp == "Phu Thê"
                if mar
                else (
                    opp in ("Phụ Mẫu", "Tử Tức")
                    if fam
                    else opp in ("Quan Lộc", "Tài Bạch")
                )
            )
        ):
            p3 -= 4
            if fl.direction == "A_TO_B":
                ky_ab = True
            else:
                ky_ba = True
            p3_c.append(fl.note_vi)
    p3 = _clamp(p3, 4, 25)

    bond_type: HopBanBondType = "BINH_HOA_DONG_HANH"
    if ky_ab and ky_ba and lk_ab + lk_ba == 0:
        bond_type = "NGHICH_DUYEN_CAN_TU"
    elif lk_ab >= 1 and lk_ba >= 1:
        bond_type = "SONG_LOC_GIAO_DUYEN"
    elif lk_ab + lk_ba >= 2:
        bond_type = "KHOA_LOC_TUONG_TRO"
    elif qn >= 1 and lk_ab + lk_ba >= 1:
        bond_type = "QUYEN_LOC_BO_KHUYET"
    bond_types = cat.get("bondTypes", {})
    bond_type_label_vi = (
        str(bond_types.get(bond_type, bond_type)) if isinstance(bond_types, dict) else bond_type
    )

    # Pillar 4: Bổ Khuyết Bát Tự & Dụng Thần (/15)
    p4 = 8
    p4_h: list[str] = []
    p4_c: list[str] = []
    el_a, el_b = c_a.bazi.day_master_element_vi, c_b.bazi.day_master_element_vi
    if abs(c_a.bazi.day_master_stem_index - c_b.bazi.day_master_stem_index) == 5:
        p4 += 4
        p4_h.append(t(25, s_a.day_master_vi, s_b.day_master_vi))
    elif _GEN.get(el_a) == el_b or _GEN.get(el_b) == el_a:
        p4 += 2
        p4_h.append(t(26, el_a, el_b))
    d_a = c_a.bazi.day_pillar.pillar.branch_index
    d_b = c_b.bazi.day_pillar.pillar.branch_index
    diff = floor_mod(d_a - d_b, 12)
    if floor_mod(d_a + d_b, 12) == 1 or diff in (4, 8):
        p4 += 2
        p4_h.append(t(27, BRANCHES_VI[d_a], BRANCHES_VI[d_b]))
    elif diff == 6:
        p4 -= 2
        p4_c.append(t(28, BRANCHES_VI[d_a], BRANCHES_VI[d_b]))
    st_a, st_b = _strong_els(c_a.bazi), _strong_els(c_b.bazi)
    ab_h = s_b.dung_than_element_vi in st_a or s_b.hy_than_element_vi in st_a
    ba_h = s_a.dung_than_element_vi in st_b or s_a.hy_than_element_vi in st_b
    if ab_h and ba_h:
        p4 += 3
        p4_h.append(t(29, s_a.dung_than_element_vi, s_b.dung_than_element_vi))
    elif ab_h or ba_h:
        p4 += 2
        p4_h.append(
            t(
                30,
                s_a.label if ab_h else s_b.label,
                s_b.dung_than_element_vi if ab_h else s_a.dung_than_element_vi,
            )
        )
    p4 = _clamp(p4, 3, 15)

    # Pillar 5: Đồng Pha Đại Hạn - Lưu Niên (/15)
    p5 = 11
    p5_h: list[str] = []
    p5_c: list[str] = []
    g_a = _dx_grade(z_a, c_a.temporal.lunar_active.lunar_year, yr)
    g_b = _dx_grade(z_b, c_b.temporal.lunar_active.lunar_year, yr)
    if g_a == 2 and g_b == 2:
        p5 = 14
        p5_h.append(t(31, yr))
    elif g_a == 0 and g_b == 0:
        p5 = 7
        p5_c.append(t(32, yr))
    elif g_a == 2 or g_b == 2:
        p5 = 12
        p5_h.append(t(33, s_a.label if g_a == 2 else s_b.label))
    else:
        p5_h.append(t(34))
    ty_b = floor_mod(yr - 4, 12)
    ln_a = z_a.palaces[ty_b].palace_name
    ln_b = z_b.palaces[ty_b].palace_name
    if mar and (
        ln_a == "Phu Thê"
        or ln_b == "Phu Thê"
        or _cnt(z_a.palaces[ty_b], _DAO) > 0
        or _cnt(z_b.palaces[ty_b], _DAO) > 0
    ):
        p5 = _clamp(p5 + 1, 4, 15)
        p5_h.append(t(35, yr))
    elif fam and any(
        ln_a == n or ln_b == n for n in ("Phụ Mẫu", "Tử Tức", "Điền Trạch", "Phúc Đức")
    ):
        p5 = _clamp(p5 + 1, 4, 15)
        p5_h.append(t(57, yr))
    elif not mar and not fam and any(ln_a == n or ln_b == n for n in ("Quan Lộc", "Tài Bạch")):
        p5 = _clamp(p5 + 1, 4, 15)
        p5_h.append(t(36, yr))

    p5_meta = (
        pillar_meta.get("dong_pha_dai_han_luu_nien") if isinstance(pillar_meta, dict) else None
    )
    p5_fmt = str(p5_meta[0]) if isinstance(p5_meta, list) and len(p5_meta) > 0 else "{0}"
    p5_title = p5_fmt.replace("{0}", str(yr), 1)
    p2_key = (
        "doi_chieu_cung_chuyen_trach_hon_nhan"
        if mar
        else (
            "doi_chieu_cung_chuyen_trach_cha_me_con_cai"
            if fam
            else "doi_chieu_cung_chuyen_trach_hop_tac"
        )
    )
    pillars = [
        mk("cot_cach_menh_phuc", "cot_cach_menh_phuc", p1, 20, (16, 13), p1_h, p1_c),
        mk("doi_chieu_cung_chuyen_trach", p2_key, p2, 25, (20, 15), p2_h, p2_c),
        mk(
            "phi_hoa_tuong_tac_cheo",
            "phi_hoa_tuong_tac_cheo",
            p3,
            25,
            (20, 15),
            p3_h,
            p3_c,
            None,
            bond_type_label_vi,
        ),
        mk("bo_khuyet_bat_tu_ngu_hanh", "bo_khuyet_bat_tu_ngu_hanh", p4, 15, (12, 9), p4_h, p4_c),
        mk(
            "dong_pha_dai_han_luu_nien",
            "dong_pha_dai_han_luu_nien",
            p5,
            15,
            (13, 10),
            p5_h,
            p5_c,
            p5_title,
        ),
    ]

    total_score = _clamp(p1 + p2 + p3 + p4 + p5, 15, 99)
    ratings = cat.get("ratings", [])
    matched_rating = next(
        (r for r in ratings if total_score >= int(r[0])),
        ratings[-1],
    )
    star_rating = cast(HopBanStarRating, int(matched_rating[1]))
    rating_label_vi = str(matched_rating[2])

    strengths_vi = [h for p in pillars for h in p.highlights_vi][:5]
    friction_points_vi = [c for p in pillars for c in p.cautions_vi][:4]

    mode_labels = cat.get("modeLabels", {})
    mode_label_vi = str(mode_labels.get(mode, mode)) if isinstance(mode_labels, dict) else mode

    if mar:
        advice = [
            t(40),
            t(41 if (ky_ab or ky_ba) else 42),
            t(
                43,
                s_a.label,
                s_a.archetype_label_vi.split(" (", 1)[0],
                s_b.label,
                s_b.archetype_label_vi.split(" (", 1)[0],
            ),
        ]
    elif fam:
        advice = [
            t(59),
            t(60 if (ky_ab or ky_ba) else 61),
            t(
                63,
                s_a.label,
                s_a.archetype_label_vi.split(" (", 1)[0],
                s_b.label,
                s_b.archetype_label_vi.split(" (", 1)[0],
            ),
        ]
    else:
        advice = [
            t(44),
            t(45 if len(friction_points_vi) > 0 else 46),
            t(47, yr),
        ]

    return HopBanModeEvaluationIR(
        mode=mode,
        mode_label_vi=mode_label_vi,
        total_score=total_score,
        star_rating=star_rating,
        rating_label_vi=rating_label_vi,
        bond_type=bond_type,
        bond_type_label_vi=bond_type_label_vi,
        headline_vi=t(
            37,
            t(38 if mar else (58 if fam else 39)),
            s_a.label,
            s_b.label,
            total_score,
            rating_label_vi,
            bond_type_label_vi,
        ),
        pillars=pillars,
        strengths_vi=strengths_vi,
        friction_points_vi=friction_points_vi,
        actionable_advice_vi=advice,
        best_timing_hint_vi=t(48 if mar else (62 if fam else 49), yr, yr + 2),
    )


def _coerce_chart(chart: ChartIR | Mapping[str, Any]) -> ChartIR:
    if isinstance(chart, ChartIR):
        return chart
    return ChartIR.model_validate(chart)


def _pick_zw(c: ChartIR, silo: ZiweiSilo) -> ZiweiChartIR:
    if silo == "nam-phai":
        return c.ziwei_nam_phai
    if silo == "toan-thu":
        return c.ziwei_toan_thu
    if silo == "bac-phai-phi-tinh":
        if c.ziwei_bac_phai_phi_tinh is not None:
            return c.ziwei_bac_phai_phi_tinh
        ln_year = (
            c.ziwei_nam_phai.luu_nien.target_year if c.ziwei_nam_phai.luu_nien is not None else None
        )
        return cast_ziwei_chart(c.temporal, c.gender, "bac-phai-phi-tinh", ln_year)
    raise ValueError(f"Invalid silo: {silo!r}")


def evaluate_hop_ban(
    chart_a: ChartIR | Mapping[str, Any],
    chart_b: ChartIR | Mapping[str, Any],
    silo: ZiweiSilo = "nam-phai",
    target_year: int | None = None,
    label_a: str | None = None,
    label_b: str | None = None,
) -> HopBanReportIR:
    """Evaluate deterministic 3-mode Hợp Bàn synastry between two compiled charts."""
    c_a = _coerce_chart(chart_a)
    c_b = _coerce_chart(chart_b)
    cat = _get_catalog()
    z_a = _pick_zw(c_a, silo)
    z_b = _pick_zw(c_b, silo)

    if target_year is not None:
        if isinstance(target_year, bool) or not isinstance(target_year, int):
            raise ValueError(f"Invalid target_year: {target_year!r}")
        eff_target_year = target_year
    elif z_a.luu_nien is not None:
        eff_target_year = z_a.luu_nien.target_year
    elif z_b.luu_nien is not None:
        eff_target_year = z_b.luu_nien.target_year
    else:
        eff_target_year = datetime.fromtimestamp(time.time() + 7 * 3600, tz=UTC).year

    trimmed_a = label_a.strip(_JS_WS) if isinstance(label_a, str) else ""
    trimmed_b = label_b.strip(_JS_WS) if isinstance(label_b, str) else ""
    eff_label_a = trimmed_a or _fmt(cat, 0)
    eff_label_b = trimmed_b or _fmt(cat, 1)

    person_a = _summarize(c_a, z_a, eff_label_a, eff_target_year, cat)
    person_b = _summarize(c_b, z_b, eff_label_b, eff_target_year, cat)
    cross_flights = _build_flights(c_a, z_a, eff_label_a, c_b, z_b, eff_label_b, cat)

    return HopBanReportIR(
        schema_version="1.0.0",
        silo=silo,
        target_year=eff_target_year,
        person_a=person_a,
        person_b=person_b,
        cross_phi_hoa_flights=cross_flights,
        hon_nhan=_eval_mode(
            "HON_NHAN", c_a, z_a, person_a, c_b, z_b, person_b, cross_flights, eff_target_year, cat
        ),
        hop_tac=_eval_mode(
            "HOP_TAC", c_a, z_a, person_a, c_b, z_b, person_b, cross_flights, eff_target_year, cat
        ),
        cha_me_con_cai=_eval_mode(
            "CHA_ME_CON_CAI",
            c_a,
            z_a,
            person_a,
            c_b,
            z_b,
            person_b,
            cross_flights,
            eff_target_year,
            cat,
        ),
    )
