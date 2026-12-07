"""Tests for sovana.solver: Confluence, Paraconsistent DAG, Shannon-Entropy, and Lockstep."""

from __future__ import annotations

import json
import math
import pathlib
import random
import re
import subprocess

import pytest
from pydantic import ValidationError
from sovana.geo_time import canonical_json, normalize_birth_temporal, sha256_canonical
from sovana.kernel import compile_chart_ir
from sovana.solver import (
    CAT_AUX_STARS,
    PUBLIC_RECTIFICATION_QUESTIONS,
    SAT_AUX_STARS,
    STRONG_SAT_STARS,
    answer_question,
    compute_certainty_prior_weights,
    compute_entropy_millibits,
    compute_expert_palace_scores,
    compute_invariant_intersection,
    create_initial_rectification_state,
    create_rectification_session_from_charts,
    eval_chart_predicate,
    evaluate_hop_ban,
    evaluate_rules_dag,
    get_effective_major_stars,
    load_sample_rules,
    normalize_micro_probs,
    score_tier_from_number,
    select_next_question,
    validate_question_bank,
)
from sovana.solver.models import RectificationOption, RectificationQuestion
from sovana.solver.rectify import _is_question_eligible_for_age

REPO_ROOT = pathlib.Path(__file__).resolve().parents[3]


def test_church_rosser_confluence_20_permutations() -> None:
    rules = load_sample_rules()
    assert len(rules) == 72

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
    assert baseline.total_rules_evaluated == 72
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
        pytest.skip("sovana-solver dist not built yet")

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


def test_extended_ziwei_ops_and_liuyao_flags_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    temporal = normalize_birth_temporal(1980, 8, 15, 0, 30, "Đà Nẵng")
    base_chart = compile_chart_ir(temporal, "male", liuyao_lines=[7, 8, 7, 8, 7, 8])
    chart_dict = base_chart.to_canonical_dict()

    zw_np = chart_dict["ziweiNamPhai"]
    zw_tt = chart_dict["ziweiToanThu"]
    menh_p = next(p for p in zw_np["palaces"] if p["palaceName"] == "Mệnh")
    than_p = next(
        p for p in zw_np["palaces"] if p["isThan"] or p["branchIndex"] == zw_np["thanBranch"]
    )
    no_boc_tt = next(p for p in zw_tt["palaces"] if p["palaceName"] == "Nô Bộc")
    vcd_palace = next(p for p in zw_np["palaces"] if len(p["majorStars"]) == 0)
    pop_palace = next(p for p in zw_np["palaces"] if len(p["majorStars"]) >= 1)

    b_menh = int(menh_p["branchIndex"])
    rel_targets = {
        "opposite": (b_menh + 6) % 12,
        "prev": (b_menh + 11) % 12,
        "next": (b_menh + 1) % 12,
        "nhi_hop": (13 - b_menh) % 12,
    }

    def first_star(branch_idx: int) -> str:
        pal = next(p for p in zw_np["palaces"] if p["branchIndex"] == branch_idx)
        if pal["majorStars"]:
            return str(pal["majorStars"][0]["name"])
        if pal["minorStars"]:
            return str(pal["minorStars"][0]["name"])
        return str(pal["thaiTueStar"])

    two_star_pal = next(
        p
        for p in sorted(zw_np["palaces"], key=lambda x: int(x["branchIndex"]))
        if len(p["majorStars"]) + len(p["minorStars"]) >= 2
    )
    two_stars = [
        str(s["name"]) for s in (two_star_pal["majorStars"] + two_star_pal["minorStars"])[:2]
    ]
    sorted_two = sorted(set(two_stars))

    ly = chart_dict["liuyao"]
    assert ly is not None
    the_idx = next(i for i, ln in enumerate(ly["lines"]) if ln["isThe"])
    the_branch = int(ly["lines"][the_idx]["branchIndex"])
    mod_lines = []
    for i, ln in enumerate(ly["lines"]):
        copy_ln = dict(ln)
        if i == the_idx:
            copy_ln["isMoving"] = False
            copy_ln["elementVi"] = "Hỏa"
            copy_ln["isTuanKhong"] = True
            copy_ln["isNguyetPha"] = False
        elif i == 0:
            copy_ln["isTuanKhong"] = False
            copy_ln["isNguyetPha"] = True
        else:
            copy_ln["isTuanKhong"] = False
            copy_ln["isNguyetPha"] = False
        mod_lines.append(copy_ln)

    chart_dict["liuyao"] = {
        **ly,
        "monthBranchIndex": 2,
        "nhatThanBranch": (the_branch + 6) % 12,
        "lines": mod_lines,
        "phucThan": [
            {
                "lineNumber": 1,
                "missingRelativeVi": "Thê Tài",
                "stemIndex": 0,
                "branchIndex": 4,
                "branchVi": "Thìn",
                "elementVi": "Hỏa",
                "phiThanBranchVi": "Dần",
                "phiThanElementVi": "Mộc",
                "phiThanRelativeVi": "Huynh Đệ",
                "phiSinhPhuc": True,
                "phiKhacPhuc": False,
                "phucKhacPhi": False,
                "phiBlocksPhuc": False,
                "status": "HUU_DUNG",
                "reasonsVi": [],
            },
            {
                "lineNumber": 2,
                "missingRelativeVi": "Quan Quỷ",
                "stemIndex": 1,
                "branchIndex": 6,
                "branchVi": "Ngọ",
                "elementVi": "Mộc",
                "phiThanBranchVi": "Thân",
                "phiThanElementVi": "Kim",
                "phiThanRelativeVi": "Phụ Mẫu",
                "phiSinhPhuc": False,
                "phiKhacPhuc": True,
                "phucKhacPhi": False,
                "phiBlocksPhuc": False,
                "status": "VO_DUNG",
                "reasonsVi": [],
            },
        ],
    }

    rules = [
        {
            "id": "PY-BRANCH-THAN",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_branch_in",
                "palace": "Thân",
                "branches": [than_p["branchIndex"]],
            },
            "claimVi": "Cung Thân hợp chi",
            "classicalSource": "Test",
        },
        {
            "id": "PY-BRANCH-NOBOC-TT",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_branch_in",
                "palace": "Giao Hữu",
                "branches": [no_boc_tt["branchIndex"]],
                "silo": "toan-thu",
            },
            "claimVi": "Giao Hữu Toàn Thư",
            "classicalSource": "Test",
        },
        {
            "id": "PY-REL-OPP",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "star_in_relative_palace",
                "palace": "Mệnh",
                "relation": "opposite",
                "star": first_star(rel_targets["opposite"]),
            },
            "claimVi": "Đối cung",
            "classicalSource": "Test",
        },
        {
            "id": "PY-REL-PREV",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "star_in_relative_palace",
                "palace": "Mệnh",
                "relation": "prev",
                "star": first_star(rel_targets["prev"]),
            },
            "claimVi": "Giáp tiền",
            "classicalSource": "Test",
        },
        {
            "id": "PY-REL-NEXT",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "star_in_relative_palace",
                "palace": "Mệnh",
                "relation": "next",
                "star": first_star(rel_targets["next"]),
            },
            "claimVi": "Giáp hậu",
            "classicalSource": "Test",
        },
        {
            "id": "PY-REL-NHIHOP",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "star_in_relative_palace",
                "palace": "Mệnh",
                "relation": "nhi_hop",
                "star": first_star(rel_targets["nhi_hop"]),
            },
            "claimVi": "Nhị hợp",
            "classicalSource": "Test",
        },
        {
            "id": "PY-MAJOR-VCD",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "TRUNG",
            "when": {"op": "palace_major_count", "palace": vcd_palace["palaceName"], "exact": 0},
            "claimVi": "Vô Chính Diệu",
            "classicalSource": "Test",
        },
        {
            "id": "PY-MAJOR-RANGE",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_major_count",
                "palace": pop_palace["palaceName"],
                "min": len(pop_palace["majorStars"]),
                "max": len(pop_palace["majorStars"]),
            },
            "claimVi": "Đúng số chính tinh",
            "classicalSource": "Test",
        },
        {
            "id": "PY-STAR-COUNT",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_star_count_in",
                "palace": two_star_pal["palaceName"],
                "stars": [two_stars[0], two_stars[0], two_stars[1], "KhongTonTai"],
                "min": 2,
                "max": 2,
            },
            "claimVi": "Đếm sao duy nhất",
            "classicalSource": "Test",
        },
        {
            "id": "PY-COLOC-PALACE",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "star_co_located",
                "palace": two_star_pal["palaceName"],
                "stars": [two_stars[1], two_stars[0], two_stars[1]],
            },
            "claimVi": "Đồng cung tại cung",
            "classicalSource": "Test",
        },
        {
            "id": "PY-COLOC-ANY",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "star_co_located", "stars": [two_stars[1], two_stars[0]]},
            "claimVi": "Đồng cung bất kỳ",
            "classicalSource": "Test",
        },
        {
            "id": "PY-COLOC-EMPTY",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "HUNG",
            "when": {"op": "star_co_located", "stars": []},
            "claimVi": "Rỗng không khớp",
            "classicalSource": "Test",
        },
        {
            "id": "PY-LY-HAS-PHUC",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "TRUNG",
            "when": {"op": "liuyao_state_flag", "flag": "hasPhucThan"},
            "claimVi": "Có Phục Thần",
            "classicalSource": "Test",
        },
        {
            "id": "PY-LY-PHI-SINH",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "CAT",
            "when": {"op": "liuyao_state_flag", "flag": "phiSinhPhuc"},
            "claimVi": "Phi sinh Phục",
            "classicalSource": "Test",
        },
        {
            "id": "PY-LY-PHI-KHAC",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "HUNG",
            "when": {"op": "liuyao_state_flag", "flag": "phiKhacPhuc"},
            "claimVi": "Phi khắc Phục",
            "classicalSource": "Test",
        },
        {
            "id": "PY-LY-PHI-KP",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "HUNG",
            "when": {"op": "liuyao_state_flag", "flag": "phiLamKhongPha"},
            "claimVi": "Phi lâm Không Phá",
            "classicalSource": "Test",
        },
        {
            "id": "PY-LY-THE-AMDONG",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "CAT",
            "when": {"op": "liuyao_state_flag", "flag": "theAmDong"},
            "claimVi": "Thế Ám Động",
            "classicalSource": "Test",
        },
    ]

    rep = evaluate_rules_dag(chart_dict, rules)
    by_id = {n.node_id: n for n in rep.nodes}
    assert "PY-COLOC-EMPTY" not in by_id
    assert len(by_id) == len(rules) - 1
    assert by_id["PY-COLOC-PALACE"].matched_facts == [
        f"ziwei:nam-phai:star_co_located:{two_star_pal['palaceName']}:{'+'.join(sorted_two)}"
    ]
    assert by_id["PY-COLOC-ANY"].matched_facts == [
        f"ziwei:nam-phai:star_co_located:palace_{two_star_pal['branchIndex']}:{'+'.join(sorted_two)}"
    ]
    assert by_id["PY-LY-THE-AMDONG"].matched_facts == ["liuyao:flag:theAmDong"]

    py_sha = sha256_canonical(rep)
    node_script = (
        "import fs from 'node:fs';"
        "import { evaluateRulesDAG, sha256Canonical } from './packages/solver/dist/index.js';"
        "const payload = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "console.log(sha256Canonical(evaluateRulesDAG(payload.chart, payload.rules)));"
    )
    ts_sha = subprocess.check_output(
        ["node", "--input-type=module", "-e", node_script],
        cwd=REPO_ROOT,
        input=json.dumps({"chart": chart_dict, "rules": rules}),
        text=True,
        encoding="utf-8",
    ).strip()
    assert py_sha == ts_sha


def test_m3_ziwei_ast_ops_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    t_vcd = normalize_birth_temporal(1980, 8, 15, 0, 30, "Đà Nẵng")
    c_vcd = compile_chart_ir(t_vcd, "male")
    c_vcd_dict = c_vcd.to_canonical_dict()
    pop_pal = next(p for p in c_vcd_dict["ziweiNamPhai"]["palaces"] if not p["voChinhDieu"])

    c_tu_linh = c_vcd
    for h in range(0, 24, 2):
        t_cand = normalize_birth_temporal(1985, 6, 15, h, 0, "Hà Nội")
        cand = compile_chart_ir(t_cand, "female")
        if cand.ziwei_nam_phai.thai_tue_tam_hop_tu_linh.is_thai_tue_tu_linh_way:
            c_tu_linh = cand
            break
    assert c_tu_linh.ziwei_nam_phai.thai_tue_tam_hop_tu_linh.is_thai_tue_tu_linh_way is True

    rules_vcd = [
        {
            "id": "M3-VCD-T",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "TRUNG",
            "when": {"op": "vo_chinh_dieu", "palace": "Mệnh", "value": True},
            "claimVi": "VCD",
            "classicalSource": "Test",
        },
        {
            "id": "M3-VCD-F",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "vo_chinh_dieu", "palace": pop_pal["palaceName"], "value": False},
            "claimVi": "Non-VCD",
            "classicalSource": "Test",
        },
        {
            "id": "M3-TK",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "tam_khong_in_tam_phuong", "palace": "Mệnh", "minCount": 1},
            "claimVi": "Tam Khong",
            "classicalSource": "Test",
        },
    ]
    rules_tl = [
        {
            "id": "M3-TL-HOP",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "thai_tue_tu_linh", "scope": "tam_hop"},
            "claimVi": "Tu Linh tam hop",
            "classicalSource": "Test",
        },
        {
            "id": "M3-TL-PHUONG",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "thai_tue_tu_linh", "scope": "tam_phuong"},
            "claimVi": "Tu Linh tam phuong",
            "classicalSource": "Test",
        },
    ]

    rep1 = evaluate_rules_dag(c_vcd, rules_vcd)
    rep2 = evaluate_rules_dag(c_tu_linh, rules_tl)
    assert [n.node_id for n in rep1.nodes] == ["M3-TK", "M3-VCD-F", "M3-VCD-T"]
    assert [n.node_id for n in rep2.nodes] == ["M3-TL-HOP", "M3-TL-PHUONG"]

    node_script = (
        "import fs from 'node:fs';"
        "import { evaluateRulesDAG, sha256Canonical } from './packages/solver/dist/index.js';"
        "const payload = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const out = payload.map((x) => sha256Canonical(evaluateRulesDAG(x.chart, x.rules)));"
        "console.log(JSON.stringify(out));"
    )
    ts_shas = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps([
                {"chart": c_vcd.to_canonical_dict(), "rules": rules_vcd},
                {"chart": c_tu_linh.to_canonical_dict(), "rules": rules_tl},
            ]),
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert [sha256_canonical(rep1), sha256_canonical(rep2)] == ts_shas


def test_public_rectification_questions_zero_chi_leaks() -> None:
    leak_re = re.compile(r"\b(Tý|Sửu|Dần|Mão|Thìn|Tỵ|Ngọ|Mùi|Thân|Dậu|Tuất|Hợi|Dương chi|Âm chi)\b")
    assert len(PUBLIC_RECTIFICATION_QUESTIONS) == 12
    for q in PUBLIC_RECTIFICATION_QUESTIONS:
        assert leak_re.search(q.prompt_vi) is None
        for opt in q.options:
            assert leak_re.search(opt.label_vi) is None
        assert q.chart_predicates is not None


def test_eval_chart_predicate_ignores_borrowed_major_stars_on_vcd() -> None:
    t_vcd = normalize_birth_temporal(1980, 8, 15, 0, 30, "Đà Nẵng")
    chart = compile_chart_ir(t_vcd, "male")
    vcd_palace = next(
        p
        for p in chart.ziwei_nam_phai.palaces
        if p.vo_chinh_dieu and len(p.borrowed_major_stars) > 0
    )
    borrowed_name = vcd_palace.borrowed_major_stars[0].name
    assert (
        eval_chart_predicate(
            {
                "op": "palace_has_any_star",
                "palace": vcd_palace.palace_name,
                "stars": [borrowed_name],
            },
            chart,
        )
        is False
    )


def test_12_chart_blind_rectification_convergence_and_lockstep() -> None:
    def build_12_charts(y: int, m: int, d: int, g: str) -> list[object]:
        return [
            compile_chart_ir(normalize_birth_temporal(y, m, d, (b * 2) % 24, 0, "Hà Nội"), g)  # type: ignore[arg-type]
            for b in range(12)
        ]

    def run_to_lock(session: object, true_branch: int) -> tuple[object, int]:
        from sovana.solver import RectificationSession

        assert isinstance(session, RectificationSession)
        state = session.state
        steps = 0
        while state.status == "ACTIVE":
            sel = select_next_question(state, session.compiled_bank)
            assert sel is not None
            q = sel.question
            mat = q.likelihood_matrix_micro
            best_opt = max(q.options, key=lambda o: mat[o.id][true_branch]).id
            state = answer_question(state, q.id, best_opt, session.compiled_bank)
            steps += 1
        return state, steps

    window_branches = {
        "SANG": (3, 4, 5),
        "TRUA": (6,),
        "CHIEU": (7, 8, 9),
        "TOI": (9, 10, 11),
        "DEM": (11, 0, 1, 2),
    }

    for y, m, d, g in (
        (1990, 6, 15, "male"),
        (1980, 8, 15, "male"),
        (1985, 3, 25, "female"),
    ):
        charts = build_12_charts(y, m, d, g)
        for b in range(12):
            ex_sess = create_rectification_session_from_charts(
                charts, mode="EXACT_TIME", center_branch=b, user_age=28  # type: ignore[arg-type]
            )
            st_ex, steps_ex = run_to_lock(ex_sess, b)
            assert st_ex.status == "LOCKED"
            assert st_ex.locked_shichen_branch == b
            assert steps_ex <= 5

            uk_sess = create_rectification_session_from_charts(
                charts, mode="UNKNOWN", user_age=28  # type: ignore[arg-type]
            )
            assert uk_sess.state.entropy_millibits == 3585
            st_uk, steps_uk = run_to_lock(uk_sess, b)
            assert st_uk.status == "LOCKED"
            assert st_uk.locked_shichen_branch == b
            assert steps_uk <= 6

        for win, branches in window_branches.items():
            for b in branches:
                wn_sess = create_rectification_session_from_charts(
                    charts,  # type: ignore[arg-type]
                    mode="TIME_WINDOW",
                    birth_time_window=win,  # type: ignore[arg-type]
                    user_age=32,
                )
                st_wn, steps_wn = run_to_lock(wn_sess, b)
                assert st_wn.status == "LOCKED"
                assert st_wn.locked_shichen_branch == b
                assert steps_wn <= 5

    assert compute_certainty_prior_weights("UNKNOWN") == [1] * 12

    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    sample_charts = build_12_charts(1980, 8, 15, "male")
    s_ex = create_rectification_session_from_charts(
        sample_charts, mode="EXACT_TIME", ambiguous_branches=[0, 1], center_branch=0, user_age=30  # type: ignore[arg-type]
    )
    s_wn = create_rectification_session_from_charts(
        sample_charts, mode="TIME_WINDOW", birth_time_window="SANG", user_age=30  # type: ignore[arg-type]
    )
    s_uk = create_rectification_session_from_charts(
        sample_charts, mode="UNKNOWN", user_age=30  # type: ignore[arg-type]
    )
    pk = select_next_question(s_uk.state, s_uk.compiled_bank)
    assert pk is not None
    af = answer_question(s_uk.state, pk.question_id, pk.question.options[0].id, s_uk.compiled_bank)
    py_shas = [
        sha256_canonical(s_ex),
        sha256_canonical(s_wn),
        sha256_canonical(s_uk),
        sha256_canonical(pk),
        sha256_canonical(af),
    ]

    node_script = (
        "import fs from 'node:fs';"
        "import { answerQuestion, createRectificationSessionFromCharts,"
        " selectNextQuestion, sha256Canonical } from './packages/solver/dist/index.js';"
        "const charts = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const sEx = createRectificationSessionFromCharts(charts, "
        "{ mode: 'EXACT_TIME', ambiguousBranches: [0, 1], centerBranch: 0, userAge: 30 });"
        "const sWn = createRectificationSessionFromCharts(charts, "
        "{ mode: 'TIME_WINDOW', birthTimeWindow: 'SANG', userAge: 30 });"
        "const sUk = createRectificationSessionFromCharts(charts, "
        "{ mode: 'UNKNOWN', userAge: 30 });"
        "const pk = selectNextQuestion(sUk.state, sUk.compiledBank);"
        "const af = answerQuestion(sUk.state, pk.questionId,"
        " pk.question.options[0].id, sUk.compiledBank);"
        "console.log(JSON.stringify(["
        "sha256Canonical(sEx), sha256Canonical(sWn), sha256Canonical(sUk),"
        " sha256Canonical(pk), sha256Canonical(af)]));"
    )
    ts_shas = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps([c.to_canonical_dict() for c in sample_charts]),  # type: ignore[attr-defined]
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert py_shas == ts_shas


def test_120_case_phi_tinh_ast_ops_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    rules = [
        {
            "id": "BP-FLY-ANY",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_flies_sihua_to",
                "fromPalace": "Mệnh",
                "toPalace": "Tài Bạch",
                "transform": "Hóa Lộc",
                "mode": "ANY",
            },
            "claimVi": "Mệnh phi Lộc tới Tài",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-FLY-XUNG",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "menh",
            "polarity": "HUNG",
            "when": {
                "op": "palace_flies_sihua_to",
                "fromPalace": "Quan Lộc",
                "toPalace": "Mệnh",
                "transform": "Hóa Kỵ",
                "mode": "XUNG_CHIEU",
            },
            "claimVi": "Quan phi Kỵ xung Mệnh",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-TH-LY",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "tai",
            "polarity": "TRUNG",
            "when": {"op": "palace_has_tu_hoa", "palace": "Tài Bạch", "direction": "LY_TAM"},
            "claimVi": "Tài Bạch Tự Hóa Ly Tâm",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-TH-HUONG",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "phu",
            "polarity": "TRUNG",
            "when": {"op": "palace_has_tu_hoa", "palace": "Phu Thê", "direction": "HUONG_TAM"},
            "claimVi": "Phu Thê Tự Hóa Hướng Tâm",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-TH-SONG",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "quan",
            "polarity": "TRUNG",
            "when": {"op": "palace_has_tu_hoa", "palace": "Quan Lộc", "direction": "SONG_TU_HOA"},
            "claimVi": "Quan Lộc Song Tự Hóa",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-LN-NOI",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "lai_nhan_cung_in", "palaceGroup": "LUC_NOI_CUNG"},
            "claimVi": "Lai Nhân Lục Nội",
            "classicalSource": "Toàn Thư",
        },
        {
            "id": "BP-LN-NOBOC",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "noboc",
            "polarity": "TRUNG",
            "when": {"op": "lai_nhan_cung_in", "palaces": ["Giao Hữu", "Thân"]},
            "claimVi": "Lai Nhân Giao Hữu hoặc Thân",
            "classicalSource": "Toàn Thư",
        },
    ]

    vectors: list[dict[str, object]] = []
    py_shas: list[str] = []
    for idx in range(120):
        yr = 1965 + ((idx * 3) % 45)
        mo = 1 + ((idx * 5) % 12)
        dy = 1 + ((idx * 7) % 28)
        hr = (idx * 2) % 24
        gender = "male" if idx % 2 == 0 else "female"
        include_bp = idx % 2 == 0
        t = normalize_birth_temporal(yr, mo, dy, hr, 0, "Hà Nội")
        chart = compile_chart_ir(
            t, gender, target_year=2026, include_bac_phai_phi_tinh=include_bp  # type: ignore[arg-type]
        )
        rep = evaluate_rules_dag(chart, rules)
        py_shas.append(sha256_canonical(rep))
        vectors.append(
            {
                "year": yr,
                "month": mo,
                "day": dy,
                "hour": hr,
                "gender": gender,
                "includeBp": include_bp,
            }
        )

    node_script = (
        "import fs from 'node:fs';"
        "import { normalizeBirthTemporal, sha256Canonical }"
        " from './packages/geo-time/dist/index.js';"
        "import { compileChartIR } from './packages/kernel/dist/index.js';"
        "import { evaluateRulesDAG } from './packages/solver/dist/index.js';"
        "const { vectors, rules } = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const out = vectors.map((v) => {"
        "  const t = normalizeBirthTemporal({ year: v.year, month: v.month, day: v.day,"
        "    hour: v.hour, minute: 0, location: 'Hà Nội' });"
        "  const c = compileChartIR({ temporal: t, gender: v.gender, targetYear: 2026,"
        "    includeBacPhaiPhiTinh: v.includeBp });"
        "  return sha256Canonical(evaluateRulesDAG(c, rules));"
        "});"
        "console.log(JSON.stringify(out));"
    )
    ts_shas = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps({"vectors": vectors, "rules": rules}),
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert len(ts_shas) == 120
    assert py_shas == ts_shas


def test_empty_string_optional_fields_and_palace_aliases_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    t = normalize_birth_temporal(1980, 4, 12, 0, 0, "Hà Nội")
    chart = compile_chart_ir(t, "male", include_bac_phai_phi_tinh=True)
    assert chart.ziwei_bac_phai_phi_tinh is not None
    palaces = [p.palace_name for p in chart.ziwei_bac_phai_phi_tinh.palaces]

    rules: list[dict[str, object]] = [
        {
            "id": f"EDGE-FLY-{fp}-{tp}",
            "silo": "bac-phai-phi-tinh",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "palace_flies_sihua_to",
                "fromPalace": fp,
                "toPalace": tp,
                "transform": "Hóa Lộc",
                "mode": "",
            },
            "claimVi": "Empty mode defaults to NHAP_CUNG",
            "classicalSource": "Test",
        }
        for fp in palaces
        for tp in palaces
    ]
    rules.extend(
        [
            {
                "id": "EDGE-TH-EMPTY",
                "silo": "bac-phai-phi-tinh",
                "stratum": 1,
                "domain": "tai",
                "polarity": "TRUNG",
                "when": {
                    "op": "palace_has_tu_hoa",
                    "palace": "Tài Bạch",
                    "direction": "",
                    "transform": "",
                },
                "claimVi": "Empty direction/transform defaults to ANY/*",
                "classicalSource": "Test",
            },
            {
                "id": "EDGE-ALIAS-GIAOHUU",
                "silo": "bac-phai-phi-tinh",
                "stratum": 1,
                "domain": "noboc",
                "polarity": "TRUNG",
                "when": {
                    "op": "palace_has_tu_hoa",
                    "palace": "giao hữu",
                    "direction": "ANY",
                },
                "claimVi": "Case/diacritic Giao Huu alias",
                "classicalSource": "Test",
            },
            {
                "id": "EDGE-ALIAS-LAINHAN",
                "silo": "bac-phai-phi-tinh",
                "stratum": 1,
                "domain": "menh",
                "polarity": "TRUNG",
                "when": {
                    "op": "lai_nhan_cung_in",
                    "palaces": ["phu mau", "thân", "mệnh"],
                },
                "claimVi": "Case/diacritic Lai Nhan aliases",
                "classicalSource": "Test",
            },
        ]
    )

    py_rep = evaluate_rules_dag(chart, rules)
    py_by_id = {n.node_id: n for n in py_rep.nodes}
    assert py_by_id["EDGE-TH-EMPTY"].matched_facts == [
        "ziwei:bac-phai-phi-tinh:palace_has_tu_hoa:Tài Bạch:ANY:*"
    ]
    assert "EDGE-ALIAS-GIAOHUU" in py_by_id
    assert "EDGE-ALIAS-LAINHAN" in py_by_id
    for nid, node in py_by_id.items():
        if nid.startswith("EDGE-FLY-"):
            assert node.matched_facts[0].endswith(":NHAP_CUNG")

    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { evaluateRulesDAG } from './packages/solver/dist/index.js';"
        "const { chart, rules } = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "console.log(sha256Canonical(evaluateRulesDAG(chart, rules)));"
    )
    ts_sha = subprocess.check_output(
        ["node", "--input-type=module", "-e", node_script],
        cwd=REPO_ROOT,
        input=json.dumps({"chart": chart.to_canonical_dict(), "rules": rules}),
        text=True,
        encoding="utf-8",
    ).strip()
    assert sha256_canonical(py_rep) == ts_sha


def test_nullable_palace_and_context_filter_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    t = normalize_birth_temporal(1990, 6, 15, 14, 30, "Hà Nội")
    chart = compile_chart_ir(t, "male")
    tu_vi_brightness = next(
        s.brightness
        for p in chart.ziwei_nam_phai.palaces
        for s in p.major_stars
        if s.name == "Tử Vi"
    )
    assert tu_vi_brightness is not None

    rules = [
        {
            "id": "PY-NULL-PALACE-BRIGHTNESS",
            "silo": "nam-phai",
            "stratum": 1,
            "domain": "su_nghiep",
            "polarity": "CAT",
            "when": {
                "op": "star_brightness_in",
                "palace": None,
                "star": "Tử Vi",
                "levels": ["Miếu", "Vượng", "Đắc", "Bình", "Hãm"],
            },
            "claimVi": "Null palace test",
            "classicalSource": "Test",
        }
    ]
    py_pal_rep = evaluate_rules_dag(chart, rules)
    assert len(py_pal_rep.nodes) == 1
    assert py_pal_rep.nodes[0].matched_facts == [
        f"ziwei:nam-phai:star_brightness_in:*:Tử Vi:{tu_vi_brightness}"
    ]

    py_ctx_rep = evaluate_rules_dag(chart, None, None)
    assert py_ctx_rep.context_filter is None

    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { evaluateRulesDAG } from './packages/solver/dist/index.js';"
        "const { chart, rules } = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const rPal = evaluateRulesDAG(chart, rules);"
        "const rCtx = evaluateRulesDAG(chart, undefined, null);"
        "console.log(JSON.stringify({"
        " palSha: sha256Canonical(rPal),"
        " palFacts: rPal.nodes[0].matchedFacts,"
        " ctxSha: sha256Canonical(rCtx),"
        " ctxVal: rCtx.contextFilter"
        " }));"
    )
    ts_out = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps({"chart": chart.to_canonical_dict(), "rules": rules}),
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert ts_out["palFacts"] == py_pal_rep.nodes[0].matched_facts
    assert ts_out["palSha"] == sha256_canonical(py_pal_rep)
    assert ts_out["ctxVal"] is None
    assert ts_out["ctxSha"] == sha256_canonical(py_ctx_rep)


def test_v2_m2_bazi_liuyao_ast_ops_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    t = normalize_birth_temporal(1990, 6, 15, 14, 30, "Hà Nội")
    chart = compile_chart_ir(
        t,
        "male",
        target_year=2026,
        liuyao_lines=[9, 7, 8, 6, 7, 8],
        liuyao_focus_relative="Quan Quỷ",
    )
    assert chart.liuyao is not None
    dung_el = chart.bazi.dung_than_synthesis.dung_than_element_vi
    sp = chart.bazi.strength_breakdown.special_pattern
    first_tag = chart.liuyao.hexagram_diagnostics.summary_tags[0]

    rules = [
        {
            "id": "PY-V2-DUNG",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "bazi_dung_than_is", "elementVi": dung_el, "role": "dungThan"},
            "claimVi": "Khớp Dụng Thần",
            "classicalSource": "Test",
        },
        {
            "id": "PY-V2-SP",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "TRUNG",
            "when": {"op": "bazi_special_pattern_is", "pattern": sp},
            "claimVi": "Khớp Đặc Cách",
            "classicalSource": "Test",
        },
        {
            "id": "PY-V2-LY-STATUS",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "quan",
            "polarity": "CAT",
            "when": {
                "op": "liuyao_dung_than_status",
                "source": chart.liuyao.dung_than_analysis.dung_than_source,
            },
            "claimVi": "Khớp Dụng Thần Lục Hào",
            "classicalSource": "Test",
        },
        {
            "id": "PY-V2-LY-FLAG",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "menh",
            "polarity": "TRUNG",
            "when": {"op": "liuyao_hexagram_flag", "flag": first_tag},
            "claimVi": "Khớp cờ Quái",
            "classicalSource": "Test",
        },
    ]

    py_rep = evaluate_rules_dag(chart, rules)
    assert len(py_rep.nodes) == 4

    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { evaluateRulesDAG } from './packages/solver/dist/index.js';"
        "const { chart, rules } = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "console.log(sha256Canonical(evaluateRulesDAG(chart, rules)));"
    )
    ts_sha = subprocess.check_output(
        ["node", "--input-type=module", "-e", node_script],
        cwd=REPO_ROOT,
        input=json.dumps({"chart": chart.to_canonical_dict(), "rules": rules}),
        text=True,
        encoding="utf-8",
    ).strip()
    assert sha256_canonical(py_rep) == ts_sha


def test_ast_edge_coercion_subtype_and_relative_palace_validation_lockstep() -> None:
    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    t = normalize_birth_temporal(1990, 6, 15, 14, 30, "Hà Nội")
    chart = compile_chart_ir(
        t,
        "male",
        target_year=2026,
        liuyao_lines=[7, 8, 7, 8, 7, 8],
        liuyao_focus_relative="Thê Tài",
    )

    for bad_rel in ("__proto__", "constructor", "toString", "valueOf", "hasOwnProperty", "BOGUS"):
        with pytest.raises(ValueError, match="Unsupported star_in_relative_palace relation"):
            evaluate_rules_dag(
                chart,
                [
                    {
                        "id": "PY-BAD-REL",
                        "silo": "nam-phai",
                        "stratum": 1,
                        "domain": "menh",
                        "polarity": "CAT",
                        "when": {
                            "op": "star_in_relative_palace",
                            "palace": "Mệnh",
                            "relation": bad_rel,
                            "star": "Tử Vi",
                        },
                        "claimVi": "Bad rel",
                        "classicalSource": "Test",
                    }
                ],
            )

    edge_rules = [
        {
            "id": "PY-E-BI-SUB",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "HUNG",
            "when": {"op": "bazi_has_interaction", "kind": "TAM_HINH", "subtype": "TU_HINH"},
            "claimVi": "Tự hình",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-LN-SUB",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "HUNG",
            "when": {"op": "bazi_luu_nien_interaction", "kind": "TAM_HINH", "subtype": "TU_HINH"},
            "claimVi": "Lưu niên tự hình",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-LN-BOGUS-SUB",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "HUNG",
            "when": {"op": "bazi_luu_nien_interaction", "kind": "TAM_HINH", "subtype": "BOGUS"},
            "claimVi": "Subtype giả",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-BI-ZERO",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "bazi_has_interaction", "kind": "LUC_HOP", "hoaStatus": 0},
            "claimVi": "0 không khớp",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-BI-EMPTY",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {
                "op": "bazi_has_interaction",
                "kind": "LUC_HOP",
                "hoaStatus": "",
                "resultElementVi": "",
                "subtype": "",
            },
            "claimVi": "Rỗng là wildcard",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-DT-TRUE",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "CAT",
            "when": {"op": "bazi_dung_than_is", "elementVi": "Thổ", "role": True},
            "claimVi": "role=True bị từ chối",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-SP-EMPTY",
            "silo": "bazi",
            "stratum": 1,
            "domain": "menh",
            "polarity": "TRUNG",
            "when": {"op": "bazi_special_pattern_is", "pattern": "", "value": "NONE"},
            "claimVi": "pattern rỗng không fallback",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-LY-ONE",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "tai",
            "polarity": "CAT",
            "when": {"op": "liuyao_dung_than_status", "isLuongHien": 1},
            "claimVi": "isLuongHien=1 bị từ chối",
            "classicalSource": "Test",
        },
        {
            "id": "PY-E-LY-EMPTY",
            "silo": "liuyao",
            "stratum": 1,
            "domain": "tai",
            "polarity": "CAT",
            "when": {"op": "liuyao_dung_than_status", "source": "", "phucStatus": ""},
            "claimVi": "Chuỗi rỗng là wildcard",
            "classicalSource": "Test",
        },
    ]

    py_rep = evaluate_rules_dag(chart, edge_rules)
    assert [n.node_id for n in py_rep.nodes] == [
        "PY-E-BI-EMPTY",
        "PY-E-BI-SUB",
        "PY-E-LN-SUB",
        "PY-E-LY-EMPTY",
    ]
    by_id = {n.node_id: n for n in py_rep.nodes}
    assert by_id["PY-E-BI-SUB"].matched_facts == ["bazi:interaction:TAM_HINH:TU_HINH"]
    assert by_id["PY-E-LN-SUB"].matched_facts == ["bazi:luu_nien:TAM_HINH:TU_HINH"]
    assert by_id["PY-E-LY-EMPTY"].matched_facts == ["liuyao:dung_than:NHAT_NGUYET:Thê Tài"]

    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { evaluateRulesDAG } from './packages/solver/dist/index.js';"
        "const { chart, rules } = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "console.log(sha256Canonical(evaluateRulesDAG(chart, rules)));"
    )
    ts_sha = subprocess.check_output(
        ["node", "--input-type=module", "-e", node_script],
        cwd=REPO_ROOT,
        input=json.dumps({"chart": chart.to_canonical_dict(), "rules": edge_rules}),
        text=True,
        encoding="utf-8",
    ).strip()
    assert sha256_canonical(py_rep) == ts_sha


def test_unified_expert_palace_scores_and_ts_lockstep() -> None:
    assert len(CAT_AUX_STARS) == 30
    assert len(SAT_AUX_STARS) == 23
    assert len(STRONG_SAT_STARS) == 8

    assert score_tier_from_number(98) == "Đại Cát"
    assert score_tier_from_number(82) == "Đại Cát"
    assert score_tier_from_number(81) == "Thuận Lợi"
    assert score_tier_from_number(70) == "Thuận Lợi"
    assert score_tier_from_number(69) == "Trung Hòa"
    assert score_tier_from_number(56) == "Trung Hòa"
    assert score_tier_from_number(55) == "Cần Lưu Tâm"
    assert score_tier_from_number(45) == "Cần Lưu Tâm"
    assert score_tier_from_number(44) == "Báo Động"
    assert score_tier_from_number(25) == "Báo Động"

    temporal = normalize_birth_temporal(1980, 8, 15, 0, 30, "Đà Nẵng")
    chart = compile_chart_ir(temporal, "male", target_year=2026, include_bac_phai_phi_tinh=True)
    scores = compute_expert_palace_scores(chart.ziwei_nam_phai)
    assert len(scores) == 12
    for idx, ps in enumerate(scores):
        assert ps.branch_index == idx
        assert 25 <= ps.score <= 98
        assert ps.tier_vi == score_tier_from_number(ps.score)
        assert len(ps.cat_stars) <= 4
        assert len(ps.sat_stars) <= 4
        assert len(ps.external_supports) <= 2
        assert len(ps.external_pressures) <= 2
        assert ps.summary_vi

    vcd_palace = next(p for p in chart.ziwei_nam_phai.palaces if p.vo_chinh_dieu)
    assert get_effective_major_stars(vcd_palace) == list(vcd_palace.borrowed_major_stars)
    assert scores[vcd_palace.branch_index].is_vo_chinh_dieu is True
    assert scores[vcd_palace.branch_index].summary_vi.startswith("Vô Chính Diệu (mượn ")

    # Synthetic sheet: [25, 98] clamping, Tuần/Triệt rescue vs delay, VCD Tam Không, Lưu Niên delta
    base_dict = chart.ziwei_nam_phai.to_canonical_dict()
    for p in base_dict["palaces"]:
        p["majorStars"] = [
            {"name": "Tử Vi", "category": "major", "brightness": "Bình", "sihuaTransform": None}
        ]
        p["minorStars"] = []
        p["voChinhDieu"] = False
        p["borrowedMajorStars"] = []
        p["tamKhongTypes"] = []
        p["tuanTrung"] = False
        p["trietLo"] = False
    base_dict["luuNien"] = None

    base_dict["palaces"][0]["majorStars"] = [
        {"name": "Tử Vi", "category": "major", "brightness": "Miếu", "sihuaTransform": "Hóa Lộc"}
    ]
    base_dict["palaces"][0]["minorStars"] = [
        {"name": n, "category": "auxiliary", "brightness": "Miếu", "sihuaTransform": None}
        for n in ("Lộc Tồn", "Tả Phụ", "Hữu Bật", "Thiên Khôi", "Thiên Việt")
    ]
    for idx in (4, 6, 8):
        base_dict["palaces"][idx]["majorStars"] = [
            {
                "name": "Thiên Phủ",
                "category": "major",
                "brightness": "Miếu",
                "sihuaTransform": "Hóa Lộc",
            }
        ]
        base_dict["palaces"][idx]["minorStars"] = [
            {"name": n, "category": "auxiliary", "brightness": None, "sihuaTransform": None}
            for n in ("Lộc Tồn", "Tả Phụ", "Hữu Bật")
        ]

    for idx in (1, 5, 7, 9):
        base_dict["palaces"][idx]["majorStars"] = [
            {
                "name": "Thái Dương",
                "category": "major",
                "brightness": "Hãm",
                "sihuaTransform": "Hóa Kỵ",
            }
        ]
        base_dict["palaces"][idx]["minorStars"] = [
            {"name": n, "category": "sha", "brightness": "Hãm", "sihuaTransform": None}
            for n in ("Kình Dương", "Đà La", "Hỏa Tinh", "Linh Tinh")
        ]

    clamped = compute_expert_palace_scores(base_dict)
    assert clamped[0].score == 98
    assert clamped[0].tier_vi == "Đại Cát"
    assert clamped[1].score == 25
    assert clamped[1].tier_vi == "Báo Động"

    # Tuần/Triệt delay (-5 on Miếu) & rescue (+4 on Hãm)
    tt_dict = json.loads(json.dumps(base_dict))
    tt_dict["palaces"][2]["majorStars"] = [
        {"name": "Thiên Cơ", "category": "major", "brightness": "Miếu", "sihuaTransform": None}
    ]
    tt_dict["palaces"][3]["majorStars"] = [
        {"name": "Cự Môn", "category": "major", "brightness": "Hãm", "sihuaTransform": None}
    ]
    before_tt = compute_expert_palace_scores(tt_dict)
    tt_dict["palaces"][2]["trietLo"] = True
    tt_dict["palaces"][3]["tuanTrung"] = True
    tt_dict["palaces"][3]["trietLo"] = True
    after_tt = compute_expert_palace_scores(tt_dict)
    assert after_tt[2].score == before_tt[2].score - 5
    assert after_tt[2].tuan_triet_flags == ["Triệt"]
    assert after_tt[3].score == before_tt[3].score + 4
    assert after_tt[3].tuan_triet_flags == ["Tuần", "Triệt"]

    # VCD Tam Không (+3 vs -4 => +7 delta)
    vcd_dict = json.loads(json.dumps(base_dict))
    vcd_dict["palaces"][10]["voChinhDieu"] = True
    vcd_dict["palaces"][10]["majorStars"] = []
    vcd_dict["palaces"][10]["borrowedMajorStars"] = [
        {"name": "Thiên Đồng", "category": "major", "brightness": "Vượng", "sihuaTransform": None}
    ]
    vcd_no_tk = compute_expert_palace_scores(vcd_dict)
    vcd_dict["palaces"][10]["tamKhongTypes"] = ["Tuần Không"]
    vcd_with_tk = compute_expert_palace_scores(vcd_dict)
    assert vcd_with_tk[10].score == vcd_no_tk[10].score + 7

    # Lưu Niên Tứ Hóa maps to annual_delta/annual_score; natal score stays invariant
    ln_dict = json.loads(json.dumps(base_dict))
    no_ln = compute_expert_palace_scores(ln_dict)
    for ps in no_ln:
        assert ps.annual_year is None
        assert ps.annual_delta == 0
        assert ps.annual_score == ps.score
    orig_ln = chart.ziwei_nam_phai.luu_nien
    assert orig_ln is not None
    ln_payload = orig_ln.to_canonical_dict()
    ln_payload["luuNienSihua"] = [
        {
            "transform": "Hóa Lộc",
            "starName": "Tử Vi",
            "branchIndex": 2,
            "palaceName": ln_dict["palaces"][2]["palaceName"],
        },
        {
            "transform": "Hóa Kỵ",
            "starName": "Tử Vi",
            "branchIndex": 11,
            "palaceName": ln_dict["palaces"][11]["palaceName"],
        },
    ]
    ln_dict["luuNien"] = ln_payload
    with_ln = compute_expert_palace_scores(ln_dict)
    for i in range(12):
        assert with_ln[i].score == no_ln[i].score
        assert with_ln[i].tier_vi == no_ln[i].tier_vi
        assert with_ln[i].annual_year == orig_ln.target_year
    assert with_ln[2].annual_delta == 4
    assert with_ln[2].annual_score == no_ln[2].score + 4
    assert with_ln[11].annual_delta == -6
    assert with_ln[11].annual_score == no_ln[11].score - 6

    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    assert chart.ziwei_bac_phai_phi_tinh is not None
    sheets = [
        chart.ziwei_nam_phai.to_canonical_dict(),
        chart.ziwei_toan_thu.to_canonical_dict(),
        chart.ziwei_bac_phai_phi_tinh.to_canonical_dict(),
        tt_dict,
        vcd_dict,
        ln_dict,
    ]
    py_shas = [sha256_canonical(compute_expert_palace_scores(s)) for s in sheets]
    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { computeExpertPalaceScores } from './packages/solver/dist/index.js';"
        "const sheets = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const hashes = sheets.map((s) => sha256Canonical(computeExpertPalaceScores(s)));"
        "console.log(JSON.stringify(hashes));"
    )
    ts_shas = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps(sheets),
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert py_shas == ts_shas


def test_evaluate_hop_ban_3_modes_symmetry_and_ts_lockstep() -> None:
    parent_temp = normalize_birth_temporal(1978, 5, 12, 8, 30, "Hà Nội")
    child_temp = normalize_birth_temporal(2006, 9, 19, 15, 10, "Hà Nội")
    parent_chart = compile_chart_ir(
        parent_temp, "male", target_year=2026, include_bac_phai_phi_tinh=True
    )
    child_chart = compile_chart_ir(
        child_temp, "female", target_year=2026, include_bac_phai_phi_tinh=True
    )

    fwd = evaluate_hop_ban(
        parent_chart,
        child_chart,
        silo="nam-phai",
        target_year=2026,
        label_a="Phụ Huynh",
        label_b="Con",
    )
    fwd_repeat = evaluate_hop_ban(
        parent_chart,
        child_chart,
        silo="nam-phai",
        target_year=2026,
        label_a="Phụ Huynh",
        label_b="Con",
    )
    assert canonical_json(fwd) == canonical_json(fwd_repeat)
    assert len(fwd.cross_phi_hoa_flights) == 8
    assert len(fwd.person_a.phu_mau_major_stars) >= 1
    assert len(fwd.person_a.tu_tuc_major_stars) >= 1
    assert len(fwd.person_b.phu_mau_major_stars) >= 1
    assert len(fwd.person_b.tu_tuc_major_stars) >= 1

    for ev in (fwd.hon_nhan, fwd.hop_tac, fwd.cha_me_con_cai):
        assert len(ev.pillars) == 5
        assert 15 <= ev.total_score <= 99
        assert 1 <= ev.star_rating <= 5
        assert len(ev.actionable_advice_vi) >= 3

    assert fwd.cha_me_con_cai.mode == "CHA_ME_CON_CAI"
    assert "Cha Mẹ" in fwd.cha_me_con_cai.mode_label_vi
    assert "Tình thân Cha mẹ – Con cái" in fwd.cha_me_con_cai.headline_vi
    assert "Phụ Mẫu" in fwd.cha_me_con_cai.pillars[1].title_vi

    raw_json = canonical_json(fwd)
    assert "ni_quote" not in raw_json
    assert re.search(r"[\u4E00-\u9FFF\uAC00-\uD7AF]", raw_json) is None

    rev = evaluate_hop_ban(
        child_chart,
        parent_chart,
        silo="nam-phai",
        target_year=2026,
        label_a="Con",
        label_b="Phụ Huynh",
    )
    assert [p.score for p in fwd.cha_me_con_cai.pillars] == [
        p.score for p in rev.cha_me_con_cai.pillars
    ]
    assert fwd.cha_me_con_cai.total_score == rev.cha_me_con_cai.total_score

    # Identical charts & Bắc Phái Phi Tinh silo
    same = evaluate_hop_ban(
        parent_chart,
        parent_chart,
        silo="bac-phai-phi-tinh",
        target_year=2026,
        label_a="Bản A",
        label_b="Bản B",
    )
    assert same.silo == "bac-phai-phi-tinh"
    for ev in (same.hon_nhan, same.hop_tac, same.cha_me_con_cai):
        assert len(ev.pillars) == 5
        assert 15 <= ev.total_score <= 99

    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if not solver_dist.exists():
        pytest.skip("sovana-solver dist not built yet")

    py_shas = [
        sha256_canonical(
            evaluate_hop_ban(
                parent_chart,
                child_chart,
                silo=silo,
                target_year=2026,
                label_a="Phụ Huynh",
                label_b="Con",
            )
        )
        for silo in ("nam-phai", "toan-thu", "bac-phai-phi-tinh")
    ]
    node_script = (
        "import fs from 'node:fs';"
        "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
        "import { evaluateHopBan } from './packages/solver/dist/index.js';"
        "const p = JSON.parse(fs.readFileSync(0, 'utf-8'));"
        "const out = ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'].map((silo) => "
        "sha256Canonical(evaluateHopBan(p.a, p.b, "
        "{ silo, targetYear: 2026, labelA: 'Phụ Huynh', labelB: 'Con' })));"
        "console.log(JSON.stringify(out));"
    )
    ts_shas = json.loads(
        subprocess.check_output(
            ["node", "--input-type=module", "-e", node_script],
            cwd=REPO_ROOT,
            input=json.dumps(
                {"a": parent_chart.to_canonical_dict(), "b": child_chart.to_canonical_dict()}
            ),
            text=True,
            encoding="utf-8",
        ).strip()
    )
    assert py_shas == ts_shas


def test_rectify_age_clamp_bounds_without_mutating_state() -> None:
    cohort_bank = [
        {
            "id": "Q-YOUNG",
            "category": "RETRODICTIVE_TIMELINE",
            "ageCohort": "UNDER_25",
            "minAge": 0,
            "maxAge": 24,
            "promptVi": "Nhóm dưới 25 tuổi",
            "options": [{"id": "A", "labelVi": "A"}, {"id": "B", "labelVi": "B"}],
            "likelihoodMatrixMicro": {
                "A": [900_000] * 6 + [100_000] * 6,
                "B": [100_000] * 6 + [900_000] * 6,
            },
        },
        {
            "id": "Q-MID",
            "category": "SOMATIC_MEDICAL",
            "ageCohort": "AGE_25_40",
            "minAge": 25,
            "maxAge": 40,
            "promptVi": "Nhóm 25-40 tuổi",
            "options": [{"id": "A", "labelVi": "A"}, {"id": "B", "labelVi": "B"}],
            "likelihoodMatrixMicro": {
                "A": [850_000] * 6 + [150_000] * 6,
                "B": [150_000] * 6 + [850_000] * 6,
            },
        },
        {
            "id": "Q-SENIOR",
            "category": "KINSHIP_TOPOLOGY",
            "ageCohort": "OVER_40",
            "minAge": 41,
            "maxAge": 120,
            "promptVi": "Nhóm trên 40 tuổi",
            "options": [{"id": "A", "labelVi": "A"}, {"id": "B", "labelVi": "B"}],
            "likelihoodMatrixMicro": {
                "A": [800_000] * 6 + [200_000] * 6,
                "B": [200_000] * 6 + [800_000] * 6,
            },
        },
    ]

    cases: list[tuple[int | float | None, str]] = [
        (-5, "Q-YOUNG"),
        (-0.1, "Q-YOUNG"),
        (0, "Q-YOUNG"),
        (24.9, "Q-YOUNG"),
        (25, "Q-MID"),
        (40.9, "Q-MID"),
        (120, "Q-SENIOR"),
        (126, "Q-SENIOR"),
        (None, "Q-YOUNG"),
        (float("nan"), "Q-YOUNG"),
        (float("inf"), "Q-YOUNG"),
        (float("-inf"), "Q-YOUNG"),
    ]
    for age, expected_id in cases:
        state = create_initial_rectification_state(user_age=age)
        sel = select_next_question(state, cohort_bank)
        assert sel is not None
        assert sel.question_id == expected_id
        if isinstance(age, float) and math.isnan(age):
            assert isinstance(state.user_age, float) and math.isnan(state.user_age)
        else:
            assert state.user_age == age

    # Arbitrary-precision ints & -0.0 clamp safely without mutating state.user_age
    for big_age, exp_id in ((-10**400, "Q-YOUNG"), (10**400, "Q-SENIOR"), (-0.0, "Q-YOUNG")):
        st_big = create_initial_rectification_state(user_age=big_age)
        sel_big = select_next_question(st_big, cohort_bank)
        assert sel_big is not None and sel_big.question_id == exp_id
        assert st_big.user_age == big_age

    # StrictInt | StrictFloat rejects bool and str cleanly without coercion
    for bad_age in (True, False, "30"):
        with pytest.raises(ValidationError):
            create_initial_rectification_state(user_age=bad_age)  # type: ignore[arg-type]

    # Direct helper guard never coerces bool True/False to ages 1/0
    q_mid = RectificationQuestion(
        id="Q_MID",
        category="SOMATIC_MEDICAL",
        min_age=25,
        max_age=40,
        prompt_vi="mid",
        options=[
            RectificationOption(id="A", label_vi="A"),
            RectificationOption(id="B", label_vi="B"),
        ],
        likelihood_matrix_micro={
            "A": [900_000] * 6 + [100_000] * 6,
            "B": [100_000] * 6 + [900_000] * 6,
        },
    )
    assert _is_question_eligible_for_age(q_mid, True) is True
    assert _is_question_eligible_for_age(q_mid, False) is True


def test_hop_ban_remediation_luc_hop_archetypes_symmetry_and_polyglot_edge_guards() -> None:
    # 1. True Bát Tự Lục Hợp (Dần–Hợi, Mão–Tuất) vs non-Lục-Hợp (Dần–Mão, Mão–Thìn Lục Hại)
    def mk_day(day: int):
        t = normalize_birth_temporal(
            1990, 5, day, 10, 0, "Hà Nội", calendar_mode="VN_HISTORICAL"
        )
        return compile_chart_ir(t, "male", target_year=2026)

    dan, mao, thin, tuat, hoi = mk_day(1), mk_day(2), mk_day(3), mk_day(9), mk_day(10)

    def has_lh(a, b) -> bool:
        rep = evaluate_hop_ban(a, b, target_year=2026)
        return any(
            "Trụ Ngày" in h and "tương hợp" in h
            for h in rep.cha_me_con_cai.pillars[3].highlights_vi
        )

    assert has_lh(dan, hoi) is True
    assert has_lh(mao, tuat) is True
    assert has_lh(dan, mao) is False
    assert has_lh(mao, thin) is False

    # 2. TU_PHU_VU_TUONG reachability & Pillar 1 peak synergy (base p1 = 18)
    tpvt_charts = []
    cndl_charts = []
    for month in range(1, 13):
        for hour in range(0, 24, 2):
            c = compile_chart_ir(
                normalize_birth_temporal(
                    1984, month, 15, hour, 30, "Hà Nội", calendar_mode="VN_HISTORICAL"
                ),
                "male",
                target_year=2026,
            )
            arch = evaluate_hop_ban(c, c, target_year=2026).person_a.archetype_id
            if arch == "TU_PHU_VU_TUONG":
                tpvt_charts.append(c)
            elif arch == "CO_NGUYET_DONG_LUONG":
                cndl_charts.append(c)
    assert len(tpvt_charts) >= 15
    assert len(cndl_charts) >= 15

    hit_exact_18 = False
    hit_synergy_text = False
    for b in cndl_charts:
        p1 = evaluate_hop_ban(tpvt_charts[0], b, target_year=2026).hon_nhan.pillars[0]
        if any("Quân Thần – Mưu Lược bổ trợ lý tưởng" in h for h in p1.highlights_vi):
            hit_synergy_text = True
            if p1.score == 18:
                hit_exact_18 = True
    assert hit_synergy_text is True
    assert hit_exact_18 is True

    # 3. HON_NHAN, HOP_TAC & CHA_ME_CON_CAI full (A, B) === (B, A) symmetry
    s_a = compile_chart_ir(
        normalize_birth_temporal(1900, 1, 1, 0, 0, "Sài Gòn", calendar_mode="VN_HISTORICAL"),
        "male",
        target_year=1900,
    )
    s_b = compile_chart_ir(
        normalize_birth_temporal(1978, 6, 1, 3, 0, "Hà Nội", calendar_mode="CN_UTC8"),
        "male",
        target_year=1900,
    )
    fwd = evaluate_hop_ban(s_a, s_b, target_year=1900)
    rev = evaluate_hop_ban(s_b, s_a, target_year=1900)
    for attr in ("hon_nhan", "hop_tac", "cha_me_con_cai"):
        f_ev = getattr(fwd, attr)
        r_ev = getattr(rev, attr)
        assert [p.score for p in f_ev.pillars] == [p.score for p in r_ev.pillars]
        assert f_ev.total_score == r_ev.total_score
        assert f_ev.bond_type == r_ev.bond_type

    # 4. Strict target_year & silo guards
    for bad_yr in (True, False, 2026.5, float("nan"), float("inf"), "2026"):
        with pytest.raises(ValueError):
            evaluate_hop_ban(s_a, s_b, target_year=bad_yr)  # type: ignore[arg-type]
    for bad_silo in ("invalid-silo", "", None, 123):
        with pytest.raises(ValueError):
            evaluate_hop_ban(s_a, s_b, silo=bad_silo)  # type: ignore[arg-type]

    # 5. strong_els canonical-JSON key-order invariance & Unicode label trim TS <-> Python parity
    t1 = compile_chart_ir(
        normalize_birth_temporal(1989, 10, 16, 0, 0, "Hà Nội", calendar_mode="VN_HISTORICAL"),
        "male",
        target_year=2026,
    )
    t2 = compile_chart_ir(
        normalize_birth_temporal(2006, 8, 20, 14, 15, "Hà Nội", calendar_mode="VN_HISTORICAL"),
        "female",
        target_year=2026,
    )
    rep_mem = evaluate_hop_ban(t1, t2, target_year=2026)
    rep_can = evaluate_hop_ban(
        json.loads(canonical_json(t1)),
        json.loads(canonical_json(t2)),
        target_year=2026,
    )
    assert sha256_canonical(rep_mem) == sha256_canonical(rep_can)
    assert rep_mem.hon_nhan.pillars[3].score == rep_can.hon_nhan.pillars[3].score

    rep_ws = evaluate_hop_ban(t1, t2, target_year=2026, label_a="\ufeff", label_b="\u0085")
    assert rep_ws.person_a.label == "Người thứ nhất (A)"
    assert rep_ws.person_b.label == "\u0085"
    rep_ctrl = evaluate_hop_ban(
        t1, t2, target_year=2026, label_a="\u001f", label_b=" \ufeffMinh\u3000"
    )
    assert rep_ctrl.person_a.label == "\u001f"
    assert rep_ctrl.person_b.label == "Minh"

    solver_dist = REPO_ROOT / "packages" / "solver" / "dist" / "index.js"
    if solver_dist.exists():
        node_script = (
            "import fs from 'node:fs';"
            "import { sha256Canonical } from './packages/geo-time/dist/index.js';"
            "import { evaluateHopBan } from './packages/solver/dist/index.js';"
            "const p = JSON.parse(fs.readFileSync(0, 'utf-8'));"
            "const o1 = { targetYear: 2026, labelA: '\\uFEFF', labelB: '\\u0085' };"
            "const o2 = { targetYear: 2026, labelA: '\\u001F', labelB: ' \\uFEFFMinh\\u3000' };"
            "const out = ["
            "  sha256Canonical(evaluateHopBan(p.t1, p.t2, o1)),"
            "  sha256Canonical(evaluateHopBan(p.t1, p.t2, o2)),"
            "  sha256Canonical(evaluateHopBan(p.tpvt, p.cndl, { targetYear: 2026 })),"
            "];"
            "console.log(JSON.stringify(out));"
        )
        ts_shas = json.loads(
            subprocess.check_output(
                ["node", "--input-type=module", "-e", node_script],
                cwd=REPO_ROOT,
                input=json.dumps(
                    {
                        "t1": t1.to_canonical_dict(),
                        "t2": t2.to_canonical_dict(),
                        "tpvt": tpvt_charts[0].to_canonical_dict(),
                        "cndl": cndl_charts[0].to_canonical_dict(),
                    }
                ),
                text=True,
                encoding="utf-8",
            ).strip()
        )
        assert ts_shas == [
            sha256_canonical(rep_ws),
            sha256_canonical(rep_ctrl),
            sha256_canonical(evaluate_hop_ban(tpvt_charts[0], cndl_charts[0], target_year=2026)),
        ]
