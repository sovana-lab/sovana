"""Optional native Rust (`_sovana_py`) bridge detector.

Hosts without a prebuilt PyO3 wheel seamlessly fall back to the pure-Python
SOVANA implementation.
"""

from __future__ import annotations

import importlib
from types import ModuleType

_NATIVE_MODULE_NAME = "_sovana_py"


def load_rust_backend() -> ModuleType | None:
    """Return the compiled `_sovana_py` extension module if installed, else None."""
    try:
        return importlib.import_module(_NATIVE_MODULE_NAME)
    except ImportError:
        return None


def is_rust_backend_available() -> bool:
    """Return True when the native PyO3 `_sovana_py` extension is importable."""
    return load_rust_backend() is not None


__all__ = ["is_rust_backend_available", "load_rust_backend"]
