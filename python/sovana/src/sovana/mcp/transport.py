"""Dual-mode MCP stdio stream codec (Newline-delimited JSON-RPC + Content-Length auto-detection)."""

from __future__ import annotations

import json
import re
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any, BinaryIO, Literal

FramingMode = Literal["ndjson", "content-length"]

_CONTENT_LENGTH_PREFIX_RE = re.compile(rb"^content-length\s*:", re.IGNORECASE)
_CONTENT_LENGTH_VALUE_RE = re.compile(rb"content-length\s*:\s*(\d+)", re.IGNORECASE)


@dataclass(frozen=True)
class ParsedFrame:
    raw_text: str
    framing: FramingMode


class StdioFrameCodec:
    """Decodes MCP 2024-11-05 NDJSON frames and LSP Content-Length frames on raw bytes."""

    def __init__(self) -> None:
        self._buf = bytearray()

    def push(self, chunk: bytes | str) -> list[ParsedFrame]:
        raw = chunk.encode("utf-8") if isinstance(chunk, str) else chunk
        if not raw:
            return []
        self._buf.extend(raw)
        return self._drain(is_eof=False)

    def flush(self) -> list[ParsedFrame]:
        return self._drain(is_eof=True)

    def _drain(self, *, is_eof: bool) -> list[ParsedFrame]:
        frames: list[ParsedFrame] = []

        while self._buf:
            # Strip leading CR/LF/space/tab between frames
            lead = 0
            n = len(self._buf)
            while lead < n and self._buf[lead] in (0x0D, 0x0A, 0x20, 0x09):
                lead += 1
            if lead > 0:
                del self._buf[:lead]
            if not self._buf:
                break

            head_preview = bytes(self._buf[:32])
            if _CONTENT_LENGTH_PREFIX_RE.match(head_preview):
                crlf_idx = self._buf.find(b"\r\n\r\n")
                lf_idx = self._buf.find(b"\n\n")
                header_end = -1
                sep_len = 0
                if crlf_idx != -1 and (lf_idx == -1 or crlf_idx < lf_idx):
                    header_end = crlf_idx
                    sep_len = 4
                elif lf_idx != -1:
                    header_end = lf_idx
                    sep_len = 2

                if header_end == -1:
                    break

                header_bytes = bytes(self._buf[:header_end])
                m = _CONTENT_LENGTH_VALUE_RE.search(header_bytes)
                if m is None:
                    del self._buf[: header_end + sep_len]
                    frames.append(
                        ParsedFrame(
                            raw_text=header_bytes.decode("ascii", errors="replace"),
                            framing="content-length",
                        )
                    )
                    continue

                byte_len = int(m.group(1))
                body_start = header_end + sep_len
                if len(self._buf) < body_start + byte_len:
                    break

                body = bytes(self._buf[body_start : body_start + byte_len])
                del self._buf[: body_start + byte_len]
                frames.append(
                    ParsedFrame(raw_text=body.decode("utf-8"), framing="content-length")
                )
                continue

            nl_idx = self._buf.find(b"\n")
            if nl_idx == -1:
                if is_eof:
                    tail = bytes(self._buf).decode("utf-8").strip()
                    self._buf.clear()
                    if tail:
                        frames.append(ParsedFrame(raw_text=tail, framing="ndjson"))
                break

            line_bytes = bytes(self._buf[:nl_idx])
            del self._buf[: nl_idx + 1]
            line = line_bytes.decode("utf-8").strip()
            if line:
                frames.append(ParsedFrame(raw_text=line, framing="ndjson"))

        return frames

    @staticmethod
    def encode(payload: Any, framing: FramingMode) -> bytes:
        text = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))
        body = text.encode("utf-8")
        if framing == "content-length":
            header = f"Content-Length: {len(body)}\r\n\r\n".encode("ascii")
            return header + body
        return body + b"\n"


def serve_stdio_binary(
    stdin_buf: BinaryIO,
    stdout_buf: BinaryIO,
    handler: Callable[[str], dict[str, Any] | None],
) -> None:
    """Read framed JSON-RPC messages from `stdin_buf` until EOF and write responses."""
    codec = StdioFrameCodec()
    while True:
        # Read available chunk without blocking on Content-Length bodies lacking trailing \n
        chunk = stdin_buf.read1(65536) if hasattr(stdin_buf, "read1") else stdin_buf.read(4096)
        if not chunk:
            for frame in codec.flush():
                resp = handler(frame.raw_text)
                if resp is not None:
                    stdout_buf.write(StdioFrameCodec.encode(resp, frame.framing))
                    stdout_buf.flush()
            break
        for frame in codec.push(chunk):
            resp = handler(frame.raw_text)
            if resp is not None:
                stdout_buf.write(StdioFrameCodec.encode(resp, frame.framing))
                stdout_buf.flush()
