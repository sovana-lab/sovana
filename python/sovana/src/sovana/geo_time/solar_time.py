"""Thin PyO3 wrapper for True Solar Time & Meeus Equation of Time."""

from __future__ import annotations

from sovana.geo_time.ephemeris import js_round
from sovana.geo_time.models import TrueSolarTimeResult
from sovana.rust_bridge import get_rust_engine, require_rust_backend, to_rust_json


def delta_t_seconds(decimal_year: float) -> float:
    return float(require_rust_backend().delta_t_seconds(float(decimal_year)))


def meeus_equation_of_time_seconds(unix_ms: int) -> float:
    return float(require_rust_backend().meeus_equation_of_time_seconds(int(unix_ms)))


def equation_of_time_centiseconds(unix_ms: int) -> int:
    return js_round(meeus_equation_of_time_seconds(unix_ms) * 100.0)


def longitude_correction_ms(lon_micro_deg: int, utc_offset_seconds: int) -> int:
    num = lon_micro_deg * 240 - utc_offset_seconds * 1_000_000
    return (num + 500) // 1000 if num >= 0 else -((-num + 500) // 1000)


def branch_from_solar_ms_of_day(ms_of_day: int) -> int:
    if ms_of_day >= 82_800_000 or ms_of_day < 3_600_000:
        return 0
    return ((ms_of_day - 3_600_000) // 7_200_000) + 1


def compute_true_solar_time(
    year: int,
    month: int,
    day: int,
    hour: int,
    minute: int,
    second: int = 0,
    lon: float = 105.0,
    utc_offset_seconds: int = 25200,
) -> TrueSolarTimeResult:
    payload = {
        "year": year,
        "month": month,
        "day": day,
        "hour": hour,
        "minute": minute,
        "second": second,
        "lon": lon,
        "utcOffsetSeconds": utc_offset_seconds,
    }
    return TrueSolarTimeResult.model_validate_json(
        get_rust_engine().compute_true_solar_time(to_rust_json(payload))
    )
