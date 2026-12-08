//! Bayesian Shannon-entropy birth-hour rectification, chart-conditioned
//! question bank compiler, and Invariant Intersection matching
//! `packages/solver/src/rectify.ts` bit-for-bit.

use crate::dag::sihua_str;
use crate::types::{
    BirthTimeCertaintyMode, BirthTimeWindow, ChartPredicate, ChartRectificationFeatures,
    CreateRectificationSessionOptions, InitRectificationOptions, InvariantBaziPillars,
    InvariantIntersectionReport, LikelihoodMatrixInput, LikelihoodRow, MenhBranchGroup,
    PriorWeightsInput, ProvenanceNode, QuestionSelectionResult, RectificationAnswerRecord,
    RectificationCandidate, RectificationQuestion, RectificationSession, RectificationState,
    RectificationStatus, SolverReportIR, WeightedCandidateReport,
};
use sovana_east::{BaziChartIR, ChartIR, EastContext, ZiweiStarCategory, compare_code_point};
use sovana_geo_time::{BRANCHES_VI, floor_mod, js_round};
use std::collections::{BTreeMap, HashSet};

const MICRO_SCALE: i64 = 1_000_000;
const MICRO_SCALE_U128: u128 = 1_000_000;
const SURVIVING_THRESHOLD_MICRO: i64 = 50_000;
const LOCK_PROB_THRESHOLD_MICRO: i64 = 800_000;
const LOCK_RATIO_MULTIPLIER: i64 = 3;

/// Exact Hamilton Largest Remainder normalization in pure integer arithmetic (`u128`).
pub fn normalize_micro_probs_u128(weights: &[u128]) -> Result<Vec<i64>, String> {
    let n = weights.len();
    if n == 0 {
        return Err("Cannot normalize empty probability weight vector".to_string());
    }
    let sum: u128 = weights.iter().copied().sum();
    let effective_weights: Vec<u128> = if sum == 0 {
        vec![1; n]
    } else {
        weights.to_vec()
    };
    let effective_sum = if sum == 0 { n as u128 } else { sum };

    let mut quotients = vec![0i64; n];
    let mut remainders: Vec<(usize, u128)> = Vec::with_capacity(n);
    let mut q_sum = 0i64;

    for (i, &w) in effective_weights.iter().enumerate() {
        let scaled = w * MICRO_SCALE_U128;
        let q = (scaled / effective_sum) as i64;
        let r = scaled % effective_sum;
        quotients[i] = q;
        q_sum += q;
        remainders.push((i, r));
    }

    let deficit = (MICRO_SCALE - q_sum) as usize;
    remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    for &(idx, _) in remainders.iter().take(deficit) {
        quotients[idx] += 1;
    }

    Ok(quotients)
}

/// Float-input variant matching TS `normalizeMicroProbs(weights: number[])`: truncates
/// finite non-negative weights toward zero before Largest Remainder normalization.
pub fn normalize_micro_probs(weights: &[f64]) -> Result<Vec<i64>, String> {
    if weights.is_empty() {
        return Err("Cannot normalize empty probability weight vector".to_string());
    }
    let big_weights: Vec<u128> = weights
        .iter()
        .map(|&w| {
            if !w.is_finite() {
                return Err(format!("Non-finite probability weight: {w}"));
            }
            let t = w.trunc();
            Ok(if t <= 0.0 { 0u128 } else { t as u128 })
        })
        .collect::<Result<Vec<_>, _>>()?;
    normalize_micro_probs_u128(&big_weights)
}

fn entropy_bits_float(probs_micro: &[i64]) -> f64 {
    let mut h = 0.0_f64;
    for &p in probs_micro {
        if p > 0 {
            let ratio = (p as f64) / (MICRO_SCALE as f64);
            h -= ratio * ratio.log2();
        }
    }
    if h < 0.0 { 0.0 } else { h }
}

pub fn compute_entropy_millibits(probs_micro: &[i64]) -> i64 {
    js_round(entropy_bits_float(probs_micro) * 1000.0)
}

fn get_raw_likelihood(
    q: &RectificationQuestion,
    option_idx: usize,
    option_id: &str,
    branch: i64,
) -> Result<f64, String> {
    let b = floor_mod(branch, 12) as usize;
    match &q.likelihood_matrix_micro {
        LikelihoodMatrixInput::Rows(rows) => {
            let row = rows.get(option_idx).ok_or_else(|| {
                format!(
                    "Missing likelihood entry for question '{}', option '{}', branch {b}",
                    q.id, option_id
                )
            })?;
            row.get(b).copied().ok_or_else(|| {
                format!(
                    "Missing likelihood entry for question '{}', option '{}', branch {b}",
                    q.id, option_id
                )
            })
        }
        LikelihoodMatrixInput::ByOption(map) => {
            let entry = map.get(option_id).ok_or_else(|| {
                format!(
                    "Missing likelihood row for question '{}', option '{}'",
                    q.id, option_id
                )
            })?;
            match entry {
                LikelihoodRow::Array(arr) => arr.get(b).copied().ok_or_else(|| {
                    format!(
                        "Likelihood array for '{}' option '{}' must cover 12 branches (missing {b})",
                        q.id, option_id
                    )
                }),
                LikelihoodRow::Map(dict) => dict.get(&b.to_string()).copied().ok_or_else(|| {
                    format!(
                        "Likelihood map for '{}' option '{}' missing branch '{b}'",
                        q.id, option_id
                    )
                }),
            }
        }
    }
}

pub fn validate_question_bank(question_bank: &[RectificationQuestion]) -> Result<(), String> {
    for q in question_bank {
        if q.options.len() < 2 {
            return Err(format!(
                "Rectification question '{}' must define at least 2 options",
                q.id
            ));
        }
        for (opt_idx, opt) in q.options.iter().enumerate() {
            for b in 0..12 {
                let val = get_raw_likelihood(q, opt_idx, &opt.id, b)?;
                if !val.is_finite() || val <= 0.0 {
                    return Err(format!(
                        "Invalid likelihood {val} in question '{}' option '{}' branch {b}: must be positive",
                        q.id, opt.id
                    ));
                }
            }
        }
    }
    Ok(())
}

fn build_normalized_column_matrix(q: &RectificationQuestion) -> Result<Vec<Vec<i64>>, String> {
    let opt_count = q.options.len();
    let mut table = vec![vec![0i64; 12]; opt_count];
    for b in 0..12 {
        let mut raw_col = Vec::with_capacity(opt_count);
        for (o, opt) in q.options.iter().enumerate() {
            raw_col.push(get_raw_likelihood(q, o, &opt.id, b as i64)?);
        }
        let norm_col = normalize_micro_probs(&raw_col)?;
        for (row, &val) in table.iter_mut().zip(&norm_col) {
            row[b] = val;
        }
    }
    Ok(table)
}

fn is_question_eligible_for_age(q: &RectificationQuestion, user_age: Option<f64>) -> bool {
    let Some(age) = user_age.filter(|a| a.is_finite()) else {
        return true;
    };
    let clamped_age = age.floor().clamp(0.0, 120.0);
    if let Some(min_age) = q.min_age {
        if clamped_age < min_age {
            return false;
        }
    }
    if let Some(max_age) = q.max_age {
        if clamped_age > max_age {
            return false;
        }
    }
    true
}

fn summarize_top_two(candidates: &[RectificationCandidate]) -> (i64, i64, usize) {
    let mut sorted: Vec<&RectificationCandidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| {
        b.prob_micro
            .cmp(&a.prob_micro)
            .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
    });
    let top1 = sorted.first();
    let top2 = sorted.get(1);
    (
        top1.map_or(0, |c| c.prob_micro),
        top2.map_or(0, |c| c.prob_micro),
        top1.map_or(0, |c| c.shichen_branch),
    )
}

#[inline]
fn is_bayesian_locked(top1_prob_micro: i64, top2_prob_micro: i64) -> bool {
    top1_prob_micro >= LOCK_PROB_THRESHOLD_MICRO
        && top1_prob_micro >= LOCK_RATIO_MULTIPLIER * top2_prob_micro
}

pub fn create_initial_rectification_state(
    options: Option<&InitRectificationOptions>,
) -> Result<RectificationState, String> {
    let default_branches: Vec<i64> = (0..12).collect();
    let raw_branches = options
        .and_then(|o| o.candidate_branches.as_deref())
        .unwrap_or(&default_branches);

    let mut branch_set = HashSet::new();
    for &b in raw_branches {
        branch_set.insert(floor_mod(b, 12) as usize);
    }
    let mut branches: Vec<usize> = branch_set.into_iter().collect();
    branches.sort_unstable();
    if branches.is_empty() {
        return Err(
            "createInitialRectificationState requires at least 1 candidate Shichen branch"
                .to_string(),
        );
    }

    let raw_weights: Vec<f64> = match options.and_then(|o| o.prior_weights.as_ref()) {
        None => vec![1.0; branches.len()],
        Some(PriorWeightsInput::Array(arr)) => {
            if arr.len() == branches.len() {
                arr.clone()
            } else if arr.len() == 12 {
                branches.iter().map(|&b| arr.get(b).copied().unwrap_or(1.0)).collect()
            } else {
                return Err(
                    "priorWeights array length must match candidateBranches length or 12"
                        .to_string(),
                );
            }
        }
        Some(PriorWeightsInput::Map(rec)) => {
            branches.iter().map(|&b| rec.get(&b).copied().unwrap_or(1.0)).collect()
        }
    };

    let probs_micro = normalize_micro_probs(&raw_weights)?;
    let candidates: Vec<RectificationCandidate> = branches
        .iter()
        .enumerate()
        .map(|(i, &b)| RectificationCandidate {
            shichen_branch: b,
            shichen_branch_vi: BRANCHES_VI[b].to_string(),
            prob_micro: probs_micro[i],
        })
        .collect();

    let entropy_millibits = compute_entropy_millibits(&probs_micro);
    let max_questions = options.and_then(|o| o.max_questions).unwrap_or(5);
    let user_age = options.and_then(|o| o.user_age);
    let (top1_prob_micro, top2_prob_micro, top_branch) = summarize_top_two(&candidates);
    let locked = is_bayesian_locked(top1_prob_micro, top2_prob_micro);

    let status = if locked {
        RectificationStatus::Locked
    } else if max_questions == 0 {
        RectificationStatus::InvariantIntersection
    } else {
        RectificationStatus::Active
    };

    Ok(RectificationState {
        schema_version: "1.0.0".to_string(),
        status,
        candidates,
        entropy_millibits,
        asked_question_ids: Vec::new(),
        answers: Vec::new(),
        max_questions,
        user_age,
        locked_shichen_branch: if locked { Some(top_branch) } else { None },
        top1_prob_micro,
        top2_prob_micro,
    })
}

pub fn select_next_question(
    state: &RectificationState,
    question_bank: &[RectificationQuestion],
) -> Result<Option<QuestionSelectionResult>, String> {
    validate_question_bank(question_bank)?;

    if state.status != RectificationStatus::Active || state.answers.len() >= state.max_questions {
        return Ok(None);
    }

    let asked_set: HashSet<&str> = state.asked_question_ids.iter().map(|s| s.as_str()).collect();
    let eligible: Vec<&RectificationQuestion> = question_bank
        .iter()
        .filter(|q| {
            !asked_set.contains(q.id.as_str()) && is_question_eligible_for_age(q, state.user_age)
        })
        .collect();
    if eligible.is_empty() {
        return Ok(None);
    }

    let prior_probs: Vec<i64> = state.candidates.iter().map(|c| c.prob_micro).collect();
    let current_h_float = entropy_bits_float(&prior_probs);
    let current_entropy_millibits = js_round(current_h_float * 1000.0);

    let mut best_question: Option<&RectificationQuestion> = None;
    let mut best_expected_post_millibits = current_entropy_millibits;
    let mut best_gain_millibits = -1i64;
    let mut best_gain_microbits = -1i64;

    for q in eligible {
        let col_matrix = build_normalized_column_matrix(q)?;
        let mut expected_post_h_float = 0.0_f64;

        for opt_row in &col_matrix {
            let mut marginal_pico = 0u128;
            let mut unnorm_weights = Vec::with_capacity(state.candidates.len());

            for cand in &state.candidates {
                let l_micro = opt_row[cand.shichen_branch] as u128;
                let w_pico = (cand.prob_micro as u128) * l_micro;
                unnorm_weights.push(w_pico);
                marginal_pico += w_pico;
            }

            if marginal_pico > 0 {
                let post_micro = normalize_micro_probs_u128(&unnorm_weights)?;
                let post_h = entropy_bits_float(&post_micro);
                let p_option = (marginal_pico as f64) / 1_000_000_000_000.0;
                expected_post_h_float += p_option * post_h;
            }
        }

        let expected_post_millibits = js_round(expected_post_h_float * 1000.0);
        let gain_millibits = (current_entropy_millibits - expected_post_millibits).max(0);
        let gain_microbits =
            js_round((current_h_float - expected_post_h_float) * 1_000_000.0).max(0);

        let is_better = match best_question {
            None => true,
            Some(best) => {
                gain_millibits > best_gain_millibits
                    || (gain_millibits == best_gain_millibits
                        && gain_microbits > best_gain_microbits)
                    || (gain_millibits == best_gain_millibits
                        && gain_microbits == best_gain_microbits
                        && compare_code_point(&q.id, &best.id) == std::cmp::Ordering::Less)
            }
        };

        if is_better {
            best_question = Some(q);
            best_expected_post_millibits = expected_post_millibits;
            best_gain_millibits = gain_millibits;
            best_gain_microbits = gain_microbits;
        }
    }

    let Some(best) = best_question else {
        return Ok(None);
    };

    let canonical_question = RectificationQuestion {
        id: best.id.clone(),
        category: best.category,
        age_cohort: best.age_cohort.clone(),
        min_age: best.min_age,
        max_age: best.max_age,
        prompt_vi: best.prompt_vi.clone(),
        options: best.options.clone(),
        likelihood_matrix_micro: best.likelihood_matrix_micro.clone(),
        chart_predicates: best.chart_predicates.clone(),
    };

    Ok(Some(QuestionSelectionResult {
        question: canonical_question,
        question_id: best.id.clone(),
        current_entropy_millibits,
        expected_posterior_entropy_millibits: best_expected_post_millibits,
        expected_info_gain_millibits: best_gain_millibits,
    }))
}

pub fn answer_question(
    state: &RectificationState,
    question_id: &str,
    answer_value: &str,
    question_bank: &[RectificationQuestion],
) -> Result<RectificationState, String> {
    validate_question_bank(question_bank)?;

    let question = question_bank
        .iter()
        .find(|q| q.id == question_id)
        .ok_or_else(|| format!("Rectification question '{question_id}' not found in question bank"))?;

    let opt_index = question
        .options
        .iter()
        .position(|o| o.id == answer_value)
        .ok_or_else(|| {
            format!("Invalid option '{answer_value}' for rectification question '{question_id}'")
        })?;

    let col_matrix = build_normalized_column_matrix(question)?;
    let opt_row = &col_matrix[opt_index];

    let unnorm_weights: Vec<u128> = state
        .candidates
        .iter()
        .map(|c| (c.prob_micro as u128) * (opt_row[c.shichen_branch] as u128))
        .collect();
    let post_micro = normalize_micro_probs_u128(&unnorm_weights)?;

    let new_candidates: Vec<RectificationCandidate> = state
        .candidates
        .iter()
        .enumerate()
        .map(|(idx, c)| RectificationCandidate {
            shichen_branch: c.shichen_branch,
            shichen_branch_vi: c.shichen_branch_vi.clone(),
            prob_micro: post_micro[idx],
        })
        .collect();

    let entropy_before_millibits = state.entropy_millibits;
    let entropy_after_millibits = compute_entropy_millibits(&post_micro);

    let mut asked_question_ids = state.asked_question_ids.clone();
    if !asked_question_ids.iter().any(|id| id == question_id) {
        asked_question_ids.push(question_id.to_string());
    }

    let mut answers = state.answers.clone();
    answers.push(RectificationAnswerRecord {
        question_id: question_id.to_string(),
        option_id: answer_value.to_string(),
        entropy_before_millibits,
        entropy_after_millibits,
    });

    let (top1_prob_micro, top2_prob_micro, top_branch) = summarize_top_two(&new_candidates);
    let locked = is_bayesian_locked(top1_prob_micro, top2_prob_micro);

    let asked_set: HashSet<&str> = asked_question_ids.iter().map(|s| s.as_str()).collect();
    let remaining_count = question_bank
        .iter()
        .filter(|q| {
            !asked_set.contains(q.id.as_str()) && is_question_eligible_for_age(q, state.user_age)
        })
        .count();

    let (status, locked_shichen_branch) = if locked {
        (RectificationStatus::Locked, Some(top_branch))
    } else if answers.len() >= state.max_questions || remaining_count == 0 {
        (RectificationStatus::InvariantIntersection, None)
    } else {
        (RectificationStatus::Active, None)
    };

    Ok(RectificationState {
        schema_version: "1.0.0".to_string(),
        status,
        candidates: new_candidates,
        entropy_millibits: entropy_after_millibits,
        asked_question_ids,
        answers,
        max_questions: state.max_questions,
        user_age: state.user_age,
        locked_shichen_branch,
        top1_prob_micro,
        top2_prob_micro,
    })
}

pub enum InvariantProbsOrState<'a> {
    None,
    Probs(&'a [i64]),
    State(&'a RectificationState),
}

fn finalize_invariant_intersection(
    surviving_reports: Vec<&SolverReportIR>,
    surviving_branches: Vec<usize>,
    bazi: &BaziChartIR,
) -> InvariantIntersectionReport {
    let mut invariant_nodes: Vec<ProvenanceNode> = Vec::new();
    let mut invariant_claims_vi: Vec<String> = Vec::new();

    if let Some(first_report) = surviving_reports.first() {
        let mut common_ids: HashSet<&str> = first_report
            .nodes
            .iter()
            .map(|n| n.node_id.as_str())
            .collect();
        for rep in surviving_reports.iter().skip(1) {
            let cur: HashSet<&str> = rep.nodes.iter().map(|n| n.node_id.as_str()).collect();
            common_ids.retain(|id| cur.contains(id));
        }

        invariant_nodes = first_report
            .nodes
            .iter()
            .filter(|n| common_ids.contains(n.node_id.as_str()))
            .cloned()
            .collect();
        invariant_nodes.sort_by(|a, b| {
            a.stratum
                .cmp(&b.stratum)
                .then_with(|| compare_code_point(&a.node_id, &b.node_id))
        });

        let mut common_claims: HashSet<&str> = first_report
            .nodes
            .iter()
            .map(|n| n.claim_vi.as_str())
            .collect();
        for rep in surviving_reports.iter().skip(1) {
            let cur: HashSet<&str> = rep.nodes.iter().map(|n| n.claim_vi.as_str()).collect();
            common_claims.retain(|c| cur.contains(c));
        }

        let mut seen_claims = HashSet::new();
        for node in &first_report.nodes {
            if common_claims.contains(node.claim_vi.as_str())
                && seen_claims.insert(node.claim_vi.as_str())
            {
                invariant_claims_vi.push(node.claim_vi.clone());
            }
        }
    }

    InvariantIntersectionReport {
        schema_version: "1.0.0".to_string(),
        mode: "INVARIANT_INTERSECTION".to_string(),
        surviving_candidate_count: surviving_reports.len(),
        surviving_branches,
        invariant_nodes,
        invariant_claims_vi,
        invariant_bazi_pillars: InvariantBaziPillars {
            year_pillar: bazi.year_pillar.pillar.clone(),
            month_pillar: bazi.month_pillar.pillar.clone(),
            day_pillar: bazi.day_pillar.pillar.clone(),
        },
    }
}

pub fn compute_invariant_intersection_weighted(
    candidate_reports: &[WeightedCandidateReport],
    bazi: &BaziChartIR,
) -> InvariantIntersectionReport {
    let mut chosen: Vec<(usize, &WeightedCandidateReport)> = candidate_reports
        .iter()
        .enumerate()
        .filter(|(_, w)| w.prob_micro >= SURVIVING_THRESHOLD_MICRO)
        .collect();

    if chosen.is_empty() && !candidate_reports.is_empty() {
        let mut best_idx = 0usize;
        for (i, w) in candidate_reports.iter().enumerate().skip(1) {
            if w.prob_micro > candidate_reports[best_idx].prob_micro {
                best_idx = i;
            }
        }
        chosen.push((best_idx, &candidate_reports[best_idx]));
    }

    let surviving_reports: Vec<&SolverReportIR> =
        chosen.iter().map(|(_, w)| &w.report).collect();
    let mut surviving_branches: Vec<usize> = chosen
        .iter()
        .map(|(idx, w)| w.shichen_branch.unwrap_or(*idx))
        .collect();
    surviving_branches.sort_unstable();

    finalize_invariant_intersection(surviving_reports, surviving_branches, bazi)
}

pub fn compute_invariant_intersection_plain(
    candidate_reports: &[SolverReportIR],
    bazi: &BaziChartIR,
    probs_or_state: InvariantProbsOrState<'_>,
) -> InvariantIntersectionReport {
    let (surviving_reports, surviving_branches) = match probs_or_state {
        InvariantProbsOrState::None => {
            let reps: Vec<&SolverReportIR> = candidate_reports.iter().collect();
            let branches: Vec<usize> = (0..candidate_reports.len()).collect();
            (reps, branches)
        }
        InvariantProbsOrState::Probs(probs) => {
            let len = candidate_reports.len();
            let mut indices: Vec<usize> = (0..len)
                .filter(|&i| probs.get(i).copied().unwrap_or(0) >= SURVIVING_THRESHOLD_MICRO)
                .collect();
            if indices.is_empty() && len > 0 {
                let mut best = 0usize;
                for i in 1..len {
                    if probs.get(i).copied().unwrap_or(0) > probs.get(best).copied().unwrap_or(0) {
                        best = i;
                    }
                }
                indices.push(best);
            }
            let reps = indices.iter().map(|&i| &candidate_reports[i]).collect();
            (reps, indices)
        }
        InvariantProbsOrState::State(state) => {
            let cands = &state.candidates;
            let len = candidate_reports.len().min(cands.len());
            let mut indices: Vec<usize> = (0..len)
                .filter(|&i| cands[i].prob_micro >= SURVIVING_THRESHOLD_MICRO)
                .collect();
            if indices.is_empty() && len > 0 {
                let mut best = 0usize;
                for i in 1..len {
                    if cands[i].prob_micro > cands[best].prob_micro {
                        best = i;
                    }
                }
                indices.push(best);
            }
            let reps = indices.iter().map(|&i| &candidate_reports[i]).collect();
            let mut branches: Vec<usize> = indices.iter().map(|&i| cands[i].shichen_branch).collect();
            branches.sort_unstable();
            (reps, branches)
        }
    };

    finalize_invariant_intersection(surviving_reports, surviving_branches, bazi)
}

const fn menh_group_branches(group: MenhBranchGroup) -> &'static [usize; 4] {
    match group {
        MenhBranchGroup::TuChinh => &[0, 3, 6, 9],
        MenhBranchGroup::TuMo => &[1, 4, 7, 10],
        MenhBranchGroup::TuSinh => &[2, 5, 8, 11],
    }
}

pub fn compute_certainty_prior_weights(
    mode: BirthTimeCertaintyMode,
    ambiguous_branches: &[i64],
    center_branch: Option<i64>,
    window: Option<BirthTimeWindow>,
) -> Vec<f64> {
    match mode {
        BirthTimeCertaintyMode::Unknown => vec![1.0; 12],
        BirthTimeCertaintyMode::TimeWindow => match window {
            Some(BirthTimeWindow::Sang) => {
                let mut w = vec![5.0; 12];
                for b in [3, 4, 5] {
                    w[b] = 280.0;
                }
                for b in [2, 6] {
                    w[b] = 65.0;
                }
                w
            }
            Some(BirthTimeWindow::Trua) => {
                let mut w = vec![8.0; 12];
                w[6] = 500.0;
                for b in [5, 7] {
                    w[b] = 190.0;
                }
                for b in [4, 8] {
                    w[b] = 30.0;
                }
                w
            }
            Some(BirthTimeWindow::Chieu) => {
                let mut w = vec![5.0; 12];
                for b in [7, 8, 9] {
                    w[b] = 280.0;
                }
                for b in [6, 10] {
                    w[b] = 65.0;
                }
                w
            }
            Some(BirthTimeWindow::Toi) => {
                let mut w = vec![7.0; 12];
                for b in [9, 10] {
                    w[b] = 320.0;
                }
                w[11] = 220.0;
                for b in [8, 0] {
                    w[b] = 45.0;
                }
                w
            }
            Some(BirthTimeWindow::Dem) => {
                let mut w = vec![5.0; 12];
                for b in [11, 0, 1, 2] {
                    w[b] = 225.0;
                }
                for b in [10, 3] {
                    w[b] = 35.0;
                }
                w
            }
            None => vec![1.0; 12],
        },
        BirthTimeCertaintyMode::ExactTime => {
            let mut seen = HashSet::new();
            let mut unique_ambig = Vec::new();
            for &b in ambiguous_branches {
                let m = floor_mod(b, 12) as usize;
                if seen.insert(m) {
                    unique_ambig.push(m);
                }
            }
            let center = center_branch
                .map(|c| floor_mod(c, 12) as usize)
                .unwrap_or_else(|| unique_ambig.first().copied().unwrap_or(0));
            if unique_ambig.len() >= 2 {
                let mut w = vec![10.0; 12];
                for b in unique_ambig {
                    w[b] = 450.0;
                }
                w[center] = 480.0;
                w
            } else {
                let mut w = vec![20.0; 12];
                w[floor_mod(center as i64 - 1, 12) as usize] = 120.0;
                w[floor_mod(center as i64 + 1, 12) as usize] = 120.0;
                w[center] = 700.0;
                w
            }
        }
    }
}

pub fn eval_chart_predicate(
    east_ctx: &EastContext,
    predicate: &ChartPredicate,
    chart: &ChartIR,
) -> bool {
    let ziwei = &chart.ziwei_nam_phai;
    match predicate {
        ChartPredicate::Always => true,
        ChartPredicate::Otherwise => false,
        ChartPredicate::ShichenIn { branches } => {
            branches.contains(&chart.temporal.true_solar_time.shichen_branch)
        }
        ChartPredicate::MenhVoChinhDieu { expected } => {
            let menh = ziwei
                .palaces
                .get(ziwei.menh_branch)
                .or_else(|| east_ctx.find_ziwei_palace(ziwei, "Mệnh"));
            menh.is_some_and(|p| p.vo_chinh_dieu == *expected)
        }
        ChartPredicate::MenhBranchParity { parity } => {
            (floor_mod(ziwei.menh_branch as i64, 2) as u8) == *parity
        }
        ChartPredicate::MenhBranchGroup { group } => {
            menh_group_branches(*group).contains(&(floor_mod(ziwei.menh_branch as i64, 12) as usize))
        }
        ChartPredicate::CucIn { cuc_numbers } => cuc_numbers.contains(&ziwei.cuc_number),
        ChartPredicate::ThanPalaceIn { palaces } => {
            let Some(than_palace) = ziwei
                .palaces
                .iter()
                .find(|p| p.is_than || p.branch_index == ziwei.than_branch)
            else {
                return false;
            };
            let actual = east_ctx.normalize_palace_key(&than_palace.palace_name);
            palaces
                .iter()
                .any(|p| east_ctx.normalize_palace_key(p) == actual)
        }
        ChartPredicate::PalaceHasAnyStar { palace, stars } => {
            let Some(pal) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return false;
            };
            let star_set: HashSet<&str> = stars.iter().map(|s| s.as_str()).collect();
            pal.major_stars
                .iter()
                .chain(pal.minor_stars.iter())
                .any(|s| star_set.contains(s.name.as_str()))
        }
        ChartPredicate::PalaceHasSihua { palace, transforms } => {
            let Some(pal) = east_ctx.find_ziwei_palace(ziwei, palace) else {
                return false;
            };
            pal.major_stars
                .iter()
                .chain(pal.minor_stars.iter())
                .any(|s| s.sihua_transform.is_some_and(|t| transforms.contains(&t)))
        }
        ChartPredicate::PalaceHasTuanTriet { palace } => east_ctx
            .find_ziwei_palace(ziwei, palace)
            .is_some_and(|p| p.tuan_trung || p.triet_lo),
        ChartPredicate::And { args } => args
            .iter()
            .all(|arg| eval_chart_predicate(east_ctx, arg, chart)),
        ChartPredicate::Or { args } => args
            .iter()
            .any(|arg| eval_chart_predicate(east_ctx, arg, chart)),
    }
}

pub fn extract_chart_rectification_features(
    east_ctx: &EastContext,
    chart: &ChartIR,
) -> ChartRectificationFeatures {
    let ziwei = &chart.ziwei_nam_phai;
    let menh_palace = ziwei
        .palaces
        .get(ziwei.menh_branch)
        .or_else(|| east_ctx.find_ziwei_palace(ziwei, "Mệnh"))
        .expect("menh palace exists");
    let than_palace = ziwei
        .palaces
        .iter()
        .find(|p| p.is_than || p.branch_index == ziwei.than_branch)
        .unwrap_or(&ziwei.palaces[ziwei.than_branch]);

    let mut palace_signature_tags = BTreeMap::new();
    for p in &ziwei.palaces {
        let mut tags = Vec::new();
        for s in &p.major_stars {
            tags.push(s.name.clone());
            if let Some(tr) = s.sihua_transform {
                tags.push(sihua_str(tr).to_string());
            }
        }
        for s in &p.minor_stars {
            if s.category != ZiweiStarCategory::Ring {
                tags.push(s.name.clone());
            }
            if let Some(tr) = s.sihua_transform {
                tags.push(sihua_str(tr).to_string());
            }
        }
        if p.tuan_trung {
            tags.push("Tuần".to_string());
        }
        if p.triet_lo {
            tags.push("Triệt".to_string());
        }
        palace_signature_tags.insert(p.palace_name.clone(), tags);
    }

    ChartRectificationFeatures {
        shichen_branch: chart.temporal.true_solar_time.shichen_branch,
        shichen_branch_vi: chart.temporal.true_solar_time.shichen_branch_vi.clone(),
        menh_branch: ziwei.menh_branch,
        than_branch: ziwei.than_branch,
        than_palace_name: than_palace.palace_name.clone(),
        cuc_number: ziwei.cuc_number,
        menh_vo_chinh_dieu: menh_palace.vo_chinh_dieu,
        menh_parity: if floor_mod(ziwei.menh_branch as i64, 2) == 0 {
            0
        } else {
            1
        },
        menh_major_stars: menh_palace
            .major_stars
            .iter()
            .map(|s| s.name.clone())
            .collect(),
        palace_signature_tags,
    }
}

fn distribute_int_total(total: i64, indices: &[usize], out: &mut [i64]) {
    let n = indices.len() as i64;
    if n == 0 {
        return;
    }
    let base = total.div_euclid(n);
    let rem = total.rem_euclid(n) as usize;
    for (i, &target_idx) in indices.iter().enumerate() {
        out[target_idx] = base + i64::from(i < rem);
    }
}

pub fn compile_chart_conditioned_bank(
    east_ctx: &EastContext,
    candidate_charts: &[ChartIR],
    bank: &[RectificationQuestion],
) -> Result<Vec<RectificationQuestion>, String> {
    let mut chart_by_branch: [Option<&ChartIR>; 12] = Default::default();
    for chart in candidate_charts {
        let b = floor_mod(chart.temporal.true_solar_time.shichen_branch as i64, 12) as usize;
        chart_by_branch[b] = Some(chart);
    }

    let mut out = Vec::with_capacity(bank.len());
    for q in bank {
        let Some(ref preds) = q.chart_predicates else {
            out.push(RectificationQuestion {
                id: q.id.clone(),
                category: q.category,
                age_cohort: q.age_cohort.clone(),
                min_age: q.min_age,
                max_age: q.max_age,
                prompt_vi: q.prompt_vi.clone(),
                options: q.options.clone(),
                likelihood_matrix_micro: q.likelihood_matrix_micro.clone(),
                chart_predicates: None,
            });
            continue;
        };

        let opt_count = q.options.len();
        let mut cols = vec![vec![0.0_f64; 12]; opt_count];
        let mut na_indices = Vec::new();
        let mut sub_indices = Vec::new();
        let mut otherwise_indices = Vec::new();

        for (o, opt) in q.options.iter().enumerate() {
            let opt_id = &opt.id;
            let pred = preds.get(opt_id);
            if pred.is_none() && (opt_id == "OPT_NA" || opt_id.ends_with("_NA")) {
                na_indices.push(o);
            } else {
                sub_indices.push(o);
                if matches!(pred, Some(ChartPredicate::Otherwise)) {
                    otherwise_indices.push(o);
                }
            }
        }

        for b in 0..12 {
            let Some(chart) = chart_by_branch[b] else {
                let mut raw_col = Vec::with_capacity(opt_count);
                for (o, opt) in q.options.iter().enumerate() {
                    raw_col.push(get_raw_likelihood(q, o, &opt.id, b as i64)?);
                }
                let norm = normalize_micro_probs(&raw_col)?;
                for (row, &val) in cols.iter_mut().zip(&norm) {
                    row[b] = val as f64;
                }
                continue;
            };

            let na_prob_total = if !na_indices.is_empty() { 80_000 } else { 0 };
            let sub_budget = MICRO_SCALE - na_prob_total;
            let mut col = vec![0i64; opt_count];
            distribute_int_total(na_prob_total, &na_indices, &mut col);

            let mut hit_indices = Vec::new();
            let mut miss_indices = Vec::new();
            for &o in &sub_indices {
                let pred = preds.get(&q.options[o].id);
                if pred.is_some_and(|p| eval_chart_predicate(east_ctx, p, chart)) {
                    hit_indices.push(o);
                } else {
                    miss_indices.push(o);
                }
            }

            if !hit_indices.is_empty() && !miss_indices.is_empty() {
                let hit_budget = if !na_indices.is_empty() {
                    760_000
                } else {
                    820_000
                };
                let miss_budget = sub_budget - hit_budget;
                distribute_int_total(hit_budget, &hit_indices, &mut col);
                distribute_int_total(miss_budget, &miss_indices, &mut col);
            } else if hit_indices.is_empty()
                && !otherwise_indices.is_empty()
                && otherwise_indices.len() < sub_indices.len()
            {
                let non_other: Vec<usize> = sub_indices
                    .iter()
                    .copied()
                    .filter(|o| !otherwise_indices.contains(o))
                    .collect();
                let other_budget = if !na_indices.is_empty() {
                    720_000
                } else {
                    780_000
                };
                let rem_budget = sub_budget - other_budget;
                distribute_int_total(other_budget, &otherwise_indices, &mut col);
                distribute_int_total(rem_budget, &non_other, &mut col);
            } else {
                distribute_int_total(sub_budget, &sub_indices, &mut col);
            }

            for (row, &val) in cols.iter_mut().zip(&col) {
                row[b] = val as f64;
            }
        }

        let mut matrix_record = BTreeMap::new();
        for (o, opt) in q.options.iter().enumerate() {
            matrix_record.insert(opt.id.clone(), LikelihoodRow::Array(cols[o].clone()));
        }

        out.push(RectificationQuestion {
            id: q.id.clone(),
            category: q.category,
            age_cohort: q.age_cohort.clone(),
            min_age: q.min_age,
            max_age: q.max_age,
            prompt_vi: q.prompt_vi.clone(),
            options: q.options.clone(),
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(matrix_record),
            chart_predicates: Some(preds.clone()),
        });
    }

    Ok(out)
}

pub fn create_rectification_session_from_charts(
    east_ctx: &EastContext,
    candidate_charts: &[ChartIR],
    options: Option<&CreateRectificationSessionOptions<'_>>,
) -> Result<RectificationSession, String> {
    if candidate_charts.is_empty() {
        return Err(
            "createRectificationSessionFromCharts requires at least 1 candidate ChartIR"
                .to_string(),
        );
    }
    let mut sorted_charts: Vec<&ChartIR> = candidate_charts.iter().collect();
    sorted_charts.sort_by_key(|c| c.temporal.true_solar_time.shichen_branch);

    let mut branch_set = HashSet::new();
    for &c in &sorted_charts {
        branch_set.insert(floor_mod(c.temporal.true_solar_time.shichen_branch as i64, 12));
    }
    let mut candidate_branches: Vec<i64> = branch_set.into_iter().collect();
    candidate_branches.sort_unstable();

    let mode = options
        .and_then(|o| o.mode)
        .unwrap_or(BirthTimeCertaintyMode::Unknown);
    let prior_weights = compute_certainty_prior_weights(
        mode,
        options.and_then(|o| o.ambiguous_branches).unwrap_or(&[]),
        options.and_then(|o| o.center_branch),
        options.and_then(|o| o.birth_time_window),
    );
    let max_questions = options
        .and_then(|o| o.max_questions)
        .unwrap_or(if mode == BirthTimeCertaintyMode::Unknown {
            6
        } else {
            5
        });

    let init_opts = InitRectificationOptions {
        candidate_branches: Some(candidate_branches),
        prior_weights: Some(PriorWeightsInput::Array(prior_weights)),
        max_questions: Some(max_questions),
        user_age: options.and_then(|o| o.user_age),
    };
    let state = create_initial_rectification_state(Some(&init_opts))?;

    let owned_sorted: Vec<ChartIR> = sorted_charts.iter().map(|&c| c.clone()).collect();
    let bank = options.and_then(|o| o.question_bank).unwrap_or(&[]);
    let compiled_bank = compile_chart_conditioned_bank(east_ctx, &owned_sorted, bank)?;
    let chart_features = sorted_charts
        .into_iter()
        .map(|c| extract_chart_rectification_features(east_ctx, c))
        .collect();

    Ok(RectificationSession {
        state,
        compiled_bank,
        chart_features,
    })
}
