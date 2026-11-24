"""Unit and stdio framing tests for sovana.mcp."""

from __future__ import annotations

import io
import json

from sovana.mcp import (
    StdioFrameCodec,
    create_sovana_mcp_dispatcher,
    start_stdio_mcp_server,
)


def test_initialize_notifications_ping_and_tools_list() -> None:
    dispatcher = create_sovana_mcp_dispatcher()

    init_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "pytest-client", "version": "1.0.0"},
            },
        }
    )
    assert init_res is not None
    assert init_res["id"] == 1
    assert init_res["result"]["protocolVersion"] == "2024-11-05"
    assert init_res["result"]["serverInfo"]["name"] == "sovana-mcp"

    # Notification without id returns None
    notif_res = dispatcher.handle_single_object(
        {"jsonrpc": "2.0", "method": "notifications/initialized"}
    )
    assert notif_res is None

    ping_res = dispatcher.handle_single_object({"jsonrpc": "2.0", "id": 2, "method": "ping"})
    assert ping_res == {"jsonrpc": "2.0", "id": 2, "result": {}}

    list_res = dispatcher.handle_single_object(
        {"jsonrpc": "2.0", "id": 3, "method": "tools/list"}
    )
    assert list_res is not None
    tool_names = [t["name"] for t in list_res["result"]["tools"]]
    assert tool_names == [
        "sovana_resolve_location",
        "sovana_normalize_birth",
        "sovana_cast_chart",
        "sovana_solve_dag",
        "sovana_rectify_birth_hour",
    ]


def test_all_five_tools_call_handlers() -> None:
    dispatcher = create_sovana_mcp_dispatcher()

    # 1. sovana_resolve_location
    loc_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "loc-1",
            "method": "tools/call",
            "params": {"name": "sovana_resolve_location", "arguments": {"query": "Sài Gòn"}},
        }
    )
    assert loc_res is not None
    assert loc_res["result"]["isError"] is False
    assert len(loc_res["result"]["structuredContent"]["sha256"]) == 64

    # 2. sovana_normalize_birth (Saigon 1968 01:15 UTC+8 -> 00:25 Giờ Tý)
    norm_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "norm-1",
            "method": "tools/call",
            "params": {
                "name": "sovana_normalize_birth",
                "arguments": {
                    "year": 1968,
                    "month": 5,
                    "day": 15,
                    "hour": 1,
                    "minute": 15,
                    "location": "Sài Gòn",
                    "migrationDestination": "Hà Nội",
                },
            },
        }
    )
    assert norm_res is not None
    assert norm_res["result"]["isError"] is False
    tst = norm_res["result"]["structuredContent"]["temporal"]["trueSolarTime"]
    assert tst["shichenBranch"] == 0
    assert tst["hour"] == 0
    assert tst["minute"] == 25

    # 3. sovana_cast_chart (1980 Can Canh Fork + Mai Hoa)
    cast_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "cast-1",
            "method": "tools/call",
            "params": {
                "name": "sovana_cast_chart",
                "arguments": {
                    "year": 1980,
                    "month": 8,
                    "day": 15,
                    "hour": 9,
                    "minute": 30,
                    "location": "Đà Nẵng",
                    "migrationDestination": "TP.HCM",
                    "gender": "male",
                    "castMaiHoa": True,
                },
            },
        }
    )
    assert cast_res is not None
    assert cast_res["result"]["isError"] is False
    chart = cast_res["result"]["structuredContent"]["chart"]
    assert chart["empiricalForks"]["hasSihuaFork"] is True
    assert len(cast_res["result"]["structuredContent"]["sha256"]) == 64

    # 4. sovana_solve_dag
    dag_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "dag-1",
            "method": "tools/call",
            "params": {
                "name": "sovana_solve_dag",
                "arguments": {
                    "year": 1980,
                    "month": 8,
                    "day": 15,
                    "hour": 9,
                    "minute": 30,
                    "location": "Đà Nẵng",
                    "gender": "male",
                },
            },
        }
    )
    assert dag_res is not None
    assert dag_res["result"]["isError"] is False
    assert isinstance(dag_res["result"]["structuredContent"]["report"]["nodes"], list)
    assert len(dag_res["result"]["structuredContent"]["sha256"]) == 64

    # 5. sovana_rectify_birth_hour (initial + multi-step answer + invariant intersection)
    rect_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "rect-1",
            "method": "tools/call",
            "params": {
                "name": "sovana_rectify_birth_hour",
                "arguments": {"candidateBranches": [0, 1, 2]},
            },
        }
    )
    assert rect_res is not None
    assert rect_res["result"]["isError"] is False
    sc = rect_res["result"]["structuredContent"]
    assert sc["state"]["status"] == "ACTIVE"
    assert sc["nextQuestion"] is not None
    q_id = sc["nextQuestion"]["questionId"]
    first_opt = sc["nextQuestion"]["question"]["options"][0]["id"]

    rect_step2 = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "rect-2",
            "method": "tools/call",
            "params": {
                "name": "sovana_rectify_birth_hour",
                "arguments": {
                    "state": sc["state"],
                    "answers": [{"questionId": q_id, "answerValue": first_opt}],
                    "year": 1980,
                    "month": 8,
                    "day": 15,
                    "location": "Đà Nẵng",
                    "gender": "male",
                    "computeIntersection": True,
                },
            },
        }
    )
    assert rect_step2 is not None
    assert rect_step2["result"]["isError"] is False
    sc2 = rect_step2["result"]["structuredContent"]
    assert sc2["invariantIntersection"] is not None
    assert sc2["invariantIntersection"]["mode"] == "INVARIANT_INTERSECTION"

    # Error handling: unknown tool -> -32602, parse error -> -32700, domain error -> isError: True
    unk_res = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "err-1",
            "method": "tools/call",
            "params": {"name": "non_existent_tool", "arguments": {}},
        }
    )
    assert unk_res is not None
    assert unk_res["error"]["code"] == -32602

    parse_err = dispatcher.handle_raw_frame("{not-valid-json")
    assert parse_err["error"]["code"] == -32700

    bad_loc = dispatcher.handle_single_object(
        {
            "jsonrpc": "2.0",
            "id": "err-2",
            "method": "tools/call",
            "params": {
                "name": "sovana_resolve_location",
                "arguments": {"query": "Atlantis Nonexistent XYZ"},
            },
        }
    )
    assert bad_loc is not None
    assert bad_loc["result"]["isError"] is True


def test_stdio_dual_framing_ndjson_and_content_length_utf8() -> None:
    cl_msg = {
        "jsonrpc": "2.0",
        "id": "cl-vn",
        "method": "tools/call",
        "params": {"name": "sovana_resolve_location", "arguments": {"query": "Hoàng Sa"}},
    }
    nd_msg = {"jsonrpc": "2.0", "id": "nd-ping", "method": "ping"}

    in_buf = io.BytesIO(
        StdioFrameCodec.encode(cl_msg, "content-length")
        + StdioFrameCodec.encode(nd_msg, "ndjson")
    )
    out_buf = io.BytesIO()

    start_stdio_mcp_server(in_buf, out_buf)

    rx_codec = StdioFrameCodec()
    decoded = rx_codec.push(out_buf.getvalue())
    assert len(decoded) == 2
    assert decoded[0].framing == "content-length"
    assert json.loads(decoded[0].raw_text)["id"] == "cl-vn"
    assert decoded[1].framing == "ndjson"
    assert json.loads(decoded[1].raw_text)["id"] == "nd-ping"
