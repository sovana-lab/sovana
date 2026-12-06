"""Chu Dịch Lục Hào Nạp Giáp state machine & Mai Hoa Dịch Số engine."""

from __future__ import annotations

from collections.abc import Sequence
from typing import Literal, cast

from sovana.geo_time.ephemeris import BRANCHES_VI, STEMS_VI, floor_mod
from sovana.geo_time.models import NormalizedBirthTemporal
from sovana.kernel.data import load_liuyao_axiom
from sovana.kernel.models import (
    LiuyaoAxiomSpec,
    LiuyaoCastMethod,
    LiuyaoChartIR,
    LiuyaoDungThanAnalysisIR,
    LiuyaoDungThanSource,
    LiuyaoFocusRelative,
    LiuyaoHexagramDiagnosticsIR,
    LiuyaoHexagramSpec,
    LiuyaoHexagramSummaryIR,
    LiuyaoLineIR,
    LiuyaoLineValue,
    LiuyaoNguyetPhaStatus,
    LiuyaoPhucThanIR,
    LiuyaoSeasonStrength,
    LiuyaoStructuralMode,
    LiuyaoTuanKhongKind,
)

# Tiên Thiên Bát Quái remainder (sum % 8):
# 1=Càn(111=7), 2=Đoài(011=3), 3=Ly(101=5), 4=Chấn(001=1),
# 5=Tốn(110=6), 6=Khảm(010=2), 7=Cấn(100=4), 0(8)=Khôn(000=0)
_TIEN_THIEN_REM_TO_BITS3: tuple[int, ...] = (0, 7, 3, 5, 1, 6, 2, 4)
_ELEMENTS_ORDER: tuple[str, ...] = ("Mộc", "Hỏa", "Thổ", "Kim", "Thủy")
_ELEMENT_TO_INDEX: dict[str, int] = {e: i for i, e in enumerate(_ELEMENTS_ORDER)}
_PHASE_BY_DIFF: tuple[int, ...] = (0, 2, 3, 4, 1)
_RELATIVES_BY_DIFF: tuple[str, ...] = ("Huynh Đệ", "Tử Tôn", "Thê Tài", "Quan Quỷ", "Phụ Mẫu")
_ALL_FIVE_RELATIVES: tuple[str, ...] = ("Phụ Mẫu", "Huynh Đệ", "Tử Tôn", "Thê Tài", "Quan Quỷ")
_VALID_FOCUS: frozenset[str] = frozenset((*_ALL_FIVE_RELATIVES, "Thế", "Ứng"))


def compute_liuyao_relative_vi(house_element_vi: str, line_element_vi: str) -> str:
    h_idx = _ELEMENT_TO_INDEX.get(house_element_vi)
    l_idx = _ELEMENT_TO_INDEX.get(line_element_vi)
    if h_idx is None or l_idx is None:
        raise ValueError(
            f"Unknown element in Liuyao relative lookup: {house_element_vi} / {line_element_vi}"
        )
    return _RELATIVES_BY_DIFF[floor_mod(l_idx - h_idx, 5)]


def _to_hexagram_summary(spec: LiuyaoHexagramSpec) -> LiuyaoHexagramSummaryIR:
    return LiuyaoHexagramSummaryIR(
        bits_index=spec.bits_index,
        code6bit=spec.code6bit,
        king_wen_number=spec.king_wen_number,
        name_vi=spec.name_vi,
        upper_trigram=spec.upper_trigram,
        lower_trigram=spec.lower_trigram,
        house_name_vi=spec.house_name_vi,
        house_element_vi=spec.house_element_vi,
        generation_type=spec.generation_type,
        the_line=spec.the_line,
        ung_line=spec.ung_line,
    )


def derive_mai_hoa_lines(temporal: NormalizedBirthTemporal) -> list[LiuyaoLineValue]:
    y_branch = temporal.pillars.lunar_year_pillar.branch_index
    m = temporal.lunar_active.effective_lunar_month
    d = temporal.lunar_active.lunar_day
    h_branch = temporal.true_solar_time.shichen_branch

    upper_rem = (y_branch + 1 + m + d) % 8
    lower_rem = (upper_rem + h_branch + 1) % 8
    rem6 = (y_branch + 1 + m + d + h_branch + 1) % 6
    moving_line = rem6 if rem6 != 0 else 6

    bits6 = _TIEN_THIEN_REM_TO_BITS3[lower_rem] | (_TIEN_THIEN_REM_TO_BITS3[upper_rem] << 3)
    lines: list[LiuyaoLineValue] = []
    for i in range(6):
        is_yang = ((bits6 >> i) & 1) == 1
        if (i + 1) == moving_line:
            lines.append(9 if is_yang else 6)
        else:
            lines.append(7 if is_yang else 8)
    return lines


def _stage4_at(ax: LiuyaoAxiomSpec, elem_vi: str, branch: int) -> str | None:
    row = ax.trang_sinh_by_element.get(elem_vi)
    if not row or branch not in row:
        return None
    idx = row.index(branch)
    return ax.stage4_labels_vi[idx] if idx < len(ax.stage4_labels_vi) else None


def _validate_focus_relative(
    focus_relative: LiuyaoFocusRelative | None,
) -> LiuyaoFocusRelative | None:
    if focus_relative is not None and (
        not isinstance(focus_relative, str) or focus_relative not in _VALID_FOCUS
    ):
        raise ValueError(f"Invalid Liuyao focusRelative: {focus_relative!r}")
    return focus_relative


def analyze_liuyao_focus_target(
    primary_hexagram: LiuyaoHexagramSummaryIR,
    month_branch_index: int,
    nhat_than_branch: int,
    lines: Sequence[LiuyaoLineIR],
    phuc_than: Sequence[LiuyaoPhucThanIR],
    focus_relative: LiuyaoFocusRelative | None = None,
    branch_elements_vi: Sequence[str] | None = None,
) -> LiuyaoDungThanAnalysisIR:
    f_rel = _validate_focus_relative(focus_relative)
    b_els = (
        branch_elements_vi
        if branch_elements_vi is not None
        else load_liuyao_axiom().branch_elements_vi
    )
    effective_target: LiuyaoFocusRelative = f_rel if f_rel is not None else "Thế"
    month_elem_idx = _ELEMENT_TO_INDEX[b_els[month_branch_index]]
    day_elem_idx = _ELEMENT_TO_INDEX[b_els[nhat_than_branch]]

    if effective_target == "Thế":
        matching = [ln for ln in lines if ln.is_the]
    elif effective_target == "Ứng":
        matching = [ln for ln in lines if ln.is_ung]
    else:
        matching = [ln for ln in lines if ln.relative_vi == effective_target]

    primary_dung_line: int | None = None
    dung_line_nums: list[int] = []
    is_luong_hien = False

    if matching:
        dung_source: LiuyaoDungThanSource = "HEXAGRAM_LINE"
        dung_line_nums = [ln.line_number for ln in matching]
        is_luong_hien = len(matching) > 1
        ranked = sorted(
            matching,
            key=lambda ln: (
                0 if ln.is_moving else 1,
                0 if ln.is_the else (1 if ln.is_ung else 2),
                1
                if (
                    ln.nguyet_pha_status == "NGUYET_PHA_BROKEN"
                    or ln.is_nhat_pha
                    or ln.tuan_khong_kind == "CHAN_KHONG"
                )
                else 0,
                0 if ln.season_strength in ("Vượng", "Tướng") else 1,
                ln.line_number,
            ),
        )
        primary_dung_line = ranked[0].line_number
        dung_elem = ranked[0].element_vi
    else:
        rel_diff = _RELATIVES_BY_DIFF.index(effective_target)
        h_idx = _ELEMENT_TO_INDEX[primary_hexagram.house_element_vi]
        t_elem_idx = (h_idx + rel_diff) % 5
        dung_elem = _ELEMENTS_ORDER[t_elem_idx]
        if month_elem_idx == t_elem_idx or day_elem_idx == t_elem_idx:
            dung_source = "NHAT_NGUYET"
        else:
            dung_source = "PHUC_THAN"
            phuc = next((p for p in phuc_than if p.missing_relative_vi == effective_target), None)
            primary_dung_line = phuc.line_number if phuc is not None else None

    e_dung = _ELEMENT_TO_INDEX[dung_elem]
    dung_el = _ELEMENTS_ORDER[e_dung]
    nguyen_el = _ELEMENTS_ORDER[(e_dung + 4) % 5]
    ky_el = _ELEMENTS_ORDER[(e_dung + 3) % 5]
    cuu_el = _ELEMENTS_ORDER[(e_dung + 2) % 5]
    h_el = primary_hexagram.house_element_vi

    return LiuyaoDungThanAnalysisIR(
        focus_relative=f_rel,
        effective_target_vi=effective_target,
        dung_than_source=dung_source,
        primary_dung_than_line=primary_dung_line,
        dung_than_line_numbers=dung_line_nums,
        is_luong_hien=is_luong_hien,
        dung_than_element_vi=dung_el,
        nguyen_than_element_vi=nguyen_el,
        ky_than_element_vi=ky_el,
        cuu_than_element_vi=cuu_el,
        dung_than_relative_vi=compute_liuyao_relative_vi(h_el, dung_el),
        nguyen_than_relative_vi=compute_liuyao_relative_vi(h_el, nguyen_el),
        ky_than_relative_vi=compute_liuyao_relative_vi(h_el, ky_el),
        cuu_than_relative_vi=compute_liuyao_relative_vi(h_el, cuu_el),
    )


def cast_liuyao_chart(
    temporal: NormalizedBirthTemporal,
    line_values: Sequence[int],
    method: LiuyaoCastMethod = "manual-lines",
    focus_relative: LiuyaoFocusRelative | None = None,
) -> LiuyaoChartIR:
    if len(line_values) != 6:
        raise ValueError(f"Liuyao requires exactly 6 line values; received {len(line_values)}")
    validated_lines: list[LiuyaoLineValue] = []
    for i, v in enumerate(line_values):
        if isinstance(v, bool) or v not in (6, 7, 8, 9):
            raise ValueError(f"Invalid Liuyao line value at line {i + 1}: {v!r}")
        validated_lines.append(cast(LiuyaoLineValue, v))
    _validate_focus_relative(focus_relative)

    ax = load_liuyao_axiom()
    b_els = ax.branch_elements_vi
    s_labels = ax.season_strength_labels or ("Vượng", "Tướng", "Hưu", "Tù", "Tử")
    t_labels = ax.transformation_labels
    tien_set = set(ax.tien_than_pairs)
    thoai_set = set(ax.thoai_than_pairs)

    primary_bits = 0
    transformed_bits = 0
    moving_lines: list[int] = []
    for i, v in enumerate(validated_lines):
        if v in (7, 9):
            primary_bits |= 1 << i
        if v in (7, 6):
            transformed_bits |= 1 << i
        if v in (6, 9):
            moving_lines.append(i + 1)

    primary_spec = ax.hexagrams_by_bits[primary_bits]
    transformed_spec = ax.hexagrams_by_bits[transformed_bits]
    day_stem = temporal.pillars.day_pillar.stem_index
    day_branch = temporal.pillars.day_pillar.branch_index
    month_branch = temporal.pillars.bazi_month_pillar.branch_index
    nguyet_pha_branch = floor_mod(month_branch + 6, 12)
    tk0 = floor_mod(day_branch + 9 - day_stem + 1, 12)
    tk1 = floor_mod(day_branch + 9 - day_stem + 2, 12)
    tuan_khong_branches: tuple[int, int] = (tk0, tk1)
    beasts = ax.six_beasts_by_day_stem[str(day_stem)]
    month_elem_idx = _ELEMENT_TO_INDEX[b_els[month_branch]]
    day_elem_idx = _ELEMENT_TO_INDEX[b_els[day_branch]]

    raw_lines: list[dict[str, object]] = []
    present_relatives: set[str] = set()
    for i in range(6):
        raw_val = validated_lines[i]
        is_moving = raw_val in (6, 9)
        b_idx = primary_spec.line_branches[i]
        elem_vi = primary_spec.line_elements_vi[i]
        elem_idx = _ELEMENT_TO_INDEX[elem_vi]
        rel_vi = primary_spec.line_relatives_vi[i]
        present_relatives.add(rel_vi)
        t_branch_idx = transformed_spec.line_branches[i] if is_moving else None
        t_elem_vi = transformed_spec.line_elements_vi[i] if is_moving else None
        season_strength = cast(
            LiuyaoSeasonStrength,
            s_labels[_PHASE_BY_DIFF[floor_mod(month_elem_idx - elem_idx, 5)]],
        )
        raw_lines.append(
            {
                "line_num": i + 1,
                "raw_val": raw_val,
                "is_yang": raw_val in (7, 9),
                "is_moving": is_moving,
                "s_idx": primary_spec.line_stems[i],
                "b_idx": b_idx,
                "elem_vi": elem_vi,
                "elem_idx": elem_idx,
                "rel_vi": rel_vi,
                "t_branch_idx": t_branch_idx,
                "t_branch_vi": BRANCHES_VI[t_branch_idx] if t_branch_idx is not None else None,
                "t_elem_vi": t_elem_vi,
                "t_rel_vi": (
                    compute_liuyao_relative_vi(primary_spec.house_element_vi, t_elem_vi)
                    if t_elem_vi is not None
                    else None
                ),
                "season_strength": season_strength,
                "is_tuan_khong": b_idx in tuan_khong_branches,
                "is_nguyet_pha": b_idx == nguyet_pha_branch,
            }
        )

    lines: list[LiuyaoLineIR] = []
    for i, rl in enumerate(raw_lines):
        b_idx = cast(int, rl["b_idx"])
        elem_vi = cast(str, rl["elem_vi"])
        elem_idx = cast(int, rl["elem_idx"])
        is_moving = cast(bool, rl["is_moving"])
        is_tk = cast(bool, rl["is_tuan_khong"])
        is_np = cast(bool, rl["is_nguyet_pha"])
        season_st = cast(LiuyaoSeasonStrength, rl["season_strength"])
        t_branch_idx = cast(int | None, rl["t_branch_idx"])
        t_elem_vi = cast(str | None, rl["t_elem_vi"])

        is_month_helped = season_st in ("Vượng", "Tướng") or b_idx == month_branch
        is_day_helped = (
            b_idx == day_branch
            or (day_elem_idx + 1) % 5 == elem_idx
            or day_elem_idx == elem_idx
            or (b_idx + day_branch) % 12 == 1
        )
        has_moving_support = any(
            j != i
            and cast(bool, other["is_moving"])
            and (
                (cast(int, other["elem_idx"]) + 1) % 5 == elem_idx
                or (cast(int, other["b_idx"]) + b_idx) % 12 == 1
            )
            for j, other in enumerate(raw_lines)
        )
        is_strong_or_helped = is_month_helped or is_day_helped or has_moving_support
        is_seasonal_true_void = season_st == "Tử" and month_branch not in (1, 4, 7, 10)

        tk_kind: LiuyaoTuanKhongKind = "NONE"
        if is_tk:
            if (
                (is_seasonal_true_void or is_np)
                and not is_moving
                and not is_day_helped
                and not has_moving_support
            ):
                tk_kind = "CHAN_KHONG"
            elif is_moving or is_strong_or_helped:
                tk_kind = "GIA_KHONG"
            else:
                tk_kind = "CHAN_KHONG"

        np_status: LiuyaoNguyetPhaStatus = (
            "NONE"
            if not is_np
            else (
                "NGUYET_PHA_RESCUED"
                if (is_moving or is_day_helped or has_moving_support or b_idx == month_branch)
                else "NGUYET_PHA_BROKEN"
            )
        )

        is_nhat_xung = floor_mod(day_branch + 6, 12) == b_idx
        is_am_dong = not is_moving and is_nhat_xung and is_strong_or_helped
        is_nhat_pha = not is_moving and is_nhat_xung and not is_strong_or_helped
        is_dong_tan = is_moving and is_nhat_xung and not is_strong_or_helped

        tags: list[str] = []
        if is_moving and t_branch_idx is not None and t_elem_vi is not None:
            te = _ELEMENT_TO_INDEX[t_elem_vi]
            pair = f"{b_idx}->{t_branch_idx}"
            st4 = ax.trang_sinh_by_element.get(elem_vi)
            if pair in tien_set and len(t_labels) > 0:
                tags.append(t_labels[0])
            if pair in thoai_set and len(t_labels) > 1:
                tags.append(t_labels[1])
            if (te + 1) % 5 == elem_idx and len(t_labels) > 2:
                tags.append(t_labels[2])
            if (te + 2) % 5 == elem_idx and len(t_labels) > 3:
                tags.append(t_labels[3])
            if st4 and t_branch_idx == st4[2] and len(t_labels) > 4:
                tags.append(t_labels[4])
            if (b_idx + t_branch_idx) % 12 == 1 and len(t_labels) > 5:
                tags.append(t_labels[5])
            if (b_idx + 6) % 12 == t_branch_idx and len(t_labels) > 6:
                tags.append(t_labels[6])
            if st4 and t_branch_idx == st4[3] and len(t_labels) > 7:
                tags.append(t_labels[7])
            if t_branch_idx in (tk0, tk1) and len(t_labels) > 8:
                tags.append(t_labels[8])
            if t_branch_idx == nguyet_pha_branch and len(t_labels) > 9:
                tags.append(t_labels[9])

        line_num = cast(int, rl["line_num"])
        s_idx = cast(int, rl["s_idx"])
        lines.append(
            LiuyaoLineIR(
                line_number=line_num,
                raw_value=cast(LiuyaoLineValue, rl["raw_val"]),
                is_yang=cast(bool, rl["is_yang"]),
                is_moving=is_moving,
                is_the=(line_num == primary_spec.the_line),
                is_ung=(line_num == primary_spec.ung_line),
                stem_index=s_idx,
                stem_vi=STEMS_VI[s_idx],
                branch_index=b_idx,
                branch_vi=BRANCHES_VI[b_idx],
                element_vi=elem_vi,
                relative_vi=cast(str, rl["rel_vi"]),
                beast_vi=beasts[i],
                is_tuan_khong=is_tk,
                is_nguyet_pha=is_np,
                transformed_branch_index=t_branch_idx,
                transformed_branch_vi=cast(str | None, rl["t_branch_vi"]),
                transformed_element_vi=t_elem_vi,
                transformed_relative_vi=cast(str | None, rl["t_rel_vi"]),
                season_strength=season_st,
                month_stage4_vi=_stage4_at(ax, elem_vi, month_branch),
                day_stage4_vi=_stage4_at(ax, elem_vi, day_branch),
                tuan_khong_kind=tk_kind,
                nguyet_pha_status=np_status,
                is_nhat_xung=is_nhat_xung,
                is_am_dong=is_am_dong,
                is_nhat_pha=is_nhat_pha,
                is_dong_tan=is_dong_tan,
                transformation_tags=tags,
            )
        )

    pure_base_spec = next(
        (
            h
            for h in ax.hexagrams_by_bits
            if h.house_name_vi == primary_spec.house_name_vi and h.upper_trigram == h.lower_trigram
        ),
        None,
    )
    if pure_base_spec is None:
        raise ValueError(f"Pure base hexagram not found for house {primary_spec.house_name_vi!r}")

    phuc_than: list[LiuyaoPhucThanIR] = []
    missing_set = {r for r in _ALL_FIVE_RELATIVES if r not in present_relatives}
    r_msg = ax.phuc_than_reasons_vi
    if missing_set:
        for i in range(6):
            base_rel = pure_base_spec.line_relatives_vi[i]
            if base_rel not in missing_set:
                continue
            p_stem = pure_base_spec.line_stems[i]
            p_branch = pure_base_spec.line_branches[i]
            p_elem = pure_base_spec.line_elements_vi[i]
            p_elem_idx = _ELEMENT_TO_INDEX[p_elem]
            phi_line = lines[i]
            phi_elem_idx = _ELEMENT_TO_INDEX[phi_line.element_vi]
            phi_sinh_phuc = (phi_elem_idx + 1) % 5 == p_elem_idx
            phi_khac_phuc = (phi_elem_idx + 2) % 5 == p_elem_idx
            phuc_khac_phi = (p_elem_idx + 2) % 5 == phi_elem_idx
            p_season_idx = _PHASE_BY_DIFF[floor_mod(month_elem_idx - p_elem_idx, 5)]
            phuc_month_help = (
                p_branch == month_branch
                or (month_elem_idx + 1) % 5 == p_elem_idx
                or p_season_idx <= 1
            )
            phuc_day_help = (
                p_branch == day_branch
                or (day_elem_idx + 1) % 5 == p_elem_idx
                or (p_branch + day_branch) % 12 == 1
            )
            phuc_moving_help = any(
                ln.is_moving
                and (
                    (_ELEMENT_TO_INDEX[ln.element_vi] + 1) % 5 == p_elem_idx
                    or (ln.branch_index + p_branch) % 12 == 1
                )
                for ln in lines
            )
            phi_weak = (
                phi_line.is_tuan_khong
                or phi_line.is_nguyet_pha
                or phi_line.season_strength in ("Hưu", "Tù", "Tử")
                or phi_line.month_stage4_vi in ("Mộ", "Tuyệt")
                or phi_line.day_stage4_vi in ("Mộ", "Tuyệt")
            )
            phi_clashed = (
                (phi_line.branch_index + 6) % 12 == month_branch
                or (phi_line.branch_index + 6) % 12 == day_branch
                or (month_elem_idx + 2) % 5 == phi_elem_idx
                or (day_elem_idx + 2) % 5 == phi_elem_idx
            )
            phuc_empty_weak = p_branch in (tk0, tk1, nguyet_pha_branch) and not (
                phuc_month_help or phuc_day_help or phuc_moving_help
            )
            phuc_attacked = (
                (month_elem_idx + 2) % 5 == p_elem_idx
                or (day_elem_idx + 2) % 5 == p_elem_idx
                or (p_branch + 6) % 12 == day_branch
                or p_branch == nguyet_pha_branch
            )
            phi_blocks = (
                phi_khac_phuc
                and not phi_line.is_tuan_khong
                and not phi_line.is_nguyet_pha
                and phi_line.season_strength in ("Vượng", "Tướng")
            )

            reasons_vi: list[str] = []
            for flag, key in (
                (phi_sinh_phuc, "phiSinhPhuc"),
                (phi_khac_phuc, "phiKhacPhuc"),
                (phuc_khac_phi, "phucKhacPhi"),
                (phuc_month_help, "monthHelp"),
                (phuc_day_help, "dayHelp"),
                (phuc_moving_help, "movingHelp"),
                (phi_weak, "phiWeak"),
                (phi_clashed, "phiClashed"),
                (phuc_empty_weak, "phucEmptyWeak"),
                (phuc_attacked, "phucAttacked"),
            ):
                if flag and key in r_msg:
                    reasons_vi.append(r_msg[key])

            status: Literal["HUU_DUNG", "VO_DUNG"] = (
                "VO_DUNG"
                if (
                    phi_blocks
                    or phuc_empty_weak
                    or (
                        phuc_attacked
                        and not phuc_month_help
                        and not phuc_day_help
                        and not phuc_moving_help
                    )
                )
                else (
                    "HUU_DUNG"
                    if (
                        phuc_month_help
                        or phuc_day_help
                        or phi_sinh_phuc
                        or phuc_moving_help
                        or phi_weak
                        or phi_clashed
                    )
                    else "VO_DUNG"
                )
            )
            phuc_than.append(
                LiuyaoPhucThanIR(
                    line_number=i + 1,
                    missing_relative_vi=base_rel,
                    stem_index=p_stem,
                    branch_index=p_branch,
                    branch_vi=BRANCHES_VI[p_branch],
                    element_vi=p_elem,
                    phi_than_branch_vi=phi_line.branch_vi,
                    phi_than_element_vi=phi_line.element_vi,
                    phi_than_relative_vi=phi_line.relative_vi,
                    phi_sinh_phuc=phi_sinh_phuc,
                    phi_khac_phuc=phi_khac_phuc,
                    phuc_khac_phi=phuc_khac_phi,
                    phi_blocks_phuc=phi_blocks,
                    status=status,
                    reasons_vi=reasons_vi,
                )
            )

    primary_hexagram = _to_hexagram_summary(primary_spec)
    transformed_hexagram = _to_hexagram_summary(transformed_spec)
    has_moving_lines = len(moving_lines) > 0
    dung_than_analysis = analyze_liuyao_focus_target(
        primary_hexagram,
        month_branch,
        day_branch,
        lines,
        phuc_than,
        focus_relative,
        b_els,
    )

    def structural_mode_of(brs: Sequence[int]) -> LiuyaoStructuralMode:
        if all((brs[i] + brs[i + 3]) % 12 == 1 for i in range(3)):
            return "LUC_HOP"
        if all((brs[i] + 6) % 12 == brs[i + 3] for i in range(3)):
            return "LUC_XUNG"
        return "THUONG"

    primary_mode = structural_mode_of(primary_spec.line_branches)
    transformed_mode = (
        structural_mode_of(transformed_spec.line_branches) if has_moving_lines else None
    )

    def check_tri(start: int, mode: str) -> bool:
        return any(lines[start + k].is_moving for k in range(3)) and all(
            (
                (primary_spec.line_branches[start + k] + 6) % 12
                == transformed_spec.line_branches[start + k]
            )
            if mode == "phan"
            else (
                primary_spec.line_branches[start + k] == transformed_spec.line_branches[start + k]
            )
            for k in range(3)
        )

    is_phan_ngam = has_moving_lines and (check_tri(0, "phan") or check_tri(3, "phan"))
    is_phuc_ngam = has_moving_lines and (check_tri(0, "phuc") or check_tri(3, "phuc"))
    is_du_hon = primary_spec.generation_type == "Du Hồn"
    is_quy_hon = primary_spec.generation_type == "Quy Hồn"

    summary_tags: list[str] = []
    if primary_mode == "LUC_HOP":
        summary_tags.append("QUE_LUC_HOP")
    if primary_mode == "LUC_XUNG":
        summary_tags.append("QUE_LUC_XUNG")
    if transformed_mode == "LUC_HOP":
        summary_tags.append("HOA_LUC_HOP")
    if transformed_mode == "LUC_XUNG":
        summary_tags.append("HOA_LUC_XUNG")
    if primary_mode == "LUC_XUNG" and transformed_mode == "LUC_HOP":
        summary_tags.append("XUNG_HOA_HOP")
    if primary_mode == "LUC_HOP" and transformed_mode == "LUC_XUNG":
        summary_tags.append("HOP_HOA_XUNG")
    if is_phan_ngam:
        summary_tags.append("PHAN_NGAM")
    if is_phuc_ngam:
        summary_tags.append("PHUC_NGAM")
    if is_du_hon:
        summary_tags.append("DU_HON")
    if is_quy_hon:
        summary_tags.append("QUY_HON")
    if not has_moving_lines:
        summary_tags.append("TINH_QUAI")

    return LiuyaoChartIR(
        method=method,
        line_values=list(validated_lines),
        primary_hexagram=primary_hexagram,
        transformed_hexagram=transformed_hexagram,
        has_moving_lines=has_moving_lines,
        moving_lines=moving_lines,
        month_branch_index=month_branch,
        nguyet_pha_branch=nguyet_pha_branch,
        nhat_than_branch=day_branch,
        tuan_khong_branches=tuan_khong_branches,
        lines=lines,
        phuc_than=phuc_than,
        dung_than_analysis=dung_than_analysis,
        hexagram_diagnostics=LiuyaoHexagramDiagnosticsIR(
            primary_structural_mode=primary_mode,
            transformed_structural_mode=transformed_mode,
            is_phan_ngam=is_phan_ngam,
            is_phuc_ngam=is_phuc_ngam,
            is_du_hon=is_du_hon,
            is_quy_hon=is_quy_hon,
            summary_tags=summary_tags,
        ),
    )
