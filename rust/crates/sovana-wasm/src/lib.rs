//! Server-side Node 22 / Vercel WASM bindings for SOVANA East + Solver.
//! Built ONLY for `--target nodejs` server-side execution (`api/_lib/` & `sovana-mcp`),
//! never shipped to client browsers.

pub mod core;
pub mod mcp_dispatch;

pub use core::{
    EastSpecBuffers, SovanaEngineCore, SovanaWestEngineCore, canonical_json_str,
    cast_qimen_chart_from_temporal_str, delta_t_seconds_val, meeus_eot_seconds_val,
    sha256_canonical_str,
};
pub use mcp_dispatch::MCP_TOOL_DEFINITIONS_JSON;

use wasm_bindgen::prelude::*;

fn to_js_err(err: String) -> JsError {
    JsError::new(&err)
}

#[wasm_bindgen(js_name = "canonicalJson")]
pub fn canonical_json_wasm(input_json: &str) -> Result<String, JsError> {
    canonical_json_str(input_json).map_err(to_js_err)
}

#[wasm_bindgen(js_name = "sha256Canonical")]
pub fn sha256_canonical_wasm(input_json: &str) -> Result<String, JsError> {
    sha256_canonical_str(input_json).map_err(to_js_err)
}

#[wasm_bindgen(js_name = "castQimenChartFromTemporal")]
pub fn cast_qimen_chart_from_temporal_wasm(temporal_json: &str) -> Result<String, JsError> {
    cast_qimen_chart_from_temporal_str(temporal_json).map_err(to_js_err)
}

#[wasm_bindgen(js_name = "mcpToolDefinitionsJson")]
pub fn mcp_tool_definitions_json_wasm() -> String {
    MCP_TOOL_DEFINITIONS_JSON.to_string()
}

#[wasm_bindgen(js_name = "deltaTSeconds")]
pub fn delta_t_seconds_wasm(decimal_year: f64) -> f64 {
    delta_t_seconds_val(decimal_year)
}

#[wasm_bindgen(js_name = "meeusEquationOfTimeSeconds")]
pub fn meeus_equation_of_time_seconds_wasm(unix_ms: f64) -> f64 {
    meeus_eot_seconds_val(unix_ms as i64)
}

#[wasm_bindgen]
pub struct SovanaWasmEngine {
    inner: SovanaEngineCore,
}

#[wasm_bindgen]
impl SovanaWasmEngine {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ephemeris_bin: &[u8],
        geo_json: &[u8],
        tz_regimes_json: &[u8],
        electional_json: &[u8],
        nam_phai_json: &[u8],
        toan_thu_json: &[u8],
        bac_phai_json: &[u8],
        bazi_json: &[u8],
        liuyao_json: &[u8],
        patterns_json: &[u8],
        sample_rules_json: &[u8],
        terminology_json: &[u8],
        rectification_questions_json: &[u8],
    ) -> Result<SovanaWasmEngine, JsError> {
        let bufs = EastSpecBuffers {
            ephemeris_bin,
            geo_json,
            tz_regimes_json,
            electional_json,
            nam_phai_json,
            toan_thu_json,
            bac_phai_json,
            bazi_json,
            liuyao_json,
            patterns_json,
            sample_rules_json,
            terminology_json,
            rectification_questions_json,
        };
        let inner = SovanaEngineCore::from_buffers(&bufs).map_err(to_js_err)?;
        Ok(Self { inner })
    }

    #[wasm_bindgen(js_name = "engineInfoJson")]
    pub fn engine_info_json(&self) -> Result<String, JsError> {
        self.inner.engine_info_json().map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "canonicalJson")]
    pub fn canonical_json(&self, input_json: &str) -> Result<String, JsError> {
        canonical_json_str(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "sha256Canonical")]
    pub fn sha256_canonical(&self, input_json: &str) -> Result<String, JsError> {
        sha256_canonical_str(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "resolveLocation")]
    pub fn resolve_location(&self, query_json: &str) -> Result<String, JsError> {
        self.inner.resolve_location(query_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "map63To34")]
    pub fn map_63_to_34(&self, code_or_name: &str) -> Result<String, JsError> {
        self.inner.map_63_to_34(code_or_name).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "map34To63")]
    pub fn map_34_to_63(&self, id_or_name: &str) -> Result<String, JsError> {
        self.inner.map_34_to_63(id_or_name).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "listProvinces34")]
    pub fn list_provinces_34(&self) -> Result<String, JsError> {
        self.inner.list_provinces_34().map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "listProvinces63")]
    pub fn list_provinces_63(&self) -> Result<String, JsError> {
        self.inner.list_provinces_63().map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "resolveHistoricalTimezone")]
    pub fn resolve_historical_timezone(&self, query_json: &str) -> Result<String, JsError> {
        self.inner
            .resolve_historical_timezone(query_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeTrueSolarTime")]
    pub fn compute_true_solar_time(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_true_solar_time(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "solarToLunar")]
    pub fn solar_to_lunar(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.solar_to_lunar(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "lunarToSolar")]
    pub fn lunar_to_solar(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.lunar_to_solar(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "getLunarYearLeapInfo")]
    pub fn get_lunar_year_leap_info(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .get_lunar_year_leap_info(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeSexagenaryPillars")]
    pub fn compute_sexagenary_pillars(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_sexagenary_pillars(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeMigrationAzimuth")]
    pub fn compute_migration_azimuth(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_migration_azimuth(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "normalizeBirthTemporal")]
    pub fn normalize_birth_temporal(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .normalize_birth_temporal(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "convertLunarToSolar")]
    pub fn convert_lunar_to_solar(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .convert_lunar_to_solar(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "evaluateElectionalDay")]
    pub fn evaluate_electional_day(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .evaluate_electional_day(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "findAuspiciousDates")]
    pub fn find_auspicious_dates(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .find_auspicious_dates(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "compileChartIR")]
    pub fn compile_chart_ir(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compile_chart_ir(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castDivinationAtInstant")]
    pub fn cast_divination_at_instant(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .cast_divination_at_instant(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "analyzeZiweiMultiLayerSihua")]
    pub fn analyze_ziwei_multi_layer_sihua(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .analyze_ziwei_multi_layer_sihua(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "detectStructuredPatterns")]
    pub fn detect_structured_patterns(&self, ziwei_chart_json: &str) -> Result<String, JsError> {
        self.inner
            .detect_structured_patterns(ziwei_chart_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "detectDinhTapCuc")]
    pub fn detect_dinh_tap_cuc(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.detect_dinh_tap_cuc(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castZiweiChart")]
    pub fn cast_ziwei_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_ziwei_chart(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castBaziChart")]
    pub fn cast_bazi_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_bazi_chart(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castLiuyaoChart")]
    pub fn cast_liuyao_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_liuyao_chart(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castQimenChart")]
    pub fn cast_qimen_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_qimen_chart(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "deriveMaiHoaLines")]
    pub fn derive_mai_hoa_lines(&self, temporal_json: &str) -> Result<String, JsError> {
        self.inner
            .derive_mai_hoa_lines(temporal_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeEmpiricalForks")]
    pub fn compute_empirical_forks(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_empirical_forks(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "getLuuNguyetStemIndex")]
    pub fn get_luu_nguyet_stem_index(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .get_luu_nguyet_stem_index(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "getLuuThoiStemIndex")]
    pub fn get_luu_thoi_stem_index(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .get_luu_thoi_stem_index(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "evaluateRulesDAG")]
    pub fn evaluate_rules_dag(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.evaluate_rules_dag(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeExpertPalaceScores")]
    pub fn compute_expert_palace_scores(&self, ziwei_chart_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_expert_palace_scores(ziwei_chart_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "evaluateHopBan")]
    pub fn evaluate_hop_ban(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.evaluate_hop_ban(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "createInitialRectificationState")]
    pub fn create_initial_rectification_state(
        &self,
        options_json: &str,
    ) -> Result<String, JsError> {
        self.inner
            .create_initial_rectification_state(options_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "selectNextQuestion")]
    pub fn select_next_question(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .select_next_question(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "answerQuestion")]
    pub fn answer_question(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.answer_question(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "createRectificationSessionFromCharts")]
    pub fn create_rectification_session_from_charts(
        &self,
        input_json: &str,
    ) -> Result<String, JsError> {
        self.inner
            .create_rectification_session_from_charts(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeInvariantIntersection")]
    pub fn compute_invariant_intersection(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_invariant_intersection(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "loadWesternEphemeris")]
    pub fn load_western_ephemeris(&mut self, svneph02_bin: &[u8]) -> Result<(), JsError> {
        self.inner
            .load_western_ephemeris(svneph02_bin)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castWesternNatal")]
    pub fn cast_western_natal(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_western_natal(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeTransits")]
    pub fn compute_transits(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_transits(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeSynastry")]
    pub fn compute_synastry(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_synastry(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeProfections")]
    pub fn compute_profections(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_profections(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "compileJyotishChart")]
    pub fn compile_jyotish_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compile_jyotish_chart(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeSolarReturn")]
    pub fn compute_solar_return(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_solar_return(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeLunarReturn")]
    pub fn compute_lunar_return(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_lunar_return(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "deltaTSeconds")]
    pub fn delta_t_seconds(&self, decimal_year: f64) -> f64 {
        delta_t_seconds_val(decimal_year)
    }

    #[wasm_bindgen(js_name = "meeusEquationOfTimeSeconds")]
    pub fn meeus_equation_of_time_seconds(&self, unix_ms: f64) -> f64 {
        meeus_eot_seconds_val(unix_ms as i64)
    }

    #[wasm_bindgen(js_name = "detectPalaceTuHoa")]
    pub fn detect_palace_tu_hoa(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.detect_palace_tu_hoa(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "buildPhiCungMatrix")]
    pub fn build_phi_cung_matrix(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.build_phi_cung_matrix(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "resolveLaiNhanCung")]
    pub fn resolve_lai_nhan_cung(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.resolve_lai_nhan_cung(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "analyzeLiuyaoFocusTarget")]
    pub fn analyze_liuyao_focus_target(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .analyze_liuyao_focus_target(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeCertaintyPriorWeights")]
    pub fn compute_certainty_prior_weights(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_certainty_prior_weights(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "evalChartPredicate")]
    pub fn eval_chart_predicate(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.eval_chart_predicate(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "extractChartRectificationFeatures")]
    pub fn extract_chart_rectification_features(&self, chart_json: &str) -> Result<String, JsError> {
        self.inner
            .extract_chart_rectification_features(chart_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "validateQuestionBank")]
    pub fn validate_question_bank(&self, bank_json: &str) -> Result<String, JsError> {
        self.inner.validate_question_bank(bank_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "mcpToolDefinitionsJson")]
    pub fn mcp_tool_definitions_json(&self) -> String {
        MCP_TOOL_DEFINITIONS_JSON.to_string()
    }

    #[wasm_bindgen(js_name = "callMcpTool")]
    pub fn call_mcp_tool(&self, tool_name: &str, args_json: &str) -> Result<String, JsError> {
        self.inner
            .call_mcp_tool(tool_name, args_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "vanmenhDispatch")]
    pub fn vanmenh_dispatch(&self, op: &str, payload_json: &str) -> Result<String, JsError> {
        self.inner
            .vanmenh_dispatch(op, payload_json)
            .map_err(to_js_err)
    }
}

/// Lightweight West-only WASM engine requiring only `svneph02_1900_2100.bin` (~40ms cold-start).
#[wasm_bindgen]
pub struct SovanaWestWasmEngine {
    inner: SovanaWestEngineCore,
}

#[wasm_bindgen]
impl SovanaWestWasmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(svneph02_bin: &[u8]) -> Result<SovanaWestWasmEngine, JsError> {
        let inner = SovanaWestEngineCore::from_svneph02(svneph02_bin).map_err(to_js_err)?;
        Ok(Self { inner })
    }

    #[wasm_bindgen(js_name = "engineInfoJson")]
    pub fn engine_info_json(&self) -> Result<String, JsError> {
        self.inner.engine_info_json().map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "castWesternNatal")]
    pub fn cast_western_natal(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.cast_western_natal(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeTransits")]
    pub fn compute_transits(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_transits(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeSynastry")]
    pub fn compute_synastry(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_synastry(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeProfections")]
    pub fn compute_profections(&self, input_json: &str) -> Result<String, JsError> {
        self.inner.compute_profections(input_json).map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "compileJyotishChart")]
    pub fn compile_jyotish_chart(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compile_jyotish_chart(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeSolarReturn")]
    pub fn compute_solar_return(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_solar_return(input_json)
            .map_err(to_js_err)
    }

    #[wasm_bindgen(js_name = "computeLunarReturn")]
    pub fn compute_lunar_return(&self, input_json: &str) -> Result<String, JsError> {
        self.inner
            .compute_lunar_return(input_json)
            .map_err(to_js_err)
    }
}
