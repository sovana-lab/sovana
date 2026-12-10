"""Thin PyO3 wrapper for Vietnamese/Chinese lunisolar conversion and sexagenary pillars."""

from __future__ import annotations

from typing import Any

from sovana.geo_time.models import (
    CalendarMode,
    ConvertLunarToSolarResult,
    EphemerisTable,
    LateZiPolicy,
    LeapMonthPolicy,
    LunarDateResult,
    LunarYearLeapInfo,
    SexagenaryPillars,
    SolarDateResult,
)
from sovana.rust_bridge import get_rust_engine, to_rust_json


def compute_effective_lunar_month(
    lunar_month: int,
    lunar_day: int,
    is_leap_month: bool,
    policy: LeapMonthPolicy,
) -> int:
    if not is_leap_month or policy in ("keep", "prev-month"):
        return lunar_month
    if policy == "next-month":
        return (lunar_month % 12) + 1
    return (lunar_month % 12) + 1 if lunar_day >= 16 else lunar_month


def solar_to_lunar(
    eph: EphemerisTable,
    epoch_day: int,
    calendar_mode: CalendarMode = "VN_UTC7",
    leap_month_policy: LeapMonthPolicy = "keep",
    offset_seconds_override: int | None = None,
) -> LunarDateResult:
    _ = eph
    payload: dict[str, Any] = {
        "epochDay": epoch_day,
        "calendarMode": calendar_mode,
        "leapMonthPolicy": leap_month_policy,
    }
    if offset_seconds_override is not None:
        payload["offsetSecondsOverride"] = offset_seconds_override
    return LunarDateResult.model_validate_json(
        get_rust_engine().solar_to_lunar(to_rust_json(payload))
    )


def lunar_to_solar(
    eph: EphemerisTable,
    lunar_year: int,
    lunar_month: int,
    lunar_day: int,
    is_leap_month: bool = False,
    calendar_mode: CalendarMode = "VN_UTC7",
    offset_seconds_override: int | None = None,
) -> SolarDateResult:
    _ = eph
    payload: dict[str, Any] = {
        "lunarYear": lunar_year,
        "lunarMonth": lunar_month,
        "lunarDay": lunar_day,
        "isLeapMonth": is_leap_month,
        "calendarMode": calendar_mode,
    }
    if offset_seconds_override is not None:
        payload["offsetSecondsOverride"] = offset_seconds_override
    return SolarDateResult.model_validate_json(
        get_rust_engine().lunar_to_solar(to_rust_json(payload))
    )


def convert_lunar_to_solar(
    lunar_year: int,
    lunar_month: int,
    lunar_day: int,
    is_leap_month: bool = False,
    calendar_mode: CalendarMode = "VN_UTC7",
    location: str | dict[str, Any] | None = None,
    offset_seconds_override: int | None = None,
) -> ConvertLunarToSolarResult:
    payload: dict[str, Any] = {
        "lunarYear": lunar_year,
        "lunarMonth": lunar_month,
        "lunarDay": lunar_day,
        "isLeapMonth": is_leap_month,
        "calendarMode": calendar_mode,
    }
    if location is not None:
        payload["location"] = location
    if offset_seconds_override is not None:
        payload["offsetSecondsOverride"] = offset_seconds_override
    return ConvertLunarToSolarResult.model_validate_json(
        get_rust_engine().convert_lunar_to_solar(to_rust_json(payload))
    )


def get_lunar_year_leap_info(
    lunar_year: int,
    calendar_mode: CalendarMode = "VN_UTC7",
    offset_seconds_override: int | None = None,
) -> LunarYearLeapInfo:
    payload: dict[str, Any] = {
        "lunarYear": lunar_year,
        "calendarMode": calendar_mode,
    }
    if offset_seconds_override is not None:
        payload["offsetSecondsOverride"] = offset_seconds_override
    return LunarYearLeapInfo.model_validate_json(
        get_rust_engine().get_lunar_year_leap_info(to_rust_json(payload))
    )


def compute_sexagenary_pillars(
    eph: EphemerisTable,
    instant_unix_ms: int,
    lunar_year: int,
    true_solar_epoch_day: int,
    shichen_branch: int,
    is_late_zi: bool,
    late_zi_policy: LateZiPolicy = "next-day",
) -> SexagenaryPillars:
    from sovana.geo_time.ephemeris import civil_from_epoch_day, local_epoch_day_from_seconds

    approx_epoch_day = local_epoch_day_from_seconds(instant_unix_ms, 0)
    greg_year, _, _ = civil_from_epoch_day(approx_epoch_day)
    if greg_year < eph.start_year or greg_year > eph.end_year:
        raise IndexError(
            f"Year {greg_year} out of ephemeris bounds [{eph.start_year}, {eph.end_year}]"
        )
    payload = {
        "instantUnixMs": instant_unix_ms,
        "lunarYear": lunar_year,
        "trueSolarEpochDay": true_solar_epoch_day,
        "shichenBranch": shichen_branch,
        "isLateZi": is_late_zi,
        "lateZiPolicy": late_zi_policy,
    }
    return SexagenaryPillars.model_validate_json(
        get_rust_engine().compute_sexagenary_pillars(to_rust_json(payload))
    )
