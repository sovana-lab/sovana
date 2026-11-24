"""Zero-dependency JSON-RPC 2.0 Model Context Protocol (MCP) server for SOVANA."""

from __future__ import annotations

from sovana.mcp.server import (
    SOVANA_MCP_TOOLS,
    McpProtocolDispatcher,
    create_sovana_mcp_dispatcher,
    main,
    start_stdio_mcp_server,
)
from sovana.mcp.transport import ParsedFrame, StdioFrameCodec, serve_stdio_binary

__all__ = [
    "SOVANA_MCP_TOOLS",
    "McpProtocolDispatcher",
    "ParsedFrame",
    "StdioFrameCodec",
    "create_sovana_mcp_dispatcher",
    "main",
    "serve_stdio_binary",
    "start_stdio_mcp_server",
]
