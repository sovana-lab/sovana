//! VN/CN lunisolar converter, lunar-to-solar inverse, year leap metadata, and Sexagenary Pillars.

use crate::ephemeris::{
    BRANCHES_VI, MS_PER_DAY, STEMS_VI, civil_from_epoch_day, epoch_day_from_civil, floor_div,
    floor_mod, format_iso_date, local_epoch_day_from_seconds,
};
use crate::geo::GeoIndex;
use crate::types::{
    CalendarMode, ConvertLunarToSolarInput, ConvertLunarToSolarResult, EphemerisTable,
    LateZiPolicy, LeapMonthPolicy, LocationQuery, LunarDateResult, LunarMonthMeta,
    LunarYearLeapInfo, PillarPair, SexagenaryPillars, SolarDateResult, TimezoneQuery,
    TzRegimesSpec,
};
use crate::tz::resolve_historical_timezone;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
struct SuiMonthLabel {
    day_start: i64,
    day_end: i64,
    lunar_year: i32,
    lunar_month: u32,
    is_leap_month: bool,
}

fn get_offset_seconds(calendar_mode: CalendarMode, offset_seconds_override: Option<i64>) -> i64 {
    if let Some(ov) = offset_seconds_override {
        return ov;
    }
    calendar_mode.offset_seconds()
}

/// Map leap month according to `LeapMonthPolicy` matching TS `computeEffectiveLunarMonth`.
#[inline]
pub fn compute_effective_lunar_month(
    lunar_month: u32,
    lunar_day: u32,
    is_leap_month: bool,
    policy: LeapMonthPolicy,
) -> u32 {
    if !is_leap_month {
        return lunar_month;
    }
    match policy {
        LeapMonthPolicy::Keep | LeapMonthPolicy::PrevMonth => lunar_month,
        LeapMonthPolicy::NextMonth => (lunar_month % 12) + 1,
        LeapMonthPolicy::Split15 => {
            if lunar_day <= 15 {
                lunar_month
            } else {
                (lunar_month % 12) + 1
            }
        }
    }
}

/// Cached Sui (Winter-Solstice-to-Winter-Solstice) month assignment table.
#[derive(Debug, Clone, Default)]
pub struct LunarCache {
    sui: HashMap<(i32, i64), Vec<SuiMonthLabel>>,
}

impl LunarCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn find_dong_chi_day(
        eph: &EphemerisTable,
        approx_greg_year: i32,
        offset_seconds: i64,
    ) -> Result<i64, String> {
        let jan1_ms = epoch_day_from_civil(approx_greg_year, 1, 1) * MS_PER_DAY;
        let mut idx = EphemerisTable::upper_bound(&eph.solar_terms, jan1_ms).saturating_sub(1);
        while idx < eph.solar_terms.len() {
            if (eph.first_solar_term_index + idx) % 24 == 18 {
                let d = local_epoch_day_from_seconds(eph.solar_terms[idx], offset_seconds);
                let (y, _, _) = civil_from_epoch_day(d);
                if y == approx_greg_year {
                    return Ok(d);
                }
                if y > approx_greg_year {
                    break;
                }
            }
            idx += 1;
        }
        Err(format!("Dong Chi not found for year {approx_greg_year}"))
    }

    fn find_k11_for_year(
        eph: &EphemerisTable,
        greg_year: i32,
        offset_seconds: i64,
    ) -> Result<usize, String> {
        let dc_day = Self::find_dong_chi_day(eph, greg_year, offset_seconds)?;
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
        Ok(k)
    }

    fn month_has_zhongqi(
        eph: &EphemerisTable,
        day0: i64,
        day1: i64,
        offset_seconds: i64,
    ) -> bool {
        let ms_low = day0 * MS_PER_DAY - offset_seconds * 1000 - MS_PER_DAY;
        let mut idx = EphemerisTable::upper_bound(&eph.solar_terms, ms_low).saturating_sub(1);
        while idx < eph.solar_terms.len() {
            let term_idx = (eph.first_solar_term_index + idx) % 24;
            let t_day = local_epoch_day_from_seconds(eph.solar_terms[idx], offset_seconds);
            if t_day >= day1 {
                break;
            }
            if t_day >= day0 && term_idx.is_multiple_of(2) {
                return true;
            }
            idx += 1;
        }
        false
    }

    fn build_sui_labels(
        &mut self,
        eph: &EphemerisTable,
        y0: i32,
        offset_seconds: i64,
    ) -> Result<&[SuiMonthLabel], String> {
        let key = (y0, offset_seconds);
        if let std::collections::hash_map::Entry::Vacant(e) = self.sui.entry(key) {
            let k_start = Self::find_k11_for_year(eph, y0, offset_seconds)?;
            let k_end = Self::find_k11_for_year(eph, y0 + 1, offset_seconds)?;
            let has_leap = k_end - k_start == 13;
            let mut leap_assigned = false;
            let mut month_num: u32 = 10;
            let mut lunar_year: i32 = y0;
            let mut labels = Vec::with_capacity(k_end - k_start);

            for k in k_start..k_end {
                let day_start = local_epoch_day_from_seconds(eph.new_moons[k], offset_seconds);
                let day_end =
                    local_epoch_day_from_seconds(eph.new_moons[k + 1], offset_seconds) - 1;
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
            e.insert(labels);
        }
        Ok(self.sui.get(&key).expect("sui key inserted"))
    }

    /// Convert civil epoch day (`days since 1970-01-01`) to lunisolar date.
    pub fn solar_to_lunar(
        &mut self,
        eph: &EphemerisTable,
        epoch_day: i64,
        mode: CalendarMode,
        policy: LeapMonthPolicy,
    ) -> LunarDateResult {
        self.solar_to_lunar_with_offset(eph, epoch_day, mode, policy, None)
            .expect("solar_to_lunar within ephemeris bounds")
    }

    /// Fallible solar-to-lunar conversion supporting an explicit timezone offset override.
    pub fn solar_to_lunar_with_offset(
        &mut self,
        eph: &EphemerisTable,
        epoch_day: i64,
        mode: CalendarMode,
        policy: LeapMonthPolicy,
        offset_seconds_override: Option<i64>,
    ) -> Result<LunarDateResult, String> {
        let offset_seconds = get_offset_seconds(mode, offset_seconds_override);
        let (greg_year, _, _) = civil_from_epoch_day(epoch_day);
        let max_sui = eph.end_year - 2;
        let init_sui = (greg_year - 1).clamp(eph.start_year, max_sui);

        let mut target_sui = init_sui;
        {
            let labels = self.build_sui_labels(eph, init_sui, offset_seconds)?;
            let last_end = labels.last().expect("non-empty sui").day_end;
            let first_start = labels.first().expect("non-empty sui").day_start;
            if epoch_day > last_end && init_sui < max_sui {
                target_sui = init_sui + 1;
            } else if epoch_day < first_start && init_sui > eph.start_year {
                target_sui = init_sui - 1;
            }
        }
        let labels = self.build_sui_labels(eph, target_sui, offset_seconds)?;
        for m in labels {
            if epoch_day >= m.day_start && epoch_day <= m.day_end {
                let lunar_day = (epoch_day - m.day_start + 1) as u32;
                let month_length_days = (m.day_end - m.day_start + 1) as u32;
                let effective_lunar_month = compute_effective_lunar_month(
                    m.lunar_month,
                    lunar_day,
                    m.is_leap_month,
                    policy,
                );
                return Ok(LunarDateResult {
                    lunar_year: m.lunar_year,
                    lunar_month: m.lunar_month,
                    lunar_day,
                    is_leap_month: m.is_leap_month,
                    effective_lunar_month,
                    month_length_days,
                    calendar_mode: mode,
                    offset_seconds,
                    leap_month_policy: policy,
                });
            }
        }
        Err(format!("Epoch day {epoch_day} outside lunar Sui bounds"))
    }

    #[allow(clippy::too_many_arguments)]
    fn lunar_to_solar_meta(
        &mut self,
        eph: &EphemerisTable,
        lunar_year: i32,
        lunar_month: u32,
        lunar_day: u32,
        is_leap_month: bool,
        calendar_mode: CalendarMode,
        offset_seconds_override: Option<i64>,
    ) -> Result<(SolarDateResult, u32, i64), String> {
        if !(1..=12).contains(&lunar_month) {
            return Err(format!("Invalid lunar month: {lunar_month}"));
        }
        if !(1..=30).contains(&lunar_day) {
            return Err(format!("Invalid lunar day: {lunar_day}"));
        }
        let sui_year = if lunar_month >= 11 {
            lunar_year
        } else {
            lunar_year - 1
        };
        if sui_year < eph.start_year || sui_year > eph.end_year - 2 {
            return Err(format!(
                "Lunar date {lunar_year}-{lunar_month}-{lunar_day} outside ephemeris bounds"
            ));
        }

        let offset_seconds = get_offset_seconds(calendar_mode, offset_seconds_override);
        let labels = self.build_sui_labels(eph, sui_year, offset_seconds)?;
        let m = labels
            .iter()
            .find(|m| {
                m.lunar_year == lunar_year
                    && m.lunar_month == lunar_month
                    && m.is_leap_month == is_leap_month
            })
            .copied()
            .ok_or_else(|| {
                format!(
                    "Lunar month {lunar_year}-{lunar_month}{} does not exist",
                    if is_leap_month { " (leap)" } else { "" }
                )
            })?;

        let month_length_days = (m.day_end - m.day_start + 1) as u32;
        if lunar_day < 1 || lunar_day > month_length_days {
            return Err(format!(
                "Invalid lunar day {lunar_day} for month length {month_length_days}"
            ));
        }
        let epoch_day = m.day_start + (lunar_day as i64) - 1;
        let (year, month, day) = civil_from_epoch_day(epoch_day);
        Ok((
            SolarDateResult {
                year,
                month,
                day,
                epoch_day,
                iso_date: format_iso_date(year, month, day),
            },
            month_length_days,
            offset_seconds,
        ))
    }

    /// Low-level lunar-to-solar conversion returning civil Gregorian date.
    #[allow(clippy::too_many_arguments)]
    pub fn lunar_to_solar(
        &mut self,
        eph: &EphemerisTable,
        lunar_year: i32,
        lunar_month: u32,
        lunar_day: u32,
        is_leap_month: bool,
        calendar_mode: CalendarMode,
        offset_seconds_override: Option<i64>,
    ) -> Result<SolarDateResult, String> {
        let (solar, _, _) = self.lunar_to_solar_meta(
            eph,
            lunar_year,
            lunar_month,
            lunar_day,
            is_leap_month,
            calendar_mode,
            offset_seconds_override,
        )?;
        Ok(solar)
    }

    /// High-level lunar-to-solar conversion honoring `VN_HISTORICAL` 17th-parallel timezone rules.
    pub fn convert_lunar_to_solar(
        &mut self,
        eph: &EphemerisTable,
        geo: &GeoIndex,
        tz_spec: &TzRegimesSpec,
        input: &ConvertLunarToSolarInput,
    ) -> Result<ConvertLunarToSolarResult, String> {
        let is_leap_month = input.is_leap_month.unwrap_or(false);
        let calendar_mode = input.calendar_mode.unwrap_or(CalendarMode::VnUtc7);

        let effective_lunar_calendar = match calendar_mode {
            CalendarMode::CnUtc8 => CalendarMode::CnUtc8,
            CalendarMode::VnUtc7 => CalendarMode::VnUtc7,
            CalendarMode::VnHistorical => {
                let tentative = match self.lunar_to_solar(
                    eph,
                    input.lunar_year,
                    input.lunar_month,
                    input.lunar_day,
                    is_leap_month,
                    CalendarMode::VnUtc7,
                    input.offset_seconds_override,
                ) {
                    Ok(s) => s,
                    Err(_) => self.lunar_to_solar(
                        eph,
                        input.lunar_year,
                        input.lunar_month,
                        1,
                        false,
                        CalendarMode::VnUtc7,
                        input.offset_seconds_override,
                    )?,
                };
                let loc_query = input
                    .location
                    .clone()
                    .unwrap_or_else(|| LocationQuery::NameOrCode("Hà Nội".to_string()));
                let loc = geo.resolve_location(&loc_query)?;
                let tz = resolve_historical_timezone(
                    tz_spec,
                    &TimezoneQuery {
                        year: tentative.year,
                        month: tentative.month,
                        day: tentative.day,
                        hour: 12,
                        minute: 0,
                        second: None,
                        lat: Some(loc.lat),
                        lon: Some(loc.lon),
                        tz_zone: loc.tz_zone,
                        iana_time_zone: None,
                    },
                )?;
                if !tz.decision_121_cp_lunar && tz.utc_offset_seconds == 28_800 {
                    CalendarMode::CnUtc8
                } else {
                    CalendarMode::VnUtc7
                }
            }
        };

        let (solar, month_length_days, offset_seconds) = self.lunar_to_solar_meta(
            eph,
            input.lunar_year,
            input.lunar_month,
            input.lunar_day,
            is_leap_month,
            effective_lunar_calendar,
            input.offset_seconds_override,
        )?;

        Ok(ConvertLunarToSolarResult {
            year: solar.year,
            month: solar.month,
            day: solar.day,
            epoch_day: solar.epoch_day,
            iso_date: solar.iso_date,
            lunar_year: input.lunar_year,
            lunar_month: input.lunar_month,
            lunar_day: input.lunar_day,
            is_leap_month,
            month_length_days,
            calendar_mode,
            effective_lunar_calendar,
            offset_seconds,
        })
    }

    /// Return all months and leap month index (if any) for a given lunar year.
    pub fn get_lunar_year_leap_info(
        &mut self,
        eph: &EphemerisTable,
        lunar_year: i32,
        calendar_mode: CalendarMode,
        offset_seconds_override: Option<i64>,
    ) -> Result<LunarYearLeapInfo, String> {
        let offset_seconds = get_offset_seconds(calendar_mode, offset_seconds_override);
        let max_sui = eph.end_year - 2;
        let mut collected = Vec::new();
        if lunar_year > eph.start_year && lunar_year - 1 <= max_sui {
            collected.extend_from_slice(self.build_sui_labels(eph, lunar_year - 1, offset_seconds)?);
        }
        if lunar_year >= eph.start_year && lunar_year <= max_sui {
            collected.extend_from_slice(self.build_sui_labels(eph, lunar_year, offset_seconds)?);
        }
        let year_labels: Vec<SuiMonthLabel> = collected
            .into_iter()
            .filter(|m| m.lunar_year == lunar_year)
            .collect();
        if year_labels.is_empty() {
            return Err(format!("Lunar year {lunar_year} outside ephemeris bounds"));
        }

        let mut leap_month = None;
        let months: Vec<LunarMonthMeta> = year_labels
            .into_iter()
            .map(|m| {
                if m.is_leap_month {
                    leap_month = Some(m.lunar_month);
                }
                let (sy, sm, sd) = civil_from_epoch_day(m.day_start);
                let (ey, em, ed) = civil_from_epoch_day(m.day_end);
                LunarMonthMeta {
                    lunar_month: m.lunar_month,
                    is_leap_month: m.is_leap_month,
                    length_days: (m.day_end - m.day_start + 1) as u32,
                    start_iso_date: format_iso_date(sy, sm, sd),
                    end_iso_date: format_iso_date(ey, em, ed),
                }
            })
            .collect();

        Ok(LunarYearLeapInfo {
            lunar_year,
            calendar_mode,
            offset_seconds,
            leap_month,
            months,
        })
    }
}

impl PillarPair {
    /// Construct a `PillarPair` with canonical Vietnamese stem/branch labels.
    #[inline]
    pub fn new(stem_index: i64, branch_index: i64) -> Self {
        let s = floor_mod(stem_index, 10) as usize;
        let b = floor_mod(branch_index, 12) as usize;
        let stem_vi = STEMS_VI[s].to_string();
        let branch_vi = BRANCHES_VI[b].to_string();
        let label_vi = format!("{stem_vi} {branch_vi}");
        Self {
            stem_index: s,
            branch_index: b,
            stem_vi,
            branch_vi,
            label_vi,
        }
    }
}

/// Compute Sexagenary Pillars (Tứ Trụ + Lunar Year Pillar) matching TS `computeSexagenaryPillars`.
pub fn compute_sexagenary_pillars(
    eph: &EphemerisTable,
    instant_unix_ms: i64,
    lunar_year: i32,
    true_solar_epoch_day: i64,
    shichen_branch: usize,
    is_late_zi: bool,
    late_zi_policy: LateZiPolicy,
) -> SexagenaryPillars {
    let lunar_year_pillar = PillarPair::new(lunar_year as i64 - 4, lunar_year as i64 - 4);

    let approx_epoch_day = local_epoch_day_from_seconds(instant_unix_ms, 0);
    let (greg_year, _, _) = civil_from_epoch_day(approx_epoch_day);
    let lap_xuan_ms = eph
        .find_lap_xuan_ms(greg_year)
        .expect("Lap Xuan within ephemeris bounds");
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

    let day_epoch = true_solar_epoch_day
        + if is_late_zi && late_zi_policy == LateZiPolicy::NextDay {
            1
        } else {
            0
        };
    let jdn = day_epoch + 2_440_588;
    let day_idx = floor_mod(jdn + 49, 60);
    let day_pillar = PillarPair::new(day_idx % 10, day_idx % 12);

    let first_hour_stem = (day_pillar.stem_index as i64 % 5) * 2;
    let hour_pillar = PillarPair::new(
        first_hour_stem + shichen_branch as i64,
        shichen_branch as i64,
    );

    SexagenaryPillars {
        lunar_year_pillar,
        bazi_year_pillar,
        bazi_month_pillar,
        day_pillar,
        hour_pillar,
        late_zi_policy,
    }
}
