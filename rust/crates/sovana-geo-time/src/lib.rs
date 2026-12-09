//! Pure Rust NASA JPL DE440s ephemeris, VN/CN lunisolar calendar, Meeus True Solar Time,
//! bi-temporal Vietnam GIS (`63 <-> 34`), historical timezones, WGS-84 Vincenty, RFC 8785 JCS SHA-256,
//! and Trạch Nhật electional engine — bit-exact lockstep with TypeScript (`packages/geo-time`) and Python.

pub mod canonical;
pub mod electional;
pub mod ephemeris;
pub mod geo;
pub mod jcs;
pub mod lunar;
pub mod sha256;
pub mod solar_time;
pub mod types;
pub mod tz;
pub mod vincenty;

pub use canonical::normalize_birth_temporal;
pub use electional::{
    ELECTIONAL_MAX_RANGE_DAYS, evaluate_electional_day, find_auspicious_dates,
    normalize_electional_activity,
};
pub use ephemeris::{
    BRANCHES_VI, MS_PER_DAY, SOLAR_TERMS_VI, STEMS_VI, UNIX_EPOCH_JD, civil_from_epoch_day,
    epoch_day_from_civil, floor_div, floor_mod, format_iso_date, get_civil_month_days,
    is_valid_civil_date, js_round, local_epoch_day, local_epoch_day_from_seconds,
};
pub use geo::{GeoIndex, normalize_search_key, strip_accents};
pub use jcs::{canonical_json, canonical_json_value, format_js_f64, sha256_canonical};
pub use lunar::{LunarCache, compute_effective_lunar_month, compute_sexagenary_pillars};
pub use sha256::{Sha256, sha256_bytes_to_hex, sha256_hex};
pub use solar_time::{
    branch_from_solar_ms_of_day, compute_true_solar_time, delta_t_seconds,
    equation_of_time_centiseconds, gast_deg, gmst_deg, longitude_correction_ms, lst_deg,
    meeus_equation_of_time_seconds,
};
pub use types::*;
pub use tz::resolve_historical_timezone;
pub use vincenty::compute_migration_azimuth;

use std::sync::RwLock;

/// Pure in-memory context holding parsed ephemeris, Vietnam GIS, timezone regimes,
/// electional axioms, and a thread-safe lunisolar Sui cache. Zero filesystem I/O.
pub struct GeoTimeContext {
    pub ephemeris: EphemerisTable,
    pub geo: GeoIndex,
    pub tz_regimes: TzRegimesSpec,
    pub electional: ElectionalAxiomSpec,
    lunar_cache: RwLock<LunarCache>,
}

impl GeoTimeContext {
    /// Construct a `GeoTimeContext` directly from raw binary/JSON `&[u8]` buffers.
    pub fn from_bytes(
        ephemeris_bin: &[u8],
        geo_json: &[u8],
        tz_regimes_json: &[u8],
        electional_json: &[u8],
    ) -> Result<Self, String> {
        Ok(Self {
            ephemeris: EphemerisTable::parse(ephemeris_bin)?,
            geo: GeoIndex::from_json_bytes(geo_json)?,
            tz_regimes: TzRegimesSpec::from_json_bytes(tz_regimes_json)?,
            electional: ElectionalAxiomSpec::from_json_bytes(electional_json)?,
            lunar_cache: RwLock::new(LunarCache::new()),
        })
    }

    pub fn list_provinces_34(&self) -> &[ProvincePost2025] {
        self.geo.list_provinces_34()
    }

    pub fn list_provinces_63(&self) -> &[ProvinceLegacy63] {
        self.geo.list_provinces_63()
    }

    pub fn map_63_to_34(&self, code_or_name: &str) -> Result<&ProvincePost2025, String> {
        self.geo.map_63_to_34(code_or_name)
    }

    pub fn map_34_to_63(&self, id_or_name: &str) -> Result<Vec<&ProvinceLegacy63>, String> {
        self.geo.map_34_to_63(id_or_name)
    }

    pub fn resolve_location(&self, query: &LocationQuery) -> Result<ResolvedLocation, String> {
        self.geo.resolve_location(query)
    }

    pub fn resolve_historical_timezone(
        &self,
        query: &TimezoneQuery,
    ) -> Result<TimezoneResolution, String> {
        resolve_historical_timezone(&self.tz_regimes, query)
    }

    pub fn solar_to_lunar(
        &self,
        epoch_day: i64,
        mode: CalendarMode,
        policy: LeapMonthPolicy,
    ) -> Result<LunarDateResult, String> {
        self.solar_to_lunar_with_offset(epoch_day, mode, policy, None)
    }

    pub fn solar_to_lunar_with_offset(
        &self,
        epoch_day: i64,
        mode: CalendarMode,
        policy: LeapMonthPolicy,
        offset_seconds_override: Option<i64>,
    ) -> Result<LunarDateResult, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        cache.solar_to_lunar_with_offset(
            &self.ephemeris,
            epoch_day,
            mode,
            policy,
            offset_seconds_override,
        )
    }

    pub fn lunar_to_solar(
        &self,
        lunar_year: i32,
        lunar_month: u32,
        lunar_day: u32,
        is_leap_month: bool,
        calendar_mode: CalendarMode,
    ) -> Result<SolarDateResult, String> {
        self.lunar_to_solar_with_offset(
            lunar_year,
            lunar_month,
            lunar_day,
            is_leap_month,
            calendar_mode,
            None,
        )
    }

    pub fn lunar_to_solar_with_offset(
        &self,
        lunar_year: i32,
        lunar_month: u32,
        lunar_day: u32,
        is_leap_month: bool,
        calendar_mode: CalendarMode,
        offset_seconds_override: Option<i64>,
    ) -> Result<SolarDateResult, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        cache.lunar_to_solar(
            &self.ephemeris,
            lunar_year,
            lunar_month,
            lunar_day,
            is_leap_month,
            calendar_mode,
            offset_seconds_override,
        )
    }

    pub fn convert_lunar_to_solar(
        &self,
        input: &ConvertLunarToSolarInput,
    ) -> Result<ConvertLunarToSolarResult, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        cache.convert_lunar_to_solar(&self.ephemeris, &self.geo, &self.tz_regimes, input)
    }

    pub fn get_lunar_year_leap_info(
        &self,
        lunar_year: i32,
        calendar_mode: CalendarMode,
    ) -> Result<LunarYearLeapInfo, String> {
        self.get_lunar_year_leap_info_with_offset(lunar_year, calendar_mode, None)
    }

    pub fn get_lunar_year_leap_info_with_offset(
        &self,
        lunar_year: i32,
        calendar_mode: CalendarMode,
        offset_seconds_override: Option<i64>,
    ) -> Result<LunarYearLeapInfo, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        cache.get_lunar_year_leap_info(
            &self.ephemeris,
            lunar_year,
            calendar_mode,
            offset_seconds_override,
        )
    }

    pub fn normalize_birth_temporal(
        &self,
        input: &NormalizeBirthInput,
    ) -> Result<NormalizedBirthTemporal, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        normalize_birth_temporal(
            &self.ephemeris,
            &self.geo,
            &self.tz_regimes,
            &mut cache,
            input,
        )
    }

    pub fn evaluate_electional_day(
        &self,
        input: &EvaluateElectionalDayInput,
    ) -> Result<ElectionalDayResult, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        evaluate_electional_day(
            &self.ephemeris,
            &self.geo,
            &self.tz_regimes,
            &self.electional,
            &mut cache,
            input,
        )
    }

    pub fn find_auspicious_dates(
        &self,
        input: &FindAuspiciousDatesInput,
    ) -> Result<FindAuspiciousDatesResult, String> {
        let mut cache = self
            .lunar_cache
            .write()
            .map_err(|e| format!("LunarCache lock poisoned: {e}"))?;
        find_auspicious_dates(
            &self.ephemeris,
            &self.geo,
            &self.tz_regimes,
            &self.electional,
            &mut cache,
            input,
        )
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
        format!(
            "{{\"branchIndex\":{},\"branchVi\":\"{}\",\"labelVi\":\"{}\",\"stemIndex\":{},\"stemVi\":\"{}\"}}",
            pp.branch_index, pp.branch_vi, pp.label_vi, pp.stem_index, pp.stem_vi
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
        p.late_zi_policy.as_str(),
        fmt_pillar(&p.lunar_year_pillar),
        st,
        fmt_lunar(vn)
    )
}
