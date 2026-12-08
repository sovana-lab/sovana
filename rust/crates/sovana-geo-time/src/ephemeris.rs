//! Civil date arithmetic, binary `SVNEPH01` ephemeris parser, and solar term lookup.

use crate::types::{EphemerisTable, SolarTermInfo};
use std::f64::consts::PI;

pub const MS_PER_DAY: i64 = 86_400_000;
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;
pub const DEG2RAD: f64 = PI / 180.0;
pub const RAD2DEG: f64 = 180.0 / PI;

pub const STEMS_VI: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];

pub const BRANCHES_VI: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

pub const SOLAR_TERMS_VI: [&str; 24] = [
    "Xuân Phân", "Thanh Minh", "Cốc Vũ", "Lập Hạ", "Tiểu Mãn", "Mang Chủng",
    "Hạ Chí", "Tiểu Thử", "Đại Thử", "Lập Thu", "Xử Thử", "Bạch Lộ",
    "Thu Phân", "Hàn Lộ", "Sương Giáng", "Lập Đông", "Tiểu Tuyết", "Đại Tuyết",
    "Đông Chí", "Tiểu Hàn", "Đại Hàn", "Lập Xuân", "Vũ Thủy", "Kinh Trập",
];

/// Euclidean floor division (`floor(a / b)`).
#[inline]
pub fn floor_div(a: i64, b: i64) -> i64 {
    a.div_euclid(b)
}

/// Euclidean floor modulo (`((a % b) + |b|) % |b|`).
#[inline]
pub fn floor_mod(a: i64, b: i64) -> i64 {
    a.rem_euclid(b)
}

/// Exact ECMA-262 `Math.round(x)` (rounds half toward `+∞`).
#[inline]
pub fn js_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// Howard Hinnant civil-to-epoch-day algorithm (days since 1970-01-01).
#[inline]
pub fn epoch_day_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of `epoch_day_from_civil`.
#[inline]
pub fn civil_from_epoch_day(z: i64) -> (i32, u32, u32) {
    let z2 = z + 719_468;
    let era = z2.div_euclid(146_097);
    let doe = z2 - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    (y as i32, m as u32, d as u32)
}

/// Format Gregorian date as `YYYY-MM-DD`.
#[inline]
pub fn format_iso_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Number of days in a Gregorian civil month.
pub fn get_civil_month_days(year: i32, month: u32) -> Result<u32, String> {
    if !(1..=12).contains(&month) {
        return Err(format!("Invalid civil year/month: {year}-{month}"));
    }
    if month == 2 {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        return Ok(if leap { 29 } else { 28 });
    }
    Ok(if matches!(month, 4 | 6 | 9 | 11) { 30 } else { 31 })
}

/// Check whether `(year, month, day)` is a valid proleptic Gregorian date.
pub fn is_valid_civil_date(year: i32, month: u32, day: u32) -> bool {
    if !(1..=12).contains(&month) {
        return false;
    }
    match get_civil_month_days(year, month) {
        Ok(max_d) => day >= 1 && day <= max_d,
        Err(_) => false,
    }
}

/// Local epoch day from UTC Unix milliseconds and fixed offset in seconds.
#[inline]
pub fn local_epoch_day_from_seconds(unix_ms: i64, offset_seconds: i64) -> i64 {
    let shifted = (unix_ms as i128) + (offset_seconds as i128) * 1000;
    shifted.div_euclid(MS_PER_DAY as i128) as i64
}

/// Local epoch day from UTC Unix milliseconds and offset in minutes.
#[inline]
pub fn local_epoch_day(unix_ms: i64, offset_minutes: f64) -> i64 {
    local_epoch_day_from_seconds(unix_ms, js_round(offset_minutes * 60.0))
}

impl EphemerisTable {
    /// Parse an `SVNEPH01` binary ephemeris slice (`&[u8]`) without any filesystem I/O.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 32 {
            return Err(format!("Invalid SVNEPH01 buffer length: {}", bytes.len()));
        }
        if &bytes[0..8] != b"SVNEPH01" {
            return Err("Invalid ephemeris magic header".to_string());
        }
        let version = u16::from_le_bytes([bytes[8], bytes[9]]);
        if version != 1 {
            return Err(format!("Unsupported ephemeris version: {version}"));
        }
        let start_year = i16::from_le_bytes([bytes[12], bytes[13]]) as i32;
        let end_year = i16::from_le_bytes([bytes[14], bytes[15]]) as i32;
        let nm_count = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as usize;
        let st_count = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as usize;
        let first_solar_term_index = bytes[24] as usize;
        let time_scale_id = bytes[25];

        let expected = 32 + (nm_count + st_count) * 8;
        if bytes.len() != expected {
            return Err(format!(
                "Truncated ephemeris buffer: got {}, expected {expected}",
                bytes.len()
            ));
        }

        let mut offset = 32;
        let mut new_moons = Vec::with_capacity(nm_count);
        for _ in 0..nm_count {
            new_moons.push(i64::from_le_bytes(
                bytes[offset..offset + 8].try_into().expect("8 bytes"),
            ));
            offset += 8;
        }
        let mut solar_terms = Vec::with_capacity(st_count);
        for _ in 0..st_count {
            solar_terms.push(i64::from_le_bytes(
                bytes[offset..offset + 8].try_into().expect("8 bytes"),
            ));
            offset += 8;
        }

        Ok(Self {
            version,
            start_year,
            end_year,
            first_solar_term_index,
            time_scale_id,
            new_moons,
            solar_terms,
        })
    }

    /// Index of the first element strictly greater than `target`.
    #[inline]
    pub fn upper_bound(arr: &[i64], target: i64) -> usize {
        arr.partition_point(|&v| v <= target)
    }

    /// Return `(index, prev_ms, next_ms)` bracketing `unix_ms`.
    pub fn find_new_moon_bracket(&self, unix_ms: i64) -> Result<(usize, i64, i64), String> {
        let ub = Self::upper_bound(&self.new_moons, unix_ms);
        if ub == 0 || ub >= self.new_moons.len() {
            return Err(format!("Timestamp {unix_ms} outside ephemeris new-moon range"));
        }
        let idx = ub - 1;
        Ok((idx, self.new_moons[idx], self.new_moons[idx + 1]))
    }

    /// Return full `SolarTermInfo` bracketing `instant_unix_ms`.
    pub fn find_solar_term_at(&self, instant_unix_ms: i64) -> Result<SolarTermInfo, String> {
        let ub = Self::upper_bound(&self.solar_terms, instant_unix_ms);
        if ub == 0 || ub >= self.solar_terms.len() {
            return Err(format!(
                "Timestamp {instant_unix_ms} outside ephemeris solar-term range"
            ));
        }
        let idx = ub - 1;
        let term_index = (self.first_solar_term_index + idx) % 24;
        let next_term_index = (term_index + 1) % 24;
        let start_ms = self.solar_terms[idx];
        let next_ms = self.solar_terms[idx + 1];
        let seconds_to_prev_term =
            ((instant_unix_ms as i128 - start_ms as i128).div_euclid(1000)) as i64;
        let seconds_to_next_term =
            ((next_ms as i128 - instant_unix_ms as i128).div_euclid(1000)) as i64;
        Ok(SolarTermInfo {
            index: idx,
            term_index,
            term_name_vi: SOLAR_TERMS_VI[term_index].to_string(),
            is_major_term: term_index.is_multiple_of(2),
            start_ms,
            next_ms,
            next_term_index,
            next_term_name_vi: SOLAR_TERMS_VI[next_term_index].to_string(),
            seconds_to_prev_term,
            seconds_to_next_term,
            min_seconds_to_term_boundary: seconds_to_prev_term.min(seconds_to_next_term),
        })
    }

    /// Fast index-only variant used in tight daily sweeps.
    #[inline]
    pub fn find_solar_term_index(&self, instant_unix_ms: i64) -> usize {
        let idx = Self::upper_bound(&self.solar_terms, instant_unix_ms) - 1;
        (self.first_solar_term_index + idx) % 24
    }

    /// Locate the Unix millisecond timestamp of Lập Xuân (`term_index == 21`) in `greg_year`.
    pub fn find_lap_xuan_ms(&self, greg_year: i32) -> Result<i64, String> {
        let jan1_ms = epoch_day_from_civil(greg_year, 1, 1) * MS_PER_DAY;
        let mut idx = Self::upper_bound(&self.solar_terms, jan1_ms).saturating_sub(1);
        while idx < self.solar_terms.len() {
            if (self.first_solar_term_index + idx) % 24 == 21 {
                return Ok(self.solar_terms[idx]);
            }
            idx += 1;
        }
        Err(format!("Lap Xuan not found for year {greg_year}"))
    }
}
