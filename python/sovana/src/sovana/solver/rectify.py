"""Thin PyO3 wrapper for Bayesian birth-hour rectification & invariant intersection."""

from __future__ import annotations

import json
import math
from collections.abc import Mapping, Sequence
from typing import Any

from sovana.geo_time.ephemeris import BRANCHES_VI, floor_mod, js_round
from sovana.geo_time.models import SovanaModel
from sovana.rust_bridge import get_rust_engine, to_plain, to_rust_json
from sovana.solver.data import load_public_rectification_questions_raw
from sovana.solver.models import (
    BirthTimeCertaintyMode,
    BirthTimeWindow,
    ChartPredicate,
    ChartRectificationFeatures,
    InvariantIntersectionReport,
    QuestionSelectionResult,
    RectificationCandidate,
    RectificationQuestion,
    RectificationSession,
    RectificationState,
    SolverReportIR,
)

MICRO_SCALE = 1_000_000
_ALLOWED_CATEGORIES = frozenset(("RETRODICTIVE_TIMELINE", "SOMATIC_MEDICAL", "KINSHIP_TOPOLOGY"))


def normalize_micro_probs(weights: Sequence[int]) -> list[int]:
    n = len(weights)
    if n == 0:
        raise ValueError("Cannot normalize empty probability weight vector")
    ints = [max(0, int(w)) for w in weights]
    total = sum(ints)
    eff = [1] * n if total == 0 else ints
    eff_sum = n if total == 0 else total
    quotients: list[int] = []
    remainders: list[tuple[int, int]] = []
    for i, w in enumerate(eff):
        q, r = divmod(w * MICRO_SCALE, eff_sum)
        quotients.append(q)
        remainders.append((r, i))
    remainders.sort(key=lambda item: (-item[0], item[1]))
    for k in range(MICRO_SCALE - sum(quotients)):
        quotients[remainders[k][1]] += 1
    return quotients


def compute_entropy_millibits(probs_micro: Sequence[int]) -> int:
    h = 0.0
    for p in probs_micro:
        if p > 0:
            r = p / MICRO_SCALE
            h -= r * math.log2(r)
    return js_round(max(0.0, h) * 1000.0)


def load_public_rectification_questions() -> list[RectificationQuestion]:
    return [
        RectificationQuestion.model_validate(q) for q in load_public_rectification_questions_raw()
    ]


PUBLIC_RECTIFICATION_QUESTIONS: list[RectificationQuestion] = load_public_rectification_questions()


def validate_question_bank(
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]],
) -> list[RectificationQuestion]:
    out: list[RectificationQuestion] = []
    for raw in question_bank:
        if isinstance(raw, Mapping):
            cat = raw.get("category")
            if cat not in _ALLOWED_CATEGORIES:
                raise ValueError(
                    f"Anti-Barnum violation in question '{raw.get('id')}': category '{cat}'"
                )
            q = RectificationQuestion.model_validate(raw)
        else:
            q = raw
            if q.category not in _ALLOWED_CATEGORIES:
                raise ValueError(
                    f"Anti-Barnum violation in question '{q.id}': category '{q.category}'"
                )
        out.append(q)
    get_rust_engine().validate_question_bank(to_rust_json(out))
    return out


def _is_question_eligible_for_age(q: RectificationQuestion, user_age: int | float | None) -> bool:
    if (
        user_age is None
        or isinstance(user_age, bool)
        or not isinstance(user_age, (int, float))
        or (isinstance(user_age, float) and not math.isfinite(user_age))
    ):
        return True
    clamped = max(0, min(120, math.floor(user_age)))
    if q.min_age is not None and clamped < q.min_age:
        return False
    if q.max_age is not None and clamped > q.max_age:
        return False
    return True


def _rust_safe_age(user_age: Any) -> tuple[int | float | None, bool]:
    if user_age is None or isinstance(user_age, bool) or not isinstance(user_age, (int, float)):
        return None, False
    if isinstance(user_age, float) and not math.isfinite(user_age):
        return None, True
    if isinstance(user_age, int) and abs(user_age) > 1_000_000_000:
        return max(0, min(120, user_age)), True
    if isinstance(user_age, float) and user_age == 0.0 and math.copysign(1.0, user_age) < 0:
        return 0, True
    return user_age, False


def _sanitize_state_for_rust(
    state: RectificationState | Mapping[str, Any],
) -> tuple[dict[str, Any], Any, bool]:
    model = (
        state
        if isinstance(state, RectificationState)
        else RectificationState.model_validate(state)
    )
    raw = dict(to_plain(model))
    orig_age = raw.get("userAge")
    safe_age, restore_orig = _rust_safe_age(orig_age)
    if restore_orig:
        raw["userAge"] = safe_age
    return raw, orig_age, restore_orig


def create_initial_rectification_state(
    candidate_branches: Sequence[int] | None = None,
    prior_weights: Sequence[int] | Mapping[int, int] | None = None,
    max_questions: int = 5,
    user_age: int | float | None = None,
) -> RectificationState:
    opts: dict[str, Any] = {"maxQuestions": max_questions}
    if candidate_branches is not None:
        opts["candidateBranches"] = [int(b) for b in candidate_branches]
    if prior_weights is not None:
        opts["priorWeights"] = (
            {str(k): int(v) for k, v in prior_weights.items()}
            if isinstance(prior_weights, Mapping)
            else [int(v) for v in prior_weights]
        )
    if user_age is not None and (
        isinstance(user_age, bool) or not isinstance(user_age, (int, float))
    ):
        RectificationState.model_validate(
            {
                "status": "ACTIVE",
                "lockedShichenBranch": None,
                "maxQuestions": max_questions,
                "userAge": user_age,
                "askedQuestionIds": [],
                "entropyMillibits": 0,
                "top1ProbMicro": 0,
                "top2ProbMicro": 0,
                "candidates": [],
                "answers": [],
            }
        )
    safe_age, restore_orig = _rust_safe_age(user_age)
    if safe_age is not None:
        opts["userAge"] = safe_age
    st = RectificationState.model_validate_json(
        get_rust_engine().create_initial_rectification_state(to_rust_json(opts))
    )
    return st.model_copy(update={"user_age": user_age}) if restore_orig else st


def select_next_question(
    state: RectificationState | Mapping[str, Any],
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> QuestionSelectionResult | None:
    st_dict, _, _ = _sanitize_state_for_rust(state)
    payload: dict[str, Any] = {"state": st_dict}
    if question_bank is not None:
        validated_bank = validate_question_bank(question_bank)
        payload["questionBank"] = [to_plain(q) for q in validated_bank]
    res_json = get_rust_engine().select_next_question(to_rust_json(payload))
    return None if res_json == "null" else QuestionSelectionResult.model_validate_json(res_json)


def answer_question(
    state: RectificationState | Mapping[str, Any],
    question_id: str,
    answer_value: str,
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> RectificationState:
    st_dict, orig_age, restore_orig = _sanitize_state_for_rust(state)
    payload: dict[str, Any] = {
        "state": st_dict,
        "questionId": question_id,
        "answerValue": answer_value,
    }
    if question_bank is not None:
        validated_bank = validate_question_bank(question_bank)
        payload["questionBank"] = [to_plain(q) for q in validated_bank]
    nxt = RectificationState.model_validate_json(
        get_rust_engine().answer_question(to_rust_json(payload))
    )
    return nxt.model_copy(update={"user_age": orig_age}) if restore_orig else nxt


def compute_invariant_intersection(
    candidate_reports: Sequence[SolverReportIR | Mapping[str, Any]],
    bazi: SovanaModel | Mapping[str, Any],
    probs_or_state: Sequence[int] | RectificationState | Mapping[str, Any] | None = None,
) -> InvariantIntersectionReport:
    reports_plain = [to_plain(r) for r in candidate_reports]
    if (
        reports_plain
        and isinstance(reports_plain[0], dict)
        and "report" in reports_plain[0]
        and "probMicro" in reports_plain[0]
    ):
        cands = [
            RectificationCandidate(
                shichen_branch=floor_mod(int(w.get("shichenBranch", idx)), 12),
                shichen_branch_vi=BRANCHES_VI[floor_mod(int(w.get("shichenBranch", idx)), 12)],
                prob_micro=int(w["probMicro"]),
            )
            for idx, w in enumerate(reports_plain)
        ]
        synth = RectificationState(
            status="INVARIANT_INTERSECTION",
            locked_shichen_branch=None,
            max_questions=0,
            user_age=None,
            asked_question_ids=[],
            entropy_millibits=0,
            top1_prob_micro=0,
            top2_prob_micro=0,
            candidates=cands,
            answers=[],
        )
        payload: dict[str, Any] = {
            "candidateReports": [w["report"] for w in reports_plain],
            "bazi": bazi,
            "state": synth,
        }
    else:
        payload = {"candidateReports": reports_plain, "bazi": bazi}
        if isinstance(probs_or_state, (RectificationState, Mapping)):
            st_dict, _, _ = _sanitize_state_for_rust(probs_or_state)
            payload["state"] = st_dict
        elif probs_or_state is not None:
            payload["probs"] = [int(p) for p in probs_or_state]
    return InvariantIntersectionReport.model_validate_json(
        get_rust_engine().compute_invariant_intersection(to_rust_json(payload))
    )


def compute_certainty_prior_weights(
    mode: BirthTimeCertaintyMode,
    ambiguous_branches: Sequence[int] = (),
    center_branch: int | None = None,
    window: BirthTimeWindow | None = None,
) -> list[int]:
    payload: dict[str, Any] = {
        "mode": mode,
        "ambiguousBranches": [int(b) for b in ambiguous_branches],
    }
    if center_branch is not None:
        payload["centerBranch"] = int(center_branch)
    if window is not None:
        payload["window"] = window
    return [
        int(x)
        for x in json.loads(
            get_rust_engine().compute_certainty_prior_weights(to_rust_json(payload))
        )
    ]


def eval_chart_predicate(predicate: ChartPredicate, chart: SovanaModel | Mapping[str, Any]) -> bool:
    payload = {"predicate": predicate, "chart": to_plain(chart)}
    return bool(json.loads(get_rust_engine().eval_chart_predicate(to_rust_json(payload))))


def extract_chart_rectification_features(
    chart: SovanaModel | Mapping[str, Any],
) -> ChartRectificationFeatures:
    return ChartRectificationFeatures.model_validate_json(
        get_rust_engine().extract_chart_rectification_features(to_rust_json(chart))
    )


def compile_chart_conditioned_bank(
    candidate_charts: Sequence[SovanaModel | Mapping[str, Any]],
    bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> list[RectificationQuestion]:
    sess = create_rectification_session_from_charts(candidate_charts, question_bank=bank)
    return list(sess.compiled_bank)


def create_rectification_session_from_charts(
    candidate_charts: Sequence[SovanaModel | Mapping[str, Any]],
    mode: BirthTimeCertaintyMode = "UNKNOWN",
    birth_time_window: BirthTimeWindow | None = None,
    ambiguous_branches: Sequence[int] = (),
    center_branch: int | None = None,
    max_questions: int | None = None,
    user_age: int | float | None = None,
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> RectificationSession:
    opts: dict[str, Any] = {
        "mode": mode,
        "ambiguousBranches": [int(b) for b in ambiguous_branches],
    }
    if birth_time_window is not None:
        opts["birthTimeWindow"] = birth_time_window
    if center_branch is not None:
        opts["centerBranch"] = int(center_branch)
    if max_questions is not None:
        opts["maxQuestions"] = int(max_questions)
    safe_age, restore_orig = _rust_safe_age(user_age)
    if safe_age is not None:
        opts["userAge"] = safe_age
    if question_bank is not None:
        validated_bank = validate_question_bank(question_bank)
        opts["questionBank"] = [to_plain(q) for q in validated_bank]
    payload = {"candidateCharts": [to_plain(c) for c in candidate_charts], "options": opts}
    sess = RectificationSession.model_validate_json(
        get_rust_engine().create_rectification_session_from_charts(to_rust_json(payload))
    )
    if restore_orig:
        sess = sess.model_copy(
            update={"state": sess.state.model_copy(update={"user_age": user_age})}
        )
    return sess
