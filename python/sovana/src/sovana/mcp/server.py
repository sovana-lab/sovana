"""JSON-RPC 2.0 Model Context Protocol (MCP) dispatcher and 5 SOVANA domain tools."""

from __future__ import annotations

import json
import sys
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any, BinaryIO, Literal, cast

from sovana.geo_time import (
    CalendarMode,
    LateZiPolicy,
    LeapMonthPolicy,
    NormalizedBirthTemporal,
    map_34_to_63,
    map_63_to_34,
    normalize_birth_temporal,
    resolve_location,
    sha256_canonical,
)
from sovana.geo_time.models import SovanaModel
from sovana.mcp.transport import serve_stdio_binary

SUPPORTED_PROTOCOL_VERSIONS = frozenset({"2025-06-18", "2025-03-26", "2024-11-05"})
DEFAULT_PROTOCOL_VERSION = "2024-11-05"

_SHORTHAND_LOCATIONS: dict[str, str] = {
    "tp.hcm": "TP. Hồ Chí Minh",
    "tp hcm": "TP. Hồ Chí Minh",
    "tphcm": "TP. Hồ Chí Minh",
    "hcm": "TP. Hồ Chí Minh",
    "hn": "Hà Nội",
    "dn": "Đà Nẵng",
    "đn": "Đà Nẵng",
}


def _to_plain_json(value: Any) -> Any:
    if isinstance(value, SovanaModel):
        return _to_plain_json(value.to_canonical_dict())
    if hasattr(value, "model_dump"):
        return _to_plain_json(value.model_dump(by_alias=True))
    if isinstance(value, dict):
        return {str(k): _to_plain_json(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [_to_plain_json(v) for v in value]
    return value


def _sanitize_location_query(raw: Any) -> str | dict[str, Any]:
    if isinstance(raw, str):
        trimmed = raw.strip()
        return _SHORTHAND_LOCATIONS.get(trimmed.lower(), trimmed)
    if isinstance(raw, dict):
        out: dict[str, Any] = {}
        if isinstance(raw.get("code"), str):
            out["code"] = raw["code"]
        if isinstance(raw.get("name"), str):
            t = raw["name"].strip()
            out["name"] = _SHORTHAND_LOCATIONS.get(t.lower(), t)
        if isinstance(raw.get("lat"), (int, float)):
            out["lat"] = float(raw["lat"])
        if isinstance(raw.get("lon"), (int, float)):
            out["lon"] = float(raw["lon"])
        return out
    raise ValueError("location must be a non-empty string or {code, name, lat, lon} object")


def _normalize_from_args(args: dict[str, Any]) -> NormalizedBirthTemporal:
    if isinstance(args.get("temporal"), NormalizedBirthTemporal):
        return cast(NormalizedBirthTemporal, args["temporal"])
    if isinstance(args.get("temporal"), dict):
        return NormalizedBirthTemporal.model_validate(args["temporal"])

    year = int(args["year"])
    month = int(args["month"])
    day = int(args["day"])
    hour = int(args.get("hour", 12))
    minute = int(args.get("minute", 0))
    second = int(args.get("second", 0))
    loc = _sanitize_location_query(args["location"])
    iana_tz = str(args["ianaTimeZone"]) if isinstance(args.get("ianaTimeZone"), str) else None
    cal_mode = cast(CalendarMode, args.get("calendarMode", "VN_HISTORICAL"))
    leap_pol = cast(LeapMonthPolicy, args.get("leapMonthPolicy", "keep"))
    late_zi = cast(LateZiPolicy, args.get("lateZiPolicy", "next-day"))
    mig_raw = args.get("migrationDestination")
    mig = (
        _sanitize_location_query(mig_raw)
        if mig_raw is not None and mig_raw != ""
        else None
    )
    return normalize_birth_temporal(
        year=year,
        month=month,
        day=day,
        hour=hour,
        minute=minute,
        second=second,
        location=loc,
        iana_time_zone=iana_tz,
        calendar_mode=cal_mode,
        leap_month_policy=leap_pol,
        late_zi_policy=late_zi,
        migration_destination=mig,
    )


def _compile_chart_from_args(args: dict[str, Any]) -> Any:
    from sovana.kernel import ChartIR, compile_chart_ir

    if isinstance(args.get("chart"), ChartIR):
        return args["chart"]
    if isinstance(args.get("chart"), dict):
        return ChartIR.model_validate(args["chart"])

    temporal = _normalize_from_args(args)
    gender = "female" if args.get("gender") == "female" else "male"
    target_year = int(args["targetYear"]) if isinstance(args.get("targetYear"), int) else None
    liuyao_lines = (
        [int(x) for x in args["liuyaoLines"]]
        if isinstance(args.get("liuyaoLines"), list)
        else None
    )
    cast_mai_hoa = bool(args.get("castMaiHoa", False))

    kwargs: dict[str, Any] = {
        "temporal": temporal,
        "gender": gender,
    }
    if target_year is not None:
        kwargs["target_year"] = target_year
    if liuyao_lines is not None:
        kwargs["liuyao_lines"] = liuyao_lines
    if cast_mai_hoa:
        kwargs["cast_mai_hoa"] = True
    return compile_chart_ir(**kwargs)


def _handle_resolve_location(args: dict[str, Any]) -> dict[str, Any]:
    q = _sanitize_location_query(args.get("query"))
    loc = resolve_location(q)
    p34 = map_63_to_34(loc.province63_code) if loc.province63_code else None
    merged63 = map_34_to_63(loc.post2025_id) if loc.post2025_id else []
    return _to_plain_json(
        {
            "location": loc,
            "post2025Province": p34,
            "mergedLegacy63Provinces": merged63,
            "sha256": sha256_canonical(loc),
        }
    )


def _handle_normalize_birth(args: dict[str, Any]) -> dict[str, Any]:
    temporal = _normalize_from_args(args)
    return _to_plain_json(
        {
            "temporal": temporal,
            "sha256": sha256_canonical(temporal),
        }
    )


def _handle_cast_chart(args: dict[str, Any]) -> dict[str, Any]:
    chart = _compile_chart_from_args(args)
    return _to_plain_json(
        {
            "chart": chart,
            "sha256": sha256_canonical(chart),
        }
    )


def _handle_solve_dag(args: dict[str, Any]) -> dict[str, Any]:
    from sovana.solver import evaluate_rules_dag

    chart = _compile_chart_from_args(args)
    rules = args.get("rules") if isinstance(args.get("rules"), list) else None
    ctx = args.get("contextFilter") if isinstance(args.get("contextFilter"), dict) else None

    kwargs: dict[str, Any] = {}
    if rules is not None:
        kwargs["rules"] = rules
    if ctx is not None:
        kwargs["context_filter"] = ctx

    report = evaluate_rules_dag(chart, **kwargs)
    return _to_plain_json(
        {
            "report": report,
            "chartSha256": sha256_canonical(chart),
            "sha256": sha256_canonical(report),
        }
    )


def _handle_rectify_birth_hour(args: dict[str, Any]) -> dict[str, Any]:
    from sovana.kernel import compile_chart_ir
    from sovana.solver import (
        answer_question,
        compute_invariant_intersection,
        create_initial_rectification_state,
        evaluate_rules_dag,
        select_next_question,
    )

    bank = args.get("questionBank") if isinstance(args.get("questionBank"), list) else None

    if isinstance(args.get("state"), dict):
        # Allow passing serialized RectificationState dict or model
        from sovana.solver import RectificationState

        state: Any = RectificationState.model_validate(args["state"])
    else:
        init_kwargs: dict[str, Any] = {}
        if isinstance(args.get("candidateBranches"), list):
            init_kwargs["candidate_branches"] = [int(x) for x in args["candidateBranches"]]
        if isinstance(args.get("maxQuestions"), int):
            init_kwargs["max_questions"] = int(args["maxQuestions"])
        if isinstance(args.get("userAge"), int):
            init_kwargs["user_age"] = int(args["userAge"])
        state = create_initial_rectification_state(**init_kwargs)

    if isinstance(args.get("answers"), list):
        for item in args["answers"]:
            if isinstance(item, dict):
                q_id = str(item.get("questionId", ""))
                ans_val = str(item.get("answerValue") or item.get("optionId") or "")
                if bank is not None:
                    state = answer_question(state, q_id, ans_val, bank)
                else:
                    state = answer_question(state, q_id, ans_val)

    state_dict = _to_plain_json(state)
    next_q: Any = None
    if state_dict.get("status") == "ACTIVE":
        next_q = (
            select_next_question(state, bank)
            if bank is not None
            else select_next_question(state)
        )

    invariant_intersection: Any = None
    should_intersect = (
        bool(args.get("computeIntersection"))
        or state_dict.get("status") == "INVARIANT_INTERSECTION"
    ) and all(k in args for k in ("year", "month", "day", "location"))

    if should_intersect:
        surviving = [
            c for c in state_dict.get("candidates", []) if int(c["probMicro"]) >= 50_000
        ]
        chosen = surviving if surviving else state_dict.get("candidates", [])[:1]
        gender: Literal["male", "female"] = (
            "female" if args.get("gender") == "female" else "male"
        )
        loc = _sanitize_location_query(args["location"])
        weighted_reports: list[dict[str, Any]] = []
        ref_bazi: Any = None
        for cand in chosen:
            branch = int(cand["shichenBranch"])
            rep_hour = 0 if branch == 0 else branch * 2
            temp = normalize_birth_temporal(
                year=int(args["year"]),
                month=int(args["month"]),
                day=int(args["day"]),
                hour=rep_hour,
                minute=0,
                location=loc,
            )
            c_ir = compile_chart_ir(temporal=temp, gender=gender)
            if ref_bazi is None:
                ref_bazi = c_ir.bazi
            weighted_reports.append(
                {
                    "report": evaluate_rules_dag(c_ir),
                    "probMicro": int(cand["probMicro"]),
                    "shichenBranch": branch,
                }
            )
        if ref_bazi is not None and weighted_reports:
            invariant_intersection = compute_invariant_intersection(weighted_reports, ref_bazi)

    payload = _to_plain_json(
        {
            "state": state,
            "nextQuestion": next_q,
            "invariantIntersection": invariant_intersection,
        }
    )
    payload["sha256"] = sha256_canonical(payload)
    return cast(dict[str, Any], payload)


@dataclass(frozen=True)
class McpToolDefinition:
    name: str
    description: str
    input_schema: dict[str, Any]
    handler: Callable[[dict[str, Any]], dict[str, Any]]


_BIRTH_SCHEMA_PROPS: dict[str, Any] = {
    "year": {"type": "integer", "minimum": 1900, "maximum": 2100},
    "month": {"type": "integer", "minimum": 1, "maximum": 12},
    "day": {"type": "integer", "minimum": 1, "maximum": 31},
    "hour": {"type": "integer", "minimum": 0, "maximum": 23},
    "minute": {"type": "integer", "minimum": 0, "maximum": 59},
    "second": {"type": "integer", "minimum": 0, "maximum": 59},
    "location": {"oneOf": [{"type": "string"}, {"type": "object"}]},
    "ianaTimeZone": {"type": "string"},
    "calendarMode": {"type": "string", "enum": ["VN_UTC7", "CN_UTC8", "VN_HISTORICAL"]},
    "leapMonthPolicy": {"type": "string", "enum": ["keep", "split-15", "next-month", "prev-month"]},
    "lateZiPolicy": {"type": "string", "enum": ["next-day", "current-day"]},
    "migrationDestination": {"oneOf": [{"type": "string"}, {"type": "object"}]},
}

SOVANA_MCP_TOOLS: tuple[McpToolDefinition, ...] = (
    McpToolDefinition(
        name="sovana_resolve_location",
        description=(
            "Bidirectional Vietnam Bi-Temporal GIS resolver: maps 63 legacy provinces + ~705 "
            "districts <-> 34 post-2025 provinces, historical aliases (Sài Gòn, Hà Tây...), "
            "and islands (Hoàng Sa, Trường Sa, Phú Quốc, Côn Đảo)."
        ),
        input_schema={
            "type": "object",
            "properties": {
                "query": {"oneOf": [{"type": "string"}, {"type": "object"}]},
            },
            "required": ["query"],
        },
        handler=_handle_resolve_location,
    ),
    McpToolDefinition(
        name="sovana_normalize_birth",
        description=(
            "Normalizes civil birth wall-clock time via historical North/South Vietnam TZ regimes, "
            "Meeus Equation of Time + longitude True Solar Time, NASA JPL DE440s VN/CN Lunar, "
            "and Vincenty migration azimuth."
        ),
        input_schema={
            "type": "object",
            "properties": _BIRTH_SCHEMA_PROPS,
            "required": ["year", "month", "day", "hour", "minute", "location"],
        },
        handler=_handle_normalize_birth,
    ),
    McpToolDefinition(
        name="sovana_cast_chart",
        description=(
            "Compiles deterministic ChartIR across isolated axiomatic silos (nam-phai + toan-thu), "
            "quantitative 4-Pillar Bát Tự, optional 64-hexagram Lục Hào / Mai Hoa, "
            "empiricalForks, and canonical SHA-256."
        ),
        input_schema={
            "type": "object",
            "properties": {
                **_BIRTH_SCHEMA_PROPS,
                "gender": {"type": "string", "enum": ["male", "female"]},
                "targetYear": {"type": "integer"},
                "liuyaoLines": {
                    "type": "array",
                    "items": {"type": "integer", "enum": [6, 7, 8, 9]},
                    "minItems": 6,
                    "maxItems": 6,
                },
                "castMaiHoa": {"type": "boolean"},
            },
            "required": ["year", "month", "day", "hour", "minute", "location", "gender"],
        },
        handler=_handle_cast_chart,
    ),
    McpToolDefinition(
        name="sovana_solve_dag",
        description=(
            "Executes the Stratified Forward-Chaining Datalog/DAG Solver over ChartIR, returning "
            "Church-Rosser canonical ProvenanceAST nodes and ParaconsistentConflict records."
        ),
        input_schema={
            "type": "object",
            "properties": {
                **_BIRTH_SCHEMA_PROPS,
                "gender": {"type": "string", "enum": ["male", "female"]},
                "castMaiHoa": {"type": "boolean"},
                "chart": {"type": "object"},
                "rules": {"type": "array"},
                "contextFilter": {"type": "object"},
            },
        },
        handler=_handle_solve_dag,
    ),
    McpToolDefinition(
        name="sovana_rectify_birth_hour",
        description=(
            "Runs Maximum-Information-Gain (Shannon Entropy) Anti-Barnum Bayesian Birth-Hour "
            "Disambiguation with Bayesian Safety Brake (P >= 0.80 & ratio >= 3.0 -> LOCKED) "
            "and Invariant Intersection fallback."
        ),
        input_schema={
            "type": "object",
            "properties": {
                "state": {"type": "object"},
                "candidateBranches": {"type": "array", "items": {"type": "integer"}},
                "userAge": {"type": "integer"},
                "maxQuestions": {"type": "integer"},
                "answers": {"type": "array"},
                "questionBank": {"type": "array"},
                "year": {"type": "integer"},
                "month": {"type": "integer"},
                "day": {"type": "integer"},
                "location": {"oneOf": [{"type": "string"}, {"type": "object"}]},
                "gender": {"type": "string", "enum": ["male", "female"]},
                "computeIntersection": {"type": "boolean"},
            },
        },
        handler=_handle_rectify_birth_hour,
    ),
)


class McpProtocolDispatcher:
    """Zero-dependency JSON-RPC 2.0 MCP request router."""

    def __init__(self, tools: tuple[McpToolDefinition, ...] = SOVANA_MCP_TOOLS) -> None:
        self._tool_list = tools
        self._tools_by_name = {t.name: t for t in tools}

    def handle_raw_frame(self, raw_text: str) -> Any:
        try:
            parsed = json.loads(raw_text)
        except Exception as exc:
            return {
                "jsonrpc": "2.0",
                "id": None,
                "error": {"code": -32700, "message": f"Parse error: {exc}"},
            }

        if isinstance(parsed, list):
            if not parsed:
                return {
                    "jsonrpc": "2.0",
                    "id": None,
                    "error": {"code": -32600, "message": "Invalid Request: empty batch"},
                }
            responses = [
                r for item in parsed if (r := self.handle_single_object(item)) is not None
            ]
            return responses if responses else None

        return self.handle_single_object(parsed)

    def handle_single_object(self, msg: Any) -> dict[str, Any] | None:
        if not isinstance(msg, dict):
            return {
                "jsonrpc": "2.0",
                "id": None,
                "error": {"code": -32600, "message": "Invalid Request: expected JSON object"},
            }

        has_id = "id" in msg
        req_id = msg.get("id")

        if msg.get("jsonrpc") != "2.0" or not isinstance(msg.get("method"), str):
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "error": {
                    "code": -32600,
                    "message": 'Invalid Request: jsonrpc must be "2.0" and method must be string',
                },
            }

        method = str(msg["method"])
        raw_params = msg.get("params")
        params = raw_params if isinstance(raw_params, dict) else {}

        # Notifications (without `id`) produce no JSON-RPC response frame
        if not has_id:
            return None

        if method == "initialize":
            req_ver = params.get("protocolVersion")
            negotiated = (
                req_ver
                if isinstance(req_ver, str) and req_ver in SUPPORTED_PROTOCOL_VERSIONS
                else DEFAULT_PROTOCOL_VERSION
            )
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": negotiated,
                    "capabilities": {"tools": {"listChanged": False}},
                    "serverInfo": {"name": "sovana-mcp", "version": "0.1.0"},
                },
            }

        if method == "notifications/initialized" or method.startswith("notifications/"):
            return {"jsonrpc": "2.0", "id": req_id, "result": {}}

        if method == "ping":
            return {"jsonrpc": "2.0", "id": req_id, "result": {}}

        if method == "tools/list":
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "tools": [
                        {
                            "name": t.name,
                            "description": t.description,
                            "inputSchema": t.input_schema,
                        }
                        for t in self._tool_list
                    ]
                },
            }

        if method == "tools/call":
            tool_name = params.get("name")
            if not isinstance(tool_name, str) or not tool_name:
                return {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {
                        "code": -32602,
                        "message": 'Invalid params: "name" must be a non-empty string',
                    },
                }

            tool = self._tools_by_name.get(tool_name)
            if tool is None:
                return {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": {"code": -32602, "message": f"Unknown tool: {tool_name}"},
                }

            raw_args = params.get("arguments")
            tool_args = raw_args if isinstance(raw_args, dict) else {}
            try:
                out = tool.handler(tool_args)
                return {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [
                            {
                                "type": "text",
                                "text": json.dumps(out, ensure_ascii=False, indent=2),
                            }
                        ],
                        "structuredContent": out,
                        "isError": False,
                    },
                }
            except Exception as exc:
                return {
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [
                            {
                                "type": "text",
                                "text": json.dumps({"error": str(exc)}, ensure_ascii=False),
                            }
                        ],
                        "isError": True,
                    },
                }

        return {
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {"code": -32601, "message": f"Method not found: {method}"},
        }


def create_sovana_mcp_dispatcher() -> McpProtocolDispatcher:
    return McpProtocolDispatcher(SOVANA_MCP_TOOLS)


def start_stdio_mcp_server(
    stdin_buf: BinaryIO | None = None,
    stdout_buf: BinaryIO | None = None,
) -> None:
    dispatcher = create_sovana_mcp_dispatcher()
    in_stream = stdin_buf if stdin_buf is not None else sys.stdin.buffer
    out_stream = stdout_buf if stdout_buf is not None else sys.stdout.buffer
    serve_stdio_binary(in_stream, out_stream, dispatcher.handle_raw_frame)


def main() -> None:
    start_stdio_mcp_server()


if __name__ == "__main__":
    main()
