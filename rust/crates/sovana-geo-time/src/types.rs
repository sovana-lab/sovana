//! Shared typed structures matching `packages/geo-time/src/types.ts` for bit-exact JSON & SHA-256 parity.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Lunisolar calendar standard used for lunar month/day calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CalendarMode {
    #[serde(rename = "VN_UTC7")]
    VnUtc7,
    #[serde(rename = "CN_UTC8")]
    CnUtc8,
    #[serde(rename = "VN_HISTORICAL")]
    VnHistorical,
}

impl CalendarMode {
    pub fn as_str(self) -> &'static str {
        match self {
            CalendarMode::VnUtc7 => "VN_UTC7",
            CalendarMode::CnUtc8 => "CN_UTC8",
            CalendarMode::VnHistorical => "VN_HISTORICAL",
        }
    }

    pub fn offset_seconds(self) -> i64 {
        match self {
            CalendarMode::VnUtc7 => 25_200,
            CalendarMode::CnUtc8 => 28_800,
            CalendarMode::VnHistorical => 25_200,
        }
    }
}

/// Policy controlling how a leap lunar month maps to an effective month number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LeapMonthPolicy {
    #[serde(rename = "keep")]
    Keep,
    #[serde(rename = "split-15")]
    Split15,
    #[serde(rename = "next-month")]
    NextMonth,
    #[serde(rename = "prev-month")]
    PrevMonth,
}

impl LeapMonthPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            LeapMonthPolicy::Keep => "keep",
            LeapMonthPolicy::Split15 => "split-15",
            LeapMonthPolicy::NextMonth => "next-month",
            LeapMonthPolicy::PrevMonth => "prev-month",
        }
    }
}

/// Policy controlling whether Late Tý (23:00–00:00 solar time) advances the day pillar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LateZiPolicy {
    #[serde(rename = "next-day")]
    NextDay,
    #[serde(rename = "current-day")]
    CurrentDay,
}

impl LateZiPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            LateZiPolicy::NextDay => "next-day",
            LateZiPolicy::CurrentDay => "current-day",
        }
    }
}

/// Clock basis controlling whether local civil wall-clock time or Meeus True Solar Time drives shichen/lunar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeMode {
    #[serde(rename = "civil")]
    Civil,
    #[serde(rename = "true-solar")]
    TrueSolar,
}

impl TimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            TimeMode::Civil => "civil",
            TimeMode::TrueSolar => "true-solar",
        }
    }
}

/// Vietnam historical timezone zone separated at the 17th parallel (17.006°N).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VietnamTzZone {
    #[serde(rename = "VN_NORTH_DRV")]
    VnNorthDrv,
    #[serde(rename = "VN_SOUTH_RVN")]
    VnSouthRvn,
}

/// Ephemeris table parsed from `SVNEPH01`.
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

/// Post-2025 34-province/city unit under National Assembly Resolution 202/2025/QH15.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvincePost2025 {
    pub id: String,
    pub name: String,
    pub short_name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub is_merged: bool,
    pub effective_from: String,
    pub merged_from_63_codes: Vec<String>,
    pub merged_from_63_names: Vec<String>,
    pub lat: f64,
    pub lon: f64,
    pub min_lon: f64,
    pub max_lon: f64,
    pub lon_span_deg: f64,
    pub wide_longitude_warning: bool,
    pub tz_zone: VietnamTzZone,
    pub koppen_zone: String,
}

/// Legacy 63-province/city administrative unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvinceLegacy63 {
    pub code: String,
    pub name: String,
    pub short_name: String,
    pub lat: f64,
    pub lon: f64,
    pub min_lon: f64,
    pub max_lon: f64,
    pub tz_zone: VietnamTzZone,
    pub koppen_zone: String,
    pub post_2025_id: String,
    pub post_2025_name: String,
}

/// Legacy district-level unit (~696 districts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistrictLegacy {
    pub code: String,
    pub name: String,
    pub province_63_code: String,
    pub province_63_name: String,
    pub post_2025_id: String,
    pub post_2025_name: String,
    pub lat: f64,
    pub lon: f64,
    pub tz_zone: VietnamTzZone,
    pub koppen_zone: String,
    pub coord_source: String,
}

/// Historical Vietnamese place alias.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalAlias {
    pub name: String,
    pub aliases: Vec<String>,
    pub legacy_63_codes: Vec<String>,
    pub lat: f64,
    pub lon: f64,
    pub note: String,
}

/// Special island or geographic extreme zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialZone {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub lat: f64,
    pub lon: f64,
    pub legacy_63_code: String,
    pub post_2025_id: String,
    pub kind: String,
    pub tz_zone: VietnamTzZone,
    pub koppen_zone: String,
}

/// Bi-temporal Vietnam GIS dataset (`specs/geo/vn_bi_temporal_geo.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoDataset {
    pub schema_version: String,
    pub provinces_post_2025: Vec<ProvincePost2025>,
    pub provinces_legacy_63: Vec<ProvinceLegacy63>,
    pub districts_legacy: Vec<DistrictLegacy>,
    pub historical_aliases: Vec<HistoricalAlias>,
    pub special_zones: Vec<SpecialZone>,
}

/// Single historical timezone interval in Vietnam.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TzRegimeInterval {
    pub id: String,
    pub start_local: String,
    pub end_local: String,
    pub utc_offset_seconds: i64,
    pub utc_offset_label: String,
    pub is_contested_zone: bool,
    pub candidate_offsets_seconds: Vec<i64>,
    pub decision_121_cp_lunar: bool,
    pub historical_note: String,
}

/// Bounding box for Vietnam timezone detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VietnamBoundingBox {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

/// Zone map for `vn_tz_regimes.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TzZonesMap {
    #[serde(rename = "VN_NORTH_DRV")]
    pub vn_north_drv: Vec<TzRegimeInterval>,
    #[serde(rename = "VN_SOUTH_RVN")]
    pub vn_south_rvn: Vec<TzRegimeInterval>,
}

/// Full Vietnam historical timezone regimes dataset (`specs/geo/vn_tz_regimes.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TzRegimesSpec {
    pub schema_version: String,
    pub parallel_17_lat_deg: f64,
    pub vietnam_bounding_box: VietnamBoundingBox,
    pub zones: TzZonesMap,
}

/// Structured query for `resolve_location`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationQueryObject {
    pub code: Option<String>,
    pub name: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// Input accepted by `resolve_location`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LocationQuery {
    NameOrCode(String),
    Object(LocationQueryObject),
}

/// How `resolve_location` matched the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocationMatchedBy {
    #[serde(rename = "special_zone")]
    SpecialZone,
    #[serde(rename = "legacy63")]
    Legacy63,
    #[serde(rename = "post2025")]
    Post2025,
    #[serde(rename = "district")]
    District,
    #[serde(rename = "historical_alias")]
    HistoricalAlias,
    #[serde(rename = "coordinates")]
    Coordinates,
}

/// Resolved location matching TS `ResolvedLocation` field-for-field.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLocation {
    pub matched_by: LocationMatchedBy,
    pub query: String,
    pub canonical_name: String,
    pub province_63_code: Option<String>,
    pub province_63_name: Option<String>,
    pub post_2025_id: Option<String>,
    pub post_2025_name: Option<String>,
    pub district_code: Option<String>,
    pub district_name: Option<String>,
    pub lat_micro_deg: i64,
    pub lon_micro_deg: i64,
    pub lat: f64,
    pub lon: f64,
    pub tz_zone: Option<VietnamTzZone>,
    pub koppen_zone: Option<String>,
    pub wide_longitude_warning: bool,
    pub lon_span_deg: f64,
}

/// Query for `resolve_historical_timezone`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimezoneQuery {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: Option<u32>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub tz_zone: Option<VietnamTzZone>,
    pub iana_time_zone: Option<String>,
}

/// Source used to resolve a timezone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimezoneSource {
    #[serde(rename = "VN_REGIME")]
    VnRegime,
    #[serde(rename = "INTL_IANA")]
    IntlIana,
}

/// Resolved historical timezone matching TS `TimezoneResolution`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimezoneResolution {
    pub source: TimezoneSource,
    pub zone_id: String,
    pub regime_id: String,
    pub utc_offset_seconds: i64,
    pub utc_offset_label: String,
    pub is_contested_zone: bool,
    pub candidate_offsets_seconds: Vec<i64>,
    pub decision_121_cp_lunar: bool,
    pub is_dst_gap_or_fold: bool,
    pub historical_note: String,
}

/// Input to `compute_true_solar_time`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrueSolarTimeInput {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: Option<u32>,
    pub lon: f64,
    pub utc_offset_seconds: i64,
}

/// Result from `compute_true_solar_time`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrueSolarTimeResult {
    pub instant_unix_ms: i64,
    pub local_epoch_day: i64,
    pub true_solar_epoch_day: i64,
    pub day_offset: i64,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub formatted_time: String,
    pub lon_micro_deg: i64,
    pub longitude_correction_ms: i64,
    pub eot_centiseconds: i64,
    pub eot_ms: i64,
    pub total_correction_ms: i64,
    pub shichen_branch: usize,
    pub shichen_branch_vi: String,
    pub is_late_zi: bool,
    pub seconds_to_shichen_boundary: i64,
    pub seconds_to_midnight_boundary: i64,
}

/// Solar term information returned by `find_solar_term_at`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarTermInfo {
    pub index: usize,
    pub term_index: usize,
    pub term_name_vi: String,
    pub is_major_term: bool,
    pub start_ms: i64,
    pub next_ms: i64,
    pub next_term_index: usize,
    pub next_term_name_vi: String,
    pub seconds_to_prev_term: i64,
    pub seconds_to_next_term: i64,
    pub min_seconds_to_term_boundary: i64,
}

/// Result of `solar_to_lunar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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

/// Civil Gregorian date + epoch day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarDateResult {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub epoch_day: i64,
    pub iso_date: String,
}

/// Input for `convert_lunar_to_solar`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertLunarToSolarInput {
    pub lunar_year: i32,
    pub lunar_month: u32,
    pub lunar_day: u32,
    pub is_leap_month: Option<bool>,
    pub calendar_mode: Option<CalendarMode>,
    pub location: Option<LocationQuery>,
    pub offset_seconds_override: Option<i64>,
}

/// Output of `convert_lunar_to_solar`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertLunarToSolarResult {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub epoch_day: i64,
    pub iso_date: String,
    pub lunar_year: i32,
    pub lunar_month: u32,
    pub lunar_day: u32,
    pub is_leap_month: bool,
    pub month_length_days: u32,
    pub calendar_mode: CalendarMode,
    pub effective_lunar_calendar: CalendarMode,
    pub offset_seconds: i64,
}

/// Metadata for a single lunar month.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunarMonthMeta {
    pub lunar_month: u32,
    pub is_leap_month: bool,
    pub length_days: u32,
    pub start_iso_date: String,
    pub end_iso_date: String,
}

/// Full month table and leap month index for a lunar year.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunarYearLeapInfo {
    pub lunar_year: i32,
    pub calendar_mode: CalendarMode,
    pub offset_seconds: i64,
    pub leap_month: Option<u32>,
    pub months: Vec<LunarMonthMeta>,
}

/// Stem/branch pair matching TS `PillarPair`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PillarPair {
    pub stem_index: usize,
    pub branch_index: usize,
    pub stem_vi: String,
    pub branch_vi: String,
    pub label_vi: String,
}

/// Complete sexagenary pillars for year, month, day, and hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SexagenaryPillars {
    pub lunar_year_pillar: PillarPair,
    pub bazi_year_pillar: PillarPair,
    pub bazi_month_pillar: PillarPair,
    pub day_pillar: PillarPair,
    pub hour_pillar: PillarPair,
    pub late_zi_policy: LateZiPolicy,
}

/// WGS-84 Vincenty migration distance & palace sector result.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationAzimuthResult {
    pub distance_meters: i64,
    pub forward_azimuth_milli_deg: i64,
    pub forward_azimuth_deg: f64,
    pub palace_branch: usize,
    pub palace_branch_vi: String,
    pub is_significant_migration: bool,
    pub is_sector_boundary_ambiguous: bool,
    pub min_sector_boundary_milli_deg: i64,
}

/// Uncertainty indicators around hour, solar term, and historical timezone boundaries.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundaryUncertainty {
    pub is_shichen_boundary_ambiguous: bool,
    pub seconds_to_shichen_boundary: i64,
    pub is_solar_term_boundary_ambiguous: bool,
    pub min_seconds_to_term_boundary: i64,
    pub is_contested_timezone: bool,
    pub is_dst_gap_or_fold: bool,
    pub wide_longitude_warning: bool,
    pub is_boundary_ambiguous: bool,
    pub candidate_shichen_branches: Vec<usize>,
}

/// Input to `normalize_birth_temporal`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizeBirthInput {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: Option<u32>,
    pub location: LocationQuery,
    pub iana_time_zone: Option<String>,
    pub calendar_mode: Option<CalendarMode>,
    pub leap_month_policy: Option<LeapMonthPolicy>,
    pub late_zi_policy: Option<LateZiPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_mode: Option<TimeMode>,
    pub migration_destination: Option<LocationQuery>,
}

/// Echo of normalized input configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputEcho {
    pub iso_wall_clock: String,
    pub calendar_mode: CalendarMode,
    pub leap_month_policy: LeapMonthPolicy,
    pub late_zi_policy: LateZiPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_mode: Option<TimeMode>,
}

/// Complete normalized temporal envelope matching TS `NormalizedBirthTemporal`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedBirthTemporal {
    pub schema_version: String,
    pub input_echo: InputEcho,
    pub location: ResolvedLocation,
    pub timezone: TimezoneResolution,
    pub true_solar_time: TrueSolarTimeResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_shichen_branch: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_shichen_branch_vi: Option<String>,
    pub solar_term: SolarTermInfo,
    pub lunar_vn: LunarDateResult,
    pub lunar_cn: LunarDateResult,
    pub lunar_active: LunarDateResult,
    pub pillars: SexagenaryPillars,
    pub uncertainty: BoundaryUncertainty,
    pub migration: Option<MigrationAzimuthResult>,
}

/// Electional auspiciousness rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectionalRating {
    #[serde(rename = "CAT")]
    Cat,
    #[serde(rename = "TRUNG")]
    Trung,
    #[serde(rename = "HUNG")]
    Hung,
}

/// Canonical slug for Trạch Nhật activities.
pub type ElectionalActivity = String;

/// Static spec for one of the 12 Trực (`Kiến..Bế`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalTrucSpec {
    pub index: usize,
    pub id: String,
    pub name_vi: String,
    pub han_zi: String,
    pub rating: ElectionalRating,
    pub base_score_delta: i64,
    pub suitable_activities: Vec<String>,
    pub avoid_activities: Vec<String>,
    pub summary_vi: String,
}

/// Static spec for one of the 28 Tú (`Giác..Chẩn`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalTu28Spec {
    pub index: usize,
    pub name_vi: String,
    pub han_zi: String,
    pub full_name_vi: String,
    pub element_vi: String,
    pub quadrant_vi: String,
    pub rating: ElectionalRating,
    pub base_score_delta: i64,
    pub suitable_activities: Vec<String>,
    pub avoid_activities: Vec<String>,
    pub summary_vi: String,
}

/// Static spec for one of the 12 Hoàng Đạo / Hắc Đạo spirits.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalSpiritSpec {
    pub index: usize,
    pub name_vi: String,
    pub han_zi: String,
    pub is_hoang_dao: bool,
    pub base_score_delta: i64,
}

/// Activity metadata in `electional.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalActivitySpec {
    pub slug: String,
    pub label_vi: String,
    pub taboo_penalty_scale: f64,
}

/// Classical taboo rule tables in `electional.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalTabooRulesSpec {
    pub nguyet_ky_days: Vec<u32>,
    pub tam_nuong_days: Vec<u32>,
    pub sat_chu_by_lunar_month: Vec<usize>,
    pub tho_tu_by_lunar_month: Vec<usize>,
    pub duong_cong_ky_pairs: Vec<[u32; 2]>,
}

/// Full electional axiom specification (`specs/axioms/electional.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalAxiomSpec {
    pub schema_version: String,
    pub classical_sources: Vec<String>,
    pub basis: String,
    pub max_range_days: i64,
    pub base_score: i64,
    pub stem_elements_vi: Vec<String>,
    pub branch_elements_vi: Vec<String>,
    pub element_controls: HashMap<String, String>,
    pub luc_hop_partner: Vec<usize>,
    pub tam_hop_group: Vec<usize>,
    pub thien_at_quy_nhan_by_stem: Vec<Vec<usize>>,
    pub loc_than_by_stem: Vec<usize>,
    pub shichen_time_ranges: Vec<String>,
    pub truc_12: Vec<ElectionalTrucSpec>,
    pub tu_28: Vec<ElectionalTu28Spec>,
    pub hoang_dao_spirits_12: Vec<ElectionalSpiritSpec>,
    pub activities: HashMap<String, ElectionalActivitySpec>,
    pub activity_aliases: HashMap<String, String>,
    pub taboo_rules: ElectionalTabooRulesSpec,
}

/// Optional personal natal profile for personalized Trạch Nhật scoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalPersonalProfile {
    pub natal_year_stem_index: usize,
    pub natal_year_branch_index: usize,
    pub natal_day_stem_index: Option<usize>,
    pub natal_day_branch_index: Option<usize>,
    pub dung_than_element_vi: Option<String>,
    pub hy_than_element_vi: Option<String>,
    pub ky_than_elements_vi: Option<Vec<String>>,
    pub menh_branch_index: Option<usize>,
}

/// Lunar date summary in an electional day output.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalLunarDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub is_leap_month: bool,
    pub label_vi: String,
}

/// 12 Trực output info.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalTrucInfo {
    pub index: usize,
    pub id: String,
    pub name_vi: String,
    pub han_zi: String,
    pub rating: ElectionalRating,
    pub is_nguyet_pha: bool,
    pub summary_vi: String,
}

/// 28 Tú output info.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalTu28Info {
    pub index: usize,
    pub name_vi: String,
    pub han_zi: String,
    pub full_name_vi: String,
    pub element_vi: String,
    pub quadrant_vi: String,
    pub rating: ElectionalRating,
    pub summary_vi: String,
}

/// Hoàng Đạo two-hour slot on an evaluated day.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalHourSlot {
    pub branch_index: usize,
    pub branch_vi: String,
    pub can_chi_vi: String,
    pub time_range: String,
    pub god_vi: String,
    pub is_personal_clash: bool,
}

/// Evaluated Trạch Nhật score & breakdown for one day.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElectionalDayResult {
    pub date: String,
    pub epoch_day: i64,
    pub jdn: i64,
    pub lunar_date: ElectionalLunarDate,
    pub solar_term_vi: String,
    pub can_chi_year: String,
    pub can_chi_month: String,
    pub can_chi_day: String,
    pub day_stem_index: usize,
    pub day_branch_index: usize,
    pub bazi_month_branch_index: usize,
    #[serde(rename = "truc12")]
    pub truc_12: ElectionalTrucInfo,
    #[serde(rename = "tu28")]
    pub tu_28: ElectionalTu28Info,
    pub hoang_dao_day: bool,
    pub hoang_dao_god_index: usize,
    pub hoang_dao_god_vi: String,
    pub hoang_dao_hours: Vec<ElectionalHourSlot>,
    pub taboos: Vec<String>,
    pub score: i64,
    pub tier_vi: String,
    pub clash_reasons: Vec<String>,
    pub auspicious_reasons: Vec<String>,
}

/// Input to `evaluate_electional_day`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateElectionalDayInput {
    pub date: String,
    pub activity: Option<String>,
    pub location: Option<LocationQuery>,
    pub calendar_mode: Option<CalendarMode>,
    pub personal: Option<ElectionalPersonalProfile>,
}

/// Input to `find_auspicious_dates`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindAuspiciousDatesInput {
    pub start_date: String,
    pub end_date: Option<String>,
    pub activity: Option<String>,
    pub location: Option<LocationQuery>,
    pub calendar_mode: Option<CalendarMode>,
    pub top_n: Option<usize>,
    pub personal: Option<ElectionalPersonalProfile>,
}

/// Canonical payload hashed for `FindAuspiciousDatesResult::sha256`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindAuspiciousDatesPayload {
    pub basis: String,
    pub calendar_mode: CalendarMode,
    pub location: String,
    pub start_date: String,
    pub end_date: String,
    pub activity: String,
    pub personalized: bool,
    pub total_days_evaluated: usize,
    pub days: Vec<ElectionalDayResult>,
    pub top_days: Vec<ElectionalDayResult>,
}

/// Complete output of `find_auspicious_dates` including RFC 8785 SHA-256 digest.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindAuspiciousDatesResult {
    pub sha256: String,
    pub basis: String,
    pub calendar_mode: CalendarMode,
    pub location: String,
    pub start_date: String,
    pub end_date: String,
    pub activity: String,
    pub personalized: bool,
    pub total_days_evaluated: usize,
    pub days: Vec<ElectionalDayResult>,
    pub top_days: Vec<ElectionalDayResult>,
}
