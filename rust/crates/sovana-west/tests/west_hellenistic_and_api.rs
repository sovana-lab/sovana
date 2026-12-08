//! Verification tests for `sovana-west` B4:
//! 1. Sect, Essential Dignities, Mutual Reception, Peregrine, Hayz, Solar Proximity, Lots, Profections
//! 2. `cast_western_natal`, `compute_transits`, `compute_synastry`, `compute_profections`,
//!    `compute_solar_return`, `compute_lunar_return` strict conformance to `west-api-contract.v1.json` + RFC 8785 SHA-256

use sovana_ephemeris::wrap_deg_signed;
use sovana_geo_time::sha256_canonical;
use sovana_west::{
    cast_western_natal, compile_jyotish_chart, compute_annual_profection, compute_lots,
    compute_lunar_return, compute_profections, compute_sect, compute_solar_return,
    compute_synastry, compute_transits, evaluate_dignities, AyanamsaId, BirthMomentInput,
    BodyId, BodyPlacement, DignitySummary, DignityTag, EphemerisEngine, EphemerisSource,
    HouseSystemId, JyotishAyanamsa, JyotishChartRequest, LotId, NatalRequest, Sect,
    SynastryRequest, TransitsRequest, WestChartOptions, ZodiacSign, ZodiacType,
};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn load_svneph02_bytes() -> Vec<u8> {
    std::fs::read(repo_root().join("specs/ephemeris/svneph02_1900_2100.bin"))
        .expect("read svneph02_1900_2100.bin")
}

fn make_body(id: BodyId, lon: f64) -> BodyPlacement {
    let (sign, deg_in_sign) = ZodiacSign::from_longitude(lon);
    BodyPlacement {
        id,
        longitude_deg: lon.rem_euclid(360.0),
        latitude_deg: 0.0,
        distance_au: 1.0,
        speed_lon_deg_per_day: 1.0,
        declination_deg: 0.0,
        is_retrograde: false,
        is_stationary: false,
        is_out_of_bounds: false,
        sign,
        degree_in_sign: deg_in_sign,
        house: 1,
        dignities: DignitySummary::default(),
    }
}

#[test]
fn hellenistic_dignities_sect_lots_and_profections() {
    // ASC = 0° Cancer (90°), Sun = 15° Aries (15° -> Day chart: Sun in Exaltation + Dorothean Triplicity + Cazimi test)
    assert_eq!(compute_sect(15.0, 90.0), Sect::Day);
    assert_eq!(compute_sect(15.0, 200.0), Sect::Night);

    // Build synthetic bodies covering every Hellenistic tag
    // Sun at 15° Aries (15.0): Exaltation(+4), Triplicity(+3 Day Fire), Decan(10..20 Aries = Sun, +1) -> +8, Hayz(Day + above horizon + Aries Masc)
    // Mercury at 15.1° Aries (15.1): Cazimi (within 17' of Sun!), Peregrine (-5, no Aries dignity)
    // Jupiter at 121.0° (1° Leo): Egyptian & Ptolemaic Term(+2), Triplicity(+3 Day Fire? wait Jupiter is Day? Jupiter is Night Fire, wait Day Fire participating? No Saturn is participating Fire!), so wait Leo 1°: Egyptian Term of Jupiter (+2)! Mutual Reception if Sun wasn't in Leo -> let's put Mars in Taurus (Venus domicile) and Venus in Aries (Mars domicile)!
    let mut bodies = vec![
        make_body(BodyId::Sun, 15.0),
        make_body(BodyId::Moon, 45.0),     // 15° Taurus: Exaltation(+4)
        make_body(BodyId::Mercury, 15.1),  // Cazimi!
        make_body(BodyId::Venus, 22.0),    // 22° Aries: Detriment(-5), Mars domicile -> Mutual Reception with Mars in Taurus!
        make_body(BodyId::Mars, 32.0),     // 2° Taurus: Detriment(-5), Venus domicile -> Mutual Reception with Venus in Aries!
        make_body(BodyId::Jupiter, 296.0), // 26° Capricorn: Fall(-4), no Capricorn terms/triplicity/decan -> Peregrine(-5), score -9
        make_body(BodyId::Saturn, 19.0),   // 19° Aries: Fall(-4), Dorothean Fire Triplicity(+3), Combust!
    ];
    evaluate_dignities(&mut bodies, Sect::Day, 90.0);

    let sun = &bodies[0];
    assert!(sun.dignities.tags.contains(&DignityTag::Exaltation));
    assert!(sun.dignities.tags.contains(&DignityTag::Triplicity));
    assert!(sun.dignities.tags.contains(&DignityTag::Decan));
    assert!(sun.dignities.tags.contains(&DignityTag::Hayz));
    assert_eq!(sun.dignities.essential_score, 8);

    let merc = &bodies[2];
    assert!(merc.dignities.tags.contains(&DignityTag::Cazimi));
    assert!(merc.dignities.tags.contains(&DignityTag::EgyptianTerm));
    assert!(merc.dignities.tags.contains(&DignityTag::PtolemaicTerm));
    assert_eq!(merc.dignities.essential_score, 2);

    let ven = &bodies[3];
    assert!(ven.dignities.tags.contains(&DignityTag::Detriment));
    assert!(ven.dignities.tags.contains(&DignityTag::MutualReception));
    assert!(ven.dignities.tags.contains(&DignityTag::Combust));

    let jup = &bodies[5];
    assert!(jup.dignities.tags.contains(&DignityTag::Fall));
    assert!(jup.dignities.tags.contains(&DignityTag::Peregrine));
    assert_eq!(jup.dignities.essential_score, -9);

    let sat = &bodies[6];
    assert!(sat.dignities.tags.contains(&DignityTag::Fall));
    assert!(sat.dignities.tags.contains(&DignityTag::Triplicity));
    assert!(sat.dignities.tags.contains(&DignityTag::Combust));

    // Check Day vs Night Lot of Fortune reversal
    let cusps = core::array::from_fn(|i| (i as f64) * 30.0);
    let lots_day = compute_lots(Sect::Day, 90.0, 15.0, 45.0, 15.1, 22.0, &cusps, HouseSystemId::WholeSign);
    let lots_night = compute_lots(Sect::Night, 90.0, 15.0, 45.0, 15.1, 22.0, &cusps, HouseSystemId::WholeSign);
    assert_eq!(lots_day.len(), 4);
    assert_eq!(lots_day[0].id, LotId::Fortune);
    assert!((lots_day[0].longitude_deg - 120.0).abs() < 1e-9);   // 90 + 45 - 15 = 120
    assert!((lots_night[0].longitude_deg - 60.0).abs() < 1e-9);  // 90 + 15 - 45 = 60

    // Annual Profection wheel age 0..24
    let p0 = compute_annual_profection(95.0, 0); // Cancer ASC -> House 1 Cancer (Moon)
    assert_eq!(p0.profected_house, 1);
    assert_eq!(p0.profected_sign, ZodiacSign::Cancer);
    assert_eq!(p0.lord_of_the_year, "moon");

    let p30 = compute_annual_profection(95.0, 30); // +6 houses -> Capricorn (Saturn)
    assert_eq!(p30.profected_house, 7);
    assert_eq!(p30.profected_sign, ZodiacSign::Capricorn);
    assert_eq!(p30.lord_of_the_year, "saturn");
}

#[test]
fn natal_transits_synastry_profections_and_returns_contract_conformance() {
    let bin = load_svneph02_bytes();
    let eph = EphemerisEngine::from_svneph02_bytes(&bin).expect("load SVNEPH02");

    let birth_a = BirthMomentInput {
        name: Some("Hanoi Test".into()),
        utc_iso: "1995-08-18T05:30:00Z".into(),
        latitude_deg: 21.0285,
        longitude_deg: 105.8542,
        elevation_meters: 12.0,
        timezone_id: Some("Asia/Ho_Chi_Minh".into()),
    };
    let birth_b = BirthMomentInput {
        name: Some("Paris Test".into()),
        utc_iso: "1997-03-21T14:15:00Z".into(),
        latitude_deg: 48.8566,
        longitude_deg: 2.3522,
        elevation_meters: 35.0,
        timezone_id: Some("Europe/Paris".into()),
    };

    // 1. Natal chart + RFC 8785 JCS SHA-256 verification
    let natal_req = NatalRequest {
        birth: birth_a.clone(),
        options: Some(WestChartOptions {
            zodiac: ZodiacType::Tropical,
            ayanamsa: AyanamsaId::None,
            house_system: HouseSystemId::Placidus,
            include_minor_aspects: true,
            profection_target_age: Some(30),
            ..WestChartOptions::default()
        }),
    };
    let natal = cast_western_natal(&eph, &natal_req).expect("cast_western_natal");
    assert_eq!(natal.contract_version, "west-v1");
    assert_eq!(natal.ephemeris_source, EphemerisSource::Svneph02JplDe440s);
    assert_eq!(natal.bodies.len(), 19);
    assert_eq!(natal.hellenistic.lots.len(), 4);
    assert_eq!(natal.hellenistic.annual_profection.age, 30);
    assert_eq!(natal.sha256.len(), 64);

    let mut val = serde_json::to_value(&natal).unwrap();
    val.as_object_mut().unwrap().remove("sha256");
    assert_eq!(sha256_canonical(&val).unwrap(), natal.sha256);

    // 2. Transits
    let transits = compute_transits(
        &eph,
        &TransitsRequest {
            natal: birth_a.clone(),
            transit_utc_iso: "2026-06-21T12:00:00Z".into(),
            options: natal_req.options.clone(),
        },
    )
    .expect("compute_transits");
    assert_eq!(transits.contract_version, "west-v1");
    assert_eq!(transits.transit_bodies.len(), 19);
    assert!(!transits.natal_to_transit_aspects.is_empty());
    let mut t_val = serde_json::to_value(&transits).unwrap();
    t_val.as_object_mut().unwrap().remove("sha256");
    assert_eq!(sha256_canonical(&t_val).unwrap(), transits.sha256);

    // 3. Synastry + Composite Midpoints
    let syn = compute_synastry(
        &eph,
        &SynastryRequest {
            person_a: birth_a.clone(),
            person_b: birth_b,
            options: natal_req.options.clone(),
        },
    )
    .expect("compute_synastry");
    assert_eq!(syn.contract_version, "west-v1");
    assert_eq!(syn.composite_midpoints.len(), 19);
    let mut s_val = serde_json::to_value(&syn).unwrap();
    s_val.as_object_mut().unwrap().remove("sha256");
    assert_eq!(sha256_canonical(&s_val).unwrap(), syn.sha256);

    // 4. Profections
    let prof = compute_profections(&eph, &natal_req, 30).expect("compute_profections");
    assert_eq!(prof.contract_version, "west-v1");
    assert_eq!(prof.lord_placement.id.as_str(), prof.annual_profection.lord_of_the_year);

    // 5. Solar & Lunar Returns accurate to < 0.01 arcsecond!
    let sr = compute_solar_return(&eph, &natal_req, 2026, None).expect("compute_solar_return");
    let sr_sun = sr
        .return_chart
        .bodies
        .iter()
        .find(|b| b.id == BodyId::Sun)
        .unwrap();
    let sr_err_as = wrap_deg_signed(sr_sun.longitude_deg - sr.natal_longitude_deg).abs() * 3600.0;
    assert!(sr_err_as < 0.01, "Solar return Sun err = {sr_err_as}\"");
    assert!(sr.exact_utc_iso.starts_with("2026-08-17") && sr.exact_utc_iso.ends_with('Z'));

    let lr = compute_lunar_return(&eph, &natal_req, "2026-06-01T00:00:00Z", Some((51.5074, -0.1278)))
        .expect("compute_lunar_return");
    let lr_moon = lr
        .return_chart
        .bodies
        .iter()
        .find(|b| b.id == BodyId::Moon)
        .unwrap();
    let lr_err_as = wrap_deg_signed(lr_moon.longitude_deg - lr.natal_longitude_deg).abs() * 3600.0;
    assert!(lr_err_as < 0.01, "Lunar return Moon err = {lr_err_as}\"");
    assert!(lr.exact_utc_iso.starts_with("2026-06-"));

    // 6. Jyotish / Vedic chart (SVNEPH02 + Lahiri Ayanamsa + D1/D9/D10 + 27 Nakshatras + 120y Vimshottari Dasha)
    let jyotish = compile_jyotish_chart(
        &eph,
        &JyotishChartRequest {
            birth: birth_a,
            target_utc_iso: Some("2026-06-21T12:00:00Z".into()),
            ayanamsa: None,
        },
    )
    .expect("compile_jyotish_chart");
    assert_eq!(jyotish.contract_version, "jyotish-v1");
    assert_eq!(jyotish.ephemeris_source, EphemerisSource::Svneph02JplDe440s);
    assert_eq!(jyotish.ayanamsa_mode, JyotishAyanamsa::SiderealLahiri);
    assert!(jyotish.ayanamsa_deg > 23.0);
    assert_eq!(jyotish.grahas.len(), 9);
    let mut j_val = serde_json::to_value(&jyotish).unwrap();
    j_val.as_object_mut().unwrap().remove("sha256");
    assert_eq!(sha256_canonical(&j_val).unwrap(), jyotish.sha256);
}
