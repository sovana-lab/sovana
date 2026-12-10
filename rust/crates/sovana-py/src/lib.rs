//! PyO3 native Python bindings for the SOVANA pure-Rust deterministic engine.
//!
//! Wraps `sovana_wasm::SovanaEngineCore` and `sovana_wasm::SovanaWestEngineCore`
//! over the same canonical JSON contract used by the Node 22 WASM backend.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use sovana_wasm::{
    EastSpecBuffers, SovanaEngineCore, SovanaWestEngineCore, canonical_json_str,
    delta_t_seconds_val, meeus_eot_seconds_val, sha256_canonical_str,
};

fn to_py_err(err: String) -> PyErr {
    PyValueError::new_err(err)
}

#[pyfunction]
pub fn canonical_json(input_json: &str) -> PyResult<String> {
    canonical_json_str(input_json).map_err(to_py_err)
}

#[pyfunction]
pub fn sha256_canonical(input_json: &str) -> PyResult<String> {
    sha256_canonical_str(input_json).map_err(to_py_err)
}

#[pyfunction]
pub fn delta_t_seconds(decimal_year: f64) -> f64 {
    delta_t_seconds_val(decimal_year)
}

#[pyfunction]
pub fn meeus_equation_of_time_seconds(unix_ms: i64) -> f64 {
    meeus_eot_seconds_val(unix_ms)
}

#[pyclass]
pub struct SovanaPyEngine {
    inner: SovanaEngineCore,
}

#[pymethods]
impl SovanaPyEngine {
    #[new]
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
    ) -> PyResult<Self> {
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
        let inner = SovanaEngineCore::from_buffers(&bufs).map_err(to_py_err)?;
        Ok(Self { inner })
    }

    pub fn engine_info_json(&self) -> PyResult<String> {
        self.inner.engine_info_json().map_err(to_py_err)
    }

    pub fn canonical_json(&self, input_json: &str) -> PyResult<String> {
        canonical_json_str(input_json).map_err(to_py_err)
    }

    pub fn sha256_canonical(&self, input_json: &str) -> PyResult<String> {
        sha256_canonical_str(input_json).map_err(to_py_err)
    }

    pub fn resolve_location(&self, query_json: &str) -> PyResult<String> {
        self.inner.resolve_location(query_json).map_err(to_py_err)
    }

    pub fn map_63_to_34(&self, code_or_name: &str) -> PyResult<String> {
        self.inner.map_63_to_34(code_or_name).map_err(to_py_err)
    }

    pub fn map_34_to_63(&self, id_or_name: &str) -> PyResult<String> {
        self.inner.map_34_to_63(id_or_name).map_err(to_py_err)
    }

    pub fn list_provinces_34(&self) -> PyResult<String> {
        self.inner.list_provinces_34().map_err(to_py_err)
    }

    pub fn list_provinces_63(&self) -> PyResult<String> {
        self.inner.list_provinces_63().map_err(to_py_err)
    }

    pub fn resolve_historical_timezone(&self, query_json: &str) -> PyResult<String> {
        self.inner
            .resolve_historical_timezone(query_json)
            .map_err(to_py_err)
    }

    pub fn compute_true_solar_time(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_true_solar_time(input_json)
            .map_err(to_py_err)
    }

    pub fn solar_to_lunar(&self, input_json: &str) -> PyResult<String> {
        self.inner.solar_to_lunar(input_json).map_err(to_py_err)
    }

    pub fn lunar_to_solar(&self, input_json: &str) -> PyResult<String> {
        self.inner.lunar_to_solar(input_json).map_err(to_py_err)
    }

    pub fn get_lunar_year_leap_info(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .get_lunar_year_leap_info(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_sexagenary_pillars(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_sexagenary_pillars(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_migration_azimuth(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_migration_azimuth(input_json)
            .map_err(to_py_err)
    }

    pub fn normalize_birth_temporal(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .normalize_birth_temporal(input_json)
            .map_err(to_py_err)
    }

    pub fn convert_lunar_to_solar(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .convert_lunar_to_solar(input_json)
            .map_err(to_py_err)
    }

    pub fn evaluate_electional_day(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .evaluate_electional_day(input_json)
            .map_err(to_py_err)
    }

    pub fn find_auspicious_dates(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .find_auspicious_dates(input_json)
            .map_err(to_py_err)
    }

    pub fn compile_chart_ir(&self, input_json: &str) -> PyResult<String> {
        self.inner.compile_chart_ir(input_json).map_err(to_py_err)
    }

    pub fn cast_divination_at_instant(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .cast_divination_at_instant(input_json)
            .map_err(to_py_err)
    }

    pub fn analyze_ziwei_multi_layer_sihua(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .analyze_ziwei_multi_layer_sihua(input_json)
            .map_err(to_py_err)
    }

    pub fn detect_structured_patterns(&self, ziwei_chart_json: &str) -> PyResult<String> {
        self.inner
            .detect_structured_patterns(ziwei_chart_json)
            .map_err(to_py_err)
    }

    pub fn detect_dinh_tap_cuc(&self, input_json: &str) -> PyResult<String> {
        self.inner.detect_dinh_tap_cuc(input_json).map_err(to_py_err)
    }

    pub fn cast_ziwei_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_ziwei_chart(input_json).map_err(to_py_err)
    }

    pub fn cast_bazi_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_bazi_chart(input_json).map_err(to_py_err)
    }

    pub fn cast_liuyao_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_liuyao_chart(input_json).map_err(to_py_err)
    }

    pub fn cast_qimen_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_qimen_chart(input_json).map_err(to_py_err)
    }

    pub fn derive_mai_hoa_lines(&self, temporal_json: &str) -> PyResult<String> {
        self.inner
            .derive_mai_hoa_lines(temporal_json)
            .map_err(to_py_err)
    }

    pub fn compute_empirical_forks(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_empirical_forks(input_json)
            .map_err(to_py_err)
    }

    pub fn get_luu_nguyet_stem_index(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .get_luu_nguyet_stem_index(input_json)
            .map_err(to_py_err)
    }

    pub fn get_luu_thoi_stem_index(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .get_luu_thoi_stem_index(input_json)
            .map_err(to_py_err)
    }

    pub fn evaluate_rules_dag(&self, input_json: &str) -> PyResult<String> {
        self.inner.evaluate_rules_dag(input_json).map_err(to_py_err)
    }

    pub fn compute_expert_palace_scores(&self, ziwei_chart_json: &str) -> PyResult<String> {
        self.inner
            .compute_expert_palace_scores(ziwei_chart_json)
            .map_err(to_py_err)
    }

    pub fn evaluate_hop_ban(&self, input_json: &str) -> PyResult<String> {
        self.inner.evaluate_hop_ban(input_json).map_err(to_py_err)
    }

    pub fn create_initial_rectification_state(&self, options_json: &str) -> PyResult<String> {
        self.inner
            .create_initial_rectification_state(options_json)
            .map_err(to_py_err)
    }

    pub fn select_next_question(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .select_next_question(input_json)
            .map_err(to_py_err)
    }

    pub fn answer_question(&self, input_json: &str) -> PyResult<String> {
        self.inner.answer_question(input_json).map_err(to_py_err)
    }

    pub fn create_rectification_session_from_charts(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .create_rectification_session_from_charts(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_invariant_intersection(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_invariant_intersection(input_json)
            .map_err(to_py_err)
    }

    pub fn load_western_ephemeris(&mut self, svneph02_bin: &[u8]) -> PyResult<()> {
        self.inner
            .load_western_ephemeris(svneph02_bin)
            .map_err(to_py_err)
    }

    pub fn cast_western_natal(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_western_natal(input_json).map_err(to_py_err)
    }

    pub fn compute_transits(&self, input_json: &str) -> PyResult<String> {
        self.inner.compute_transits(input_json).map_err(to_py_err)
    }

    pub fn compute_synastry(&self, input_json: &str) -> PyResult<String> {
        self.inner.compute_synastry(input_json).map_err(to_py_err)
    }

    pub fn compute_profections(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_profections(input_json)
            .map_err(to_py_err)
    }

    pub fn compile_jyotish_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compile_jyotish_chart(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_solar_return(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_solar_return(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_lunar_return(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_lunar_return(input_json)
            .map_err(to_py_err)
    }

    pub fn detect_palace_tu_hoa(&self, input_json: &str) -> PyResult<String> {
        self.inner.detect_palace_tu_hoa(input_json).map_err(to_py_err)
    }

    pub fn build_phi_cung_matrix(&self, input_json: &str) -> PyResult<String> {
        self.inner.build_phi_cung_matrix(input_json).map_err(to_py_err)
    }

    pub fn resolve_lai_nhan_cung(&self, input_json: &str) -> PyResult<String> {
        self.inner.resolve_lai_nhan_cung(input_json).map_err(to_py_err)
    }

    pub fn analyze_liuyao_focus_target(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .analyze_liuyao_focus_target(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_certainty_prior_weights(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_certainty_prior_weights(input_json)
            .map_err(to_py_err)
    }

    pub fn eval_chart_predicate(&self, input_json: &str) -> PyResult<String> {
        self.inner.eval_chart_predicate(input_json).map_err(to_py_err)
    }

    pub fn extract_chart_rectification_features(&self, chart_json: &str) -> PyResult<String> {
        self.inner
            .extract_chart_rectification_features(chart_json)
            .map_err(to_py_err)
    }

    pub fn validate_question_bank(&self, bank_json: &str) -> PyResult<String> {
        self.inner.validate_question_bank(bank_json).map_err(to_py_err)
    }
}

/// Lightweight West-only PyO3 engine requiring only `svneph02_1900_2100.bin`.
#[pyclass]
pub struct SovanaWestPyEngine {
    inner: SovanaWestEngineCore,
}

#[pymethods]
impl SovanaWestPyEngine {
    #[new]
    pub fn new(svneph02_bin: &[u8]) -> PyResult<Self> {
        let inner = SovanaWestEngineCore::from_svneph02(svneph02_bin).map_err(to_py_err)?;
        Ok(Self { inner })
    }

    pub fn engine_info_json(&self) -> PyResult<String> {
        self.inner.engine_info_json().map_err(to_py_err)
    }

    pub fn cast_western_natal(&self, input_json: &str) -> PyResult<String> {
        self.inner.cast_western_natal(input_json).map_err(to_py_err)
    }

    pub fn compute_transits(&self, input_json: &str) -> PyResult<String> {
        self.inner.compute_transits(input_json).map_err(to_py_err)
    }

    pub fn compute_synastry(&self, input_json: &str) -> PyResult<String> {
        self.inner.compute_synastry(input_json).map_err(to_py_err)
    }

    pub fn compute_profections(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_profections(input_json)
            .map_err(to_py_err)
    }

    pub fn compile_jyotish_chart(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compile_jyotish_chart(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_solar_return(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_solar_return(input_json)
            .map_err(to_py_err)
    }

    pub fn compute_lunar_return(&self, input_json: &str) -> PyResult<String> {
        self.inner
            .compute_lunar_return(input_json)
            .map_err(to_py_err)
    }
}

#[pymodule]
fn _sovana_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(canonical_json, m)?)?;
    m.add_function(wrap_pyfunction!(sha256_canonical, m)?)?;
    m.add_function(wrap_pyfunction!(delta_t_seconds, m)?)?;
    m.add_function(wrap_pyfunction!(meeus_equation_of_time_seconds, m)?)?;
    m.add_class::<SovanaPyEngine>()?;
    m.add_class::<SovanaWestPyEngine>()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn load_py_engine() -> SovanaPyEngine {
        let root = repo_root();
        let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin")).unwrap();
        let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json")).unwrap();
        let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json")).unwrap();
        let elec = std::fs::read(root.join("specs/axioms/electional.json")).unwrap();
        let np = std::fs::read(root.join("specs/axioms/nam-phai.json")).unwrap();
        let tt = std::fs::read(root.join("specs/axioms/toan-thu.json")).unwrap();
        let bp = std::fs::read(root.join("specs/axioms/bac-phai-phi-tinh.json")).unwrap();
        let bz = std::fs::read(root.join("specs/axioms/bazi.json")).unwrap();
        let ly = std::fs::read(root.join("specs/axioms/liuyao.json")).unwrap();
        let pat = std::fs::read(root.join("specs/axioms/ziwei-patterns.json")).unwrap();
        let rules = std::fs::read(root.join("specs/sample_rules/public_rules_50.json")).unwrap();
        let term = std::fs::read(root.join("specs/sample_rules/terminology_vi.json")).unwrap();
        let qs =
            std::fs::read(root.join("specs/sample_rules/rectification_questions.json")).unwrap();

        SovanaPyEngine::new(
            &eph, &geo, &tz, &elec, &np, &tt, &bp, &bz, &ly, &pat, &rules, &term, &qs,
        )
        .expect("SovanaPyEngine::new")
    }

    #[test]
    fn canonical_helpers_work() {
        assert_eq!(
            canonical_json(r#"{"b":1,"a":-0.0}"#).unwrap(),
            r#"{"a":0,"b":1}"#
        );
        assert_eq!(
            sha256_canonical(r#"{"b":1,"a":-0.0}"#).unwrap().len(),
            64
        );
    }

    #[test]
    fn py_engine_core_roundtrip() {
        let eng = load_py_engine();
        let loc: serde_json::Value =
            serde_json::from_str(&eng.resolve_location(r#""Sài Gòn""#).unwrap()).unwrap();
        assert_eq!(loc["post2025Id"], "tp-ho-chi-minh");

        let p34: serde_json::Value =
            serde_json::from_str(&eng.map_63_to_34("79").unwrap()).unwrap();
        assert_eq!(p34["id"], "tp-ho-chi-minh");

        let birth = json!({
            "year": 1980,
            "month": 8,
            "day": 15,
            "hour": 9,
            "minute": 30,
            "location": "Đà Nẵng",
            "calendarMode": "VN_UTC7",
            "migrationDestination": "TP. Hồ Chí Minh"
        });
        let temp: serde_json::Value =
            serde_json::from_str(&eng.normalize_birth_temporal(&birth.to_string()).unwrap())
                .unwrap();
        let chart: serde_json::Value = serde_json::from_str(
            &eng.compile_chart_ir(
                &json!({
                    "temporal": temp,
                    "gender": "male",
                    "targetYear": 2026,
                    "castMaiHoa": true,
                    "includeBacPhaiPhiTinh": true
                })
                .to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(chart["ziweiNamPhai"].is_object());
        assert!(chart["bazi"].is_object());
    }
}
