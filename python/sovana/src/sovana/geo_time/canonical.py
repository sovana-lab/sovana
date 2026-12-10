"""Thin PyO3 wrapper for JCS canonical JSON, SHA-256, and birth temporal normalization."""

from __future__ import annotations

from typing import Any

from sovana.geo_time.models import (
    CalendarMode,
    LateZiPolicy,
    LeapMonthPolicy,
    NormalizedBirthTemporal,
    TimeMode,
)
from sovana.rust_bridge import get_rust_engine, require_rust_backend, to_rust_json


def canonical_json(value: Any) -> str:
    """Serialize any Python value/SovanaModel to RFC 8785 JCS canonical JSON via Rust."""
    return str(require_rust_backend().canonical_json(to_rust_json(value)))


def sha256_canonical(value: Any) -> str:
    """Compute SHA-256 hex digest of RFC 8785 JCS canonical JSON via Rust."""
    return str(require_rust_backend().sha256_canonical(to_rust_json(value)))


def normalize_birth_temporal(
    year: int,
    month: int,
    day: int,
    hour: int,
    minute: int,
    location: str | dict[str, Any],
    second: int = 0,
    iana_time_zone: str | None = None,
    calendar_mode: CalendarMode = "VN_HISTORICAL",
    leap_month_policy: LeapMonthPolicy = "keep",
    late_zi_policy: LateZiPolicy = "next-day",
    time_mode: TimeMode | None = None,
    migration_destination: str | dict[str, Any] | None = None,
) -> NormalizedBirthTemporal:
    payload: dict[str, Any] = {
        "year": year,
        "month": month,
        "day": day,
        "hour": hour,
        "minute": minute,
        "second": second,
        "location": location,
        "calendarMode": calendar_mode,
        "leapMonthPolicy": leap_month_policy,
        "lateZiPolicy": late_zi_policy,
    }
    if iana_time_zone is not None:
        payload["ianaTimeZone"] = iana_time_zone
    if time_mode is not None:
        payload["timeMode"] = time_mode
    if migration_destination is not None:
        payload["migrationDestination"] = migration_destination
    return NormalizedBirthTemporal.model_validate_json(
        get_rust_engine().normalize_birth_temporal(to_rust_json(payload))
    )
