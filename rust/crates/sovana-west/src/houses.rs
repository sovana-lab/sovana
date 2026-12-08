//! Astrological Angles (Ascendant, MC, Descendant, IC, Vertex), all 9 classical House Systems,
//! deterministic Polar Fallback (`|lat| >= 66.55°`), and zodiacal house placement assignment.

use crate::types::{Angles, HouseSystemId, HousesOutput, PolarFallbackPolicy};
use core::f64::consts::{FRAC_PI_2, TAU};
use sovana_ephemeris::time::{normalize_deg, wrap_deg_signed};

/// Geographic latitude threshold above which semi-arc/horizon systems trigger Polar Fallback.
pub const POLAR_THRESHOLD_DEG: f64 = 66.55;

#[inline]
fn ecl_from_ra(ra_rad: f64, eps_rad: f64) -> f64 {
    let y = ra_rad.sin();
    let x = ra_rad.cos() * eps_rad.cos();
    normalize_deg(y.atan2(x).to_degrees())
}

#[inline]
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn asc_from_ramc(ramc: f64, phi: f64, eps: f64, mc_deg: f64, clamp_polar: bool) -> f64 {
    if phi.abs() >= 89.9999_f64.to_radians() {
        return normalize_deg(mc_deg + 90.0);
    }
    let y = ramc.cos() * phi.cos();
    let x = -(ramc.sin() * eps.cos() * phi.cos() + phi.sin() * eps.sin());
    let mut asc = normalize_deg(y.atan2(x).to_degrees());
    if clamp_polar && wrap_deg_signed(asc - mc_deg) <= 0.0 {
        asc = normalize_deg(asc + 180.0);
    }
    asc
}

/// Compute Tropical Angles (`ASC`, `MC`, `DESC`, `IC`, `Vertex`) in degrees `[0, 360)`.
pub fn compute_tropical_angles(lst_deg: f64, lat_deg: f64, eps_true_deg: f64) -> Angles {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();

    let mc_deg = ecl_from_ra(ramc, eps);
    let ic_deg = normalize_deg(mc_deg + 180.0);
    let clamp_polar = lat_deg.abs() >= POLAR_THRESHOLD_DEG;
    let asc_deg = asc_from_ramc(ramc, phi, eps, mc_deg, clamp_polar);
    let desc_deg = normalize_deg(asc_deg + 180.0);

    // Universal non-singular Cartesian Vertex: intersection of Prime Vertical and Ecliptic
    let vertex_deg = if lat_deg.abs() < 1e-7 {
        normalize_deg(mc_deg - 90.0)
    } else {
        let x_e = phi.cos() * eps.sin() - phi.sin() * ramc.sin() * eps.cos();
        let y_e = phi.sin() * ramc.cos();
        let mut cand = normalize_deg(y_e.atan2(x_e).to_degrees());
        if wrap_deg_signed(cand - mc_deg) > 0.0 {
            cand = normalize_deg(cand + 180.0);
        }
        cand
    };

    Angles {
        asc_deg,
        mc_deg,
        desc_deg,
        ic_deg,
        vertex_deg,
    }
}

/// True if `system` is undefined or singular in polar circles (`|lat| >= 66.55 deg`).
#[inline]
pub fn requires_polar_fallback(system: HouseSystemId) -> bool {
    !matches!(
        system,
        HouseSystemId::WholeSign | HouseSystemId::Equal | HouseSystemId::Porphyry
    )
}

/// Compute Angles & Houses in the active zodiac (`Tropical` if `ayanamsa_deg == 0.0`, else `Sidereal`).
pub fn compute_houses(
    lst_deg: f64,
    lat_deg: f64,
    eps_true_deg: f64,
    requested_system: HouseSystemId,
    polar_fallback: PolarFallbackPolicy,
    ayanamsa_deg: f64,
) -> (Angles, HousesOutput) {
    let trop_angles = compute_tropical_angles(lst_deg, lat_deg, eps_true_deg);

    let polar_triggered =
        lat_deg.abs() >= POLAR_THRESHOLD_DEG && requires_polar_fallback(requested_system);
    let effective_system = if polar_triggered {
        HouseSystemId::from(polar_fallback)
    } else {
        requested_system
    };
    let fallback_reason = if polar_triggered {
        Some(format!(
            "|latitudeDeg| ({:.4}) >= {POLAR_THRESHOLD_DEG}; fell back from {requested_system:?} to {effective_system:?}",
            lat_deg.abs()
        ))
    } else {
        None
    };

    let trop_cusps = match effective_system {
        HouseSystemId::WholeSign => {
            // Handled after ayanamsa offset so sidereal sign boundaries align cleanly
            whole_sign_cusps(normalize_deg(trop_angles.asc_deg - ayanamsa_deg))
        }
        HouseSystemId::Equal => equal_cusps(trop_angles.asc_deg),
        HouseSystemId::Porphyry => porphyry_cusps(trop_angles.asc_deg, trop_angles.mc_deg),
        HouseSystemId::Placidus => placidus_cusps(lst_deg, lat_deg, eps_true_deg, &trop_angles),
        HouseSystemId::Koch => koch_cusps(lst_deg, lat_deg, eps_true_deg, &trop_angles),
        HouseSystemId::Regiomontanus => {
            regiomontanus_cusps(lst_deg, lat_deg, eps_true_deg, &trop_angles)
        }
        HouseSystemId::Campanus => campanus_cusps(lst_deg, lat_deg, eps_true_deg, &trop_angles),
        HouseSystemId::Alcabitius => alcabitius_cusps(lst_deg, eps_true_deg, &trop_angles),
        HouseSystemId::Topocentric => {
            topocentric_cusps(lst_deg, lat_deg, eps_true_deg, &trop_angles)
        }
    };

    let angles = Angles {
        asc_deg: normalize_deg(trop_angles.asc_deg - ayanamsa_deg),
        mc_deg: normalize_deg(trop_angles.mc_deg - ayanamsa_deg),
        desc_deg: normalize_deg(trop_angles.desc_deg - ayanamsa_deg),
        ic_deg: normalize_deg(trop_angles.ic_deg - ayanamsa_deg),
        vertex_deg: normalize_deg(trop_angles.vertex_deg - ayanamsa_deg),
    };

    let cusps_deg = if effective_system == HouseSystemId::WholeSign {
        trop_cusps
    } else {
        trop_cusps.map(|c| normalize_deg(c - ayanamsa_deg))
    };

    (
        angles,
        HousesOutput {
            requested_system,
            effective_system,
            house_fallback_applied: polar_triggered,
            fallback_reason,
            cusps_deg,
        },
    )
}

fn whole_sign_cusps(asc_in_active_zodiac: f64) -> [f64; 12] {
    let base = (normalize_deg(asc_in_active_zodiac) / 30.0).floor() * 30.0;
    core::array::from_fn(|i| normalize_deg(base + (i as f64) * 30.0))
}

fn equal_cusps(asc_deg: f64) -> [f64; 12] {
    core::array::from_fn(|i| normalize_deg(asc_deg + (i as f64) * 30.0))
}

fn porphyry_cusps(asc_deg: f64, mc_deg: f64) -> [f64; 12] {
    let desc_deg = normalize_deg(asc_deg + 180.0);
    let ic_deg = normalize_deg(mc_deg + 180.0);

    // Quadrant 1 (H1..H4 = ASC -> IC) and Quadrant 4 (H10..H1 = MC -> ASC)
    let arc_mc_asc = normalize_deg(asc_deg - mc_deg);
    let arc_asc_ic = normalize_deg(ic_deg - asc_deg);

    let h11 = normalize_deg(mc_deg + arc_mc_asc / 3.0);
    let h12 = normalize_deg(mc_deg + 2.0 * arc_mc_asc / 3.0);
    let h2 = normalize_deg(asc_deg + arc_asc_ic / 3.0);
    let h3 = normalize_deg(asc_deg + 2.0 * arc_asc_ic / 3.0);

    [
        asc_deg,
        h2,
        h3,
        ic_deg,
        normalize_deg(h11 + 180.0),
        normalize_deg(h12 + 180.0),
        desc_deg,
        normalize_deg(h2 + 180.0),
        normalize_deg(h3 + 180.0),
        mc_deg,
        h11,
        h12,
    ]
}

fn placidus_cusps(lst_deg: f64, lat_deg: f64, eps_true_deg: f64, angles: &Angles) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();

    let iterate_diurnal = |fraction: f64| -> f64 {
        let mut ra = ramc + fraction * FRAC_PI_2;
        for _ in 0..24 {
            let lon = ecl_from_ra(ra, eps).to_radians();
            let decl = (eps.sin() * lon.sin()).clamp(-0.9999, 0.9999).asin();
            let ad = (phi.tan() * decl.tan()).clamp(-0.9999, 0.9999).asin();
            let dsa = FRAC_PI_2 + ad;
            ra = ramc + fraction * dsa;
        }
        ecl_from_ra(ra, eps)
    };

    let iterate_nocturnal = |fraction_from_ic: f64| -> f64 {
        let mut ra = ramc + core::f64::consts::PI - fraction_from_ic * FRAC_PI_2;
        for _ in 0..24 {
            let lon = ecl_from_ra(ra, eps).to_radians();
            let decl = (eps.sin() * lon.sin()).clamp(-0.9999, 0.9999).asin();
            let ad = (phi.tan() * decl.tan()).clamp(-0.9999, 0.9999).asin();
            let nsa = FRAC_PI_2 - ad;
            ra = ramc + core::f64::consts::PI - fraction_from_ic * nsa;
        }
        ecl_from_ra(ra, eps)
    };

    let h11 = iterate_diurnal(1.0 / 3.0);
    let h12 = iterate_diurnal(2.0 / 3.0);
    let h2 = iterate_nocturnal(2.0 / 3.0);
    let h3 = iterate_nocturnal(1.0 / 3.0);

    quadrant_cusps(angles, h2, h3, h11, h12)
}

fn koch_cusps(lst_deg: f64, lat_deg: f64, eps_true_deg: f64, angles: &Angles) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();

    let mc_lon_rad = angles.mc_deg.to_radians();
    let decl_mc = (mc_lon_rad.sin() * eps.sin()).clamp(-0.9999, 0.9999).asin();
    let ad_mc = (phi.tan() * decl_mc.tan()).clamp(-0.9999, 0.9999).asin();
    let k = (FRAC_PI_2 + ad_mc) / 3.0;

    let asc_at = |r: f64| -> f64 {
        let mc_at = ecl_from_ra(r, eps);
        asc_from_ramc(r, phi, eps, mc_at, false)
    };

    let h11 = asc_at(ramc - 2.0 * k);
    let h12 = asc_at(ramc - k);
    let h2 = asc_at(ramc + k);
    let h3 = asc_at(ramc + 2.0 * k);

    quadrant_cusps(angles, h2, h3, h11, h12)
}

fn plane_ecliptic_eastern_cusp(
    plane_normal_eq: [f64; 3],
    eps_rad: f64,
    mc_deg: f64,
) -> f64 {
    let (se, ce) = eps_rad.sin_cos();
    let k_ecl = [0.0, -se, ce];
    let line_eq = cross(plane_normal_eq, k_ecl);
    let x_ecl = line_eq[0];
    let y_ecl = line_eq[1] * ce + line_eq[2] * se;
    let mut lon = normalize_deg(y_ecl.atan2(x_ecl).to_degrees());
    if wrap_deg_signed(lon - mc_deg) <= 0.0 {
        lon = normalize_deg(lon + 180.0);
    }
    lon
}

fn regiomontanus_cusps(
    lst_deg: f64,
    lat_deg: f64,
    eps_true_deg: f64,
    angles: &Angles,
) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();

    let (sp, cp) = phi.sin_cos();
    let (sr, cr) = ramc.sin_cos();
    let north = [-sp * cr, -sp * sr, cp];

    let cusp_for = |h_deg: f64| -> f64 {
        let a = ramc + h_deg.to_radians();
        let q = [a.cos(), a.sin(), 0.0];
        plane_ecliptic_eastern_cusp(cross(north, q), eps, angles.mc_deg)
    };

    quadrant_cusps(
        angles,
        cusp_for(120.0),
        cusp_for(150.0),
        cusp_for(30.0),
        cusp_for(60.0),
    )
}

fn campanus_cusps(lst_deg: f64, lat_deg: f64, eps_true_deg: f64, angles: &Angles) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();

    let (sp, cp) = phi.sin_cos();
    let (sr, cr) = ramc.sin_cos();
    let north = [-sp * cr, -sp * sr, cp];
    let zenith = [cp * cr, cp * sr, sp];
    let east = [-sr, cr, 0.0];

    let cusp_for = |h_deg: f64| -> f64 {
        let (sh, ch) = h_deg.to_radians().sin_cos();
        let v = [
            ch * zenith[0] + sh * east[0],
            ch * zenith[1] + sh * east[1],
            ch * zenith[2] + sh * east[2],
        ];
        plane_ecliptic_eastern_cusp(cross(north, v), eps, angles.mc_deg)
    };

    quadrant_cusps(
        angles,
        cusp_for(120.0),
        cusp_for(150.0),
        cusp_for(30.0),
        cusp_for(60.0),
    )
}

fn alcabitius_cusps(lst_deg: f64, eps_true_deg: f64, angles: &Angles) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let eps = eps_true_deg.to_radians();
    let asc_rad = angles.asc_deg.to_radians();
    let alpha_asc = (eps.cos() * asc_rad.sin()).atan2(asc_rad.cos());

    let diurnal_arc = (alpha_asc - ramc).rem_euclid(TAU);
    let nocturnal_arc = core::f64::consts::PI - diurnal_arc;

    let h11 = ecl_from_ra(ramc + diurnal_arc / 3.0, eps);
    let h12 = ecl_from_ra(ramc + 2.0 * diurnal_arc / 3.0, eps);
    let h2 = ecl_from_ra(alpha_asc + nocturnal_arc / 3.0, eps);
    let h3 = ecl_from_ra(alpha_asc + 2.0 * nocturnal_arc / 3.0, eps);

    quadrant_cusps(angles, h2, h3, h11, h12)
}

fn topocentric_cusps(lst_deg: f64, lat_deg: f64, eps_true_deg: f64, angles: &Angles) -> [f64; 12] {
    let ramc = lst_deg.to_radians();
    let phi = lat_deg.to_radians();
    let eps = eps_true_deg.to_radians();
    let tan_phi = phi.tan();
    let (se, ce) = eps.sin_cos();

    let cusp_for = |h_deg: f64, lat_scale: f64| -> f64 {
        let a = ramc + h_deg.to_radians();
        let tan_p = lat_scale * tan_phi;
        let y = a.sin();
        let x = a.cos() * ce - tan_p * se;
        let mut lon = normalize_deg(y.atan2(x).to_degrees());
        if wrap_deg_signed(lon - angles.mc_deg) <= 0.0 {
            lon = normalize_deg(lon + 180.0);
        }
        lon
    };

    quadrant_cusps(
        angles,
        cusp_for(120.0, 2.0 / 3.0),
        cusp_for(150.0, 1.0 / 3.0),
        cusp_for(30.0, 1.0 / 3.0),
        cusp_for(60.0, 2.0 / 3.0),
    )
}

fn quadrant_cusps(angles: &Angles, h2: f64, h3: f64, h11: f64, h12: f64) -> [f64; 12] {
    [
        angles.asc_deg,
        h2,
        h3,
        angles.ic_deg,
        normalize_deg(h11 + 180.0),
        normalize_deg(h12 + 180.0),
        angles.desc_deg,
        normalize_deg(h2 + 180.0),
        normalize_deg(h3 + 180.0),
        angles.mc_deg,
        h11,
        h12,
    ]
}

/// Assign a body's zodiacal longitude to house `1..=12` according to `cusps_deg`.
pub fn assign_house(lon_deg: f64, cusps_deg: &[f64; 12], effective_system: HouseSystemId) -> u8 {
    let norm = normalize_deg(lon_deg);
    if effective_system == HouseSystemId::WholeSign {
        let sign_idx = ((norm / 30.0).floor() as usize) % 12;
        let asc_sign_idx = ((normalize_deg(cusps_deg[0]) / 30.0).floor() as usize) % 12;
        return (((sign_idx + 12 - asc_sign_idx) % 12) + 1) as u8;
    }

    for i in 0..12 {
        let start = normalize_deg(cusps_deg[i]);
        let end = normalize_deg(cusps_deg[(i + 1) % 12]);
        let width = normalize_deg(end - start);
        let offset = normalize_deg(norm - start);
        if offset < width {
            return (i + 1) as u8;
        }
    }
    12
}
