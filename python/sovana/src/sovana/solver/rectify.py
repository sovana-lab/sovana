"""Thin PyO3 wrapper for Bayesian birth-hour rectification & invariant intersection."""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any, Literal

from sovana.geo_time.ephemeris import BRANCHES_VI, floor_mod, js_round
from sovana.geo_time.models import SovanaModel
from sovana.kernel.models import ZiweiChartIR
from sovana.kernel.sihua import find_ziwei_palace, normalize_palace_key
from sovana.rust_bridge import get_rust_engine, to_plain, to_rust_json
from sovana.solver.data import load_public_rectification_questions_raw
from sovana.solver.models import (
    BirthTimeCertaintyMode,
    BirthTimeWindow,
    ChartPredicate,
    ChartRectificationFeatures,
    InvariantIntersectionReport,
    MenhBranchGroup,
    QuestionSelectionResult,
    RectificationCandidate,
    RectificationQuestion,
    RectificationSession,
    RectificationState,
    SolverReportIR,
)

MICRO_SCALE = 1_000_000
_ALLOWED_CATEGORIES = frozenset(("RETRODICTIVE_TIMELINE", "SOMATIC_MEDICAL", "KINSHIP_TOPOLOGY"))
_MENH_GROUP_BRANCHES: dict[MenhBranchGroup, tuple[int, ...]] = {
    "TU_CHINH": (0, 3, 6, 9),
    "TU_MO": (1, 4, 7, 10),
    "TU_SINH": (2, 5, 8, 11),
}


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
        scaled = w * MICRO_SCALE
        q, r = divmod(scaled, eff_sum)
        quotients.append(q)
        remainders.append((r, i))
    deficit = MICRO_SCALE - sum(quotients)
    remainders.sort(key=lambda item: (-item[0], item[1]))
    for k in range(deficit):
        quotients[remainders[k][1]] += 1
    return quotients


def compute_entropy_millibits(probs_micro: Sequence[int]) -> int:
    h = 0.0
    for p in probs_micro:
        if p > 0:
            ratio = p / MICRO_SCALE
            h -= ratio * math.log2(ratio)
    return js_round(max(0.0, h) * 1000.0)


def load_public_rectification_questions() -> list[RectificationQuestion]:
    return [
        RectificationQuestion.model_validate(q) for q in load_public_rectification_questions_raw()
    ]


PUBLIC_RECTIFICATION_QUESTIONS: list[RectificationQuestion] = load_public_rectification_questions()


def _get_raw_likelihood(q: RectificationQuestion, opt_idx: int, opt_id: str, branch: int) -> float:
    b = floor_mod(branch, 12)
    mat = q.likelihood_matrix_micro
    if isinstance(mat, list):
        if opt_idx >= len(mat) or b >= len(mat[opt_idx]):
            raise ValueError(f"Missing likelihood for '{q.id}' option '{opt_id}' branch {b}")
        return float(mat[opt_idx][b])
    entry = mat.get(opt_id)
    if entry is None:
        raise ValueError(f"Missing likelihood row for '{q.id}' option '{opt_id}'")
    if isinstance(entry, list):
        if b >= len(entry):
            raise ValueError(f"Likelihood array for '{q.id}' option '{opt_id}' missing branch {b}")
        return float(entry[b])
    val = entry.get(str(b))
    if val is None:
        raise ValueError(f"Likelihood map for '{q.id}' option '{opt_id}' missing branch '{b}'")
    return float(val)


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
        if len(q.options) < 2:
            raise ValueError(f"Rectification question '{q.id}' must define at least 2 options")
        for idx, opt in enumerate(q.options):
            for b in range(12):
                val = _get_raw_likelihood(q, idx, opt.id, b)
                if not math.isfinite(val) or val <= 0:
                    raise ValueError(
                        f"Invalid likelihood {val} in '{q.id}' option '{opt.id}' branch {b}"
                    )
        out.append(q)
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
        if isinstance(prior_weights, Mapping):
            opts["priorWeights"] = {str(k): int(v) for k, v in prior_weights.items()}
        else:
            opts["priorWeights"] = [int(v) for v in prior_weights]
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
    if restore_orig:
        st = st.model_copy(update={"user_age": user_age})
    return st


def _sanitize_state_for_rust(
    state: RectificationState | Mapping[str, Any],
) -> tuple[dict[str, Any], Any, bool]:
    raw = dict(to_plain(state))
    orig_age = raw.get("userAge")
    safe_age, restore_orig = _rust_safe_age(orig_age)
    if restore_orig:
        raw["userAge"] = safe_age
    return raw, orig_age, restore_orig


def select_next_question(
    state: RectificationState | Mapping[str, Any],
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> QuestionSelectionResult | None:
    st_dict, _, _ = _sanitize_state_for_rust(state)
    payload: dict[str, Any] = {"state": st_dict}
    if question_bank is not None:
        validate_question_bank(question_bank)
        payload["questionBank"] = [to_plain(q) for q in question_bank]
    res_json = get_rust_engine().select_next_question(to_rust_json(payload))
    if res_json == "null":
        return None
    return QuestionSelectionResult.model_validate_json(res_json)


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
        validate_question_bank(question_bank)
        payload["questionBank"] = [to_plain(q) for q in question_bank]
    nxt = RectificationState.model_validate_json(
        get_rust_engine().answer_question(to_rust_json(payload))
    )
    if restore_orig:
        nxt = nxt.model_copy(update={"user_age": orig_age})
    return nxt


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
    if mode == "UNKNOWN":
        return [1] * 12
    if mode == "TIME_WINDOW":
        w = [5] * 12
        if window == "SANG":
            for b in (3, 4, 5):
                w[b] = 280
            for b in (2, 6):
                w[b] = 65
            return w
        if window == "TRUA":
            w = [8] * 12
            w[6] = 500
            for b in (5, 7):
                w[b] = 190
            for b in (4, 8):
                w[b] = 30
            return w
        if window == "CHIEU":
            for b in (7, 8, 9):
                w[b] = 280
            for b in (6, 10):
                w[b] = 65
            return w
        if window == "TOI":
            w = [7] * 12
            for b in (9, 10):
                w[b] = 320
            w[11] = 220
            for b in (8, 0):
                w[b] = 45
            return w
        if window == "DEM":
            for b in (11, 0, 1, 2):
                w[b] = 225
            for b in (10, 3):
                w[b] = 35
            return w
        return [1] * 12
    uniq = list(dict.fromkeys(floor_mod(int(b), 12) for b in ambiguous_branches))
    center = (
        floor_mod(int(center_branch), 12) if center_branch is not None else (uniq[0] if uniq else 0)
    )
    if len(uniq) >= 2:
        w = [10] * 12
        for b in uniq:
            w[b] = 450
        w[center] = 480
        return w
    w = [20] * 12
    w[floor_mod(center - 1, 12)] = 120
    w[floor_mod(center + 1, 12)] = 120
    w[center] = 700
    return w


def _as_ziwei(chart: SovanaModel | Mapping[str, Any]) -> tuple[ZiweiChartIR, int, str]:
    raw = to_plain(chart)
    ziwei = ZiweiChartIR.model_validate(raw["ziweiNamPhai"])
    tst = raw["temporal"]["trueSolarTime"]
    return ziwei, int(tst["shichenBranch"]), str(tst["shichenBranchVi"])


def eval_chart_predicate(predicate: ChartPredicate, chart: SovanaModel | Mapping[str, Any]) -> bool:
    ziwei, shichen_branch, _ = _as_ziwei(chart)
    op = predicate.get("op")
    if op == "always":
        return True
    if op == "otherwise":
        return False
    if op == "shichen_in":
        return shichen_branch in predicate.get("branches", [])
    if op == "menh_vo_chinh_dieu":
        menh = ziwei.palaces[ziwei.menh_branch]
        return bool(menh.vo_chinh_dieu) == bool(predicate.get("expected"))
    if op == "menh_branch_parity":
        return floor_mod(ziwei.menh_branch, 2) == int(predicate.get("parity", -1))
    if op == "menh_branch_group":
        return floor_mod(ziwei.menh_branch, 12) in _MENH_GROUP_BRANCHES[predicate["group"]]
    if op == "cuc_in":
        cucs = predicate.get("cucNumbers") or predicate.get("cuc_numbers") or []
        return ziwei.cuc_number in cucs
    if op == "than_palace_in":
        than = next(
            (p for p in ziwei.palaces if p.is_than or p.branch_index == ziwei.than_branch),
            None,
        )
        if than is None:
            return False
        actual = normalize_palace_key(than.palace_name)
        return any(normalize_palace_key(p) == actual for p in predicate.get("palaces", []))
    if op == "palace_has_any_star":
        pal = find_ziwei_palace(ziwei, str(predicate.get("palace", "")))
        if pal is None:
            return False
        stars = set(predicate.get("stars", []))
        return any(s.name in stars for s in pal.major_stars) or any(
            s.name in stars for s in pal.minor_stars
        )
    if op == "palace_has_sihua":
        pal = find_ziwei_palace(ziwei, str(predicate.get("palace", "")))
        if pal is None:
            return False
        ts = set(predicate.get("transforms", []))
        return any(s.sihua_transform in ts for s in pal.major_stars) or any(
            s.sihua_transform in ts for s in pal.minor_stars
        )
    if op == "palace_has_tuan_triet":
        pal = find_ziwei_palace(ziwei, str(predicate.get("palace", "")))
        return bool(pal and (pal.tuan_trung or pal.triet_lo))
    if op == "and":
        return all(eval_chart_predicate(a, chart) for a in predicate.get("args", []))
    if op == "or":
        return any(eval_chart_predicate(a, chart) for a in predicate.get("args", []))
    return False


def extract_chart_rectification_features(
    chart: SovanaModel | Mapping[str, Any],
) -> ChartRectificationFeatures:
    ziwei, sb, sb_vi = _as_ziwei(chart)
    menh = ziwei.palaces[ziwei.menh_branch]
    than = next(
        (p for p in ziwei.palaces if p.is_than or p.branch_index == ziwei.than_branch),
        ziwei.palaces[ziwei.than_branch],
    )
    tags: dict[str, list[str]] = {}
    for p in ziwei.palaces:
        t: list[str] = []
        for s in p.major_stars:
            t.append(s.name)
            if s.sihua_transform:
                t.append(s.sihua_transform)
        for s in p.minor_stars:
            if s.category != "ring":
                t.append(s.name)
            if s.sihua_transform:
                t.append(s.sihua_transform)
        if p.tuan_trung:
            t.append("Tuần")
        if p.triet_lo:
            t.append("Triệt")
        tags[p.palace_name] = t
    parity: Literal[0, 1] = 0 if floor_mod(ziwei.menh_branch, 2) == 0 else 1
    return ChartRectificationFeatures(
        shichen_branch=sb,
        shichen_branch_vi=sb_vi,
        menh_branch=ziwei.menh_branch,
        than_branch=ziwei.than_branch,
        than_palace_name=than.palace_name,
        cuc_number=ziwei.cuc_number,
        menh_vo_chinh_dieu=bool(menh.vo_chinh_dieu),
        menh_parity=parity,
        menh_major_stars=[s.name for s in menh.major_stars],
        palace_signature_tags=tags,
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
        validate_question_bank(question_bank)
        opts["questionBank"] = [to_plain(q) for q in question_bank]
    payload = {"candidateCharts": [to_plain(c) for c in candidate_charts], "options": opts}
    sess = RectificationSession.model_validate_json(
        get_rust_engine().create_rectification_session_from_charts(to_rust_json(payload))
    )
    if restore_orig:
        sess = sess.model_copy(
            update={"state": sess.state.model_copy(update={"user_age": user_age})}
        )
    return sess
