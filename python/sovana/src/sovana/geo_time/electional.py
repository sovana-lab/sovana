"""Thin PyO3 wrapper for Vietnamese Trạch Nhật (electional date selection)."""

from __future__ import annotations

import math
import re
from typing import Any, cast

from sovana.geo_time.data import load_electional_axiom
from sovana.geo_time.models import (
    CalendarMode,
    ElectionalActivity,
    ElectionalDayResult,
    ElectionalPersonalProfile,
    FindAuspiciousDatesResult,
)
from sovana.rust_bridge import get_rust_engine, to_rust_json

ELECTIONAL_MAX_RANGE_DAYS = 93
_ISO_DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def _has_control_char(s: str) -> bool:
    return any(ord(ch) < 32 or ord(ch) == 127 for ch in s)


def _validate_date(date_str: Any, field: str) -> None:
    if not isinstance(date_str, str) or not _ISO_DATE_RE.match(date_str):
        raise ValueError(f"Field '{field}' must match YYYY-MM-DD, got '{date_str}'")


def _validate_location(loc: Any) -> None:
    if isinstance(loc, str):
        if _has_control_char(loc) or not loc.strip():
            raise ValueError("Invalid location string")
        return
    if not isinstance(loc, dict):
        raise ValueError("Invalid location input")
    if "lat" in loc or "lon" in loc:
        lat, lon = loc.get("lat"), loc.get("lon")
        if (
            isinstance(lat, bool)
            or isinstance(lon, bool)
            or not isinstance(lat, (int, float))
            or not isinstance(lon, (int, float))
            or not math.isfinite(lat)
            or not math.isfinite(lon)
            or lat < -90
            or lat > 90
            or lon < -180
            or lon > 180
        ):
            raise ValueError(
                "Location coordinates must be finite WGS-84 numbers "
                "(lat in [-90, 90], lon in [-180, 180])"
            )
    if "name" in loc and (not isinstance(loc["name"], str) or _has_control_char(loc["name"])):
        raise ValueError("Invalid location name")
    if "code" in loc and (not isinstance(loc["code"], str) or _has_control_char(loc["code"])):
        raise ValueError("Invalid location code")


def _normalize_personal(
    personal: ElectionalPersonalProfile | dict[str, Any] | None,
) -> dict[str, Any] | None:
    if personal is None:
        return None
    if isinstance(personal, ElectionalPersonalProfile):
        return personal.model_dump(by_alias=True, exclude_none=True)
    if not isinstance(personal, dict):
        raise ValueError("Field personal must be a dict or ElectionalPersonalProfile")
    return ElectionalPersonalProfile.model_validate(personal).model_dump(
        by_alias=True, exclude_none=True
    )


def normalize_electional_activity(
    raw: str | None,
    spec: dict[str, Any] | None = None,
) -> ElectionalActivity:
    if raw is None:
        return "tong-quat"
    if not isinstance(raw, str):
        raise ValueError("Electional activity must be a string")
    if _has_control_char(raw):
        raise ValueError("Electional activity contains forbidden control characters")
    key = raw.strip().lower()
    if not key:
        raise ValueError("Electional activity cannot be empty")
    ax = spec if spec is not None else load_electional_axiom()
    activities = ax.get("activities", {})
    if key in activities:
        return cast(ElectionalActivity, key)
    aliases = ax.get("activityAliases", {})
    if key in aliases and aliases[key] in activities:
        return cast(ElectionalActivity, aliases[key])
    raise ValueError(f"Unknown electional activity: '{raw}'")


def evaluate_electional_day(
    date: str,
    activity: str | None = None,
    location: str | dict[str, Any] = "Hà Nội",
    calendar_mode: CalendarMode = "VN_HISTORICAL",
    personal: ElectionalPersonalProfile | dict[str, Any] | None = None,
) -> ElectionalDayResult:
    _validate_date(date, "date")
    _validate_location(location)
    norm_personal = _normalize_personal(personal)
    payload: dict[str, Any] = {
        "date": date,
        "location": location,
        "calendarMode": calendar_mode,
    }
    if activity is not None:
        payload["activity"] = activity
    if norm_personal is not None:
        payload["personal"] = norm_personal
    return ElectionalDayResult.model_validate_json(
        get_rust_engine().evaluate_electional_day(to_rust_json(payload))
    )


def find_auspicious_dates(
    start_date: str,
    end_date: str | None = None,
    activity: str | None = None,
    location: str | dict[str, Any] = "Hà Nội",
    calendar_mode: CalendarMode = "VN_HISTORICAL",
    top_n: int = 5,
    personal: ElectionalPersonalProfile | dict[str, Any] | None = None,
) -> FindAuspiciousDatesResult:
    _validate_date(start_date, "startDate")
    if end_date is not None:
        _validate_date(end_date, "endDate")
    _validate_location(location)
    norm_personal = _normalize_personal(personal)
    payload: dict[str, Any] = {
        "startDate": start_date,
        "location": location,
        "calendarMode": calendar_mode,
        "topN": top_n,
    }
    if end_date is not None:
        payload["endDate"] = end_date
    if activity is not None:
        payload["activity"] = activity
    if norm_personal is not None:
        payload["personal"] = norm_personal
    return FindAuspiciousDatesResult.model_validate_json(
        get_rust_engine().find_auspicious_dates(to_rust_json(payload))
    )
