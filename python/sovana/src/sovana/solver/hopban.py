"""Thin PyO3 wrapper for 3-mode 2-chart Hợp Bàn synastry engine."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any

from sovana.kernel.models import ChartIR, ZiweiSilo
from sovana.rust_bridge import get_rust_engine, to_rust_json
from sovana.solver.models import HopBanReportIR

_VALID_SILOS = frozenset(("nam-phai", "toan-thu", "bac-phai-phi-tinh"))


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
    opts: dict[str, Any] = {"silo": silo}
    if target_year is not None:
        opts["targetYear"] = target_year
    if label_a is not None:
        opts["labelA"] = label_a
    if label_b is not None:
        opts["labelB"] = label_b
    payload = {"chartA": chart_a, "chartB": chart_b, "options": opts}
    return HopBanReportIR.model_validate_json(
        get_rust_engine().evaluate_hop_ban(to_rust_json(payload))
    )
