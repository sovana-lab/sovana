"""Thin PyO3 wrapper for WGS-84 Vincenty geodesic migration azimuth."""

from __future__ import annotations

from sovana.geo_time.models import MigrationAzimuthResult
from sovana.rust_bridge import get_rust_engine, to_rust_json


def compute_migration_azimuth(
    origin_lat_deg: float,
    origin_lon_deg: float,
    dest_lat_deg: float,
    dest_lon_deg: float,
) -> MigrationAzimuthResult:
    payload = {
        "originLatDeg": origin_lat_deg,
        "originLonDeg": origin_lon_deg,
        "destLatDeg": dest_lat_deg,
        "destLonDeg": dest_lon_deg,
    }
    return MigrationAzimuthResult.model_validate_json(
        get_rust_engine().compute_migration_azimuth(to_rust_json(payload))
    )
