//! 64-Hexagram Chu Dịch (*Mai Hoa* & *Lục Hào* / Liu Yao) engine matching
//! `packages/kernel/src/liuyao.ts` bit-for-bit.

use crate::bazi::ELEMENTS_VI;
use crate::types::{
    LiuyaoAxiomSpec, LiuyaoCastMethod, LiuyaoChartIR, LiuyaoDungThanAnalysisIR,
    LiuyaoDungThanSource, LiuyaoFocusRelative, LiuyaoHexagramDiagnosticsIR, LiuyaoHexagramSpec,
    LiuyaoHexagramSummaryIR, LiuyaoLineIR, LiuyaoNguyetPhaStatus, LiuyaoPhucThanIR,
    LiuyaoPhucThanStatus, LiuyaoStructuralMode, LiuyaoTuanKhongKind,
};
use sovana_geo_time::{BRANCHES_VI, NormalizedBirthTemporal, STEMS_VI, floor_mod};
use std::collections::HashSet;

const TT_BITS3: [usize; 8] = [0, 7, 3, 5, 1, 6, 2, 4];
const PHASE_DIFF: [usize; 5] = [0, 2, 3, 4, 1];
const RELS_DIFF: [&str; 5] = ["Huynh Đệ", "Tử Tôn", "Thê Tài", "Quan Quỷ", "Phụ Mẫu"];

fn el_idx(el: &str) -> Result<usize, String> {
    ELEMENTS_VI
        .iter()
        .position(|&e| e == el)
        .ok_or_else(|| format!("Unknown element: {el}"))
}

#[inline]
fn gen(a: usize, b: usize) -> bool {
    (a + 1) % 5 == b
}

#[inline]
fn ctr(a: usize, b: usize) -> bool {
    (a + 2) % 5 == b
}

#[inline]
fn p_hop(a: usize, b: usize) -> bool {
    (a + b) % 12 == 1
}

/// Compute Six Relatives (*Lục Thân*) label from house element and line element.
pub fn compute_liuyao_relative_vi(
    house_element_vi: &str,
    line_element_vi: &str,
) -> Result<String, String> {
    let h = el_idx(house_element_vi)?;
    let l = el_idx(line_element_vi)?;
    Ok(RELS_DIFF[floor_mod(l as i64 - h as i64, 5) as usize].to_string())
}

fn to_summary(s: &LiuyaoHexagramSpec) -> LiuyaoHexagramSummaryIR {
    LiuyaoHexagramSummaryIR {
        bits_index: s.bits_index,
        code_6bit: s.code_6bit.clone(),
        king_wen_number: s.king_wen_number,
        name_vi: s.name_vi.clone(),
        upper_trigram: s.upper_trigram.clone(),
        lower_trigram: s.lower_trigram.clone(),
        house_name_vi: s.house_name_vi.clone(),
        house_element_vi: s.house_element_vi.clone(),
        generation_type: s.generation_type.clone(),
        the_line: s.the_line,
        ung_line: s.ung_line,
    }
}

/// Derive 6 line values `{6,7,8,9}` using *Mai Hoa Dịch Số* time-based casting.
pub fn derive_mai_hoa_lines(t: &NormalizedBirthTemporal) -> [u8; 6] {
    let yb = t.pillars.lunar_year_pillar.branch_index;
    let m = t.lunar_active.effective_lunar_month as usize;
    let d = t.lunar_active.lunar_day as usize;
    let hb = t.true_solar_time.shichen_branch;
    let u = (yb + 1 + m + d) % 8;
    let lo = (u + hb + 1) % 8;
    let mv_rem = (yb + 1 + m + d + hb + 1) % 6;
    let mv = if mv_rem == 0 { 6 } else { mv_rem };
    let b6 = TT_BITS3[lo] | (TT_BITS3[u] << 3);

    let mut out = [0u8; 6];
    for (i, slot) in out.iter_mut().enumerate() {
        let y = ((b6 >> i) & 1) == 1;
        *slot = if i + 1 == mv {
            if y { 9 } else { 6 }
        } else if y {
            7
        } else {
            8
        };
    }
    out
}

fn stage4_at(ax: &LiuyaoAxiomSpec, el: &str, br: usize) -> Option<String> {
    let row = ax.trang_sinh_by_element.as_ref()?.get(el)?;
    let idx = row.iter().position(|&v| v == br)?;
    ax.stage4_labels_vi.as_ref()?.get(idx).cloned()
}

/// Analyze *Dụng Thần* / *Nguyên Thần* / *Kỵ Thần* / *Cừu Thần* for a focus relative.
pub fn analyze_liuyao_focus_target(
    ax: &LiuyaoAxiomSpec,
    primary_hexagram: &LiuyaoHexagramSummaryIR,
    month_branch_index: usize,
    nhat_than_branch: usize,
    lines: &[LiuyaoLineIR],
    phuc_than: &[LiuyaoPhucThanIR],
    focus_relative: Option<LiuyaoFocusRelative>,
) -> Result<LiuyaoDungThanAnalysisIR, String> {
    let tgt = focus_relative.unwrap_or(LiuyaoFocusRelative::The);
    let els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);
    let m_el = el_idx(&els[month_branch_index])?;
    let d_el = el_idx(&els[nhat_than_branch])?;
    let ax_s = ax.season_strength_labels.as_deref().unwrap_or(&[]);

    let matched: Vec<&LiuyaoLineIR> = match tgt {
        LiuyaoFocusRelative::The => lines.iter().filter(|l| l.is_the).collect(),
        LiuyaoFocusRelative::Ung => lines.iter().filter(|l| l.is_ung).collect(),
        _ => lines
            .iter()
            .filter(|l| l.relative_vi == tgt.as_str())
            .collect(),
    };

    let (src, prim, nums, luong_hien, d_el_vi) = if !matched.is_empty() {
        let nums: Vec<usize> = matched.iter().map(|l| l.line_number).collect();
        let luong_hien = matched.len() > 1;
        let rnk = |l: &LiuyaoLineIR| -> usize {
            (if l.is_moving { 0 } else { 16 })
                + (if l.is_the {
                    0
                } else if l.is_ung {
                    4
                } else {
                    8
                })
                + (if l.nguyet_pha_status == LiuyaoNguyetPhaStatus::NguyetPhaBroken
                    || l.is_nhat_pha
                    || l.tuan_khong_kind == LiuyaoTuanKhongKind::ChanKhong
                {
                    2
                } else {
                    0
                })
                + (if Some(l.season_strength.as_str()) == ax_s.first().map(String::as_str)
                    || Some(l.season_strength.as_str()) == ax_s.get(1).map(String::as_str)
                {
                    0
                } else {
                    1
                })
        };
        let mut sorted = matched;
        sorted.sort_by(|a, b| rnk(a).cmp(&rnk(b)).then_with(|| a.line_number.cmp(&b.line_number)));
        let top = sorted[0];
        (
            LiuyaoDungThanSource::HexagramLine,
            Some(top.line_number),
            nums,
            luong_hien,
            top.element_vi.as_str(),
        )
    } else {
        let rel_pos = RELS_DIFF
            .iter()
            .position(|&r| r == tgt.as_str())
            .unwrap_or(0);
        let t_el = (el_idx(&primary_hexagram.house_element_vi)? + rel_pos) % 5;
        let d_el_vi = ELEMENTS_VI[t_el];
        if m_el == t_el || d_el == t_el {
            (
                LiuyaoDungThanSource::NhatNguyet,
                None,
                Vec::new(),
                false,
                d_el_vi,
            )
        } else {
            let p_line = phuc_than
                .iter()
                .find(|p| p.missing_relative_vi == tgt.as_str())
                .map(|p| p.line_number);
            (
                LiuyaoDungThanSource::PhucThan,
                p_line,
                Vec::new(),
                false,
                d_el_vi,
            )
        }
    };

    let ed = el_idx(d_el_vi)?;
    let h_el = &primary_hexagram.house_element_vi;
    let de = ELEMENTS_VI[ed];
    let ne = ELEMENTS_VI[(ed + 4) % 5];
    let ke = ELEMENTS_VI[(ed + 3) % 5];
    let ce = ELEMENTS_VI[(ed + 2) % 5];

    Ok(LiuyaoDungThanAnalysisIR {
        focus_relative,
        effective_target_vi: tgt,
        dung_than_source: src,
        primary_dung_than_line: prim,
        dung_than_line_numbers: nums,
        is_luong_hien: luong_hien,
        dung_than_element_vi: de.to_string(),
        nguyen_than_element_vi: ne.to_string(),
        ky_than_element_vi: ke.to_string(),
        cuu_than_element_vi: ce.to_string(),
        dung_than_relative_vi: compute_liuyao_relative_vi(h_el, de)?,
        nguyen_than_relative_vi: compute_liuyao_relative_vi(h_el, ne)?,
        ky_than_relative_vi: compute_liuyao_relative_vi(h_el, ke)?,
        cuu_than_relative_vi: compute_liuyao_relative_vi(h_el, ce)?,
    })
}

/// Cast a full 6-line Chu Dịch / Lục Hào hexagram chart matching TS `castLiuyaoChart`.
pub fn cast_liuyao_chart(
    ax: &LiuyaoAxiomSpec,
    temporal: &NormalizedBirthTemporal,
    line_values: &[u8],
    method: LiuyaoCastMethod,
    focus_relative: Option<LiuyaoFocusRelative>,
) -> Result<LiuyaoChartIR, String> {
    if line_values.len() != 6 {
        return Err(format!("Liuyao requires 6 lines; got {}", line_values.len()));
    }
    for (i, &v) in line_values.iter().enumerate() {
        if !(6..=9).contains(&v) {
            return Err(format!("Invalid line {}: {v}", i + 1));
        }
    }

    let b_els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);
    let s_lbl = ax.season_strength_labels.as_deref().unwrap_or(&[]);
    let t_lbl = ax.transformation_labels.as_deref().unwrap_or(&[]);
    let tien: HashSet<&str> = ax
        .tien_than_pairs
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(String::as_str)
        .collect();
    let thoai: HashSet<&str> = ax
        .thoai_than_pairs
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(String::as_str)
        .collect();

    let mut p_bits: usize = 0;
    let mut t_bits: usize = 0;
    let mut moving_lines = Vec::new();
    for (i, &v) in line_values.iter().enumerate() {
        if v == 7 || v == 9 {
            p_bits |= 1 << i;
        }
        if v == 7 || v == 6 {
            t_bits |= 1 << i;
        }
        if v == 6 || v == 9 {
            moving_lines.push(i + 1);
        }
    }

    let p_spec = &ax.hexagrams_by_bits[p_bits];
    let t_spec = &ax.hexagrams_by_bits[t_bits];
    let d_stem = temporal.pillars.day_pillar.stem_index;
    let d_br = temporal.pillars.day_pillar.branch_index;
    let m_br = temporal.pillars.bazi_month_pillar.branch_index;
    let np_br = (m_br + 6) % 12;
    let tk0 = floor_mod(d_br as i64 + 9 - d_stem as i64 + 1, 12) as usize;
    let tk1 = floor_mod(d_br as i64 + 9 - d_stem as i64 + 2, 12) as usize;
    let beasts = &ax.six_beasts_by_day_stem[&d_stem.to_string()];
    let m_el = el_idx(&b_els[m_br])?;
    let d_el = el_idx(&b_els[d_br])?;
    let l_br = &p_spec.line_branches;
    let l_el = &p_spec.line_elements_vi;
    let l_el_idx: Vec<usize> = l_el.iter().map(|e| el_idx(e)).collect::<Result<_, _>>()?;
    let is_mv: Vec<bool> = line_values.iter().map(|&v| v == 6 || v == 9).collect();

    let mut lines = Vec::with_capacity(6);
    for i in 0..6usize {
        let raw = line_values[i];
        let mv = is_mv[i];
        let b = l_br[i];
        let e_vi = &l_el[i];
        let e_idx = l_el_idx[i];
        let p_idx = PHASE_DIFF[floor_mod(m_el as i64 - e_idx as i64, 5) as usize];
        let is_tk = b == tk0 || b == tk1;
        let is_np = b == np_br;
        let is_day_h = b == d_br || gen(d_el, e_idx) || d_el == e_idx || p_hop(b, d_br);
        let has_mv_s = (0..6).any(|j| {
            j != i && is_mv[j] && (gen(l_el_idx[j], e_idx) || p_hop(l_br[j], b))
        });
        let is_strong = p_idx <= 1 || b == m_br || is_day_h || has_mv_s;

        let tuan_khong_kind = if !is_tk {
            LiuyaoTuanKhongKind::None
        } else if ((p_idx == 4 && !matches!(m_br, 1 | 4 | 7 | 10)) || is_np)
            && !mv
            && !is_day_h
            && !has_mv_s
        {
            LiuyaoTuanKhongKind::ChanKhong
        } else if mv || is_strong {
            LiuyaoTuanKhongKind::GiaKhong
        } else {
            LiuyaoTuanKhongKind::ChanKhong
        };

        let nguyet_pha_status = if !is_np {
            LiuyaoNguyetPhaStatus::None
        } else if mv || is_day_h || has_mv_s || b == m_br {
            LiuyaoNguyetPhaStatus::NguyetPhaRescued
        } else {
            LiuyaoNguyetPhaStatus::NguyetPhaBroken
        };

        let is_nhat_xung = (d_br + 6) % 12 == b;
        let tb = if mv { Some(t_spec.line_branches[i]) } else { None };
        let te_vi = if mv {
            Some(t_spec.line_elements_vi[i].clone())
        } else {
            None
        };

        let mut tags = Vec::new();
        if let (Some(tb_v), Some(ref te_v)) = (tb, &te_vi) {
            let te = el_idx(te_v)?;
            let pair = format!("{b}->{tb_v}");
            let st4 = ax
                .trang_sinh_by_element
                .as_ref()
                .and_then(|m| m.get(e_vi));
            let flags = [
                tien.contains(pair.as_str()),
                thoai.contains(pair.as_str()),
                gen(te, e_idx),
                ctr(te, e_idx),
                st4.is_some_and(|v| tb_v == v[2]),
                p_hop(b, tb_v),
                (b + 6) % 12 == tb_v,
                st4.is_some_and(|v| tb_v == v[3]),
                tb_v == tk0 || tb_v == tk1,
                tb_v == np_br,
            ];
            for (ti, &ok) in flags.iter().enumerate() {
                if ok {
                    if let Some(lbl) = t_lbl.get(ti) {
                        if !lbl.is_empty() {
                            tags.push(lbl.clone());
                        }
                    }
                }
            }
        }

        let transformed_relative_vi = match &te_vi {
            Some(te_v) => Some(compute_liuyao_relative_vi(&p_spec.house_element_vi, te_v)?),
            None => None,
        };

        lines.push(LiuyaoLineIR {
            line_number: i + 1,
            raw_value: raw,
            is_yang: raw == 7 || raw == 9,
            is_moving: mv,
            is_the: i + 1 == p_spec.the_line,
            is_ung: i + 1 == p_spec.ung_line,
            stem_index: p_spec.line_stems[i],
            stem_vi: STEMS_VI[p_spec.line_stems[i]].to_string(),
            branch_index: b,
            branch_vi: BRANCHES_VI[b].to_string(),
            element_vi: e_vi.clone(),
            relative_vi: p_spec.line_relatives_vi[i].clone(),
            beast_vi: beasts[i].clone(),
            is_tuan_khong: is_tk,
            is_nguyet_pha: is_np,
            transformed_branch_index: tb,
            transformed_branch_vi: tb.map(|x| BRANCHES_VI[x].to_string()),
            transformed_element_vi: te_vi,
            transformed_relative_vi,
            season_strength: s_lbl.get(p_idx).cloned().unwrap_or_default(),
            month_stage4_vi: stage4_at(ax, e_vi, m_br),
            day_stage4_vi: stage4_at(ax, e_vi, d_br),
            tuan_khong_kind,
            nguyet_pha_status,
            is_nhat_xung,
            is_am_dong: !mv && is_nhat_xung && is_strong,
            is_nhat_pha: !mv && is_nhat_xung && !is_strong,
            is_dong_tan: mv && is_nhat_xung && !is_strong,
            transformation_tags: tags,
        });
    }

    let pure = ax
        .hexagrams_by_bits
        .iter()
        .find(|h| h.house_name_vi == p_spec.house_name_vi && h.upper_trigram == h.lower_trigram)
        .ok_or_else(|| format!("Pure base not found for '{}'", p_spec.house_name_vi))?;

    let mut phuc_than = Vec::new();
    let pres_rels: HashSet<&str> = p_spec
        .line_relatives_vi
        .iter()
        .map(String::as_str)
        .collect();
    let missing: HashSet<&str> = RELS_DIFF
        .iter()
        .copied()
        .filter(|r| !pres_rels.contains(r))
        .collect();
    let msgs = ax
        .phuc_than_reasons_vi
        .as_ref()
        .map(|r| r.as_ordered_slice())
        .unwrap_or([""; 10]);
    let st4_l = ax.stage4_labels_vi.as_deref().unwrap_or(&[]);

    if !missing.is_empty() {
        for (i, phi) in lines.iter().enumerate() {
            let b_rel = &pure.line_relatives_vi[i];
            if !missing.contains(b_rel.as_str()) {
                continue;
            }
            let pb = pure.line_branches[i];
            let p_el = &pure.line_elements_vi[i];
            let pe_idx = el_idx(p_el)?;
            let fe_idx = el_idx(&phi.element_vi)?;
            let phi_sinh = gen(fe_idx, pe_idx);
            let phi_khac = ctr(fe_idx, pe_idx);
            let phuc_khac = ctr(pe_idx, fe_idx);
            let m_h = pb == m_br
                || gen(m_el, pe_idx)
                || PHASE_DIFF[floor_mod(m_el as i64 - pe_idx as i64, 5) as usize] <= 1;
            let d_h = pb == d_br || gen(d_el, pe_idx) || p_hop(pb, d_br);
            let mv_h = lines.iter().any(|l| {
                l.is_moving
                    && (el_idx(&l.element_vi).is_ok_and(|le| gen(le, pe_idx))
                        || p_hop(l.branch_index, pb))
            });
            let f_wk = phi.is_tuan_khong
                || phi.is_nguyet_pha
                || PHASE_DIFF[floor_mod(m_el as i64 - fe_idx as i64, 5) as usize] >= 2
                || [phi.month_stage4_vi.as_deref(), phi.day_stage4_vi.as_deref()]
                    .into_iter()
                    .any(|v| v == st4_l.get(2).map(String::as_str) || v == st4_l.get(3).map(String::as_str));
            let f_cl = (phi.branch_index + 6) % 12 == m_br
                || (phi.branch_index + 6) % 12 == d_br
                || ctr(m_el, fe_idx)
                || ctr(d_el, fe_idx);
            let p_ew = (pb == tk0 || pb == tk1 || pb == np_br) && !(m_h || d_h || mv_h);
            let p_at = ctr(m_el, pe_idx)
                || ctr(d_el, pe_idx)
                || (pb + 6) % 12 == d_br
                || pb == np_br;
            let f_blk = phi_khac
                && !phi.is_tuan_khong
                && !phi.is_nguyet_pha
                && PHASE_DIFF[floor_mod(m_el as i64 - fe_idx as i64, 5) as usize] <= 1;

            let flags = [
                phi_sinh, phi_khac, phuc_khac, m_h, d_h, mv_h, f_wk, f_cl, p_ew, p_at,
            ];
            let mut reasons_vi = Vec::new();
            for (fi, &ok) in flags.iter().enumerate() {
                if ok && !msgs[fi].is_empty() {
                    reasons_vi.push(msgs[fi].to_string());
                }
            }
            let status = if f_blk || p_ew || (p_at && !m_h && !d_h && !mv_h) {
                LiuyaoPhucThanStatus::VoDung
            } else if m_h || d_h || phi_sinh || mv_h || f_wk || f_cl {
                LiuyaoPhucThanStatus::HuuDung
            } else {
                LiuyaoPhucThanStatus::VoDung
            };
            phuc_than.push(LiuyaoPhucThanIR {
                line_number: i + 1,
                missing_relative_vi: b_rel.clone(),
                stem_index: pure.line_stems[i],
                branch_index: pb,
                branch_vi: BRANCHES_VI[pb].to_string(),
                element_vi: p_el.clone(),
                phi_than_branch_vi: phi.branch_vi.clone(),
                phi_than_element_vi: phi.element_vi.clone(),
                phi_than_relative_vi: phi.relative_vi.clone(),
                phi_sinh_phuc: phi_sinh,
                phi_khac_phuc: phi_khac,
                phuc_khac_phi: phuc_khac,
                phi_blocks_phuc: f_blk,
                status,
                reasons_vi,
            });
        }
    }

    let p_hex = to_summary(p_spec);
    let t_hex = to_summary(t_spec);
    let has_mv = !moving_lines.is_empty();
    let dung_than_analysis = analyze_liuyao_focus_target(
        ax,
        &p_hex,
        m_br,
        d_br,
        &lines,
        &phuc_than,
        focus_relative,
    )?;

    let mode_of = |brs: &[usize]| -> LiuyaoStructuralMode {
        if (0..3).all(|i| (brs[i] + brs[i + 3]) % 12 == 1) {
            LiuyaoStructuralMode::LucHop
        } else if (0..3).all(|i| (brs[i] + 6) % 12 == brs[i + 3]) {
            LiuyaoStructuralMode::LucXung
        } else {
            LiuyaoStructuralMode::Thuong
        }
    };
    let pm = mode_of(l_br);
    let tm = if has_mv {
        Some(mode_of(&t_spec.line_branches))
    } else {
        None
    };

    let chk_tri = |st: usize, clash: bool| -> bool {
        (0..3).any(|k| is_mv[st + k])
            && (0..3).all(|k| {
                if clash {
                    (l_br[st + k] + 6) % 12 == t_spec.line_branches[st + k]
                } else {
                    l_br[st + k] == t_spec.line_branches[st + k]
                }
            })
    };
    let is_phan = has_mv && (chk_tri(0, true) || chk_tri(3, true));
    let is_phuc = has_mv && (chk_tri(0, false) || chk_tri(3, false));
    let is_du = p_spec.generation_type == "Du Hồn";
    let is_quy = p_spec.generation_type == "Quy Hồn";
    let tag_l = ax.summary_tag_labels.as_deref().unwrap_or(&[]);
    let tag_flags = [
        pm == LiuyaoStructuralMode::LucHop,
        pm == LiuyaoStructuralMode::LucXung,
        tm == Some(LiuyaoStructuralMode::LucHop),
        tm == Some(LiuyaoStructuralMode::LucXung),
        pm == LiuyaoStructuralMode::LucXung && tm == Some(LiuyaoStructuralMode::LucHop),
        pm == LiuyaoStructuralMode::LucHop && tm == Some(LiuyaoStructuralMode::LucXung),
        is_phan,
        is_phuc,
        is_du,
        is_quy,
        !has_mv,
    ];
    let mut summary_tags = Vec::new();
    for (ti, &ok) in tag_flags.iter().enumerate() {
        if ok {
            if let Some(lbl) = tag_l.get(ti) {
                if !lbl.is_empty() {
                    summary_tags.push(lbl.clone());
                }
            }
        }
    }

    Ok(LiuyaoChartIR {
        method,
        line_values: line_values.to_vec(),
        primary_hexagram: p_hex,
        transformed_hexagram: t_hex,
        has_moving_lines: has_mv,
        moving_lines,
        month_branch_index: m_br,
        nguyet_pha_branch: np_br,
        nhat_than_branch: d_br,
        tuan_khong_branches: [tk0, tk1],
        lines,
        phuc_than,
        dung_than_analysis,
        hexagram_diagnostics: LiuyaoHexagramDiagnosticsIR {
            primary_structural_mode: pm,
            transformed_structural_mode: tm,
            is_phan_ngam: is_phan,
            is_phuc_ngam: is_phuc,
            is_du_hon: is_du,
            is_quy_hon: is_quy,
            summary_tags,
        },
    })
}
