"""Bi-temporal Vietnam GIS resolver (63 legacy <-> 34 post-2025 provinces, districts, islands)."""

from __future__ import annotations

import re
import unicodedata
from typing import Any

from sovana.geo_time.data import load_geo_dataset
from sovana.geo_time.ephemeris import js_round
from sovana.geo_time.models import ResolvedLocation


def strip_accents(text: str) -> str:
    s = text.replace("đ", "d").replace("Đ", "D")
    s = unicodedata.normalize("NFD", s)
    s = "".join(ch for ch in s if unicodedata.category(ch) != "Mn")
    return unicodedata.normalize("NFC", s)


def normalize_search_key(text: str, strip_admin_prefix: bool = True) -> str:
    s = strip_accents(text).lower().strip()
    s = re.sub(r"[-_/,.()]+", " ", s)
    s = re.sub(r"\s+", " ", s).strip()
    if strip_admin_prefix:
        for pfx in ("thanh pho ", "thi xa ", "tinh ", "quan ", "huyen ", "tp ", "tx "):
            if s.startswith(pfx):
                s = s[len(pfx):].strip()
                break
    s = re.sub(r"\bqui\b", "quy", s)
    s = re.sub(r"\s+", " ", s).strip()
    return s


def _make_coords(lat: float, lon: float) -> tuple[int, int, float, float]:
    lat_micro = js_round(lat * 1_000_000)
    lon_micro = js_round(lon * 1_000_000)
    return lat_micro, lon_micro, lat_micro / 1_000_000, lon_micro / 1_000_000


def list_provinces_34() -> list[dict[str, Any]]:
    return list(load_geo_dataset()["provincesPost2025"])


def list_provinces_63() -> list[dict[str, Any]]:
    return list(load_geo_dataset()["provincesLegacy63"])


def map_63_to_34(code_or_name: str) -> dict[str, Any]:
    geo = load_geo_dataset()
    key = normalize_search_key(code_or_name)
    raw = code_or_name.strip()
    p63 = next(
        (
            p
            for p in geo["provincesLegacy63"]
            if p["code"] == raw
            or normalize_search_key(p["shortName"]) == key
            or normalize_search_key(p["name"]) == key
        ),
        None,
    )
    if p63 is None:
        raise KeyError(f"Legacy 63 province not found: {code_or_name}")
    p34 = next((p for p in geo["provincesPost2025"] if p["id"] == p63["post2025Id"]), None)
    if p34 is None:
        raise KeyError(f"Post-2025 province missing for code {p63['code']}")
    return p34


def map_34_to_63(id_or_name: str) -> list[dict[str, Any]]:
    geo = load_geo_dataset()
    key = normalize_search_key(id_or_name)
    raw = id_or_name.strip()
    p34 = next(
        (
            p
            for p in geo["provincesPost2025"]
            if p["id"] == raw
            or normalize_search_key(p["shortName"]) == key
            or normalize_search_key(p["name"]) == key
        ),
        None,
    )
    if p34 is None:
        raise KeyError(f"Post-2025 province not found: {id_or_name}")
    codes = set(p34["mergedFrom63Codes"])
    return [p for p in geo["provincesLegacy63"] if p["code"] in codes]


def resolve_location(query: str | dict[str, Any]) -> ResolvedLocation:
    geo = load_geo_dataset()
    p34_by_id = {p["id"]: p for p in geo["provincesPost2025"]}
    p63_by_code = {p["code"]: p for p in geo["provincesLegacy63"]}

    if isinstance(query, dict):
        if query.get("code") or query.get("name"):
            return resolve_location(str(query.get("code") or query.get("name")))
        if query.get("lat") is not None and query.get("lon") is not None:
            lat_m, lon_m, lat_v, lon_v = _make_coords(float(query["lat"]), float(query["lon"]))
            in_vn = 8.0 <= lat_v <= 23.5 and 102.0 <= lon_v <= 117.5
            return ResolvedLocation(
                matched_by="coordinates",
                query=f"{lat_v},{lon_v}",
                canonical_name=f"{lat_v}, {lon_v}",
                lat_micro_deg=lat_m,
                lon_micro_deg=lon_m,
                lat=lat_v,
                lon=lon_v,
                tz_zone=("VN_NORTH_DRV" if lat_v >= 17.006 else "VN_SOUTH_RVN") if in_vn else None,
            )
        raise ValueError("Location query dict must provide code, name, or lat/lon")

    raw_query = query.strip()
    parts = [s.strip() for s in raw_query.split(",") if s.strip()]
    primary_raw = parts[0] if parts else raw_query
    prov_filter_key = normalize_search_key(parts[-1]) if len(parts) > 1 else None
    key = normalize_search_key(primary_raw)
    full_key = normalize_search_key(raw_query, strip_admin_prefix=False)

    # 1. Special zones & islands
    for sz in geo["specialZones"]:
        if (
            sz["id"] == raw_query.lower()
            or normalize_search_key(sz["shortName"]) == key
            or normalize_search_key(sz["name"]) == key
            or normalize_search_key(sz["name"], False) == full_key
        ):
            p63 = p63_by_code.get(sz["legacy63Code"])
            p34 = p34_by_id.get(sz["post2025Id"])
            lat_m, lon_m, lat_v, lon_v = _make_coords(sz["lat"], sz["lon"])
            return ResolvedLocation(
                matched_by="special_zone",
                query=raw_query,
                canonical_name=sz["name"],
                province63_code=p63["code"] if p63 else sz["legacy63Code"],
                province63_name=p63["shortName"] if p63 else None,
                post2025_id=p34["id"] if p34 else sz["post2025Id"],
                post2025_name=p34["shortName"] if p34 else None,
                district_code=None,
                district_name=sz["shortName"],
                lat_micro_deg=lat_m,
                lon_micro_deg=lon_m,
                lat=lat_v,
                lon=lon_v,
                tz_zone=sz["tzZone"],
                koppen_zone=sz["koppenZone"],
                wide_longitude_warning=False,
                lon_span_deg=0.0,
            )

    # 2 & 3. Legacy 63 & Post-2025 34 provinces (when single token)
    if len(parts) == 1:
        for p63 in geo["provincesLegacy63"]:
            if (
                p63["code"] == raw_query
                or normalize_search_key(p63["shortName"]) == key
                or normalize_search_key(p63["name"]) == key
            ):
                p34 = p34_by_id.get(p63["post2025Id"])
                lat_m, lon_m, lat_v, lon_v = _make_coords(p63["lat"], p63["lon"])
                return ResolvedLocation(
                    matched_by="legacy63",
                    query=raw_query,
                    canonical_name=p63["name"],
                    province63_code=p63["code"],
                    province63_name=p63["shortName"],
                    post2025_id=p63["post2025Id"],
                    post2025_name=p63["post2025Name"],
                    lat_micro_deg=lat_m,
                    lon_micro_deg=lon_m,
                    lat=lat_v,
                    lon=lon_v,
                    tz_zone=p63["tzZone"],
                    koppen_zone=p63["koppenZone"],
                    wide_longitude_warning=(
                        p34["wideLongitudeWarning"] if p34 else False
                    ),
                    lon_span_deg=(
                        p34["lonSpanDeg"]
                        if p34
                        else round(p63["maxLon"] - p63["minLon"], 4)
                    ),
                )

        for p34 in geo["provincesPost2025"]:
            if (
                p34["id"] == raw_query.lower()
                or normalize_search_key(p34["shortName"]) == key
                or normalize_search_key(p34["name"]) == key
            ):
                lead_code = p34["mergedFrom63Codes"][0]
                lat_m, lon_m, lat_v, lon_v = _make_coords(p34["lat"], p34["lon"])
                return ResolvedLocation(
                    matched_by="post2025",
                    query=raw_query,
                    canonical_name=p34["name"],
                    province63_code=lead_code,
                    province63_name=p63_by_code[lead_code]["shortName"],
                    post2025_id=p34["id"],
                    post2025_name=p34["shortName"],
                    lat_micro_deg=lat_m,
                    lon_micro_deg=lon_m,
                    lat=lat_v,
                    lon=lon_v,
                    tz_zone=p34["tzZone"],
                    koppen_zone=p34["koppenZone"],
                    wide_longitude_warning=p34["wideLongitudeWarning"],
                    lon_span_deg=p34["lonSpanDeg"],
                )

    # 4. Legacy districts (~696)
    raw_primary_full = normalize_search_key(primary_raw, strip_admin_prefix=False)
    matched_districts = [
        d
        for d in geo["districtsLegacy"]
        if d["code"] == raw_query
        or normalize_search_key(d["name"], False) == raw_primary_full
        or normalize_search_key(d["name"], True) == key
    ]
    if matched_districts:
        chosen = matched_districts[0]
        if prov_filter_key:
            filtered = next(
                (
                    d
                    for d in matched_districts
                    if normalize_search_key(d["province63Name"]) == prov_filter_key
                    or normalize_search_key(d["post2025Name"]) == prov_filter_key
                    or d["post2025Id"] == prov_filter_key
                ),
                None,
            )
            if filtered is not None:
                chosen = filtered
        elif len(matched_districts) > 1:
            exact_full = next(
                (
                    d
                    for d in matched_districts
                    if normalize_search_key(d["name"], False) == raw_primary_full
                ),
                None,
            )
            if exact_full is not None:
                chosen = exact_full
        lat_m, lon_m, lat_v, lon_v = _make_coords(chosen["lat"], chosen["lon"])
        return ResolvedLocation(
            matched_by="district",
            query=raw_query,
            canonical_name=f"{chosen['name']}, {chosen['province63Name']}",
            province63_code=chosen["province63Code"],
            province63_name=chosen["province63Name"],
            post2025_id=chosen["post2025Id"],
            post2025_name=chosen["post2025Name"],
            district_code=chosen["code"],
            district_name=chosen["name"],
            lat_micro_deg=lat_m,
            lon_micro_deg=lon_m,
            lat=lat_v,
            lon=lon_v,
            tz_zone=chosen["tzZone"],
            koppen_zone=chosen["koppenZone"],
            wide_longitude_warning=False,
            lon_span_deg=0.0,
        )

    # 5. Historical aliases
    for alias in geo["historicalAliases"]:
        names = [alias["name"], *alias["aliases"]]
        if any(
            normalize_search_key(n) == key or normalize_search_key(n, False) == full_key
            for n in names
        ):
            lead_code = alias["legacy63Codes"][0]
            p63 = p63_by_code[lead_code]
            p34 = p34_by_id[p63["post2025Id"]]
            lat_m, lon_m, lat_v, lon_v = _make_coords(alias["lat"], alias["lon"])
            return ResolvedLocation(
                matched_by="historical_alias",
                query=raw_query,
                canonical_name=alias["name"],
                province63_code=p63["code"],
                province63_name=p63["shortName"],
                post2025_id=p34["id"],
                post2025_name=p34["shortName"],
                lat_micro_deg=lat_m,
                lon_micro_deg=lon_m,
                lat=lat_v,
                lon=lon_v,
                tz_zone="VN_NORTH_DRV" if lat_v >= 17.006 else "VN_SOUTH_RVN",
                koppen_zone=p63["koppenZone"],
                wide_longitude_warning=p34["wideLongitudeWarning"],
                lon_span_deg=p34["lonSpanDeg"],
            )

    raise KeyError(f"Unable to resolve Vietnam location: '{raw_query}'")
