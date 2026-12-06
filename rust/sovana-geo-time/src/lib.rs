//! Zero-dependency Pure Rust port of `sovana-geo-time` (Phase 1 of incremental Rust migration).
//! Bit-exact RFC 8785 SHA-256 lockstep with TypeScript (`packages/geo-time`) and Python (`sovana.geo_time`).

use std::collections::HashMap;
use std::f64::consts::PI;

pub const MS_PER_DAY: i64 = 86_400_000;
pub const UNIX_EPOCH_JD: f64 = 2_440_587.5;
const DEG2RAD: f64 = PI / 180.0;
const RAD2DEG: f64 = 180.0 / PI;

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

#[inline]
pub fn floor_div(a: i64, b: i64) -> i64 {
    a.div_euclid(b)
}

#[inline]
pub fn floor_mod(a: i64, b: i64) -> i64 {
    a.rem_euclid(b)
}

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

#[inline]
pub fn local_epoch_day_from_seconds(unix_ms: i64, offset_seconds: i64) -> i64 {
    (unix_ms + offset_seconds * 1000).div_euclid(MS_PER_DAY)
}

#[derive(Debug, Clone)]
pub struct EphemerisTable {
    pub version: u16,
    pub start_year: i32,
    pub end_year: i32,
    pub first_solar_term_index: usize,
    pub time_scale_id: u8,
    pub new_moons: Vec<i64>,
    pub solar_terms: Vec<i64>,
}

impl EphemerisTable {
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
            new_moons.push(i64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap()));
            offset += 8;
        }
        let mut solar_terms = Vec::with_capacity(st_count);
        for _ in 0..st_count {
            solar_terms.push(i64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap()));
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

    #[inline]
    pub fn upper_bound(arr: &[i64], target: i64) -> usize {
        arr.partition_point(|&v| v <= target)
    }

    pub fn find_solar_term_index(&self, instant_unix_ms: i64) -> usize {
        let idx = Self::upper_bound(&self.solar_terms, instant_unix_ms) - 1;
        (self.first_solar_term_index + idx) % 24
    }

    pub fn find_lap_xuan_ms(&self, greg_year: i32) -> i64 {
        let jan1_ms = epoch_day_from_civil(greg_year, 1, 1) * MS_PER_DAY;
        let mut idx = Self::upper_bound(&self.solar_terms, jan1_ms).saturating_sub(1);
        while idx < self.solar_terms.len() {
            if (self.first_solar_term_index + idx) % 24 == 21 {
                return self.solar_terms[idx];
            }
            idx += 1;
        }
        panic!("Lap Xuan not found for year {greg_year}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarMode {
    VnUtc7,
    CnUtc8,
}

impl CalendarMode {
    pub fn as_str(self) -> &'static str {
        match self {
            CalendarMode::VnUtc7 => "VN_UTC7",
            CalendarMode::CnUtc8 => "CN_UTC8",
        }
    }
    pub fn offset_seconds(self) -> i64 {
        match self {
            CalendarMode::VnUtc7 => 25_200,
            CalendarMode::CnUtc8 => 28_800,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeapMonthPolicy {
    Keep,
    Split15,
    NextMonth,
}

impl LeapMonthPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            LeapMonthPolicy::Keep => "keep",
            LeapMonthPolicy::Split15 => "split-15",
            LeapMonthPolicy::NextMonth => "next-month",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SuiMonthLabel {
    day_start: i64,
    day_end: i64,
    lunar_year: i32,
    lunar_month: u32,
    is_leap_month: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct LunarDateResult {
    pub lunar_year: i32,
    pub lunar_month: u32,
    pub lunar_day: u32,
    pub is_leap_month: bool,
    pub effective_lunar_month: u32,
    pub month_length_days: u32,
    pub calendar_mode: CalendarMode,
    pub offset_seconds: i64,
    pub leap_month_policy: LeapMonthPolicy,
}

pub struct LunarCache {
    sui: HashMap<(i32, i64), Vec<SuiMonthLabel>>,
}

impl LunarCache {
    pub fn new() -> Self {
        Self { sui: HashMap::new() }
    }

    fn find_dong_chi_day(eph: &EphemerisTable, approx_greg_year: i32, offset_seconds: i64) -> i64 {
        let jan1_ms = epoch_day_from_civil(approx_greg_year, 1, 1) * MS_PER_DAY;
        let mut idx = EphemerisTable::upper_bound(&eph.solar_terms, jan1_ms).saturating_sub(1);
        while idx < eph.solar_terms.len() {
            if (eph.first_solar_term_index + idx) % 24 == 18 {
                let d = local_epoch_day_from_seconds(eph.solar_terms[idx], offset_seconds);
                let (y, _, _) = civil_from_epoch_day(d);
                if y == approx_greg_year {
                    return d;
                }
                if y > approx_greg_year {
                    break;
                }
            }
            idx += 1;
        }
        panic!("Dong Chi not found for year {approx_greg_year}");
    }

    fn find_k11_for_year(eph: &EphemerisTable, greg_year: i32, offset_seconds: i64) -> usize {
        let dc_day = Self::find_dong_chi_day(eph, greg_year, offset_seconds);
        let dc_ms_est = dc_day * MS_PER_DAY - offset_seconds * 1000 + MS_PER_DAY;
        let mut k = EphemerisTable::upper_bound(&eph.new_moons, dc_ms_est)
            .saturating_sub(1)
            .min(eph.new_moons.len() - 2);
        while k > 0 && local_epoch_day_from_seconds(eph.new_moons[k], offset_seconds) > dc_day {
            k -= 1;
        }
        while k + 1 < eph.new_moons.len()
            && local_epoch_day_from_seconds(eph.new_moons[k + 1], offset_seconds) <= dc_day
        {
            k += 1;
        }
        k
    }

    fn month_has_zhongqi(eph: &EphemerisTable, day0: i64, day1: i64, offset_seconds: i64) -> bool {
        let ms_low = day0 * MS_PER_DAY - offset_seconds * 1000 - MS_PER_DAY;
        let mut idx = EphemerisTable::upper_bound(&eph.solar_terms, ms_low).saturating_sub(1);
        while idx < eph.solar_terms.len() {
            let term_idx = (eph.first_solar_term_index + idx) % 24;
            let t_day = local_epoch_day_from_seconds(eph.solar_terms[idx], offset_seconds);
            if t_day >= day1 {
                break;
            }
            if t_day >= day0 && term_idx % 2 == 0 {
                return true;
            }
            idx += 1;
        }
        false
    }

    fn build_sui_labels(&mut self, eph: &EphemerisTable, y0: i32, offset_seconds: i64) -> &[SuiMonthLabel] {
        let key = (y0, offset_seconds);
        if !self.sui.contains_key(&key) {
            let k_start = Self::find_k11_for_year(eph, y0, offset_seconds);
            let k_end = Self::find_k11_for_year(eph, y0 + 1, offset_seconds);
            let has_leap = k_end - k_start == 13;
            let mut leap_assigned = false;
            let mut month_num: u32 = 10;
            let mut lunar_year: i32 = y0;
            let mut labels = Vec::with_capacity(k_end - k_start);

            for k in k_start..k_end {
                let day_start = local_epoch_day_from_seconds(eph.new_moons[k], offset_seconds);
                let day_end = local_epoch_day_from_seconds(eph.new_moons[k + 1], offset_seconds) - 1;
                let mut is_leap = false;
                if k == k_start {
                    month_num = 11;
                    lunar_year = y0;
                } else if has_leap
                    && !leap_assigned
                    && !Self::month_has_zhongqi(eph, day_start, day_end + 1, offset_seconds)
                {
                    is_leap = true;
                    leap_assigned = true;
                } else {
                    month_num += 1;
                    if month_num > 12 {
                        month_num = 1;
                    }
                    if month_num == 1 {
                        lunar_year = y0 + 1;
                    }
                }
                labels.push(SuiMonthLabel {
                    day_start,
                    day_end,
                    lunar_year,
                    lunar_month: month_num,
                    is_leap_month: is_leap,
                });
            }
            self.sui.insert(key, labels);
        }
        self.sui.get(&key).unwrap()
    }

    pub fn solar_to_lunar(
        &mut self,
        eph: &EphemerisTable,
        epoch_day: i64,
        mode: CalendarMode,
        policy: LeapMonthPolicy,
    ) -> LunarDateResult {
        let offset_seconds = mode.offset_seconds();
        let (greg_year, _, _) = civil_from_epoch_day(epoch_day);
        let max_sui = eph.end_year - 2;
        let init_sui = (greg_year - 1).clamp(eph.start_year, max_sui);

        let mut target_sui = init_sui;
        {
            let labels = self.build_sui_labels(eph, init_sui, offset_seconds);
            let last_end = labels.last().unwrap().day_end;
            let first_start = labels.first().unwrap().day_start;
            if epoch_day > last_end && init_sui + 1 <= max_sui {
                target_sui = init_sui + 1;
            } else if epoch_day < first_start && init_sui - 1 >= eph.start_year {
                target_sui = init_sui - 1;
            }
        }
        let labels = self.build_sui_labels(eph, target_sui, offset_seconds);
        for m in labels {
            if epoch_day >= m.day_start && epoch_day <= m.day_end {
                let lunar_day = (epoch_day - m.day_start + 1) as u32;
                let month_length_days = (m.day_end - m.day_start + 1) as u32;
                let effective_lunar_month = if !m.is_leap_month {
                    m.lunar_month
                } else {
                    match policy {
                        LeapMonthPolicy::Keep => m.lunar_month,
                        LeapMonthPolicy::NextMonth => (m.lunar_month % 12) + 1,
                        LeapMonthPolicy::Split15 => {
                            if lunar_day <= 15 {
                                m.lunar_month
                            } else {
                                (m.lunar_month % 12) + 1
                            }
                        }
                    }
                };
                return LunarDateResult {
                    lunar_year: m.lunar_year,
                    lunar_month: m.lunar_month,
                    lunar_day,
                    is_leap_month: m.is_leap_month,
                    effective_lunar_month,
                    month_length_days,
                    calendar_mode: mode,
                    offset_seconds,
                    leap_month_policy: policy,
                };
            }
        }
        panic!("Epoch day {epoch_day} outside lunar Sui bounds");
    }
}

pub fn delta_t_seconds(y: f64) -> f64 {
    if y < 1900.0 {
        let t = (y - 1860.0) / 100.0;
        return 7.62 + 57.37 * t - 251.75 * t * t + 168.068 * t.powi(3);
    }
    if y < 1920.0 {
        let t = y - 1900.0;
        return -2.79 + 1.494119 * t - 0.0598939 * t.powi(2) + 0.0061966 * t.powi(3) - 0.000197 * t.powi(4);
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

#[inline]
fn js_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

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
    let l_moon_rad = (218.3165 + 481_267.8813 * t) * DEG2RAD;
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

#[inline]
pub fn equation_of_time_centiseconds(unix_ms: i64) -> i64 {
    js_round(meeus_equation_of_time_seconds(unix_ms) * 100.0)
}

#[derive(Debug, Clone, Copy)]
pub struct PillarPair {
    pub stem_index: usize,
    pub branch_index: usize,
}

impl PillarPair {
    #[inline]
    pub fn new(stem_index: i64, branch_index: i64) -> Self {
        Self {
            stem_index: floor_mod(stem_index, 10) as usize,
            branch_index: floor_mod(branch_index, 12) as usize,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SexagenaryPillars {
    pub lunar_year_pillar: PillarPair,
    pub bazi_year_pillar: PillarPair,
    pub bazi_month_pillar: PillarPair,
    pub day_pillar: PillarPair,
    pub hour_pillar: PillarPair,
    pub late_zi_policy: &'static str,
}

pub fn compute_sexagenary_pillars(
    eph: &EphemerisTable,
    instant_unix_ms: i64,
    lunar_year: i32,
    true_solar_epoch_day: i64,
    shichen_branch: i64,
    is_late_zi: bool,
    late_zi_policy: &'static str,
) -> SexagenaryPillars {
    let lunar_year_pillar = PillarPair::new(lunar_year as i64 - 4, lunar_year as i64 - 4);

    let approx_epoch_day = local_epoch_day_from_seconds(instant_unix_ms, 0);
    let (greg_year, _, _) = civil_from_epoch_day(approx_epoch_day);
    let lap_xuan_ms = eph.find_lap_xuan_ms(greg_year);
    let bazi_year = if instant_unix_ms < lap_xuan_ms {
        greg_year - 1
    } else {
        greg_year
    };
    let bazi_year_pillar = PillarPair::new(bazi_year as i64 - 4, bazi_year as i64 - 4);

    let term_idx = eph.find_solar_term_index(instant_unix_ms) as i64;
    let bazi_month_branch = floor_mod(floor_div(floor_mod(term_idx - 21, 24), 2) + 2, 12);
    let first_month_stem = ((bazi_year_pillar.stem_index as i64 % 5) * 2 + 2) % 10;
    let bazi_month_stem = (first_month_stem + floor_mod(bazi_month_branch - 2, 12)) % 10;
    let bazi_month_pillar = PillarPair::new(bazi_month_stem, bazi_month_branch);

    let day_epoch = true_solar_epoch_day + if is_late_zi && late_zi_policy == "next-day" { 1 } else { 0 };
    let jdn = day_epoch + 2_440_588;
    let day_idx = floor_mod(jdn + 49, 60);
    let day_pillar = PillarPair::new(day_idx % 10, day_idx % 12);

    let first_hour_stem = (day_pillar.stem_index as i64 % 5) * 2;
    let hour_pillar = PillarPair::new(first_hour_stem + shichen_branch, shichen_branch);

    SexagenaryPillars {
        lunar_year_pillar,
        bazi_year_pillar,
        bazi_month_pillar,
        day_pillar,
        hour_pillar,
        late_zi_policy,
    }
}

/// Pure-Rust FIPS 180-4 SHA-256 (zero dependencies).
pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.h, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: &[u8; 64] = data[..64].try_into().unwrap();
            Self::compress(&mut self.h, block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let mut pad = [0u8; 64];
            pad[..64 - self.buf_len].fill(0);
            let n = 64 - self.buf_len;
            self.update(&pad[..n]);
        }
        let zeros = 56 - self.buf_len;
        if zeros > 0 {
            self.update(&vec![0u8; zeros]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut out = String::with_capacity(64);
        for word in self.h {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

/// Format daily sweep record in exact RFC 8785 Canonical JSON key order matching TS `verify_lockstep.mjs`.
pub fn canonical_daily_sweep_record(
    d: i64,
    vn: &LunarDateResult,
    cn: &LunarDateResult,
    st: usize,
    eot: i64,
    p: &SexagenaryPillars,
) -> String {
    fn fmt_lunar(l: &LunarDateResult) -> String {
        format!(
            "{{\"calendarMode\":\"{}\",\"effectiveLunarMonth\":{},\"isLeapMonth\":{},\"leapMonthPolicy\":\"{}\",\"lunarDay\":{},\"lunarMonth\":{},\"lunarYear\":{},\"monthLengthDays\":{},\"offsetSeconds\":{}}}",
            l.calendar_mode.as_str(),
            l.effective_lunar_month,
            l.is_leap_month,
            l.leap_month_policy.as_str(),
            l.lunar_day,
            l.lunar_month,
            l.lunar_year,
            l.month_length_days,
            l.offset_seconds
        )
    }
    fn fmt_pillar(pp: &PillarPair) -> String {
        let s_vi = STEMS_VI[pp.stem_index];
        let b_vi = BRANCHES_VI[pp.branch_index];
        format!(
            "{{\"branchIndex\":{},\"branchVi\":\"{}\",\"labelVi\":\"{} {}\",\"stemIndex\":{},\"stemVi\":\"{}\"}}",
            pp.branch_index, b_vi, s_vi, b_vi, pp.stem_index, s_vi
        )
    }
    format!(
        "{{\"cn\":{},\"d\":{},\"eot\":{},\"p\":{{\"baziMonthPillar\":{},\"baziYearPillar\":{},\"dayPillar\":{},\"hourPillar\":{},\"lateZiPolicy\":\"{}\",\"lunarYearPillar\":{}}},\"st\":{},\"vn\":{}}}",
        fmt_lunar(cn),
        d,
        eot,
        fmt_pillar(&p.bazi_month_pillar),
        fmt_pillar(&p.bazi_year_pillar),
        fmt_pillar(&p.day_pillar),
        fmt_pillar(&p.hour_pillar),
        p.late_zi_policy,
        fmt_pillar(&p.lunar_year_pillar),
        st,
        fmt_lunar(vn)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::Instant;

    #[test]
    fn daily_sweep_73414_matches_ts_python_golden_sha256() {
        let eph_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../specs/ephemeris/ephemeris_1900_2100.bin");
        let bytes = std::fs::read(&eph_path).expect("read ephemeris_1900_2100.bin");
        let eph = EphemerisTable::parse(&bytes).expect("parse SVNEPH01");
        let mut cache = LunarCache::new();

        let start_day = epoch_day_from_civil(1900, 1, 1);
        let end_day = epoch_day_from_civil(2100, 12, 31);
        assert_eq!(end_day - start_day + 1, 73_414);

        let t0 = Instant::now();
        let mut agg = Sha256::new();
        for d in start_day..=end_day {
            let noon_ms = d * MS_PER_DAY + 43_200_000;
            let vn_l = cache.solar_to_lunar(&eph, d, CalendarMode::VnUtc7, LeapMonthPolicy::Split15);
            let cn_l = cache.solar_to_lunar(&eph, d, CalendarMode::CnUtc8, LeapMonthPolicy::Split15);
            let st = eph.find_solar_term_index(noon_ms);
            let eot = equation_of_time_centiseconds(noon_ms);
            let pillars = compute_sexagenary_pillars(
                &eph,
                noon_ms,
                vn_l.lunar_year,
                d,
                6,
                false,
                "next-day",
            );
            let json = canonical_daily_sweep_record(d, &vn_l, &cn_l, st, eot, &pillars);
            let mut h = Sha256::new();
            h.update(json.as_bytes());
            let hex = h.finalize_hex();
            agg.update(hex.as_bytes());
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let root = agg.finalize_hex();
        println!("Rust 73,414-day daily sweep elapsed: {elapsed_ms:.2} ms | SHA-256: {root}");
        assert_eq!(
            root,
            "5ac0f49b6819749e271625f4463d5b3a9d9de3264c6cd3ca3227aea372f3c51d",
            "Rust daily sweep SHA-256 must match TS & Python golden manifest bit-for-bit"
        );
    }
}
