//! Shared apparent geocentric astrometric reduction (light-time, Solar GR deflection,
//! special-relativistic stellar aberration, P03 precession + IAU 2000B nutation)
//! and osculating/mean Lunar Nodes & Lilith calculations.

use crate::nutation::{frame_rotation_at, mat_mul, mat_vec, rot_x};
use crate::time::{normalize_deg, wrap_deg_signed, DAYS_PER_CENTURY, JD_J2000};
use crate::{BodyId, BodyState, EphemerisSource};

/// Speed of light in AU/day (IAU 2009 exact value: 299792.458 km/s * 86400 / 149597870.7 km).
pub const C_AU_DAY: f64 = 173.144_632_674_240_34;
/// Solar Schwarzschild scale factor `2 * GM_sun / (c^2 * AU_m)` in AU.
const SOLAR_GR_FACTOR: f64 = 1.974_125_743_36e-8;
/// DE440 Earth+Moon gravitational parameter in AU^3 / day^2: `(398600.435507 + 4902.800118) * 86400^2 / 149597870.7^3`.
const MU_EARTH_MOON: f64 = 8.997_011_392_436_707e-10;
/// Mean Earth-Moon distance in AU.
const MEAN_MOON_DIST_AU: f64 = 0.002_569_555_29;
/// Symmetric step (15 minutes = 1/96 day) for apparent ecliptic longitude velocity.
const SPEED_STEP_DAYS: f64 = 1.0 / 96.0;

/// Abstract provider of Solar System Barycentric ICRF state vectors `(pos AU, vel AU/day)`.
pub trait SsbProvider {
    fn earth_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])>;
    fn sun_ssb(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])>;
    fn moon_geo(&self, jd_tt: f64) -> Option<([f64; 3], [f64; 3])>;
    fn body_ssb(&self, body: BodyId, jd_tt: f64) -> Option<([f64; 3], [f64; 3])>;
}

#[derive(Clone, Copy)]
pub(crate) struct ApparentPoint {
    pub lon_deg: f64,
    pub lat_deg: f64,
    pub dist_au: f64,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub eps_true_deg: f64,
}

#[inline]
fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[inline]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn scale3(v: [f64; 3], s: f64) -> [f64; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

fn reduce_instant<P: SsbProvider>(provider: &P, body: BodyId, jd_tt: f64) -> Option<ApparentPoint> {
    let rot = frame_rotation_at(jd_tt);
    let eps_true_deg = rot.eps_true_rad.to_degrees();

    match body {
        BodyId::MeanNorthNode => {
            let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;
            let mean_node_mean = 125.044_547_9
                - 1_934.136_289_1 * t
                + 0.002_075_4 * t.powi(2)
                + t.powi(3) / 467_441.0
                - t.powi(4) / 60_616_000.0;
            let lon_deg = normalize_deg(mean_node_mean + rot.dpsi_rad.to_degrees());
            return Some(ecliptic_longitude_point(lon_deg, MEAN_MOON_DIST_AU, rot.eps_true_rad));
        }
        BodyId::MeanLilith => {
            let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;
            let mean_perigee = 83.353_246_5
                + 4_069.013_728_7 * t
                - 0.010_320_0 * t.powi(2)
                - t.powi(3) / 80_053.0
                + t.powi(4) / 18_999_000.0;
            let lon_deg = normalize_deg(mean_perigee + 180.0 + rot.dpsi_rad.to_degrees());
            return Some(ecliptic_longitude_point(lon_deg, MEAN_MOON_DIST_AU, rot.eps_true_rad));
        }
        BodyId::TrueNorthNode | BodyId::TrueLilith => {
            let (r_geo, v_geo) = provider.moon_geo(jd_tt)?;
            let m_mean_ecl = mat_mul(&rot_x(rot.eps_mean_rad), &rot.pb);
            let re = mat_vec(&m_mean_ecl, r_geo);
            let ve = mat_vec(&m_mean_ecl, v_geo);
            let h = cross(re, ve);
            let dpsi_deg = rot.dpsi_rad.to_degrees();
            let lon_deg = if body == BodyId::TrueNorthNode {
                normalize_deg(h[0].atan2(-h[1]).to_degrees() + dpsi_deg)
            } else {
                let r_norm = norm(re);
                let vxh = cross(ve, h);
                let e_x = vxh[0] / MU_EARTH_MOON - re[0] / r_norm;
                let e_y = vxh[1] / MU_EARTH_MOON - re[1] / r_norm;
                normalize_deg((-e_y).atan2(-e_x).to_degrees() + dpsi_deg)
            };
            return Some(ecliptic_longitude_point(lon_deg, MEAN_MOON_DIST_AU, rot.eps_true_rad));
        }
        _ => {}
    }

    let (re, ve) = provider.earth_ssb(jd_tt)?;
    let (rs, _) = provider.sun_ssb(jd_tt)?;

    let mut tau = 0.0_f64;
    let mut u = [0.0_f64; 3];
    let mut rb = [0.0_f64; 3];
    for _ in 0..3 {
        let (pos_b, _) = provider.body_ssb(body, jd_tt - tau)?;
        rb = pos_b;
        u = [rb[0] - re[0], rb[1] - re[1], rb[2] - re[2]];
        tau = norm(u) / C_AU_DAY;
    }

    let dist_au = norm(u);
    if !dist_au.is_finite() || dist_au < 1e-12 {
        return None;
    }
    let mut u_hat = scale3(u, 1.0 / dist_au);

    if body != BodyId::Sun {
        let pe = [re[0] - rs[0], re[1] - rs[1], re[2] - rs[2]];
        let (rs_tau, _) = provider.sun_ssb(jd_tt - tau)?;
        let qb = [rb[0] - rs_tau[0], rb[1] - rs_tau[1], rb[2] - rs_tau[2]];
        let e_norm = norm(pe);
        let q_norm = norm(qb);
        if e_norm > 1e-12 && q_norm > 1e-12 {
            let e_hat = scale3(pe, 1.0 / e_norm);
            let q_hat = scale3(qb, 1.0 / q_norm);
            let denom = 1.0 + dot(q_hat, e_hat);
            if denom > 1e-6 {
                let g1 = SOLAR_GR_FACTOR / e_norm;
                let uq = dot(u_hat, q_hat);
                let ue = dot(u_hat, e_hat);
                let factor = g1 / denom;
                u_hat = [
                    u_hat[0] + factor * (uq * e_hat[0] - ue * q_hat[0]),
                    u_hat[1] + factor * (uq * e_hat[1] - ue * q_hat[1]),
                    u_hat[2] + factor * (uq * e_hat[2] - ue * q_hat[2]),
                ];
                let un = norm(u_hat);
                u_hat = scale3(u_hat, 1.0 / un);
            }
        }
    }

    // Special-relativistic stellar aberration
    let v = scale3(ve, 1.0 / C_AU_DAY);
    let v2 = dot(v, v);
    let beta_inv = (1.0 - v2).max(0.0).sqrt();
    let udv = dot(u_hat, v);
    let v_coef = 1.0 + udv / (1.0 + beta_inv);
    let denom_lorentz = 1.0 + udv;
    let p_app_raw = [
        (beta_inv * u_hat[0] + v_coef * v[0]) / denom_lorentz,
        (beta_inv * u_hat[1] + v_coef * v[1]) / denom_lorentz,
        (beta_inv * u_hat[2] + v_coef * v[2]) / denom_lorentz,
    ];
    let p_app = scale3(p_app_raw, 1.0 / norm(p_app_raw));

    let p_tod = mat_vec(&rot.npb, p_app);
    let ra_deg = normalize_deg(p_tod[1].atan2(p_tod[0]).to_degrees());
    let dec_deg = p_tod[2].clamp(-1.0, 1.0).asin().to_degrees();

    let p_ecl = mat_vec(&rot_x(rot.eps_true_rad), p_tod);
    let lon_deg = normalize_deg(p_ecl[1].atan2(p_ecl[0]).to_degrees());
    let lat_deg = p_ecl[2].clamp(-1.0, 1.0).asin().to_degrees();

    Some(ApparentPoint {
        lon_deg,
        lat_deg,
        dist_au,
        ra_deg,
        dec_deg,
        eps_true_deg,
    })
}

#[inline]
pub(crate) fn ecliptic_longitude_point(
    lon_deg: f64,
    dist_au: f64,
    eps_true_rad: f64,
) -> ApparentPoint {
    let lon_rad = lon_deg.to_radians();
    let (slon, clon) = lon_rad.sin_cos();
    let (seps, ceps) = eps_true_rad.sin_cos();
    let dec_deg = (seps * slon).clamp(-1.0, 1.0).asin().to_degrees();
    let ra_deg = normalize_deg((ceps * slon).atan2(clon).to_degrees());
    ApparentPoint {
        lon_deg,
        lat_deg: 0.0,
        dist_au,
        ra_deg,
        dec_deg,
        eps_true_deg: eps_true_rad.to_degrees(),
    }
}

/// Station speed threshold in deg/day below which `is_stationary` is true.
#[inline]
pub fn stationary_threshold(body: BodyId) -> f64 {
    match body {
        BodyId::Sun | BodyId::Moon | BodyId::MeanNorthNode | BodyId::MeanLilith => 0.0,
        BodyId::Mercury => 0.05,
        BodyId::Venus => 0.03,
        BodyId::Mars => 0.015,
        BodyId::Jupiter
        | BodyId::Saturn
        | BodyId::Uranus
        | BodyId::Neptune
        | BodyId::Pluto
        | BodyId::Chiron
        | BodyId::Ceres
        | BodyId::Pallas
        | BodyId::Juno
        | BodyId::Vesta
        | BodyId::TrueNorthNode
        | BodyId::TrueLilith => 0.005,
    }
}

/// Compute complete `BodyState` via an `SsbProvider`, including central-difference velocity and flags.
pub fn reduce_body_with_provider<P: SsbProvider>(
    provider: &P,
    body: BodyId,
    jd_tt: f64,
    source: EphemerisSource,
) -> Option<BodyState> {
    let cur = reduce_instant(provider, body, jd_tt)?;
    let speed = match (
        reduce_instant(provider, body, jd_tt - SPEED_STEP_DAYS),
        reduce_instant(provider, body, jd_tt + SPEED_STEP_DAYS),
    ) {
        (Some(prev), Some(next)) => {
            wrap_deg_signed(next.lon_deg - prev.lon_deg) / (2.0 * SPEED_STEP_DAYS)
        }
        _ => 0.0,
    };
    let thresh = stationary_threshold(body);
    let is_retrograde = speed < 0.0;
    let is_stationary = thresh > 0.0 && speed.abs() < thresh;
    let is_out_of_bounds = cur.dec_deg.abs() > cur.eps_true_deg;

    Some(BodyState {
        longitude_deg: cur.lon_deg,
        latitude_deg: cur.lat_deg,
        distance_au: cur.dist_au,
        speed_lon_deg_per_day: speed,
        declination_deg: cur.dec_deg,
        right_ascension_deg: cur.ra_deg,
        is_retrograde,
        is_stationary,
        is_out_of_bounds,
        source,
    })
}
