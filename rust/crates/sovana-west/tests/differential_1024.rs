//! Stage B6 1,024-case randomized & boundary differential safety test for `sovana-west`:
//! - 800 randomized charts across 1900..2100 (all 9 house systems, all 6 zodiac configs)
//! - 100 polar & arctic/antarctic boundary charts (`|lat| >= 66.55 deg`, up to ±90 deg poles)
//! - 64 retrograde station, lunar out-of-bounds standstill & zodiac cusp boundary charts
//! - 60 out-of-range analytical fallback charts (`1750..1899` and `2101..2250`)
//!
//! Verifies 0 NaN/Inf, valid geometry, deterministic Polar Fallback, and RFC 8785 JCS SHA-256.

use sovana_ephemeris::{normalize_deg, wrap_deg_signed, BodyId, EphemerisEngine, EphemerisSource};
use sovana_west::{
    cast_western_natal, compute_contract_sha256, jd_ut_to_iso, AyanamsaId, BirthMomentInput,
    HouseSystemId, NatalRequest, NatalResponse, PolarFallbackPolicy, WestChartOptions, ZodiacType,
    POLAR_THRESHOLD_DEG,
};
use std::path::PathBuf;

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn assert_angle_0_360(val: f64, label: &str) {
    assert!(
        val.is_finite() && (0.0..360.0).contains(&val),
        "{label} invalid angle: {val}"
    );
}

fn verify_chart_invariants(label: &str, resp: &NatalResponse, expected_asteroids: bool) {
    assert!(resp.julian_day_ut.is_finite(), "{label}: jd_ut NaN");
    assert!(resp.julian_day_tt.is_finite(), "{label}: jd_tt NaN");
    assert!(resp.delta_t_seconds.is_finite(), "{label}: delta_t NaN");
    assert!(resp.obliquity_true_deg.is_finite(), "{label}: obliquity NaN");
    assert!(resp.ayanamsa_deg.is_finite(), "{label}: ayanamsa NaN");
    assert_angle_0_360(resp.gmst_deg, &format!("{label} gmst"));
    assert_angle_0_360(resp.lst_deg, &format!("{label} lst"));

    assert_angle_0_360(resp.angles.asc_deg, &format!("{label} asc"));
    assert_angle_0_360(resp.angles.mc_deg, &format!("{label} mc"));
    assert_angle_0_360(resp.angles.desc_deg, &format!("{label} desc"));
    assert_angle_0_360(resp.angles.ic_deg, &format!("{label} ic"));
    assert_angle_0_360(resp.angles.vertex_deg, &format!("{label} vertex"));

    let desc_diff = wrap_deg_signed(resp.angles.desc_deg - resp.angles.asc_deg - 180.0);
    let ic_diff = wrap_deg_signed(resp.angles.ic_deg - resp.angles.mc_deg - 180.0);
    assert!(desc_diff.abs() < 1e-8, "{label}: desc != asc+180 ({desc_diff})");
    assert!(ic_diff.abs() < 1e-8, "{label}: ic != mc+180 ({ic_diff})");

    for (idx, &cusp) in resp.houses.cusps_deg.iter().enumerate() {
        assert_angle_0_360(cusp, &format!("{label} cusp[{}]", idx + 1));
    }
    for i in 0..6 {
        let opp = wrap_deg_signed(
            resp.houses.cusps_deg[i + 6] - resp.houses.cusps_deg[i] - 180.0,
        );
        assert!(opp.abs() < 1e-7, "{label}: cusp {} opp diff {opp}", i + 1);
    }
    let mut total_span = 0.0;
    for i in 0..12 {
        let span = normalize_deg(resp.houses.cusps_deg[(i + 1) % 12] - resp.houses.cusps_deg[i]);
        assert!(
            span > 0.01 && span < 240.0,
            "{label}: degenerate house span[{i}]={span}"
        );
        total_span += span;
    }
    assert!(
        (total_span - 360.0).abs() < 1e-7,
        "{label}: cusp spans sum to {total_span}"
    );

    let expected_count = if expected_asteroids { 19 } else { 14 };
    assert_eq!(resp.bodies.len(), expected_count, "{label}: body count");
    for b in &resp.bodies {
        assert_angle_0_360(b.longitude_deg, &format!("{label} {:?}", b.id));
        assert!(
            b.latitude_deg.is_finite() && (-90.0..=90.0).contains(&b.latitude_deg),
            "{label} {:?} lat={}",
            b.id,
            b.latitude_deg
        );
        assert!(
            b.declination_deg.is_finite() && (-90.0..=90.0).contains(&b.declination_deg),
            "{label} {:?} dec={}",
            b.id,
            b.declination_deg
        );
        assert!(
            b.distance_au.is_finite() && b.distance_au > 0.0,
            "{label} {:?} dist={}",
            b.id,
            b.distance_au
        );
        assert!(
            b.speed_lon_deg_per_day.is_finite(),
            "{label} {:?} speed NaN",
            b.id
        );
        assert!(
            b.degree_in_sign.is_finite() && (0.0..30.0).contains(&b.degree_in_sign),
            "{label} {:?} deg_in_sign={}",
            b.id,
            b.degree_in_sign
        );
        assert!((1..=12).contains(&b.house), "{label} {:?} house={}", b.id, b.house);
    }

    for asp in &resp.aspects {
        assert!(asp.exact_angle_deg.is_finite(), "{label}: aspect angle NaN");
        assert!(
            asp.orb_deg.is_finite() && asp.orb_deg >= 0.0,
            "{label}: aspect orb {}",
            asp.orb_deg
        );
    }
    for lot in &resp.hellenistic.lots {
        assert_angle_0_360(lot.longitude_deg, &format!("{label} lot {:?}", lot.id));
        assert!(
            lot.degree_in_sign.is_finite() && (0.0..30.0).contains(&lot.degree_in_sign),
            "{label}: lot deg_in_sign={}",
            lot.degree_in_sign
        );
        assert!((1..=12).contains(&lot.house), "{label}: lot house");
    }
    assert!(
        (1..=12).contains(&resp.hellenistic.annual_profection.profected_house),
        "{label}: profected_house"
    );

    assert_eq!(resp.sha256.len(), 64, "{label}: sha256 length");
    let recomputed = compute_contract_sha256(resp).expect("recompute sha256");
    assert_eq!(resp.sha256, recomputed, "{label}: sha256 mismatch");
}

#[test]
fn differential_1024_cases_zero_nan_valid_geometry_and_jcs_hashes() {
    let bytes = std::fs::read(repo_root().join("specs/ephemeris/svneph02_1900_2100.bin"))
        .expect("read svneph02_1900_2100.bin");
    let eph = EphemerisEngine::from_svneph02_bytes(&bytes).expect("load SVNEPH02");

    let house_systems = [
        HouseSystemId::Placidus,
        HouseSystemId::WholeSign,
        HouseSystemId::Koch,
        HouseSystemId::Porphyry,
        HouseSystemId::Equal,
        HouseSystemId::Regiomontanus,
        HouseSystemId::Campanus,
        HouseSystemId::Alcabitius,
        HouseSystemId::Topocentric,
    ];
    let zodiac_configs = [
        (ZodiacType::Tropical, AyanamsaId::None),
        (ZodiacType::Sidereal, AyanamsaId::Lahiri),
        (ZodiacType::Sidereal, AyanamsaId::FaganBradley),
        (ZodiacType::Sidereal, AyanamsaId::Raman),
        (ZodiacType::Sidereal, AyanamsaId::Krishnamurti),
        (ZodiacType::Sidereal, AyanamsaId::TrueCitra),
    ];
    let fallbacks = [
        PolarFallbackPolicy::WholeSign,
        PolarFallbackPolicy::Equal,
        PolarFallbackPolicy::Porphyry,
    ];

    let mut rng = SplitMix64(0x534f_5641_4e41_4236);
    let mut total_cases = 0usize;

    // 1. 800 randomized global charts within SVNEPH02 window (1900..2100)
    for idx in 0..800 {
        let jd_ut = rng.range(2_415_022.0, 2_488_432.0);
        let lat = rng.range(-66.54, 66.54);
        let lon = rng.range(-180.0, 180.0);
        let (zodiac, ayanamsa) = zodiac_configs[idx % zodiac_configs.len()];
        let house_system = house_systems[idx % house_systems.len()];
        let include_asteroids = !idx.is_multiple_of(5);

        let req = NatalRequest {
            birth: BirthMomentInput {
                name: Some(format!("Rand-{idx}")),
                utc_iso: jd_ut_to_iso(jd_ut),
                latitude_deg: lat,
                longitude_deg: lon,
                elevation_meters: 0.0,
                timezone_id: None,
            },
            options: Some(WestChartOptions {
                zodiac,
                ayanamsa,
                house_system,
                polar_fallback: fallbacks[idx % fallbacks.len()],
                include_asteroids,
                include_minor_aspects: idx.is_multiple_of(2),
                include_hellenistic: true,
                profection_target_age: Some((idx % 95) as u32),
            }),
        };
        let resp = cast_western_natal(&eph, &req).expect("cast rand chart");
        assert_eq!(resp.ephemeris_source, EphemerisSource::Svneph02JplDe440s);
        assert!(
            !resp.houses.house_fallback_applied,
            "unexpected polar fallback at lat={lat}"
        );
        verify_chart_invariants(&format!("rand-{idx}"), &resp, include_asteroids);
        total_cases += 1;
    }

    // 2. 100 polar & high-latitude boundary cases (|lat| >= 66.55 deg up to ±90 deg poles)
    let edge_lats = [
        66.55, -66.55, 66.5501, -66.5501, 69.6492, -71.0, 78.2232, -85.0, 89.9999, 90.0, -90.0,
    ];
    for idx in 0..100 {
        let jd_ut = rng.range(2_415_100.0, 2_488_300.0);
        let lat = if idx < edge_lats.len() * 4 {
            edge_lats[idx % edge_lats.len()]
        } else {
            let sign = if idx.is_multiple_of(2) { 1.0 } else { -1.0 };
            sign * rng.range(POLAR_THRESHOLD_DEG, 90.0)
        };
        let lon = rng.range(-180.0, 180.0);
        let house_system = house_systems[idx % house_systems.len()];
        let polar_fallback = fallbacks[idx % fallbacks.len()];

        let req = NatalRequest {
            birth: BirthMomentInput {
                name: None,
                utc_iso: jd_ut_to_iso(jd_ut),
                latitude_deg: lat,
                longitude_deg: lon,
                elevation_meters: 0.0,
                timezone_id: None,
            },
            options: Some(WestChartOptions {
                house_system,
                polar_fallback,
                ..Default::default()
            }),
        };
        let resp = cast_western_natal(&eph, &req).expect("cast polar chart");
        assert_eq!(resp.ephemeris_source, EphemerisSource::Svneph02JplDe440s);
        let expects_fallback = !matches!(
            house_system,
            HouseSystemId::WholeSign | HouseSystemId::Equal | HouseSystemId::Porphyry
        );
        assert_eq!(
            resp.houses.house_fallback_applied, expects_fallback,
            "polar fallback mismatch at lat={lat}, sys={house_system:?}"
        );
        if expects_fallback {
            assert_eq!(resp.houses.effective_system, HouseSystemId::from(polar_fallback));
        }
        verify_chart_invariants(&format!("polar-{idx}"), &resp, true);
        total_cases += 1;
    }

    // 3. 64 retrograde station, lunar out-of-bounds standstill & equinox/solstice instants
    let station_and_cusp_isos = [
        "2024-04-01T22:14:00Z", // Mercury Rx station
        "2024-04-25T12:54:00Z", // Mercury Direct station
        "2025-03-02T00:36:00Z", // Venus Rx station
        "2025-04-13T01:02:00Z", // Venus Direct station
        "2024-12-06T23:33:00Z", // Mars Rx station
        "2025-02-24T02:00:00Z", // Mars Direct station
        "2025-03-08T00:00:00Z", // Lunar OOB northern standstill
        "2025-03-22T04:00:00Z", // Lunar OOB southern standstill
        "2024-03-20T03:06:21Z", // Vernal equinox (0 Aries cusp)
        "2024-06-20T20:50:56Z", // Summer solstice (0 Cancer cusp)
        "2024-09-22T12:43:36Z", // Autumnal equinox (0 Libra cusp)
        "2024-12-21T09:20:30Z", // Winter solstice (0 Capricorn cusp)
        "2006-09-15T12:00:00Z", // 2006 Lunar standstill
        "1988-03-20T09:38:30Z", // Historical equinox
        "2050-03-20T10:19:00Z", // Future equinox
        "2099-12-21T16:23:00Z", // Future solstice
    ];
    let mut saw_mercury_rx = false;
    let mut saw_stationary = false;
    let mut saw_lunar_oob = false;
    for idx in 0..64 {
        let iso = station_and_cusp_isos[idx % station_and_cusp_isos.len()].to_string();
        let lat = ((idx as f64) * 7.3 % 120.0) - 60.0;
        let lon = ((idx as f64) * 19.7 % 360.0) - 180.0;
        let req = NatalRequest {
            birth: BirthMomentInput {
                name: None,
                utc_iso: iso,
                latitude_deg: lat,
                longitude_deg: lon,
                elevation_meters: 10.0,
                timezone_id: None,
            },
            options: Some(WestChartOptions {
                house_system: house_systems[idx % house_systems.len()],
                include_minor_aspects: true,
                ..Default::default()
            }),
        };
        let resp = cast_western_natal(&eph, &req).expect("cast station/cusp chart");
        for b in &resp.bodies {
            if b.id == BodyId::Mercury && b.is_retrograde {
                saw_mercury_rx = true;
            }
            if b.is_stationary {
                saw_stationary = true;
            }
            if b.id == BodyId::Moon && b.is_out_of_bounds {
                saw_lunar_oob = true;
            }
        }
        verify_chart_invariants(&format!("station-{idx}"), &resp, true);
        total_cases += 1;
    }
    assert!(saw_mercury_rx, "expected Mercury retrograde among station dates");
    assert!(saw_stationary, "expected stationary flag near station dates");
    assert!(saw_lunar_oob, "expected Moon out-of-bounds during standstill");

    // 4. 60 out-of-range VSOP87D + ELP2000-82B analytical fallback charts (1750..1899 & 2101..2250)
    for idx in 0usize..60 {
        let jd_ut = if idx.is_multiple_of(2) {
            rng.range(2_360_234.5, 2_414_990.5) // 1750..1899
        } else {
            rng.range(2_488_460.5, 2_542_850.5) // 2101..2250
        };
        let lat = rng.range(-65.0, 65.0);
        let lon = rng.range(-180.0, 180.0);
        let req = NatalRequest {
            birth: BirthMomentInput {
                name: None,
                utc_iso: jd_ut_to_iso(jd_ut),
                latitude_deg: lat,
                longitude_deg: lon,
                elevation_meters: 0.0,
                timezone_id: None,
            },
            options: Some(WestChartOptions {
                house_system: house_systems[idx % house_systems.len()],
                ..Default::default()
            }),
        };
        let resp = cast_western_natal(&eph, &req).expect("cast fallback chart");
        assert_eq!(resp.ephemeris_source, EphemerisSource::Vsop87dElp2000Fallback);
        verify_chart_invariants(&format!("fallback-{idx}"), &resp, true);
        total_cases += 1;
    }

    assert_eq!(total_cases, 1024);
}
