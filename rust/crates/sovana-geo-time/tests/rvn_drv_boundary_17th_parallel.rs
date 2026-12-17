//! Pre-1975 RVN/DRV 17th-parallel boundary towns lockstep test (Issue #3).
//!
//! Verifies all >= 8 empirical vectors in `tests/golden/rvn_drv_boundary_vectors.json`
//! across Vĩnh Linh, Gio Linh, Đông Hà, Đồng Hới, Huế, Đà Nẵng, Quảng Trị, and Quảng Bình
//! (1954–1975) for bit-exact RFC 8785 JCS SHA-256 parity with `packages/geo-time`.

use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LocationQuery, NormalizeBirthInput, sha256_canonical,
};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_ctx() -> GeoTimeContext {
    let specs = repo_root().join("specs");
    GeoTimeContext::from_bytes(
        &std::fs::read(specs.join("ephemeris/ephemeris_1900_2100.bin")).unwrap(),
        &std::fs::read(specs.join("geo/vn_bi_temporal_geo.json")).unwrap(),
        &std::fs::read(specs.join("geo/vn_tz_regimes.json")).unwrap(),
        &std::fs::read(specs.join("axioms/electional.json")).unwrap(),
    )
    .unwrap()
}

#[test]
fn rvn_drv_17th_parallel_boundary_vectors_lockstep() {
    let ctx = load_ctx();
    let golden_path = repo_root().join("tests/golden/rvn_drv_boundary_vectors.json");
    let raw = std::fs::read_to_string(&golden_path).expect("read rvn_drv_boundary_vectors.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse boundary JSON");
    let vectors = doc["vectors"].as_array().expect("vectors array");
    assert!(vectors.len() >= 8, "expected at least 8 boundary vectors");

    for v in vectors {
        let id = v["id"].as_str().unwrap();
        let inp = &v["input"];
        let loc_str = inp["location"].as_str().unwrap();
        let cal_mode = match inp["calendarMode"].as_str().unwrap_or("VN_HISTORICAL") {
            "VN_UTC7" => CalendarMode::VnUtc7,
            "CN_UTC8" => CalendarMode::CnUtc8,
            _ => CalendarMode::VnHistorical,
        };

        let loc = ctx
            .resolve_location(&LocationQuery::NameOrCode(loc_str.to_string()))
            .unwrap_or_else(|e| panic!("{id} resolve_location failed: {e}"));
        let loc_sha = sha256_canonical(&loc).unwrap();

        let temporal = ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: inp["year"].as_i64().unwrap() as i32,
                month: inp["month"].as_u64().unwrap() as u32,
                day: inp["day"].as_u64().unwrap() as u32,
                hour: inp["hour"].as_u64().unwrap() as u32,
                minute: inp["minute"].as_u64().unwrap() as u32,
                second: Some(inp["second"].as_u64().unwrap_or(0) as u32),
                location: LocationQuery::NameOrCode(loc_str.to_string()),
                iana_time_zone: None,
                calendar_mode: Some(cal_mode),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap_or_else(|e| panic!("{id} normalize_birth_temporal failed: {e}"));
        let temporal_sha = sha256_canonical(&temporal).unwrap();

        let exp = &v["expected"];
        assert_eq!(
            loc.canonical_name,
            exp["location"]["canonicalName"].as_str().unwrap(),
            "{id} canonicalName"
        );
        assert_eq!(
            loc_sha,
            exp["location"]["sha256"].as_str().unwrap(),
            "{id} location sha256"
        );
        assert_eq!(
            temporal.timezone.zone_id,
            exp["timezone"]["zoneId"].as_str().unwrap(),
            "{id} zoneId"
        );
        assert_eq!(
            temporal.timezone.utc_offset_seconds,
            exp["timezone"]["utcOffsetSeconds"].as_i64().unwrap(),
            "{id} utcOffsetSeconds"
        );
        assert_eq!(
            temporal.uncertainty.is_contested_timezone,
            exp["uncertainty"]["isContestedTimezone"].as_bool().unwrap(),
            "{id} isContestedTimezone"
        );
        assert_eq!(
            temporal_sha,
            exp["temporalSha256"].as_str().unwrap(),
            "{id} temporalSha256 RFC 8785 lockstep"
        );
    }
}
