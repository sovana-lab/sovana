"""13 Jade Almanac CC0 Bazi convention probes + Late Zi + time_mode='civil' parity tests."""

from __future__ import annotations

import pytest
from sovana.geo_time import normalize_birth_temporal, sha256_canonical
from sovana.kernel import compile_chart_ir

BEIJING = {"lat": 39.9042, "lon": 116.4074}
KASHGAR = {"lat": 39.4677, "lon": 75.9898}

JADE_PROBES = [
    (
        "BASE", 1995, 6, 20, 10, 0, BEIJING, 28800, "Mang Chủng",
        ["Ất Hợi", "Nhâm Ngọ", "Nhâm Ngọ", "Ất Tỵ"],
    ),
    (
        "A1", 1985, 2, 10, 12, 0, BEIJING, 28800, "Lập Xuân",
        ["Ất Sửu", "Mậu Dần", "Canh Thìn", "Nhâm Ngọ"],
    ),
    (
        "A2", 1966, 1, 28, 12, 0, BEIJING, 28800, "Đại Hàn",
        ["Ất Tỵ", "Kỷ Sửu", "Đinh Hợi", "Bính Ngọ"],
    ),
    (
        "B1", 1990, 6, 15, 23, 30, BEIJING, 32400, "Mang Chủng",
        ["Canh Ngọ", "Nhâm Ngọ", "Tân Hợi", "Kỷ Hợi"],
    ),
    (
        "B2", 1990, 6, 15, 22, 30, BEIJING, 32400, "Mang Chủng",
        ["Canh Ngọ", "Nhâm Ngọ", "Tân Hợi", "Kỷ Hợi"],
    ),
    (
        "C1", 1988, 2, 4, 22, 0, BEIJING, 28800, "Đại Hàn",
        ["Đinh Mão", "Quý Sửu", "Kỷ Sửu", "Ất Hợi"],
    ),
    (
        "C2", 1988, 2, 4, 23, 0, BEIJING, 28800, "Lập Xuân",
        ["Mậu Thìn", "Giáp Dần", "Kỷ Sửu", "Ất Hợi"],
    ),
    (
        "D1", 1995, 6, 15, 9, 20, KASHGAR, 28800, "Mang Chủng",
        ["Ất Hợi", "Nhâm Ngọ", "Đinh Sửu", "Quý Mão"],
    ),
    (
        "D2", 1995, 6, 15, 9, 20, BEIJING, 28800, "Mang Chủng",
        ["Ất Hợi", "Nhâm Ngọ", "Đinh Sửu", "Ất Tỵ"],
    ),
    (
        "E1", 1988, 7, 15, 15, 30, BEIJING, 32400, "Tiểu Thử",
        ["Mậu Thìn", "Kỷ Mùi", "Tân Mùi", "Ất Mùi"],
    ),
    (
        "E2", 1988, 11, 15, 15, 30, BEIJING, 28800, "Lập Đông",
        ["Mậu Thìn", "Quý Hợi", "Giáp Tuất", "Nhâm Thân"],
    ),
    (
        "F1", 2024, 8, 7, 8, 0, BEIJING, 28800, "Đại Thử",
        ["Giáp Thìn", "Tân Mùi", "Quý Mão", "Bính Thìn"],
    ),
    (
        "F2", 2024, 8, 7, 9, 0, BEIJING, 28800, "Lập Thu",
        ["Giáp Thìn", "Nhâm Thân", "Quý Mão", "Bính Thìn"],
    ),
]


@pytest.mark.parametrize(
    "probe_id,year,month,day,hour,minute,loc,tz_sec,term_vi,pillars_vi",
    JADE_PROBES,
)
def test_jade_almanac_13_bazi_probes(
    probe_id: str,
    year: int,
    month: int,
    day: int,
    hour: int,
    minute: int,
    loc: dict[str, float],
    tz_sec: int,
    term_vi: str,
    pillars_vi: list[str],
) -> None:
    res = normalize_birth_temporal(
        year=year,
        month=month,
        day=day,
        hour=hour,
        minute=minute,
        location=loc,
        iana_time_zone="Asia/Shanghai",
        calendar_mode="CN_UTC8",
    )
    assert res.timezone.utc_offset_seconds == tz_sec, probe_id
    assert res.solar_term.term_name_vi == term_vi, probe_id
    assert [
        res.pillars.bazi_year_pillar.label_vi,
        res.pillars.bazi_month_pillar.label_vi,
        res.pillars.day_pillar.label_vi,
        res.pillars.hour_pillar.label_vi,
    ] == pillars_vi, probe_id
    assert len(sha256_canonical(res)) == 64


def test_late_zi_and_civil_time_mode() -> None:
    next_day = normalize_birth_temporal(
        year=1995,
        month=6,
        day=20,
        hour=23,
        minute=30,
        location=BEIJING,
        iana_time_zone="Asia/Shanghai",
        calendar_mode="CN_UTC8",
        late_zi_policy="next-day",
    )
    curr_day = normalize_birth_temporal(
        year=1995,
        month=6,
        day=20,
        hour=23,
        minute=30,
        location=BEIJING,
        iana_time_zone="Asia/Shanghai",
        calendar_mode="CN_UTC8",
        late_zi_policy="current-day",
    )
    assert next_day.true_solar_time.is_late_zi is True
    assert next_day.pillars.day_pillar.label_vi == "Quý Mùi"
    assert next_day.pillars.hour_pillar.label_vi == "Nhâm Tý"
    assert curr_day.pillars.day_pillar.label_vi == "Nhâm Ngọ"
    assert curr_day.pillars.hour_pillar.label_vi == "Canh Tý"

    civil = normalize_birth_temporal(
        year=2006,
        month=8,
        day=31,
        hour=9,
        minute=5,
        location="Điện Biên",
        calendar_mode="VN_UTC7",
        time_mode="civil",
    )
    assert civil.input_echo.time_mode == "civil"
    assert civil.effective_shichen_branch == 5
    assert civil.effective_shichen_branch_vi == "Tỵ"
    assert civil.true_solar_time.shichen_branch == 4
    chart = compile_chart_ir(temporal=civil, gender="male")
    assert chart.ziwei_nam_phai.menh_branch != compile_chart_ir(
        temporal=normalize_birth_temporal(
            year=2006,
            month=8,
            day=31,
            hour=9,
            minute=5,
            location="Điện Biên",
            calendar_mode="VN_UTC7",
        ),
        gender="male",
    ).ziwei_nam_phai.menh_branch
