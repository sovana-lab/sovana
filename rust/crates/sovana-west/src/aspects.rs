//! Major/Minor ecliptic aspects (applying/separating via `dλ/dt`, out-of-sign detection),
//! declination Parallels / Contraparallels, and Antiscia / Contra-antiscia.

use crate::types::{AntisciaEntry, AspectEntry, AspectType, BodyPlacement};
use sovana_ephemeris::time::{normalize_deg, wrap_deg_signed};
use sovana_ephemeris::BodyId;

const MAJOR_SPECS: [(AspectType, f64, f64, bool); 5] = [
    (AspectType::Conjunction, 0.0, 8.0, true),
    (AspectType::Opposition, 180.0, 8.0, true),
    (AspectType::Trine, 120.0, 7.0, true),
    (AspectType::Square, 90.0, 7.0, true),
    (AspectType::Sextile, 60.0, 5.0, true),
];

const MINOR_SPECS: [(AspectType, f64, f64, bool); 5] = [
    (AspectType::Quincunx, 150.0, 3.0, true),
    (AspectType::Semisextile, 30.0, 2.0, true),
    (AspectType::Semisquare, 45.0, 2.0, false),
    (AspectType::Sesquiquadrate, 135.0, 2.0, false),
    (AspectType::Quintile, 72.0, 2.0, false),
];

#[inline]
fn is_luminary(id: BodyId) -> bool {
    matches!(id, BodyId::Sun | BodyId::Moon)
}

#[inline]
fn max_major_orb(a: &BodyPlacement, b: &BodyPlacement, base_orb: f64, aspect: AspectType) -> f64 {
    if is_luminary(a.id) || is_luminary(b.id) {
        match aspect {
            AspectType::Conjunction | AspectType::Opposition => base_orb + 2.0,
            AspectType::Trine | AspectType::Square | AspectType::Sextile => base_orb + 1.0,
            _ => base_orb,
        }
    } else {
        base_orb
    }
}

fn check_ecliptic_aspect(
    a: &BodyPlacement,
    b: &BodyPlacement,
    spec: (AspectType, f64, f64, bool),
    is_major: bool,
    fixed_a: bool,
) -> Option<AspectEntry> {
    let (aspect, exact_deg, base_orb, thirty_mult) = spec;
    let max_orb = if is_major {
        max_major_orb(a, b, base_orb, aspect)
    } else {
        base_orb
    };

    let sep_now = wrap_deg_signed(a.longitude_deg - b.longitude_deg).abs();
    let orb_deg = (sep_now - exact_deg).abs();
    if orb_deg > max_orb {
        return None;
    }

    let dt = 0.01_f64;
    let lon_a_next = if fixed_a {
        a.longitude_deg
    } else {
        a.longitude_deg + a.speed_lon_deg_per_day * dt
    };
    let lon_b_next = b.longitude_deg + b.speed_lon_deg_per_day * dt;
    let sep_next = wrap_deg_signed(lon_a_next - lon_b_next).abs();
    let orb_next = (sep_next - exact_deg).abs();
    let applying = orb_next < orb_deg;

    let out_of_sign = if thirty_mult {
        let sign_diff = (a.sign.index() as i32 - b.sign.index() as i32)
            .abs()
            .min(12 - (a.sign.index() as i32 - b.sign.index() as i32).abs());
        let expected_signs = (exact_deg / 30.0).round() as i32;
        sign_diff != expected_signs
    } else {
        false
    };

    Some(AspectEntry {
        body_a: a.id.as_str().to_string(),
        body_b: b.id.as_str().to_string(),
        aspect,
        exact_angle_deg: exact_deg,
        orb_deg,
        applying,
        out_of_sign,
    })
}

/// Compute Declination Parallel (`|decA - decB| <= orb`) and Contraparallel (`|decA + decB| <= orb`).
pub fn compute_declination_aspects(bodies: &[BodyPlacement], orb_limit: f64) -> Vec<AspectEntry> {
    let mut out = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            let a = &bodies[i];
            let b = &bodies[j];
            let diff_par = (a.declination_deg - b.declination_deg).abs();
            if diff_par <= orb_limit {
                out.push(AspectEntry {
                    body_a: a.id.as_str().to_string(),
                    body_b: b.id.as_str().to_string(),
                    aspect: AspectType::Parallel,
                    exact_angle_deg: 0.0,
                    orb_deg: diff_par,
                    applying: false,
                    out_of_sign: false,
                });
            }
            let diff_contra = (a.declination_deg + b.declination_deg).abs();
            if diff_contra <= orb_limit {
                out.push(AspectEntry {
                    body_a: a.id.as_str().to_string(),
                    body_b: b.id.as_str().to_string(),
                    aspect: AspectType::Contraparallel,
                    exact_angle_deg: 180.0,
                    orb_deg: diff_contra,
                    applying: false,
                    out_of_sign: false,
                });
            }
        }
    }
    out
}

/// Compute natal chart aspects (Ptolemaic major + optional minor & declination aspects).
pub fn compute_natal_aspects(bodies: &[BodyPlacement], include_minor: bool) -> Vec<AspectEntry> {
    let mut out = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            let a = &bodies[i];
            let b = &bodies[j];
            let mut matched = false;
            for &spec in &MAJOR_SPECS {
                if let Some(entry) = check_ecliptic_aspect(a, b, spec, true, false) {
                    out.push(entry);
                    matched = true;
                    break;
                }
            }
            if !matched && include_minor {
                for &spec in &MINOR_SPECS {
                    if let Some(entry) = check_ecliptic_aspect(a, b, spec, false, false) {
                        out.push(entry);
                        break;
                    }
                }
            }
        }
    }

    if include_minor {
        out.extend(compute_declination_aspects(bodies, 1.0));
    }

    out.sort_by(|x, y| {
        x.orb_deg
            .total_cmp(&y.orb_deg)
            .then_with(|| x.body_a.cmp(&y.body_a))
            .then_with(|| x.body_b.cmp(&y.body_b))
    });
    out
}

/// Compute cross-chart aspects (`bodies_a` vs `bodies_b`). Pass `fixed_a = true` for Transits.
pub fn compute_cross_aspects(
    bodies_a: &[BodyPlacement],
    bodies_b: &[BodyPlacement],
    include_minor: bool,
    fixed_a: bool,
) -> Vec<AspectEntry> {
    let mut out = Vec::new();
    for a in bodies_a {
        for b in bodies_b {
            let mut matched = false;
            for &spec in &MAJOR_SPECS {
                if let Some(entry) = check_ecliptic_aspect(a, b, spec, true, fixed_a) {
                    out.push(entry);
                    matched = true;
                    break;
                }
            }
            if !matched && include_minor {
                for &spec in &MINOR_SPECS {
                    if let Some(entry) = check_ecliptic_aspect(a, b, spec, false, fixed_a) {
                        out.push(entry);
                        break;
                    }
                }
            }
        }
    }
    out.sort_by(|x, y| {
        x.orb_deg
            .total_cmp(&y.orb_deg)
            .then_with(|| x.body_a.cmp(&y.body_a))
            .then_with(|| x.body_b.cmp(&y.body_b))
    });
    out
}

/// Classical solstice antiscion longitude: mirror across 0° Cancer / 0° Capricorn (`180 - lon`).
#[inline]
pub fn antiscion_deg(lon_deg: f64) -> f64 {
    normalize_deg(180.0 - normalize_deg(lon_deg))
}

/// Classical equinox contra-antiscion longitude: mirror across 0° Aries / 0° Libra (`360 - lon`).
#[inline]
pub fn contra_antiscion_deg(lon_deg: f64) -> f64 {
    normalize_deg(360.0 - normalize_deg(lon_deg))
}

/// Detect antiscia & contra-antiscia resonances within `orb_deg` across all pairs.
pub fn compute_antiscia(bodies: &[BodyPlacement], orb_deg: f64) -> Vec<AntisciaEntry> {
    let mut out = Vec::new();
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            let a = &bodies[i];
            let b = &bodies[j];
            let mirror_a = antiscion_deg(a.longitude_deg);
            let ant_orb = wrap_deg_signed(mirror_a - b.longitude_deg).abs();
            if ant_orb <= orb_deg {
                out.push(AntisciaEntry {
                    body_a: a.id.as_str().to_string(),
                    body_b: b.id.as_str().to_string(),
                    kind: "antiscion",
                    mirror_lon_deg: mirror_a,
                    orb_deg: ant_orb,
                });
            }
            let contra_a = contra_antiscion_deg(a.longitude_deg);
            let con_orb = wrap_deg_signed(contra_a - b.longitude_deg).abs();
            if con_orb <= orb_deg {
                out.push(AntisciaEntry {
                    body_a: a.id.as_str().to_string(),
                    body_b: b.id.as_str().to_string(),
                    kind: "contra_antiscion",
                    mirror_lon_deg: contra_a,
                    orb_deg: con_orb,
                });
            }
        }
    }
    out.sort_by(|x, y| x.orb_deg.total_cmp(&y.orb_deg));
    out
}
