//! Time scales, ISO-8601 UTC parsing, Julian Date conversion, ΔT (Espenak & Meeus),
//! and IAU 2006 Earth Rotation Angle / GMST / GAST / LST calculations.

use crate::EphemerisError;

/// Julian Date of J2000.0 epoch (2000-01-01 12:00:00 TT).
pub const JD_J2000: f64 = 2_451_545.0;
/// Julian days per Julian century.
pub const DAYS_PER_CENTURY: f64 = 36_525.0;
/// SI seconds per Julian day.
pub const SEC_PER_DAY: f64 = 86_400.0;

/// Normalize an angle in degrees into `[0.0, 360.0)`.
#[inline]
pub fn normalize_deg(deg: f64) -> f64 {
    let r = deg.rem_euclid(360.0);
    if r >= 360.0 { 0.0 } else { r }
}

/// Wrap angular difference into `(-180.0, 180.0]`.
#[inline]
pub fn wrap_deg_signed(deg: f64) -> f64 {
    let r = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if r <= -180.0 { 180.0 } else { r }
}

/// Convert a Gregorian calendar date and fractional day (`day_frac` in `[0.0, 1.0)`) to Julian Date.
///
/// Uses Jean Meeus *Astronomical Algorithms* (Ch. 7) valid across proleptic Gregorian dates.
pub fn calendar_to_jd(year: i32, month: u32, day: u32, day_frac: f64) -> f64 {
    let mut y = i64::from(year);
    let mut m = i64::from(month);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = y.div_euclid(100);
    let b = 2 - a + a.div_euclid(4);
    let term_y = ((365.25 * (y + 4716) as f64).floor()) as i64;
    let term_m = ((30.6001 * (m + 1) as f64).floor()) as i64;
    (term_y + term_m + i64::from(day) + b) as f64 + day_frac - 1524.5
}

/// Parse an ISO-8601 date or timestamp (`YYYY-MM-DD`, `YYYY-MM-DDTHH:MM:SS(.frac)(Z|±HH:MM)`)
/// to Julian Date in UT1/UTC.
pub fn parse_utc_iso_to_jd_ut(iso: &str) -> Result<f64, EphemerisError> {
    let s = iso.trim();
    if s.len() < 10 {
        return Err(EphemerisError::InvalidDateTime(format!(
            "ISO timestamp too short: {iso}"
        )));
    }

    let (date_part, rest) = match s.find(['T', 't', ' ']) {
        Some(idx) => (&s[..idx], Some(&s[idx + 1..])),
        None => (s, None),
    };

    let mut date_iter = date_part.split('-');
    let year: i32 = date_iter
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad year in {iso}")))?;
    let month: u32 = date_iter
        .next()
        .and_then(|v| v.parse().ok())
        .filter(|&m| (1..=12).contains(&m))
        .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad month in {iso}")))?;
    let day: u32 = date_iter
        .next()
        .and_then(|v| v.parse().ok())
        .filter(|&d| (1..=31).contains(&d))
        .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad day in {iso}")))?;
    if date_iter.next().is_some() {
        return Err(EphemerisError::InvalidDateTime(format!(
            "extra date segments in {iso}"
        )));
    }

    let (hour, minute, second, offset_seconds) = match rest {
        None | Some("") => (0u32, 0u32, 0.0_f64, 0i64),
        Some(time_raw) => parse_time_and_tz(time_raw, iso)?,
    };

    let total_day_sec =
        f64::from(hour) * 3600.0 + f64::from(minute) * 60.0 + second - (offset_seconds as f64);
    let day_frac = total_day_sec / SEC_PER_DAY;
    Ok(calendar_to_jd(year, month, day, day_frac))
}

fn parse_time_and_tz(raw: &str, full_iso: &str) -> Result<(u32, u32, f64, i64), EphemerisError> {
    let (time_str, offset_seconds) = if let Some(stripped) =
        raw.strip_suffix('Z').or_else(|| raw.strip_suffix('z'))
    {
        (stripped, 0i64)
    } else if let Some(tz_pos) = raw.rfind(['+', '-']) {
        let tz_part = &raw[tz_pos..];
        let sign: i64 = if tz_part.starts_with('-') { -1 } else { 1 };
        let body = &tz_part[1..];
        let (hh_str, mm_str) = body
            .split_once(':')
            .unwrap_or_else(|| if body.len() == 4 { (&body[..2], &body[2..]) } else { (body, "0") });
        let tz_h: i64 = hh_str
            .parse()
            .ok()
            .filter(|&h| (0..=23).contains(&h))
            .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad tz hour in {full_iso}")))?;
        let tz_m: i64 = mm_str
            .parse()
            .ok()
            .filter(|&m| (0..=59).contains(&m))
            .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad tz min in {full_iso}")))?;
        (&raw[..tz_pos], sign * (tz_h * 3600 + tz_m * 60))
    } else {
        (raw, 0i64)
    };

    let mut parts = time_str.split(':');
    let hour: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .filter(|&h| h <= 23)
        .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad hour in {full_iso}")))?;
    let minute: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .filter(|&m| m <= 59)
        .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad minute in {full_iso}")))?;
    let second: f64 = match parts.next() {
        Some(sec_str) => sec_str
            .parse()
            .ok()
            .filter(|&v: &f64| v.is_finite() && (0.0..=60.0).contains(&v))
            .ok_or_else(|| EphemerisError::InvalidDateTime(format!("bad second in {full_iso}")))?,
        None => 0.0,
    };
    if parts.next().is_some() {
        return Err(EphemerisError::InvalidDateTime(format!(
            "extra time segments in {full_iso}"
        )));
    }
    Ok((hour, minute, second, offset_seconds))
}

/// Espenak & Meeus polynomial approximations for `Delta-T = TT - UT1` in seconds.
///
/// Matches `ephemeris_compiler/verify_jpl_sweep.py` verbatim over 1900..2150 and provides
/// smooth piecewise coverage from -500..2150 plus quadratic extrapolation outside.
pub fn delta_t_seconds(decimal_year: f64) -> f64 {
    let y = decimal_year;
    if y < -500.0 {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    } else if y < 500.0 {
        let u = y / 100.0;
        10_583.6
            - 1_014.41 * u
            + 33.783_11 * u.powi(2)
            - 5.952_053 * u.powi(3)
            - 0.179_845_2 * u.powi(4)
            + 0.022_174_192 * u.powi(5)
            + 0.009_031_652_1 * u.powi(6)
    } else if y < 1600.0 {
        let u = (y - 1000.0) / 100.0;
        1_574.2
            - 556.01 * u
            + 71.234_72 * u.powi(2)
            + 0.319_781 * u.powi(3)
            - 0.850_346_3 * u.powi(4)
            - 0.005_050_998 * u.powi(5)
            + 0.008_357_207_3 * u.powi(6)
    } else if y < 1700.0 {
        let t = y - 1600.0;
        120.0 - 0.9808 * t - 0.015_32 * t.powi(2) + t.powi(3) / 7129.0
    } else if y < 1800.0 {
        let t = y - 1700.0;
        8.83 + 0.1603 * t - 0.005_928_5 * t.powi(2) + 0.000_133_36 * t.powi(3) - t.powi(4) / 1_174_000.0
    } else if y < 1860.0 {
        let t = y - 1800.0;
        13.72
            - 0.332_447 * t
            + 0.006_861_2 * t.powi(2)
            + 0.004_111_6 * t.powi(3)
            - 0.000_374_36 * t.powi(4)
            + 0.000_012_127_2 * t.powi(5)
            - 0.000_000_169_9 * t.powi(6)
            + 0.000_000_000_875 * t.powi(7)
    } else if y < 1900.0 {
        let t = (y - 1860.0) / 100.0;
        7.62 + 57.37 * t - 251.75 * t * t + 168.068 * t.powi(3)
    } else if y < 1920.0 {
        let t = y - 1900.0;
        -2.79 + 1.494_119 * t - 0.059_893_9 * t.powi(2) + 0.006_196_6 * t.powi(3) - 0.000_197 * t.powi(4)
    } else if y < 1941.0 {
        let t = y - 1920.0;
        21.20 + 0.844_93 * t - 0.076_100 * t.powi(2) + 0.002_093_6 * t.powi(3)
    } else if y < 1961.0 {
        let t = y - 1950.0;
        29.07 + 0.407 * t - t.powi(2) / 233.0 + t.powi(3) / 2547.0
    } else if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + 1.067 * t - t.powi(2) / 260.0 - t.powi(3) / 718.0
    } else if y < 2005.0 {
        let t = y - 2000.0;
        63.86
            + 0.3345 * t
            - 0.060_374 * t.powi(2)
            + 0.001_727_5 * t.powi(3)
            + 0.000_651_814 * t.powi(4)
            + 0.000_023_735_99 * t.powi(5)
    } else if y < 2050.0 {
        let t = y - 2000.0;
        62.92 + 0.322_17 * t + 0.005_589 * t.powi(2)
    } else if y <= 2150.0 {
        let t = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * t.powi(2) - 0.5628 * (2150.0 - y)
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    }
}

/// Convert `jd_ut` to `(jd_tt, delta_t_seconds)`.
#[inline]
pub fn jd_ut_to_jd_tt(jd_ut: f64) -> (f64, f64) {
    let approx_year = 2000.0 + (jd_ut - JD_J2000) / 365.2425;
    let dt_sec = delta_t_seconds(approx_year);
    (jd_ut + dt_sec / SEC_PER_DAY, dt_sec)
}

/// Greenwich Mean Sidereal Time (degrees in `[0, 360)`) per IAU 2006 (Capitaine et al. 2003).
pub fn gmst_deg(jd_ut: f64, jd_tt: f64) -> f64 {
    let du = jd_ut - JD_J2000;
    let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;
    let era_rev = (0.779_057_273_264_0 + 1.002_737_811_911_354_5 * du).rem_euclid(1.0);
    let era_deg = era_rev * 360.0;
    let gmst_as = 0.014_506
        + (4_612.156_534
            + (1.391_581_7 + (-0.000_000_44 + (-0.000_029_956 - 0.000_000_036_8 * t) * t) * t) * t)
            * t;
    normalize_deg(era_deg + gmst_as / 3600.0)
}

/// Greenwich Apparent Sidereal Time (degrees in `[0, 360)`).
#[inline]
pub fn gast_deg(gmst_deg_val: f64, dpsi_rad: f64, eps_mean_rad: f64) -> f64 {
    normalize_deg(gmst_deg_val + (dpsi_rad * eps_mean_rad.cos()).to_degrees())
}

/// Local Apparent Sidereal Time (degrees in `[0, 360)`) for east-positive longitude in degrees.
#[inline]
pub fn lst_deg(gast_deg_val: f64, longitude_deg: f64) -> f64 {
    normalize_deg(gast_deg_val + longitude_deg)
}
