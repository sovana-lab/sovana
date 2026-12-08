//! Clean-room analytical fallback ephemeris using truncated public-domain
//! IMCCE VSOP87D, ELP2000-82B, J2000 osculating Keplerian elements, and Meeus Ch. 47 nodes.
//!
//! Invoked seamlessly whenever `jd_tt` lies outside the `SVNEPH02` (`1900..2100`) or loaded
//! `DAF/SPK Type 2` coverage range. Guaranteed finite outputs with zero external runtime dependencies.

use crate::fallback_data::{
    ElpTerm, KeplerElements, VsopTerm, ELP_DIST, ELP_LAT, ELP_LON, KEPLER_CERES, KEPLER_CHIRON,
    KEPLER_JUNO, KEPLER_PALLAS, KEPLER_PLUTO, KEPLER_VESTA, VSOP87D_EARTH, VSOP87D_JUPITER,
    VSOP87D_MARS, VSOP87D_MERCURY, VSOP87D_NEPTUNE, VSOP87D_SATURN, VSOP87D_URANUS, VSOP87D_VENUS,
};
use crate::nutation::frame_rotation_at;
use crate::reduction::{ecliptic_longitude_point, stationary_threshold, C_AU_DAY};
use crate::time::{normalize_deg, wrap_deg_signed, DAYS_PER_CENTURY, JD_J2000};
use crate::{BodyId, BodyState, EphemerisSource};

const AU_KM: f64 = 149_597_870.7;
const SPEED_STEP_DAYS: f64 = 1.0 / 96.0;
const MEAN_MOON_DIST_AU: f64 = 0.002_569_555_29;

fn eval_vsop_series_xyz(terms: &[VsopTerm], jd_tt: f64) -> [f64; 3] {
    let tau = (jd_tt - JD_J2000) / 365_250.0;
    let mut l = 0.0_f64;
    let mut b = 0.0_f64;
    let mut r = 0.0_f64;

    // Accumulate each `(var_idx, pow)` independently using Horner power scaling
    let mut sums = [[0.0_f64; 4]; 3];
    for &(v_idx, pow_t, a, b_phase, c_freq) in terms {
        let vi = usize::from(v_idx.saturating_sub(1)).min(2);
        let pi = usize::from(pow_t).min(3);
        sums[vi][pi] += a * (b_phase + c_freq * tau).cos();
    }

    let t1 = tau;
    let t2 = tau * tau;
    let t3 = t2 * tau;
    l += sums[0][0] + sums[0][1] * t1 + sums[0][2] * t2 + sums[0][3] * t3;
    b += sums[1][0] + sums[1][1] * t1 + sums[1][2] * t2 + sums[1][3] * t3;
    r += sums[2][0] + sums[2][1] * t1 + sums[2][2] * t2 + sums[2][3] * t3;

    let (sb, cb) = b.sin_cos();
    let (sl, cl) = l.sin_cos();
    [r * cb * cl, r * cb * sl, r * sb]
}

fn eval_kepler_ecl_date_xyz(elem: KeplerElements, jd_tt: f64) -> [f64; 3] {
    let (a, e, inc, om, w, m0, n) = elem;
    let dt = jd_tt - JD_J2000;
    let m = (m0 + n * dt).rem_euclid(core::f64::consts::TAU);
    let mut ecc_anom = m + e * m.sin();
    for _ in 0..8 {
        let f = ecc_anom - e * ecc_anom.sin() - m;
        let fp = 1.0 - e * ecc_anom.cos();
        ecc_anom -= f / fp.max(1e-6);
    }

    let xp = a * (ecc_anom.cos() - e);
    let yp = a * (1.0 - e * e).max(0.0).sqrt() * ecc_anom.sin();

    let (sw, cw) = w.sin_cos();
    let (so, co) = om.sin_cos();
    let (si, ci) = inc.sin_cos();

    let x2000 = (cw * co - sw * so * ci) * xp + (-sw * co - cw * so * ci) * yp;
    let y2000 = (cw * so + sw * co * ci) * xp + (-sw * so + cw * co * ci) * yp;
    let z2000 = (sw * si) * xp + (cw * si) * yp;

    // General precession in ecliptic longitude from J2000 to date (Capitaine / P03)
    let t = dt / DAYS_PER_CENTURY;
    let p_lon_rad = ((5_028.796_195 * t + 1.105_434_8 * t * t) / 3600.0).to_radians();
    let (sp, cp) = p_lon_rad.sin_cos();
    [x2000 * cp - y2000 * sp, x2000 * sp + y2000 * cp, z2000]
}

fn sum_elp_sine(terms: &[ElpTerm], d: f64, lp: f64, l: f64, f: f64) -> f64 {
    let mut acc = 0.0_f64;
    for &(id, ilp, il, ifa, amp) in terms {
        let arg = f64::from(id) * d + f64::from(ilp) * lp + f64::from(il) * l + f64::from(ifa) * f;
        acc += amp * arg.sin();
    }
    acc
}

fn sum_elp_cosine(terms: &[ElpTerm], d: f64, lp: f64, l: f64, f: f64) -> f64 {
    let mut acc = 0.0_f64;
    for &(id, ilp, il, ifa, amp) in terms {
        let arg = f64::from(id) * d + f64::from(ilp) * lp + f64::from(il) * l + f64::from(ifa) * f;
        acc += amp * arg.cos();
    }
    acc
}

fn ecliptic_to_equatorial(lon_deg: f64, lat_deg: f64, eps_true_rad: f64) -> (f64, f64) {
    let (sl, cl) = lon_deg.to_radians().sin_cos();
    let (sb, cb) = lat_deg.to_radians().sin_cos();
    let (se, ce) = eps_true_rad.sin_cos();
    let x_eq = cb * cl;
    let y_eq = cb * ce * sl - sb * se;
    let z_eq = (sb * ce + cb * se * sl).clamp(-1.0, 1.0);
    (normalize_deg(y_eq.atan2(x_eq).to_degrees()), z_eq.asin().to_degrees())
}

fn fallback_instant(body: BodyId, jd_tt: f64) -> (f64, f64, f64, f64, f64, f64) {
    let rot = frame_rotation_at(jd_tt);
    let dpsi_deg = rot.dpsi_rad.to_degrees();
    let eps_true_deg = rot.eps_true_rad.to_degrees();
    let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;

    match body {
        BodyId::Moon => {
            let w1 = 218.316_645_63 + 481_267.881_195_75 * t - 0.001_466_39 * t * t
                + t.powi(3) / 538_841.0
                - t.powi(4) / 65_194_000.0;
            let d = (297.850_195_47 + 445_267.111_403_4 * t - 0.001_881_9 * t * t
                + t.powi(3) / 545_868.0
                - t.powi(4) / 113_065_000.0)
                .to_radians();
            let lp = (357.529_109_18 + 35_999.050_290_9 * t - 0.000_153_6 * t * t
                + t.powi(3) / 24_490_000.0)
                .to_radians();
            let l = (134.963_396_4 + 477_198.867_505_5 * t + 0.008_741_4 * t * t
                + t.powi(3) / 69_699.0
                - t.powi(4) / 14_712_000.0)
                .to_radians();
            let f = (93.272_095_0 + 483_202.017_523_3 * t - 0.003_653_9 * t * t
                - t.powi(3) / 3_526_000.0
                + t.powi(4) / 863_310_000.0)
                .to_radians();

            let dl_as = sum_elp_sine(ELP_LON, d, lp, l, f);
            let lat_as = sum_elp_sine(ELP_LAT, d, lp, l, f);
            let dist_km = sum_elp_cosine(ELP_DIST, d, lp, l, f);

            let lon_deg = normalize_deg(w1 + (dl_as - 0.70) / 3600.0 + dpsi_deg);
            let lat_deg = lat_as / 3600.0;
            let dist_au = (dist_km / AU_KM).max(1e-4);
            let (ra_deg, dec_deg) = ecliptic_to_equatorial(lon_deg, lat_deg, rot.eps_true_rad);
            (lon_deg, lat_deg, dist_au, ra_deg, dec_deg, eps_true_deg)
        }
        BodyId::MeanNorthNode => {
            let mean_node = 125.044_547_9
                - 1_934.136_289_1 * t
                + 0.002_075_4 * t * t
                + t.powi(3) / 467_441.0
                - t.powi(4) / 60_616_000.0;
            let p = ecliptic_longitude_point(
                normalize_deg(mean_node + dpsi_deg),
                MEAN_MOON_DIST_AU,
                rot.eps_true_rad,
            );
            (p.lon_deg, p.lat_deg, p.dist_au, p.ra_deg, p.dec_deg, eps_true_deg)
        }
        BodyId::TrueNorthNode => {
            let d = (297.850_195_47 + 445_267.111_403_4 * t - 0.001_881_9 * t * t).to_radians();
            let f = (93.272_095_0 + 483_202.017_523_3 * t - 0.003_653_9 * t * t).to_radians();
            let m = (134.963_396_4 + 477_198.867_505_5 * t + 0.008_741_4 * t * t).to_radians();
            let mp = (357.529_109_18 + 35_999.050_290_9 * t).to_radians();
            let om_mean = 125.044_547_9 - 1_934.136_289_1 * t + 0.002_075_4 * t * t;
            // Leading periodic perturbation terms on true lunar node (Meeus Ch. 47)
            let corr_deg = -1.4979 * (2.0 * (d - f)).sin()
                - 0.1500 * mp.sin()
                - 0.1226 * (2.0 * d).sin()
                + 0.1176 * (2.0 * f).sin()
                - 0.0801 * (2.0 * (m - f)).sin();
            let p = ecliptic_longitude_point(
                normalize_deg(om_mean + corr_deg + dpsi_deg),
                MEAN_MOON_DIST_AU,
                rot.eps_true_rad,
            );
            (p.lon_deg, p.lat_deg, p.dist_au, p.ra_deg, p.dec_deg, eps_true_deg)
        }
        BodyId::MeanLilith | BodyId::TrueLilith => {
            let mean_perigee = 83.353_246_5
                + 4_069.013_728_7 * t
                - 0.010_320_0 * t * t
                - t.powi(3) / 80_053.0
                + t.powi(4) / 18_999_000.0;
            let p = ecliptic_longitude_point(
                normalize_deg(mean_perigee + 180.0 + dpsi_deg),
                MEAN_MOON_DIST_AU,
                rot.eps_true_rad,
            );
            (p.lon_deg, p.lat_deg, p.dist_au, p.ra_deg, p.dec_deg, eps_true_deg)
        }
        _ => {
            let re = eval_vsop_series_xyz(VSOP87D_EARTH, jd_tt);
            let re_p = eval_vsop_series_xyz(VSOP87D_EARTH, jd_tt + 0.01);
            let re_m = eval_vsop_series_xyz(VSOP87D_EARTH, jd_tt - 0.01);
            let ve = [
                (re_p[0] - re_m[0]) / 0.02,
                (re_p[1] - re_m[1]) / 0.02,
                (re_p[2] - re_m[2]) / 0.02,
            ];

            let mut tau = 0.0_f64;
            let mut u = [0.0_f64; 3];
            for _ in 0..2 {
                let t_ret = jd_tt - tau;
                let rb = helio_xyz(body, t_ret);
                u = [rb[0] - re[0], rb[1] - re[1], rb[2] - re[2]];
                let d = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                tau = d / C_AU_DAY;
            }

            let dist_au = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-9);
            let p_app = [
                u[0] / dist_au + ve[0] / C_AU_DAY,
                u[1] / dist_au + ve[1] / C_AU_DAY,
                u[2] / dist_au + ve[2] / C_AU_DAY,
            ];
            let pn = (p_app[0] * p_app[0] + p_app[1] * p_app[1] + p_app[2] * p_app[2])
                .sqrt()
                .max(1e-9);
            let lon_deg = normalize_deg(p_app[1].atan2(p_app[0]).to_degrees() + dpsi_deg);
            let lat_deg = (p_app[2] / pn).clamp(-1.0, 1.0).asin().to_degrees();
            let (ra_deg, dec_deg) = ecliptic_to_equatorial(lon_deg, lat_deg, rot.eps_true_rad);
            (lon_deg, lat_deg, dist_au, ra_deg, dec_deg, eps_true_deg)
        }
    }
}

fn helio_xyz(body: BodyId, jd_tt: f64) -> [f64; 3] {
    match body {
        BodyId::Sun => [0.0, 0.0, 0.0],
        BodyId::Mercury => eval_vsop_series_xyz(VSOP87D_MERCURY, jd_tt),
        BodyId::Venus => eval_vsop_series_xyz(VSOP87D_VENUS, jd_tt),
        BodyId::Mars => eval_vsop_series_xyz(VSOP87D_MARS, jd_tt),
        BodyId::Jupiter => eval_vsop_series_xyz(VSOP87D_JUPITER, jd_tt),
        BodyId::Saturn => eval_vsop_series_xyz(VSOP87D_SATURN, jd_tt),
        BodyId::Uranus => eval_vsop_series_xyz(VSOP87D_URANUS, jd_tt),
        BodyId::Neptune => eval_vsop_series_xyz(VSOP87D_NEPTUNE, jd_tt),
        BodyId::Pluto => eval_kepler_ecl_date_xyz(KEPLER_PLUTO, jd_tt),
        BodyId::Chiron => eval_kepler_ecl_date_xyz(KEPLER_CHIRON, jd_tt),
        BodyId::Ceres => eval_kepler_ecl_date_xyz(KEPLER_CERES, jd_tt),
        BodyId::Pallas => eval_kepler_ecl_date_xyz(KEPLER_PALLAS, jd_tt),
        BodyId::Juno => eval_kepler_ecl_date_xyz(KEPLER_JUNO, jd_tt),
        BodyId::Vesta => eval_kepler_ecl_date_xyz(KEPLER_VESTA, jd_tt),
        BodyId::Moon
        | BodyId::MeanNorthNode
        | BodyId::TrueNorthNode
        | BodyId::MeanLilith
        | BodyId::TrueLilith => [0.0, 0.0, 0.0],
    }
}

/// Evaluate any of the 19 bodies via the clean-room VSOP87D + ELP2000-82B + Keplerian fallback.
pub fn compute_fallback_body(body: BodyId, jd_tt: f64) -> BodyState {
    let (lon_deg, lat_deg, dist_au, ra_deg, dec_deg, eps_true_deg) = fallback_instant(body, jd_tt);
    let (lon_m, _, _, _, _, _) = fallback_instant(body, jd_tt - SPEED_STEP_DAYS);
    let (lon_p, _, _, _, _, _) = fallback_instant(body, jd_tt + SPEED_STEP_DAYS);
    let speed = wrap_deg_signed(lon_p - lon_m) / (2.0 * SPEED_STEP_DAYS);
    let thresh = stationary_threshold(body);

    BodyState {
        longitude_deg: lon_deg,
        latitude_deg: lat_deg,
        distance_au: dist_au,
        speed_lon_deg_per_day: speed,
        declination_deg: dec_deg,
        right_ascension_deg: ra_deg,
        is_retrograde: speed < 0.0,
        is_stationary: thresh > 0.0 && speed.abs() < thresh,
        is_out_of_bounds: dec_deg.abs() > eps_true_deg,
        source: EphemerisSource::Vsop87dElp2000Fallback,
    }
}
