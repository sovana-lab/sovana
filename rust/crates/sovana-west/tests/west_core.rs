//! Tests for `sovana-west` B3 Core:
//! 1. All 9 House Systems geometric invariants + Equator convergence
//! 2. Deterministic Polar Fallback (`|lat| >= 66.55 deg`) up to ±90 deg poles
//! 3. Tropical + all 5 Sidereal Ayanamsas (`Lahiri`, `Fagan-Bradley`, `Raman`, `Krishnamurti`, `True Citra`)
//! 4. Major/Minor aspects (`dλ/dt` applying/separating, out-of-sign), Declination Parallels, & Antiscia

use sovana_ephemeris::{normalize_deg, wrap_deg_signed, BodyId};
use sovana_west::{
    antiscion_deg, compute_antiscia, compute_ayanamsa_deg, compute_declination_aspects,
    compute_houses, compute_natal_aspects, contra_antiscion_deg, AyanamsaId, BodyPlacement,
    DignitySummary, HouseSystemId, PolarFallbackPolicy, ZodiacSign, ZodiacType, AspectType,
};

fn dummy_body(id: BodyId, lon: f64, speed: f64, dec: f64) -> BodyPlacement {
    let (sign, deg_in_sign) = ZodiacSign::from_longitude(lon);
    BodyPlacement {
        id,
        longitude_deg: normalize_deg(lon),
        latitude_deg: 0.0,
        distance_au: 1.0,
        speed_lon_deg_per_day: speed,
        declination_deg: dec,
        is_retrograde: speed < 0.0,
        is_stationary: false,
        is_out_of_bounds: dec.abs() > 23.439,
        sign,
        degree_in_sign: deg_in_sign,
        house: 1,
        dignities: DignitySummary::default(),
    }
}

#[test]
fn all_9_house_systems_geometric_invariants_and_equator_convergence() {
    let systems = [
        HouseSystemId::WholeSign,
        HouseSystemId::Placidus,
        HouseSystemId::Koch,
        HouseSystemId::Porphyry,
        HouseSystemId::Equal,
        HouseSystemId::Regiomontanus,
        HouseSystemId::Campanus,
        HouseSystemId::Alcabitius,
        HouseSystemId::Topocentric,
    ];
    let lsts = [0.0, 47.2, 132.8, 215.4, 319.9];
    let lats = [21.0285, 51.5074, -33.8688, 60.1699];
    let eps = 23.4368;

    for &lst in &lsts {
        for &lat in &lats {
            let mut topo_cusps = [0.0; 12];
            let mut plac_cusps = [0.0; 12];
            for &sys in &systems {
                let (angles, houses) = compute_houses(
                    lst,
                    lat,
                    eps,
                    sys,
                    PolarFallbackPolicy::WholeSign,
                    0.0,
                );
                assert!(!houses.house_fallback_applied);
                assert_eq!(houses.effective_system, sys);

                // Opposite cusps must differ by exact 180.0 degrees
                for i in 0..6 {
                    let opp_diff = wrap_deg_signed(houses.cusps_deg[i + 6] - houses.cusps_deg[i] - 180.0);
                    assert!(
                        opp_diff.abs() < 1e-8,
                        "sys={sys:?} lat={lat} lst={lst} cusp {i} opp diff={opp_diff}"
                    );
                }

                // Cusps must advance strictly positively around the 360° wheel
                let mut total_span = 0.0;
                for i in 0..12 {
                    let span = normalize_deg(houses.cusps_deg[(i + 1) % 12] - houses.cusps_deg[i]);
                    assert!(
                        span > 1.0 && span < 120.0,
                        "sys={sys:?} lat={lat} lst={lst} cusp {i} degenerate span={span}"
                    );
                    total_span += span;
                }
                assert!((total_span - 360.0).abs() < 1e-8);

                if !matches!(sys, HouseSystemId::WholeSign | HouseSystemId::Equal) {
                    assert!(wrap_deg_signed(houses.cusps_deg[0] - angles.asc_deg).abs() < 1e-8);
                    assert!(wrap_deg_signed(houses.cusps_deg[9] - angles.mc_deg).abs() < 1e-8);
                }

                if sys == HouseSystemId::Placidus {
                    plac_cusps = houses.cusps_deg;
                } else if sys == HouseSystemId::Topocentric {
                    topo_cusps = houses.cusps_deg;
                }
            }
            let tol = if lat.abs() < 40.0 { 0.25 } else { 3.0 };
            for i in 0..12 {
                assert!(
                    wrap_deg_signed(topo_cusps[i] - plac_cusps[i]).abs() < tol,
                    "lat={lat} lst={lst} cusp {i}: topo vs plac diff {} >= {tol}",
                    wrap_deg_signed(topo_cusps[i] - plac_cusps[i]).abs()
                );
            }
        }
    }

    // At Equator (lat = 0.0), Placidus, Koch, Regiomontanus, Campanus, Alcabitius, and Topocentric coincide
    let (_, base) = compute_houses(110.0, 0.0, eps, HouseSystemId::Regiomontanus, PolarFallbackPolicy::WholeSign, 0.0);
    for sys in [
        HouseSystemId::Placidus,
        HouseSystemId::Koch,
        HouseSystemId::Campanus,
        HouseSystemId::Alcabitius,
        HouseSystemId::Topocentric,
    ] {
        let (_, other) = compute_houses(110.0, 0.0, eps, sys, PolarFallbackPolicy::WholeSign, 0.0);
        for i in 0..12 {
            assert!(
                wrap_deg_signed(other.cusps_deg[i] - base.cusps_deg[i]).abs() < 1e-8,
                "Equator divergence for {sys:?} cusp {i}: {} vs {}",
                other.cusps_deg[i],
                base.cusps_deg[i]
            );
        }
    }
}

#[test]
fn polar_fallback_deterministic_above_66_55_and_poles() {
    let eps = 23.4368;
    // Below threshold: no fallback
    let (_, below) = compute_houses(45.0, 66.54, eps, HouseSystemId::Placidus, PolarFallbackPolicy::WholeSign, 0.0);
    assert!(!below.house_fallback_applied);
    assert_eq!(below.effective_system, HouseSystemId::Placidus);
    assert!(below.fallback_reason.is_none());

    // At and above threshold through ±90 deg poles across all policies
    for lat in [66.55, -66.55, 70.0, -78.0, 89.9999, 90.0, -90.0] {
        for policy in [
            PolarFallbackPolicy::WholeSign,
            PolarFallbackPolicy::Porphyry,
            PolarFallbackPolicy::Equal,
        ] {
            let (angles, houses) = compute_houses(145.0, lat, eps, HouseSystemId::Placidus, policy, 0.0);
            assert!(houses.house_fallback_applied);
            assert_eq!(houses.effective_system, HouseSystemId::from(policy));
            assert!(houses.fallback_reason.is_some());
            assert!(
                angles.asc_deg.is_finite()
                    && angles.mc_deg.is_finite()
                    && angles.vertex_deg.is_finite()
            );
            for &c in &houses.cusps_deg {
                assert!(c.is_finite() && (0.0..360.0).contains(&c));
            }
        }

        // Geometric non-polar systems must NOT mark houseFallbackApplied even at ±90 deg
        for safe_sys in [HouseSystemId::WholeSign, HouseSystemId::Equal, HouseSystemId::Porphyry] {
            let (_, safe) = compute_houses(145.0, lat, eps, safe_sys, PolarFallbackPolicy::WholeSign, 0.0);
            assert!(!safe.house_fallback_applied);
            assert_eq!(safe.effective_system, safe_sys);
        }
    }
}

#[test]
fn tropical_and_all_5_sidereal_ayanamsas() {
    let j2000 = 2_451_545.0;
    assert_eq!(compute_ayanamsa_deg(ZodiacType::Tropical, AyanamsaId::Lahiri, j2000), 0.0);

    let lahiri = compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::Lahiri, j2000);
    let fagan = compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::FaganBradley, j2000);
    let raman = compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::Raman, j2000);
    let kp = compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::Krishnamurti, j2000);
    let citra = compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::TrueCitra, j2000);

    assert!((lahiri - 23.857).abs() < 0.005);
    assert!((fagan - 24.737).abs() < 0.005);
    assert!((raman - 22.411).abs() < 0.005);
    assert!((kp - 23.854).abs() < 0.005);
    assert!((citra - 23.84).abs() < 0.02);

    // Whole Sign in Sidereal aligns cusp[0] strictly to 30-degree sign boundaries
    let (_, h) = compute_houses(120.0, 21.0, 23.439, HouseSystemId::WholeSign, PolarFallbackPolicy::WholeSign, lahiri);
    assert!((h.cusps_deg[0] % 30.0).abs() < 1e-10);
}

#[test]
fn aspects_applying_separating_out_of_sign_declination_and_antiscia() {
    // Sun at 10° Aries (speed +1), Venus at 13° Aries (speed +1.2) -> separating conjunction (orb grows)
    // Mars at 12° Aries (speed +0.5) -> Sun approaching Mars -> applying conjunction
    // Moon at 29° Aries (15° Pisces-adjacent edge: 29.0°) vs Jupiter at 121.0° (1° Leo): distance = 92° square across Aries/Leo signs (out of sign!)
    let b1 = dummy_body(BodyId::Sun, 10.0, 1.0, 15.0);
    let b2 = dummy_body(BodyId::Venus, 13.0, 1.2, 15.4);
    let b3 = dummy_body(BodyId::Mars, 12.0, 0.5, -15.3);
    let b4 = dummy_body(BodyId::Moon, 29.0, 13.0, 0.0);
    let b5 = dummy_body(BodyId::Jupiter, 121.0, 0.1, 0.0); // 1° Leo vs 29° Aries -> 92° square, sign_diff = 4 (expected 3) -> out_of_sign!

    let aspects = compute_natal_aspects(&[b1.clone(), b2.clone(), b3.clone(), b4, b5], true);
    let sun_ven = aspects.iter().find(|a| a.body_a == "sun" && a.body_b == "venus" && a.aspect == AspectType::Conjunction).unwrap();
    assert!(!sun_ven.applying);

    let sun_mars = aspects.iter().find(|a| a.body_a == "sun" && a.body_b == "mars" && a.aspect == AspectType::Conjunction).unwrap();
    assert!(sun_mars.applying);

    let moon_jup = aspects.iter().find(|a| a.body_a == "moon" && a.body_b == "jupiter" && a.aspect == AspectType::Square).unwrap();
    assert!(moon_jup.out_of_sign);

    let decs = compute_declination_aspects(&[b1, b2, b3], 1.0);
    assert!(decs.iter().any(|d| d.aspect == AspectType::Parallel && d.body_b == "venus"));
    assert!(decs.iter().any(|d| d.aspect == AspectType::Contraparallel && d.body_b == "mars"));

    // Antiscia: 15° Taurus (45°) mirrors to 15° Leo (135°)
    assert!((antiscion_deg(45.0) - 135.0).abs() < 1e-12);
    assert!((contra_antiscion_deg(45.0) - 315.0).abs() < 1e-12);
    let a1 = dummy_body(BodyId::Sun, 45.0, 1.0, 0.0);
    let a2 = dummy_body(BodyId::Saturn, 135.5, 0.05, 0.0);
    let ant = compute_antiscia(&[a1, a2], 1.0);
    assert_eq!(ant.len(), 1);
    assert_eq!(ant[0].kind, "antiscion");
}
