//! Pure in-memory `SolverContext` loading rule specs, terminology catalog, and
//! Bayesian rectification questions from `&[u8]` buffers. Zero filesystem I/O.

use crate::dag;
use crate::hopban;
use crate::rectify;
use crate::types::{
    CreateRectificationSessionOptions, DagMessagesSpec, HopBanCatalogSpec, HopBanOptions,
    HopBanReportIR, IsomorphicContextFilter, QuestionSelectionResult, RectificationQuestion,
    RectificationSession, RectificationState, RuleIR, SolverReportIR, SolverTerminologySpec,
};
use serde::Deserialize;
use sovana_east::{ChartIR, EastContext};

#[derive(Deserialize)]
#[serde(untagged)]
enum RulesPayload {
    List(Vec<RuleIR>),
    Wrapped { rules: Vec<RuleIR> },
}

/// Pure in-memory solver context (rules DAG, terminology/Hợp Bàn prose catalogs,
/// rectification question bank). Zero filesystem I/O.
pub struct SolverContext {
    pub sample_rules: Vec<RuleIR>,
    pub dag_messages: DagMessagesSpec,
    pub hop_ban_catalog: HopBanCatalogSpec,
    pub rectification_questions: Vec<RectificationQuestion>,
}

impl SolverContext {
    /// Construct a `SolverContext` directly from raw JSON `&[u8]` buffers.
    pub fn from_bytes(
        sample_rules_json: &[u8],
        terminology_json: &[u8],
        rectification_questions_json: &[u8],
    ) -> Result<Self, String> {
        let payload: RulesPayload = serde_json::from_slice(sample_rules_json)
            .map_err(|e| format!("Failed to parse sample rules JSON: {e}"))?;
        let sample_rules = match payload {
            RulesPayload::List(v) => v,
            RulesPayload::Wrapped { rules } => rules,
        };

        let terminology: SolverTerminologySpec = serde_json::from_slice(terminology_json)
            .map_err(|e| format!("Failed to parse terminology JSON: {e}"))?;
        let dag_messages = terminology.dag_messages.unwrap_or_default();
        let hop_ban_catalog = terminology.hop_ban_catalog.unwrap_or_default();

        let rectification_questions: Vec<RectificationQuestion> =
            serde_json::from_slice(rectification_questions_json)
                .map_err(|e| format!("Failed to parse rectification questions JSON: {e}"))?;

        Ok(Self {
            sample_rules,
            dag_messages,
            hop_ban_catalog,
            rectification_questions,
        })
    }

    pub fn evaluate_rules_dag(
        &self,
        east_ctx: &EastContext,
        chart: &ChartIR,
        rules: Option<&[RuleIR]>,
        context_filter: Option<&IsomorphicContextFilter>,
    ) -> Result<SolverReportIR, String> {
        dag::evaluate_rules_dag(
            east_ctx,
            &self.dag_messages,
            chart,
            rules.unwrap_or(&self.sample_rules),
            context_filter,
        )
    }

    pub fn select_next_question(
        &self,
        state: &RectificationState,
        question_bank: Option<&[RectificationQuestion]>,
    ) -> Result<Option<QuestionSelectionResult>, String> {
        rectify::select_next_question(state, question_bank.unwrap_or(&self.rectification_questions))
    }

    pub fn answer_question(
        &self,
        state: &RectificationState,
        question_id: &str,
        answer_value: &str,
        question_bank: Option<&[RectificationQuestion]>,
    ) -> Result<RectificationState, String> {
        rectify::answer_question(
            state,
            question_id,
            answer_value,
            question_bank.unwrap_or(&self.rectification_questions),
        )
    }

    pub fn compile_chart_conditioned_bank(
        &self,
        east_ctx: &EastContext,
        candidate_charts: &[ChartIR],
        bank: Option<&[RectificationQuestion]>,
    ) -> Result<Vec<RectificationQuestion>, String> {
        rectify::compile_chart_conditioned_bank(
            east_ctx,
            candidate_charts,
            bank.unwrap_or(&self.rectification_questions),
        )
    }

    pub fn create_rectification_session_from_charts(
        &self,
        east_ctx: &EastContext,
        candidate_charts: &[ChartIR],
        options: Option<&CreateRectificationSessionOptions<'_>>,
    ) -> Result<RectificationSession, String> {
        let fallback_opts;
        let opts = match options {
            Some(o) if o.question_bank.is_some() => o,
            Some(o) => {
                fallback_opts = CreateRectificationSessionOptions {
                    question_bank: Some(&self.rectification_questions),
                    ..o.clone()
                };
                &fallback_opts
            }
            None => {
                fallback_opts = CreateRectificationSessionOptions {
                    question_bank: Some(&self.rectification_questions),
                    ..Default::default()
                };
                &fallback_opts
            }
        };
        rectify::create_rectification_session_from_charts(east_ctx, candidate_charts, Some(opts))
    }

    pub fn evaluate_hop_ban(
        &self,
        east_ctx: &EastContext,
        chart_a: &ChartIR,
        chart_b: &ChartIR,
        options: Option<&HopBanOptions<'_>>,
    ) -> Result<HopBanReportIR, String> {
        hopban::evaluate_hop_ban(east_ctx, &self.hop_ban_catalog, chart_a, chart_b, options)
    }
}
