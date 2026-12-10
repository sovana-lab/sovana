"""Thin PyO3 wrapper for 3-mode 2-chart Hợp Bàn synastry engine."""

from __future__ import annotations

from collections.abc import Mapping
from datetime import datetime, timedelta, timezone
from typing import Any

from sovana.kernel.models import ChartIR, ZiweiSilo
from sovana.rust_bridge import get_rust_engine, to_rust_json
from sovana.solver.models import HopBanReportIR

_VALID_SILOS = frozenset(("nam-phai", "toan-thu", "bac-phai-phi-tinh"))
_VN_TZ = timezone(timedelta(hours=7))


def _chart_luu_nien_year(chart: ChartIR, silo: ZiweiSilo) -> int | None:
    zw = (
        chart.ziwei_nam_phai
        if silo == "nam-phai"
        else chart.ziwei_toan_thu
        if silo == "toan-thu"
        else chart.ziwei_bac_phai_phi_tinh
    )
    if zw is not None and zw.luu_nien is not None:
        return zw.luu_nien.target_year
    return None


def evaluate_hop_ban(
    chart_a: ChartIR | Mapping[str, Any],
    chart_b: ChartIR | Mapping[str, Any],
    silo: ZiweiSilo = "nam-phai",
    target_year: int | None = None,
    label_a: str | None = None,
    label_b: str | None = None,
) -> HopBanReportIR:
    if not isinstance(silo, str) or silo not in _VALID_SILOS:
        raise ValueError(f"Invalid Ziwei silo: {silo!r}")
    if target_year is not None and (
        isinstance(target_year, bool) or not isinstance(target_year, int)
    ):
        raise ValueError(f"Invalid target_year: {target_year!r}")
    model_a = chart_a if isinstance(chart_a, ChartIR) else ChartIR.model_validate(chart_a)
    model_b = chart_b if isinstance(chart_b, ChartIR) else ChartIR.model_validate(chart_b)
    resolved_year = (
        target_year
        if target_year is not None
        else _chart_luu_nien_year(model_a, silo)
        or _chart_luu_nien_year(model_b, silo)
        or datetime.now(_VN_TZ).year
    )
    opts: dict[str, Any] = {"silo": silo, "targetYear": resolved_year}
    if label_a is not None:
        opts["labelA"] = label_a
    if label_b is not None:
        opts["labelB"] = label_b
    payload = {"chartA": model_a, "chartB": model_b, "options": opts}
    return HopBanReportIR.model_validate_json(
        get_rust_engine().evaluate_hop_ban(to_rust_json(payload))
    )
