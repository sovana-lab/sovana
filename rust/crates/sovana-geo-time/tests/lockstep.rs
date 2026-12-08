//! Golden lockstep & parity tests for `sovana-geo-time` against TypeScript & Python.

use serde::Deserialize;
use serde_json::json;
use sovana_geo_time::{
    CalendarMode, ConvertLunarToSolarInput, ELECTIONAL_MAX_RANGE_DAYS, EphemerisTable,
    EvaluateElectionalDayInput, FindAuspiciousDatesInput, GeoTimeContext, LateZiPolicy,
    LeapMonthPolicy, LocationMatchedBy, LocationQuery, LocationQueryObject, LunarCache,
    NormalizeBirthInput, Sha256, TimezoneQuery, canonical_daily_sweep_record, canonical_json,
    civil_from_epoch_day, compute_migration_azimuth, compute_sexagenary_pillars,
    compute_true_solar_time, epoch_day_from_civil, equation_of_time_centiseconds,
    gast_deg, get_civil_month_days, gmst_deg, is_valid_civil_date, lst_deg,
    normalize_electional_activity, sha256_bytes_to_hex, sha256_canonical, sha256_hex, MS_PER_DAY,
    ElectionalPersonalProfile,
};
use std::path::PathBuf;
use std::time::Instant;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_ctx() -> GeoTimeContext {
    let root = repo_root();
    let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin"))
        .expect("read ephemeris_1900_2100.bin");
    let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json"))
        .expect("read vn_bi_temporal_geo.json");
    let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json"))
        .expect("read vn_tz_regimes.json");
    let elec = std::fs::read(root.join("specs/axioms/electional.json"))
        .expect("read electional.json");
    GeoTimeContext::from_bytes(&eph, &geo, &tz, &elec).expect("construct GeoTimeContext")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenManifest {
    daily_sweep: DailySweepManifest,
    adversarial_vectors: AdversarialManifest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DailySweepManifest {
    total_days: usize,
    aggregate_sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdversarialManifest {
    total_vectors: usize,
    aggregate_sha256: String,
    sample_vectors: Vec<SampleVectorEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SampleVectorEntry {
    index: usize,
    input: NormalizeBirthInput,
    sha256: String,
}

fn load_manifest() -> GoldenManifest {
    let path = repo_root().join("tests/golden/manifest_sha256.json");
    let bytes = std::fs::read(path).expect("read manifest_sha256.json");
    serde_json::from_slice(&bytes).expect("parse manifest_sha256.json")
}

struct Xorshift32(u32);

impl Xorshift32 {
    fn next(&mut self) -> usize {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        s as usize
    }
}

fn generate_adversarial_vectors(ctx: &GeoTimeContext) -> Vec<NormalizeBirthInput> {
    let mut rng = Xorshift32(0x507a4a01);
    let calendar_modes = [
        CalendarMode::VnUtc7,
        CalendarMode::CnUtc8,
        CalendarMode::VnHistorical,
    ];
    let leap_policies = [
        LeapMonthPolicy::Keep,
        LeapMonthPolicy::Split15,
        LeapMonthPolicy::NextMonth,
        LeapMonthPolicy::PrevMonth,
    ];
    let late_zi_policies = [LateZiPolicy::NextDay, LateZiPolicy::CurrentDay];

    let start_day = epoch_day_from_civil(1900, 1, 1);
    let end_day = epoch_day_from_civil(2100, 12, 31);
    let span_days = (end_day - start_day + 1) as usize;

    let mut vectors: Vec<NormalizeBirthInput> = Vec::with_capacity(10_000);

    let push_at_day = |vectors: &mut Vec<NormalizeBirthInput>,
                       epoch_day: i64,
                       hour: u32,
                       minute: u32,
                       second: Option<u32>,
                       location: LocationQuery,
                       iana_time_zone: Option<String>,
                       calendar_mode: Option<CalendarMode>,
                       leap_month_policy: Option<LeapMonthPolicy>,
                       late_zi_policy: Option<LateZiPolicy>,
                       migration_destination: Option<LocationQuery>| {
        let (year, month, day) = civil_from_epoch_day(epoch_day);
        vectors.push(NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second,
            location,
            iana_time_zone,
            calendar_mode,
            leap_month_policy,
            late_zi_policy,
            time_mode: None,
            migration_destination,
        });
    };

    let p63 = ctx.list_provinces_63();
    let p34 = ctx.list_provinces_34();
    let districts = &ctx.geo_dataset().districts_legacy;
    let aliases = &ctx.geo_dataset().historical_aliases;
    let special_zones = &ctx.geo_dataset().special_zones;

    // 1. All 63 legacy provinces
    for p in p63 {
        let d = start_day + (rng.next() % span_days) as i64;
        push_at_day(
            &mut vectors,
            d,
            (rng.next() % 24) as u32,
            (rng.next() % 60) as u32,
            Some((rng.next() % 60) as u32),
            LocationQuery::NameOrCode(p.code.clone()),
            None,
            Some(calendar_modes[rng.next() % 3]),
            Some(leap_policies[rng.next() % 4]),
            Some(late_zi_policies[rng.next() % 2]),
            None,
        );
    }

    // 2. All 34 post-2025 provinces
    for p in p34 {
        let d = start_day + (rng.next() % span_days) as i64;
        let hour = (rng.next() % 24) as u32;
        let minute = (rng.next() % 60) as u32;
        let second = (rng.next() % 60) as u32;
        let dest_id = p34[rng.next() % 34].id.clone();
        push_at_day(
            &mut vectors,
            d,
            hour,
            minute,
            Some(second),
            LocationQuery::NameOrCode(p.id.clone()),
            None,
            Some(CalendarMode::VnHistorical),
            None,
            None,
            Some(LocationQuery::NameOrCode(dest_id)),
        );
    }

    // 3. All 696 legacy districts
    for dist in districts {
        let d = start_day + (rng.next() % span_days) as i64;
        let hour = (rng.next() % 24) as u32;
        let minute = (rng.next() % 60) as u32;
        let cm = calendar_modes[rng.next() % 3];
        let mig = if rng.next().is_multiple_of(3) {
            Some(LocationQuery::NameOrCode(p63[rng.next() % 63].code.clone()))
        } else {
            None
        };
        push_at_day(
            &mut vectors,
            d,
            hour,
            minute,
            Some(0),
            LocationQuery::NameOrCode(dist.code.clone()),
            None,
            Some(cm),
            None,
            None,
            mig,
        );
    }

    // 4. All 26 historical aliases & all 24 islands/extremes
    let base_1965 = epoch_day_from_civil(1965, 1, 1);
    for alias in aliases {
        let d = base_1965 + (rng.next() % 3650) as i64;
        push_at_day(
            &mut vectors,
            d,
            (rng.next() % 24) as u32,
            (rng.next() % 60) as u32,
            Some(0),
            LocationQuery::NameOrCode(alias.name.clone()),
            None,
            Some(CalendarMode::VnHistorical),
            None,
            None,
            None,
        );
    }
    for sz in special_zones {
        let d = start_day + (rng.next() % span_days) as i64;
        push_at_day(
            &mut vectors,
            d,
            (rng.next() % 24) as u32,
            (rng.next() % 60) as u32,
            Some(0),
            LocationQuery::NameOrCode(sz.id.clone()),
            None,
            Some(CalendarMode::VnUtc7),
            None,
            None,
            Some(LocationQuery::NameOrCode("Hà Nội".to_string())),
        );
    }

    // 5. Historical Vietnam TZ regimes & 17th parallel & international IANA stress tests
    let historical_probes = [
        (1904, 3, 15, 0, 30, "Sài Gòn"),
        (1909, 8, 20, 14, 15, "Hà Nội"),
        (1942, 12, 31, 22, 55, "Hà Nội"),
        (1945, 5, 19, 6, 0, "Nghệ An"),
        (1950, 10, 10, 12, 0, "Hà Nội"),
        (1968, 1, 29, 0, 5, "Hà Nội"),
        (1968, 1, 29, 0, 5, "Sài Gòn"),
        (1968, 5, 15, 1, 15, "Sài Gòn"),
        (1968, 5, 15, 1, 15, "Hà Nội"),
        (1970, 7, 1, 23, 10, "Vĩnh Linh, Quảng Trị"),
        (1970, 7, 1, 23, 10, "Đông Hà, Quảng Trị"),
        (1975, 6, 12, 23, 30, "TP. Hồ Chí Minh"),
        (1975, 6, 13, 0, 30, "TP. Hồ Chí Minh"),
        (1985, 3, 25, 15, 0, "Huế"),
        (2007, 2, 17, 23, 45, "Đà Nẵng"),
        (2030, 2, 2, 23, 45, "Cần Thơ"),
    ];
    for (y, m, d, h, min, loc) in historical_probes {
        for &cm in &calendar_modes {
            for &lz in &late_zi_policies {
                vectors.push(NormalizeBirthInput {
                    year: y,
                    month: m,
                    day: d,
                    hour: h,
                    minute: min,
                    second: Some(0),
                    location: LocationQuery::NameOrCode(loc.to_string()),
                    iana_time_zone: None,
                    calendar_mode: Some(cm),
                    leap_month_policy: None,
                    late_zi_policy: Some(lz),
                    time_mode: None,
                    migration_destination: None,
                });
            }
        }
    }

    let intl_locations = [
        (35.6762, 139.6503, "Asia/Tokyo"),
        (34.0522, -118.2437, "America/Los_Angeles"),
        (48.8566, 2.3522, "Europe/Paris"),
        (51.5074, -0.1278, "Europe/London"),
        (-33.8688, 151.2093, "Australia/Sydney"),
    ];
    let base_1970 = epoch_day_from_civil(1970, 1, 1);
    for (lat, lon, tz) in intl_locations {
        for _ in 0..20 {
            let ed = base_1970 + (rng.next() % 20_000) as i64;
            push_at_day(
                &mut vectors,
                ed,
                (rng.next() % 24) as u32,
                (rng.next() % 60) as u32,
                Some((rng.next() % 60) as u32),
                LocationQuery::Object(LocationQueryObject {
                    code: None,
                    name: None,
                    lat: Some(lat),
                    lon: Some(lon),
                }),
                Some(tz.to_string()),
                None,
                None,
                None,
                None,
            );
        }
    }

    // 6. Solar term & New Moon boundary vectors
    let deltas_sec: [i64; 9] = [-601, -599, -59, -5, 0, 5, 59, 599, 601];
    let mut i = 30usize;
    while i < ctx.ephemeris.solar_terms.len() - 30 && vectors.len() < 3500 {
        let base_ms = ctx.ephemeris.solar_terms[i] + 25_200_000;
        for &ds in &deltas_sec {
            let wall_ms = base_ms + ds * 1000;
            let ed = wall_ms.div_euclid(MS_PER_DAY);
            let sec_of_day = (wall_ms - ed * MS_PER_DAY).div_euclid(1000);
            let h = (sec_of_day / 3600) as u32;
            let m = ((sec_of_day % 3600) / 60) as u32;
            let s = (sec_of_day % 60) as u32;
            let loc = p63[rng.next() % 63].code.clone();
            push_at_day(
                &mut vectors,
                ed,
                h,
                m,
                Some(s),
                LocationQuery::NameOrCode(loc),
                None,
                Some(CalendarMode::VnUtc7),
                None,
                None,
                None,
            );
        }
        i += 25;
    }

    // 7. Shichen odd-hour boundary stress tests
    let shichen_hours: [(u32, u32, u32); 8] = [
        (0, 0, 0),
        (0, 59, 59),
        (1, 0, 0),
        (1, 5, 0),
        (22, 55, 0),
        (23, 0, 0),
        (23, 15, 0),
        (23, 59, 59),
    ];
    while vectors.len() < 5500 {
        let ed = start_day + (rng.next() % span_days) as i64;
        let (h, m, s) = shichen_hours[rng.next() % shichen_hours.len()];
        let dist = &districts[rng.next() % districts.len()];
        push_at_day(
            &mut vectors,
            ed,
            h,
            m,
            Some(s),
            LocationQuery::NameOrCode(dist.code.clone()),
            None,
            Some(calendar_modes[rng.next() % 3]),
            Some(leap_policies[rng.next() % 4]),
            Some(late_zi_policies[rng.next() % 2]),
            None,
        );
    }

    // 8. Fill remaining up to 10,000 vectors
    while vectors.len() < 10_000 {
        let ed = start_day + (rng.next() % span_days) as i64;
        let loc = if rng.next().is_multiple_of(5) {
            p34[rng.next() % 34].id.clone()
        } else {
            districts[rng.next() % districts.len()].code.clone()
        };
        let mig = if rng.next().is_multiple_of(2) {
            Some(LocationQuery::NameOrCode(p63[rng.next() % 63].code.clone()))
        } else {
            None
        };
        push_at_day(
            &mut vectors,
            ed,
            (rng.next() % 24) as u32,
            (rng.next() % 60) as u32,
            Some((rng.next() % 60) as u32),
            LocationQuery::NameOrCode(loc),
            None,
            Some(calendar_modes[rng.next() % 3]),
            Some(leap_policies[rng.next() % 4]),
            Some(late_zi_policies[rng.next() % 2]),
            mig,
        );
    }

    vectors
}

#[test]
fn daily_sweep_73414_matches_golden_manifest() {
    let manifest = load_manifest();
    let eph_bytes = std::fs::read(repo_root().join("specs/ephemeris/ephemeris_1900_2100.bin"))
        .expect("read ephemeris_1900_2100.bin");
    let eph = EphemerisTable::parse(&eph_bytes).expect("parse SVNEPH01");
    let mut cache = LunarCache::new();

    let start_day = epoch_day_from_civil(1900, 1, 1);
    let end_day = epoch_day_from_civil(2100, 12, 31);
    assert_eq!((end_day - start_day + 1) as usize, manifest.daily_sweep.total_days);

    let t0 = Instant::now();
    let mut agg = Sha256::new();
    for d in start_day..=end_day {
        let noon_ms = d * MS_PER_DAY + 43_200_000;
        let vn_l = cache.solar_to_lunar(&eph, d, CalendarMode::VnUtc7, LeapMonthPolicy::Split15);
        let cn_l = cache.solar_to_lunar(&eph, d, CalendarMode::CnUtc8, LeapMonthPolicy::Split15);
        let st = eph.find_solar_term_index(noon_ms);
        let eot = equation_of_time_centiseconds(noon_ms);
        let pillars = compute_sexagenary_pillars(
            &eph,
            noon_ms,
            vn_l.lunar_year,
            d,
            6,
            false,
            LateZiPolicy::NextDay,
        );
        let json = canonical_daily_sweep_record(d, &vn_l, &cn_l, st, eot, &pillars);
        let hex = sha256_hex(&json);
        agg.update(hex.as_bytes());
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let root = agg.finalize_hex();
    println!("Rust 73,414-day daily sweep elapsed: {elapsed_ms:.2} ms | SHA-256: {root}");
    assert_eq!(root, manifest.daily_sweep.aggregate_sha256);
}

#[test]
fn adversarial_10000_vectors_match_golden_manifest_sha256() {
    let ctx = load_ctx();
    let manifest = load_manifest();
    let vectors = generate_adversarial_vectors(&ctx);
    assert_eq!(vectors.len(), manifest.adversarial_vectors.total_vectors);

    for sample in &manifest.adversarial_vectors.sample_vectors {
        let res = ctx
            .normalize_birth_temporal(&sample.input)
            .expect("normalize sample vector");
        let h = sha256_canonical(&res).expect("sha256 sample");
        assert_eq!(h, sample.sha256, "sample vector {} mismatch", sample.index);
    }

    let t0 = Instant::now();
    let mut agg = Sha256::new();
    for (idx, v) in vectors.iter().enumerate() {
        let res = ctx
            .normalize_birth_temporal(v)
            .unwrap_or_else(|e| panic!("vector {idx} failed: {e}"));
        let h = sha256_canonical(&res).expect("sha256 vector");
        if let Some(sample) = manifest
            .adversarial_vectors
            .sample_vectors
            .iter()
            .find(|s| s.index == idx)
        {
            assert_eq!(h, sample.sha256, "generated sample {idx} mismatch");
        }
        agg.update(h.as_bytes());
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let root = agg.finalize_hex();
    println!("Rust 10,000 adversarial vectors elapsed: {elapsed_ms:.2} ms | SHA-256: {root}");
    assert_eq!(root, manifest.adversarial_vectors.aggregate_sha256);
}

#[test]
fn solar_lunar_roundtrip_146828_checks() {
    let ctx = load_ctx();
    let start_day = epoch_day_from_civil(1900, 1, 1);
    let end_day = epoch_day_from_civil(2100, 12, 31);
    assert_eq!(end_day - start_day + 1, 73_414);

    for mode in [CalendarMode::VnUtc7, CalendarMode::CnUtc8] {
        for d in start_day..=end_day {
            let lunar = ctx
                .solar_to_lunar(d, mode, LeapMonthPolicy::Keep)
                .expect("solar_to_lunar");
            let solar = ctx
                .lunar_to_solar(
                    lunar.lunar_year,
                    lunar.lunar_month,
                    lunar.lunar_day,
                    lunar.is_leap_month,
                    mode,
                )
                .expect("lunar_to_solar");
            assert_eq!(solar.epoch_day, d);
        }
    }
}

#[test]
fn smoking_guns_geo_tz_vincenty_jcs_sha256() {
    let ctx = load_ctx();

    // Smoking Gun #1: 1968, 1985, 2030 VN UTC+7 vs CN UTC+8
    let d1968 = epoch_day_from_civil(1968, 1, 29);
    let vn1968 = ctx
        .solar_to_lunar(d1968, CalendarMode::VnUtc7, LeapMonthPolicy::Keep)
        .unwrap();
    let cn1968 = ctx
        .solar_to_lunar(d1968, CalendarMode::CnUtc8, LeapMonthPolicy::Keep)
        .unwrap();
    assert_eq!((vn1968.lunar_year, vn1968.lunar_month, vn1968.lunar_day), (1968, 1, 1));
    assert_eq!((cn1968.lunar_year, cn1968.lunar_month, cn1968.lunar_day), (1967, 12, 30));

    let rt_leap = ctx
        .lunar_to_solar(1985, 2, 15, true, CalendarMode::VnUtc7)
        .unwrap();
    let back = ctx
        .solar_to_lunar(rt_leap.epoch_day, CalendarMode::VnUtc7, LeapMonthPolicy::Split15)
        .unwrap();
    assert!(back.is_leap_month);
    assert_eq!(back.lunar_month, 2);
    assert_eq!(back.effective_lunar_month, 2);
    let back_after = ctx
        .solar_to_lunar(rt_leap.epoch_day + 1, CalendarMode::VnUtc7, LeapMonthPolicy::Split15)
        .unwrap();
    assert_eq!(back_after.lunar_day, 16);
    assert_eq!(back_after.effective_lunar_month, 3);

    // Smoking Gun #3: North vs South 1968, 1945, 1950, 1975, 17th parallel
    let hn1968 = ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 1968,
            month: 5,
            day: 15,
            hour: 1,
            minute: 15,
            second: None,
            location: LocationQuery::NameOrCode("Hà Nội".into()),
            iana_time_zone: None,
            calendar_mode: None,
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })
        .unwrap();
    let sg1968 = ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 1968,
            month: 5,
            day: 15,
            hour: 1,
            minute: 15,
            second: None,
            location: LocationQuery::NameOrCode("Sài Gòn".into()),
            iana_time_zone: None,
            calendar_mode: None,
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })
        .unwrap();
    assert_eq!(hn1968.timezone.zone_id, "VN_NORTH_DRV");
    assert_eq!(hn1968.timezone.utc_offset_seconds, 25_200);
    assert_eq!(sg1968.timezone.zone_id, "VN_SOUTH_RVN");
    assert_eq!(sg1968.timezone.utc_offset_seconds, 28_800);
    assert_eq!(sg1968.true_solar_time.shichen_branch, 0);
    assert_eq!(hn1968.true_solar_time.shichen_branch, 1);

    let hn1945 = ctx
        .resolve_historical_timezone(&TimezoneQuery {
            year: 1945,
            month: 6,
            day: 1,
            hour: 12,
            minute: 0,
            lat: Some(21.0285),
            lon: Some(105.8542),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(hn1945.regime_id, "VN_1945_JAPAN_UTC9");
    assert_eq!(hn1945.utc_offset_seconds, 32_400);

    let hn1950 = ctx
        .resolve_historical_timezone(&TimezoneQuery {
            year: 1950,
            month: 6,
            day: 1,
            hour: 12,
            minute: 0,
            lat: Some(21.0285),
            lon: Some(105.8542),
            ..Default::default()
        })
        .unwrap();
    assert!(hn1950.is_contested_zone);
    assert_eq!(hn1950.candidate_offsets_seconds, vec![25_200, 28_800]);

    // Bi-temporal 63 <-> 34, special zones, Vincenty
    assert_eq!(ctx.list_provinces_34().len(), 34);
    assert_eq!(ctx.list_provinces_63().len(), 63);
    assert_eq!(ctx.map_63_to_34("Thái Bình").unwrap().id, "hung-yen");
    let mut merged: Vec<&str> = ctx
        .map_34_to_63("hung-yen")
        .unwrap()
        .iter()
        .map(|p| p.short_name.as_str())
        .collect();
    merged.sort();
    assert_eq!(merged, vec!["Hưng Yên", "Thái Bình"]);

    let phu_quoc = ctx
        .resolve_location(&LocationQuery::NameOrCode("Phú Quốc".into()))
        .unwrap();
    assert_eq!(phu_quoc.matched_by, LocationMatchedBy::SpecialZone);
    assert_eq!(phu_quoc.post_2025_id.as_deref(), Some("an-giang"));

    let lam_dong = ctx
        .resolve_location(&LocationQuery::NameOrCode("lam-dong".into()))
        .unwrap();
    assert!(lam_dong.wide_longitude_warning);

    let hn = ctx
        .resolve_location(&LocationQuery::NameOrCode("Hà Nội".into()))
        .unwrap();
    let hcm = ctx
        .resolve_location(&LocationQuery::NameOrCode("TP. Hồ Chí Minh".into()))
        .unwrap();
    let mig = compute_migration_azimuth(hn.lat, hn.lon, hcm.lat, hcm.lon);
    assert!(mig.is_significant_migration);
    assert!(mig.distance_meters > 1_130_000 && mig.distance_meters < 1_165_000);
    assert_eq!(mig.palace_branch_vi, "Ngọ");

    // JCS & SHA-256 boundary checks
    let jcs_val = json!({ "b": 1, "a": -0.0, "c": 105.0 });
    assert_eq!(canonical_json(&jcs_val).unwrap(), "{\"a\":0,\"b\":1,\"c\":105}");
    assert_eq!(
        sha256_hex("Vận Mệnh — Tử Vi Nam Phái · 1968 Tết Mậu Thân (Đà Nẵng → TP. Hồ Chí Minh)"),
        sha256_bytes_to_hex(
            "Vận Mệnh — Tử Vi Nam Phái · 1968 Tết Mậu Thân (Đà Nẵng → TP. Hồ Chí Minh)".as_bytes()
        )
    );
    for len in [0usize, 1, 54, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 129, 256] {
        let buf: Vec<u8> = (0..len).map(|i| ((i * 31 + 7) & 0xff) as u8).collect();
        assert_eq!(sha256_bytes_to_hex(&buf).len(), 64);
    }

    // convert_lunar_to_solar & leap info & civil date helpers
    let boundary = ctx
        .convert_lunar_to_solar(&ConvertLunarToSolarInput {
            lunar_year: 1899,
            lunar_month: 12,
            lunar_day: 1,
            calendar_mode: Some(CalendarMode::VnUtc7),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(boundary.iso_date, "1900-01-01");
    let sg1968_l2s = ctx
        .convert_lunar_to_solar(&ConvertLunarToSolarInput {
            lunar_year: 1968,
            lunar_month: 1,
            lunar_day: 1,
            calendar_mode: Some(CalendarMode::VnHistorical),
            location: Some(LocationQuery::NameOrCode("Sài Gòn".into())),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(sg1968_l2s.effective_lunar_calendar, CalendarMode::CnUtc8);
    assert_eq!(sg1968_l2s.iso_date, "1968-01-30");

    let leap_1985 = ctx
        .get_lunar_year_leap_info(1985, CalendarMode::VnUtc7)
        .unwrap();
    assert_eq!(leap_1985.leap_month, Some(2));
    assert_eq!(leap_1985.months.len(), 13);

    assert_eq!(get_civil_month_days(2024, 2).unwrap(), 29);
    assert_eq!(get_civil_month_days(1900, 2).unwrap(), 28);
    assert!(!is_valid_civil_date(2025, 2, 29));
    assert!(is_valid_civil_date(2024, 2, 29));

    // True solar time & sidereal sanity (J2000.0 GMST ~ 280.46 deg)
    let tst = compute_true_solar_time(&sovana_geo_time::TrueSolarTimeInput {
        year: 2000,
        month: 6,
        day: 15,
        hour: 1,
        minute: 2,
        second: Some(0),
        lon: 105.0,
        utc_offset_seconds: 25_200,
    });
    assert!(tst.seconds_to_shichen_boundary <= 900);
    assert!((gmst_deg(2_451_545.0) - 280.46061837).abs() < 1e-6);
    assert!((0.0..360.0).contains(&gast_deg(2_451_545.0, 2_451_545.0 + 63.86 / 86400.0)));
    assert!((0.0..360.0).contains(&lst_deg(2_451_545.0, 2_451_545.0 + 63.86 / 86400.0, 105.8542)));
}

#[test]
fn electional_parity_and_sha256_lockstep() {
    let ctx = load_ctx();

    let d1901_02_19 = ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "1901-02-19".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(d1901_02_19.truc_12.index, 2);
    assert_eq!(d1901_02_19.truc_12.name_vi, "Mãn");
    assert_eq!(d1901_02_19.tu_28.index, 26);
    assert_eq!(d1901_02_19.tu_28.name_vi, "Dực");
    assert_eq!(d1901_02_19.hoang_dao_hours.len(), 6);

    let d2026_02_17 = ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "2026-02-17".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(d2026_02_17.day_branch_index, 10);
    assert_eq!(d2026_02_17.truc_12.index, 8);
    assert_eq!(d2026_02_17.truc_12.name_vi, "Thành");
    assert_eq!(d2026_02_17.tu_28.index, 12);
    assert_eq!(d2026_02_17.tu_28.name_vi, "Thất");
    assert!(d2026_02_17.hoang_dao_day);
    assert_eq!(d2026_02_17.hoang_dao_god_vi, "Tư Mệnh");
    let hours: Vec<usize> = d2026_02_17
        .hoang_dao_hours
        .iter()
        .map(|h| h.branch_index)
        .collect();
    assert_eq!(hours, vec![2, 4, 5, 8, 9, 11]);
    assert_eq!(
        sha256_canonical(&d2026_02_17).unwrap(),
        "7d7ecdf94d0b2037cd821a0a3092304a74e49b09437e0dfa0b781556f65d6f88"
    );

    let d2026_01_01 = ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "2026-01-01".into(),
            activity: Some("cuoi-hoi".into()),
            location: Some(LocationQuery::NameOrCode("TP. Hồ Chí Minh".into())),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        sha256_canonical(&d2026_01_01).unwrap(),
        "22d47cfd65fc8724c7477e9b1fd32138cb90206eab2f295e3c49fa3a02def582"
    );

    // Giao Tiết Trùng Trực
    let pre_kinh_trap = ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "2026-03-05".into(),
            ..Default::default()
        })
        .unwrap();
    let on_kinh_trap = ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "2026-03-06".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(pre_kinh_trap.bazi_month_branch_index, 2);
    assert_eq!(on_kinh_trap.bazi_month_branch_index, 3);
    assert_eq!(pre_kinh_trap.truc_12.index, 0);
    assert_eq!(on_kinh_trap.truc_12.index, 0);

    // Unpersonalized & personalized range SHA-256 bit-exact against TS packages/geo-time
    let r1 = ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-06-01".into(),
            end_date: Some("2026-06-14".into()),
            activity: Some("khai-truong".into()),
            location: Some(LocationQuery::NameOrCode("Hà Nội".into())),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        r1.sha256,
        "a616e080d2b96f19696c555fdf058a79f4d731fa2f14d4cbff7e39d23328e1ec"
    );

    let personal = ElectionalPersonalProfile {
        natal_year_stem_index: 6,
        natal_year_branch_index: 6,
        natal_day_stem_index: Some(0),
        natal_day_branch_index: Some(2),
        dung_than_element_vi: Some("Thủy".into()),
        hy_than_element_vi: Some("Kim".into()),
        ky_than_elements_vi: Some(vec!["Hỏa".into()]),
        menh_branch_index: Some(4),
    };
    let r2 = ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-06-01".into(),
            end_date: Some("2026-06-14".into()),
            activity: Some("khai-truong".into()),
            location: Some(LocationQuery::NameOrCode("Hà Nội".into())),
            personal: Some(personal),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        r2.sha256,
        "daa5ba9a18a16927dc48f8f67217c6e7d748929ef68e571a46123fcb233f7772"
    );

    // Strict validation checks
    assert_eq!(
        normalize_electional_activity(Some("KY_KET"), &ctx.electional).unwrap(),
        "ky-hop-dong"
    );
    let max_res = ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-01-01".into(),
            end_date: Some("2026-04-03".into()),
            activity: Some("tong-quat".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(max_res.total_days_evaluated, ELECTIONAL_MAX_RANGE_DAYS as usize);
    assert!(ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-01-01".into(),
            end_date: Some("2026-04-04".into()),
            ..Default::default()
        })
        .is_err());
    assert!(ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "2026-06-01\n".into(),
            ..Default::default()
        })
        .is_err());
    assert!(ctx
        .evaluate_electional_day(&EvaluateElectionalDayInput {
            date: "٢٠٢٦-٠٦-٠١".into(),
            ..Default::default()
        })
        .is_err());

    let int_coord = ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-06-01".into(),
            end_date: Some("2026-06-03".into()),
            location: Some(LocationQuery::Object(LocationQueryObject {
                lat: Some(21.0),
                lon: Some(105.0),
                ..Default::default()
            })),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(int_coord.location, "21, 105");
    let neg_zero = ctx
        .find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date: "2026-06-01".into(),
            location: Some(LocationQuery::Object(LocationQueryObject {
                lat: Some(-0.0),
                lon: Some(-0.0),
                ..Default::default()
            })),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(neg_zero.location, "0, 0");
}

trait GeoDatasetExt {
    fn geo_dataset(&self) -> &sovana_geo_time::GeoDataset;
}

impl GeoDatasetExt for GeoTimeContext {
    fn geo_dataset(&self) -> &sovana_geo_time::GeoDataset {
        self.geo.dataset()
    }
}
