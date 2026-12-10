"""Thin PyO3 wrapper for Zi Wei structured patterns & Định Tạp Cục detection."""

from __future__ import annotations

from typing import Any

from pydantic import TypeAdapter

from sovana.kernel.models import (
    ZiweiChartIR,
    ZiweiDinhTapReportIR,
    ZiweiStructuredPatternIR,
)
from sovana.rust_bridge import get_rust_engine, to_rust_json

_PATTERNS_ADAPTER = TypeAdapter(list[ZiweiStructuredPatternIR])


def detect_structured_patterns(chart: ZiweiChartIR) -> list[ZiweiStructuredPatternIR]:
    return _PATTERNS_ADAPTER.validate_json(
        get_rust_engine().detect_structured_patterns(to_rust_json(chart))
    )


def detect_dinh_tap_cuc(
    chart: ZiweiChartIR,
    lunar_birth_year: int,
    *,
    target_year: int | None = None,
) -> ZiweiDinhTapReportIR:
    payload: dict[str, Any] = {
        "chart": chart,
        "lunarBirthYear": lunar_birth_year,
    }
    if target_year is not None:
        payload["targetYear"] = target_year
    return ZiweiDinhTapReportIR.model_validate_json(
        get_rust_engine().detect_dinh_tap_cuc(to_rust_json(payload))
    )
