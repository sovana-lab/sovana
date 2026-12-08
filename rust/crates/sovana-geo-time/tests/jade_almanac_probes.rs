//! 13 Jade Almanac CC0 Bazi convention probes + Late Zi + `timeMode: "civil"` parity tests.

use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LocationQuery, LocationQueryObject,
    NormalizeBirthInput, TimeMode, sha256_canonical,
};
use std::path::PathBuf;

fn load_ctx() -> GeoTimeContext {
    let specs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../specs");
    GeoTimeContext::from_bytes(
        &std::fs::read(specs.join("ephemeris/ephemeris_1900_2100.bin")).unwrap(),
        &std::fs::read(specs.join("geo/vn_bi_temporal_geo.json")).unwrap(),
        &std::fs::read(specs.join("geo/vn_tz_regimes.json")).unwrap(),
        &std::fs::read(specs.join("axioms/electional.json")).unwrap(),
    )
    .unwrap()
}

struct JadeProbe {
    id: &'static str,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    coords: (f64, f64),
    tz_sec: i64,
    term_vi: &'static str,
    pillars: [&'static str; 4],
}

#[test]
fn jade_almanac_13_bazi_probes() {
    let ctx = load_ctx();
    let bj = (39.9042, 116.4074);
    let ks = (39.4677, 75.9898);

    let probes = [
        JadeProbe { id: "BASE", year: 1995, month: 6, day: 20, hour: 10, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Mang Chủng", pillars: ["Ất Hợi", "Nhâm Ngọ", "Nhâm Ngọ", "Ất Tỵ"] },
        JadeProbe { id: "A1", year: 1985, month: 2, day: 10, hour: 12, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Lập Xuân", pillars: ["Ất Sửu", "Mậu Dần", "Canh Thìn", "Nhâm Ngọ"] },
        JadeProbe { id: "A2", year: 1966, month: 1, day: 28, hour: 12, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Đại Hàn", pillars: ["Ất Tỵ", "Kỷ Sửu", "Đinh Hợi", "Bính Ngọ"] },
        JadeProbe { id: "B1", year: 1990, month: 6, day: 15, hour: 23, minute: 30, coords: bj, tz_sec: 32400, term_vi: "Mang Chủng", pillars: ["Canh Ngọ", "Nhâm Ngọ", "Tân Hợi", "Kỷ Hợi"] },
        JadeProbe { id: "B2", year: 1990, month: 6, day: 15, hour: 22, minute: 30, coords: bj, tz_sec: 32400, term_vi: "Mang Chủng", pillars: ["Canh Ngọ", "Nhâm Ngọ", "Tân Hợi", "Kỷ Hợi"] },
        JadeProbe { id: "C1", year: 1988, month: 2, day: 4, hour: 22, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Đại Hàn", pillars: ["Đinh Mão", "Quý Sửu", "Kỷ Sửu", "Ất Hợi"] },
        JadeProbe { id: "C2", year: 1988, month: 2, day: 4, hour: 23, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Lập Xuân", pillars: ["Mậu Thìn", "Giáp Dần", "Kỷ Sửu", "Ất Hợi"] },
        JadeProbe { id: "D1", year: 1995, month: 6, day: 15, hour: 9, minute: 20, coords: ks, tz_sec: 28800, term_vi: "Mang Chủng", pillars: ["Ất Hợi", "Nhâm Ngọ", "Đinh Sửu", "Quý Mão"] },
        JadeProbe { id: "D2", year: 1995, month: 6, day: 15, hour: 9, minute: 20, coords: bj, tz_sec: 28800, term_vi: "Mang Chủng", pillars: ["Ất Hợi", "Nhâm Ngọ", "Đinh Sửu", "Ất Tỵ"] },
        JadeProbe { id: "E1", year: 1988, month: 7, day: 15, hour: 15, minute: 30, coords: bj, tz_sec: 32400, term_vi: "Tiểu Thử", pillars: ["Mậu Thìn", "Kỷ Mùi", "Tân Mùi", "Ất Mùi"] },
        JadeProbe { id: "E2", year: 1988, month: 11, day: 15, hour: 15, minute: 30, coords: bj, tz_sec: 28800, term_vi: "Lập Đông", pillars: ["Mậu Thìn", "Quý Hợi", "Giáp Tuất", "Nhâm Thân"] },
        JadeProbe { id: "F1", year: 2024, month: 8, day: 7, hour: 8, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Đại Thử", pillars: ["Giáp Thìn", "Tân Mùi", "Quý Mão", "Bính Thìn"] },
        JadeProbe { id: "F2", year: 2024, month: 8, day: 7, hour: 9, minute: 0, coords: bj, tz_sec: 28800, term_vi: "Lập Thu", pillars: ["Giáp Thìn", "Nhâm Thân", "Quý Mão", "Bính Thìn"] },
    ];

    for p in &probes {
        let (lat, lon) = p.coords;
        let res = ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: p.year,
                month: p.month,
                day: p.day,
                hour: p.hour,
                minute: p.minute,
                second: Some(0),
                location: LocationQuery::Object(LocationQueryObject {
                    code: None,
                    name: None,
                    lat: Some(lat),
                    lon: Some(lon),
                }),
                iana_time_zone: Some("Asia/Shanghai".to_string()),
                calendar_mode: Some(CalendarMode::CnUtc8),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap();
        assert_eq!(res.timezone.utc_offset_seconds, p.tz_sec, "probe {} tz", p.id);
        assert_eq!(res.solar_term.term_name_vi, p.term_vi, "probe {} term", p.id);
        assert_eq!(
            [
                res.pillars.bazi_year_pillar.label_vi.as_str(),
                res.pillars.bazi_month_pillar.label_vi.as_str(),
                res.pillars.day_pillar.label_vi.as_str(),
                res.pillars.hour_pillar.label_vi.as_str(),
            ],
            p.pillars,
            "probe {} pillars",
            p.id
        );
        assert_eq!(sha256_canonical(&res).unwrap().len(), 64);
    }
}

#[test]
fn late_zi_and_civil_time_mode() {
    let ctx = load_ctx();
    let mk = |policy: LateZiPolicy| {
        ctx.normalize_birth_temporal(&NormalizeBirthInput {
            year: 1995,
            month: 6,
            day: 20,
            hour: 23,
            minute: 30,
            second: Some(0),
            location: LocationQuery::Object(LocationQueryObject {
                code: None,
                name: None,
                lat: Some(39.9042),
                lon: Some(116.4074),
            }),
            iana_time_zone: Some("Asia/Shanghai".to_string()),
            calendar_mode: Some(CalendarMode::CnUtc8),
            leap_month_policy: None,
            late_zi_policy: Some(policy),
            time_mode: None,
            migration_destination: None,
        })
        .unwrap()
    };
    let next_day = mk(LateZiPolicy::NextDay);
    let curr_day = mk(LateZiPolicy::CurrentDay);
    assert!(next_day.true_solar_time.is_late_zi);
    assert_eq!(next_day.pillars.day_pillar.label_vi, "Quý Mùi");
    assert_eq!(next_day.pillars.hour_pillar.label_vi, "Nhâm Tý");
    assert_eq!(curr_day.pillars.day_pillar.label_vi, "Nhâm Ngọ");
    assert_eq!(curr_day.pillars.hour_pillar.label_vi, "Canh Tý");

    // Civil vs True Solar divergence case (2006-08-31 09:05 Điện Biên)
    let civil = ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 2006,
            month: 8,
            day: 31,
            hour: 9,
            minute: 5,
            second: Some(0),
            location: LocationQuery::NameOrCode("Điện Biên".to_string()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnUtc7),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: Some(TimeMode::Civil),
            migration_destination: None,
        })
        .unwrap();
    assert_eq!(civil.input_echo.time_mode, Some(TimeMode::Civil));
    assert_eq!(civil.effective_shichen_branch, Some(5)); // Tỵ (09:05 civil)
    assert_eq!(civil.true_solar_time.shichen_branch, 4); // Thìn (true solar ~08:57)
    assert_eq!(civil.pillars.hour_pillar.branch_vi, "Tỵ");
}
