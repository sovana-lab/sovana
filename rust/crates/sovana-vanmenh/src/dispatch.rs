//! Single unified JSON dispatcher for all `sovana-vanmenh` backend compute ops.
//! Keeps WASM JS-glue minimal while allowing unlimited pure-Rust backend ops inside the single `.wasm`.

use crate::expert_scoring::{
    BaziStrengthInput, EnrichedExpertMonthlyWaveEntry, VanmenhExpertPalaceScore,
    assess_bazi_strength_consistency, compute_annual_transit_summary,
    compute_expert_palace_scores_capped, compute_monthly_fortune_wave, compute_past_three_years,
    detect_tu_huyet_alert, is_rule_consistent_with_bazi_strength, rank_structural_hierarchy,
};
use crate::helpers::{compute_server_thien_thoi, get_star_element, search_server_locations};
use crate::invariant_sanitizer::{
    build_masked_ziwei_sheet, mask_temporal_for_invariant, project_invariant_three_pillar_bazi,
};
use crate::numerology::{
    ConvergenceInput, NumerologyAndConvergenceInput, NumerologyInput,
    build_cross_tradition_convergence, compute_numerology, compute_numerology_and_convergence,
    get_western_solar_sign, normalize_vietnamese_letters, reduce_pythagorean,
};
use crate::rectification_engine::{
    RectBirthInput, ServerRectificationEvidenceTrace, ValidatedRectificationAnswer,
    ValidatedRectificationLifeEvent, adjust_temporal_to_target_shichen, apply_head_to_head_choice,
    apply_life_event_anchors_to_state, apply_server_rectification_answers,
    build_head_to_head_challenge, build_rectification_evidence_trace,
    build_server_rectification_payload, compile_12_candidate_charts_server,
    init_server_rectification_session, normalize_temporal_safe_server,
    resolve_head_to_head_branch_order, score_bazi_hour_pillar_for_life_event,
    score_ziwei_for_life_event, select_next_question_with_disambiguation,
};
use crate::validation_engine::{
    validate_birth_input, validate_calendar_convert_body, validate_chart_bundle_body,
    validate_expert_ask_body, validate_hop_ban_body, validate_location_query,
    validate_rectification_init_body, validate_rectification_step_body, validate_trach_nhat_body,
};
use crate::west_validator::{
    canonicalize_jcs_json, compute_jcs_sha256_json, to_rust_birth_and_options,
    validate_west_natal_request,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sovana_east::EastContext;
use sovana_east::types::{
    BaziStrengthClass, ChartIR, Gender, ZiweiChartIR, ZiweiMultiLayerSihuaIR, ZiweiPalaceIR,
    ZiweiSilo, ZiweiStructuredPatternIR,
};
use sovana_geo_time::{GeoTimeContext, NormalizeBirthInput, NormalizedBirthTemporal};
use sovana_solver::types::{
    BirthTimeCertaintyMode, RectificationQuestion, RectificationSession, RectificationState,
};
use std::collections::HashMap;

fn to_json<T: serde::Serialize>(val: &T) -> Result<String, String> {
    serde_json::to_string(val).map_err(|e| format!("Failed to serialize response: {e}"))
}

fn parse_body_and_now(payload_json: &str) -> Result<(Map<String, Value>, i64), String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct In {
        body: Map<String, Value>,
        #[serde(default)]
        now_ms: i64,
    }
    let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
    Ok((inp.body, inp.now_ms))
}

pub fn dispatch(
    geo: &GeoTimeContext,
    east: &EastContext,
    op: &str,
    payload_json: &str,
) -> Result<String, String> {
    match op {
        // --- Numerology & 3-Tradition Convergence ---
        "numerology.normalizeLetters" => {
            #[derive(Deserialize)]
            struct In {
                #[serde(default)]
                input: Option<String>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&normalize_vietnamese_letters(inp.input.as_deref()))
        }
        "numerology.reducePythagorean" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                n: i64,
                #[serde(default = "default_true")]
                keep_master: bool,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&reduce_pythagorean(inp.n, inp.keep_master))
        }
        "numerology.westernSolarSign" => {
            #[derive(Deserialize)]
            struct In {
                month: u32,
                day: u32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&get_western_solar_sign(inp.month, inp.day))
        }
        "numerology.compute" => {
            let inp: NumerologyInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_numerology(&inp))
        }
        "numerology.convergence" => {
            let inp: ConvergenceInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&build_cross_tradition_convergence(&inp))
        }
        "numerology.computeAndConvergence" => {
            let inp: NumerologyAndConvergenceInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_numerology_and_convergence(&inp))
        }

        // --- Invariant 3-Pillar Sanitizer ---
        "invariant.projectBazi3" => project_invariant_three_pillar_bazi(payload_json, &east.bazi),
        "invariant.maskTemporal" => {
            #[derive(Deserialize)]
            struct In {
                temporal: Value,
                year: i32,
                month: u32,
                day: u32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let t_str = serde_json::to_string(&inp.temporal).map_err(|e| e.to_string())?;
            mask_temporal_for_invariant(&t_str, inp.year, inp.month, inp.day)
        }
        "invariant.maskedZiweiSheet" => build_masked_ziwei_sheet(payload_json),

        // --- Expert Scoring & Hierarchy ---
        "scoring.expertPalaceScores" => {
            let sheet: ZiweiChartIR =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_expert_palace_scores_capped(&sheet))
        }
        "scoring.detectTuHuyetAlert" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                sheet: ZiweiChartIR,
                scores: Vec<VanmenhExpertPalaceScore>,
                #[serde(default)]
                lunar_birth_year: Option<i32>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let res = detect_tu_huyet_alert(east, &inp.sheet, &inp.scores, inp.lunar_birth_year)?;
            to_json(&res)
        }
        "scoring.pastThreeYears" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                temporal: NormalizedBirthTemporal,
                gender: Gender,
                birth_year: i32,
                target_year: i32,
                silo: ZiweiSilo,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let res = compute_past_three_years(
                east,
                &inp.temporal,
                inp.gender,
                inp.birth_year,
                inp.target_year,
                inp.silo,
            )?;
            to_json(&res)
        }
        "scoring.monthlyFortuneWave" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                sheet: ZiweiChartIR,
                temporal: NormalizedBirthTemporal,
                scores: Vec<VanmenhExpertPalaceScore>,
                target_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_monthly_fortune_wave(
                east,
                &inp.sheet,
                &inp.temporal,
                &inp.scores,
                inp.target_year,
            ))
        }
        "scoring.annualTransitSummary" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                sheet: ZiweiChartIR,
                monthly_wave: Vec<EnrichedExpertMonthlyWaveEntry>,
                target_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_annual_transit_summary(
                &inp.sheet,
                &inp.monthly_wave,
                inp.target_year,
            ))
        }
        "scoring.assessBaziStrength" => {
            let bazi: BaziStrengthInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&assess_bazi_strength_consistency(&bazi))
        }
        "scoring.isRuleConsistentWithBaziStrength" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct RuleIn {
                #[serde(default)]
                silo: Option<String>,
                #[serde(default)]
                claim_vi: Option<String>,
                #[serde(default)]
                when: Option<Value>,
            }
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                rule: RuleIn,
                effective_strength_class: BaziStrengthClass,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let ok = is_rule_consistent_with_bazi_strength(
                inp.rule.silo.as_deref(),
                inp.rule.claim_vi.as_deref(),
                inp.rule.when.as_ref(),
                inp.effective_strength_class,
            );
            to_json(&ok)
        }
        "scoring.rankStructuralHierarchy" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                sheet: ZiweiChartIR,
                scores: Vec<VanmenhExpertPalaceScore>,
                patterns: Vec<ZiweiStructuredPatternIR>,
                #[serde(default)]
                focus_palace: Option<ZiweiPalaceIR>,
                #[serde(default)]
                multi_sihua: Option<ZiweiMultiLayerSihuaIR>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&rank_structural_hierarchy(
                &inp.sheet,
                &inp.scores,
                &inp.patterns,
                inp.focus_palace.as_ref(),
                inp.multi_sihua.as_ref(),
            ))
        }

        // --- Helpers (starMetadata, thienThoi, locations) ---
        "helpers.starElement" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                star_name: String,
                #[serde(default)]
                branch_fallback: usize,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&get_star_element(&inp.star_name, inp.branch_fallback))
        }
        "helpers.thienThoi" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                now_ms: i64,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_server_thien_thoi(geo, inp.now_ms))
        }
        "helpers.searchLocations" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                raw_query: String,
                #[serde(default = "default_loc_limit")]
                limit: usize,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&search_server_locations(geo, &inp.raw_query, inp.limit))
        }

        // --- Rectification Engine ---
        "rect.normalizeTemporalSafe" => {
            let inp: RectBirthInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&normalize_temporal_safe_server(geo, &inp)?)
        }
        "rect.adjustTemporal" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                base_input: NormalizeBirthInput,
                base_temporal: NormalizedBirthTemporal,
                target_branch: usize,
                #[serde(default)]
                civil_date_offset_days: i64,
                #[serde(default)]
                force_recompute: bool,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&adjust_temporal_to_target_shichen(
                geo,
                &inp.base_input,
                &inp.base_temporal,
                inp.target_branch,
                inp.civil_date_offset_days,
                inp.force_recompute,
            ))
        }
        "rect.compile12Charts" => {
            let inp: RectBirthInput =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compile_12_candidate_charts_server(geo, east, &inp)?)
        }
        "rect.initSession" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                input: RectBirthInput,
                #[serde(default)]
                candidate_charts: Option<Vec<ChartIR>>,
                #[serde(default)]
                temporal: Option<NormalizedBirthTemporal>,
                question_bank: Vec<RectificationQuestion>,
                user_age: i64,
                #[serde(default)]
                max_questions: Option<usize>,
                #[serde(default)]
                candidate_window_branches: Option<Vec<i64>>,
                #[serde(default)]
                life_events: Option<Vec<ValidatedRectificationLifeEvent>>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let res = init_server_rectification_session(
                geo,
                east,
                &inp.input,
                inp.candidate_charts,
                inp.temporal,
                &inp.question_bank,
                inp.user_age,
                inp.max_questions,
                inp.candidate_window_branches.as_deref(),
                inp.life_events.as_deref(),
            )?;
            to_json(&res)
        }
        "rect.applyAnswers" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                session: RectificationSession,
                answers: Vec<ValidatedRectificationAnswer>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            match apply_server_rectification_answers(&inp.session, &inp.answers) {
                Ok(state) => to_json(&json!({ "ok": true, "state": state })),
                Err(message) => to_json(&json!({ "ok": false, "message": message })),
            }
        }
        "rect.selectNextDisambiguated" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                compiled_bank: Vec<RectificationQuestion>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&select_next_question_with_disambiguation(
                &inp.state,
                &inp.compiled_bank,
            )?)
        }
        "rect.evidenceTrace" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                compiled_bank: Vec<RectificationQuestion>,
                #[serde(default)]
                axis_by_qid: HashMap<String, String>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&build_rectification_evidence_trace(
                &inp.state,
                &inp.compiled_bank,
                &inp.axis_by_qid,
            ))
        }
        "rect.scoreZiweiLifeEvent" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                chart: ChartIR,
                year_branch_index: usize,
                nominal_age: i64,
                category: String,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&score_ziwei_for_life_event(
                &inp.chart,
                inp.year_branch_index,
                inp.nominal_age,
                &inp.category,
            ))
        }
        "rect.scoreBaziLifeEvent" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                chart: ChartIR,
                year_stem_index: usize,
                year_branch_index: usize,
                category: String,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&score_bazi_hour_pillar_for_life_event(
                &inp.chart,
                inp.year_stem_index,
                inp.year_branch_index,
                &inp.category,
            ))
        }
        "rect.applyLifeEvents" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                charts: Vec<ChartIR>,
                life_events: Vec<ValidatedRectificationLifeEvent>,
                birth_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let (state, traces) = apply_life_event_anchors_to_state(
                &inp.state,
                &inp.charts,
                &inp.life_events,
                inp.birth_year,
            )?;
            to_json(&json!({ "state": state, "traces": traces }))
        }
        "rect.headToHeadOrder" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                top1_branch: usize,
                top2_branch: usize,
                birth_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let (a, b) = resolve_head_to_head_branch_order(
                inp.top1_branch,
                inp.top2_branch,
                inp.birth_year,
            );
            to_json(&json!({ "branchA": a, "branchB": b }))
        }
        "rect.buildHeadToHead" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                charts: Vec<ChartIR>,
                birth_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&build_head_to_head_challenge(
                &inp.state,
                &inp.charts,
                inp.birth_year,
            ))
        }
        "rect.applyHeadToHead" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                charts: Vec<ChartIR>,
                birth_year: i32,
                choice: String,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let (state, trace) =
                apply_head_to_head_choice(&inp.state, &inp.charts, inp.birth_year, &inp.choice)?;
            to_json(&json!({ "state": state, "trace": trace }))
        }
        "rect.buildPayload" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                state: RectificationState,
                initial_entropy_millibits: i64,
                hospital_verified: bool,
                manual_locked_branch: Option<usize>,
                birth_input_branch: usize,
                compiled_bank: Vec<RectificationQuestion>,
                #[serde(default)]
                axis_by_qid: HashMap<String, String>,
                #[serde(default)]
                hour_certainty_mode: Option<BirthTimeCertaintyMode>,
                #[serde(default)]
                include_init_metadata: bool,
                #[serde(default)]
                candidate_charts: Option<Vec<ChartIR>>,
                #[serde(default)]
                birth_year: Option<i32>,
                #[serde(default)]
                extra_traces: Option<Vec<ServerRectificationEvidenceTrace>>,
                #[serde(default)]
                head_to_head_applied: bool,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            let res = build_server_rectification_payload(
                &inp.state,
                inp.initial_entropy_millibits,
                inp.hospital_verified,
                inp.manual_locked_branch,
                inp.birth_input_branch,
                &inp.compiled_bank,
                &inp.axis_by_qid,
                inp.hour_certainty_mode
                    .unwrap_or(BirthTimeCertaintyMode::ExactTime),
                inp.include_init_metadata,
                inp.candidate_charts.as_deref(),
                inp.birth_year,
                inp.extra_traces.as_deref(),
                inp.head_to_head_applied,
            )?;
            to_json(&res)
        }

        // --- Validation Engine ---
        "val.locationQuery" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                q: String,
                #[serde(default)]
                limit_raw: Option<String>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&validate_location_query(&inp.q, inp.limit_raw.as_deref()))
        }
        "val.calendarConvert" => {
            let body: Map<String, Value> =
                serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&validate_calendar_convert_body(&body))
        }
        "val.birthInput" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            match validate_birth_input(&body, now_ms) {
                Ok(data) => to_json(&json!({ "ok": true, "data": data })),
                Err(message) => to_json(&json!({ "ok": false, "message": message })),
            }
        }
        "val.chartBundle" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_chart_bundle_body(&body, now_ms))
        }
        "val.rectInit" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_rectification_init_body(&body, now_ms))
        }
        "val.rectStep" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_rectification_step_body(&body, now_ms))
        }
        "val.hopBan" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_hop_ban_body(&body, now_ms))
        }
        "val.expertAsk" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_expert_ask_body(&body, now_ms))
        }
        "val.trachNhat" => {
            let (body, now_ms) = parse_body_and_now(payload_json)?;
            to_json(&validate_trach_nhat_body(geo, &body, now_ms))
        }

        // --- West Validator & JCS ---
        "west.validateNatal" => {
            #[derive(Deserialize)]
            struct In {
                raw: Value,
                label: String,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&validate_west_natal_request(&inp.raw, &inp.label))
        }
        "west.toRustBirthAndOptions" => {
            let req: Value = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&to_rust_birth_and_options(&req)?)
        }
        "west.canonicalizeJcs" => {
            let val: Value = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&canonicalize_jcs_json(&val)?)
        }
        "west.computeJcsSha256" => {
            let val: Value = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&compute_jcs_sha256_json(&val)?)
        }

        // --- QA & Remote MCP Schema Helpers ---
        "qa.classifyIntent" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                question_text: String,
                #[serde(default)]
                explicit_topic: Option<String>,
                default_year: i32,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&crate::qa_helpers::classify_question_intent(
                &inp.question_text,
                inp.explicit_topic.as_deref(),
                inp.default_year,
            ))
        }
        "qa.scanForwardYears" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                temporal: NormalizedBirthTemporal,
                gender: Gender,
                silo: ZiweiSilo,
                start_year: i32,
                span_years: i32,
                target_palace_name: String,
                target_branch_index: usize,
                opp_branch_index: usize,
                tri1_branch_index: usize,
                tri2_branch_index: usize,
                bonus_branches: Vec<usize>,
                dai_han_roadmap: Vec<crate::qa_helpers::DaiHanScoreItem>,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&crate::qa_helpers::scan_forward_years(
                east,
                &inp.temporal,
                inp.gender,
                inp.silo,
                inp.start_year,
                inp.span_years,
                &inp.target_palace_name,
                inp.target_branch_index,
                inp.opp_branch_index,
                inp.tri1_branch_index,
                inp.tri2_branch_index,
                &inp.bonus_branches,
                &inp.dai_han_roadmap,
            )?)
        }
        "helpers.menhCucRelation" => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct In {
                nap_am_vi: String,
                cuc_number: u8,
            }
            let inp: In = serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
            to_json(&crate::qa_helpers::compute_menh_cuc_relation_vi(
                &inp.nap_am_vi,
                inp.cuc_number,
            ))
        }
        "mcp.remoteToolsJson" => Ok(crate::qa_helpers::REMOTE_MCP_TOOLS_JSON.to_string()),

        _ => Err(format!("Unknown sovana-vanmenh op: '{op}'")),
    }
}

fn default_true() -> bool {
    true
}

fn default_loc_limit() -> usize {
    10
}
