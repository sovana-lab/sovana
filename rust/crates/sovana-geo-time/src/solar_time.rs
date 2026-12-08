//! Espenak & Meeus ΔT, Jean Meeus Astronomical Algorithms Ch. 28 Equation of Time,
//! True Solar Time with exact `i128` longitude correction, and Meeus Ch. 12 GMST/GAST/LST.

use crate::ephemeris::{
    BRANCHES_VI, DEG2RAD, MS_PER_DAY, RAD2DEG, UNIX_EPOCH_JD, civil_from_epoch_day,
    epoch_day_from_civil, js_round,
};
use crate::types::{TrueSolarTimeInput, TrueSolarTimeResult};

/// Espenak & Meeus polynomial ΔT = TT − UT1 in seconds.
pub fn delta_t_seconds(y: f64) -> f64 {
    if y < 1900.0 {
        let t = (y - 1860.0) / 100.0;
        return 7.62 + 57.37 * t - 251.75 * t * t + 168.068 * t.powi(3);
    }
    if y < 1920.0 {
        let t = y - 1900.0;
        return -2.79
            + 1.494119 * t
            - 0.0598939 * t.powi(2)
            + 0.0061966 * t.powi(3)
            - 0.000197 * t.powi(4);
    }
    if y < 1941.0 {
        let t = y - 1920.0;
        return 21.2 + 0.84493 * t - 0.0761 * t.powi(2) + 0.0020936 * t.powi(3);
    }
    if y < 1961.0 {
        let t = y - 1950.0;
        return 29.07 + 0.407 * t - t.powi(2) / 233.0 + t.powi(3) / 2547.0;
    }
    if y < 1986.0 {
        let t = y - 1975.0;
        return 45.45 + 1.067 * t - t.powi(2) / 260.0 - t.powi(3) / 718.0;
    }
    if y < 2005.0 {
        let t = y - 2000.0;
        return 63.86
            + 0.3345 * t
            - 0.060374 * t.powi(2)
            + 0.0017275 * t.powi(3)
            + 0.000651814 * t.powi(4)
            + 0.00002373599 * t.powi(5);
    }
    if y < 2050.0 {
        let t = y - 2000.0;
        return 62.92 + 0.32217 * t + 0.005589 * t.powi(2);
    }
    let t = (y - 1820.0) / 100.0;
    -20.0 + 32.0 * t.powi(2) - 0.5628 * (2150.0 - y)
}

/// Jean Meeus, *Astronomical Algorithms* (2nd ed., Ch. 28) Equation of Time in seconds.
pub fn meeus_equation_of_time_seconds(unix_ms: i64) -> f64 {
    let jd_ut1 = UNIX_EPOCH_JD + (unix_ms as f64) / (MS_PER_DAY as f64);
    let approx_year = 2000.0 + (jd_ut1 - 2_451_545.0) / 365.2425;
    let jd_tt = jd_ut1 + delta_t_seconds(approx_year) / 86_400.0;

    let t = (jd_tt - 2_451_545.0) / 36_525.0;
    let tau = t / 10.0;

    let l0_raw = 280.4664567
        + 360_007.6982779 * tau
        + 0.03032028 * tau.powi(2)
        + tau.powi(3) / 49_931.0
        - tau.powi(4) / 15_300.0
        - tau.powi(5) / 2_000_000.0;
    let l0 = l0_raw.rem_euclid(360.0);

    let m = 357.5291092 + 35_999.0502909 * t - 0.0001536 * t.powi(2) + t.powi(3) / 24_490_000.0;
    let m_rad = m * DEG2RAD;

    let c = (1.914602 - 0.004817 * t - 0.000014 * t.powi(2)) * m_rad.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m_rad).sin()
        + 0.000289 * (3.0 * m_rad).sin();
    let sun_true_lon = l0 + c;

    let omega = (125.04452 - 1934.136261 * t) * DEG2RAD;
    let l_sun_rad = l0 * DEG2RAD;
    let l_moon_rad = (218.3165 + 481267.8813 * t) * DEG2RAD;
    let dpsi_arcsec = -17.2 * omega.sin()
        - 1.32 * (2.0 * l_sun_rad).sin()
        - 0.23 * (2.0 * l_moon_rad).sin()
        + 0.21 * (2.0 * omega).sin();
    let deps_arcsec = 9.2 * omega.cos()
        + 0.57 * (2.0 * l_sun_rad).cos()
        + 0.1 * (2.0 * l_moon_rad).cos()
        - 0.09 * (2.0 * omega).cos();

    let apparent_lon = sun_true_lon - 0.00569 - 0.00478 * omega.sin();

    let u = tau / 10.0;
    let eps0_arcsec = 23.0 * 3600.0 + 26.0 * 60.0 + 21.448
        - 4680.93 * u
        - 1.55 * u.powi(2)
        + 1999.25 * u.powi(3)
        - 51.38 * u.powi(4)
        - 249.67 * u.powi(5)
        - 39.05 * u.powi(6)
        + 7.12 * u.powi(7)
        + 27.87 * u.powi(8)
        + 5.79 * u.powi(9)
        + 2.45 * u.powi(10);
    let eps = ((eps0_arcsec + deps_arcsec) / 3600.0) * DEG2RAD;

    let app_lon_rad = apparent_lon * DEG2RAD;
    let ra_rad = (eps.cos() * app_lon_rad.sin()).atan2(app_lon_rad.cos());
    let ra_deg = (ra_rad * RAD2DEG).rem_euclid(360.0);

    let eot_deg = (l0 - 0.0057183 - ra_deg + (dpsi_arcsec / 3600.0) * eps.cos() + 180.0)
        .rem_euclid(360.0)
        - 180.0;
    eot_deg * 240.0
}

/// Equation of Time quantized to centiseconds matching TS `equationOfTimeCentiseconds`.
#[inline]
pub fn equation_of_time_centiseconds(unix_ms: i64) -> i64 {
    js_round(meeus_equation_of_time_seconds(unix_ms) * 100.0)
}

/// Longitude offset from timezone meridian in milliseconds (`BigInt` parity).
pub fn longitude_correction_ms(lon_micro_deg: i64, utc_offset_seconds: i64) -> i64 {
    let num = (lon_micro_deg as i128) * 240 - (utc_offset_seconds as i128) * 1_000_000;
    let rounded = (num + if num >= 0 { 500 } else { -500 }) / 1000;
    rounded as i64
}

/// Map millisecond-of-day (`[0, 86_400_000)`) to Shichen branch index (`0=Tý..11=Hợi`).
#[inline]
pub fn branch_from_solar_ms_of_day(ms_of_day: i64) -> usize {
    if !(3_600_000..82_800_000).contains(&ms_of_day) {
        return 0;
    }
    ((ms_of_day - 3_600_000) / 7_200_000) as usize + 1
}

/// Compute True Solar Time, Shichen branch, and boundary proximity matching TS `computeTrueSolarTime`.
pub fn compute_true_solar_time(input: &TrueSolarTimeInput) -> TrueSolarTimeResult {
    let sec = input.second.unwrap_or(0);
    let local_epoch_day = epoch_day_from_civil(input.year, input.month, input.day);
    let local_wall_ms = (local_epoch_day as i128) * (MS_PER_DAY as i128)
        + (((input.hour as i128) * 3600 + (input.minute as i128) * 60 + sec as i128) * 1000);
    let instant_unix_ms = (local_wall_ms - (input.utc_offset_seconds as i128) * 1000) as i64;

    let lon_micro_deg = js_round(input.lon * 1_000_000.0);
    let lon_corr_ms = longitude_correction_ms(lon_micro_deg, input.utc_offset_seconds);
    let eot_centiseconds = equation_of_time_centiseconds(instant_unix_ms);
    let eot_ms = eot_centiseconds * 10;
    let total_correction_ms = lon_corr_ms + eot_ms;

    let true_solar_wall_ms = local_wall_ms + (total_correction_ms as i128);
    let true_solar_epoch_day = true_solar_wall_ms.div_euclid(MS_PER_DAY as i128) as i64;
    let ms_of_day = true_solar_wall_ms.rem_euclid(MS_PER_DAY as i128) as i64;
    let day_offset = true_solar_epoch_day - local_epoch_day;

    let (ts_year, ts_month, ts_day) = civil_from_epoch_day(true_solar_epoch_day);
    let total_sec_of_day = ms_of_day / 1000;
    let ts_hour = (total_sec_of_day / 3600) as u32;
    let ts_minute = ((total_sec_of_day % 3600) / 60) as u32;
    let ts_second = (total_sec_of_day % 60) as u32;
    let shichen_branch = branch_from_solar_ms_of_day(ms_of_day);
    let is_late_zi = shichen_branch == 0 && ms_of_day >= 82_800_000;

    let mut min_dist_ms = MS_PER_DAY;
    for k in 0..12 {
        let b_ms = (2 * k + 1) * 3_600_000;
        let raw = (ms_of_day - b_ms).abs();
        let wrapped = raw.min(MS_PER_DAY - raw);
        if wrapped < min_dist_ms {
            min_dist_ms = wrapped;
        }
    }
    let seconds_to_shichen_boundary = min_dist_ms / 1000;
    let seconds_to_midnight_boundary = ms_of_day.min(MS_PER_DAY - ms_of_day) / 1000;

    TrueSolarTimeResult {
        instant_unix_ms,
        local_epoch_day,
        true_solar_epoch_day,
        day_offset,
        year: ts_year,
        month: ts_month,
        day: ts_day,
        hour: ts_hour,
        minute: ts_minute,
        second: ts_second,
        formatted_time: format!("{ts_hour:02}:{ts_minute:02}:{ts_second:02}"),
        lon_micro_deg,
        longitude_correction_ms: lon_corr_ms,
        eot_centiseconds,
        eot_ms,
        total_correction_ms,
        shichen_branch,
        shichen_branch_vi: BRANCHES_VI[shichen_branch].to_string(),
        is_late_zi,
        seconds_to_shichen_boundary,
        seconds_to_midnight_boundary,
    }
}

/// Greenwich Mean Sidereal Time in degrees `[0, 360)` via Jean Meeus Ch. 12 (Eq. 12.4).
pub fn gmst_deg(jd_ut1: f64) -> f64 {
    let t = (jd_ut1 - 2_451_545.0) / 36_525.0;
    let theta0 = 280.46061837
        + 360.98564736629 * (jd_ut1 - 2_451_545.0)
        + 0.000387933 * t * t
        - (t * t * t) / 38_710_000.0;
    theta0.rem_euclid(360.0)
}

/// Greenwich Apparent Sidereal Time in degrees `[0, 360)` using Meeus Ch. 22 nutation & obliquity.
pub fn gast_deg(jd_ut1: f64, jd_tt: f64) -> f64 {
    let t = (jd_tt - 2_451_545.0) / 36_525.0;
    let omega = (125.04452 - 1934.136261 * t) * DEG2RAD;
    let l_sun = (280.4665 + 36000.7698 * t) * DEG2RAD;
    let l_moon = (218.3165 + 481267.8813 * t) * DEG2RAD;
    let dpsi_arcsec = -17.20 * omega.sin()
        - 1.32 * (2.0 * l_sun).sin()
        - 0.23 * (2.0 * l_moon).sin()
        + 0.21 * (2.0 * omega).sin();
    let deps_arcsec = 9.20 * omega.cos()
        + 0.57 * (2.0 * l_sun).cos()
        + 0.10 * (2.0 * l_moon).cos()
        - 0.09 * (2.0 * omega).cos();
    let eps0_arcsec = 84_381.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t * t * t;
    let eps_rad = ((eps0_arcsec + deps_arcsec) / 3600.0) * DEG2RAD;
    let eq_equinoxes_deg = (dpsi_arcsec / 3600.0) * eps_rad.cos();
    (gmst_deg(jd_ut1) + eq_equinoxes_deg).rem_euclid(360.0)
}

/// Local Apparent Sidereal Time in degrees `[0, 360)` (`GAST + east longitude`).
pub fn lst_deg(jd_ut1: f64, jd_tt: f64, lon_deg: f64) -> f64 {
    (gast_deg(jd_ut1, jd_tt) + lon_deg).rem_euclid(360.0)
}
