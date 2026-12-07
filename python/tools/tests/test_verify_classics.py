"""Tests for the 4 normalized classics JSONs and empirical classics verifier."""

from __future__ import annotations

import json
import sys
from pathlib import Path

TOOLS_ROOT = Path(__file__).resolve().parents[1]
if str(TOOLS_ROOT) not in sys.path:
    sys.path.insert(0, str(TOOLS_ROOT))

from classics_verifier.verify_classics import (  # noqa: E402
    DEFAULT_OUT_PATH,
    NAM_PHAI_SPEC_PATH,
    REPO_ROOT,
    TOAN_THU_SPEC_PATH,
    main,
    run_rules_calibration,
    run_verification,
)

BAZI_SPEC_PATH = REPO_ROOT / "specs" / "classics" / "bazi_cung_thong_trich_thien.json"
LIUYAO_SPEC_PATH = REPO_ROOT / "specs" / "classics" / "liuyao_tang_san_canonical.json"


def test_classics_json_schemas_and_quarantine() -> None:
    forbidden = ("nihai-", "ni-haixia-reasoning-chain", "tianji-ziwei")
    for p in (TOAN_THU_SPEC_PATH, NAM_PHAI_SPEC_PATH, BAZI_SPEC_PATH, LIUYAO_SPEC_PATH):
        assert p.exists(), f"Missing classics JSON: {p}"
        raw = p.read_text(encoding="utf-8")
        low = raw.lower()
        for token in forbidden:
            assert token not in low, f"Quarantine violation {token!r} in {p}"

    tt = json.loads(TOAN_THU_SPEC_PATH.read_text(encoding="utf-8"))
    patterns = tt["patterns"]
    assert len(patterns) == 49
    assert sum(1 for x in patterns if x["status"] == "verified") == 35
    assert sum(1 for x in patterns if x["status"] == "unreachable") == 5
    assert sum(1 for x in patterns if x["status"] == "disputed") == 9
    for x in patterns:
        if x["status"] == "unreachable":
            assert x["predicate"] is None
            assert isinstance(x["whyUnreachable"], str) and len(x["whyUnreachable"]) > 20
        else:
            assert x["predicate"] is not None
        assert x["hanziOriginal"]
        assert x["hanViet"]
        assert x["literalMeaningVi"]
        assert x["modernInterpretationVi"]
        assert x["actionableAdviceVi"]
    assert len(tt["keyVerses"]) >= 12

    np = json.loads(NAM_PHAI_SPEC_PATH.read_text(encoding="utf-8"))
    assert len(np["patterns"]) >= 26
    for x in np["patterns"]:
        assert isinstance(x["requiresM3Stars"], list)
        assert x["siloDivergenceNote"]
        assert x["predicate"] is not None
        assert x["modernInterpretationVi"]
        assert x["actionableAdviceVi"]

    bz = json.loads(BAZI_SPEC_PATH.read_text(encoding="utf-8"))
    assert len(bz["cungThongBaoGiam"]) == 120
    ids = {e["id"] for e in bz["cungThongBaoGiam"]}
    assert len(ids) == 120
    for s in range(10):
        for b in range(12):
            assert f"CTBG-{s}-{b}" in ids
    assert len(bz["diTianSui"]) >= 20
    assert len(bz["yuanHaiZiPing"]) >= 8
    assert len(bz["ziPingZhenQuan"]) >= 6

    ly = json.loads(LIUYAO_SPEC_PATH.read_text(encoding="utf-8"))
    assert len(ly["tuanKhongSixPairs"]) == 6
    assert len(ly["tienThanPairs"]) == 7
    assert len(ly["thoaiThanPairs"]) == 7
    used_flags = set()
    for entry in ly["zengShanBuYi"]:
        raw_pred = json.dumps(entry["predicate"])
        for f in ("hasPhucThan", "phiSinhPhuc", "phiKhacPhuc", "phiLamKhongPha", "theAmDong"):
            if f in raw_pred:
                used_flags.add(f)
    expected_flags = {
        "hasPhucThan",
        "phiSinhPhuc",
        "phiKhacPhuc",
        "phiLamKhongPha",
        "theAmDong",
    }
    assert used_flags == expected_flags
    assert len(ly["meiHuaYiShu"]) >= 6
    assert len(ly["phanBoiChauTerms"]) >= 6


def test_fast_empirical_invariants_and_silo_divergences() -> None:
    report = run_verification(count=600, workers=1)
    assert report["totalCharts"] == 600
    assert report["allPassed"] is True
    assert report["unreachableAllZero"] is True
    assert report["unreachableFailures"] == []

    assert len(report["structuralInvariants"]) == 7
    for inv in report["structuralInvariants"]:
        assert inv["passed"] is True, f"Invariant failed: {inv}"

    tt_by_id = {x["id"]: x for x in report["toanThu49"]}
    for uid in ("TT-DF-01", "TT-DF-04", "TT-DQ-07", "TT-DQ-10", "TT-DQ-27"):
        assert tt_by_id[uid]["status"] == "unreachable"
        assert tt_by_id[uid]["bySilo"]["toan-thu"]["hitCount"] == 0
        assert tt_by_id[uid]["bySilo"]["nam-phai"]["hitCount"] == 0
    # TT-DQ-21 (Văn Tinh Ám Củng / Xương Khúc Giáp Mệnh) is reachable (delta == 2 even)
    assert tt_by_id["TT-DQ-21"]["status"] == "verified"
    assert tt_by_id["TT-DQ-21"]["bySilo"]["toan-thu"]["hitCount"] > 0

    np_by_id = {x["id"]: x for x in report["namPhaiPatterns"]}
    # Silo divergence 1: Mã Đầu Đới Kiếm (Toàn Thư unreachable == 0 vs Nam Phái Ngọ > 0)
    assert tt_by_id["TT-DQ-10"]["bySilo"]["toan-thu"]["hitCount"] == 0
    assert np_by_id["NP-PC-08"]["bySilo"]["nam-phai"]["hitCount"] > 0

    # Silo divergence 2: Minh Lộc Ám Lộc (đối cung vs nhị hợp)
    assert tt_by_id["TT-DQ-25"]["bySilo"]["toan-thu"]["hitCount"] > 0
    assert np_by_id["NP-PC-13"]["bySilo"]["nam-phai"]["hitCount"] > 0

    # Silo divergence 3: Nhật Nguyệt Chiếu Bích (same palace vs opposite palace)
    assert tt_by_id["TT-DF-05"]["bySilo"]["toan-thu"]["hitCount"] > 0
    assert np_by_id["NP-PC-06"]["bySilo"]["nam-phai"]["hitCount"] > 0


def test_rules_calibration_cli_covers_all_silos_and_zero_hit_gate(tmp_path: Path) -> None:
    sample_rules = [
        {
            "id": "TST-ZW-NP",
            "silo": "nam-phai",
            "stratum": 1,
            "when": {
                "op": "star_brightness_in",
                "star": "Tử Vi",
                "palace": "Mệnh",
                "levels": ["Miếu", "Vượng", "Đắc"],
            },
        },
        {
            "id": "TST-ZW-TT",
            "silo": "toan-thu",
            "stratum": 1,
            "when": {"op": "vo_chinh_dieu", "palace": "Phụ Mẫu", "value": True},
        },
        {
            "id": "TST-ZW-OPS",
            "silo": "nam-phai",
            "stratum": 1,
            "when": {
                "op": "or",
                "args": [
                    {
                        "op": "and",
                        "args": [
                            {"op": "star_in_palace", "star": "Thiên Lương", "palace": "Huynh Đệ"},
                            {
                                "op": "palace_branch_in",
                                "palace": "Huynh Đệ",
                                "branches": list(range(12)),
                            },
                            {"op": "palace_major_count", "palace": "Huynh Đệ", "min": 1, "max": 2},
                        ],
                    },
                    {"op": "tam_khong_in_tam_phuong", "palace": "Mệnh", "minCount": 1},
                    {"op": "thai_tue_tu_linh", "scope": "tam_phuong"},
                    {"op": "star_co_located", "stars": ["Tử Vi", "Thiên Phủ"]},
                    {
                        "op": "star_in_relative_palace",
                        "star": "Thái Dương",
                        "palace": "Mệnh",
                        "relation": "opposite",
                    },
                    {
                        "op": "palace_star_count_in",
                        "palace": "Mệnh",
                        "stars": ["Tả Phụ", "Hữu Bật", "Văn Xương", "Văn Khúc"],
                        "min": 1,
                    },
                ],
            },
        },
        {
            "id": "TST-BZ-1",
            "silo": "bazi",
            "stratum": 1,
            "when": {
                "op": "and",
                "args": [
                    {"op": "day_stem_in", "stems": [0, 1, 2, 3, 4]},
                    {"op": "month_branch_in", "branches": [2, 3, 4, 5, 6, 7]},
                    {"op": "bazi_has_ten_god", "tenGod": "Chính Ấn"},
                ],
            },
        },
        {
            "id": "TST-CROSS-DERIVED",
            "silo": "cross",
            "stratum": 2,
            "when": {
                "op": "and",
                "args": [
                    {"op": "derived_node", "nodeId": "TST-ZW-NP"},
                    {
                        "op": "or",
                        "args": [
                            {"op": "bazi_strength_is", "value": "THAN_VUONG"},
                            {"op": "bazi_strength_is", "value": "THAN_NHUOC"},
                            {"op": "bazi_strength_is", "value": "CAN_BANG"},
                        ],
                    },
                ],
            },
        },
        {
            "id": "TST-LY-STATIC",
            "silo": "liuyao",
            "stratum": 1,
            "when": {"op": "liuyao_has_moving", "value": False},
        },
        {
            "id": "TST-LY-FLAG",
            "silo": "liuyao",
            "stratum": 1,
            "when": {
                "op": "and",
                "args": [
                    {"op": "liuyao_has_moving", "value": True},
                    {"op": "liuyao_state_flag", "flag": "hasPhucThan"},
                ],
            },
        },
        {
            "id": "TST-LY-REL",
            "silo": "liuyao",
            "stratum": 1,
            "when": {"op": "liuyao_the_ung_relation", "relation": "UNG_SINH_THE"},
        },
        {
            "id": "TST-UNREACHABLE-OK",
            "silo": "toan-thu",
            "stratum": 1,
            "classicalStatus": "unreachable",
            "when": {"op": "star_co_located", "stars": ["Thiên Mã", "Kình Dương"]},
        },
    ]

    rules_file = tmp_path / "rules.json"
    out_file = tmp_path / "rarity.json"
    rules_file.write_text(json.dumps(sample_rules, ensure_ascii=False), encoding="utf-8")

    rc = main(
        [
            "--count",
            "400",
            "--workers",
            "1",
            "--rules",
            str(rules_file),
            "--rules-out",
            str(out_file),
        ]
    )
    assert rc == 0
    assert out_file.exists()

    cal1 = json.loads(out_file.read_text(encoding="utf-8"))
    assert cal1["meta"]["count"] == 400
    assert cal1["meta"]["rulesCount"] == len(sample_rules)
    assert cal1["meta"]["zeroHitNonUnreachable"] == []
    for rid in (
        "TST-ZW-NP",
        "TST-ZW-TT",
        "TST-ZW-OPS",
        "TST-BZ-1",
        "TST-CROSS-DERIVED",
        "TST-LY-STATIC",
        "TST-LY-FLAG",
        "TST-LY-REL",
    ):
        entry = cal1["rules"][rid]
        assert entry["hitCount"] > 0, f"Expected > 0 hits for {rid}"
        assert entry["rarityPct"] == round(entry["hitCount"] * 100.0 / 400, 3)
        assert entry["frequencyBps"] == round(entry["hitCount"] * 10_000 / 400)
    # Derived rule hit count must never exceed parent rule hit count
    assert cal1["rules"]["TST-CROSS-DERIVED"]["hitCount"] <= cal1["rules"]["TST-ZW-NP"]["hitCount"]
    assert cal1["rules"]["TST-UNREACHABLE-OK"]["hitCount"] == 0

    # Determinism check
    cal2 = run_rules_calibration(rules_path=rules_file, count=400, workers=1)
    assert cal2["rules"] == cal1["rules"]

    # Non-unreachable 0-hit rule must return non-zero exit code
    bad_rules = [
        {
            "id": "TST-BAD-ZERO",
            "silo": "nam-phai",
            "stratum": 1,
            "when": {"op": "star_co_located", "stars": ["Thiên Mã", "Kình Dương"]},
        }
    ]
    bad_file = tmp_path / "bad_rules.json"
    bad_out = tmp_path / "bad_rarity.json"
    bad_file.write_text(json.dumps(bad_rules, ensure_ascii=False), encoding="utf-8")
    rc_bad = main(
        [
            "--count",
            "200",
            "--workers",
            "1",
            "--rules",
            str(bad_file),
            "--rules-out",
            str(bad_out),
        ]
    )
    assert rc_bad == 1
    bad_cal = json.loads(bad_out.read_text(encoding="utf-8"))
    assert bad_cal["meta"]["zeroHitNonUnreachable"] == ["TST-BAD-ZERO"]


def test_rules_calibration_same_stratum_fixpoint_and_unreachable_hit_gate(tmp_path: Path) -> None:
    # 1. Reverse-order 2-hop same-stratum derived_node chain (A -> B -> C all in stratum 2)
    fixpoint_rules = [
        {
            "id": "A_HOP2",
            "silo": "nam-phai",
            "stratum": 2,
            "when": {"op": "derived_node", "nodeId": "B_HOP1"},
        },
        {
            "id": "B_HOP1",
            "silo": "nam-phai",
            "stratum": 2,
            "when": {"op": "derived_node", "nodeId": "C_BASE"},
        },
        {
            "id": "C_BASE",
            "silo": "nam-phai",
            "stratum": 2,
            "when": {
                "op": "palace_branch_in",
                "palace": "Mệnh",
                "branches": [0, 1, 2, 3, 4, 5],
            },
        },
    ]
    fp_file = tmp_path / "fixpoint_rules.json"
    fp_out = tmp_path / "fixpoint_rarity.json"
    fp_file.write_text(json.dumps(fixpoint_rules, ensure_ascii=False), encoding="utf-8")

    rc = main(
        [
            "--count",
            "120",
            "--workers",
            "1",
            "--rules",
            str(fp_file),
            "--rules-out",
            str(fp_out),
        ]
    )
    assert rc == 0
    fp_cal = json.loads(fp_out.read_text(encoding="utf-8"))
    assert fp_cal["meta"]["zeroHitNonUnreachableCount"] == 0
    assert fp_cal["meta"]["unreachableWithHitsCount"] == 0
    assert fp_cal["meta"]["unreachableWithHits"] == []

    c_hits = fp_cal["rules"]["C_BASE"]["hitCount"]
    b_hits = fp_cal["rules"]["B_HOP1"]["hitCount"]
    a_hits = fp_cal["rules"]["A_HOP2"]["hitCount"]
    assert 0 < c_hits < 120
    # Must match across multi-pass fixed-point without double-counting
    assert a_hits == b_hits == c_hits

    # 2. Unreachable rule with > 0 hits must fail with exit code 1
    bad_unreachable_rules = [
        {
            "id": "TST-BAD-UNREACHABLE",
            "silo": "nam-phai",
            "stratum": 1,
            "classicalStatus": "unreachable",
            "when": {
                "op": "palace_branch_in",
                "palace": "Mệnh",
                "branches": list(range(12)),
            },
        }
    ]
    bad_file = tmp_path / "bad_unreachable.json"
    bad_out = tmp_path / "bad_unreachable_rarity.json"
    bad_file.write_text(json.dumps(bad_unreachable_rules, ensure_ascii=False), encoding="utf-8")

    rc_bad = main(
        [
            "--count",
            "50",
            "--workers",
            "1",
            "--rules",
            str(bad_file),
            "--rules-out",
            str(bad_out),
        ]
    )
    assert rc_bad == 1
    bad_cal = json.loads(bad_out.read_text(encoding="utf-8"))
    assert bad_cal["rules"]["TST-BAD-UNREACHABLE"]["hitCount"] == 50
    assert bad_cal["meta"]["unreachableWithHits"] == ["TST-BAD-UNREACHABLE"]
    assert bad_cal["meta"]["unreachableWithHitsCount"] == 1


def test_full_100k_report_if_present() -> None:
    if not DEFAULT_OUT_PATH.exists():
        return
    report = json.loads(DEFAULT_OUT_PATH.read_text(encoding="utf-8"))
    if report.get("totalCharts") != 100_000:
        return
    assert report["allPassed"] is True
    assert report["unreachableAllZero"] is True
    for pat in report["toanThu49"]:
        if pat["status"] == "unreachable":
            assert pat["bySilo"]["toan-thu"]["hitCount"] == 0
        else:
            assert pat["bySilo"]["toan-thu"]["hitCount"] >= 1, f"0 hits on judgeable {pat['id']}"
