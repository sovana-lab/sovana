//! Stratified forward-chaining provenance DAG, Church-Rosser confluence,
//! `IsomorphicContextFilter`, and paraconsistent conflict detector matching
//! `packages/solver/src/dag.ts` bit-for-bit.

use crate::types::{
    ConditionAST, ConflictKind, ContextFilterEcho, DagMessagesSpec, FlySihuaMode,
    IsomorphicContextFilter, LiuyaoStateFlag, LiuyaoTheUngRelation, PalaceFlag,
    ParaconsistentConflict, ProvenanceNode, RuleIR, RulePolarity, RuleSilo, SolverReportIR,
    ThaiTueTuLinhScope, TuHoaDirectionFilter, special_pattern_as_str,
};
use sovana_east::{
    BaziBranchInteractionKind, BaziHoaStatus, BaziStemInteractionKind, ChartIR, EastContext,
    LiuyaoDungThanSource, LiuyaoNguyetPhaStatus, LiuyaoPhucThanStatus, LiuyaoTuanKhongKind,
    SihuaTransform, ZiweiChartIR, ZiweiPalaceGroup, ZiweiPalaceIR, ZiweiSilo, compare_code_point,
};
use sovana_geo_time::floor_mod;
use std::collections::{HashMap, HashSet};

#[inline]
pub(crate) fn ziwei_silo_str(s: ZiweiSilo) -> &'static str {
    match s {
        ZiweiSilo::NamPhai => "nam-phai",
        ZiweiSilo::ToanThu => "toan-thu",
        ZiweiSilo::BacPhaiPhiTinh => "bac-phai-phi-tinh",
    }
}

#[inline]
pub(crate) fn sihua_str(t: SihuaTransform) -> &'static str {
    match t {
        SihuaTransform::HoaLoc => "Hóa Lộc",
        SihuaTransform::HoaQuyen => "Hóa Quyền",
        SihuaTransform::HoaKhoa => "Hóa Khoa",
        SihuaTransform::HoaKy => "Hóa Kỵ",
    }
}

#[inline]
fn stem_kind_str(k: BaziStemInteractionKind) -> &'static str {
    match k {
        BaziStemInteractionKind::NguHop => "NGU_HOP",
        BaziStemInteractionKind::ThienCanXung => "THIEN_CAN_XUNG",
    }
}

#[inline]
fn hoa_status_str(h: BaziHoaStatus) -> &'static str {
    match h {
        BaziHoaStatus::HopHoa => "HOP_HOA",
        BaziHoaStatus::HopBan => "HOP_BAN",
        BaziHoaStatus::TranhHop => "TRANH_HOP",
    }
}

#[inline]
fn palace_group_str(g: ZiweiPalaceGroup) -> &'static str {
    match g {
        ZiweiPalaceGroup::LucNoiCung => "LUC_NOI_CUNG",
        ZiweiPalaceGroup::LucNgoaiCung => "LUC_NGOAI_CUNG",
    }
}

#[inline]
fn element_index(el: &str) -> Option<usize> {
    match el {
        "Mộc" => Some(0),
        "Hỏa" => Some(1),
        "Thổ" => Some(2),
        "Kim" => Some(3),
        "Thủy" => Some(4),
        _ => None,
    }
}

const BRANCH_ELEMENT_INDEX: [usize; 12] = [4, 2, 0, 0, 2, 1, 1, 2, 3, 3, 2, 4];

fn tag_by_diag(diag: &str) -> Option<&'static str> {
    match diag {
        "HOA_TIEN_THAN" => Some("Hóa Tiến"),
        "HOA_THOAI_THAN" => Some("Hóa Thoái"),
        "HOA_HOI_DAU_SINH" => Some("Hồi Đầu Sinh"),
        "HOA_HOI_DAU_KHAC" => Some("Hồi Đầu Khắc"),
        "HOA_MO" => Some("Hóa Mộ"),
        "HOA_TUYET" => Some("Hóa Tuyệt"),
        _ => None,
    }
}

#[inline]
fn is_tien_than_pair(from_b: usize, to_b: usize) -> bool {
    matches!(
        (from_b, to_b),
        (11, 0) | (2, 3) | (5, 6) | (8, 9) | (1, 4) | (4, 7) | (7, 10)
    )
}

#[inline]
fn is_thoai_than_pair(from_b: usize, to_b: usize) -> bool {
    matches!(
        (from_b, to_b),
        (0, 11) | (3, 2) | (6, 5) | (9, 8) | (4, 1) | (7, 4) | (10, 7)
    )
}

fn sorted_unique(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut set: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if set.insert(item.clone()) {
            out.push(item);
        }
    }
    out.sort_by(|a, b| compare_code_point(a, b));
    out
}

pub(crate) fn format_positional_template(tpl: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(tpl.len());
    let bytes = tpl.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'}' {
                if let Ok(idx) = tpl[i + 1..j].parse::<usize>() {
                    if let Some(arg) = args.get(idx) {
                        out.push_str(arg);
                    }
                    i = j + 1;
                    continue;
                }
            }
        }
        let ch = tpl[i..].chars().next().expect("valid utf8");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_palace_by_branch(ziwei: &ZiweiChartIR, branch_index: i64) -> Option<&ZiweiPalaceIR> {
    let b = floor_mod(branch_index, 12) as usize;
    ziwei.palaces.iter().find(|p| p.branch_index == b)
}

fn palace_has_star_or_transform(palace: &ZiweiPalaceIR, star_or_transform: &str) -> bool {
    for s in &palace.major_stars {
        if s.name == star_or_transform || s.sihua_transform.map(sihua_str) == Some(star_or_transform) {
            return true;
        }
    }
    for s in &palace.minor_stars {
        if s.name == star_or_transform || s.sihua_transform.map(sihua_str) == Some(star_or_transform) {
            return true;
        }
    }
    palace.thai_tue_star == star_or_transform
        || palace.trang_sinh_star == star_or_transform
        || palace.bac_sy_star == star_or_transform
}

fn ensure_ziwei_chart<'a>(
    east_ctx: &EastContext,
    chart: &'a ChartIR,
    rule_silo: RuleSilo,
    explicit_silo: Option<ZiweiSilo>,
    bac_phai_cache: &'a mut Option<ZiweiChartIR>,
) -> Result<(ZiweiSilo, &'a ZiweiChartIR), String> {
    let silo_id = explicit_silo.unwrap_or(match rule_silo {
        RuleSilo::ToanThu => ZiweiSilo::ToanThu,
        RuleSilo::BacPhaiPhiTinh => ZiweiSilo::BacPhaiPhiTinh,
        _ => ZiweiSilo::NamPhai,
    });
    match silo_id {
        ZiweiSilo::ToanThu => Ok((silo_id, &chart.ziwei_toan_thu)),
        ZiweiSilo::NamPhai => Ok((silo_id, &chart.ziwei_nam_phai)),
        ZiweiSilo::BacPhaiPhiTinh => {
            if let Some(ref existing) = chart.ziwei_bac_phai_phi_tinh {
                Ok((silo_id, existing))
            } else {
                if bac_phai_cache.is_none() {
                    let target_year = chart.ziwei_nam_phai.luu_nien.as_ref().map(|l| l.target_year);
                    let built = east_ctx.cast_ziwei_chart(
                        &chart.temporal,
                        chart.gender,
                        ZiweiSilo::BacPhaiPhiTinh,
                        target_year,
                    )?;
                    *bac_phai_cache = Some(built);
                }
                Ok((silo_id, bac_phai_cache.as_ref().expect("cached")))
            }
        }
    }
}

fn bazi_has_ten_god(chart: &ChartIR, ten_god: &str) -> bool {
    let bz = &chart.bazi;
    for (is_day, p) in [
        (false, &bz.year_pillar),
        (false, &bz.month_pillar),
        (true, &bz.day_pillar),
        (false, &bz.hour_pillar),
    ] {
        if !is_day && p.stem_ten_god == ten_god {
            return true;
        }
        if p.hidden_stems.iter().any(|hs| hs.ten_god == ten_god) {
            return true;
        }
    }
    false
}

#[inline]
fn el_step(from_el: Option<&str>, to_el: Option<&str>, step: usize) -> bool {
    let (Some(f), Some(t)) = (from_el, to_el) else {
        return false;
    };
    let (Some(a), Some(b)) = (element_index(f), element_index(t)) else {
        return false;
    };
    (a + step) % 5 == b
}

fn compute_the_ung_relation(chart: &ChartIR) -> Option<LiuyaoTheUngRelation> {
    let ly = chart.liuyao.as_ref()?;
    let the_line = ly.lines.iter().find(|l| l.is_the)?;
    let ung_line = ly.lines.iter().find(|l| l.is_ung)?;
    let e_the = element_index(&the_line.element_vi)?;
    let e_ung = element_index(&ung_line.element_vi)?;
    if e_the == e_ung {
        Some(LiuyaoTheUngRelation::TyHoa)
    } else if (e_the + 1) % 5 == e_ung {
        Some(LiuyaoTheUngRelation::TheSinhUng)
    } else if (e_ung + 1) % 5 == e_the {
        Some(LiuyaoTheUngRelation::UngSinhThe)
    } else if (e_the + 2) % 5 == e_ung {
        Some(LiuyaoTheUngRelation::TheKhacUng)
    } else {
        Some(LiuyaoTheUngRelation::UngKhacThe)
    }
}

fn eval_liuyao_flag(chart: &ChartIR, flag: LiuyaoStateFlag) -> bool {
    let Some(ly) = chart.liuyao.as_ref() else {
        return false;
    };
    let the_line = ly.lines.iter().find(|l| l.is_the);
    let ung_line = ly.lines.iter().find(|l| l.is_ung);
    let is_the_vt = || -> bool {
        let Some(tl) = the_line else {
            return false;
        };
        let Some(e_the) = element_index(&tl.element_vi) else {
            return false;
        };
        let e_month = BRANCH_ELEMENT_INDEX[floor_mod(ly.month_branch_index as i64, 12) as usize];
        e_the == e_month || (e_month + 1) % 5 == e_the
    };

    match flag {
        LiuyaoStateFlag::TheTuanKhong => the_line.is_some_and(|l| l.is_tuan_khong),
        LiuyaoStateFlag::TheNguyetPha => the_line.is_some_and(|l| l.is_nguyet_pha),
        LiuyaoStateFlag::UngTuanKhong => ung_line.is_some_and(|l| l.is_tuan_khong),
        LiuyaoStateFlag::UngNguyetPha => ung_line.is_some_and(|l| l.is_nguyet_pha),
        LiuyaoStateFlag::TheDong => the_line.is_some_and(|l| l.is_moving),
        LiuyaoStateFlag::UngDong => ung_line.is_some_and(|l| l.is_moving),
        LiuyaoStateFlag::HoaTienThan => ly.lines.iter().any(|l| {
            l.is_moving
                && l.transformed_branch_index
                    .is_some_and(|tb| is_tien_than_pair(l.branch_index, tb))
        }),
        LiuyaoStateFlag::HoaThoaiThan => ly.lines.iter().any(|l| {
            l.is_moving
                && l.transformed_branch_index
                    .is_some_and(|tb| is_thoai_than_pair(l.branch_index, tb))
        }),
        LiuyaoStateFlag::HoaHoiDauSinh => ly
            .lines
            .iter()
            .any(|l| l.is_moving && el_step(l.transformed_element_vi.as_deref(), Some(&l.element_vi), 1)),
        LiuyaoStateFlag::HoaHoiDauKhac => ly
            .lines
            .iter()
            .any(|l| l.is_moving && el_step(l.transformed_element_vi.as_deref(), Some(&l.element_vi), 2)),
        LiuyaoStateFlag::TheVuongTuong => is_the_vt(),
        LiuyaoStateFlag::TheHuuTu => {
            let Some(tl) = the_line else {
                return false;
            };
            let Some(e_the) = element_index(&tl.element_vi) else {
                return false;
            };
            let e_month = BRANCH_ELEMENT_INDEX[floor_mod(ly.month_branch_index as i64, 12) as usize];
            !(e_the == e_month || (e_month + 1) % 5 == e_the)
        }
        LiuyaoStateFlag::HasPhucThan => !ly.phuc_than.is_empty(),
        LiuyaoStateFlag::PhiSinhPhuc => ly
            .phuc_than
            .iter()
            .any(|p| el_step(Some(&p.phi_than_element_vi), Some(&p.element_vi), 1)),
        LiuyaoStateFlag::PhiKhacPhuc => ly
            .phuc_than
            .iter()
            .any(|p| el_step(Some(&p.phi_than_element_vi), Some(&p.element_vi), 2)),
        LiuyaoStateFlag::PhiLamKhongPha => ly.phuc_than.iter().any(|p| {
            p.line_number >= 1
                && ly
                    .lines
                    .get(p.line_number - 1)
                    .is_some_and(|l| l.is_tuan_khong || l.is_nguyet_pha)
        }),
        LiuyaoStateFlag::TheAmDong => the_line.is_some_and(|tl| {
            !tl.is_moving
                && is_the_vt()
                && floor_mod(ly.nhat_than_branch as i64 + 6, 12) as usize == tl.branch_index
        }),
    }
}

struct EvalOutcome {
    matched: bool,
    cost: i64,
    parents: Vec<String>,
    facts: Vec<String>,
}

impl EvalOutcome {
    fn unmatched() -> Self {
        Self {
            matched: false,
            cost: 0,
            parents: Vec::new(),
            facts: Vec::new(),
        }
    }

    fn ok(fact: String) -> Self {
        Self {
            matched: true,
            cost: 0,
            parents: Vec::new(),
            facts: vec![fact],
        }
    }

    fn ok_with_parent(fact: String, cost: i64, parents: Vec<String>) -> Self {
        Self {
            matched: true,
            cost,
            parents,
            facts: vec![fact],
        }
    }
}

#[inline]
fn opt_non_empty(v: Option<&str>) -> Option<&str> {
    v.filter(|s| !s.is_empty())
}

fn evaluate_condition(
    east_ctx: &EastContext,
    cond: &ConditionAST,
    chart: &ChartIR,
    rule_silo: RuleSilo,
    derived_map: &HashMap<String, ProvenanceNode>,
    bac_phai_cache: &mut Option<ZiweiChartIR>,
) -> Result<EvalOutcome, String> {
    match cond {
        ConditionAST::YearStemIn { stems } => {
            let y_stem = if rule_silo == RuleSilo::Bazi {
                chart.temporal.pillars.bazi_year_pillar.stem_index
            } else {
                chart.temporal.pillars.lunar_year_pillar.stem_index
            };
            Ok(if stems.contains(&y_stem) {
                EvalOutcome::ok(format!("stem:year:{y_stem}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::BaziStrengthIs { value } => {
            if chart.bazi.strength_class == *value {
                let s = match value {
                    sovana_east::BaziStrengthClass::ThanVuong => "THAN_VUONG",
                    sovana_east::BaziStrengthClass::ThanNhuoc => "THAN_NHUOC",
                    sovana_east::BaziStrengthClass::CanBang => "CAN_BANG",
                };
                Ok(EvalOutcome::ok(format!("bazi:strength:{s}")))
            } else {
                Ok(EvalOutcome::unmatched())
            }
        }
        ConditionAST::DayStemIn { stems } => {
            let d_stem = chart.temporal.pillars.day_pillar.stem_index;
            Ok(if stems.contains(&d_stem) {
                EvalOutcome::ok(format!("bazi:day_stem:{d_stem}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::MonthBranchIn { branches } => {
            let m_branch = chart.temporal.pillars.bazi_month_pillar.branch_index;
            Ok(if branches.contains(&m_branch) {
                EvalOutcome::ok(format!("bazi:month_branch:{m_branch}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::BaziHasTenGod { ten_god } => Ok(if bazi_has_ten_god(chart, ten_god) {
            EvalOutcome::ok(format!("bazi:ten_god:{ten_god}"))
        } else {
            EvalOutcome::unmatched()
        }),
        ConditionAST::LiuyaoHasMoving { value } => {
            let matched = chart
                .liuyao
                .as_ref()
                .is_some_and(|ly| (!ly.moving_lines.is_empty()) == *value);
            Ok(if matched {
                EvalOutcome::ok(format!("liuyao:has_moving:{value}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::LiuyaoTheUngRelation { relation } => {
            Ok(if compute_the_ung_relation(chart) == Some(*relation) {
                EvalOutcome::ok(format!("liuyao:the_ung:{}", relation.as_str()))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::LiuyaoStateFlag { flag } => Ok(if eval_liuyao_flag(chart, *flag) {
            EvalOutcome::ok(format!("liuyao:flag:{}", flag.as_str()))
        } else {
            EvalOutcome::unmatched()
        }),
        ConditionAST::BaziHasInteraction {
            kind,
            hoa_status,
            result_element_vi,
            subtype,
        }
        | ConditionAST::BaziLuuNienInteraction {
            kind,
            hoa_status,
            result_element_vi,
            subtype,
        } => {
            let is_base = matches!(cond, ConditionAST::BaziHasInteraction { .. });
            let inter = if is_base {
                Some(&chart.bazi.interactions)
            } else {
                chart.bazi.luu_nien.as_ref().map(|ln| &ln.interactions)
            };
            let Some(inter) = inter else {
                return Ok(EvalOutcome::unmatched());
            };
            let Some(raw_kind) = kind.as_deref() else {
                return Ok(EvalOutcome::unmatched());
            };
            let hoa = opt_non_empty(hoa_status.as_deref());
            let res_el = opt_non_empty(result_element_vi.as_deref());
            let sub = opt_non_empty(subtype.as_deref());

            let stem_hit = inter.stem_interactions.iter().any(|x| {
                stem_kind_str(x.kind) == raw_kind
                    && hoa.is_none_or(|h| x.hoa_status.map(hoa_status_str) == Some(h))
                    && res_el.is_none_or(|r| x.result_element_vi.as_deref() == Some(r))
                    && sub.is_none()
            });
            let branch_hit = inter.branch_interactions.iter().any(|x| {
                BaziBranchInteractionKind::as_str(x.kind) == raw_kind
                    && hoa.is_none_or(|h| x.hoa_status.map(hoa_status_str) == Some(h))
                    && res_el.is_none_or(|r| x.result_element_vi.as_deref() == Some(r))
                    && sub.is_none_or(|s| x.subtype.as_deref() == Some(s))
            });
            if !(stem_hit || branch_hit) {
                return Ok(EvalOutcome::unmatched());
            }
            let pfx = if is_base {
                "bazi:interaction"
            } else {
                "bazi:luu_nien"
            };
            let mut parts: Vec<&str> = Vec::new();
            if !raw_kind.is_empty() {
                parts.push(raw_kind);
            }
            if let Some(h) = hoa {
                parts.push(h);
            }
            if let Some(r) = res_el {
                parts.push(r);
            }
            if let Some(s) = sub {
                parts.push(s);
            }
            Ok(EvalOutcome::ok(format!("{pfx}:{}", parts.join(":"))))
        }
        ConditionAST::BaziDungThanIs { element_vi, role } => {
            let syn = &chart.bazi.dung_than_synthesis;
            let eff_role = opt_non_empty(role.as_deref()).unwrap_or("dungThan");
            let matched = match eff_role {
                "dungThan" => syn.dung_than_element_vi == *element_vi,
                "hyThan" => syn.hy_than_element_vi == *element_vi,
                "kyThan" => syn.ky_than_elements_vi.iter().any(|k| k == element_vi),
                _ => {
                    syn.dung_than_element_vi == *element_vi
                        || syn.hy_than_element_vi == *element_vi
                }
            };
            Ok(if matched {
                EvalOutcome::ok(format!("bazi:dung_than:{eff_role}:{element_vi}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::BaziSpecialPatternIs { pattern, value } => {
            let target = pattern.as_deref().or(value.as_deref());
            let matched = target.is_some_and(|t| {
                !t.is_empty()
                    && special_pattern_as_str(chart.bazi.strength_breakdown.special_pattern) == t
            });
            Ok(if matched {
                EvalOutcome::ok(format!(
                    "bazi:special_pattern:{}",
                    target.expect("checked some")
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::LiuyaoLineDiagnostic { target, diagnostic } => {
            let Some(ly) = chart.liuyao.as_ref() else {
                return Ok(EvalOutcome::unmatched());
            };
            let d_line = ly.dung_than_analysis.primary_dung_than_line;
            let hit = ly.lines.iter().filter(|l| match target.as_str() {
                "THE" => l.is_the,
                "UNG" => l.is_ung,
                "DUNG_THAN" => d_line == Some(l.line_number),
                "MOVING" => l.is_moving,
                _ => true,
            }).any(|l| match diagnostic.as_str() {
                "TUAN_KHONG_CHAN" => l.tuan_khong_kind == LiuyaoTuanKhongKind::ChanKhong,
                "TUAN_KHONG_GIA" => l.tuan_khong_kind == LiuyaoTuanKhongKind::GiaKhong,
                "NGUYET_PHA_BROKEN" => l.nguyet_pha_status == LiuyaoNguyetPhaStatus::NguyetPhaBroken,
                "NGUYET_PHA_RESCUED" => {
                    l.nguyet_pha_status == LiuyaoNguyetPhaStatus::NguyetPhaRescued
                }
                "AM_DONG" => l.is_am_dong,
                "NHAT_PHA" => l.is_nhat_pha,
                "DONG_TAN" => l.is_dong_tan,
                other => tag_by_diag(other)
                    .is_some_and(|tag| l.transformation_tags.iter().any(|t| t == tag)),
            });
            Ok(if hit {
                EvalOutcome::ok(format!("liuyao:diag:{target}:{diagnostic}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::LiuyaoDungThanStatus {
            source,
            is_luong_hien,
            phuc_status,
        } => {
            let Some(ly) = chart.liuyao.as_ref() else {
                return Ok(EvalOutcome::unmatched());
            };
            let src = opt_non_empty(source.as_deref());
            let phuc_st = opt_non_empty(phuc_status.as_deref());
            let dt = &ly.dung_than_analysis;
            let dt_source_str = match dt.dung_than_source {
                LiuyaoDungThanSource::HexagramLine => "HEXAGRAM_LINE",
                LiuyaoDungThanSource::PhucThan => "PHUC_THAN",
                LiuyaoDungThanSource::NhatNguyet => "NHAT_NGUYET",
            };
            if let Some(expected_src) = src {
                if dt_source_str != expected_src {
                    return Ok(EvalOutcome::unmatched());
                }
            }
            if let Some(expected_lh) = is_luong_hien {
                if dt.is_luong_hien != *expected_lh {
                    return Ok(EvalOutcome::unmatched());
                }
            }
            if let Some(expected_phuc) = phuc_st {
                let target_vi = dt.effective_target_vi.as_str();
                let hit = ly.phuc_than.iter().any(|p| {
                    let match_rel = dt.dung_than_source != LiuyaoDungThanSource::PhucThan
                        || p.missing_relative_vi == target_vi;
                    let p_st = match p.status {
                        LiuyaoPhucThanStatus::HuuDung => "HUU_DUNG",
                        LiuyaoPhucThanStatus::VoDung => "VO_DUNG",
                    };
                    match_rel && p_st == expected_phuc
                });
                if !hit {
                    return Ok(EvalOutcome::unmatched());
                }
            }
            let suffix = match phuc_st {
                Some(p) => format!(":{p}"),
                None => String::new(),
            };
            Ok(EvalOutcome::ok(format!(
                "liuyao:dung_than:{dt_source_str}:{}{suffix}",
                dt.effective_target_vi.as_str()
            )))
        }
        ConditionAST::LiuyaoHexagramFlag { flag } => {
            let matched = chart
                .liuyao
                .as_ref()
                .is_some_and(|ly| ly.hexagram_diagnostics.summary_tags.iter().any(|t| t == flag));
            Ok(if matched {
                EvalOutcome::ok(format!("liuyao:hex_flag:{flag}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::DerivedNode { node_id } => {
            if let Some(parent) = derived_map.get(node_id) {
                Ok(EvalOutcome::ok_with_parent(
                    format!("derived:{node_id}"),
                    parent.proof_depth,
                    vec![node_id.clone()],
                ))
            } else {
                Ok(EvalOutcome::unmatched())
            }
        }
        ConditionAST::And { args } => {
            if args.is_empty() {
                return Ok(EvalOutcome {
                    matched: true,
                    cost: 0,
                    parents: Vec::new(),
                    facts: Vec::new(),
                });
            }
            let mut max_cost = 0;
            let mut all_parents = Vec::new();
            let mut all_facts = Vec::new();
            for arg in args {
                let sub =
                    evaluate_condition(east_ctx, arg, chart, rule_silo, derived_map, bac_phai_cache)?;
                if !sub.matched {
                    return Ok(EvalOutcome::unmatched());
                }
                if sub.cost > max_cost {
                    max_cost = sub.cost;
                }
                all_parents.extend(sub.parents);
                all_facts.extend(sub.facts);
            }
            Ok(EvalOutcome {
                matched: true,
                cost: max_cost,
                parents: sorted_unique(all_parents),
                facts: sorted_unique(all_facts),
            })
        }
        ConditionAST::Or { args } => {
            let mut matched_subs = Vec::new();
            for arg in args {
                let sub =
                    evaluate_condition(east_ctx, arg, chart, rule_silo, derived_map, bac_phai_cache)?;
                if sub.matched {
                    matched_subs.push(sub);
                }
            }
            if matched_subs.is_empty() {
                return Ok(EvalOutcome::unmatched());
            }
            let min_cost = matched_subs
                .iter()
                .map(|s| s.cost)
                .min()
                .expect("non-empty");
            let mut best_parents = Vec::new();
            let mut best_facts = Vec::new();
            for sub in matched_subs {
                if sub.cost == min_cost {
                    best_parents.extend(sub.parents);
                    best_facts.extend(sub.facts);
                }
            }
            Ok(EvalOutcome {
                matched: true,
                cost: min_cost,
                parents: sorted_unique(best_parents),
                facts: sorted_unique(best_facts),
            })
        }
        ConditionAST::Not { arg } => {
            let sub =
                evaluate_condition(east_ctx, arg, chart, rule_silo, derived_map, bac_phai_cache)?;
            Ok(if sub.matched {
                EvalOutcome::unmatched()
            } else {
                EvalOutcome::ok(format!("not:{}", arg.op_name()))
            })
        }
        _ => evaluate_ziwei_condition(east_ctx, cond, chart, rule_silo, bac_phai_cache),
    }
}

fn evaluate_ziwei_condition(
    east_ctx: &EastContext,
    cond: &ConditionAST,
    chart: &ChartIR,
    rule_silo: RuleSilo,
    bac_phai_cache: &mut Option<ZiweiChartIR>,
) -> Result<EvalOutcome, String> {
    let (silo_id, ziwei) =
        ensure_ziwei_chart(east_ctx, chart, rule_silo, cond.explicit_silo(), bac_phai_cache)?;
    let silo_s = ziwei_silo_str(silo_id);

    match cond {
        ConditionAST::PalaceFliesSihuaTo {
            from_palace,
            to_palace,
            transform,
            mode,
            ..
        } => {
            let Some(src) = east_ctx.find_ziwei_palace(ziwei, from_palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let Some(dst) = east_ctx.find_ziwei_palace(ziwei, to_palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let placements = east_ctx.resolve_sihua_placements(
                ziwei,
                src.stem_index as i64,
                Default::default(),
                Default::default(),
            );
            let Some(hit) = placements
                .into_iter()
                .find(|p| sihua_str(p.transform) == transform)
            else {
                return Ok(EvalOutcome::unmatched());
            };
            let eff_mode = mode.unwrap_or(FlySihuaMode::NhapCung);
            let is_nhap = hit.branch_index == dst.branch_index;
            let is_xung = (hit.branch_index + 6) % 12 == dst.branch_index;
            let matched = match eff_mode {
                FlySihuaMode::NhapCung => is_nhap,
                FlySihuaMode::XungChieu => is_xung,
                FlySihuaMode::Any => is_nhap || is_xung,
            };
            Ok(if matched {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:palace_flies_sihua_to:{from_palace}:{to_palace}:{transform}:{}",
                    eff_mode.as_str()
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::PalaceHasTuHoa {
            palace,
            direction,
            transform,
            ..
        } => {
            let Some(pal) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let th = east_ctx.detect_palace_tu_hoa(
                ziwei,
                pal.branch_index as i64,
                Default::default(),
                Default::default(),
            );
            let dir = direction.unwrap_or(TuHoaDirectionFilter::Any);
            let tr = opt_non_empty(transform.as_deref());
            let hit_self = || {
                th.self_transforms
                    .iter()
                    .any(|e| tr.is_none_or(|t| sihua_str(e.transform) == t))
            };
            let hit_cent = || {
                th.centripetal_transforms
                    .iter()
                    .any(|e| tr.is_none_or(|t| sihua_str(e.transform) == t))
            };
            let matched = match dir {
                TuHoaDirectionFilter::LyTam => hit_self(),
                TuHoaDirectionFilter::HuongTam => hit_cent(),
                TuHoaDirectionFilter::SongTuHoa => {
                    th.has_song_tu_hoa && (tr.is_none() || hit_self() || hit_cent())
                }
                TuHoaDirectionFilter::Any => hit_self() || hit_cent(),
            };
            Ok(if matched {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:palace_has_tu_hoa:{palace}:{}:{}",
                    dir.as_str(),
                    tr.unwrap_or("*")
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::LaiNhanCungIn {
            palaces,
            palace_group,
            ..
        } => {
            let ln = east_ctx.resolve_lai_nhan_cung(
                ziwei,
                chart.temporal.pillars.lunar_year_pillar.stem_index as i64,
                Default::default(),
                Default::default(),
            );
            let pal = &ziwei.palaces[ln.primary_branch_index];
            let group = east_ctx.get_palace_group(&pal.palace_name);
            if let Some(expected_group) = palace_group {
                if group != *expected_group {
                    return Ok(EvalOutcome::unmatched());
                }
            }
            if let Some(pals) = palaces {
                let actual_norm = east_ctx.normalize_palace_key(&pal.palace_name);
                let any_hit = pals.iter().any(|q| {
                    let qn = east_ctx.normalize_palace_key(q);
                    if qn == "Thân" {
                        pal.is_than
                    } else {
                        qn == actual_norm
                    }
                });
                if !any_hit {
                    return Ok(EvalOutcome::unmatched());
                }
            }
            Ok(EvalOutcome::ok(format!(
                "ziwei:{silo_s}:lai_nhan_cung_in:{}:{}",
                pal.palace_name,
                palace_group_str(group)
            )))
        }
        ConditionAST::StarInPalace { star, palace, .. } => {
            let p = east_ctx.find_ziwei_palace(ziwei, palace);
            Ok(if p.is_some_and(|pal| palace_has_star_or_transform(pal, star)) {
                EvalOutcome::ok(format!("ziwei:{silo_s}:star_in_palace:{palace}:{star}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::StarInTamPhuong { star, palace, .. } => {
            let Some(base) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let b = base.branch_index as i64;
            let hit = [b, (b + 4) % 12, (b + 8) % 12, (b + 6) % 12]
                .into_iter()
                .any(|br| {
                    find_palace_by_branch(ziwei, br)
                        .is_some_and(|pal| palace_has_star_or_transform(pal, star))
                });
            Ok(if hit {
                EvalOutcome::ok(format!("ziwei:{silo_s}:star_in_tam_phuong:{palace}:{star}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::StarBrightnessIn {
            star,
            palace,
            levels,
            ..
        } => {
            let pal = opt_non_empty(palace.as_deref());
            let mut search_palaces: Vec<&ZiweiPalaceIR> = Vec::new();
            if let Some(p_name) = pal {
                if let Some(p) = east_ctx.find_ziwei_palace(ziwei, p_name) {
                    search_palaces.push(p);
                }
            } else {
                search_palaces.extend(ziwei.palaces.iter());
            }
            for p in search_palaces {
                for s in p.major_stars.iter().chain(p.minor_stars.iter()) {
                    if s.name == *star || s.sihua_transform.map(sihua_str) == Some(star.as_str()) {
                        if let Some(br) = &s.brightness {
                            if levels.iter().any(|l| l == br) {
                                return Ok(EvalOutcome::ok(format!(
                                    "ziwei:{silo_s}:star_brightness_in:{}:{star}:{br}",
                                    pal.unwrap_or("*")
                                )));
                            }
                        }
                    }
                }
            }
            Ok(EvalOutcome::unmatched())
        }
        ConditionAST::SihuaInPalace {
            transform, palace, ..
        } => {
            let p = east_ctx.find_ziwei_palace(ziwei, palace);
            Ok(
                if p.is_some_and(|pal| palace_has_star_or_transform(pal, transform)) {
                    EvalOutcome::ok(format!("ziwei:{silo_s}:sihua_in_palace:{palace}:{transform}"))
                } else {
                    EvalOutcome::unmatched()
                },
            )
        }
        ConditionAST::PalaceHasFlag { palace, flag, .. } => {
            let p = east_ctx.find_ziwei_palace(ziwei, palace);
            let hit = p.is_some_and(|pal| match flag {
                PalaceFlag::TuanTrung => pal.tuan_trung,
                PalaceFlag::TrietLo => pal.triet_lo,
            });
            Ok(if hit {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:palace_has_flag:{palace}:{}",
                    flag.as_str()
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::PalaceBranchIn {
            palace, branches, ..
        } => {
            let Some(p) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            Ok(if branches.contains(&p.branch_index) {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:palace_branch_in:{palace}:{}",
                    p.branch_index
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::StarInRelativePalace {
            star,
            palace,
            relation,
            ..
        } => {
            let Some(base) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let b = base.branch_index as i64;
            let offset = match relation.as_str() {
                "opposite" => b + 6,
                "prev" => b + 11,
                "next" => b + 1,
                "nhi_hop" => 13 - b,
                other => {
                    return Err(format!("Unsupported star_in_relative_palace relation: {other}"));
                }
            };
            let target = find_palace_by_branch(ziwei, offset % 12);
            Ok(if target.is_some_and(|t| palace_has_star_or_transform(t, star)) {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:star_in_relative_palace:{palace}:{relation}:{star}"
                ))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::PalaceMajorCount {
            palace,
            min,
            max,
            exact,
            ..
        } => {
            let Some(p) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let count = p.major_stars.len();
            if exact.is_some_and(|e| count != e)
                || min.is_some_and(|m| count < m)
                || max.is_some_and(|m| count > m)
            {
                return Ok(EvalOutcome::unmatched());
            }
            Ok(EvalOutcome::ok(format!(
                "ziwei:{silo_s}:palace_major_count:{palace}:{count}"
            )))
        }
        ConditionAST::PalaceStarCountIn {
            palace,
            stars,
            min,
            max,
            ..
        } => {
            let Some(p) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let uniq: HashSet<&str> = stars.iter().map(|s| s.as_str()).collect();
            let count = uniq
                .into_iter()
                .filter(|s| palace_has_star_or_transform(p, s))
                .count();
            if count < *min || max.is_some_and(|m| count > m) {
                return Ok(EvalOutcome::unmatched());
            }
            Ok(EvalOutcome::ok(format!(
                "ziwei:{silo_s}:palace_star_count_in:{palace}:{count}"
            )))
        }
        ConditionAST::StarCoLocated { stars, palace, .. } => {
            let uniq = sorted_unique(stars.iter().cloned());
            if uniq.is_empty() {
                return Ok(EvalOutcome::unmatched());
            }
            let joined = uniq.join("+");
            if let Some(p_name) = opt_non_empty(palace.as_deref()) {
                let p = east_ctx.find_ziwei_palace(ziwei, p_name);
                return Ok(if p.is_some_and(|pal| {
                    uniq.iter().all(|s| palace_has_star_or_transform(pal, s))
                }) {
                    EvalOutcome::ok(format!("ziwei:{silo_s}:star_co_located:{p_name}:{joined}"))
                } else {
                    EvalOutcome::unmatched()
                });
            }
            let mut sorted_palaces: Vec<&ZiweiPalaceIR> = ziwei.palaces.iter().collect();
            sorted_palaces.sort_by_key(|p| p.branch_index);
            let hit = sorted_palaces
                .into_iter()
                .find(|p| uniq.iter().all(|s| palace_has_star_or_transform(p, s)));
            Ok(match hit {
                Some(p) => EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:star_co_located:palace_{}:{joined}",
                    p.branch_index
                )),
                None => EvalOutcome::unmatched(),
            })
        }
        ConditionAST::VoChinhDieu { palace, value, .. } => {
            let p = east_ctx.find_ziwei_palace(ziwei, palace);
            Ok(if p.is_some_and(|pal| pal.vo_chinh_dieu == *value) {
                EvalOutcome::ok(format!("ziwei:{silo_s}:vo_chinh_dieu:{palace}:{value}"))
            } else {
                EvalOutcome::unmatched()
            })
        }
        ConditionAST::TamKhongInTamPhuong {
            palace, min_count, ..
        } => {
            let Some(base) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return Ok(EvalOutcome::unmatched());
            };
            let b = base.branch_index as i64;
            let mut found = HashSet::new();
            for br in [b, (b + 4) % 12, (b + 8) % 12, (b + 6) % 12] {
                if let Some(pal) = find_palace_by_branch(ziwei, br) {
                    for tok in &pal.tam_khong_types {
                        found.insert(tok.as_str());
                    }
                }
            }
            Ok(if found.len() < *min_count {
                EvalOutcome::unmatched()
            } else {
                EvalOutcome::ok(format!(
                    "ziwei:{silo_s}:tam_khong_in_tam_phuong:{palace}:{}",
                    found.len()
                ))
            })
        }
        ConditionAST::ThaiTueTuLinh { scope, .. } => {
            let tt = &ziwei.thai_tue_tam_hop_tu_linh;
            let has_tu_linh = match scope {
                ThaiTueTuLinhScope::TamHop => tt.has_full_tu_linh_in_menh_tam_hop,
                ThaiTueTuLinhScope::TamPhuong => tt.has_full_tu_linh_in_menh_tam_phuong,
            };
            Ok(if tt.menh_in_thai_tue_tam_hop && has_tu_linh {
                EvalOutcome::ok(format!("ziwei:{silo_s}:thai_tue_tu_linh:{}", scope.as_str()))
            } else {
                EvalOutcome::unmatched()
            })
        }
        _ => unreachable!("handled in outer match"),
    }
}

fn passes_context_filter(rule: &RuleIR, filter: Option<&IsomorphicContextFilter>) -> bool {
    let Some(f) = filter else {
        return true;
    };
    if let Some(fc) = &f.career_category {
        if let Some(rc) = &rule.career_category {
            if rc != fc {
                return false;
            }
        }
        if let Some(rcs) = &rule.career_categories {
            if !rcs.is_empty() && !rcs.iter().any(|x| x == fc) {
                return false;
            }
        }
    }
    if let Some(fs) = &f.setting {
        if let Some(rs) = &rule.setting {
            if rs != fs {
                return false;
            }
        }
        if let Some(rss) = &rule.settings {
            if !rss.is_empty() && !rss.iter().any(|x| x == fs) {
                return false;
            }
        }
    }
    true
}

fn detect_paraconsistent_conflicts(
    nodes: &[ProvenanceNode],
    msgs: &DagMessagesSpec,
) -> Vec<ParaconsistentConflict> {
    let domains = sorted_unique(nodes.iter().map(|n| n.domain.clone()));
    let mut conflicts = Vec::new();

    for domain in domains {
        let dom_nodes: Vec<&ProvenanceNode> =
            nodes.iter().filter(|n| n.domain == domain).collect();
        let mut cross_pos = HashSet::new();
        let mut cross_neg = HashSet::new();
        let mut has_nam_phai_toan_thu_pair = false;

        for &u in &dom_nodes {
            if u.polarity != RulePolarity::Cat {
                continue;
            }
            for &v in &dom_nodes {
                if v.polarity != RulePolarity::Hung || v.silo == u.silo {
                    continue;
                }
                cross_pos.insert(u.node_id.clone());
                cross_neg.insert(v.node_id.clone());
                if (u.silo == RuleSilo::NamPhai && v.silo == RuleSilo::ToanThu)
                    || (u.silo == RuleSilo::ToanThu && v.silo == RuleSilo::NamPhai)
                {
                    has_nam_phai_toan_thu_pair = true;
                }
            }
        }

        if !cross_pos.is_empty() && !cross_neg.is_empty() {
            let mut pos_ids: Vec<String> = cross_pos.into_iter().collect();
            let mut neg_ids: Vec<String> = cross_neg.into_iter().collect();
            pos_ids.sort_by(|a, b| compare_code_point(a, b));
            neg_ids.sort_by(|a, b| compare_code_point(a, b));
            let tpl = if has_nam_phai_toan_thu_pair {
                msgs.cross_nam_phai_toan_thu
                    .as_deref()
                    .unwrap_or("Nam Phái ↔ Toàn Thư ({0})")
            } else {
                msgs.cross_generic
                    .as_deref()
                    .unwrap_or("Đối lập liên hệ thống ({0})")
            };
            conflicts.push(ParaconsistentConflict {
                conflict_id: format!("conflict:{domain}:CROSS_SILO"),
                domain: domain.clone(),
                kind: ConflictKind::CrossSilo,
                positive_node_ids: pos_ids,
                negative_node_ids: neg_ids,
                resolution_hint_vi: format_positional_template(tpl, &[&domain]),
            });
        }

        let silos = sorted_unique(dom_nodes.iter().map(|n| n.silo.as_str().to_string()));
        for silo_s in silos {
            let mut pos_ids: Vec<String> = dom_nodes
                .iter()
                .filter(|n| n.silo.as_str() == silo_s && n.polarity == RulePolarity::Cat)
                .map(|n| n.node_id.clone())
                .collect();
            let mut neg_ids: Vec<String> = dom_nodes
                .iter()
                .filter(|n| n.silo.as_str() == silo_s && n.polarity == RulePolarity::Hung)
                .map(|n| n.node_id.clone())
                .collect();
            if !pos_ids.is_empty() && !neg_ids.is_empty() {
                pos_ids.sort_by(|a, b| compare_code_point(a, b));
                neg_ids.sort_by(|a, b| compare_code_point(a, b));
                let tpl = msgs
                    .intra_silo
                    .as_deref()
                    .unwrap_or("Lưỡng thuyết nội phái ({0} · {1})");
                conflicts.push(ParaconsistentConflict {
                    conflict_id: format!("conflict:{domain}:INTRA_SILO_PARACONSISTENT:{silo_s}"),
                    domain: domain.clone(),
                    kind: ConflictKind::IntraSiloParaconsistent,
                    positive_node_ids: pos_ids,
                    negative_node_ids: neg_ids,
                    resolution_hint_vi: format_positional_template(tpl, &[&silo_s, &domain]),
                });
            }
        }
    }

    conflicts.sort_by(|a, b| compare_code_point(&a.conflict_id, &b.conflict_id));
    conflicts
}

pub fn evaluate_rules_dag(
    east_ctx: &EastContext,
    dag_messages: &DagMessagesSpec,
    chart: &ChartIR,
    rules: &[RuleIR],
    context_filter: Option<&IsomorphicContextFilter>,
) -> Result<SolverReportIR, String> {
    let mut by_id: HashMap<&str, &RuleIR> = HashMap::new();
    for r in rules {
        if !passes_context_filter(r, context_filter) {
            continue;
        }
        if r.stratum < 1 {
            return Err(format!(
                "Invalid rule stratum for '{}': {} (must be integer >= 1)",
                r.id, r.stratum
            ));
        }
        by_id.entry(r.id.as_str()).or_insert(r);
    }

    let mut canonical_rules: Vec<&RuleIR> = by_id.into_values().collect();
    canonical_rules.sort_by(|a, b| {
        if a.stratum != b.stratum {
            a.stratum.cmp(&b.stratum)
        } else {
            compare_code_point(&a.id, &b.id)
        }
    });

    let mut strata_evaluated: Vec<i64> = Vec::new();
    for r in &canonical_rules {
        if strata_evaluated.last().copied() != Some(r.stratum) {
            strata_evaluated.push(r.stratum);
        }
    }

    let mut derived_map: HashMap<String, ProvenanceNode> = HashMap::new();
    let mut bac_phai_cache: Option<ZiweiChartIR> = None;

    for &stratum in &strata_evaluated {
        let stratum_rules: Vec<&RuleIR> = canonical_rules
            .iter()
            .copied()
            .filter(|r| r.stratum == stratum)
            .collect();
        let mut changed = true;
        while changed {
            changed = false;
            for rule in &stratum_rules {
                let outcome = evaluate_condition(
                    east_ctx,
                    &rule.when,
                    chart,
                    rule.silo,
                    &derived_map,
                    &mut bac_phai_cache,
                )?;
                if !outcome.matched {
                    continue;
                }
                let candidate_depth = 1 + outcome.cost;
                if let Some(existing) = derived_map.get_mut(&rule.id) {
                    let shorter = candidate_depth < existing.proof_depth;
                    let equal_diff = candidate_depth == existing.proof_depth
                        && (existing.parent_node_ids != outcome.parents
                            || existing.matched_facts != outcome.facts);
                    if shorter || equal_diff {
                        let merged_parents = if shorter {
                            outcome.parents
                        } else {
                            sorted_unique(
                                existing
                                    .parent_node_ids
                                    .iter()
                                    .cloned()
                                    .chain(outcome.parents),
                            )
                        };
                        let merged_facts = if shorter {
                            outcome.facts
                        } else {
                            sorted_unique(
                                existing
                                    .matched_facts
                                    .iter()
                                    .cloned()
                                    .chain(outcome.facts),
                            )
                        };
                        if shorter
                            || existing.parent_node_ids != merged_parents
                            || existing.matched_facts != merged_facts
                        {
                            existing.proof_depth = candidate_depth;
                            existing.parent_node_ids = merged_parents;
                            existing.matched_facts = merged_facts;
                            changed = true;
                        }
                    }
                } else {
                    derived_map.insert(
                        rule.id.clone(),
                        ProvenanceNode {
                            node_id: rule.id.clone(),
                            silo: rule.silo,
                            stratum: rule.stratum,
                            proof_depth: candidate_depth,
                            domain: rule.domain.clone(),
                            polarity: rule.polarity,
                            claim_vi: rule.claim_vi.clone(),
                            actionable_advice_vi: rule.actionable_advice_vi.clone(),
                            classical_source: rule.classical_source.clone(),
                            parent_node_ids: outcome.parents,
                            matched_facts: outcome.facts,
                        },
                    );
                    changed = true;
                }
            }
        }
    }

    let mut nodes: Vec<ProvenanceNode> = derived_map.into_values().collect();
    nodes.sort_by(|a, b| {
        if a.stratum != b.stratum {
            a.stratum.cmp(&b.stratum)
        } else {
            compare_code_point(&a.node_id, &b.node_id)
        }
    });

    let normalized_context_filter = context_filter.map(|f| ContextFilterEcho {
        career_category: f.career_category.clone(),
        setting: f.setting.clone(),
    });
    let conflicts = detect_paraconsistent_conflicts(&nodes, dag_messages);

    Ok(SolverReportIR {
        schema_version: "1.0.0".to_string(),
        total_rules_evaluated: canonical_rules.len(),
        strata_evaluated,
        context_filter: normalized_context_filter,
        nodes,
        conflicts,
    })
}
