"""Unit tests for Trạch Nhật (electional astrology) engine in sovana.geo_time."""

from __future__ import annotations

from typing import Any

import pytest
from pydantic import ValidationError
from sovana.geo_time import (
    ELECTIONAL_MAX_RANGE_DAYS,
    ElectionalPersonalProfile,
    evaluate_electional_day,
    find_auspicious_dates,
    normalize_electional_activity,
)


def test_golden_dates_12_truc_28_tu_hoang_dao() -> None:
    d1901_02_19 = evaluate_electional_day("1901-02-19")
    assert d1901_02_19.truc12.index == 2
    assert d1901_02_19.truc12.name_vi == "Mãn"
    assert d1901_02_19.tu28.index == 26
    assert d1901_02_19.tu28.name_vi == "Dực"
    assert len(d1901_02_19.hoang_dao_hours) == 6

    assert evaluate_electional_day("1901-02-20").tu28.index == 27
    assert evaluate_electional_day("1901-02-20").tu28.name_vi == "Chẩn"
    assert evaluate_electional_day("1901-02-21").tu28.index == 0
    assert evaluate_electional_day("1901-02-21").tu28.name_vi == "Giác"

    d2025_01_29 = evaluate_electional_day("2025-01-29")
    assert d2025_01_29.truc12.index == 9
    assert d2025_01_29.truc12.name_vi == "Thu"
    assert d2025_01_29.tu28.index == 20
    assert d2025_01_29.tu28.name_vi == "Sâm"

    d2026_01_01 = evaluate_electional_day("2026-01-01")
    assert d2026_01_01.truc12.index == 11
    assert d2026_01_01.truc12.name_vi == "Bế"
    assert d2026_01_01.tu28.index == 21
    assert d2026_01_01.tu28.name_vi == "Tỉnh"
    assert d2026_01_01.hoang_dao_day is False
    assert d2026_01_01.hoang_dao_god_index == 3
    assert d2026_01_01.hoang_dao_god_vi == "Chu Tước"

    d2026_02_17 = evaluate_electional_day("2026-02-17")
    assert d2026_02_17.day_branch_index == 10
    assert d2026_02_17.truc12.index == 8
    assert d2026_02_17.truc12.name_vi == "Thành"
    assert d2026_02_17.tu28.index == 12
    assert d2026_02_17.tu28.name_vi == "Thất"
    assert d2026_02_17.hoang_dao_day is True
    assert d2026_02_17.hoang_dao_god_index == 10
    assert d2026_02_17.hoang_dao_god_vi == "Tư Mệnh"
    assert [h.branch_index for h in d2026_02_17.hoang_dao_hours] == [2, 4, 5, 8, 9, 11]

    d2026_06_01 = evaluate_electional_day("2026-06-01")
    assert d2026_06_01.truc12.index == 1
    assert d2026_06_01.truc12.name_vi == "Trừ"
    assert d2026_06_01.tu28.index == 4
    assert d2026_06_01.tu28.name_vi == "Tâm"
    assert d2026_06_01.hoang_dao_day is True
    assert d2026_06_01.hoang_dao_god_index == 0
    assert d2026_06_01.hoang_dao_god_vi == "Thanh Long"


def test_solar_term_giao_tiet_trung_truc() -> None:
    d1 = evaluate_electional_day("2026-03-05")
    d2 = evaluate_electional_day("2026-03-06")
    assert d1.bazi_month_branch_index == 2
    assert d2.bazi_month_branch_index == 3
    assert d1.truc12.index == 0
    assert d2.truc12.index == 0


def test_personalized_14_day_range_clashes_and_resonance() -> None:
    personal = ElectionalPersonalProfile(
        natal_year_stem_index=6,
        natal_year_branch_index=6,
        natal_day_stem_index=0,
        natal_day_branch_index=2,
        dung_than_element_vi="Thủy",
        hy_than_element_vi="Kim",
        ky_than_elements_vi=["Hỏa"],
        menh_branch_index=4,
    )
    res = find_auspicious_dates(
        start_date="2026-06-01",
        end_date="2026-06-14",
        activity="khai-truong",
        location="Hà Nội",
        personal=personal,
    )
    assert len(res.sha256) == 64
    assert res.basis == "SOLAR_TERM_MONTH"
    assert res.personalized is True
    assert res.total_days_evaluated == 14
    assert len(res.days) == 14
    assert len(res.top_days) == 5

    for d in res.days:
        assert 0 <= d.score <= 100
        assert len(d.hoang_dao_hours) == 6

    thai_tue_day = next(d for d in res.days if d.day_branch_index == 0)
    assert any("Xung Thái Tuế" in r for r in thai_tue_day.clash_reasons)
    assert any(any("Dụng Thần" in r for r in d.auspicious_reasons) for d in res.days)
    assert any(any(h.is_personal_clash for h in d.hoang_dao_hours) for d in res.days)

    res_alias = find_auspicious_dates(
        start_date="2026-06-01",
        end_date="2026-06-14",
        activity="KHAI_TRUONG",
        location="Hà Nội",
        personal=personal,
    )
    assert res_alias.activity == "khai-truong"
    assert res_alias.sha256 == res.sha256


def test_taboos_and_validation_errors() -> None:
    assert normalize_electional_activity(None) == "tong-quat"
    assert normalize_electional_activity("CHUNG") == "tong-quat"
    assert normalize_electional_activity("KY_KET") == "ky-hop-dong"

    span_93 = find_auspicious_dates("2026-01-01", "2026-04-03")
    assert span_93.total_days_evaluated == ELECTIONAL_MAX_RANGE_DAYS
    for taboo in (
        "Nguyệt Kỵ",
        "Tam Nương",
        "Nguyệt Phá",
        "Sát Chủ",
        "Thọ Tử",
        "Dương Công Kỵ Nhật",
    ):
        assert any(taboo in d.taboos for d in span_93.days)

    with pytest.raises(ValueError, match="exceeding maximum allowed 93 days"):
        find_auspicious_dates("2026-01-01", "2026-04-04")
    with pytest.raises(ValueError, match="must be on or after"):
        find_auspicious_dates("2026-06-14", "2026-06-01")
    with pytest.raises(ValueError, match="Invalid Gregorian"):
        evaluate_electional_day("2026-02-30")
    with pytest.raises(ValueError, match="Invalid Gregorian"):
        evaluate_electional_day("2026-13-01")
    with pytest.raises(ValueError, match="outside ephemeris"):
        evaluate_electional_day("1899-12-31")
    with pytest.raises(ValueError, match="outside ephemeris"):
        evaluate_electional_day("2101-01-01")
    with pytest.raises(ValueError, match="control characters"):
        find_auspicious_dates("2026-06-01", activity="khai\x00truong")
    with pytest.raises(ValueError, match="Unknown electional activity"):
        find_auspicious_dates("2026-06-01", activity="unknown-act")


def test_adversarial_validation_defects_1_to_5() -> None:
    # Defect #1: ASCII control characters & invalid types in location (never AttributeError)
    bad_locations: list[Any] = [
        "Hà Nội\n",
        "Hà\rNội",
        "Hà\tNội",
        "Hà\x00Nội",
        "Hà\x7fNội",
        "",
        "   ",
        {"name": "Hà Nội\n"},
        {"code": "01\n"},
        {"name": 123},
        {"code": None},
        None,
        123,
        [],
    ]
    for bad_loc in bad_locations:
        with pytest.raises(ValueError):
            find_auspicious_dates("2026-06-01", location=bad_loc)
        with pytest.raises(ValueError):
            evaluate_electional_day("2026-06-01", location=bad_loc)

    # Defect #2: NaN, Infinity, bool, out-of-range WGS-84 coordinates rejected
    bad_coords: list[dict[str, Any]] = [
        {"lat": float("nan"), "lon": 105},
        {"lat": 21, "lon": float("inf")},
        {"lat": float("-inf"), "lon": 105},
        {"lat": 999, "lon": 105},
        {"lat": -91, "lon": 105},
        {"lat": 21, "lon": 181},
        {"lat": 21, "lon": -181},
        {"lat": 21},
        {"lat": "21", "lon": 105},
        {"lat": True, "lon": 105},
    ]
    for bad_coord in bad_coords:
        with pytest.raises(ValueError, match="WGS-84"):
            find_auspicious_dates("2026-06-01", location=bad_coord)

    # Defect #2: Valid integer, -0.0, and tiny micro-degree coordinates format identically to JS
    int_res = find_auspicious_dates("2026-06-01", "2026-06-03", location={"lat": 21, "lon": 105})
    assert int_res.location == "21, 105"
    assert len(int_res.sha256) == 64

    neg_zero_res = find_auspicious_dates("2026-06-01", location={"lat": -0.0, "lon": -0.0})
    assert neg_zero_res.location == "0, 0"

    tiny_res = find_auspicious_dates("2026-06-01", location={"lat": 0.00001, "lon": 105.000001})
    assert tiny_res.location == "0.00001, 105.000001"

    # Defect #3: Trailing newline & non-ASCII Unicode digits rejected in dates
    for bad_date in ("2026-06-01\n", "٢٠٢٦-٠٦-٠١", "２０２６-０６-０１"):
        with pytest.raises(ValueError, match="YYYY-MM-DD"):
            evaluate_electional_day(bad_date)
    with pytest.raises(ValueError, match="YYYY-MM-DD"):
        find_auspicious_dates("2026-06-01", "2026-06-02\n")

    # Defect #4: StrictInt & StrictStr on ElectionalPersonalProfile (dict & direct construction)
    bad_personal_dicts: list[Any] = [
        {"natalYearStemIndex": True, "natalYearBranchIndex": 0},
        {"natalYearStemIndex": "5", "natalYearBranchIndex": 0},
        {"natalYearStemIndex": 5.0, "natalYearBranchIndex": 0},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": False},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "natalDayStemIndex": True},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "natalDayBranchIndex": "2"},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "menhBranchIndex": True},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "kyThanElementsVi": "Mộc"},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "kyThanElementsVi": ["Mộc\n"]},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "kyThanElementsVi": [123]},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "dungThanElementVi": "Thủy\n"},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "dungThanElementVi": 123},
        {"natalYearStemIndex": 0, "natalYearBranchIndex": 0, "hyThanElementVi": "Kim\r"},
        [],
        "invalid",
    ]
    for bad_p in bad_personal_dicts:
        with pytest.raises(ValueError):
            evaluate_electional_day("2026-06-01", personal=bad_p)

    # Direct ElectionalPersonalProfile construction rejects bool/str/float/control chars
    direct_bad_kwargs: list[dict[str, Any]] = [
        {"natal_year_stem_index": True, "natal_year_branch_index": False},
        {"natal_year_stem_index": "5", "natal_year_branch_index": 0},
        {"natal_year_stem_index": 1.0, "natal_year_branch_index": 0},
        {"natal_year_stem_index": 0, "natal_year_branch_index": 0, "ky_than_elements_vi": "Mộc"},
        {
            "natal_year_stem_index": 0,
            "natal_year_branch_index": 0,
            "dung_than_element_vi": "Thủy\n",
        },
    ]
    for kwargs in direct_bad_kwargs:
        with pytest.raises(ValidationError):
            ElectionalPersonalProfile(**kwargs)
