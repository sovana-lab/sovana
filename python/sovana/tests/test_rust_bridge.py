"""Tests for the optional PyO3 Rust bridge detector."""

from __future__ import annotations

from sovana import is_rust_backend_available, load_rust_backend


def test_rust_bridge_detector_returns_bool() -> None:
    available = is_rust_backend_available()
    assert isinstance(available, bool)
    module = load_rust_backend()
    if available:
        assert module is not None
    else:
        assert module is None
