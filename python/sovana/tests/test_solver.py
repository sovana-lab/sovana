"""Tests for sovana.solver: Confluence, Paraconsistent DAG, Shannon-Entropy, and Lockstep."""

from __future__ import annotations

import json
import pathlib
import random
import subprocess

import pytest
from sovana.geo_time import canonical_json, normalize_birth_temporal, sha256_canonical
from sovana.kernel import compile_chart_ir
from sovana.solver import (
    PUBLIC_RECTIFICATION_QUESTIONS,
    answer_question,
    compute_entropy_millibits,
    compute_invariant_intersection,
    create_initial_rectification_state,
    evaluate_rules_dag,
    load_sample_rules,
    normalize_micro_probs,
    select_next_question,
    validate_question_bank,
)

REPO_ROOT = pathlib.Path(__file__).resolve().parents[3]


def test_church_rosser_confluence_20_permutations() -> None:
    rules = load_sample_rules()
    assert len(rules) == 56

    temporal = normalize_birth_temporal(
        1980,
        8,
        15,
        10,
        30,
        "Đà Nẵng",
        migration_destination="TP. Hồ Chí Minh",
    )
    chart = compile_chart_ir(temporal, "male", cast_mai_hoa=True)

    baseline = evaluate_rules_dag(chart, rules)
    baseline_sha = sha256_canonical(baseline)
    baseline_json = canonical_json(baseline)
    assert baseline.total_rules_evaluated == 56
    assert baseline.strata_evaluated == [1, 2]
    assert len(baseline.nodes) > 0

    rng = random.Random(20261125)
    for _ in range(20):
        shuffled = list(rules)
        rng.shuffle(shuffled)
        rep = evaluate_rules_dag(chart, shuffled)
        assert sha256_canonical(rep) == baseline_sha
        assert canonical_json(rep) == baseline_json


def test_paraconsistent_cross_silo_conflict_can_canh() -> None:
    temporal = normalize_birth_temporal(1980, 8, 15, 10, 30, "Đà Nẵng")
    chart = compile_chart_ir(temporal, "male")
    assert chart.temporal.pillars.lunar_year_pillar.stem_index == 6  # Can Canh

    report = evaluate_rules_dag(chart)
    node_ids = {n.node_id for n in report.nodes}

    assert {"NP-017", "TT-007", "NP-018", "TT-008", "CR-006"}.issubset(node_ids)

    cross_conflicts = [c for c in report.conflicts if c.kind == "CROSS_SILO"]
    assert len(cross_conflicts) >= 2

    by_domain = {c.domain: c for c in cross_conflicts}
    assert "TT-007" in by_domain["tai"].positive_node_ids
    assert "NP-017" in by_domain["tai"].negative_node_ids
    assert "NP-018" in by_domain["phuc"].positive_node_ids
    assert "TT-008" in by_domain["phuc"].negative_node_ids


def test_shortest_proof_depth_and_extended_ast_ops() -> None:
    temporal = normalize_birth_temporal(1996, 5, 20, 4, 0, "Hà Nội")
    chart = compile_chart_ir(temporal, "female", liuyao_lines=[9, 7, 8, 6, 7, 8])

    custom_rules = [
        {
            "id": "R-S1-FAST",
            "silo": "bazi",
            "stratum": 1,
            "domain": "quan",
            "polarity": "CAT",
            "when": {
                "op": "day_stem_in",
                "stems": [chart.temporal.pillars.day_pillar.stem_index],
            },
            "claimVi": "Nhật can hợp cách",
            "actionableAdviceVi": "Phát huy chuyên môn cốt lõi",
            "classicalSource": "Cùng Thông Bảo Giám",
            "careerCategories": ["TECH", "RESEARCH"],
        },
        {
            "id": "R-S1-MONTH",
            "silo": "bazi",
            "stratum": 1,
            "domain": "quan",
            "polarity": "HUNG",
            "when": {
                "op": "and",
                "args": [
                    {
                        "op": "month_branch_in",
                        "branches": [chart.temporal.pillars.bazi_month_pillar.branch_index],
                    },
                    {"op": "liuyao_has_moving", "value": True},
                ],
            },
            "claimVi": "Nguyệt lệnh kiêm hào động cảnh báo biến chuyển",
            "classicalSource": "Tăng San Bốc Dịch",
        },
        {
            "id": "R-S2-CHAIN",
            "silo": "bazi",
            "stratum": 2,
            "domain": "quan",
            "polarity": "CAT",
            "when": {"op": "derived_node", "nodeId": "R-S1-FAST"},
            "claimVi": "Suy diễn tầng 2",
            "classicalSource": "Test",
        },
        {
            "id": "R-S3-DIAMOND",
            "silo": "cross",
            "stratum": 3,
            "domain": "quan",
            "polarity": "CAT",
            "when": {
                "op": "or",
                "args": [
                    {"op": "derived_node", "nodeId": "R-S2-CHAIN"},
                    {"op": "derived_node", "nodeId": "R-S1-FAST"},
                ],
            },
            "claimVi": "Hội tụ đường chứng minh ngắn nhất",
            "classicalSource": "Test",
        },
    ]

    rep_ok = evaluate_rules_dag(chart, custom_rules, {"careerCategory": "TECH"})
    diamond = next(n for n in rep_ok.nodes if n.node_id == "R-S3-DIAMOND")
    assert diamond.proof_depth == 2
    assert diamond.parent_node_ids == ["R-S1-FAST"]
    assert any(
        c.kind == "INTRA_SILO_PARACONSISTENT" and c.domain == "quan" for c in rep_ok.conflicts
    )

    rep_filtered = evaluate_rules_dag(chart, custom_rules, {"careerCategory": "FINANCE"})
    assert all(n.node_id != "R-S1-FAST" for n in rep_filtered.nodes)


def test_anti_barnum_guard_rejects_personality_questions() -> None:
    bad_bank = [
        {
            "id": "BARNUM-001",
            "category": "PERSONALITY_TRAIT",
            "promptVi": "Bạn có phải người vừa cầu toàn vừa linh hoạt không?",
            "options": [
                {"id": "YES", "labelVi": "Có"},
                {"id": "NO", "labelVi": "Không"},
            ],
            "likelihoodMatrixMicro": {
                "YES": [500_000] * 12,
                "NO": [500_000] * 12,
            },
        }
    ]
    with pytest.raises(ValueError, match="Anti-Barnum violation"):
        validate_question_bank(bad_bank)


def test_shannon_entropy_convergence_gio_dan_and_all_12_shichen() -> None:
    for true_branch in range(12):
        state = create_initial_rectification_state(user_age=28)
        assert state.entropy_millibits == 3585
        assert sum(c.prob_micro for c in state.candidates) == 1_000_000

        steps = 0
        while state.status == "ACTIVE":
            sel = select_next_question(state, PUBLIC_RECTIFICATION_QUESTIONS)
            assert sel is not None
            assert sel.expected_info_gain_millibits > 0

            q = sel.question
            mat = q.likelihood_matrix_micro
            best_opt_id = max(q.options, key=lambda o: mat[o.id][true_branch]).id
            state = answer_question(state, q.id, best_opt_id, PUBLIC_RECTIFICATION_QUESTIONS)
            assert sum(c.prob_micro for c in state.candidates) == 1_000_000
            steps += 1

        assert steps <= 4
        assert state.status == "LOCKED"
        assert state.locked_shichen_branch == true_branch
        assert state.top1_prob_micro >= 800_000
        assert state.top1_prob_micro >= 3 * state.top2_prob_micro


def test_safety_brake_invariant_intersection_fallback() -> None:
    state = create_initial_rectification_state(candidate_branches=[1, 2], max_questions=5)
    assert compute_entropy_millibits(normalize_micro_probs([1, 1])) == 1000

    while state.status == "ACTIVE":
        sel = select_next_question(state)
        assert sel is not None
        state = answer_question(state, sel.question_id, "OPT_NA")

    assert state.status == "INVARIANT_INTERSECTION"
    assert state.locked_shichen_branch is None
    assert len(state.answers) == 5

    t_suu = normalize_birth_temporal(1990, 6, 15, 2, 0, "Hà Nội")
    t_dan = normalize_birth_temporal(1990, 6, 15, 4, 0, "Hà Nội")
    c_suu = compile_chart_ir(t_suu, "male")
    c_dan = compile_chart_ir(t_dan, "male")
    r_suu = evaluate_rules_dag(c_suu)
    r_dan = evaluate_rules_dag(c_dan)

    inter = compute_invariant_intersection([r_suu, r_dan], c_dan.bazi, state)
    assert inter.mode == "INVARIANT_INTERSECTION"
    assert inter.surviving_candidate_count == 2
    assert inter.surviving_branches == [1, 2]
    assert inter.invariant_bazi_pillars.day_pillar == c_suu.bazi.day_pillar.pillar

    suu_ids = {n.node_id for n in r_suu.nodes}
    dan_ids = {n.node_id for n in r_dan.nodes}
    for node in inter.invariant_nodes:
        assert node.node_id in suu_ids
        assert node.node_id in dan_ids


def test_cross_runtime_ts_python_sha256_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("@sovana/solver dist not built yet")

    temporal = normalize_birth_temporal(
        1980,
        8,
        15,
        10,
        30,
        "Đà Nẵng",
        migration_destination="TP. Hồ Chí Minh",
    )
    chart = compile_chart_ir(temporal, "male", cast_mai_hoa=True)
    dag_sha_py = sha256_canonical(evaluate_rules_dag(chart))

    st = create_initial_rectification_state(user_age=30)
    sel_sha_py = sha256_canonical(select_next_question(st))
    st = answer_question(st, "Q-02", "OPT_HOA_CUC")
    st = answer_question(st, "Q-01", "OPT_DAWN_MORN")
    st = answer_question(st, "Q-03", "OPT_TU_SINH")
    rect_sha_py = sha256_canonical(st)

    node_script = (
        "import { normalizeBirthTemporal } from './packages/geo-time/dist/index.js';"
        "import { compileChartIR } from './packages/kernel/dist/index.js';"
        "import { answerQuestion, createInitialRectificationState, evaluateRulesDAG, "
        "selectNextQuestion, sha256Canonical } from './packages/solver/dist/index.js';"
        "const t = normalizeBirthTemporal({ year: 1980, month: 8, day: 15, hour: 10, "
        "minute: 30, location: 'Đà Nẵng', migrationDestination: 'TP. Hồ Chí Minh' });"
        "const c = compileChartIR({ temporal: t, gender: 'male', castMaiHoa: true });"
        "const dagSha = sha256Canonical(evaluateRulesDAG(c));"
        "let st = createInitialRectificationState({ userAge: 30 });"
        "const selSha = sha256Canonical(selectNextQuestion(st));"
        "st = answerQuestion(st, 'Q-02', 'OPT_HOA_CUC');"
        "st = answerQuestion(st, 'Q-01', 'OPT_DAWN_MORN');"
        "st = answerQuestion(st, 'Q-03', 'OPT_TU_SINH');"
        "const rectSha = sha256Canonical(st);"
        "console.log(JSON.stringify({ dagSha, selSha, rectSha }));"
    )
    out = subprocess.check_output(
        ["node", "--input-type=module", "-e", node_script],
        cwd=REPO_ROOT,
        text=True,
        encoding="utf-8",
    )
    ts_hashes = json.loads(out.strip())
    assert dag_sha_py == ts_hashes["dagSha"]
    assert sel_sha_py == ts_hashes["selSha"]
    assert rect_sha_py == ts_hashes["rectSha"]
