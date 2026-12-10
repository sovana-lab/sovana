"""Thin PyO3 wrapper for historical Vietnam & IANA timezone resolution."""

from __future__ import annotations

from typing import Any

from sovana.geo_time.models import TimezoneResolution, VietnamTzZone
from sovana.rust_bridge import get_rust_engine, to_rust_json


def resolve_historical_timezone(
    year: int,
    month: int,
    day: int,
    hour: int,
    minute: int,
    second: int = 0,
    lat: float | None = None,
    lon: float | None = None,
    tz_zone: VietnamTzZone | None = None,
    iana_time_zone: str | None = None,
) -> TimezoneResolution:
    payload: dict[str, Any] = {
        "year": year,
        "month": month,
        "day": day,
        "hour": hour,
        "minute": minute,
        "second": second,
    }
    if lat is not None:
        payload["lat"] = lat
    if lon is not None:
        payload["lon"] = lon
    if tz_zone is not None:
        payload["tzZone"] = tz_zone
    if iana_time_zone is not None:
        payload["ianaTimeZone"] = iana_time_zone
    return TimezoneResolution.model_validate_json(
        get_rust_engine().resolve_historical_timezone(to_rust_json(payload))
    )
