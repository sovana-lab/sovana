"""Thin PyO3 wrapper for the stratified paraconsistent rule DAG solver."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import Any

from sovana.geo_time.models import SovanaModel
from sovana.rust_bridge import get_rust_engine, to_plain, to_rust_json
from sovana.solver.models import SolverReportIR

_NEVER_COND: dict[str, Any] = {"op": "or", "args": []}
_VALID_FLY_MODES = frozenset(("NHAP_CUNG", "XUNG_CHIEU", "ANY"))
_VALID_TU_HOA_DIRS = frozenset(("LY_TAM", "HUONG_TAM", "SONG_TU_HOA", "ANY"))
_VALID_DUNG_THAN_ROLES = frozenset(("dungThan", "hyThan", "kyThan", "nhanThan", "dieuHau"))
_VALID_LY_SOURCES = frozenset(("HEXAGRAM_LINE", "PHUC_THAN", "NHAT_NGUYET"))
_VALID_PHUC_STATUSES = frozenset(("HUU_DUNG", "VO_DUNG"))
_VALID_LY_DIAGS = frozenset(
    (
        "TUAN_KHONG",
        "CHAN_KHONG",
        "GIA_KHONG",
        "TUAN_KHONG_CHAN",
        "TUAN_KHONG_GIA",
        "NGUYET_PHA",
        "NGUYET_PHA_BROKEN",
        "NGUYET_PHA_RESCUED",
        "NHAT_PHA",
        "AM_DONG",
        "DONG_TAN",
        "TIEN_THAN",
        "THOAI_THAN",
        "HOI_DAU_SINH",
        "HOI_DAU_KHAC",
        "HOA_TIEN_THAN",
        "HOA_THOAI_THAN",
        "HOA_HOI_DAU_SINH",
        "HOA_HOI_DAU_KHAC",
        "HOA_MO",
        "HOA_TUYET",
    )
)


def _sanitize_cond(cond: Mapping[str, Any]) -> dict[str, Any]:
    op = cond.get("op")
    if op in ("and", "or"):
        args = cond.get("args")
        if not isinstance(args, list):
            raise ValueError(f"Logical condition '{op}' requires a list 'args'")
        return {**cond, "args": [_sanitize_cond(a) for a in args]}
    if op == "not" and isinstance(cond.get("arg"), Mapping):
        return {**cond, "arg": _sanitize_cond(cond["arg"])}
    copy = dict(cond)
    if op == "palace_flies_sihua_to":
        m = copy.get("mode")
        if m in ("", None):
            copy.pop("mode", None)
        elif not isinstance(m, str) or m not in _VALID_FLY_MODES:
            return dict(_NEVER_COND)
    elif op == "palace_has_tu_hoa":
        d = copy.get("direction")
        if d in ("", None):
            copy.pop("direction", None)
        elif not isinstance(d, str) or d not in _VALID_TU_HOA_DIRS:
            return dict(_NEVER_COND)
        if copy.get("transform") in ("", None):
            copy.pop("transform", None)
    elif op in ("bazi_has_interaction", "bazi_luu_nien_interaction"):
        for k in ("hoaStatus", "resultElementVi", "subtype"):
            v = copy.get(k)
            if v in ("", None):
                copy.pop(k, None)
            elif not isinstance(v, str):
                return dict(_NEVER_COND)
    elif op == "bazi_dung_than_is":
        r = copy.get("role")
        if r in ("", None):
            copy.pop("role", None)
        elif not isinstance(r, str) or r not in _VALID_DUNG_THAN_ROLES:
            return dict(_NEVER_COND)
    elif op == "bazi_special_pattern_is":
        if "pattern" in copy and copy["pattern"] is not None:
            if not isinstance(copy["pattern"], str) or copy["pattern"] == "":
                return dict(_NEVER_COND)
    elif op == "liuyao_dung_than_status":
        s = copy.get("source")
        if s in ("", None):
            copy.pop("source", None)
        elif not isinstance(s, str) or s not in _VALID_LY_SOURCES:
            return dict(_NEVER_COND)
        ps = copy.get("phucStatus")
        if ps in ("", None):
            copy.pop("phucStatus", None)
        elif not isinstance(ps, str) or ps not in _VALID_PHUC_STATUSES:
            return dict(_NEVER_COND)
        lh = copy.get("isLuongHien")
        if lh is not None and not isinstance(lh, bool):
            return dict(_NEVER_COND)
    elif op == "liuyao_line_diagnostic":
        dg = copy.get("diagnostic")
        if not isinstance(dg, str) or dg not in _VALID_LY_DIAGS:
            return dict(_NEVER_COND)
    return copy


def _normalize_chart_dict(chart: SovanaModel | Mapping[str, Any]) -> dict[str, Any]:
    raw = to_plain(chart)
    if not isinstance(raw, dict):
        raise ValueError("chart must be a ChartIR or mapping")
    ly = raw.get("liuyao")
    if isinstance(ly, dict) and isinstance(ly.get("phucThan"), list) and ly["phucThan"]:
        pts = []
        for pt in ly["phucThan"]:
            if isinstance(pt, dict):
                pts.append(
                    {
                        **pt,
                        "phiSinhPhuc": pt.get("phiSinhPhuc", False),
                        "phiKhacPhuc": pt.get("phiKhacPhuc", False),
                        "phucKhacPhi": pt.get("phucKhacPhi", False),
                        "phiBlocksPhuc": pt.get("phiBlocksPhuc", False),
                        "status": pt.get("status", "HUU_DUNG"),
                        "reasonsVi": pt.get("reasonsVi", []),
                    }
                )
            else:
                pts.append(pt)
        raw = {**raw, "liuyao": {**ly, "phucThan": pts}}
    return raw


def evaluate_rules_dag(
    chart: SovanaModel | Mapping[str, Any],
    rules: Sequence[Mapping[str, Any] | SovanaModel] | None = None,
    context_filter: Mapping[str, Any] | SovanaModel | None = None,
) -> SolverReportIR:
    payload: dict[str, Any] = {"chart": _normalize_chart_dict(chart)}
    if rules is not None:
        sanitized: list[dict[str, Any]] = []
        for r in rules:
            rd = dict(to_plain(r))
            if isinstance(rd.get("when"), Mapping):
                rd["when"] = _sanitize_cond(rd["when"])
            sanitized.append(rd)
        payload["rules"] = sanitized
    if context_filter is not None:
        cf = dict(to_plain(context_filter))
        norm_cf: dict[str, Any] = {}
        if "careerCategory" in cf:
            norm_cf["careerCategory"] = cf["careerCategory"]
        elif "career_category" in cf:
            norm_cf["careerCategory"] = cf["career_category"]
        if "setting" in cf:
            norm_cf["setting"] = cf["setting"]
        payload["contextFilter"] = norm_cf
    return SolverReportIR.model_validate_json(
        get_rust_engine().evaluate_rules_dag(to_rust_json(payload))
    )
