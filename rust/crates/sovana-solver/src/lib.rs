//! Pure Rust forward-chaining DAG, Hợp Bàn 3-mode synastry, Bayesian birth-hour
//! rectification, and expert palace scoring (`sovana-solver`), porting `packages/solver`
//! with 100% bit-exact RFC 8785 JCS SHA-256 lockstep. Zero filesystem I/O, zero `tokio`,
//! `wasm32-unknown-unknown`-compatible.

pub mod dag;
pub mod hopban;
pub mod rectify;
pub mod scoring;
pub mod store;
pub mod types;

pub use dag::evaluate_rules_dag;
pub use hopban::evaluate_hop_ban;
pub use rectify::{
    InvariantProbsOrState, answer_question, compile_chart_conditioned_bank,
    compute_certainty_prior_weights, compute_entropy_millibits,
    compute_invariant_intersection_plain, compute_invariant_intersection_weighted,
    create_initial_rectification_state, create_rectification_session_from_charts,
    eval_chart_predicate, extract_chart_rectification_features, normalize_micro_probs,
    normalize_micro_probs_u128, select_next_question, validate_question_bank,
};
pub use scoring::{
    CAT_AUX_STARS, SAT_AUX_STARS, STRONG_SAT_STARS, compute_expert_palace_scores,
    get_effective_major_stars, score_tier_from_number,
};
pub use store::SolverContext;
pub use types::*;
