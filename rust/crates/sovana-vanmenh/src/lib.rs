//! Pure-Rust deterministic backend compute engines for Vận Mệnh (`vanmenh/api/_lib/**`),
//! linked directly into `sovana-wasm` so the deployment keeps `WASM_COUNT=1`.

pub mod dispatch;
pub mod expert_scoring;
pub mod helpers;
pub mod invariant_sanitizer;
pub mod numerology;
pub mod qa_helpers;
pub mod rectification_engine;
pub mod validation_engine;
pub mod west_validator;

pub use dispatch::dispatch;
pub use expert_scoring::{
    BaziStrengthAssessment, BaziStrengthInput, EnrichedExpertMonthlyWaveEntry,
    ExpertAnnualMonthHighlight, ExpertAnnualSihuaPlacement, ExpertAnnualTransitSummary,
    ExpertPastYearCheck, ExpertTuHuyetAlert, StructuralHierarchySummary,
    StructuralPatternPriorityItem, TamPhuongSihuaConvergence, VanmenhExpertPalaceScore,
    assess_bazi_strength_consistency, compute_annual_transit_summary,
    compute_expert_palace_scores_capped, compute_monthly_fortune_wave, compute_past_three_years,
    detect_tu_huyet_alert, format_bazi_strength_label_vi, is_rule_consistent_with_bazi_strength,
    rank_structural_hierarchy,
};
pub use helpers::{
    SearchLocationsResult, ServerLocationCandidate, ServerThienThoiPayload,
    compute_server_thien_thoi, get_star_element, search_server_locations,
};
pub use invariant_sanitizer::{
    build_masked_ziwei_sheet, mask_temporal_for_invariant, project_invariant_three_pillar_bazi,
};
pub use numerology::{
    build_cross_tradition_convergence, compute_numerology, compute_numerology_and_convergence,
    get_western_solar_sign, normalize_vietnamese_letters, reduce_pythagorean,
};
