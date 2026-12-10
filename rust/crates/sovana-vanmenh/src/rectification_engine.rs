//! Pure-Rust 1:1 port of `vanmenh/api/_lib/rectification.ts`.
//!
//! Includes:
//! - Safe temporal normalization & Late-Tý lunar day advance & target-Shichen adjustment
//! - 12-candidate ChartIR compiler
//! - Dynamic Shannon information-gain question selector with Top-2 Disambiguation
//! - Evidence trace builder
//! - Ziwei + BaZi life-event anchor Bayesian updates
//! - Blind A/B Head-to-Head challenge builder & choice applier
//! - Full server rectification payload builder (including contradiction/honest-lock guards)

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sovana_east::EastContext;
use sovana_east::types::{BaziStrengthClass, ChartIR, Gender, SihuaTransform};
use sovana_geo_time::{
    BRANCHES_VI, CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery,
    NormalizeBirthInput, NormalizedBirthTemporal, civil_from_epoch_day, epoch_day_from_civil,
    floor_mod, js_round,
};
use sovana_solver::rectify::{
    answer_question, create_initial_rectification_state, create_rectification_session_from_charts,
    normalize_micro_probs_u128, select_next_question,
};
use sovana_solver::types::{
    BirthTimeCertaintyMode, BirthTimeWindow, CreateRectificationSessionOptions,
    LikelihoodMatrixInput, QuestionSelectionResult, RectificationCategory, RectificationQuestion,
    RectificationSession, RectificationState, RectificationStatus,
};
use std::collections::{HashMap, HashSet};

const MICRO_SCALE: f64 = 1_000_000.0;
const SHICHEN_TIME_RANGES: [&str; 12] = [
    "23:00 – 01:00",
    "01:00 – 03:00",
    "03:00 – 05:00",
    "05:00 – 07:00",
    "07:00 – 09:00",
    "09:00 – 11:00",
    "11:00 – 13:00",
    "13:00 – 15:00",
    "15:00 – 17:00",
    "17:00 – 19:00",
    "19:00 – 21:00",
    "21:00 – 23:00",
];

const STEM_ELEMENTS_VI: [&str; 10] = [
    "Mộc", "Mộc", "Hỏa", "Hỏa", "Thổ", "Thổ", "Kim", "Kim", "Thủy", "Thủy",
];
const BRANCH_ELEMENTS_VI: [&str; 12] = [
    "Thủy", "Thổ", "Mộc", "Mộc", "Thổ", "Hỏa", "Hỏa", "Thổ", "Kim", "Kim", "Thổ", "Thủy",
];

fn axis_label(axis: &str) -> Option<&'static str> {
    match axis {
        "PERSONALITY_SHADOW" => Some("Tính cách & Điểm yếu cốt lõi"),
        "KINSHIP_ORIGIN" => Some("Gia cảnh & Lục thân"),
        "SOMATIC_APPEARANCE" => Some("Hình tướng & Thể chất"),
        "RETRODICTIVE_EVENTS" => Some("Tiền nghiệm biến cố"),
        _ => None,
    }
}

fn category_label(cat: RectificationCategory) -> &'static str {
    match cat {
        RectificationCategory::RetrodictiveTimeline => "Tiền nghiệm biến cố",
        RectificationCategory::SomaticMedical => "Hình tướng & Thể chất",
        RectificationCategory::KinshipTopology => "Gia cảnh & Lục thân",
    }
}

fn is_sat_tinh(name: &str) -> bool {
    matches!(
        name,
        "Kình Dương" | "Đà La" | "Hỏa Tinh" | "Linh Tinh" | "Địa Không" | "Địa Kiếp"
    )
}

fn life_event_palaces(cat: &str) -> &'static [&'static str] {
    match cat {
        "RELOCATION" => &["Thiên Di", "Điền Trạch"],
        "CAREER_EXAM" => &["Quan Lộc", "Mệnh"],
        "FINANCE_LOSS" => &["Tài Bạch", "Điền Trạch"],
        "RELATIONSHIP" => &["Phu Thê", "Mệnh"],
        "HEALTH_ACCIDENT" => &["Tật Ách", "Mệnh"],
        _ => &["Mệnh"],
    }
}

fn life_event_label_vi(cat: &str) -> &'static str {
    match cat {
        "RELOCATION" => "Chuyển nhà / Di cư / Đi xa",
        "CAREER_EXAM" => "Biến động sự nghiệp / Thi cử",
        "FINANCE_LOSS" => "Hao tài / Biến cố tài chính",
        "RELATIONSHIP" => "Hôn nhân / Tình cảm lớn",
        "HEALTH_ACCIDENT" => "Sức khỏe / Phẫu thuật / Tai nạn",
        _ => "Biến cố cuộc đời",
    }
}

fn is_luc_hop_pair(a: usize, b: usize) -> bool {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    matches!((lo, hi), (0, 1) | (2, 11) | (3, 10) | (4, 9) | (5, 8) | (6, 7))
}

fn is_luc_hai_pair(a: usize, b: usize) -> bool {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    matches!((lo, hi), (0, 7) | (1, 6) | (2, 5) | (3, 4) | (8, 11) | (9, 10))
}

fn is_tuong_hinh_pair(a: usize, b: usize) -> bool {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    matches!(
        (lo, hi),
        (0, 3)
            | (2, 5)
            | (5, 8)
            | (2, 8)
            | (1, 10)
            | (7, 10)
            | (1, 7)
            | (4, 4)
            | (6, 6)
            | (9, 9)
            | (11, 11)
    )
}

fn default_calendar_mode() -> CalendarMode {
    CalendarMode::VnHistorical
}
fn default_leap_month_policy() -> LeapMonthPolicy {
    LeapMonthPolicy::Keep
}
fn default_late_zi_policy() -> LateZiPolicy {
    LateZiPolicy::NextDay
}
fn default_time_mode() -> String {
    "civil".to_string()
}
fn default_birth_location() -> String {
    "Hà Nội".to_string()
}
fn default_target_year() -> i32 {
    2026
}
fn default_gender() -> Gender {
    Gender::Male
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectBirthInput {
    #[serde(default = "default_gender")]
    pub gender: Gender,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    #[serde(default)]
    pub hour: u32,
    #[serde(default)]
    pub minute: u32,
    #[serde(default = "default_calendar_mode")]
    pub calendar_mode: CalendarMode,
    #[serde(default = "default_leap_month_policy")]
    pub leap_month_policy: LeapMonthPolicy,
    #[serde(default = "default_late_zi_policy")]
    pub late_zi_policy: LateZiPolicy,
    #[serde(default = "default_time_mode")]
    pub time_mode: String,
    #[serde(default = "default_birth_location")]
    pub birth_location: String,
    #[serde(default)]
    pub current_location: String,
    #[serde(default = "default_target_year")]
    pub target_year: i32,
    #[serde(default)]
    pub hour_certainty_mode: Option<BirthTimeCertaintyMode>,
    #[serde(default)]
    pub birth_time_window: Option<BirthTimeWindow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedRectificationAnswer {
    pub question_id: String,
    pub option_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedRectificationLifeEvent {
    pub year: i32,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRectificationEvidenceTrace {
    pub question_id: String,
    pub answer_label_vi: String,
    pub favored_branches: Vec<String>,
    pub disfavored_branches: Vec<String>,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRectificationQuestionOption {
    pub id: String,
    pub label_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRectificationQuestionView {
    pub id: String,
    pub category: RectificationCategory,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis: Option<String>,
    pub category_label_vi: String,
    pub prompt_vi: String,
    pub options: Vec<ServerRectificationQuestionOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCandidatePosterior {
    pub branch_index: usize,
    pub branch_vi: String,
    pub time_range_label: String,
    pub prob_pct: f64,
    pub prob_micro: i64,
    pub is_top: bool,
    pub is_birth_input: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadToHeadOptionView {
    pub label: String,
    pub strengths_vi: Vec<String>,
    pub shadow_weaknesses_vi: Vec<String>,
    pub life_context_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHeadToHeadChallenge {
    pub id: String,
    pub option_a: HeadToHeadOptionView,
    pub option_b: HeadToHeadOptionView,
    pub prompt_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCandidateChartSummary {
    pub branch_index: usize,
    pub branch_vi: String,
    pub time_range_label: String,
    pub prob_pct: f64,
    pub cuc_name_vi: String,
    pub menh_majors_vi: String,
    pub than_palace_name_vi: String,
    pub quan_loc_majors_vi: String,
    pub tai_bach_majors_vi: String,
    pub phu_the_majors_vi: String,
    pub hour_pillar_vi: String,
    pub hour_ten_god_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisambiguatedQuestionSelection {
    pub question: RectificationQuestion,
    pub question_id: String,
    pub current_entropy_millibits: i64,
    pub expected_posterior_entropy_millibits: i64,
    pub expected_info_gain_millibits: i64,
    pub is_top2_disambiguation: bool,
    pub top2_split_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnsweredHistoryItem {
    pub question_id: String,
    pub prompt_vi: String,
    pub answer_id: String,
    pub answer_label_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRectificationApiPayload {
    pub status: String,
    pub hour_certainty_mode: BirthTimeCertaintyMode,
    pub entropy_bits: f64,
    pub initial_entropy_bits: f64,
    pub asked_count: usize,
    pub max_questions: usize,
    pub top_branch_index: usize,
    pub top_branch: usize,
    pub top_probability_pct: f64,
    pub confidence: f64,
    pub top1_to_top2_ratio: f64,
    pub posteriors: Vec<ServerCandidatePosterior>,
    pub posterior_distribution: Vec<ServerCandidatePosterior>,
    pub next_question: Option<ServerRectificationQuestionView>,
    pub answered_history: Vec<AnsweredHistoryItem>,
    pub invariant_summary_vi: Option<String>,
    pub evidence_trace: Vec<ServerRectificationEvidenceTrace>,
    pub is_inconclusive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disambiguation_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_to_head_challenge: Option<ServerHeadToHeadChallenge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_summaries: Option<Vec<ServerCandidateChartSummary>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priors: Option<Vec<ServerCandidatePosterior>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<ServerRectificationQuestionView>>,
}

pub fn branch_from_civil_clock(hour: u32, minute: u32) -> usize {
    let ms = (hour as i64 * 3600 + minute as i64 * 60) * 1000;
    if !(3_600_000..82_800_000).contains(&ms) {
        return 0;
    }
    ((ms - 3_600_000) / 7_200_000 + 1) as usize
}

pub fn clamp_rectification_age(age: f64) -> i64 {
    if !age.is_finite() {
        return 0;
    }
    (age.floor() as i64).clamp(0, 120)
}

fn is_question_eligible_for_age_clamped(q: &RectificationQuestion, user_age: Option<f64>) -> bool {
    let Some(ua) = user_age.filter(|v| v.is_finite()) else {
        return true;
    };
    let age = clamp_rectification_age(ua) as f64;
    if let Some(min_a) = q.min_age {
        if age < min_a {
            return false;
        }
    }
    if let Some(max_a) = q.max_age {
        if age > max_a {
            return false;
        }
    }
    true
}

fn shift_utc_civil_date(year: i32, month: u32, day: u32, delta_days: i64) -> (i32, u32, u32) {
    let ep = epoch_day_from_civil(year, month, day) + delta_days;
    civil_from_epoch_day(ep)
}

fn make_base_normalize_input(input: &RectBirthInput) -> NormalizeBirthInput {
    let loc = input.birth_location.trim();
    let loc_str = if loc.is_empty() { "Hà Nội" } else { loc };
    let dest = input.current_location.trim();
    NormalizeBirthInput {
        year: input.year,
        month: input.month,
        day: input.day,
        hour: input.hour,
        minute: input.minute,
        second: Some(0),
        location: LocationQuery::NameOrCode(loc_str.to_string()),
        calendar_mode: Some(input.calendar_mode),
        leap_month_policy: Some(input.leap_month_policy),
        late_zi_policy: Some(input.late_zi_policy),
        migration_destination: if dest.is_empty() {
            None
        } else {
            Some(LocationQuery::NameOrCode(dest.to_string()))
        },
        iana_time_zone: None,
        time_mode: None,
    }
}

fn apply_late_zi_lunar_day_advance(
    geo: &GeoTimeContext,
    mut temporal: NormalizedBirthTemporal,
    input: &RectBirthInput,
    base_input: &NormalizeBirthInput,
) -> NormalizedBirthTemporal {
    let target_solar_date: Option<(i32, u32, u32)> = if input.time_mode == "true-solar" {
        if input.late_zi_policy == LateZiPolicy::NextDay && temporal.true_solar_time.is_late_zi {
            Some(shift_utc_civil_date(
                temporal.true_solar_time.year,
                temporal.true_solar_time.month,
                temporal.true_solar_time.day,
                1,
            ))
        } else {
            None
        }
    } else if input.late_zi_policy == LateZiPolicy::NextDay && input.hour == 23 {
        Some(shift_utc_civil_date(input.year, input.month, input.day, 1))
    } else if temporal.true_solar_time.day_offset != 0 {
        Some((input.year, input.month, input.day))
    } else {
        None
    };

    let Some((ty, tm, td)) = target_solar_date else {
        return temporal;
    };

    let mut next_in = base_input.clone();
    if !temporal.location.canonical_name.is_empty() {
        next_in.location = LocationQuery::NameOrCode(temporal.location.canonical_name.clone());
    }
    next_in.year = ty;
    next_in.month = tm;
    next_in.day = td;
    next_in.hour = 12;
    next_in.minute = 0;
    next_in.second = Some(0);

    if let Ok(target_day_temporal) = geo.normalize_birth_temporal(&next_in) {
        let year_changed =
            target_day_temporal.lunar_active.lunar_year != temporal.lunar_active.lunar_year;
        temporal.lunar_vn = target_day_temporal.lunar_vn;
        temporal.lunar_cn = target_day_temporal.lunar_cn;
        temporal.lunar_active = target_day_temporal.lunar_active;
        if year_changed {
            temporal.pillars.lunar_year_pillar = target_day_temporal.pillars.lunar_year_pillar;
        }
    }
    temporal
}

pub fn normalize_temporal_safe_server(
    geo: &GeoTimeContext,
    input: &RectBirthInput,
) -> Result<NormalizedBirthTemporal, String> {
    let base_input = make_base_normalize_input(input);
    let raw = match geo.normalize_birth_temporal(&base_input) {
        Ok(t) => t,
        Err(_) => {
            let mut without_mig = base_input.clone();
            without_mig.migration_destination = None;
            match geo.normalize_birth_temporal(&without_mig) {
                Ok(t) => t,
                Err(_) => {
                    let mut hanoi = without_mig;
                    hanoi.location = LocationQuery::NameOrCode("Hà Nội".to_string());
                    geo.normalize_birth_temporal(&hanoi)?
                }
            }
        }
    };
    Ok(apply_late_zi_lunar_day_advance(geo, raw, input, &base_input))
}

pub fn adjust_temporal_to_target_shichen(
    geo: &GeoTimeContext,
    base_input: &NormalizeBirthInput,
    base_temporal: &NormalizedBirthTemporal,
    target_branch: usize,
    civil_date_offset_days: i64,
    force_recompute: bool,
) -> NormalizedBirthTemporal {
    if !force_recompute && base_temporal.true_solar_time.shichen_branch == target_branch {
        return base_temporal.clone();
    }
    let target_solar_minutes: i64 = if target_branch == 0 {
        40
    } else {
        target_branch as i64 * 120
    };
    let corr_minutes = js_round(base_temporal.true_solar_time.total_correction_ms as f64 / 60_000.0);
    let raw_wall_min = target_solar_minutes - corr_minutes;
    let wall_day_delta = raw_wall_min.div_euclid(1440);
    let wall_total_min = floor_mod(raw_wall_min, 1440);
    let next_hour = (wall_total_min / 60) as u32;
    let next_minute = (wall_total_min % 60) as u32;
    let (ty, tm, td) = shift_utc_civil_date(
        base_input.year,
        base_input.month,
        base_input.day,
        civil_date_offset_days + wall_day_delta,
    );

    let mut safe_base = base_input.clone();
    safe_base.year = ty;
    safe_base.month = tm;
    safe_base.day = td;
    if !base_temporal.location.canonical_name.is_empty() {
        safe_base.location = LocationQuery::NameOrCode(base_temporal.location.canonical_name.clone());
    }
    if base_temporal.migration.is_none() {
        safe_base.migration_destination = None;
    }
    safe_base.hour = next_hour;
    safe_base.minute = next_minute;

    if let Ok(t) = geo.normalize_birth_temporal(&safe_base) {
        return t;
    }
    if civil_date_offset_days != 0 {
        let (sy, sm, sd) = shift_utc_civil_date(
            base_input.year,
            base_input.month,
            base_input.day,
            wall_day_delta,
        );
        let mut same_day = safe_base.clone();
        same_day.year = sy;
        same_day.month = sm;
        same_day.day = sd;
        if let Ok(t) = geo.normalize_birth_temporal(&same_day) {
            return t;
        }
    }
    let mut hanoi = safe_base;
    hanoi.migration_destination = None;
    hanoi.location = LocationQuery::NameOrCode("Hà Nội".to_string());
    geo.normalize_birth_temporal(&hanoi)
        .unwrap_or_else(|_| base_temporal.clone())
}

pub fn compile_12_candidate_charts_server(
    geo: &GeoTimeContext,
    east: &EastContext,
    input: &RectBirthInput,
) -> Result<Vec<ChartIR>, String> {
    let mut effective = input.clone();
    if matches!(
        effective.hour_certainty_mode,
        Some(BirthTimeCertaintyMode::Unknown) | Some(BirthTimeCertaintyMode::TimeWindow)
    ) {
        effective.hour = 12;
        effective.minute = 0;
    }
    let base_input = make_base_normalize_input(&effective);
    let base_temporal = normalize_temporal_safe_server(geo, &effective)?;
    let mut charts = Vec::with_capacity(12);
    for branch in 0..12usize {
        let cand_temporal =
            adjust_temporal_to_target_shichen(geo, &base_input, &base_temporal, branch, 0, false);
        let chart = east.compile_chart_ir(
            geo,
            &sovana_east::types::CompileChartInput {
                temporal: &cand_temporal,
                gender: effective.gender,
                target_year: Some(effective.target_year),
                liuyao_lines: None,
                liuyao_focus_relative: None,
                cast_mai_hoa: false,
                include_bac_phai_phi_tinh: true,
            },
        )?;
        charts.push(chart);
    }
    Ok(charts)
}

fn get_option_likelihood_row(
    q: &RectificationQuestion,
    option_id: &str,
    option_idx: usize,
) -> [i64; 12] {
    let default_val = (1_000_000i64) / (q.options.len().max(1) as i64);
    let mut out = [default_val; 12];
    match &q.likelihood_matrix_micro {
        LikelihoodMatrixInput::Rows(rows) => {
            if let Some(row) = rows.get(option_idx) {
                for (b, slot) in out.iter_mut().enumerate() {
                    *slot = row.get(b).copied().unwrap_or(0.0).round() as i64;
                }
            }
        }
        LikelihoodMatrixInput::ByOption(map) => {
            if let Some(val) = map.get(option_id) {
                match val {
                    sovana_solver::types::LikelihoodRow::Array(arr) => {
                        for (b, slot) in out.iter_mut().enumerate() {
                            *slot = arr.get(b).copied().unwrap_or(0.0).round() as i64;
                        }
                    }
                    sovana_solver::types::LikelihoodRow::Map(m) => {
                        for (b, slot) in out.iter_mut().enumerate() {
                            *slot = m.get(&b.to_string()).copied().unwrap_or(0.0).round() as i64;
                        }
                    }
                }
            }
        }
    }
    out
}

fn entropy_bits_from_micro(probs_micro: &[i64]) -> f64 {
    let mut h = 0.0f64;
    for &p in probs_micro {
        if p > 0 {
            let r = p as f64 / MICRO_SCALE;
            h -= r * r.log2();
        }
    }
    if h < 0.0 { 0.0 } else { h }
}

pub fn select_next_question_with_disambiguation(
    state: &RectificationState,
    compiled_bank: &[RectificationQuestion],
) -> Result<Option<DisambiguatedQuestionSelection>, String> {
    if state.status != RectificationStatus::Active || state.answers.len() >= state.max_questions {
        return Ok(None);
    }
    let mut sorted = state.candidates.clone();
    sorted.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let top1 = sorted.first();
    let top2 = sorted.get(1);
    let ratio = match (top1, top2) {
        (Some(t1), Some(t2)) if t2.prob_micro > 0 => t1.prob_micro as f64 / t2.prob_micro as f64,
        _ => 99.9,
    };
    let need_top2_disambiguation =
        !state.answers.is_empty() && top1.is_some() && top2.is_some() && ratio < 2.0;

    if !need_top2_disambiguation {
        let base: Option<QuestionSelectionResult> = select_next_question(state, compiled_bank)?;
        return Ok(base.map(|b| DisambiguatedQuestionSelection {
            question: b.question,
            question_id: b.question_id,
            current_entropy_millibits: b.current_entropy_millibits,
            expected_posterior_entropy_millibits: b.expected_posterior_entropy_millibits,
            expected_info_gain_millibits: b.expected_info_gain_millibits,
            is_top2_disambiguation: false,
            top2_split_score: 0.0,
        }));
    }

    let asked_set: HashSet<&str> = state.asked_question_ids.iter().map(String::as_str).collect();
    let asked_categories: Vec<RectificationCategory> = compiled_bank
        .iter()
        .filter(|q| asked_set.contains(q.id.as_str()))
        .map(|q| q.category)
        .collect();
    let eligible: Vec<&RectificationQuestion> = compiled_bank
        .iter()
        .filter(|q| !asked_set.contains(q.id.as_str()) && is_question_eligible_for_age_clamped(q, state.user_age))
        .collect();
    if eligible.is_empty() {
        return Ok(None);
    }

    let prior_probs: Vec<i64> = state.candidates.iter().map(|c| c.prob_micro).collect();
    let current_h = entropy_bits_from_micro(&prior_probs);
    let current_entropy_millibits = (current_h * 1000.0 + 0.5).floor() as i64;
    let b1 = top1.expect("checked").shichen_branch;
    let b2 = top2.expect("checked").shichen_branch;

    let mut best_q: Option<&RectificationQuestion> = None;
    let mut best_score = -1.0f64;
    let mut best_top2_split = 0.0f64;
    let mut best_expected_post_millibits = current_entropy_millibits;
    let mut best_gain_millibits = 0i64;

    for q in eligible {
        let opt_count = q.options.len();
        let raw_rows: Vec<[i64; 12]> = q
            .options
            .iter()
            .enumerate()
            .map(|(idx, o)| get_option_likelihood_row(q, &o.id, idx))
            .collect();
        let mut norm_rows: Vec<[i64; 12]> = vec![[0i64; 12]; opt_count];
        for b in 0..12 {
            let col: Vec<u128> = raw_rows.iter().map(|r| r[b].max(0) as u128).collect();
            let norm_col = normalize_micro_probs_u128(&col)?;
            for o in 0..opt_count {
                norm_rows[o][b] = norm_col[o];
            }
        }

        let mut expected_post_h = 0.0f64;
        let mut tv_distance = 0.0f64;
        for row in norm_rows.iter().take(opt_count) {
            tv_distance += (row[b1] - row[b2]).abs() as f64 / MICRO_SCALE;
            let mut marginal_pico: u128 = 0;
            let mut unnorm: Vec<u128> = Vec::with_capacity(state.candidates.len());
            for cand in &state.candidates {
                let w = (cand.prob_micro.max(0) as u128) * (row[cand.shichen_branch].max(0) as u128);
                unnorm.push(w);
                marginal_pico += w;
            }
            if marginal_pico > 0 {
                let post_micro = normalize_micro_probs_u128(&unnorm)?;
                expected_post_h +=
                    (marginal_pico as f64 / 1_000_000_000_000.0) * entropy_bits_from_micro(&post_micro);
            }
        }

        let info_gain_bits = (current_h - expected_post_h).max(0.0);
        let top2_split_score = (0.5 * tv_distance).min(1.0);
        // Mild cross-domain diversity bonus so multi-turn rectification probes
        // orthogonal axes (timeline, kinship, somatic) instead of repeating one domain.
        // Only apply when the question carries real discriminative signal so a
        // zero-information question can never outrank an informative one.
        let has_signal = info_gain_bits > 0.02 || top2_split_score >= 0.15;
        let category_diversity_bonus = if has_signal && !asked_categories.contains(&q.category) {
            0.10
        } else {
            0.0
        };
        let score = info_gain_bits
            + category_diversity_bonus
            + if top2_split_score >= 0.3 {
                0.9 * top2_split_score
            } else {
                0.0
            };

        let is_better = match best_q {
            None => true,
            Some(bq) => {
                score > best_score + 1e-9
                    || ((score - best_score).abs() <= 1e-9
                        && top2_split_score > best_top2_split + 1e-9)
                    || ((score - best_score).abs() <= 1e-9
                        && (top2_split_score - best_top2_split).abs() <= 1e-9
                        && q.id < bq.id)
            }
        };

        if is_better {
            best_q = Some(q);
            best_score = score;
            best_top2_split = top2_split_score;
            best_expected_post_millibits = (expected_post_h * 1000.0 + 0.5).floor() as i64;
            best_gain_millibits = (current_entropy_millibits - best_expected_post_millibits).max(0);
        }
    }

    Ok(best_q.map(|bq| DisambiguatedQuestionSelection {
        question: bq.clone(),
        question_id: bq.id.clone(),
        current_entropy_millibits,
        expected_posterior_entropy_millibits: best_expected_post_millibits,
        expected_info_gain_millibits: best_gain_millibits,
        is_top2_disambiguation: best_top2_split >= 0.3,
        top2_split_score: (best_top2_split * 10_000.0).round() / 10_000.0,
    }))
}

pub fn build_rectification_evidence_trace(
    state: &RectificationState,
    compiled_bank: &[RectificationQuestion],
    axis_by_qid: &HashMap<String, String>,
) -> Vec<ServerRectificationEvidenceTrace> {
    let q_map: HashMap<&str, &RectificationQuestion> =
        compiled_bank.iter().map(|q| (q.id.as_str(), q)).collect();
    let mut trace = Vec::new();

    for ans in &state.answers {
        let q = q_map.get(ans.question_id.as_str()).copied();
        let opt_idx = q.and_then(|qq| qq.options.iter().position(|o| o.id == ans.option_id));
        let answer_label_vi = match (q, opt_idx) {
            (Some(qq), Some(idx)) => qq.options[idx].label_vi.clone(),
            _ => ans.option_id.clone(),
        };

        if q.is_none() || opt_idx.is_none() || ans.option_id.ends_with("_NA") {
            trace.push(ServerRectificationEvidenceTrace {
                question_id: ans.question_id.clone(),
                answer_label_vi,
                favored_branches: vec![],
                disfavored_branches: vec![],
                reason_vi:
                    "Lựa chọn trung tính / chưa rõ — giữ nguyên phân phối xác suất giữa 12 khung giờ."
                        .to_string(),
            });
            continue;
        }
        let qq = q.expect("checked");
        let idx = opt_idx.expect("checked");

        let row = get_option_likelihood_row(qq, &ans.option_id, idx);
        let max_lk = row.iter().copied().max().unwrap_or(0);
        let min_lk = row.iter().copied().min().unwrap_or(0);

        if max_lk - min_lk < 10_000 {
            trace.push(ServerRectificationEvidenceTrace {
                question_id: ans.question_id.clone(),
                answer_label_vi,
                favored_branches: vec![],
                disfavored_branches: vec![],
                reason_vi:
                    "Lựa chọn này khớp tương đương giữa các lá số ứng viên nên không làm nghiêng khung giờ."
                        .to_string(),
            });
            continue;
        }

        let favored_threshold = max_lk as f64 - (max_lk - min_lk) as f64 * 0.2;
        let disfavored_threshold = min_lk as f64 + (max_lk - min_lk) as f64 * 0.25;

        let mut favored_branches: Vec<String> = Vec::new();
        let mut disfavored_branches: Vec<String> = Vec::new();
        for (b, &val) in row.iter().enumerate() {
            let label = format!("Giờ {}", BRANCHES_VI[b]);
            if (val as f64) >= favored_threshold {
                favored_branches.push(label);
            } else if (val as f64) <= disfavored_threshold {
                disfavored_branches.push(label);
            }
        }

        let axis_lbl = axis_by_qid
            .get(&qq.id)
            .and_then(|a| axis_label(a))
            .unwrap_or_else(|| category_label(qq.category));
        let fav_summary = if favored_branches.len() <= 4 {
            favored_branches.join(", ")
        } else {
            format!(
                "{} (+{} giờ khác)",
                favored_branches[..4].join(", "),
                favored_branches.len() - 4
            )
        };
        let reason_vi = format!(
            "Trục {axis_lbl}: dữ kiện khớp cấu trúc lá số của {fav_summary}, đồng thời hạ trọng số {} khung giờ không tương thích.",
            disfavored_branches.len()
        );

        trace.push(ServerRectificationEvidenceTrace {
            question_id: ans.question_id.clone(),
            answer_label_vi,
            favored_branches,
            disfavored_branches,
            reason_vi,
        });
    }

    trace
}

pub fn score_ziwei_for_life_event(
    chart: &ChartIR,
    year_branch_index: usize,
    nominal_age: i64,
    category: &str,
) -> f64 {
    let zw = &chart.ziwei_nam_phai;
    let target_names = life_event_palaces(category);
    let is_negative = matches!(category, "FINANCE_LOSS" | "HEALTH_ACCIDENT");
    let mut score = 0.0f64;

    let active_dai_han = zw
        .palaces
        .iter()
        .find(|p| nominal_age >= p.dai_han_start_age && nominal_age <= p.dai_han_end_age);
    let luu_nien_palace = zw.palaces.get(year_branch_index);

    let score_palace_stars = |p: &sovana_east::types::ZiweiPalaceIR, weight: f64| -> f64 {
        let mut s = 0.0f64;
        for st in p.major_stars.iter().chain(p.minor_stars.iter()) {
            if st.sihua_transform == Some(SihuaTransform::HoaKy) {
                s += if is_negative { 2.4 } else { 1.4 };
            } else if st.sihua_transform.is_some() && !is_negative {
                s += 1.2;
            }
            if is_sat_tinh(&st.name) {
                s += if is_negative { 1.35 } else { 0.7 };
            }
            if st.name == "Thiên Mã" {
                s += if category == "RELOCATION" {
                    2.6
                } else if category == "CAREER_EXAM" {
                    1.3
                } else {
                    0.6
                };
            }
        }
        if p.tuan_trung || p.triet_lo {
            s += if is_negative { 1.4 } else { 0.8 };
        }
        s * weight
    };

    for p in &zw.palaces {
        if target_names.contains(&p.palace_name.as_str()) {
            score += score_palace_stars(p, 0.75);
            let diff_ln = floor_mod(p.branch_index as i64 - year_branch_index as i64, 12);
            if diff_ln == 0 {
                score += 2.6;
            } else if diff_ln == 6 {
                score += 2.0;
            } else if diff_ln == 4 || diff_ln == 8 {
                score += 1.2;
            }
            if let Some(dh) = active_dai_han {
                let diff_dh = floor_mod(p.branch_index as i64 - dh.branch_index as i64, 12);
                if diff_dh == 0 {
                    score += 2.0;
                } else if diff_dh == 6 {
                    score += 1.4;
                } else if diff_dh == 4 || diff_dh == 8 {
                    score += 0.9;
                }
            }
        }
    }

    if let Some(lnp) = luu_nien_palace {
        score += score_palace_stars(lnp, 0.9);
    }
    if let Some(dh) = active_dai_han {
        score += score_palace_stars(dh, 0.65);
    }
    score
}

pub fn score_bazi_hour_pillar_for_life_event(
    chart: &ChartIR,
    year_stem_index: usize,
    year_branch_index: usize,
    category: &str,
) -> f64 {
    let bazi = &chart.bazi;
    let hour_branch = bazi.hour_pillar.pillar.branch_index;
    let diff = floor_mod(year_branch_index as i64 - hour_branch as i64, 12);
    let mut score = 0.0f64;

    if diff == 6 {
        score += if category == "CAREER_EXAM" { 1.8 } else { 3.2 };
    }
    if is_tuong_hinh_pair(year_branch_index, hour_branch) {
        score += if matches!(category, "HEALTH_ACCIDENT" | "FINANCE_LOSS" | "RELATIONSHIP") {
            2.4
        } else {
            1.2
        };
    }
    if is_luc_hai_pair(year_branch_index, hour_branch) {
        score += if matches!(category, "RELATIONSHIP" | "FINANCE_LOSS" | "HEALTH_ACCIDENT") {
            1.8
        } else {
            0.7
        };
    }
    if diff == 4 || diff == 8 {
        score += if matches!(category, "CAREER_EXAM" | "RELATIONSHIP" | "RELOCATION") {
            2.2
        } else {
            0.8
        };
    }
    if is_luc_hop_pair(year_branch_index, hour_branch) {
        score += if matches!(category, "RELATIONSHIP" | "CAREER_EXAM") {
            1.9
        } else {
            0.7
        };
    }

    let year_stem_el = STEM_ELEMENTS_VI.get(year_stem_index).copied().unwrap_or("");
    let year_branch_el = BRANCH_ELEMENTS_VI
        .get(year_branch_index)
        .copied()
        .unwrap_or("");
    let is_ky_year = bazi
        .dung_than_synthesis
        .ky_than_elements_vi
        .iter()
        .any(|k| k == year_stem_el || k == year_branch_el);
    let is_dung_year = year_stem_el == bazi.dung_than_synthesis.dung_than_element_vi
        || year_branch_el == bazi.dung_than_synthesis.dung_than_element_vi
        || year_stem_el == bazi.dung_than_synthesis.hy_than_element_vi;

    if matches!(category, "FINANCE_LOSS" | "HEALTH_ACCIDENT") {
        if is_ky_year {
            score += 1.4;
        }
        if bazi.strength_class == BaziStrengthClass::ThanNhuoc && diff == 6 {
            score += 0.8;
        }
    } else if matches!(category, "CAREER_EXAM" | "RELATIONSHIP" | "RELOCATION") {
        if is_dung_year {
            score += 1.3;
        }
        if bazi.strength_class == BaziStrengthClass::ThanVuong && (diff == 4 || diff == 8) {
            score += 0.6;
        }
    }

    score
}

pub fn apply_life_event_anchors_to_state(
    state: &RectificationState,
    charts: &[ChartIR],
    life_events: &[ValidatedRectificationLifeEvent],
    birth_year: i32,
) -> Result<(RectificationState, Vec<ServerRectificationEvidenceTrace>), String> {
    if life_events.is_empty() || charts.len() != 12 {
        return Ok((state.clone(), vec![]));
    }

    let mut cur_probs: Vec<i64> = state.candidates.iter().map(|c| c.prob_micro).collect();
    let mut traces: Vec<ServerRectificationEvidenceTrace> = Vec::new();

    for ev in life_events.iter().take(5) {
        let year_stem_index = floor_mod(ev.year as i64 - 4, 10) as usize;
        let year_branch_index = floor_mod(ev.year as i64 - 4, 12) as usize;
        let nominal_age = (ev.year as i64 - birth_year as i64 + 1).max(1);

        let mut scores = [0.0f64; 12];
        for b in 0..12 {
            let chart = &charts[b];
            let zw_score =
                score_ziwei_for_life_event(chart, year_branch_index, nominal_age, &ev.category);
            let bz_score = score_bazi_hour_pillar_for_life_event(
                chart,
                year_stem_index,
                year_branch_index,
                &ev.category,
            );
            scores[b] = zw_score + bz_score;
        }

        let max_score = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let min_score = scores.iter().copied().fold(f64::INFINITY, f64::min);
        let spread = max_score - min_score;
        let ev_label = life_event_label_vi(&ev.category);

        if spread < 0.25 {
            traces.push(ServerRectificationEvidenceTrace {
                question_id: format!("LIFE_EVENT_{}_{}", ev.year, ev.category),
                answer_label_vi: format!("Năm {}: {ev_label}", ev.year),
                favored_branches: vec![],
                disfavored_branches: vec![],
                reason_vi: format!(
                    "Mốc biến cố năm {} có tín hiệu tương đương giữa 12 khung giờ nên giữ nguyên phân phối.",
                    ev.year
                ),
            });
            continue;
        }

        let raw_lk_u128: Vec<u128> = scores
            .iter()
            .map(|&s| {
                let rel = ((s - max_score) * 0.45).exp().max(0.12);
                js_round(rel * MICRO_SCALE).max(0) as u128
            })
            .collect();
        let lk_micro = normalize_micro_probs_u128(&raw_lk_u128)?;

        let mut unnorm: Vec<u128> = Vec::with_capacity(12);
        for b in 0..12 {
            let p = cur_probs.get(b).copied().unwrap_or(1).max(0) as u128;
            let l = lk_micro.get(b).copied().unwrap_or(1).max(0) as u128;
            unnorm.push(p * l);
        }
        cur_probs = normalize_micro_probs_u128(&unnorm)?;

        let fav_thresh = max_score - spread * 0.22;
        let disfav_thresh = min_score + spread * 0.28;
        let mut favored_branches = Vec::new();
        let mut disfavored_branches = Vec::new();
        for (b, &sc) in scores.iter().enumerate() {
            let label = format!("Giờ {}", BRANCHES_VI[b]);
            if sc >= fav_thresh {
                favored_branches.push(label);
            } else if sc <= disfav_thresh {
                disfavored_branches.push(label);
            }
        }
        let fav_summary = if favored_branches.len() <= 4 {
            favored_branches.join(", ")
        } else {
            format!(
                "{} (+{} giờ khác)",
                favored_branches[..4].join(", "),
                favored_branches.len() - 4
            )
        };

        traces.push(ServerRectificationEvidenceTrace {
            question_id: format!("LIFE_EVENT_{}_{}", ev.year, ev.category),
            answer_label_vi: format!("Năm {}: {ev_label}", ev.year),
            favored_branches,
            disfavored_branches,
            reason_vi: format!(
                "Mốc biến cố năm {} ({ev_label}): Tử Vi (Lưu Niên/Đại Vận + cung chức năng) kết hợp Trụ Giờ Bát Tự (Xung/Hình/Hại/Hợp) khớp mạnh nhất với {fav_summary}.",
                ev.year
            ),
        });
    }

    let next_entropy_millibits = (entropy_bits_from_micro(&cur_probs) * 1000.0 + 0.5).floor() as i64;
    let mut next_state = state.clone();
    for (idx, c) in next_state.candidates.iter_mut().enumerate() {
        if let Some(&p) = cur_probs.get(idx) {
            c.prob_micro = p;
        }
    }
    next_state.entropy_millibits = next_entropy_millibits;

    Ok((next_state, traces))
}

pub fn resolve_head_to_head_branch_order(
    top1_branch: usize,
    top2_branch: usize,
    birth_year: i32,
) -> (usize, usize) {
    let hash_bit = (birth_year as i64 * 31 + top1_branch as i64 * 7 + top2_branch as i64 * 13).abs()
        & 1;
    if hash_bit == 0 {
        (top1_branch, top2_branch)
    } else {
        (top2_branch, top1_branch)
    }
}

fn build_blind_portrait_option(
    label: &str,
    chart: &ChartIR,
    other_chart: &ChartIR,
) -> HeadToHeadOptionView {
    let zw = &chart.ziwei_nam_phai;
    let menh = &zw.palaces[zw.menh_branch];
    let than = &zw.palaces[zw.than_branch];
    let menh_stars: Vec<&str> = if menh.vo_chinh_dieu {
        menh.borrowed_major_stars
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    } else {
        menh.major_stars.iter().map(|s| s.name.as_str()).collect()
    };
    let other_menh = &other_chart.ziwei_nam_phai.palaces[other_chart.ziwei_nam_phai.menh_branch];
    let other_menh_stars: Vec<&str> = if other_menh.vo_chinh_dieu {
        other_menh
            .borrowed_major_stars
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    } else {
        other_menh
            .major_stars
            .iter()
            .map(|s| s.name.as_str())
            .collect()
    };

    let unique_menh_stars: Vec<&str> = menh_stars
        .iter()
        .copied()
        .filter(|s| !other_menh_stars.contains(s))
        .collect();
    let display_stars = if !unique_menh_stars.is_empty() {
        unique_menh_stars
    } else {
        menh_stars
    };

    let mut strengths_vi = Vec::new();
    let mut shadow_weaknesses_vi = Vec::new();

    if menh.vo_chinh_dieu {
        let disp = if display_stars.is_empty() {
            "linh hoạt".to_string()
        } else {
            display_stars.iter().take(2).copied().collect::<Vec<_>>().join(", ")
        };
        strengths_vi.push(format!(
            "Khả năng thích nghi linh hoạt cao, dễ hòa nhập và mượn lực môi trường ({disp})."
        ));
        shadow_weaknesses_vi.push(
            "Đôi khi dễ dao động theo hoàn cảnh hoặc thiếu cảm giác neo giữ ổn định khi đứng một mình."
                .to_string(),
        );
    } else if !display_stars.is_empty() {
        let disp = display_stars
            .iter()
            .take(2)
            .copied()
            .collect::<Vec<_>>()
            .join(" – ");
        strengths_vi.push(format!(
            "Khí chất cốt lõi nổi bật theo tổ hợp {disp}, có dấu ấn cá nhân rõ rệt."
        ));
    }

    let hoa_loc_palace = zw.palaces.iter().find(|p| {
        p.major_stars
            .iter()
            .chain(p.minor_stars.iter())
            .any(|s| s.sihua_transform == Some(SihuaTransform::HoaLoc))
    });
    let hoa_ky_palace = zw.palaces.iter().find(|p| {
        p.major_stars
            .iter()
            .chain(p.minor_stars.iter())
            .any(|s| s.sihua_transform == Some(SihuaTransform::HoaKy))
    });

    if let Some(p) = hoa_loc_palace {
        strengths_vi.push(format!(
            "Điểm thuận lợi tự nhiên và lộc khí thường mở ra rõ nhất ở phương diện {}.",
            p.palace_name
        ));
    }
    if let Some(p) = hoa_ky_palace {
        shadow_weaknesses_vi.push(format!(
            "Thường hay vướng bận, lo âu hoặc dễ gặp nút thắt lặp lại ở phương diện {}.",
            p.palace_name
        ));
    }

    let has_sat_in_menh = menh.minor_stars.iter().any(|s| is_sat_tinh(&s.name));
    if has_sat_in_menh {
        shadow_weaknesses_vi.push(
            "Nội tâm có nét sắc bén, quyết liệt nhưng dễ nóng vội hoặc tự tạo áp lực cao khi gặp trở ngại."
                .to_string(),
        );
    } else if shadow_weaknesses_vi.len() < 2 {
        shadow_weaknesses_vi.push(
            "Xu hướng suy nghĩ nhiều, đôi khi chần chừ trước quyết định rủi ro cao để giữ an toàn."
                .to_string(),
        );
    }

    let hour_ten_god = &chart.bazi.hour_pillar.stem_ten_god;
    let strength_label = match chart.bazi.strength_class {
        BaziStrengthClass::ThanVuong => "nội lực mạnh, tự chủ cao",
        BaziStrengthClass::ThanNhuoc => "nhạy cảm với môi trường, cần đồng đội và điểm tựa",
        BaziStrengthClass::CanBang => "nội lực cân bằng, điều tiết nhịp nhàng",
    };

    if strengths_vi.len() < 2 {
        strengths_vi.push(format!(
            "Hậu vận và tư duy hành động mang sắc thái {hour_ten_god} ({strength_label})."
        ));
    }

    let life_context_vi = format!(
        "Hậu vận (cung Thân) hướng mạnh về {}; khí chất trụ hậu vận thuộc {hour_ten_god}, hợp hành {}.",
        than.palace_name, chart.bazi.dung_than_synthesis.dung_than_element_vi
    );

    strengths_vi.truncate(3);
    shadow_weaknesses_vi.truncate(3);
    HeadToHeadOptionView {
        label: label.to_string(),
        strengths_vi,
        shadow_weaknesses_vi,
        life_context_vi,
    }
}

pub fn build_head_to_head_challenge(
    state: &RectificationState,
    charts: &[ChartIR],
    birth_year: i32,
) -> Option<ServerHeadToHeadChallenge> {
    if charts.len() != 12 {
        return None;
    }
    let mut sorted = state.candidates.clone();
    sorted.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let top1 = sorted.first()?;
    let top2 = sorted.get(1)?;

    let (branch_a, branch_b) =
        resolve_head_to_head_branch_order(top1.shichen_branch, top2.shichen_branch, birth_year);
    let chart_a = &charts[branch_a];
    let chart_b = &charts[branch_b];

    Some(ServerHeadToHeadChallenge {
        id: format!("h2h_{birth_year}_{branch_a}_{branch_b}"),
        option_a: build_blind_portrait_option("A", chart_a, chart_b),
        option_b: build_blind_portrait_option("B", chart_b, chart_a),
        prompt_vi: "Hai chân dung ẩn danh A và B đại diện cho 2 lá số sát nhất với dữ kiện của bạn. Chân dung nào phản ánh đúng con người thật và nút thắt cuộc đời bạn hơn?".to_string(),
    })
}

pub fn apply_head_to_head_choice(
    state: &RectificationState,
    charts: &[ChartIR],
    birth_year: i32,
    choice: &str,
) -> Result<(RectificationState, ServerRectificationEvidenceTrace), String> {
    if choice == "UNSURE" || charts.len() != 12 {
        return Ok((
            state.clone(),
            ServerRectificationEvidenceTrace {
                question_id: "HEAD_TO_HEAD_AB".to_string(),
                answer_label_vi: "So sánh mù A/B: Chưa chắc chắn".to_string(),
                favored_branches: vec![],
                disfavored_branches: vec![],
                reason_vi:
                    "Người dùng chưa chọn rõ giữa chân dung A và B — giữ nguyên xác suất hiện tại."
                        .to_string(),
            },
        ));
    }

    let mut sorted = state.candidates.clone();
    sorted.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let top1 = &sorted[0];
    let top2 = &sorted[1];
    let (branch_a, branch_b) =
        resolve_head_to_head_branch_order(top1.shichen_branch, top2.shichen_branch, birth_year);

    let (chosen_branch, rejected_branch) = if choice == "A" {
        (branch_a, branch_b)
    } else {
        (branch_b, branch_a)
    };

    let mut unnorm: Vec<u128> = Vec::with_capacity(12);
    for b in 0..12 {
        let mult: u128 = if b == chosen_branch {
            8500
        } else if b == rejected_branch {
            150
        } else {
            250
        };
        let p = state
            .candidates
            .get(b)
            .map(|c| c.prob_micro.max(0) as u128)
            .unwrap_or(1);
        unnorm.push(p * mult);
    }
    let next_probs = normalize_micro_probs_u128(&unnorm)?;
    let next_entropy_millibits =
        (entropy_bits_from_micro(&next_probs) * 1000.0 + 0.5).floor() as i64;
    let mut next_candidates = state.candidates.clone();
    for (idx, c) in next_candidates.iter_mut().enumerate() {
        if let Some(&p) = next_probs.get(idx) {
            c.prob_micro = p;
        }
    }

    let mut next_sorted = next_candidates.clone();
    next_sorted.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let new_top1_p = next_sorted[0].prob_micro;
    let new_top2_p = next_sorted.get(1).map(|c| c.prob_micro).unwrap_or(1);
    let new_ratio = if new_top2_p > 0 {
        new_top1_p as f64 / new_top2_p as f64
    } else {
        99.9
    };
    let should_lock = new_top1_p >= 700_000 && new_ratio >= 2.0;

    let mut next_state = state.clone();
    next_state.candidates = next_candidates;
    next_state.entropy_millibits = next_entropy_millibits;
    if should_lock {
        next_state.status = RectificationStatus::Locked;
    }

    let chosen_vi = format!("Giờ {}", BRANCHES_VI[chosen_branch]);
    let rejected_vi = format!("Giờ {}", BRANCHES_VI[rejected_branch]);
    Ok((
        next_state,
        ServerRectificationEvidenceTrace {
            question_id: "HEAD_TO_HEAD_AB".to_string(),
            answer_label_vi: format!("So sánh mù A/B: Chọn chân dung {choice}"),
            favored_branches: vec![chosen_vi.clone()],
            disfavored_branches: vec![rejected_vi.clone()],
            reason_vi: format!(
                "Đối chiếu chân dung ẩn danh A/B xác nhận khớp mạnh với {chosen_vi} và loại trừ {rejected_vi}."
            ),
        },
    ))
}

fn format_palace_majors_vi(palace: Option<&sovana_east::types::ZiweiPalaceIR>) -> String {
    let Some(p) = palace else {
        return "Vô Chính Diệu".to_string();
    };
    if p.vo_chinh_dieu {
        let borrowed: Vec<&str> = p
            .borrowed_major_stars
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        return if borrowed.is_empty() {
            "Vô Chính Diệu".to_string()
        } else {
            format!("VCD (mượn {})", borrowed.join(", "))
        };
    }
    let majors: Vec<&str> = p.major_stars.iter().map(|s| s.name.as_str()).collect();
    if majors.is_empty() {
        "Vô Chính Diệu".to_string()
    } else {
        majors.join(", ")
    }
}

fn build_candidate_chart_summaries(
    charts: &[ChartIR],
    posteriors: &[ServerCandidatePosterior],
) -> Vec<ServerCandidateChartSummary> {
    let post_by_branch: HashMap<usize, &ServerCandidatePosterior> =
        posteriors.iter().map(|p| (p.branch_index, p)).collect();
    let mut summaries = Vec::with_capacity(12);
    for (branch_index, chart) in charts.iter().enumerate().take(12) {
        let zw = &chart.ziwei_nam_phai;
        let menh = zw.palaces.get(zw.menh_branch);
        let than = zw.palaces.get(zw.than_branch);
        let quan_loc = zw.palaces.iter().find(|p| p.palace_name == "Quan Lộc");
        let tai_bach = zw.palaces.iter().find(|p| p.palace_name == "Tài Bạch");
        let phu_the = zw.palaces.iter().find(|p| p.palace_name == "Phu Thê");
        let post = post_by_branch.get(&branch_index).copied();
        let hp = &chart.bazi.hour_pillar;

        summaries.push(ServerCandidateChartSummary {
            branch_index,
            branch_vi: post
                .map(|p| p.branch_vi.clone())
                .unwrap_or_else(|| format!("Giờ {}", BRANCHES_VI[branch_index])),
            time_range_label: post
                .map(|p| p.time_range_label.clone())
                .unwrap_or_else(|| SHICHEN_TIME_RANGES[branch_index].to_string()),
            prob_pct: post.map(|p| p.prob_pct).unwrap_or(0.0),
            cuc_name_vi: zw.cuc_name_vi.clone(),
            menh_majors_vi: format_palace_majors_vi(menh),
            than_palace_name_vi: than
                .map(|p| p.palace_name.clone())
                .unwrap_or_else(|| "Mệnh".to_string()),
            quan_loc_majors_vi: format_palace_majors_vi(quan_loc),
            tai_bach_majors_vi: format_palace_majors_vi(tai_bach),
            phu_the_majors_vi: format_palace_majors_vi(phu_the),
            hour_pillar_vi: format!("{} {}", hp.pillar.stem_vi, hp.pillar.branch_vi),
            hour_ten_god_vi: hp.stem_ten_god.clone(),
        });
    }
    summaries
}

fn sanitize_question_for_client(
    q: &RectificationQuestion,
    axis_by_qid: &HashMap<String, String>,
) -> ServerRectificationQuestionView {
    let axis = axis_by_qid
        .get(&q.id)
        .filter(|a| axis_label(a).is_some())
        .cloned();
    let category_label_vi = axis
        .as_deref()
        .and_then(axis_label)
        .unwrap_or_else(|| category_label(q.category))
        .to_string();
    ServerRectificationQuestionView {
        id: q.id.clone(),
        category: q.category,
        axis,
        category_label_vi,
        prompt_vi: q.prompt_vi.clone(),
        options: q
            .options
            .iter()
            .map(|o| ServerRectificationQuestionOption {
                id: o.id.clone(),
                label_vi: o.label_vi.clone(),
            })
            .collect(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_server_rectification_payload(
    state: &RectificationState,
    initial_entropy_millibits: i64,
    hospital_verified: bool,
    manual_locked_branch: Option<usize>,
    birth_input_branch: usize,
    compiled_bank: &[RectificationQuestion],
    axis_by_qid: &HashMap<String, String>,
    hour_certainty_mode: BirthTimeCertaintyMode,
    include_init_metadata: bool,
    candidate_charts: Option<&[ChartIR]>,
    birth_year: Option<i32>,
    extra_traces: Option<&[ServerRectificationEvidenceTrace]>,
    head_to_head_applied: bool,
) -> Result<ServerRectificationApiPayload, String> {
    let q_map: HashMap<&str, &RectificationQuestion> =
        compiled_bank.iter().map(|q| (q.id.as_str(), q)).collect();
    let effective_hospital_verified =
        hour_certainty_mode == BirthTimeCertaintyMode::ExactTime && hospital_verified;

    let mut sorted_by_prob = state.candidates.clone();
    sorted_by_prob.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let top1 = &sorted_by_prob[0];
    let top2_prob = sorted_by_prob.get(1).map(|c| c.prob_micro).unwrap_or(1);

    let effective_top_branch = if let Some(mb) = manual_locked_branch {
        mb
    } else if effective_hospital_verified {
        birth_input_branch
    } else {
        top1.shichen_branch
    };

    let raw_top_probability_pct = if manual_locked_branch.is_some() || effective_hospital_verified {
        100.0
    } else {
        top1.prob_micro as f64 / 10_000.0
    };
    let raw_top1_to_top2_ratio = if manual_locked_branch.is_some() || effective_hospital_verified {
        99.9
    } else if top2_prob > 0 {
        top1.prob_micro as f64 / top2_prob as f64
    } else {
        99.9
    };
    let entropy_bits = if manual_locked_branch.is_some() || effective_hospital_verified {
        0.0
    } else {
        state.entropy_millibits as f64 / 1000.0
    };

    let mut evidence_trace: Vec<ServerRectificationEvidenceTrace> =
        extra_traces.map(|t| t.to_vec()).unwrap_or_default();
    evidence_trace.extend(build_rectification_evidence_trace(
        state,
        compiled_bank,
        axis_by_qid,
    ));

    let top1_label_vi = format!("Giờ {}", top1.shichen_branch_vi);
    let substantive_traces: Vec<&ServerRectificationEvidenceTrace> = evidence_trace
        .iter()
        .filter(|t| !t.favored_branches.is_empty())
        .collect();
    let top1_hits = substantive_traces
        .iter()
        .filter(|t| t.favored_branches.contains(&top1_label_vi))
        .count();
    let top1_misses = substantive_traces
        .iter()
        .filter(|t| t.disfavored_branches.contains(&top1_label_vi))
        .count();
    let has_answer_contradiction = substantive_traces.len() >= 2
        && (top1_misses >= 2 || (top1_hits as f64 / substantive_traces.len() as f64) < 0.65);

    // Calibration guard (issues #28-#31): require at least 2 independent substantive
    // evidence traces (e.g. >=2 non-NA answers, or >=1 life event + >=1 non-NA answer)
    // before declaring a statistical LOCKED verdict so a single noisy self-report
    // answer cannot prematurely lock onto the wrong shichen branch.
    let has_sufficient_evidence = substantive_traces.len() >= 2;
    let has_strong_statistical_lock = state.status == RectificationStatus::Locked
        && raw_top_probability_pct >= 70.0
        && raw_top1_to_top2_ratio >= 1.5
        && has_sufficient_evidence
        && !has_answer_contradiction;

    let provisional_status = if manual_locked_branch.is_some() {
        "LOCKED"
    } else if effective_hospital_verified {
        "HOSPITAL_VERIFIED"
    } else if has_strong_statistical_lock {
        "LOCKED"
    } else if state.status == RectificationStatus::InvariantIntersection
        || state.answers.len() >= state.max_questions
    {
        "INVARIANT_INTERSECTION"
    } else {
        "IN_PROGRESS"
    };

    let selection = if provisional_status == "IN_PROGRESS" {
        if state.status == RectificationStatus::Active {
            select_next_question_with_disambiguation(state, compiled_bank)?
        } else {
            // Raw solver state may have reached `Locked` on 1 answer or despite contradiction;
            // keep selecting a corroborating question until `has_strong_statistical_lock`
            // or `max_questions` is satisfied.
            let mut active_view = state.clone();
            active_view.status = RectificationStatus::Active;
            select_next_question_with_disambiguation(&active_view, compiled_bank)?
        }
    } else {
        None
    };

    // If the session was held in IN_PROGRESS (e.g. insufficient evidence or contradiction)
    // but no eligible questions remain in the bank, transition cleanly to INVARIANT_INTERSECTION
    // rather than stalling with status=IN_PROGRESS and nextQuestion=None.
    let status = if provisional_status == "IN_PROGRESS" && selection.is_none() {
        "INVARIANT_INTERSECTION"
    } else {
        provisional_status
    };

    let is_inconclusive = if manual_locked_branch.is_some()
        || effective_hospital_verified
        || status == "LOCKED"
    {
        false
    } else {
        has_answer_contradiction
            || status == "INVARIANT_INTERSECTION"
            || raw_top1_to_top2_ratio < 1.5
            || entropy_bits > 1.5
            || raw_top_probability_pct < 60.0
    };

    let posteriors: Vec<ServerCandidatePosterior> = state
        .candidates
        .iter()
        .map(|c| {
            let prob_micro = if let Some(mb) = manual_locked_branch {
                if c.shichen_branch == mb {
                    1_000_000
                } else {
                    0
                }
            } else if effective_hospital_verified {
                if c.shichen_branch == birth_input_branch {
                    1_000_000
                } else {
                    0
                }
            } else {
                c.prob_micro
            };
            ServerCandidatePosterior {
                branch_index: c.shichen_branch,
                branch_vi: format!("Giờ {}", c.shichen_branch_vi),
                time_range_label: SHICHEN_TIME_RANGES[c.shichen_branch].to_string(),
                prob_pct: prob_micro as f64 / 10_000.0,
                prob_micro,
                is_top: c.shichen_branch == effective_top_branch,
                is_birth_input: hour_certainty_mode == BirthTimeCertaintyMode::ExactTime
                    && c.shichen_branch == birth_input_branch,
            }
        })
        .collect();

    let answered_history: Vec<AnsweredHistoryItem> = state
        .answers
        .iter()
        .map(|ans| {
            let q = q_map.get(ans.question_id.as_str()).copied();
            let opt = q.and_then(|qq| qq.options.iter().find(|o| o.id == ans.option_id));
            AnsweredHistoryItem {
                question_id: ans.question_id.clone(),
                prompt_vi: q
                    .map(|qq| qq.prompt_vi.clone())
                    .unwrap_or_else(|| ans.question_id.clone()),
                answer_id: ans.option_id.clone(),
                answer_label_vi: opt
                    .map(|o| o.label_vi.clone())
                    .unwrap_or_else(|| ans.option_id.clone()),
            }
        })
        .collect();

    let head_to_head_challenge = if status != "LOCKED"
        && status != "HOSPITAL_VERIFIED"
        && !head_to_head_applied
        && candidate_charts.map(|c| c.len() == 12).unwrap_or(false)
        && (raw_top1_to_top2_ratio < 3.0 || state.answers.len() >= 2)
    {
        build_head_to_head_challenge(state, candidate_charts.expect("checked"), birth_year.unwrap_or(2000))
    } else {
        None
    };

    let candidate_summaries = candidate_charts
        .filter(|c| c.len() == 12)
        .map(|charts| build_candidate_chart_summaries(charts, &posteriors));

    let invariant_summary_vi = if status == "INVARIANT_INTERSECTION" {
        let branches = sorted_by_prob
            .iter()
            .filter(|c| c.prob_micro >= 50_000)
            .map(|c| format!("Giờ {}", c.shichen_branch_vi))
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!(
            "Hệ thống tổng hợp những nhận định đúng chung trên các khung giờ sinh khả dĩ ({branches}) cùng ngày sinh cố định."
        ))
    } else {
        None
    };

    let (priors, questions) = if include_init_metadata {
        let eligible: Vec<&RectificationQuestion> = compiled_bank
            .iter()
            .filter(|q| is_question_eligible_for_age_clamped(q, state.user_age))
            .collect();
        let src: Vec<&RectificationQuestion> = if !eligible.is_empty() {
            eligible
        } else {
            compiled_bank.iter().collect()
        };
        let q_views: Vec<ServerRectificationQuestionView> = src
            .into_iter()
            .take(12)
            .map(|q| sanitize_question_for_client(q, axis_by_qid))
            .collect();
        (Some(posteriors.clone()), Some(q_views))
    } else {
        (None, None)
    };

    let confidence = ((raw_top_probability_pct / 100.0) * 10_000.0).round() / 10_000.0;

    Ok(ServerRectificationApiPayload {
        status: status.to_string(),
        hour_certainty_mode,
        entropy_bits,
        initial_entropy_bits: (initial_entropy_millibits as f64 / 1000.0).max(0.1),
        asked_count: state.answers.len(),
        max_questions: state.max_questions,
        top_branch_index: effective_top_branch,
        top_branch: effective_top_branch,
        top_probability_pct: raw_top_probability_pct,
        confidence,
        top1_to_top2_ratio: raw_top1_to_top2_ratio,
        posterior_distribution: posteriors.clone(),
        posteriors,
        next_question: selection
            .as_ref()
            .map(|s| sanitize_question_for_client(&s.question, axis_by_qid)),
        answered_history,
        invariant_summary_vi,
        evidence_trace,
        is_inconclusive,
        disambiguation_active: selection.as_ref().map(|s| s.is_top2_disambiguation),
        head_to_head_challenge,
        candidate_summaries,
        priors,
        questions,
    })
}

pub fn apply_server_rectification_answers(
    session: &RectificationSession,
    answers: &[ValidatedRectificationAnswer],
) -> Result<RectificationState, String> {
    let q_map: HashMap<&str, &RectificationQuestion> = session
        .compiled_bank
        .iter()
        .map(|q| (q.id.as_str(), q))
        .collect();
    let mut seen_qids: HashSet<&str> = session
        .state
        .asked_question_ids
        .iter()
        .map(String::as_str)
        .chain(session.state.answers.iter().map(|a| a.question_id.as_str()))
        .collect();

    for ans in answers {
        if !seen_qids.insert(ans.question_id.as_str()) {
            return Err(format!(
                "Câu hỏi '{}' bị lặp lại trong danh sách câu trả lời.",
                ans.question_id
            ));
        }
        let Some(q) = q_map.get(ans.question_id.as_str()).copied() else {
            return Err(format!(
                "questionId không hợp lệ cho phiên khảo giờ này: '{}'.",
                ans.question_id
            ));
        };
        if !is_question_eligible_for_age_clamped(q, session.state.user_age) {
            return Err(format!(
                "Câu hỏi '{}' không thuộc nhóm tuổi của hồ sơ này.",
                ans.question_id
            ));
        }
        if !q.options.iter().any(|o| o.id == ans.option_id) {
            return Err(format!(
                "optionId '{}' không thuộc câu hỏi '{}'.",
                ans.option_id, ans.question_id
            ));
        }
    }

    let mut state = session.state.clone();
    for ans in answers {
        if state.answers.len() >= state.max_questions {
            break;
        }
        // Apply all user-submitted answers up to `max_questions` even if the raw
        // solver crossed the 80% threshold earlier, because the server payload
        // guard may hold the session IN_PROGRESS (e.g. NA answers leaving <2
        // substantive traces, or answer contradiction requiring corroboration).
        state = answer_question(&state, &ans.question_id, &ans.option_id, &session.compiled_bank)?;
    }
    Ok(state)
}

/// Applies mild Dirichlet/uniform tempering (`alpha = 0.25`) to chart-conditioned
/// substantive likelihoods while preserving `_NA` weights and exact `1_000_000`
/// column sums. Reduces single-question Bayes factor from ~14.25x to ~6.44x so a
/// single noisy self-report answer cannot annihilate the true shichen branch
/// (calibrated against sovana-lab/sovana issues #28–#31).
pub fn temper_compiled_bank_likelihoods(bank: &mut [RectificationQuestion]) -> Result<(), String> {
    const TEMPER_NUM: i64 = 3; // 75% original
    const TEMPER_DEN: i64 = 4; // 25% uniform substantive floor

    for q in bank.iter_mut() {
        if q.chart_predicates.is_none() || q.options.len() < 2 {
            continue;
        }
        let opt_count = q.options.len();
        let mut na_flags = vec![false; opt_count];
        let mut sub_count = 0usize;
        for (i, opt) in q.options.iter().enumerate() {
            let is_na = opt.id == "OPT_NA" || opt.id.ends_with("_NA");
            na_flags[i] = is_na;
            if !is_na {
                sub_count += 1;
            }
        }
        if sub_count < 2 {
            continue;
        }

        let raw_rows: Vec<[i64; 12]> = q
            .options
            .iter()
            .enumerate()
            .map(|(idx, o)| get_option_likelihood_row(q, &o.id, idx))
            .collect();

        let mut tempered_cols = vec![vec![0.0f64; 12]; opt_count];
        for b in 0..12 {
            let mut na_sum: i64 = 0;
            let mut sub_sum: i64 = 0;
            for o in 0..opt_count {
                let v = raw_rows[o][b].max(1);
                if na_flags[o] {
                    na_sum += v;
                } else {
                    sub_sum += v;
                }
            }
            let uniform_sub = sub_sum / (sub_count as i64);
            if na_sum > 0 && na_sum + (sub_count as i64) <= 1_000_000 {
                let sub_budget = (1_000_000 - na_sum) as u128;
                let sub_raw: Vec<u128> = (0..opt_count)
                    .filter(|&o| !na_flags[o])
                    .map(|o| {
                        let v = raw_rows[o][b].max(1);
                        let mixed =
                            (v * TEMPER_NUM + uniform_sub * (TEMPER_DEN - TEMPER_NUM)) / TEMPER_DEN;
                        mixed.max(1) as u128
                    })
                    .collect();
                let sub_total: u128 = sub_raw.iter().sum();
                let mut sub_scaled: Vec<i64> = Vec::with_capacity(sub_count);
                let mut rems: Vec<(usize, u128)> = Vec::with_capacity(sub_count);
                let mut acc: i64 = 0;
                for (idx, &w) in sub_raw.iter().enumerate() {
                    let num = w * sub_budget;
                    let floor_val = (num / sub_total) as i64;
                    let rem = num % sub_total;
                    sub_scaled.push(floor_val);
                    rems.push((idx, rem));
                    acc += floor_val;
                }
                let deficit = (sub_budget as i64) - acc;
                rems.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                for &(idx, _) in rems.iter().take(deficit.max(0) as usize) {
                    sub_scaled[idx] += 1;
                }
                for i in 0..sub_count {
                    if sub_scaled[i] == 0 {
                        if let Some((max_idx, _)) = sub_scaled
                            .iter()
                            .enumerate()
                            .filter(|&(_, &v)| v > 1)
                            .max_by(|(ia, va), (ib, vb)| va.cmp(vb).then_with(|| ib.cmp(ia)))
                        {
                            sub_scaled[i] = 1;
                            sub_scaled[max_idx] -= 1;
                        }
                    }
                }
                let mut sub_i = 0usize;
                for o in 0..opt_count {
                    if na_flags[o] {
                        tempered_cols[o][b] = raw_rows[o][b].max(1) as f64;
                    } else {
                        tempered_cols[o][b] = sub_scaled[sub_i] as f64;
                        sub_i += 1;
                    }
                }
            } else {
                let mut weights: Vec<u128> = Vec::with_capacity(opt_count);
                for o in 0..opt_count {
                    let v = raw_rows[o][b].max(1);
                    if na_flags[o] {
                        weights.push(v as u128);
                    } else {
                        let mixed =
                            (v * TEMPER_NUM + uniform_sub * (TEMPER_DEN - TEMPER_NUM)) / TEMPER_DEN;
                        weights.push(mixed.max(1) as u128);
                    }
                }
                let norm = normalize_micro_probs_u128(&weights)?;
                for o in 0..opt_count {
                    tempered_cols[o][b] = norm[o] as f64;
                }
            }
        }

        let mut matrix_record = std::collections::BTreeMap::new();
        for (o, opt) in q.options.iter().enumerate() {
            matrix_record.insert(
                opt.id.clone(),
                sovana_solver::types::LikelihoodRow::Array(tempered_cols[o].clone()),
            );
        }
        q.likelihood_matrix_micro = LikelihoodMatrixInput::ByOption(matrix_record);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn init_server_rectification_session(
    geo: &GeoTimeContext,
    east: &EastContext,
    input: &RectBirthInput,
    candidate_charts: Option<Vec<ChartIR>>,
    temporal: Option<NormalizedBirthTemporal>,
    question_bank: &[RectificationQuestion],
    user_age: i64,
    max_questions: Option<usize>,
    candidate_window_branches: Option<&[i64]>,
    life_events: Option<&[ValidatedRectificationLifeEvent]>,
) -> Result<Value, String> {
    let mut effective_input = input.clone();
    if matches!(
        effective_input.hour_certainty_mode,
        Some(BirthTimeCertaintyMode::Unknown) | Some(BirthTimeCertaintyMode::TimeWindow)
    ) {
        effective_input.hour = 12;
        effective_input.minute = 0;
    }
    let effective_temporal = match temporal {
        Some(t) => t,
        None => normalize_temporal_safe_server(geo, &effective_input)?,
    };
    let charts = match candidate_charts {
        Some(c) => c,
        None => compile_12_candidate_charts_server(geo, east, &effective_input)?,
    };
    let mode = effective_input
        .hour_certainty_mode
        .unwrap_or(BirthTimeCertaintyMode::ExactTime);
    let center_branch = effective_temporal.true_solar_time.shichen_branch as i64;
    let ambiguous_branches: Vec<i64> =
        if effective_temporal.uncertainty.is_shichen_boundary_ambiguous {
            effective_temporal
                .uncertainty
                .candidate_shichen_branches
                .iter()
                .map(|&b| b as i64)
                .collect()
        } else {
            vec![]
        };
    let max_q = max_questions.unwrap_or(if mode == BirthTimeCertaintyMode::Unknown {
        6
    } else {
        5
    });

    let mut session = create_rectification_session_from_charts(
        east,
        &charts,
        Some(&CreateRectificationSessionOptions {
            mode: Some(mode),
            birth_time_window: effective_input.birth_time_window,
            ambiguous_branches: Some(&ambiguous_branches),
            center_branch: Some(center_branch),
            max_questions: Some(max_q),
            user_age: Some(user_age as f64),
            question_bank: Some(question_bank),
        }),
    )?;
    temper_compiled_bank_likelihoods(&mut session.compiled_bank)?;

    if let Some(raw_win) = candidate_window_branches {
        if !raw_win.is_empty() {
            let mut valid_branches: Vec<usize> = Vec::new();
            for &b in raw_win {
                if (0..=11).contains(&b) {
                    let ub = floor_mod(b, 12) as usize;
                    if !valid_branches.contains(&ub) {
                        valid_branches.push(ub);
                    }
                }
            }
            if !valid_branches.is_empty() && valid_branches.len() < 12 {
                let mut prior_weights = vec![25.0f64; 12];
                for b in valid_branches {
                    prior_weights[b] = 800.0;
                }
                let branches: Vec<i64> = (0..12).collect();
                session.state = create_initial_rectification_state(Some(
                    &sovana_solver::types::InitRectificationOptions {
                        candidate_branches: Some(branches),
                        prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(
                            prior_weights,
                        )),
                        max_questions: Some(max_q),
                        user_age: Some(user_age as f64),
                    },
                ))?;
            }
        }
    }

    let mut life_event_traces = Vec::new();
    if let Some(events) = life_events {
        if !events.is_empty() {
            let (next_state, traces) = apply_life_event_anchors_to_state(
                &session.state,
                &charts,
                events,
                effective_input.year,
            )?;
            session.state = next_state;
            life_event_traces = traces;
        }
    }

    Ok(serde_json::json!({
        "session": session,
        "temporal": effective_temporal,
        "charts": charts,
        "lifeEventTraces": life_event_traces,
    }))
}

#[cfg(test)]
mod calibration_tests {
    use super::*;
    use sovana_solver::types::{ChartPredicate, LikelihoodRow, RectificationOption};
    use std::collections::BTreeMap;

    fn make_synthetic_question(
        id: &str,
        category: RectificationCategory,
        hit_branches_a: &[usize],
        hit_branches_b: &[usize],
    ) -> RectificationQuestion {
        let mut mat = BTreeMap::new();
        let mut row_a = vec![53_333.0; 12];
        let mut row_b = vec![53_333.0; 12];
        let mut row_c = vec![53_334.0; 12];
        let mut row_d = vec![53_333.0; 12];
        let row_na = vec![80_000.0; 12];
        for b in 0..12 {
            if hit_branches_a.contains(&b) {
                row_a[b] = 760_000.0;
                row_b[b] = 53_333.0;
                row_c[b] = 53_334.0;
                row_d[b] = 53_333.0;
            } else if hit_branches_b.contains(&b) {
                row_a[b] = 53_333.0;
                row_b[b] = 760_000.0;
                row_c[b] = 53_334.0;
                row_d[b] = 53_333.0;
            } else {
                row_a[b] = 53_333.0;
                row_b[b] = 53_333.0;
                row_c[b] = 760_000.0;
                row_d[b] = 53_334.0;
            }
        }
        mat.insert(format!("{id}_A"), LikelihoodRow::Array(row_a));
        mat.insert(format!("{id}_B"), LikelihoodRow::Array(row_b));
        mat.insert(format!("{id}_C"), LikelihoodRow::Array(row_c));
        mat.insert(format!("{id}_D"), LikelihoodRow::Array(row_d));
        mat.insert(format!("{id}_NA"), LikelihoodRow::Array(row_na));

        let mut preds = BTreeMap::new();
        preds.insert(format!("{id}_A"), ChartPredicate::Otherwise);

        RectificationQuestion {
            id: id.to_string(),
            category,
            age_cohort: Some("18_24".to_string()),
            min_age: Some(18.0),
            max_age: Some(24.0),
            prompt_vi: format!("Câu hỏi kiểm định {id}"),
            options: vec![
                RectificationOption { id: format!("{id}_A"), label_vi: "Phương án A".to_string() },
                RectificationOption { id: format!("{id}_B"), label_vi: "Phương án B".to_string() },
                RectificationOption { id: format!("{id}_C"), label_vi: "Phương án C".to_string() },
                RectificationOption { id: format!("{id}_D"), label_vi: "Phương án D".to_string() },
                RectificationOption { id: format!("{id}_NA"), label_vi: "Không rõ".to_string() },
            ],
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(mat),
            chart_predicates: Some(preds),
        }
    }

    #[test]
    fn temper_compiled_bank_preserves_sums_and_bounds_bayes_factor() {
        let mut bank = vec![make_synthetic_question(
            "Q1",
            RectificationCategory::KinshipTopology,
            &[3],
            &[5],
        )];
        temper_compiled_bank_likelihoods(&mut bank).expect("tempering succeeds");

        let q = &bank[0];
        let rows: Vec<[i64; 12]> = q
            .options
            .iter()
            .enumerate()
            .map(|(idx, o)| get_option_likelihood_row(q, &o.id, idx))
            .collect();

        for b in 0..12 {
            let col_sum: i64 = rows.iter().map(|r| r[b]).sum();
            assert_eq!(col_sum, 1_000_000, "column {b} must sum to 1_000_000");
            assert_eq!(rows[4][b], 80_000, "NA option weight must stay 80_000");
        }
        // Peak hit vs miss Bayes factor reduced from 14.25x to ~6.44x (strictly <= 7.0x)
        let bf = rows[0][3] as f64 / rows[0][5] as f64;
        assert!(bf > 5.0 && bf <= 7.0, "expected tempered Bayes factor in (5, 7], got {bf:.2}");
    }

    #[test]
    fn issue_31_single_answer_without_life_events_cannot_prematurely_lock() {
        let bank = vec![
            make_synthetic_question("Q1", RectificationCategory::KinshipTopology, &[3], &[5]),
            make_synthetic_question("Q2", RectificationCategory::RetrodictiveTimeline, &[3], &[5]),
            make_synthetic_question("Q3", RectificationCategory::SomaticMedical, &[3], &[5]),
        ];
        // Narrow 3-branch prior (branches 3, 4, 5) where 1 untempered answer pushes branch 3 >= 80%
        let mut prior = vec![1.0; 12];
        prior[3] = 100.0;
        prior[4] = 100.0;
        prior[5] = 100.0;
        let init_state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(20.0),
            },
        ))
        .expect("init state");

        let session = RectificationSession {
            state: init_state,
            compiled_bank: bank.clone(),
            chart_features: vec![],
        };

        // 1 answer pushes raw solver state to Locked (~85%+), but server guard MUST hold IN_PROGRESS
        let state_1 = apply_server_rectification_answers(
            &session,
            &[ValidatedRectificationAnswer {
                question_id: "Q1".to_string(),
                option_id: "Q1_A".to_string(),
            }],
        )
        .expect("apply 1 answer");
        assert_eq!(state_1.status, RectificationStatus::Locked);

        let axis_map = HashMap::new();
        let init_h = session.state.entropy_millibits;
        let payload_1 = build_server_rectification_payload(
            &state_1,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            None,
            false,
        )
        .expect("payload 1");
        assert_eq!(payload_1.status, "IN_PROGRESS", "1 answer with 0 life events must not lock");
        assert!(
            payload_1.next_question.is_some(),
            "held-back session must still offer a corroborating next question"
        );

        // Supplying a 2nd corroborating answer MUST be applied (not silently skipped) and now LOCK
        let state_2 = apply_server_rectification_answers(
            &session,
            &[
                ValidatedRectificationAnswer {
                    question_id: "Q1".to_string(),
                    option_id: "Q1_A".to_string(),
                },
                ValidatedRectificationAnswer {
                    question_id: "Q2".to_string(),
                    option_id: "Q2_A".to_string(),
                },
            ],
        )
        .expect("apply 2 answers");
        assert_eq!(state_2.answers.len(), 2, "2nd answer must be applied");

        let payload_2 = build_server_rectification_payload(
            &state_2,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            None,
            false,
        )
        .expect("payload 2");
        assert_eq!(payload_2.status, "LOCKED", "2 corroborating answers should lock");
        assert_eq!(payload_2.top_branch_index, 3);
    }

    #[test]
    fn issue_25_single_answer_plus_life_event_anchor_can_still_lock() {
        let bank = vec![
            make_synthetic_question("Q1", RectificationCategory::RetrodictiveTimeline, &[4], &[5]),
            make_synthetic_question("Q2", RectificationCategory::KinshipTopology, &[4], &[5]),
        ];
        let mut prior = vec![1.0; 12];
        prior[4] = 100.0;
        prior[5] = 100.0;
        let init_state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(22.0),
            },
        ))
        .expect("init state");
        let init_h = init_state.entropy_millibits;
        let session = RectificationSession {
            state: init_state,
            compiled_bank: bank.clone(),
            chart_features: vec![],
        };
        let state_1 = apply_server_rectification_answers(
            &session,
            &[ValidatedRectificationAnswer {
                question_id: "Q1".to_string(),
                option_id: "Q1_A".to_string(),
            }],
        )
        .expect("apply 1 answer");

        let life_trace = vec![ServerRectificationEvidenceTrace {
            question_id: "LIFE_EVENT_2022_CAREER_EXAM".to_string(),
            answer_label_vi: "Biến động sự nghiệp / Thi cử".to_string(),
            favored_branches: vec!["Giờ Thìn".to_string()],
            disfavored_branches: vec!["Giờ Tỵ".to_string()],
            reason_vi: "Trùng khớp cung Quan Lộc".to_string(),
        }];

        let axis_map = HashMap::new();
        let payload = build_server_rectification_payload(
            &state_1,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            Some(&life_trace),
            false,
        )
        .expect("payload with life event");
        assert_eq!(payload.status, "LOCKED", "life event + 1 confirming answer = 2 traces -> locks");
        assert_eq!(payload.top_branch_index, 4);
    }

    #[test]
    fn na_plus_substantive_answer_applies_third_answer_without_looping() {
        let bank = vec![
            make_synthetic_question("Q1", RectificationCategory::KinshipTopology, &[3], &[5]),
            make_synthetic_question("Q2", RectificationCategory::RetrodictiveTimeline, &[3], &[5]),
            make_synthetic_question("Q3", RectificationCategory::SomaticMedical, &[3], &[5]),
        ];
        let mut prior = vec![1.0; 12];
        prior[3] = 100.0;
        prior[4] = 100.0;
        prior[5] = 100.0;
        let init_state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(20.0),
            },
        ))
        .expect("init state");
        let init_h = init_state.entropy_millibits;
        let session = RectificationSession {
            state: init_state,
            compiled_bank: bank.clone(),
            chart_features: vec![],
        };

        // Q1 = NA, Q2 = A -> raw solver Locked, but only 1 substantive trace -> must stay IN_PROGRESS
        let state_2 = apply_server_rectification_answers(
            &session,
            &[
                ValidatedRectificationAnswer {
                    question_id: "Q1".to_string(),
                    option_id: "Q1_NA".to_string(),
                },
                ValidatedRectificationAnswer {
                    question_id: "Q2".to_string(),
                    option_id: "Q2_A".to_string(),
                },
            ],
        )
        .expect("apply 2 answers");
        assert_eq!(state_2.status, RectificationStatus::Locked);

        let axis_map = HashMap::new();
        let payload_2 = build_server_rectification_payload(
            &state_2,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            None,
            false,
        )
        .expect("payload 2");
        assert_eq!(payload_2.status, "IN_PROGRESS", "1 NA + 1 substantive = 1 trace -> must not lock");
        assert_eq!(
            payload_2.next_question.as_ref().map(|q| q.id.as_str()),
            Some("Q3"),
            "must offer Q3 for corroboration"
        );

        // User answers Q3 -> MUST be applied (previously dropped by answers.len() >= 2 break!)
        let state_3 = apply_server_rectification_answers(
            &session,
            &[
                ValidatedRectificationAnswer {
                    question_id: "Q1".to_string(),
                    option_id: "Q1_NA".to_string(),
                },
                ValidatedRectificationAnswer {
                    question_id: "Q2".to_string(),
                    option_id: "Q2_A".to_string(),
                },
                ValidatedRectificationAnswer {
                    question_id: "Q3".to_string(),
                    option_id: "Q3_A".to_string(),
                },
            ],
        )
        .expect("apply 3 answers");
        assert_eq!(state_3.answers.len(), 3, "3rd answer must not be dropped");

        let payload_3 = build_server_rectification_payload(
            &state_3,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            None,
            false,
        )
        .expect("payload 3");
        assert_eq!(payload_3.status, "LOCKED", "2 substantive answers after NA should lock");
        assert_eq!(payload_3.top_branch_index, 3);
    }

    #[test]
    fn exhausted_bank_while_held_in_progress_transitions_to_invariant_intersection() {
        // Bank has only 1 question, max_questions = 5, 1 answer reaches raw Locked
        // with only 1 substantive trace -> no more eligible questions -> INVARIANT_INTERSECTION
        let bank = vec![make_synthetic_question(
            "Q1",
            RectificationCategory::KinshipTopology,
            &[3],
            &[5],
        )];
        let mut prior = vec![1.0; 12];
        prior[3] = 100.0;
        prior[4] = 100.0;
        prior[5] = 100.0;
        let init_state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(20.0),
            },
        ))
        .expect("init state");
        let init_h = init_state.entropy_millibits;
        let session = RectificationSession {
            state: init_state,
            compiled_bank: bank.clone(),
            chart_features: vec![],
        };
        let state_1 = apply_server_rectification_answers(
            &session,
            &[ValidatedRectificationAnswer {
                question_id: "Q1".to_string(),
                option_id: "Q1_A".to_string(),
            }],
        )
        .expect("apply 1 answer");

        let axis_map = HashMap::new();
        let payload = build_server_rectification_payload(
            &state_1,
            init_h,
            false,
            None,
            0,
            &bank,
            &axis_map,
            BirthTimeCertaintyMode::TimeWindow,
            false,
            None,
            None,
            None,
            false,
        )
        .expect("payload");
        assert_eq!(
            payload.status, "INVARIANT_INTERSECTION",
            "must not stall in IN_PROGRESS when no eligible questions remain"
        );
        assert!(payload.next_question.is_none());
        assert!(payload.is_inconclusive);
    }

    #[test]
    fn diversity_bonus_never_elevates_zero_information_question_over_informative_one() {
        // Flat zero-info question in unasked category
        let mut flat_mat = BTreeMap::new();
        flat_mat.insert("Q_FLAT_A".to_string(), LikelihoodRow::Array(vec![460_000.0; 12]));
        flat_mat.insert("Q_FLAT_B".to_string(), LikelihoodRow::Array(vec![460_000.0; 12]));
        flat_mat.insert("Q_FLAT_NA".to_string(), LikelihoodRow::Array(vec![80_000.0; 12]));
        let q_flat = RectificationQuestion {
            id: "Q_FLAT".to_string(),
            category: RectificationCategory::SomaticMedical,
            age_cohort: None,
            min_age: Some(18.0),
            max_age: None,
            prompt_vi: "Flat question".to_string(),
            options: vec![
                RectificationOption { id: "Q_FLAT_A".to_string(), label_vi: "A".to_string() },
                RectificationOption { id: "Q_FLAT_B".to_string(), label_vi: "B".to_string() },
                RectificationOption { id: "Q_FLAT_NA".to_string(), label_vi: "NA".to_string() },
            ],
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(flat_mat),
            chart_predicates: None,
        };

        // Mildly informative question in already-asked category (KinshipTopology)
        let mut info_mat = BTreeMap::new();
        let mut row_a = vec![460_000.0; 12];
        let mut row_b = vec![460_000.0; 12];
        row_a[3] = 560_000.0;
        row_b[3] = 360_000.0;
        row_a[5] = 360_000.0;
        row_b[5] = 560_000.0;
        info_mat.insert("Q_INFO_A".to_string(), LikelihoodRow::Array(row_a));
        info_mat.insert("Q_INFO_B".to_string(), LikelihoodRow::Array(row_b));
        info_mat.insert("Q_INFO_NA".to_string(), LikelihoodRow::Array(vec![80_000.0; 12]));
        let q_info = RectificationQuestion {
            id: "Q_INFO".to_string(),
            category: RectificationCategory::KinshipTopology,
            age_cohort: None,
            min_age: Some(18.0),
            max_age: None,
            prompt_vi: "Informative question".to_string(),
            options: vec![
                RectificationOption { id: "Q_INFO_A".to_string(), label_vi: "A".to_string() },
                RectificationOption { id: "Q_INFO_B".to_string(), label_vi: "B".to_string() },
                RectificationOption { id: "Q_INFO_NA".to_string(), label_vi: "NA".to_string() },
            ],
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(info_mat),
            chart_predicates: None,
        };

        let q_asked = make_synthetic_question("Q_ASKED", RectificationCategory::KinshipTopology, &[3], &[5]);
        let bank = vec![q_asked, q_flat, q_info];

        let mut prior = vec![1.0; 12];
        prior[3] = 100.0;
        prior[5] = 100.0;
        let state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(20.0),
            },
        ))
        .expect("init state");
        let state = answer_question(&state, "Q_ASKED", "Q_ASKED_NA", &bank).expect("apply neutral answer");

        let selected = select_next_question_with_disambiguation(&state, &bank)
            .expect("select next")
            .expect("some question");
        assert_eq!(
            selected.question_id, "Q_INFO",
            "zero-info question in unasked category must not beat an informative question"
        );
    }

    #[test]
    fn repeated_answer_from_prior_session_state_is_rejected() {
        let bank = vec![
            make_synthetic_question("Q1", RectificationCategory::KinshipTopology, &[3], &[5]),
            make_synthetic_question("Q2", RectificationCategory::SomaticMedical, &[3], &[5]),
        ];
        let mut prior = vec![1.0; 12];
        prior[3] = 100.0;
        prior[5] = 100.0;
        let init_state = create_initial_rectification_state(Some(
            &sovana_solver::types::InitRectificationOptions {
                candidate_branches: Some((0..12).collect()),
                prior_weights: Some(sovana_solver::types::PriorWeightsInput::Array(prior)),
                max_questions: Some(5),
                user_age: Some(20.0),
            },
        ))
        .expect("init state");
        let session_0 = RectificationSession {
            state: init_state,
            compiled_bank: bank.clone(),
            chart_features: vec![],
        };
        let state_1 = apply_server_rectification_answers(
            &session_0,
            &[ValidatedRectificationAnswer {
                question_id: "Q1".to_string(),
                option_id: "Q1_A".to_string(),
            }],
        )
        .expect("first answer succeeds");

        let session_1 = RectificationSession {
            state: state_1,
            compiled_bank: bank,
            chart_features: vec![],
        };
        let err = apply_server_rectification_answers(
            &session_1,
            &[ValidatedRectificationAnswer {
                question_id: "Q1".to_string(),
                option_id: "Q1_A".to_string(),
            }],
        )
        .expect_err("re-submitting already answered Q1 must be rejected");
        assert!(err.contains("Q1"), "error should mention Q1, got: {err}");
    }

    #[test]
    fn tempering_preserves_na_weights_exactly_and_sums_to_one_million() {
        let mut q = make_synthetic_question("Q_TEMP", RectificationCategory::KinshipTopology, &[3], &[5]);
        // Enable chart_predicates so tempering runs on this question
        q.chart_predicates = Some(BTreeMap::new());
        let orig_na: Vec<i64> = (0..12)
            .map(|b| get_option_likelihood_row(&q, "Q_TEMP_NA", 4)[b])
            .collect();
        let mut bank = vec![q];
        temper_compiled_bank_likelihoods(&mut bank).expect("temper");
        let tempered = &bank[0];
        let row_na = get_option_likelihood_row(tempered, "Q_TEMP_NA", 4);
        for b in 0..12 {
            assert_eq!(row_na[b], orig_na[b], "NA weight at branch {b} must be preserved exactly");
            let col_sum: i64 = tempered
                .options
                .iter()
                .enumerate()
                .map(|(idx, opt)| get_option_likelihood_row(tempered, &opt.id, idx)[b])
                .sum();
            assert_eq!(
                col_sum,
                1_000_000,
                "column {b} must sum to exact 1_000_000"
            );
        }
    }

    #[test]
    fn tempering_preserves_na_weights_for_six_substantive_options() {
        let mut matrix: BTreeMap<String, sovana_solver::types::LikelihoodRow> = BTreeMap::new();
        matrix.insert(
            "Q6_NA".to_string(),
            sovana_solver::types::LikelihoodRow::Array(vec![80_000.0; 12]),
        );
        for opt in ["Q6_A", "Q6_B", "Q6_C", "Q6_D", "Q6_E"] {
            matrix.insert(
                opt.to_string(),
                sovana_solver::types::LikelihoodRow::Array(vec![40_000.0; 12]),
            );
        }
        matrix.insert(
            "Q6_F".to_string(),
            sovana_solver::types::LikelihoodRow::Array(vec![720_000.0; 12]),
        );
        let q = RectificationQuestion {
            id: "Q6".to_string(),
            category: RectificationCategory::KinshipTopology,
            prompt_vi: "6-option NA preservation".to_string(),
            age_cohort: None,
            min_age: None,
            max_age: None,
            chart_predicates: Some(BTreeMap::new()),
            options: ["Q6_NA", "Q6_A", "Q6_B", "Q6_C", "Q6_D", "Q6_E", "Q6_F"]
                .iter()
                .map(|id| sovana_solver::types::RectificationOption {
                    id: (*id).to_string(),
                    label_vi: (*id).to_string(),
                })
                .collect(),
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(matrix),
        };
        let mut bank = vec![q];
        temper_compiled_bank_likelihoods(&mut bank).expect("temper 6-option question");
        let tempered = &bank[0];
        let row_na = get_option_likelihood_row(tempered, "Q6_NA", 0);
        for (b, &na_val) in row_na.iter().enumerate() {
            assert_eq!(na_val, 80_000, "NA weight at branch {b} must stay exact 80_000");
            let col_sum: i64 = tempered
                .options
                .iter()
                .enumerate()
                .map(|(idx, opt)| get_option_likelihood_row(tempered, &opt.id, idx)[b])
                .sum();
            assert_eq!(col_sum, 1_000_000, "column {b} must sum to exact 1_000_000");
        }
    }

    #[test]
    fn tempering_preserves_positive_floor_under_tiny_substantive_budget() {
        let mut matrix: BTreeMap<String, sovana_solver::types::LikelihoodRow> = BTreeMap::new();
        matrix.insert(
            "QT_NA".to_string(),
            sovana_solver::types::LikelihoodRow::Array(vec![999_996.0; 12]),
        );
        matrix.insert(
            "QT_A".to_string(),
            sovana_solver::types::LikelihoodRow::Array(vec![1_000.0; 12]),
        );
        for opt in ["QT_B", "QT_C", "QT_D"] {
            matrix.insert(
                opt.to_string(),
                sovana_solver::types::LikelihoodRow::Array(vec![1.0; 12]),
            );
        }
        let q = RectificationQuestion {
            id: "QT".to_string(),
            category: RectificationCategory::KinshipTopology,
            prompt_vi: "tiny substantive budget".to_string(),
            age_cohort: None,
            min_age: None,
            max_age: None,
            chart_predicates: Some(BTreeMap::new()),
            options: ["QT_NA", "QT_A", "QT_B", "QT_C", "QT_D"]
                .iter()
                .map(|id| sovana_solver::types::RectificationOption {
                    id: (*id).to_string(),
                    label_vi: (*id).to_string(),
                })
                .collect(),
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(matrix),
        };
        let mut bank = vec![q];
        temper_compiled_bank_likelihoods(&mut bank).expect("temper tiny budget question");
        let tempered = &bank[0];
        let row_na = get_option_likelihood_row(tempered, "QT_NA", 0);
        for (b, &na_val) in row_na.iter().enumerate() {
            assert_eq!(na_val, 999_996);
            let mut col_sum = 0i64;
            for (idx, opt) in tempered.options.iter().enumerate() {
                let v = get_option_likelihood_row(tempered, &opt.id, idx)[b];
                assert!(v >= 1, "option {} at branch {b} must stay >= 1, got {v}", opt.id);
                col_sum += v;
            }
            assert_eq!(col_sum, 1_000_000);
        }
    }
}
