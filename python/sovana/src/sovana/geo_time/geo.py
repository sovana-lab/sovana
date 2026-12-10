"""Thin PyO3 wrapper for bi-temporal Vietnam GIS (63 <-> 34 provinces)."""

from __future__ import annotations

import json
import re
import unicodedata
from typing import Any

from sovana.geo_time.models import ResolvedLocation
from sovana.rust_bridge import get_rust_engine, to_rust_json

_ADMIN_PREFIX_RE = re.compile(
    r"^(thanh pho|tp\.?|tinh|quan|q\.?|huyen|h\.?|thi xa|tx\.?|phuong|xa|dac khu)\s+"
)


def strip_accents(text: str) -> str:
    nfd = unicodedata.normalize("NFD", text)
    cleaned = "".join(ch for ch in nfd if unicodedata.category(ch) != "Mn")
    return cleaned.replace("đ", "d").replace("Đ", "D")


def normalize_search_key(text: str, strip_admin_prefix: bool = True) -> str:
    s = strip_accents(text).lower()
    s = re.sub(r"[\.,\-_/()]+", " ", s)
    s = re.sub(r"\s+", " ", s).strip()
    if strip_admin_prefix:
        s = _ADMIN_PREFIX_RE.sub("", s).strip()
    return s


def list_provinces_34() -> list[dict[str, Any]]:
    return list(json.loads(get_rust_engine().list_provinces_34()))


def list_provinces_63() -> list[dict[str, Any]]:
    return list(json.loads(get_rust_engine().list_provinces_63()))


def map_63_to_34(code_or_name: str) -> dict[str, Any]:
    return dict(json.loads(get_rust_engine().map_63_to_34(code_or_name)))


def map_34_to_63(id_or_name: str) -> list[dict[str, Any]]:
    return list(json.loads(get_rust_engine().map_34_to_63(id_or_name)))


def resolve_location(query: str | dict[str, Any]) -> ResolvedLocation:
    return ResolvedLocation.model_validate_json(
        get_rust_engine().resolve_location(to_rust_json(query))
    )
