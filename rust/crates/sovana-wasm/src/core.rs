//! Pure native-testable JSON engine core wrapping `sovana-geo-time`,
//! `sovana-east`, and `sovana-solver` without `wasm-bindgen` types so every
//! contract is testable both natively (`cargo test`) and under Node 22 WASM.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sovana_east::{
    BaziChartIR, CastDivinationInput, ChartIR, CompileChartInput, EastContext, Gender,
    GengSihuaVariant, LiuyaoFocusRelative, MultiLayerSihuaOptions, NhamSihuaVariant, ZiweiChartIR,
};
use sovana_ephemeris::EphemerisEngine;
use sovana_geo_time::{
    ConvertLunarToSolarInput, EvaluateElectionalDayInput, FindAuspiciousDatesInput,
    GeoTimeContext, LocationQuery, NormalizeBirthInput, NormalizedBirthTemporal,
    canonical_json, canonical_json_value, sha256_hex,
};
use sovana_solver::{
    BirthTimeCertaintyMode, BirthTimeWindow, CreateRectificationSessionOptions, HopBanOptions,
    InitRectificationOptions, InvariantProbsOrState, IsomorphicContextFilter, PriorWeightsInput,
    RectificationQuestion, RectificationState, RuleIR, SolverContext, SolverReportIR,
    compute_expert_palace_scores, compute_invariant_intersection_plain,
    create_initial_rectification_state,
};
use sovana_west::{
    BirthMomentInput, JyotishChartRequest, NatalRequest, SynastryRequest, TransitsRequest,
    WestChartOptions, cast_western_natal as west_cast_natal,
    compile_jyotish_chart as west_compile_jyotish_chart,
    compute_profections as west_compute_profections, compute_synastry as west_compute_synastry,
    compute_transits as west_compute_transits,
};

/// All 13 binary/JSON spec slices needed to initialize `SovanaEngineCore`.
pub struct EastSpecBuffers<'a> {
    pub ephemeris_bin: &'a [u8],
    pub geo_json: &'a [u8],
    pub tz_regimes_json: &'a [u8],
    pub electional_json: &'a [u8],
    pub nam_phai_json: &'a [u8],
    pub toan_thu_json: &'a [u8],
    pub bac_phai_json: &'a [u8],
    pub bazi_json: &'a [u8],
    pub liuyao_json: &'a [u8],
    pub patterns_json: &'a [u8],
    pub sample_rules_json: &'a [u8],
    pub terminology_json: &'a [u8],
    pub rectification_questions_json: &'a [u8],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInfo<'a> {
    engine: &'a str,
    version: &'a str,
    runtime: &'a str,
    silos: [&'a str; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompileChartJsonInput {
    #[serde(default)]
    temporal: Option<NormalizedBirthTemporal>,
    #[serde(default)]
    birth: Option<NormalizeBirthInput>,
    gender: Gender,
    #[serde(default)]
    target_year: Option<i32>,
    #[serde(default)]
    liuyao_lines: Option<Vec<u8>>,
    #[serde(default)]
    liuyao_focus_relative: Option<LiuyaoFocusRelative>,
    #[serde(default)]
    cast_mai_hoa: bool,
    #[serde(default)]
    include_bac_phai_phi_tinh: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct MultiLayerSihuaOptionsJson {
    #[serde(default)]
    geng_variant: Option<GengSihuaVariant>,
    #[serde(default)]
    nham_variant: Option<NhamSihuaVariant>,
    #[serde(default)]
    target_year: Option<i32>,
    #[serde(default)]
    inquiry_day_stem_index: Option<i64>,
    #[serde(default)]
    inquiry_hour_branch: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyzeMultiLayerInput {
    chart: ZiweiChartIR,
    temporal: NormalizedBirthTemporal,
    #[serde(default)]
    options: Option<MultiLayerSihuaOptionsJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetectDinhTapInput {
    chart: ZiweiChartIR,
    lunar_birth_year: i32,
    #[serde(default)]
    target_year: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvaluateDagInput {
    chart: ChartIR,
    #[serde(default)]
    rules: Option<Vec<RuleIR>>,
    #[serde(default)]
    context_filter: Option<IsomorphicContextFilter>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct HopBanOptionsJson {
    #[serde(default)]
    silo: Option<sovana_east::ZiweiSilo>,
    #[serde(default)]
    target_year: Option<i32>,
    #[serde(default)]
    label_a: Option<String>,
    #[serde(default)]
    label_b: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EvaluateHopBanInput {
    chart_a: ChartIR,
    chart_b: ChartIR,
    #[serde(default)]
    options: Option<HopBanOptionsJson>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct InitRectificationOptionsJson {
    #[serde(default)]
    candidate_branches: Option<Vec<i64>>,
    #[serde(default)]
    prior_weights: Option<PriorWeightsInput>,
    #[serde(default)]
    max_questions: Option<usize>,
    #[serde(default)]
    user_age: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SelectNextQuestionInput {
    state: RectificationState,
    #[serde(default)]
    question_bank: Option<Vec<RectificationQuestion>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnswerQuestionInput {
    state: RectificationState,
    question_id: String,
    answer_value: String,
    #[serde(default)]
    question_bank: Option<Vec<RectificationQuestion>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CreateSessionOptionsJson {
    #[serde(default)]
    mode: Option<BirthTimeCertaintyMode>,
    #[serde(default)]
    birth_time_window: Option<BirthTimeWindow>,
    #[serde(default)]
    ambiguous_branches: Option<Vec<i64>>,
    #[serde(default)]
    center_branch: Option<i64>,
    #[serde(default)]
    max_questions: Option<usize>,
    #[serde(default)]
    user_age: Option<f64>,
    #[serde(default)]
    question_bank: Option<Vec<RectificationQuestion>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateSessionFromChartsInput {
    candidate_charts: Vec<ChartIR>,
    #[serde(default)]
    options: Option<CreateSessionOptionsJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComputeInvariantIntersectionInput {
    candidate_reports: Vec<SolverReportIR>,
    bazi: BaziChartIR,
    #[serde(default)]
    state: Option<RectificationState>,
    #[serde(default)]
    probs: Option<Vec<i64>>,
}

pub fn canonical_json_str(input_json: &str) -> Result<String, String> {
    let val: Value =
        serde_json::from_str(input_json).map_err(|e| format!("Invalid JSON input: {e}"))?;
    canonical_json_value(&val)
}

pub fn sha256_canonical_str(input_json: &str) -> Result<String, String> {
    let canon = canonical_json_str(input_json)?;
    Ok(sha256_hex(&canon))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ComputeProfectionsInput {
    birth: BirthMomentInput,
    target_age: u32,
    #[serde(default)]
    options: Option<WestChartOptions>,
}

/// Pure synchronous in-memory SOVANA East + Solver + Western ephemeris engine.
pub struct SovanaEngineCore {
    pub geo: GeoTimeContext,
    pub east: EastContext,
    pub solver: SolverContext,
    pub ephemeris: EphemerisEngine<'static>,
}

impl SovanaEngineCore {
    /// Construct from borrowed `&[u8]` buffers.
    pub fn from_buffers(bufs: &EastSpecBuffers<'_>) -> Result<Self, String> {
        let geo = GeoTimeContext::from_bytes(
            bufs.ephemeris_bin,
            bufs.geo_json,
            bufs.tz_regimes_json,
            bufs.electional_json,
        )?;
        let east = EastContext::from_bytes(
            bufs.nam_phai_json,
            bufs.toan_thu_json,
            bufs.bac_phai_json,
            bufs.bazi_json,
            bufs.liuyao_json,
            bufs.patterns_json,
        )?;
        let solver = SolverContext::from_bytes(
            bufs.sample_rules_json,
            bufs.terminology_json,
            bufs.rectification_questions_json,
        )?;
        Ok(Self {
            geo,
            east,
            solver,
            ephemeris: EphemerisEngine::fallback_only(),
        })
    }

    /// Load compact `SVNEPH02` (`1900..2100`) binary into the Western astrology engine.
    pub fn load_western_ephemeris(&mut self, svneph02_bin: &[u8]) -> Result<(), String> {
        self.ephemeris = EphemerisEngine::from_svneph02_owned(svneph02_bin.to_vec())
            .map_err(|e| format!("Failed to load SVNEPH02 binary: {e}"))?;
        Ok(())
    }

    pub fn engine_info_json(&self) -> Result<String, String> {
        canonical_json(&EngineInfo {
            engine: "sovana-wasm",
            version: env!("CARGO_PKG_VERSION"),
            runtime: "server-only-wasm",
            silos: ["nam-phai", "toan-thu", "bac-phai-phi-tinh"],
        })
    }

    pub fn resolve_location(&self, query_json: &str) -> Result<String, String> {
        let query: LocationQuery = serde_json::from_str(query_json)
            .map_err(|e| format!("Invalid resolveLocation JSON: {e}"))?;
        let out = self.geo.resolve_location(&query)?;
        canonical_json(&out)
    }

    pub fn map_63_to_34(&self, code_or_name: &str) -> Result<String, String> {
        let out = self.geo.map_63_to_34(code_or_name)?;
        canonical_json(out)
    }

    pub fn map_34_to_63(&self, id_or_name: &str) -> Result<String, String> {
        let out = self.geo.map_34_to_63(id_or_name)?;
        canonical_json(&out)
    }

    pub fn normalize_birth_temporal(&self, input_json: &str) -> Result<String, String> {
        let input: NormalizeBirthInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid normalizeBirthTemporal JSON: {e}"))?;
        let out = self.geo.normalize_birth_temporal(&input)?;
        canonical_json(&out)
    }

    pub fn convert_lunar_to_solar(&self, input_json: &str) -> Result<String, String> {
        let input: ConvertLunarToSolarInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid convertLunarToSolar JSON: {e}"))?;
        let out = self.geo.convert_lunar_to_solar(&input)?;
        canonical_json(&out)
    }

    pub fn evaluate_electional_day(&self, input_json: &str) -> Result<String, String> {
        let input: EvaluateElectionalDayInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid evaluateElectionalDay JSON: {e}"))?;
        let out = self.geo.evaluate_electional_day(&input)?;
        canonical_json(&out)
    }

    pub fn find_auspicious_dates(&self, input_json: &str) -> Result<String, String> {
        let input: FindAuspiciousDatesInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid findAuspiciousDates JSON: {e}"))?;
        let out = self.geo.find_auspicious_dates(&input)?;
        canonical_json(&out)
    }

    pub fn compile_chart_ir(&self, input_json: &str) -> Result<String, String> {
        let input: CompileChartJsonInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid compileChartIR JSON: {e}"))?;
        let resolved_temporal;
        let temporal = match input.temporal {
            Some(ref t) => t,
            None => match input.birth {
                Some(ref b) => {
                    resolved_temporal = self.geo.normalize_birth_temporal(b)?;
                    &resolved_temporal
                }
                None => {
                    return Err("compileChartIR requires either 'temporal' or 'birth'".to_string());
                }
            },
        };
        let out = self.east.compile_chart_ir(
            &self.geo,
            &CompileChartInput {
                temporal,
                gender: input.gender,
                target_year: input.target_year,
                liuyao_lines: input.liuyao_lines.as_deref(),
                liuyao_focus_relative: input.liuyao_focus_relative,
                cast_mai_hoa: input.cast_mai_hoa,
                include_bac_phai_phi_tinh: input.include_bac_phai_phi_tinh,
            },
        )?;
        canonical_json(&out)
    }

    pub fn cast_divination_at_instant(&self, input_json: &str) -> Result<String, String> {
        let input: CastDivinationInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid castDivinationAtInstant JSON: {e}"))?;
        let out = self.east.cast_divination_at_instant(&self.geo, &input)?;
        canonical_json(&out)
    }

    pub fn analyze_ziwei_multi_layer_sihua(&self, input_json: &str) -> Result<String, String> {
        let input: AnalyzeMultiLayerInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid analyzeZiweiMultiLayerSihua JSON: {e}"))?;
        let opts = input.options.map(|o| MultiLayerSihuaOptions {
            geng_variant: o.geng_variant,
            nham_variant: o.nham_variant,
            target_year: o.target_year,
            inquiry_day_stem_index: o.inquiry_day_stem_index,
            inquiry_hour_branch: o.inquiry_hour_branch,
        });
        let out = self.east.analyze_ziwei_multi_layer_sihua(
            &input.chart,
            &input.temporal,
            opts.as_ref(),
        );
        canonical_json(&out)
    }

    pub fn detect_structured_patterns(&self, ziwei_chart_json: &str) -> Result<String, String> {
        let chart: ZiweiChartIR = serde_json::from_str(ziwei_chart_json)
            .map_err(|e| format!("Invalid ZiweiChartIR JSON: {e}"))?;
        let out = self.east.detect_structured_patterns(&chart);
        canonical_json(&out)
    }

    pub fn detect_dinh_tap_cuc(&self, input_json: &str) -> Result<String, String> {
        let input: DetectDinhTapInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid detectDinhTapCuc JSON: {e}"))?;
        let out =
            self.east
                .detect_dinh_tap_cuc(&input.chart, input.lunar_birth_year, input.target_year);
        canonical_json(&out)
    }

    pub fn evaluate_rules_dag(&self, input_json: &str) -> Result<String, String> {
        let input: EvaluateDagInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid evaluateRulesDAG JSON: {e}"))?;
        let out = self.solver.evaluate_rules_dag(
            &self.east,
            &input.chart,
            input.rules.as_deref(),
            input.context_filter.as_ref(),
        )?;
        canonical_json(&out)
    }

    pub fn compute_expert_palace_scores(&self, ziwei_chart_json: &str) -> Result<String, String> {
        let chart: ZiweiChartIR = serde_json::from_str(ziwei_chart_json)
            .map_err(|e| format!("Invalid ZiweiChartIR JSON: {e}"))?;
        let out = compute_expert_palace_scores(&chart);
        canonical_json(&out)
    }

    pub fn evaluate_hop_ban(&self, input_json: &str) -> Result<String, String> {
        let input: EvaluateHopBanInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid evaluateHopBan JSON: {e}"))?;
        let opts = input.options.as_ref().map(|o| HopBanOptions {
            silo: o.silo,
            target_year: o.target_year,
            label_a: o.label_a.as_deref(),
            label_b: o.label_b.as_deref(),
        });
        let out = self.solver.evaluate_hop_ban(
            &self.east,
            &input.chart_a,
            &input.chart_b,
            opts.as_ref(),
        )?;
        canonical_json(&out)
    }

    pub fn create_initial_rectification_state(&self, options_json: &str) -> Result<String, String> {
        let trimmed = options_json.trim();
        let parsed: Option<InitRectificationOptionsJson> =
            if trimmed.is_empty() || trimmed == "null" {
                None
            } else {
                Some(
                    serde_json::from_str(trimmed)
                        .map_err(|e| format!("Invalid createInitialRectificationState JSON: {e}"))?,
                )
            };
        let opts = parsed.map(|o| InitRectificationOptions {
            candidate_branches: o.candidate_branches,
            prior_weights: o.prior_weights,
            max_questions: o.max_questions,
            user_age: o.user_age,
        });
        let out = create_initial_rectification_state(opts.as_ref())?;
        canonical_json(&out)
    }

    pub fn select_next_question(&self, input_json: &str) -> Result<String, String> {
        let input: SelectNextQuestionInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid selectNextQuestion JSON: {e}"))?;
        let out = self
            .solver
            .select_next_question(&input.state, input.question_bank.as_deref())?;
        canonical_json(&out)
    }

    pub fn answer_question(&self, input_json: &str) -> Result<String, String> {
        let input: AnswerQuestionInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid answerQuestion JSON: {e}"))?;
        let out = self.solver.answer_question(
            &input.state,
            &input.question_id,
            &input.answer_value,
            input.question_bank.as_deref(),
        )?;
        canonical_json(&out)
    }

    pub fn create_rectification_session_from_charts(
        &self,
        input_json: &str,
    ) -> Result<String, String> {
        let input: CreateSessionFromChartsInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid createRectificationSessionFromCharts JSON: {e}"))?;
        let opts = input
            .options
            .as_ref()
            .map(|o| CreateRectificationSessionOptions {
                mode: o.mode,
                birth_time_window: o.birth_time_window,
                ambiguous_branches: o.ambiguous_branches.as_deref(),
                center_branch: o.center_branch,
                max_questions: o.max_questions,
                user_age: o.user_age,
                question_bank: o.question_bank.as_deref(),
            });
        let out = self.solver.create_rectification_session_from_charts(
            &self.east,
            &input.candidate_charts,
            opts.as_ref(),
        )?;
        canonical_json(&out)
    }

    pub fn compute_invariant_intersection(&self, input_json: &str) -> Result<String, String> {
        let input: ComputeInvariantIntersectionInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeInvariantIntersection JSON: {e}"))?;
        let mode = match (&input.state, &input.probs) {
            (Some(st), _) => InvariantProbsOrState::State(st),
            (None, Some(p)) => InvariantProbsOrState::Probs(p),
            (None, None) => InvariantProbsOrState::None,
        };
        let out =
            compute_invariant_intersection_plain(&input.candidate_reports, &input.bazi, mode);
        canonical_json(&out)
    }

    pub fn cast_western_natal(&self, input_json: &str) -> Result<String, String> {
        let req: NatalRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid castWesternNatal JSON: {e}"))?;
        let out = west_cast_natal(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_transits(&self, input_json: &str) -> Result<String, String> {
        let req: TransitsRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeTransits JSON: {e}"))?;
        let out = west_compute_transits(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_synastry(&self, input_json: &str) -> Result<String, String> {
        let req: SynastryRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeSynastry JSON: {e}"))?;
        let out = west_compute_synastry(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_profections(&self, input_json: &str) -> Result<String, String> {
        let req: ComputeProfectionsInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeProfections JSON: {e}"))?;
        let natal_req = NatalRequest {
            birth: req.birth,
            options: req.options,
        };
        let out = west_compute_profections(&self.ephemeris, &natal_req, req.target_age)
            .map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compile_jyotish_chart(&self, input_json: &str) -> Result<String, String> {
        let req: JyotishChartRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid compileJyotishChart JSON: {e}"))?;
        let out = west_compile_jyotish_chart(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }
}

/// Lightweight West-only in-memory engine holding only `SVNEPH02` ephemeris for fast serverless cold starts.
pub struct SovanaWestEngineCore {
    pub ephemeris: EphemerisEngine<'static>,
}

impl SovanaWestEngineCore {
    pub fn from_svneph02(svneph02_bin: &[u8]) -> Result<Self, String> {
        let ephemeris = EphemerisEngine::from_svneph02_owned(svneph02_bin.to_vec())
            .map_err(|e| format!("Failed to load SVNEPH02 binary: {e}"))?;
        Ok(Self { ephemeris })
    }

    pub fn engine_info_json(&self) -> Result<String, String> {
        canonical_json(&serde_json::json!({
            "engine": "sovana-west-wasm",
            "version": env!("CARGO_PKG_VERSION"),
            "runtime": "server-only-wasm",
            "ephemerisSource": "SVNEPH02_JPL_DE440S",
        }))
    }

    pub fn cast_western_natal(&self, input_json: &str) -> Result<String, String> {
        let req: NatalRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid castWesternNatal JSON: {e}"))?;
        let out = west_cast_natal(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_transits(&self, input_json: &str) -> Result<String, String> {
        let req: TransitsRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeTransits JSON: {e}"))?;
        let out = west_compute_transits(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_synastry(&self, input_json: &str) -> Result<String, String> {
        let req: SynastryRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeSynastry JSON: {e}"))?;
        let out = west_compute_synastry(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compute_profections(&self, input_json: &str) -> Result<String, String> {
        let req: ComputeProfectionsInput = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid computeProfections JSON: {e}"))?;
        let natal_req = NatalRequest {
            birth: req.birth,
            options: req.options,
        };
        let out = west_compute_profections(&self.ephemeris, &natal_req, req.target_age)
            .map_err(|e| e.to_string())?;
        canonical_json(&out)
    }

    pub fn compile_jyotish_chart(&self, input_json: &str) -> Result<String, String> {
        let req: JyotishChartRequest = serde_json::from_str(input_json)
            .map_err(|e| format!("Invalid compileJyotishChart JSON: {e}"))?;
        let out = west_compile_jyotish_chart(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        canonical_json(&out)
    }
}
