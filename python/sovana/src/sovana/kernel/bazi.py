"""Quantitative Four Pillars (Bazi / Tứ Trụ Tử Bình) engine."""

from __future__ import annotations

import re

from sovana.geo_time.data import load_ephemeris
from sovana.geo_time.ephemeris import (
    BRANCHES_VI,
    STEMS_VI,
    civil_from_epoch_day,
    epoch_day_from_civil,
    floor_mod,
    format_iso_date,
    get_civil_month_days,
    js_round,
)
from sovana.geo_time.models import NormalizedBirthTemporal, PillarPair
from sovana.kernel.data import load_bazi_axiom
from sovana.kernel.models import (
    BaziAxiomSpec,
    BaziBranchInteractionIR,
    BaziChartIR,
    BaziDaiVanIR,
    BaziDaiVanStartDetailIR,
    BaziDieuHauIR,
    BaziDungThanSynthesisIR,
    BaziHiddenStemIR,
    BaziInteractionsIR,
    BaziLuuNguyetIR,
    BaziLuuNienIR,
    BaziPhuUcDungThanIR,
    BaziPillarDetailIR,
    BaziPillarPosition,
    BaziSpecialPattern,
    BaziStemInteractionIR,
    BaziStrengthBreakdownIR,
    BaziStrengthClass,
    BaziThanSatEntryIR,
    Direction,
    Gender,
)
from sovana.kernel.ziwei import sexagenary_index

ELEMENTS_VI: tuple[str, str, str, str, str] = ("Mộc", "Hỏa", "Thổ", "Kim", "Thủy")
_ELEM_IDX: dict[str, int] = {e: i for i, e in enumerate(ELEMENTS_VI)}
_PHASE_BY_DIFF: tuple[int, ...] = (0, 2, 3, 4, 1)


def stem_element_index(stem_index: int) -> int:
    return stem_index // 2


def compute_ten_god_index(day_master_stem: int, target_stem: int) -> int:
    rel = floor_mod(stem_element_index(target_stem) - stem_element_index(day_master_stem), 5)
    return rel * 2 + (0 if day_master_stem % 2 == target_stem % 2 else 1)


def _fmt(tpl: str, *args: object) -> str:
    return re.sub(r"\{(\d+)\}", lambda m: str(args[int(m.group(1))]), tpl)


def _make_pillar_pair(stem_index: int, branch_index: int) -> PillarPair:
    s = floor_mod(stem_index, 10)
    b = floor_mod(branch_index, 12)
    return PillarPair(
        stem_index=s,
        branch_index=b,
        stem_vi=STEMS_VI[s],
        branch_vi=BRANCHES_VI[b],
        label_vi=f"{STEMS_VI[s]} {BRANCHES_VI[b]}",
    )


def _tuan_khong_of(s: int, b: int) -> tuple[int, int]:
    return (floor_mod(b + 9 - s + 1, 12), floor_mod(b + 9 - s + 2, 12))


def compute_bazi_trang_sinh(day_master_stem: int, branch_index: int) -> str:
    ax = load_bazi_axiom()
    offs = ax.trang_sinh_start_by_stem or (1, 6, 10, 9, 10, 9, 7, 0, 4, 3)
    stages = ax.trang_sinh_stages_vi
    off = offs[floor_mod(day_master_stem, 10)]
    step = branch_index if day_master_stem % 2 == 0 else -branch_index
    return stages[floor_mod(off + step, 12)] if stages else ""


def _compute_seconds_to_target_jie(
    temporal: NormalizedBirthTemporal,
    direction: Direction,
) -> int:
    eph = load_ephemeris()
    instant_ms = temporal.true_solar_time.instant_unix_ms
    cur_idx = temporal.solar_term.index
    if direction == 1:
        k = cur_idx + 1
        while k < len(eph.solar_terms):
            if (eph.first_solar_term_index + k) % 2 == 1:
                return max(0, (eph.solar_terms[k] - instant_ms) // 1000)
            k += 1
        raise IndexError(f"Next Jie solar term out of ephemeris bounds for {instant_ms}")
    k = cur_idx
    while k >= 0:
        if (eph.first_solar_term_index + k) % 2 == 1:
            return max(0, (instant_ms - eph.solar_terms[k]) // 1000)
        k -= 1
    raise IndexError(f"Previous Jie solar term out of ephemeris bounds for {instant_ms}")


def _compute_dai_van_start_detail(
    temporal: NormalizedBirthTemporal,
    seconds_to_target_jie: int,
) -> BaziDaiVanStartDetailIR:
    total_minutes = seconds_to_target_jie // 60
    years = total_minutes // 4320
    rem = total_minutes - years * 4320
    months = rem // 360
    rem -= months * 360
    days = rem // 12
    hours = (rem - days * 12) * 2

    base = temporal.true_solar_time
    sy = base.year + years
    sm = base.month
    sd = base.day
    if sm == 2 and sd > 28 and not ((sy % 4 == 0 and sy % 100 != 0) or sy % 400 == 0):
        sd = 28
    total_months = sy * 12 + (sm - 1) + months
    sy = total_months // 12
    sm = (total_months % 12) + 1
    sd = min(sd, get_civil_month_days(sy, sm))

    extra_days = (
        base.hour * 3600 + base.minute * 60 + base.second + (days * 24 + hours) * 3600
    ) // 86400
    start_y, start_m, start_d = civil_from_epoch_day(epoch_day_from_civil(sy, sm, sd) + extra_days)
    return BaziDaiVanStartDetailIR(
        years=years,
        months=months,
        days=days,
        hours=hours,
        start_solar_iso=format_iso_date(start_y, start_m, start_d),
        start_solar_year=start_y,
        nominal_start_age=max(1, start_y - base.year + 1),
    )


def _compute_phu_uc_dung_than(
    dm_elem_idx: int,
    strength_class: BaziStrengthClass,
    scores: dict[str, int],
    tpls: dict[str, str],
) -> BaziPhuUcDungThanIR:
    def score_of(idx: int) -> int:
        return scores.get(ELEMENTS_VI[floor_mod(idx, 5)], 0)

    self_idx = dm_elem_idx
    res_idx = floor_mod(dm_elem_idx - 1, 5)
    out_idx = floor_mod(dm_elem_idx + 1, 5)
    wealth_idx = floor_mod(dm_elem_idx + 2, 5)
    off_idx = floor_mod(dm_elem_idx + 3, 5)

    thieu_hanh = [
        el
        for el, _ in sorted(
            ((ELEMENTS_VI[i], score_of(i)) for i in range(5) if score_of(i) < 800),
            key=lambda x: x[1],
        )
    ]
    favored = (
        {out_idx, wealth_idx, off_idx}
        if strength_class == "THAN_VUONG"
        else ({res_idx, self_idx} if strength_class == "THAN_NHUOC" else {0, 1, 2, 3, 4})
    )

    best: tuple[int, int, int, int] | None = None
    for a in range(5):
        b = floor_mod(a + 2, 5)
        m = floor_mod(a + 1, 5)
        sa, sb, sm = score_of(a), score_of(b), score_of(m)
        if sa >= 2000 and sb >= 2000 and sm < 1200 and m in favored:
            clash_sum = sa + sb - sm
            if best is None or clash_sum > best[3]:
                best = (a, m, b, clash_sum)

    if best is not None:
        src, d_idx, tgt, _ = best
        if strength_class == "THAN_VUONG":
            unfav = {res_idx, self_idx}
            h_idx = next(
                i for i in (tgt, src, out_idx, wealth_idx, off_idx) if i != d_idx and i not in unfav
            )
            k_idxs = [res_idx, self_idx]
        elif strength_class == "THAN_NHUOC":
            unfav = {off_idx, wealth_idx, out_idx}
            h_idx = next(i for i in (tgt, src, res_idx, self_idx) if i != d_idx and i not in unfav)
            k_idxs = sorted((off_idx, wealth_idx, out_idx), key=score_of, reverse=True)[:2]
        else:
            strong = src if score_of(src) >= score_of(tgt) else tgt
            h_idx = tgt if score_of(src) >= score_of(tgt) else src
            rem = sorted(
                (i for i in range(5) if i not in (d_idx, h_idx, strong)), key=score_of, reverse=True
            )
            k_idxs = [strong, rem[0]] if (rem and score_of(rem[0]) >= 2000) else [strong]
        dung, hy, ky = ELEMENTS_VI[d_idx], ELEMENTS_VI[h_idx], [ELEMENTS_VI[i] for i in k_idxs]
        return BaziPhuUcDungThanIR(
            method="THONG_QUAN",
            dung_than_element_vi=dung,
            hy_than_element_vi=hy,
            ky_than_elements_vi=ky,
            thieu_hanh_elements_vi=thieu_hanh,
            summary_vi=_fmt(tpls.get("thongQuan", ""), dung, hy, ", ".join(ky)),
        )

    if strength_class == "THAN_VUONG":
        cands = (out_idx, wealth_idx, off_idx)
        if (score_of(res_idx) >= 2500 and score_of(out_idx) < 1200) or score_of(out_idx) < 800:
            d_idx = out_idx
        else:
            d_idx = out_idx
            for cand in cands:
                if score_of(cand) > score_of(d_idx):
                    d_idx = cand
        h_idx = wealth_idx if d_idx == out_idx else (out_idx if d_idx == wealth_idx else wealth_idx)
        dung, hy, ky = (
            ELEMENTS_VI[d_idx],
            ELEMENTS_VI[h_idx],
            [ELEMENTS_VI[res_idx], ELEMENTS_VI[self_idx]],
        )
        return BaziPhuUcDungThanIR(
            method="PHU_UC",
            dung_than_element_vi=dung,
            hy_than_element_vi=hy,
            ky_than_elements_vi=ky,
            thieu_hanh_elements_vi=thieu_hanh,
            summary_vi=_fmt(tpls.get("vuong", ""), dung, hy, ", ".join(ky)),
        )

    if strength_class == "THAN_NHUOC":
        d_idx = (
            self_idx
            if (score_of(wealth_idx) >= 2600 and score_of(self_idx) <= score_of(res_idx))
            else res_idx
        )
        h_idx = self_idx if d_idx == res_idx else res_idx
        k_idxs = sorted((off_idx, wealth_idx, out_idx), key=score_of, reverse=True)[:2]
        dung, hy, ky = ELEMENTS_VI[d_idx], ELEMENTS_VI[h_idx], [ELEMENTS_VI[i] for i in k_idxs]
        return BaziPhuUcDungThanIR(
            method="PHU_UC",
            dung_than_element_vi=dung,
            hy_than_element_vi=hy,
            ky_than_elements_vi=ky,
            thieu_hanh_elements_vi=thieu_hanh,
            summary_vi=_fmt(tpls.get("nhuoc", ""), dung, hy, ", ".join(ky)),
        )

    ranked_weak = sorted((out_idx, wealth_idx, res_idx, off_idx), key=score_of)
    d_idx, h_idx = ranked_weak[0], ranked_weak[1]
    max_idx = max((i for i in range(5) if i not in (d_idx, h_idx)), key=score_of)
    dung, hy, ky = ELEMENTS_VI[d_idx], ELEMENTS_VI[h_idx], [ELEMENTS_VI[max_idx]]
    return BaziPhuUcDungThanIR(
        method="CAN_BANG_DIEU_TIET",
        dung_than_element_vi=dung,
        hy_than_element_vi=hy,
        ky_than_elements_vi=ky,
        thieu_hanh_elements_vi=thieu_hanh,
        summary_vi=_fmt(tpls.get("canBang", ""), dung, hy, ky[0]),
    )


def _tam_hop_group(b: int) -> int:
    if b in (2, 6, 10):
        return 0
    if b in (8, 0, 4):
        return 1
    if b in (5, 9, 1):
        return 2
    return 3


def _compute_bazi_than_sat(
    four_pillars: tuple[BaziPillarDetailIR, ...],
    dm_stem: int,
    year_branch: int,
    month_branch: int,
    day_branch: int,
    ax: BaziAxiomSpec,
) -> list[BaziThanSatEntryIR]:
    cat = ax.than_sat_catalog
    if cat is None:
        return []
    out: list[BaziThanSatEntryIR] = []

    def add(
        name_vi: str, targets: tuple[int, ...] | list[int], category: str, meaning_vi: str
    ) -> None:
        pos: list[BaziPillarPosition] = []
        br_vi: list[str] = []
        for p in four_pillars:
            if p.pillar.branch_index in targets:
                pos.append(p.position)
                if p.pillar.branch_vi not in br_vi:
                    br_vi.append(p.pillar.branch_vi)
        if pos:
            out.append(
                BaziThanSatEntryIR(
                    name_vi=name_vi,
                    pillar_positions=pos,
                    branches_vi=br_vi,
                    category=category,  # type: ignore[arg-type]
                    meaning_vi=meaning_vi,
                )
            )

    dp = four_pillars[2]
    if dp.pillar.label_vi in cat.khoi_cuong_labels:
        out.append(
            BaziThanSatEntryIR(
                name_vi="Khôi Cương",
                pillar_positions=["day"],
                branches_vi=[dp.pillar.branch_vi],
                category="trung",
                meaning_vi=cat.khoi_cuong_meaning_vi,
            )
        )
    for i, (nm, ctg, rows, mng) in enumerate(cat.by_stem):
        add(nm, rows[dm_stem], ctg, mng)
        if i == 6:
            add("Thiên Y", (floor_mod(month_branch - 1, 12),), "cat", cat.thien_y_meaning_vi)
    yg, dg = _tam_hop_group(year_branch), _tam_hop_group(day_branch)
    for nm, ctg, row, mng in cat.by_tam_hop:
        add(nm, (row[yg], row[dg]), ctg, mng)
    return out


def _detect_bazi_interactions(
    slots: list[tuple[str, int, int]],
    month_branch: int,
    ax: BaziAxiomSpec,
    focus_pos: str | None = None,
) -> BaziInteractionsIR:
    ic = ax.interactions_catalog
    b_els = ax.branch_elements_vi
    if ic is None:
        return BaziInteractionsIR(stem_interactions=[], branch_interactions=[], summary_tags=[])

    stem_counts = [0] * 10
    for _, s, _ in slots:
        stem_counts[s] += 1

    stem_inters: list[BaziStemInteractionIR] = []
    branch_inters: list[BaziBranchInteractionIR] = []

    for i in range(len(slots)):
        for j in range(i + 1, len(slots)):
            p1, s1, _ = slots[i]
            p2, s2, _ = slots[j]
            if focus_pos is not None and p1 != focus_pos and p2 != focus_pos:
                continue
            is_adj = (focus_pos is not None) or (j == i + 1)
            if abs(s1 - s2) == 5:
                hit = next(
                    (r for r in ic.ngu_hop if (s1, s2) in ((r[0], r[1]), (r[1], r[0]))), None
                )
                if hit is not None:
                    if stem_counts[hit[0]] + stem_counts[hit[1]] >= 3:
                        hoa = "TRANH_HOP"
                    elif is_adj and month_branch in hit[4]:
                        hoa = "HOP_HOA"
                    else:
                        hoa = "HOP_BAN"
                    stem_inters.append(
                        BaziStemInteractionIR(
                            kind="NGU_HOP",
                            positions=[p1, p2],
                            stems_vi=(STEMS_VI[s1], STEMS_VI[s2]),
                            classical_name_vi=hit[3],
                            result_element_vi=hit[2],
                            hoa_status=hoa,  # type: ignore[arg-type]
                            is_adjacent=is_adj,
                        )
                    )
            elif abs(s1 - s2) == 6:
                stem_inters.append(
                    BaziStemInteractionIR(
                        kind="THIEN_CAN_XUNG",
                        positions=[p1, p2],
                        stems_vi=(STEMS_VI[s1], STEMS_VI[s2]),
                        classical_name_vi="Thiên Can Tương Xung",
                        result_element_vi=None,
                        hoa_status=None,
                        is_adjacent=is_adj,
                    )
                )

    complete_tam_hop: set[str] = set()

    def check_triad(b0: int, b1: int, b2: int, el: str, kind: str, subtype: str | None) -> None:
        p0 = [sl for sl in slots if sl[2] == b0]
        p1 = [sl for sl in slots if sl[2] == b1]
        p2 = [sl for sl in slots if sl[2] == b2]
        if not p0 or not p1 or not p2:
            return
        chosen = [p0[0], p1[0], p2[0]]
        if focus_pos is not None and not any(sl[0] == focus_pos for sl in chosen):
            return
        if kind == "TAM_HOP":
            complete_tam_hop.add(el)
        hoa = (
            "HOP_HOA" if (month_branch in (b0, b1, b2) or b_els[month_branch] == el) else "HOP_BAN"
        )
        branch_inters.append(
            BaziBranchInteractionIR(
                kind=kind,  # type: ignore[arg-type]
                positions=[sl[0] for sl in chosen],
                branches_vi=[BRANCHES_VI[b0], BRANCHES_VI[b1], BRANCHES_VI[b2]],
                result_element_vi=el,
                alt_element_vi=None,
                hoa_status=hoa,  # type: ignore[arg-type]
                subtype=subtype,
                overridden_by_luc_hop=False,
            )
        )

    for b0, b1, b2, el in ic.tam_hop:
        check_triad(b0, b1, b2, el, "TAM_HOP", None)
    for b0, b1, b2, el, sub in ic.tam_hoi:
        check_triad(b0, b1, b2, el, "TAM_HOI", sub)

    for i in range(len(slots)):
        for j in range(i + 1, len(slots)):
            p1, _, b1 = slots[i]
            p2, _, b2 = slots[j]
            if focus_pos is not None and p1 != focus_pos and p2 != focus_pos:
                continue
            pos = [p1, p2]
            br = [BRANCHES_VI[b1], BRANCHES_VI[b2]]

            def push_br(
                kind: str,
                res: str | None,
                alt: str | None,
                hoa: str | None,
                sub: str | None,
                over: bool = False,
                _pos: list[str] = pos,
                _br: list[str] = br,
            ) -> None:
                branch_inters.append(
                    BaziBranchInteractionIR(
                        kind=kind,  # type: ignore[arg-type]
                        positions=_pos,
                        branches_vi=_br,
                        result_element_vi=res,
                        alt_element_vi=alt,
                        hoa_status=hoa,  # type: ignore[arg-type]
                        subtype=sub,
                        overridden_by_luc_hop=over,
                    )
                )

            lh = next((r for r in ic.luc_hop if (b1, b2) in ((r[0], r[1]), (r[1], r[0]))), None)
            if lh is not None:
                m_el = b_els[month_branch]
                hoa_lh = (
                    "HOP_HOA"
                    if (m_el == lh[2] or (lh[3] is not None and m_el == lh[3]))
                    else "HOP_BAN"
                )
                push_br("LUC_HOP", lh[2], lh[3], hoa_lh, None)
            if (b1 + 6) % 12 == b2:
                sub_x = "TU_CHINH" if b1 % 3 == 0 else ("TU_KHO" if b1 % 3 == 1 else "TU_SINH")
                push_br("LUC_XUNG", None, None, None, sub_x)
            if b1 != b2:
                th = next(
                    (
                        r
                        for r in ic.tam_hop
                        if r[3] not in complete_tam_hop
                        and b1 in (r[0], r[1], r[2])
                        and b2 in (r[0], r[1], r[2])
                    ),
                    None,
                )
                if th is not None:
                    has_s = b1 == th[0] or b2 == th[0]
                    has_v = b1 == th[1] or b2 == th[1]
                    push_br(
                        "BAN_TAM_HOP",
                        th[3],
                        None,
                        None,
                        "SINH_VUONG"
                        if (has_s and has_v)
                        else ("VUONG_MO" if has_v else "CUNG_CUC"),
                    )

            if b1 == b2 and b1 in (4, 6, 9, 11):
                push_br("TAM_HINH", None, None, None, "TU_HINH")
            elif (b1, b2) in ((0, 3), (3, 0)):
                push_br("TAM_HINH", None, None, None, "VO_LE")
            elif b1 != b2 and b1 in (2, 5, 8) and b2 in (2, 5, 8):
                push_br("TAM_HINH", None, None, None, "VO_AN")
            elif b1 != b2 and b1 in (1, 10, 7) and b2 in (1, 10, 7):
                push_br("TAM_HINH", None, None, None, "THI_THE")

            if any((b1, b2) in ((r[0], r[1]), (r[1], r[0])) for r in ic.luc_hai):
                push_br("LUC_HAI", None, None, None, None)
            tp = next((r for r in ic.tuong_pha if (b1, b2) in ((r[0], r[1]), (r[1], r[0]))), None)
            if tp is not None:
                push_br("TUONG_PHA", None, None, None, None, tp[2])

    tags: list[str] = sorted(
        {str(x.kind) for x in stem_inters} | {str(x.kind) for x in branch_inters}
    )
    return BaziInteractionsIR(
        stem_interactions=stem_inters, branch_interactions=branch_inters, summary_tags=tags
    )


def cast_bazi_chart(
    temporal: NormalizedBirthTemporal,
    gender: Gender,
    target_year: int | None = None,
) -> BaziChartIR:
    if gender not in ("male", "female"):
        raise ValueError(f"Invalid gender: {gender!r}")
    if target_year is not None and (
        isinstance(target_year, bool)
        or not isinstance(target_year, int)
        or target_year < 1900
        or target_year > 2100
    ):
        raise ValueError(f"Invalid targetYear {target_year}; must be integer in [1900, 2100]")

    ax = load_bazi_axiom()
    b_els = ax.branch_elements_vi
    dm_stem = temporal.pillars.day_pillar.stem_index
    dm_elem_idx = stem_element_index(dm_stem)
    dm_elem_vi = ELEMENTS_VI[dm_elem_idx]
    month_branch = temporal.pillars.bazi_month_pillar.branch_index
    is_yang_year = temporal.pillars.bazi_year_pillar.stem_index % 2 == 0
    direction: Direction = 1 if is_yang_year == (gender == "male") else -1

    def ten_god_name(target_stem: int) -> str:
        return ax.ten_gods_names_vi[compute_ten_god_index(dm_stem, target_stem)]

    def build_hidden(b: int) -> list[BaziHiddenStemIR]:
        return [
            BaziHiddenStemIR(
                stem_index=hs.stem_index,
                stem_vi=STEMS_VI[hs.stem_index],
                element_vi=ELEMENTS_VI[stem_element_index(hs.stem_index)],
                weight_bps=hs.weight_bps,
                ten_god=ten_god_name(hs.stem_index),
            )
            for hs in ax.hidden_stems_by_branch[str(b)]
        ]

    def build_pillar(position: BaziPillarPosition, pillar: PillarPair) -> BaziPillarDetailIR:
        s, b = pillar.stem_index, pillar.branch_index
        nap_am = ax.nap_am60[sexagenary_index(s, b)]
        tk0, tk1 = _tuan_khong_of(s, b)
        return BaziPillarDetailIR(
            position=position,
            pillar=pillar,
            stem_element_vi=ELEMENTS_VI[stem_element_index(s)],
            branch_element_vi=b_els[b],
            stem_ten_god="Nhật Chủ" if position == "day" else ten_god_name(s),
            hidden_stems=build_hidden(b),
            nap_am_vi=nap_am.nap_am_vi,
            nap_am_element_vi=nap_am.element_vi,
            trang_sinh_vi=compute_bazi_trang_sinh(dm_stem, b),
            tuan_khong_branches=(tk0, tk1),
            tuan_khong_vi=(BRANCHES_VI[tk0], BRANCHES_VI[tk1]),
        )

    year_pillar = build_pillar("year", temporal.pillars.bazi_year_pillar)
    month_pillar = build_pillar("month", temporal.pillars.bazi_month_pillar)
    day_pillar = build_pillar("day", temporal.pillars.day_pillar)
    hour_pillar = build_pillar("hour", temporal.pillars.hour_pillar)
    four_pillars = (year_pillar, month_pillar, day_pillar, hour_pillar)

    res_idx = floor_mod(dm_elem_idx - 1, 5)
    out_idx = floor_mod(dm_elem_idx + 1, 5)
    wealth_idx = floor_mod(dm_elem_idx + 2, 5)
    off_idx = floor_mod(dm_elem_idx + 3, 5)

    natal_slots: list[tuple[str, int, int]] = [
        (str(p.position), p.pillar.stem_index, p.pillar.branch_index) for p in four_pillars
    ]
    interactions = _detect_bazi_interactions(natal_slots, month_branch, ax)

    sup_els = {dm_elem_vi, ELEMENTS_VI[res_idx]}
    all_xung_pos: set[str] = set()
    for bi in interactions.branch_interactions:
        if bi.kind == "LUC_XUNG":
            for pos in bi.positions:
                all_xung_pos.add(pos)

    unbroken_hostile_branches: dict[int, int] = {}
    for bi in interactions.branch_interactions:
        if (
            bi.kind in ("TAM_HOI", "TAM_HOP")
            and bi.result_element_vi not in sup_els
            and not any(pos in all_xung_pos for pos in bi.positions)
        ):
            res_el = _ELEM_IDX.get(bi.result_element_vi or "")
            if res_el is not None:
                for b_vi in bi.branches_vi:
                    if b_vi in BRANCHES_VI:
                        unbroken_hostile_branches[BRANCHES_VI.index(b_vi)] = res_el

    has_unabsorbed_strong_branch_root = any(
        p.pillar.branch_index not in unbroken_hostile_branches
        and any(
            stem_element_index(hs.stem_index) in (dm_elem_idx, res_idx) and hs.weight_bps >= 600
            for hs in p.hidden_stems
        )
        for p in four_pillars
    )
    apply_hostile_frame_transfer = (
        month_branch in unbroken_hostile_branches and not has_unabsorbed_strong_branch_root
    )

    elem_raw = [0, 0, 0, 0, 0]
    has_el_root = [False, False, False, False, False]
    has_el_main = [False, False, False, False, False]
    for p in four_pillars:
        for hs in p.hidden_stems:
            he = stem_element_index(hs.stem_index)
            if hs.weight_bps >= 300:
                has_el_root[he] = True
            if hs.weight_bps >= 600:
                has_el_main[he] = True
    for p in four_pillars:
        se = stem_element_index(p.pillar.stem_index)
        child_e = (se + 1) % 5
        if has_el_root[se] or has_el_main[child_e]:
            stem_w = 1_000_000
        else:
            mult = ax.seasonal_multiplier_bps[ELEMENTS_VI[se]][month_branch]
            if mult <= 650:
                stem_w = mult * 500
            elif mult < 1000:
                stem_w = mult * 1000
            else:
                stem_w = 1_000_000
        elem_raw[se] += stem_w
        absorbed_target = (
            unbroken_hostile_branches.get(p.pillar.branch_index)
            if apply_hostile_frame_transfer
            else None
        )
        for hs in p.hidden_stems:
            he = stem_element_index(hs.stem_index)
            w = hs.weight_bps * ax.seasonal_multiplier_bps[ELEMENTS_VI[he]][month_branch]
            if absorbed_target is not None and he in (dm_elem_idx, res_idx):
                transferred = (w * 3) // 4
                elem_raw[he] += w - transferred
                elem_raw[absorbed_target] += transferred
                continue
            elem_raw[he] += w

    total_raw = sum(elem_raw)
    day_master_score_bps = js_round(
        ((elem_raw[dm_elem_idx] + elem_raw[res_idx]) * 10_000) / total_raw
    )

    def strength_of(s: int) -> BaziStrengthClass:
        return "THAN_VUONG" if s >= 5200 else ("THAN_NHUOC" if s <= 4400 else "CAN_BANG")

    element_scores_bps = {
        ELEMENTS_VI[i]: js_round((elem_raw[i] * 10_000) / total_raw) for i in range(5)
    }

    seconds_to_target_jie = _compute_seconds_to_target_jie(temporal, direction)
    dai_van_start_age_months = seconds_to_target_jie // 21_600
    dai_van_start_detail = _compute_dai_van_start_detail(temporal, seconds_to_target_jie)
    dai_van_start_age_years = dai_van_start_detail.nominal_start_age

    dai_van: list[BaziDaiVanIR] = []
    for k in range(1, 11):
        dv_pillar = _make_pillar_pair(
            temporal.pillars.bazi_month_pillar.stem_index + direction * k,
            temporal.pillars.bazi_month_pillar.branch_index + direction * k,
        )
        start_age = dai_van_start_age_years + (k - 1) * 10
        start_year = dai_van_start_detail.start_solar_year + (k - 1) * 10
        nap_am = ax.nap_am60[sexagenary_index(dv_pillar.stem_index, dv_pillar.branch_index)]
        tk0, tk1 = _tuan_khong_of(dv_pillar.stem_index, dv_pillar.branch_index)
        dai_van.append(
            BaziDaiVanIR(
                index=k,
                pillar=dv_pillar,
                start_age=start_age,
                end_age=start_age + 9,
                start_year=start_year,
                end_year=start_year + 9,
                stem_ten_god=ten_god_name(dv_pillar.stem_index),
                nap_am_vi=nap_am.nap_am_vi,
                element_vi=ELEMENTS_VI[stem_element_index(dv_pillar.stem_index)],
                truong_sinh_vi=compute_bazi_trang_sinh(dm_stem, dv_pillar.branch_index),
                tuan_khong_branches=(tk0, tk1),
                tuan_khong_vi=(BRANCHES_VI[tk0], BRANCHES_VI[tk1]),
            )
        )

    raw_dh = ax.cung_thong_bao_giam_dieu_hau[str(dm_stem)][str(month_branch)]
    dieu_hau = BaziDieuHauIR(
        primary_god_stem_indices=list(raw_dh.primary_god_stem_indices),
        primary_god_stems_vi=[STEMS_VI[i] for i in raw_dh.primary_god_stem_indices],
        summary_vi=raw_dh.summary_vi,
    )
    tai_yuan = _make_pillar_pair(
        temporal.pillars.bazi_month_pillar.stem_index + 1, month_branch + 3
    )
    m_zhi = floor_mod(month_branch - 2, 12) + 1
    t_zhi = floor_mod(temporal.pillars.hour_pillar.branch_index - 2, 12) + 1
    mg_off = (26 if m_zhi + t_zhi >= 14 else 14) - (m_zhi + t_zhi)
    ming_gong = _make_pillar_pair(
        (temporal.pillars.bazi_year_pillar.stem_index + 1) * 2 + mg_off - 1, mg_off + 1
    )
    than_sat = _compute_bazi_than_sat(
        four_pillars,
        dm_stem,
        temporal.pillars.bazi_year_pillar.branch_index,
        month_branch,
        temporal.pillars.day_pillar.branch_index,
        ax,
    )

    month_elem_idx = _ELEM_IDX[b_els[month_branch]]
    phase_idx = _PHASE_BY_DIFF[floor_mod(month_elem_idx - dm_elem_idx, 5)]
    is_tu_mo_month = month_branch in (1, 4, 7, 10)
    tu_mo_dm_du_khi = is_tu_mo_month and any(
        stem_element_index(h.stem_index) == dm_elem_idx and h.weight_bps >= 300
        for h in month_pillar.hidden_stems
    )
    tu_mo_resource_du_khi = (
        is_tu_mo_month
        and any(
            stem_element_index(h.stem_index) == res_idx and h.weight_bps >= 300
            for h in month_pillar.hidden_stems
        )
        and ax.seasonal_multiplier_bps[dm_elem_vi][month_branch] >= 800
    )
    dac_lenh = phase_idx in (0, 1) or tu_mo_dm_du_khi or tu_mo_resource_du_khi
    if phase_idx in (0, 1):
        month_phase_vi = ax.month_phase_by_diff[phase_idx] if ax.month_phase_by_diff else ""
    elif tu_mo_dm_du_khi:
        month_phase_vi = "Tướng (Dư Khí Tứ Mộ)"
    elif tu_mo_resource_du_khi:
        month_phase_vi = "Tướng (Tiến Khí Tứ Mộ)"
    else:
        month_phase_vi = ax.month_phase_by_diff[phase_idx] if ax.month_phase_by_diff else ""

    stg: list[str] = list(ax.trang_sinh_stages_vi) if ax.trang_sinh_stages_vi else []
    stg_ts = stg[0] if len(stg) > 0 else ""
    stg_lq = stg[3] if len(stg) > 3 else ""
    stg_dv = stg[4] if len(stg) > 4 else ""
    rooted_positions: list[str] = []
    strong_root_positions: list[str] = []
    strong_root_count = 0
    day_seat_strong = False
    exposed_sup = 0
    for i, p in enumerate(four_pillars):
        pe = stem_element_index(p.pillar.stem_index)
        if i != 2 and pe in (dm_elem_idx, res_idx):
            exposed_sup += 1
        has_dm_main = any(
            stem_element_index(h.stem_index) == dm_elem_idx and h.weight_bps >= 600
            for h in p.hidden_stems
        )
        has_dm_mid = any(
            stem_element_index(h.stem_index) == dm_elem_idx and h.weight_bps >= 300
            for h in p.hidden_stems
        )
        has_res_main = any(
            stem_element_index(h.stem_index) == res_idx and h.weight_bps >= 600
            for h in p.hidden_stems
        )
        has_day_kho = (
            i == 2
            and p.pillar.branch_index in (1, 4, 7, 10)
            and any(
                stem_element_index(h.stem_index) == dm_elem_idx and h.weight_bps >= 100
                for h in p.hidden_stems
            )
        )
        is_strong_stage = p.trang_sinh_vi in (stg_lq, stg_dv)
        is_any_root_stage = (dm_stem % 2 == 0 and p.trang_sinh_vi == stg_ts) or is_strong_stage

        if has_dm_main or has_res_main or is_strong_stage:
            strong_root_count += 1
            strong_root_positions.append(str(p.position))
            if i == 2 and (has_dm_main or has_res_main):
                day_seat_strong = True
        if has_dm_mid or has_res_main or is_any_root_stage or has_day_kho:
            rooted_positions.append(str(p.position))
    dac_dia = len(rooted_positions) > 0
    support_score_bps = element_scores_bps[dm_elem_vi] + element_scores_bps[ELEMENTS_VI[res_idx]]
    tiet_hao_khac_score_bps = (
        element_scores_bps[ELEMENTS_VI[out_idx]]
        + element_scores_bps[ELEMENTS_VI[wealth_idx]]
        + element_scores_bps[ELEMENTS_VI[off_idx]]
    )
    dac_tro = exposed_sup >= 1 or support_score_bps >= 4500

    adj = 0
    has_dm_tam_hop_or_hoi = False
    hostile_absorbed_pos: set[str] = set()
    clashed_pos: set[str] = set()
    day_bound_by_month_luc_hop = False
    for bi in interactions.branch_interactions:
        if (
            bi.kind == "LUC_HOP"
            and bi.hoa_status == "HOP_BAN"
            and "month" in bi.positions
            and "day" in bi.positions
            and bi.result_element_vi not in sup_els
            and bi.alt_element_vi not in sup_els
        ):
            day_bound_by_month_luc_hop = True
    for si in interactions.stem_interactions:
        if si.hoa_status == "HOP_HOA":
            adj += 450 if si.result_element_vi in sup_els else -350
    seen_ban_tam_hop: set[str] = set()
    seen_luc_hop: set[str] = set()
    seen_luc_xung: set[str] = set()
    for bi in interactions.branch_interactions:
        if bi.kind == "TAM_HOI":
            is_hoa = bi.hoa_status == "HOP_HOA"
            broken_by_xung = any(pos in all_xung_pos for pos in bi.positions)
            if bi.result_element_vi in sup_els:
                has_dm_tam_hop_or_hoi = True
                if broken_by_xung:
                    adj += 750 if is_hoa else 550
                else:
                    adj += 1500 if is_hoa else 1100
            else:
                for pos in bi.positions:
                    hostile_absorbed_pos.add(pos)
                if broken_by_xung:
                    adj += -600 if is_hoa else -425
                else:
                    adj += -1200 if is_hoa else -850
        elif bi.kind == "TAM_HOP":
            is_hoa = bi.hoa_status == "HOP_HOA"
            broken_by_xung = any(pos in all_xung_pos for pos in bi.positions)
            if bi.result_element_vi in sup_els:
                has_dm_tam_hop_or_hoi = True
                if broken_by_xung:
                    adj += 600 if is_hoa else 450
                else:
                    adj += 1200 if is_hoa else 900
            else:
                for pos in bi.positions:
                    hostile_absorbed_pos.add(pos)
                if broken_by_xung:
                    adj += -320 if is_hoa else -230
                else:
                    adj += -950 if is_hoa else -700
        elif bi.kind == "BAN_TAM_HOP":
            key = f"{bi.result_element_vi or ''}:{bi.subtype or ''}"
            if key in seen_ban_tam_hop:
                continue
            seen_ban_tam_hop.add(key)
            if bi.subtype == "SINH_VUONG":
                adj += 450 if bi.result_element_vi in sup_els else -350
            elif bi.subtype == "VUONG_MO":
                adj += 350 if bi.result_element_vi in sup_els else -250
        elif bi.kind == "LUC_HOP" and bi.hoa_status == "HOP_HOA":
            key = "-".join(sorted(bi.branches_vi))
            if key in seen_luc_hop:
                continue
            seen_luc_hop.add(key)
            supports = (bi.result_element_vi in sup_els) or (bi.alt_element_vi in sup_els)
            adj += 550 if supports else -400
        elif bi.kind == "LUC_XUNG" and any(p in rooted_positions for p in bi.positions):
            key = "-".join(sorted(bi.branches_vi))
            if key in seen_luc_xung:
                continue
            seen_luc_xung.add(key)
            is_earth_tu_mo_xung = all(
                b in ("Sửu", "Thìn", "Mùi", "Tuất") for b in bi.branches_vi
            )
            if dm_elem_idx == 2 and is_earth_tu_mo_xung:
                adj += 250
            else:
                for pos in bi.positions:
                    clashed_pos.add(pos)
                adj -= 100 if (strong_root_count >= 2 and len(rooted_positions) >= 2) else 200
    sc_res = element_scores_bps[ELEMENTS_VI[res_idx]]
    sc_out, sc_wlt, sc_off = (
        element_scores_bps[ELEMENTS_VI[out_idx]],
        element_scores_bps[ELEMENTS_VI[wealth_idx]],
        element_scores_bps[ELEMENTS_VI[off_idx]],
    )
    if apply_hostile_frame_transfer:
        adj -= 650
    if tu_mo_dm_du_khi and phase_idx > 1:
        adj += 300
    all_dm_stems = all(
        stem_element_index(p.pillar.stem_index) == dm_elem_idx for p in four_pillars
    )
    hour_is_quy_loc = four_pillars[3].trang_sinh_vi in (stg_lq, stg_dv)
    if not dac_lenh:
        if day_seat_strong:
            if day_bound_by_month_luc_hop:
                adj -= 250
            else:
                adj += 350
        if day_master_score_bps < 5000:
            if (
                strong_root_count >= 2
                and len(rooted_positions) >= 3
                and sc_off <= 500
                and hour_is_quy_loc
            ):
                adj += 1350
            elif strong_root_count >= 2 and (exposed_sup >= 1 or len(rooted_positions) >= 3):
                adj += 500
            elif len(rooted_positions) >= 2 and exposed_sup >= 2:
                adj += 400
        if all_dm_stems and month_elem_idx == out_idx:
            adj += 1100
    pre_eq_eff = max(0, min(10_000, day_master_score_bps + max(-2500, min(2500, adj))))
    max_opp = max(sc_out, sc_wlt, sc_off)
    luong_dinh_opp = max_opp >= 3000 or (
        dac_lenh and sc_off >= 2500 and tiet_hao_khac_score_bps >= 4000
    )
    if (
        not all_dm_stems
        and not (has_dm_tam_hop_or_hoi and not dac_lenh)
        and len(rooted_positions) < 4
        and 5300 <= pre_eq_eff <= 6550
        and luong_dinh_opp
    ):
        adj -= 1000 if pre_eq_eff >= 6000 else 700
    elif (
        dac_lenh
        and len(rooted_positions) >= 2
        and 3700 <= pre_eq_eff <= 4400
        and sc_out < 5500
    ):
        adj += 550
    elif dac_lenh and day_master_score_bps >= 4500 and 3900 <= pre_eq_eff <= 4400:
        adj += 400
    elif (
        not dac_lenh
        and day_seat_strong
        and strong_root_count >= 2
        and element_scores_bps[dm_elem_vi] >= 3500
        and 4000 <= pre_eq_eff <= 4400
    ):
        adj += 300
    adj = max(-2500, min(2500, adj))
    eff_bps = max(0, min(10_000, day_master_score_bps + adj))
    eff_class = strength_of(eff_bps)
    strong_unabsorbed_roots = sum(
        1
        for pos in strong_root_positions
        if pos not in hostile_absorbed_pos and pos not in clashed_pos
    )
    month_root_clashed = "month" in clashed_pos

    special_pattern: BaziSpecialPattern = "NONE"
    if (
        eff_bps <= 3400
        and (month_elem_idx != dm_elem_idx or "month" in hostile_absorbed_pos)
        and sc_out >= sc_wlt
        and sc_out >= sc_off
        and sc_out >= 3500
        and (sc_out + sc_wlt) >= 5800
        and sc_off <= 1200
        and (not dac_lenh or is_tu_mo_month or sc_out >= 5000)
    ):
        special_pattern = "TONG_NHI"
    elif (
        (not dac_lenh or month_root_clashed)
        and eff_bps <= 3600
        and (
            strong_unabsorbed_roots == 0
            or (eff_bps <= 2700 and sc_off >= 5000 and sc_res <= 300)
            or (eff_bps <= 2500 and sc_wlt >= 4500 and (sc_wlt + sc_out) >= 7000 and sc_res <= 400)
        )
    ):
        if sc_off >= sc_wlt and sc_off >= sc_out and (
            sc_off >= 3000
            or (sc_off + sc_wlt >= 5500 and sc_off >= 2400)
            or (sc_off >= 2400 and tiet_hao_khac_score_bps >= 6500)
        ):
            special_pattern = "TONG_SAT"
        elif (sc_wlt >= sc_off and sc_wlt >= sc_out and sc_wlt >= 3000) or (
            sc_wlt + sc_out >= 5800 and sc_wlt >= 2500 and sc_off > 1200
        ):
            special_pattern = "TONG_TAI"
    elif eff_bps >= 8500 and sc_off <= 550:
        special_pattern = "TONG_VUONG"
    elif (dac_lenh or has_dm_tam_hop_or_hoi) and (
        (eff_bps >= 7400 and sc_off <= 900)
        or (has_dm_tam_hop_or_hoi and eff_bps >= 8500 and sc_off <= 1500)
        or (
            eff_bps >= 6400
            and (eff_bps + sc_out) >= 9200
            and sc_off <= 400
            and len(rooted_positions) >= 3
        )
        or (dm_elem_idx == 2 and eff_bps >= 6400 and sc_off <= 300 and len(rooted_positions) == 4)
    ):
        special_pattern = "CHUYEN_VUONG"

    strength_breakdown = BaziStrengthBreakdownIR(
        dac_lenh=dac_lenh,
        month_phase_vi=month_phase_vi,
        dac_dia=dac_dia,
        rooted_positions=rooted_positions,
        dac_tro=dac_tro,
        support_score_bps=support_score_bps,
        tiet_hao_khac_score_bps=tiet_hao_khac_score_bps,
        interaction_adjustment_bps=adj,
        effective_day_master_score_bps=eff_bps,
        effective_strength_class=eff_class,
        special_pattern=special_pattern,
        special_pattern_label_vi=ax.special_pattern_labels_vi.get(special_pattern, special_pattern),
    )

    strength_class = eff_class
    phu_uc_dung_than = _compute_phu_uc_dung_than(
        dm_elem_idx, strength_class, element_scores_bps, ax.phu_uc_templates_vi
    )

    dh_el_vis: list[str] = []
    for idx in dieu_hau.primary_god_stem_indices:
        el = ELEMENTS_VI[stem_element_index(idx)]
        if el not in dh_el_vis:
            dh_el_vis.append(el)
    syn_tpls = ax.synthesis_templates_vi
    s_dung = phu_uc_dung_than.dung_than_element_vi
    s_hy = phu_uc_dung_than.hy_than_element_vi
    s_ky = list(phu_uc_dung_than.ky_than_elements_vi)

    if special_pattern != "NONE":
        priority_mode = "TONG_CACH"
        if special_pattern == "TONG_TAI":
            s_dung, s_hy, s_ky = (
                ELEMENTS_VI[wealth_idx],
                ELEMENTS_VI[out_idx],
                [ELEMENTS_VI[res_idx], dm_elem_vi],
            )
        elif special_pattern == "TONG_SAT":
            s_dung, s_hy, s_ky = (
                ELEMENTS_VI[off_idx],
                ELEMENTS_VI[wealth_idx],
                [ELEMENTS_VI[out_idx], dm_elem_vi],
            )
        elif special_pattern == "TONG_NHI":
            s_dung, s_hy, s_ky = (
                ELEMENTS_VI[out_idx],
                ELEMENTS_VI[wealth_idx],
                [ELEMENTS_VI[res_idx], ELEMENTS_VI[off_idx]],
            )
        else:
            s_dung, s_hy, s_ky = (
                dm_elem_vi,
                ELEMENTS_VI[out_idx],
                [ELEMENTS_VI[off_idx], ELEMENTS_VI[wealth_idx]],
            )
        summary = _fmt(
            syn_tpls.get("tongCach", ""),
            strength_breakdown.special_pattern_label_vi,
            s_dung,
            s_hy,
            ", ".join(s_ky),
        )
    elif phu_uc_dung_than.dung_than_element_vi in dh_el_vis:
        priority_mode = "CONVERGENT"
        if len(dh_el_vis) > 1 and dh_el_vis[1] not in s_ky and dh_el_vis[1] != s_dung:
            s_hy = dh_el_vis[1]
        summary = _fmt(syn_tpls.get("convergent", ""), s_dung, phu_uc_dung_than.method, s_hy)
    elif (
        month_branch in (11, 0, 1, 5, 6, 7)
        and dh_el_vis
        and phu_uc_dung_than.method != "THONG_QUAN"
    ):
        priority_mode = "DIEU_HAU_PRIMARY"
        s_dung = dh_el_vis[0]
        s_hy = phu_uc_dung_than.dung_than_element_vi
        s_ky = [e for e in s_ky if e != s_dung]
        summary = _fmt(syn_tpls.get("dieuHauPrimary", ""), s_dung, s_hy)
    else:
        priority_mode = "PHU_UC_PRIMARY"
        if dh_el_vis and dh_el_vis[0] != s_dung and dh_el_vis[0] not in s_ky:
            s_hy = dh_el_vis[0]
        summary = _fmt(
            syn_tpls.get("phuUcPrimary", ""), s_dung, dh_el_vis[0] if dh_el_vis else s_hy
        )

    nhan_than = next(
        (e for e in ELEMENTS_VI if e != s_dung and e != s_hy and e not in s_ky),
        next((e for e in ELEMENTS_VI if e != s_dung), dm_elem_vi),
    )
    dung_than_synthesis = BaziDungThanSynthesisIR(
        priority_mode=priority_mode,  # type: ignore[arg-type]
        dung_than_element_vi=s_dung,
        hy_than_element_vi=s_hy,
        nhan_than_element_vi=nhan_than,
        ky_than_elements_vi=s_ky,
        dieu_hau_primary_stems_vi=list(dieu_hau.primary_god_stems_vi),
        thong_quan_element_vi=phu_uc_dung_than.dung_than_element_vi
        if phu_uc_dung_than.method == "THONG_QUAN"
        else None,
        special_pattern=special_pattern,
        benh_duoc_summary_vi=summary,
    )

    luu_nien: BaziLuuNienIR | None = None
    luu_nguyet: list[BaziLuuNguyetIR] = []
    if target_year is not None:
        ty_stem = floor_mod(target_year - 4, 10)
        ty_branch = floor_mod(target_year - 4, 12)
        ln_pillar = _make_pillar_pair(ty_stem, ty_branch)
        active_dv = next(
            (dv for dv in dai_van if dv.start_year <= target_year <= dv.end_year), None
        )
        ln_slots = list(natal_slots)
        if active_dv is not None:
            ln_slots.append(("dai_van", active_dv.pillar.stem_index, active_dv.pillar.branch_index))
        ln_slots.append(("luu_nien", ty_stem, ty_branch))
        luu_nien = BaziLuuNienIR(
            target_year=target_year,
            pillar=ln_pillar,
            stem_element_vi=ELEMENTS_VI[stem_element_index(ty_stem)],
            branch_element_vi=b_els[ty_branch],
            stem_ten_god=ten_god_name(ty_stem),
            hidden_stems=build_hidden(ty_branch),
            nap_am_vi=ax.nap_am60[sexagenary_index(ty_stem, ty_branch)].nap_am_vi,
            truong_sinh_vi=compute_bazi_trang_sinh(dm_stem, ty_branch),
            nominal_age=target_year - temporal.true_solar_time.year + 1,
            active_dai_van_index=active_dv.index if active_dv is not None else None,
            active_dai_van_pillar=active_dv.pillar if active_dv is not None else None,
            interactions=_detect_bazi_interactions(ln_slots, month_branch, ax, "luu_nien"),
        )
        jan_stem = ((ty_stem % 5) * 2 + 2) % 10
        solar_terms = (
            ax.interactions_catalog.luu_nguyet_solar_terms_vi if ax.interactions_catalog else ()
        )
        for m in range(12):
            m_stem = (jan_stem + m) % 10
            m_branch = (2 + m) % 12
            m_pillar = _make_pillar_pair(m_stem, m_branch)
            m_slots = [*ln_slots, ("luu_nguyet", m_stem, m_branch)]
            luu_nguyet.append(
                BaziLuuNguyetIR(
                    index=m + 1,
                    solar_term_start_vi=solar_terms[m] if m < len(solar_terms) else "",
                    pillar=m_pillar,
                    stem_element_vi=ELEMENTS_VI[stem_element_index(m_stem)],
                    branch_element_vi=b_els[m_branch],
                    stem_ten_god=ten_god_name(m_stem),
                    truong_sinh_vi=compute_bazi_trang_sinh(dm_stem, m_branch),
                    interactions=_detect_bazi_interactions(m_slots, month_branch, ax, "luu_nguyet"),
                )
            )

    koppen = temporal.location.koppen_zone
    climate_audit_note = (
        ax.climate_audit_notes.get(koppen, ax.default_climate_audit_note)
        if koppen is not None
        else ax.default_climate_audit_note
    )

    return BaziChartIR(
        gender=gender,
        direction=direction,
        day_master_stem_index=dm_stem,
        day_master_stem_vi=STEMS_VI[dm_stem],
        day_master_element_vi=dm_elem_vi,
        year_pillar=year_pillar,
        month_pillar=month_pillar,
        day_pillar=day_pillar,
        hour_pillar=hour_pillar,
        day_master_score_bps=day_master_score_bps,
        strength_class=strength_class,
        element_scores_bps=element_scores_bps,
        seconds_to_target_jie=seconds_to_target_jie,
        dai_van_start_age_months=dai_van_start_age_months,
        dai_van_start_age_years=dai_van_start_age_years,
        dai_van_start_detail=dai_van_start_detail,
        dai_van=dai_van,
        dieu_hau=dieu_hau,
        phu_uc_dung_than=phu_uc_dung_than,
        tai_yuan=tai_yuan,
        ming_gong=ming_gong,
        than_sat=than_sat,
        interactions=interactions,
        strength_breakdown=strength_breakdown,
        dung_than_synthesis=dung_than_synthesis,
        luu_nien=luu_nien,
        luu_nguyet=luu_nguyet,
        climate_audit_note=climate_audit_note,
    )
