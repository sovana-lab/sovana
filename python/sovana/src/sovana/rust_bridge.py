"""Native Rust (`_sovana_py`) PyO3 bridge and singleton engine loader."""

from __future__ import annotations

import importlib
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import sys
from functools import lru_cache
from types import ModuleType
from typing import Any

from pydantic import BaseModel

_NATIVE_MODULE_NAME = "_sovana_py"
_PKG_DIR = pathlib.Path(__file__).resolve().parent

_REQUIRED_SPECS: tuple[tuple[str, str], ...] = (
    ("ephemeris", "ephemeris_1900_2100.bin"),
    ("geo", "vn_bi_temporal_geo.json"),
    ("geo", "vn_tz_regimes.json"),
    ("axioms", "electional.json"),
    ("axioms", "nam-phai.json"),
    ("axioms", "toan-thu.json"),
    ("axioms", "bac-phai-phi-tinh.json"),
    ("axioms", "bazi.json"),
    ("axioms", "liuyao.json"),
    ("axioms", "ziwei-patterns.json"),
    ("sample_rules", "public_rules_50.json"),
    ("sample_rules", "terminology_vi.json"),
    ("sample_rules", "rectification_questions.json"),
)


def _discover_local_extension() -> pathlib.Path | None:
    env_path = os.environ.get("SOVANA_PY_LIB", "").strip()
    if env_path:
        p = pathlib.Path(env_path)
        if p.is_file():
            return p

    names = ("lib_sovana_py.so", "lib_sovana_py.dylib", "_sovana_py.pyd", "_sovana_py.dll")
    for parent in _PKG_DIR.parents:
        for profile in ("release", "debug"):
            target_dir = parent / "rust" / "target" / profile
            for name in names:
                cand = target_dir / name
                if cand.is_file():
                    return cand
    return None


@lru_cache(maxsize=1)
def load_rust_backend() -> ModuleType | None:
    """Return the compiled `_sovana_py` PyO3 module if installed or built locally."""
    try:
        return importlib.import_module(_NATIVE_MODULE_NAME)
    except ImportError:
        pass

    lib_path = _discover_local_extension()
    if lib_path is None:
        return None
    loader = importlib.machinery.ExtensionFileLoader(_NATIVE_MODULE_NAME, str(lib_path))
    spec = importlib.util.spec_from_loader(_NATIVE_MODULE_NAME, loader)
    if spec is None:
        return None
    mod = importlib.util.module_from_spec(spec)
    sys.modules[_NATIVE_MODULE_NAME] = mod
    loader.exec_module(mod)
    return mod


def require_rust_backend() -> ModuleType:
    """Return the compiled `_sovana_py` module or raise a clear RuntimeError."""
    mod = load_rust_backend()
    if mod is None:
        raise RuntimeError(
            "SOVANA native Rust backend `_sovana_py` is not available. "
            "Build it with `cargo build --manifest-path rust/Cargo.toml --release "
            "-p sovana-py --features extension-module` or install a prebuilt wheel."
        )
    return mod


def is_rust_backend_available() -> bool:
    """Return True when the native PyO3 `_sovana_py` extension is importable."""
    return load_rust_backend() is not None


def _resolve_spec_bytes(subdir: str, filename: str) -> bytes:
    env_dir = os.environ.get("SOVANA_SPEC_DIR", "").strip()
    if env_dir:
        cand = pathlib.Path(env_dir) / subdir / filename
        if cand.is_file():
            return cand.read_bytes()

    for subpkg in ("geo_time", "kernel", "solver"):
        local = _PKG_DIR / subpkg / "data" / filename
        if local.is_file():
            return local.read_bytes()
        nested = _PKG_DIR / subpkg / "data" / "specs" / subdir / filename
        if nested.is_file():
            return nested.read_bytes()

    for parent in _PKG_DIR.parents:
        cand = parent / "specs" / subdir / filename
        if cand.is_file():
            return cand.read_bytes()

    raise FileNotFoundError(f"SOVANA spec file '{subdir}/{filename}' not found")


@lru_cache(maxsize=1)
def get_rust_engine() -> Any:
    """Return a cached `_sovana_py.SovanaPyEngine` loaded with all SOVANA specs."""
    mod = require_rust_backend()
    buffers = [_resolve_spec_bytes(sub, fname) for sub, fname in _REQUIRED_SPECS]
    engine = mod.SovanaPyEngine(*buffers)
    try:
        svneph02 = _resolve_spec_bytes("ephemeris", "svneph02_1900_2100.bin")
        engine.load_western_ephemeris(svneph02)
    except FileNotFoundError:
        pass
    return engine


def to_plain(value: Any) -> Any:
    """Recursively convert Pydantic models and tuples into JSON-serializable camelCase values."""
    if isinstance(value, BaseModel):
        to_canon = getattr(value, "to_canonical_dict", None)
        if callable(to_canon):
            return to_canon()
        return value.model_dump(by_alias=True)
    if isinstance(value, dict):
        return {k: to_plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [to_plain(v) for v in value]
    return value


def to_rust_json(value: Any) -> str:
    """Serialize Python objects/Pydantic models to JSON for `_sovana_py`."""
    return json.dumps(to_plain(value), ensure_ascii=False, allow_nan=False)


__all__ = [
    "get_rust_engine",
    "is_rust_backend_available",
    "load_rust_backend",
    "require_rust_backend",
    "to_plain",
    "to_rust_json",
]
