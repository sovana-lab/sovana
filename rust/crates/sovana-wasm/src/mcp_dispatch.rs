//! Pure Rust engine core backing `sovana-mcp`: spec discovery & loading from disk,
//! parameter validation, and execution of all 9 deterministic East MCP tools with
//! exact RFC 8785 JCS SHA-256 digests matching `packages/mcp/src/tools.ts`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sovana_east::{
    CompileChartInput, Gender, GengSihuaVariant, LiuyaoFocusRelative, MultiLayerSihuaOptions,
    NhamSihuaVariant, ZiweiPalaceTuHoaClass, ZiweiSilo, ZiweiSongTuHoaKind,
};
use sovana_geo_time::{
    BRANCHES_VI, CalendarMode, ConvertLunarToSolarInput, ElectionalPersonalProfile,
    FindAuspiciousDatesInput, LateZiPolicy, LeapMonthPolicy, LocationQuery, LocationQueryObject,
    NormalizeBirthInput, TimeMode, is_valid_civil_date, js_round, sha256_canonical,
};
use sovana_solver::{
    BirthTimeCertaintyMode, BirthTimeWindow, CreateRectificationSessionOptions, HopBanMode,
    HopBanOptions, compute_expert_palace_scores,
};
use sovana_west::{
    JyotishChartRequest, NatalRequest, SynastryRequest, TransitsRequest,
    cast_western_natal as west_cast_natal, compile_jyotish_chart as west_compile_jyotish_chart,
    compute_profections as west_compute_profections, compute_synastry as west_compute_synastry,
    compute_transits as west_compute_transits,
};
use std::collections::{HashMap, HashSet};

use crate::core::SovanaEngineCore;

pub const MCP_TOOL_DEFINITIONS_JSON: &str = include_str!("mcp_tools_schema.json");

fn validate_non_empty_clean_str(val: &str, name: &str) -> Result<String, String> {
    if val.chars().any(|c| (c as u32) < 32 || (c as u32) == 127) {
        return Err(format!("Field '{name}' contains forbidden control characters"));
    }
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err(format!("Field '{name}' must be a non-empty string"));
    }
    Ok(trimmed.to_string())
}

fn validate_range_i64(val: i64, name: &str, min: i64, max: i64) -> Result<i64, String> {
    if val < min || val > max {
        return Err(format!("Field '{name}' must be an integer in [{min}, {max}], got {val}"));
    }
    Ok(val)
}

fn parse_gender(s: &str) -> Result<Gender, String> {
    match s {
        "male" => Ok(Gender::Male),
        "female" => Ok(Gender::Female),
        other => Err(format!("Field 'gender' must be \"male\" or \"female\", got {other}")),
    }
}

fn parse_calendar_mode(s: Option<&str>) -> Result<CalendarMode, String> {
    match s {
        None | Some("VN_HISTORICAL") => Ok(CalendarMode::VnHistorical),
        Some("VN_UTC7") => Ok(CalendarMode::VnUtc7),
        Some("CN_UTC8") => Ok(CalendarMode::CnUtc8),
        Some(other) => Err(format!("Invalid calendarMode: {other}")),
    }
}

fn parse_leap_policy(s: Option<&str>) -> Result<LeapMonthPolicy, String> {
    match s {
        None | Some("keep") => Ok(LeapMonthPolicy::Keep),
        Some("split-15") => Ok(LeapMonthPolicy::Split15),
        Some("next-month") => Ok(LeapMonthPolicy::NextMonth),
        Some("prev-month") => Ok(LeapMonthPolicy::PrevMonth),
        Some(other) => Err(format!("Invalid leapMonthPolicy: {other}")),
    }
}

fn parse_late_zi_policy(s: Option<&str>) -> Result<LateZiPolicy, String> {
    match s {
        None | Some("next-day") => Ok(LateZiPolicy::NextDay),
        Some("current-day") => Ok(LateZiPolicy::CurrentDay),
        Some(other) => Err(format!("Invalid lateZiPolicy: {other}")),
    }
}

fn parse_time_mode(s: Option<&str>) -> Result<Option<TimeMode>, String> {
    match s {
        None => Ok(None),
        Some("civil") => Ok(Some(TimeMode::Civil)),
        Some("true-solar") => Ok(Some(TimeMode::TrueSolar)),
        Some(other) => Err(format!("Invalid timeMode: {other}")),
    }
}

fn parse_silo(s: Option<&str>) -> Result<ZiweiSilo, String> {
    match s {
        None | Some("nam-phai") => Ok(ZiweiSilo::NamPhai),
        Some("toan-thu") => Ok(ZiweiSilo::ToanThu),
        Some("bac-phai-phi-tinh") => Ok(ZiweiSilo::BacPhaiPhiTinh),
        Some(other) => Err(format!("Invalid silo: {other}")),
    }
}

fn parse_geng_variant(s: Option<&str>) -> Result<GengSihuaVariant, String> {
    match s {
        None | Some("default") => Ok(GengSihuaVariant::Default),
        Some("duong-vu-am-dong") => Ok(GengSihuaVariant::DuongVuAmDong),
        Some("duong-vu-dong-am") => Ok(GengSihuaVariant::DuongVuDongAm),
        Some("duong-vu-phu-dong") => Ok(GengSihuaVariant::DuongVuPhuDong),
        Some("duong-vu-phu-tuong") => Ok(GengSihuaVariant::DuongVuPhuTuong),
        Some("duong-vu-dong-tuong") => Ok(GengSihuaVariant::DuongVuDongTuong),
        Some(other) => Err(format!("Invalid gengVariant: {other}")),
    }
}

fn parse_nham_variant(s: Option<&str>) -> Result<NhamSihuaVariant, String> {
    match s {
        None | Some("default") => Ok(NhamSihuaVariant::Default),
        Some("luong-tu-ta-vu") => Ok(NhamSihuaVariant::LuongTuTaVu),
        Some("luong-tu-phu-vu") => Ok(NhamSihuaVariant::LuongTuPhuVu),
        Some(other) => Err(format!("Invalid nhamVariant: {other}")),
    }
}

fn parse_focus_relative(s: Option<&str>) -> Result<Option<LiuyaoFocusRelative>, String> {
    match s {
        None => Ok(None),
        Some("Phụ Mẫu") => Ok(Some(LiuyaoFocusRelative::PhuMau)),
        Some("Huynh Đệ") => Ok(Some(LiuyaoFocusRelative::HuynhDe)),
        Some("Tử Tôn") => Ok(Some(LiuyaoFocusRelative::TuTon)),
        Some("Thê Tài") => Ok(Some(LiuyaoFocusRelative::TheTai)),
        Some("Quan Quỷ") => Ok(Some(LiuyaoFocusRelative::QuanQuy)),
        Some("Thế") => Ok(Some(LiuyaoFocusRelative::The)),
        Some("Ứng") => Ok(Some(LiuyaoFocusRelative::Ung)),
        Some(other) => Err(format!("Invalid focusRelative: {other}")),
    }
}

fn parse_certainty_mode(s: Option<&str>) -> Result<BirthTimeCertaintyMode, String> {
    match s {
        None | Some("UNKNOWN") => Ok(BirthTimeCertaintyMode::Unknown),
        Some("TIME_WINDOW") => Ok(BirthTimeCertaintyMode::TimeWindow),
        Some("EXACT_TIME") => Ok(BirthTimeCertaintyMode::ExactTime),
        Some(other) => Err(format!("Invalid certaintyMode: {other}")),
    }
}

fn parse_time_window(s: Option<&str>) -> Result<Option<BirthTimeWindow>, String> {
    match s {
        None => Ok(None),
        Some("SANG") => Ok(Some(BirthTimeWindow::Sang)),
        Some("TRUA") => Ok(Some(BirthTimeWindow::Trua)),
        Some("CHIEU") => Ok(Some(BirthTimeWindow::Chieu)),
        Some("TOI") => Ok(Some(BirthTimeWindow::Toi)),
        Some("DEM") => Ok(Some(BirthTimeWindow::Dem)),
        Some(other) => Err(format!("Invalid birthTimeWindow: {other}")),
    }
}

fn validate_civil_date_str(year: i32, month: u32, day: u32) -> Result<(), String> {
    if !is_valid_civil_date(year, month, day) {
        return Err(format!(
            "Invalid Gregorian civil date: {year:04}-{month:02}-{day:02}"
        ));
    }
    Ok(())
}

// ---------- Tool Input Structs ----------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolveVietnamLocationParams {
    /// Province/district/city name, GSO code, or historical alias (e.g. "Sài Gòn", "Huế", "Hà Nội").
    pub query: Option<String>,
    /// Optional WGS-84 latitude when resolving by coordinates.
    pub lat: Option<f64>,
    /// Optional WGS-84 longitude when resolving by coordinates.
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConvertVietnamCalendarParams {
    /// Conversion direction: "solar_to_lunar" (default) or "lunar_to_solar".
    pub mode: Option<String>,
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: Option<i64>,
    pub minute: Option<i64>,
    pub second: Option<i64>,
    pub is_leap_month: Option<bool>,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub leap_month_policy: Option<String>,
    pub late_zi_policy: Option<String>,
    pub time_mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompileZiweiChartParams {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
    pub silo: Option<String>,
    pub target_year: Option<i64>,
    pub include_patterns: Option<bool>,
    pub include_multi_layer_sihua: Option<bool>,
    pub include_dinh_tap_cuc: Option<bool>,
    pub geng_variant: Option<String>,
    pub nham_variant: Option<String>,
    pub inquiry_day_stem_index: Option<i64>,
    pub inquiry_hour_branch: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompileBaziChartParams {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
    pub target_year: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CastIchingHexagramParams {
    pub now_ms: Option<i64>,
    pub location: Option<String>,
    pub lines: Option<Vec<i64>>,
    pub focus_relative: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CastQimenChartParams {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub second: Option<i64>,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
    pub late_zi_policy: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HopBanPersonParams {
    pub label: Option<String>,
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompareChartsHopBanParams {
    #[serde(rename = "personA")]
    pub person_a: HopBanPersonParams,
    #[serde(rename = "personB")]
    pub person_b: HopBanPersonParams,
    pub mode: Option<String>,
    pub silo: Option<String>,
    pub target_year: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElectionalBirthParams {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FindAuspiciousDatesParams {
    pub start_date: String,
    pub end_date: Option<String>,
    pub activity: Option<String>,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    #[serde(rename = "topN")]
    pub top_n: Option<i64>,
    pub birth: Option<ElectionalBirthParams>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SweepPastYearsParams {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: Option<i64>,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
    pub silo: Option<String>,
    pub years: Option<Vec<i64>>,
    pub from_year: Option<i64>,
    pub to_year: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RectifyAnswerItemParams {
    pub question_id: String,
    pub answer: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RectifyBirthHourParams {
    pub mode: Option<String>,
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub gender: String,
    pub location: Option<String>,
    pub calendar_mode: Option<String>,
    pub time_mode: Option<String>,
    pub certainty_mode: Option<String>,
    pub birth_time_window: Option<String>,
    pub center_branch: Option<i64>,
    pub ambiguous_branches: Option<Vec<i64>>,
    pub age: Option<i64>,
    pub max_questions: Option<i64>,
    pub answers: Option<Vec<RectifyAnswerItemParams>>,
}

struct PersonInput {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: Option<i64>,
    gender: String,
    location: Option<String>,
    calendar_mode: Option<String>,
    time_mode: Option<String>,
}

impl SovanaEngineCore {
    fn compile_person(
        &self,
        p: PersonInput,
        target_year: Option<i32>,
        include_bac_phai_phi_tinh: bool,
    ) -> Result<(sovana_geo_time::NormalizedBirthTemporal, sovana_east::ChartIR), String> {
        let year = validate_range_i64(p.year, "year", 1900, 2100)? as i32;
        let month = validate_range_i64(p.month, "month", 1, 12)? as u32;
        let day = validate_range_i64(p.day, "day", 1, 31)? as u32;
        validate_civil_date_str(year, month, day)?;
        let hour = validate_range_i64(p.hour, "hour", 0, 23)? as u32;
        let minute = validate_range_i64(p.minute.unwrap_or(0), "minute", 0, 59)? as u32;
        let gender = parse_gender(&p.gender)?;
        let location = match p.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let calendar_mode = parse_calendar_mode(p.calendar_mode.as_deref())?;
        let time_mode = parse_time_mode(p.time_mode.as_deref())?;

        let temporal = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second: Some(0),
            location: LocationQuery::NameOrCode(location),
            iana_time_zone: None,
            calendar_mode: Some(calendar_mode),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode,
            migration_destination: None,
        })?;
        let chart = self.east.compile_chart_ir(
            &self.geo,
            &CompileChartInput {
                temporal: &temporal,
                gender,
                target_year,
                liuyao_lines: None,
                liuyao_focus_relative: None,
                cast_mai_hoa: false,
                include_bac_phai_phi_tinh,
            },
        )?;
        Ok((temporal, chart))
    }

    pub fn mcp_resolve_vietnam_location(
        &self,
        params: ResolveVietnamLocationParams,
    ) -> Result<Value, String> {
        if let Some(ref q) = params.query {
            validate_non_empty_clean_str(q, "query")?;
        }
        let query = if params.lat.is_some() || params.lon.is_some() {
            let (Some(lat), Some(lon)) = (params.lat, params.lon) else {
                return Err("Fields \"lat\" and \"lon\" must both be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])".to_string());
            };
            if !lat.is_finite()
                || !lon.is_finite()
                || !(-90.0..=90.0).contains(&lat)
                || !(-180.0..=180.0).contains(&lon)
            {
                return Err("Fields \"lat\" and \"lon\" must both be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])".to_string());
            }
            LocationQuery::Object(LocationQueryObject {
                code: None,
                name: None,
                lat: Some(lat),
                lon: Some(lon),
            })
        } else if let Some(ref q) = params.query {
            LocationQuery::NameOrCode(q.trim().to_string())
        } else {
            return Err("Provide either non-empty string \"query\" or finite numeric \"lat\" & \"lon\"".to_string());
        };

        let resolved = self.geo.resolve_location(&query)?;
        let mapped_34 = match resolved.province_63_code.as_deref() {
            Some(code) => Some(self.geo.map_63_to_34(code)?),
            None => None,
        };
        let mapped_63: Vec<Value> = match resolved.post_2025_id.as_deref() {
            Some(id) => self
                .geo
                .map_34_to_63(id)?
                .into_iter()
                .map(|p| json!({ "code": p.code, "name": p.name }))
                .collect(),
            None => Vec::new(),
        };

        Ok(json!({
            "resolved": resolved,
            "post2025Province": mapped_34,
            "mergedFromLegacy63": mapped_63,
        }))
    }

    pub fn mcp_convert_vietnam_calendar(
        &self,
        params: ConvertVietnamCalendarParams,
    ) -> Result<Value, String> {
        let mode = match params.mode.as_deref() {
            None | Some("solar_to_lunar") => "solar_to_lunar",
            Some("lunar_to_solar") => "lunar_to_solar",
            Some(other) => return Err(format!("Invalid conversion mode: {other}")),
        };
        let calendar_mode = parse_calendar_mode(params.calendar_mode.as_deref())?;
        let location = match params.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let hour = validate_range_i64(params.hour.unwrap_or(12), "hour", 0, 23)? as u32;
        let minute = validate_range_i64(params.minute.unwrap_or(0), "minute", 0, 59)? as u32;
        let second = validate_range_i64(params.second.unwrap_or(0), "second", 0, 59)? as u32;
        let is_leap_month = params.is_leap_month.unwrap_or(false);
        let leap_month_policy = parse_leap_policy(params.leap_month_policy.as_deref())?;
        let late_zi_policy = parse_late_zi_policy(params.late_zi_policy.as_deref())?;
        let time_mode = parse_time_mode(params.time_mode.as_deref())?;

        if mode == "lunar_to_solar" {
            let lunar_year = validate_range_i64(params.year, "year", 1900, 2100)? as i32;
            let lunar_month = validate_range_i64(params.month, "month", 1, 12)? as u32;
            let lunar_day = validate_range_i64(params.day, "day", 1, 30)? as u32;
            let solar = self.geo.convert_lunar_to_solar(&ConvertLunarToSolarInput {
                lunar_year,
                lunar_month,
                lunar_day,
                is_leap_month: Some(is_leap_month),
                calendar_mode: Some(calendar_mode),
                location: Some(LocationQuery::NameOrCode(location)),
                offset_seconds_override: None,
            })?;
            return Ok(json!({ "mode": mode, "solar": solar }));
        }

        let year = validate_range_i64(params.year, "year", 1900, 2100)? as i32;
        let month = validate_range_i64(params.month, "month", 1, 12)? as u32;
        let day = validate_range_i64(params.day, "day", 1, 31)? as u32;
        validate_civil_date_str(year, month, day)?;

        let temporal = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second: Some(second),
            location: LocationQuery::NameOrCode(location),
            iana_time_zone: None,
            calendar_mode: Some(calendar_mode),
            leap_month_policy: Some(leap_month_policy),
            late_zi_policy: Some(late_zi_policy),
            time_mode,
            migration_destination: None,
        })?;

        let is_lunar_divergent_vn_cn = temporal.lunar_vn.lunar_year != temporal.lunar_cn.lunar_year
            || temporal.lunar_vn.lunar_month != temporal.lunar_cn.lunar_month
            || temporal.lunar_vn.lunar_day != temporal.lunar_cn.lunar_day
            || temporal.lunar_vn.is_leap_month != temporal.lunar_cn.is_leap_month;
        let sha256 = sha256_canonical(&temporal)?;

        Ok(json!({
            "mode": mode,
            "isLunarDivergentVnCn": is_lunar_divergent_vn_cn,
            "sha256": sha256,
            "temporal": temporal,
        }))
    }

    pub fn mcp_compile_ziwei_chart(&self, params: CompileZiweiChartParams) -> Result<Value, String> {
        let target_year = params
            .target_year
            .map(|y| validate_range_i64(y, "targetYear", 1900, 2100).map(|v| v as i32))
            .transpose()?;
        let silo_arg = params.silo.as_deref().unwrap_or("nam-phai");
        if !matches!(
            silo_arg,
            "nam-phai" | "toan-thu" | "bac-phai-phi-tinh" | "both" | "all"
        ) {
            return Err(format!("Invalid silo: {silo_arg}"));
        }
        let need_bac_phai = matches!(silo_arg, "bac-phai-phi-tinh" | "all");

        let geng_variant = parse_geng_variant(params.geng_variant.as_deref())?;
        let nham_variant = parse_nham_variant(params.nham_variant.as_deref())?;
        let inquiry_day_stem_index = params
            .inquiry_day_stem_index
            .map(|x| validate_range_i64(x, "inquiryDayStemIndex", 0, 9))
            .transpose()?;
        let inquiry_hour_branch = params
            .inquiry_hour_branch
            .map(|x| validate_range_i64(x, "inquiryHourBranch", 0, 11))
            .transpose()?;
        if inquiry_hour_branch.is_some() && inquiry_day_stem_index.is_none() {
            return Err("Field \"inquiryHourBranch\" requires \"inquiryDayStemIndex\"".to_string());
        }

        let (temporal, chart) = self.compile_person(
            PersonInput {
                year: params.year,
                month: params.month,
                day: params.day,
                hour: params.hour,
                minute: params.minute,
                gender: params.gender,
                location: params.location,
                calendar_mode: params.calendar_mode,
                time_mode: params.time_mode,
            },
            target_year,
            need_bac_phai,
        )?;

        let include_patterns = params.include_patterns.unwrap_or(true);
        let include_multi_layer_sihua = params.include_multi_layer_sihua.unwrap_or(need_bac_phai);
        let include_dinh_tap_cuc = params.include_dinh_tap_cuc.unwrap_or(need_bac_phai);

        let primary = match silo_arg {
            "toan-thu" => &chart.ziwei_toan_thu,
            "bac-phai-phi-tinh" => chart
                .ziwei_bac_phai_phi_tinh
                .as_ref()
                .expect("included bac phai"),
            _ => &chart.ziwei_nam_phai,
        };
        let sihua_target = if need_bac_phai {
            chart
                .ziwei_bac_phai_phi_tinh
                .as_ref()
                .expect("included bac phai")
        } else {
            primary
        };

        let palace_scores = compute_expert_palace_scores(primary);
        let sum_scores: i64 = palace_scores.iter().map(|p| p.score).sum();
        let overall_palace_score = js_round(sum_scores as f64 / palace_scores.len() as f64);
        let chart_sha256 = sha256_canonical(&chart)?;

        let ziwei_val = match silo_arg {
            "both" => json!({
                "namPhai": chart.ziwei_nam_phai,
                "toanThu": chart.ziwei_toan_thu,
            }),
            "all" => json!({
                "namPhai": chart.ziwei_nam_phai,
                "toanThu": chart.ziwei_toan_thu,
                "bacPhaiPhiTinh": chart.ziwei_bac_phai_phi_tinh,
            }),
            _ => serde_json::to_value(primary).map_err(|e| e.to_string())?,
        };

        let mut out = Map::new();
        out.insert("schemaVersion".to_string(), json!(chart.schema_version));
        out.insert("chartSha256".to_string(), json!(chart_sha256));
        out.insert("gender".to_string(), serde_json::to_value(chart.gender).unwrap());
        out.insert("temporal".to_string(), serde_json::to_value(&temporal).unwrap());
        out.insert(
            "empiricalForks".to_string(),
            serde_json::to_value(&chart.empirical_forks).unwrap(),
        );
        out.insert("ziwei".to_string(), ziwei_val);
        out.insert(
            "palaceScores".to_string(),
            serde_json::to_value(&palace_scores).unwrap(),
        );
        out.insert("overallPalaceScore".to_string(), json!(overall_palace_score));

        if include_patterns {
            let structured = self.east.detect_structured_patterns(primary);
            out.insert(
                "structuredPatterns".to_string(),
                serde_json::to_value(structured).unwrap(),
            );
        }
        if include_dinh_tap_cuc {
            let dt = self.east.detect_dinh_tap_cuc(
                sihua_target,
                temporal.lunar_active.lunar_year,
                target_year,
            );
            out.insert(
                "dinhTapCuc".to_string(),
                serde_json::to_value(dt).unwrap(),
            );
        }
        if include_multi_layer_sihua {
            let ml = self.east.analyze_ziwei_multi_layer_sihua(
                sihua_target,
                &temporal,
                Some(&MultiLayerSihuaOptions {
                    geng_variant: Some(geng_variant),
                    nham_variant: Some(nham_variant),
                    target_year,
                    inquiry_day_stem_index,
                    inquiry_hour_branch,
                }),
            );
            let tu_hoa_palaces: Vec<Value> = ml
                .tu_hoa_by_branch
                .iter()
                .filter(|p| p.tu_hoa_class != ZiweiPalaceTuHoaClass::None)
                .map(|p| {
                    let song_str = match p.song_tu_hoa_kind {
                        ZiweiSongTuHoaKind::None => "NONE",
                        ZiweiSongTuHoaKind::SongLyTam => "SONG_LY_TAM",
                        ZiweiSongTuHoaKind::SongHuongTam => "SONG_HUONG_TAM",
                        ZiweiSongTuHoaKind::LyTamVaHuongTam => "LY_TAM_VA_HUONG_TAM",
                    };
                    json!({
                        "palaceName": p.palace_name,
                        "branchVi": p.branch_vi,
                        "tuHoaClass": p.tu_hoa_class,
                        "hasSongTuHoa": p.has_song_tu_hoa,
                        "songTuHoaKind": song_str,
                        "lyTamCount": p.self_transforms.len(),
                        "huongTamCount": p.centripetal_transforms.len(),
                    })
                })
                .collect();
            let xung_menh_flights: Vec<String> = ml
                .outbound_phi_tinh_by_branch
                .iter()
                .flatten()
                .filter(|f| f.is_xung_menh)
                .map(|f| {
                    let tr_json = serde_json::to_value(f.transform).unwrap();
                    let tr_str = tr_json.as_str().unwrap_or("");
                    format!(
                        "{} ({}) phi {} ({}) → {}",
                        f.from_palace_name, f.from_stem_vi, tr_str, f.star_name, f.target_palace_name
                    )
                })
                .collect();
            let nhap_kho_flights: Vec<Value> = ml
                .outbound_phi_tinh_by_branch
                .iter()
                .flatten()
                .filter(|f| f.is_nhap_kho)
                .map(|f| {
                    json!({
                        "fromPalaceName": f.from_palace_name,
                        "transform": f.transform,
                        "starName": f.star_name,
                        "targetPalaceName": f.target_palace_name,
                        "nhapKhoKind": f.nhap_kho_kind,
                        "isKhoLeaking": f.is_kho_leaking,
                    })
                })
                .collect();
            let summary = json!({
                "silo": ml.silo,
                "laiNhanCung": {
                    "primaryPalaceName": ml.lai_nhan_cung.primary_palace_name,
                    "primaryBranchVi": ml.lai_nhan_cung.primary_branch_vi,
                    "stemVi": ml.lai_nhan_cung.stem_vi,
                    "palaceGroup": ml.lai_nhan_cung.palace_group,
                    "isTuHoaOnLaiNhan": ml.lai_nhan_cung.is_tu_hoa_on_lai_nhan,
                    "tuHoaClass": ml.lai_nhan_cung.tu_hoa_class,
                    "summaryVi": ml.lai_nhan_cung.the_dung.summary_vi,
                },
                "tuHoaPalaces": tu_hoa_palaces,
                "xungMenhFlights": xung_menh_flights,
                "nhapKhoFlights": nhap_kho_flights,
            });
            out.insert(
                "multiLayerSihua".to_string(),
                serde_json::to_value(&ml).unwrap(),
            );
            out.insert("phiTinhSummary".to_string(), summary);
        }

        Ok(Value::Object(out))
    }

    pub fn mcp_compile_bazi_chart(&self, params: CompileBaziChartParams) -> Result<Value, String> {
        let target_year = params
            .target_year
            .map(|y| validate_range_i64(y, "targetYear", 1900, 2100).map(|v| v as i32))
            .transpose()?;
        let (temporal, chart) = self.compile_person(
            PersonInput {
                year: params.year,
                month: params.month,
                day: params.day,
                hour: params.hour,
                minute: params.minute,
                gender: params.gender,
                location: params.location,
                calendar_mode: params.calendar_mode,
                time_mode: params.time_mode,
            },
            target_year,
            false,
        )?;
        let bazi_sha256 = sha256_canonical(&chart.bazi)?;
        Ok(json!({
            "schemaVersion": chart.schema_version,
            "baziSha256": bazi_sha256,
            "gender": chart.gender,
            "temporal": temporal,
            "bazi": chart.bazi,
        }))
    }

    pub fn mcp_cast_iching_hexagram(&self, params: CastIchingHexagramParams) -> Result<Value, String> {
        let location = match params.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let now_ms = match params.now_ms {
            Some(ms) => validate_range_i64(ms, "nowMs", -2_208_988_800_000, 4_133_980_800_000)?,
            None => return Err("Field 'nowMs' must be supplied by host runtime".to_string()),
        };
        let focus_relative = parse_focus_relative(params.focus_relative.as_deref())?;
        let lines = match params.lines {
            Some(raw_lines) => {
                if raw_lines.len() != 6 {
                    return Err("Field \"lines\" must be an array of exactly 6 integers from {6, 7, 8, 9}".to_string());
                }
                let mut parsed = Vec::with_capacity(6);
                for v in raw_lines {
                    if !matches!(v, 6..=9) {
                        return Err(format!("Invalid coin line value: {v} (expected 6, 7, 8, or 9)"));
                    }
                    parsed.push(v as u8);
                }
                Some(parsed)
            }
            None => None,
        };

        let divination = self.east.cast_divination_at_instant(
            &self.geo,
            &sovana_east::CastDivinationInput {
                now_ms,
                location: Some(LocationQuery::NameOrCode(location)),
                calendar_mode: None,
                lines,
                focus_relative,
            },
        )?;
        let sha256 = sha256_canonical(&divination)?;
        Ok(json!({
            "sha256": sha256,
            "divination": divination,
        }))
    }

    pub fn mcp_compare_charts_hopban(
        &self,
        params: CompareChartsHopBanParams,
    ) -> Result<Value, String> {
        let requested_mode = match params.mode.as_deref() {
            None | Some("ALL") => None,
            Some("HON_NHAN") => Some(HopBanMode::HonNhan),
            Some("HOP_TAC") => Some(HopBanMode::HopTac),
            Some("CHA_ME_CON_CAI") => Some(HopBanMode::ChaMeConCai),
            Some(other) => {
                return Err(format!(
                    "Invalid mode: {other} (expected HON_NHAN, HOP_TAC, CHA_ME_CON_CAI, or ALL)"
                ));
            }
        };
        let target_year = params
            .target_year
            .map(|y| validate_range_i64(y, "targetYear", 1900, 2100).map(|v| v as i32))
            .transpose()?;
        let silo = parse_silo(params.silo.as_deref())?;
        let need_bp = silo == ZiweiSilo::BacPhaiPhiTinh;

        let label_a = match params.person_a.label {
            Some(ref s) => validate_non_empty_clean_str(s, "personA.label")?,
            None => "Person A".to_string(),
        };
        let label_b = match params.person_b.label {
            Some(ref s) => validate_non_empty_clean_str(s, "personB.label")?,
            None => "Person B".to_string(),
        };

        let (_, chart_a) = self.compile_person(
            PersonInput {
                year: params.person_a.year,
                month: params.person_a.month,
                day: params.person_a.day,
                hour: params.person_a.hour,
                minute: params.person_a.minute,
                gender: params.person_a.gender,
                location: params.person_a.location,
                calendar_mode: params.person_a.calendar_mode,
                time_mode: params.person_a.time_mode,
            },
            target_year,
            need_bp,
        )?;
        let (_, chart_b) = self.compile_person(
            PersonInput {
                year: params.person_b.year,
                month: params.person_b.month,
                day: params.person_b.day,
                hour: params.person_b.hour,
                minute: params.person_b.minute,
                gender: params.person_b.gender,
                location: params.person_b.location,
                calendar_mode: params.person_b.calendar_mode,
                time_mode: params.person_b.time_mode,
            },
            target_year,
            need_bp,
        )?;

        let report = self.solver.evaluate_hop_ban(
            &self.east,
            &chart_a,
            &chart_b,
            Some(&HopBanOptions {
                silo: Some(silo),
                target_year,
                label_a: Some(&label_a),
                label_b: Some(&label_b),
            }),
        )?;
        let sha256 = sha256_canonical(&report)?;

        if params.mode.is_none() {
            return Ok(json!({ "sha256": sha256, "report": report }));
        }
        match requested_mode {
            None => Ok(json!({ "sha256": sha256, "mode": "ALL", "report": report })),
            Some(m) => {
                let active_eval = match m {
                    HopBanMode::HonNhan => &report.hon_nhan,
                    HopBanMode::HopTac => &report.hop_tac,
                    HopBanMode::ChaMeConCai => &report.cha_me_con_cai,
                };
                Ok(json!({
                    "sha256": sha256,
                    "mode": m,
                    "activeEvaluation": active_eval,
                    "report": report,
                }))
            }
        }
    }

    pub fn mcp_find_auspicious_dates(
        &self,
        params: FindAuspiciousDatesParams,
    ) -> Result<Value, String> {
        let start_date = validate_non_empty_clean_str(&params.start_date, "startDate")?;
        if let Some(ref e) = params.end_date {
            if e.chars().any(|c| (c as u32) < 32 || (c as u32) == 127) {
                return Err("Field \"endDate\" contains forbidden control characters".to_string());
            }
        }
        if let Some(ref a) = params.activity {
            if a.chars().any(|c| (c as u32) < 32 || (c as u32) == 127) {
                return Err("Field \"activity\" contains forbidden control characters".to_string());
            }
        }
        let location = match params.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let calendar_mode = parse_calendar_mode(params.calendar_mode.as_deref())?;
        let top_n = validate_range_i64(params.top_n.unwrap_or(5), "topN", 1, 31)? as usize;

        let mut personal: Option<ElectionalPersonalProfile> = None;
        let mut personal_profile: Option<Value> = None;
        if let Some(b) = params.birth {
            let (temporal, chart) = self.compile_person(
                PersonInput {
                    year: b.year,
                    month: b.month,
                    day: b.day,
                    hour: b.hour,
                    minute: b.minute,
                    gender: b.gender,
                    location: b.location,
                    calendar_mode: b.calendar_mode,
                    time_mode: b.time_mode,
                },
                None,
                false,
            )?;
            let syn = &chart.bazi.dung_than_synthesis;
            personal = Some(ElectionalPersonalProfile {
                natal_year_stem_index: temporal.pillars.bazi_year_pillar.stem_index,
                natal_year_branch_index: temporal.pillars.bazi_year_pillar.branch_index,
                natal_day_stem_index: Some(temporal.pillars.day_pillar.stem_index),
                natal_day_branch_index: Some(temporal.pillars.day_pillar.branch_index),
                dung_than_element_vi: Some(syn.dung_than_element_vi.clone()),
                hy_than_element_vi: Some(syn.hy_than_element_vi.clone()),
                ky_than_elements_vi: Some(syn.ky_than_elements_vi.clone()),
                menh_branch_index: Some(chart.ziwei_nam_phai.menh_branch),
            });
            personal_profile = Some(json!({
                "natalYearCanChi": temporal.pillars.bazi_year_pillar.label_vi,
                "natalDayCanChi": temporal.pillars.day_pillar.label_vi,
                "dayMasterVi": format!("{} ({})", chart.bazi.day_master_stem_vi, chart.bazi.day_master_element_vi),
                "dungThanElementVi": syn.dung_than_element_vi,
                "hyThanElementVi": syn.hy_than_element_vi,
                "kyThanElementsVi": syn.ky_than_elements_vi,
                "menhBranchVi": chart.ziwei_nam_phai.palaces[chart.ziwei_nam_phai.menh_branch].branch_vi,
            }));
        }

        let res = self.geo.find_auspicious_dates(&FindAuspiciousDatesInput {
            start_date,
            end_date: params.end_date,
            activity: params.activity,
            location: Some(LocationQuery::NameOrCode(location)),
            calendar_mode: Some(calendar_mode),
            top_n: Some(top_n),
            personal,
        })?;

        let mut val = serde_json::to_value(&res).map_err(|e| e.to_string())?;
        if let (Some(profile), Value::Object(obj)) = (personal_profile, &mut val) {
            obj.insert("personalProfile".to_string(), profile);
        }
        Ok(val)
    }

    pub fn mcp_sweep_past_years(&self, params: SweepPastYearsParams) -> Result<Value, String> {
        let silo = parse_silo(params.silo.as_deref())?;
        let need_bp = silo == ZiweiSilo::BacPhaiPhiTinh;

        let target_years = match (&params.years, params.from_year, params.to_year) {
            (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                return Err("Provide either \"years\" OR \"fromYear\"/\"toYear\", not both".to_string());
            }
            (None, None, None) => {
                return Err("Provide either \"years\" (1..15 years) or both \"fromYear\" and \"toYear\"".to_string());
            }
            (Some(raw_years), None, None) => {
                if raw_years.is_empty() || raw_years.len() > 15 {
                    return Err("Field \"years\" must be a non-empty array of 1..15 integer years".to_string());
                }
                let mut uniq = HashSet::new();
                for &y in raw_years {
                    uniq.insert(validate_range_i64(y, "years", 1900, 2100)? as i32);
                }
                let mut sorted: Vec<i32> = uniq.into_iter().collect();
                sorted.sort_unstable();
                sorted
            }
            (None, Some(f), Some(t)) => {
                let from_y = validate_range_i64(f, "fromYear", 1900, 2100)? as i32;
                let to_y = validate_range_i64(t, "toYear", 1900, 2100)? as i32;
                if from_y > to_y {
                    return Err(format!("Field \"fromYear\" ({from_y}) must be <= \"toYear\" ({to_y})"));
                }
                if to_y - from_y + 1 > 15 {
                    return Err(format!("Year range {from_y}..{to_y} exceeds maximum span of 15 years"));
                }
                (from_y..=to_y).collect()
            }
            _ => {
                return Err("Fields \"fromYear\" and \"toYear\" must both be provided together".to_string());
            }
        };

        let (temporal, base_chart) = self.compile_person(
            PersonInput {
                year: params.year,
                month: params.month,
                day: params.day,
                hour: params.hour,
                minute: params.minute,
                gender: params.gender,
                location: params.location,
                calendar_mode: params.calendar_mode,
                time_mode: params.time_mode,
            },
            None,
            need_bp,
        )?;
        let chart_sha256 = sha256_canonical(&base_chart)?;
        let natal_sheet = match silo {
            ZiweiSilo::ToanThu => &base_chart.ziwei_toan_thu,
            ZiweiSilo::BacPhaiPhiTinh => base_chart.ziwei_bac_phai_phi_tinh.as_ref().unwrap(),
            ZiweiSilo::NamPhai => &base_chart.ziwei_nam_phai,
        };

        let mut year_rows = Vec::with_capacity(target_years.len());
        for target_year in target_years {
            let year_chart = self.east.compile_chart_ir(
                &self.geo,
                &CompileChartInput {
                    temporal: &temporal,
                    gender: base_chart.gender,
                    target_year: Some(target_year),
                    liuyao_lines: None,
                    liuyao_focus_relative: None,
                    cast_mai_hoa: false,
                    include_bac_phai_phi_tinh: need_bp,
                },
            )?;
            let sheet = match silo {
                ZiweiSilo::ToanThu => &year_chart.ziwei_toan_thu,
                ZiweiSilo::BacPhaiPhiTinh => year_chart.ziwei_bac_phai_phi_tinh.as_ref().unwrap(),
                ZiweiSilo::NamPhai => &year_chart.ziwei_nam_phai,
            };
            let ln = sheet.luu_nien.as_ref().expect("target_year present");
            let dh_pal = ln.active_dai_han_palace_branch.and_then(|b| sheet.palaces.get(b));
            let ln_pal = &sheet.palaces[ln.luu_nien_palace_branch];
            let th_pal = &sheet.palaces[ln.tieu_han_palace_branch];

            let mut scores = compute_expert_palace_scores(sheet);
            scores.retain(|p| p.annual_delta.abs() >= 2);
            scores.sort_by(|a, b| {
                b.annual_delta
                    .abs()
                    .cmp(&a.annual_delta.abs())
                    .then_with(|| a.branch_index.cmp(&b.branch_index))
            });
            let top_annual_shifts: Vec<Value> = scores
                .iter()
                .map(|p| {
                    json!({
                        "palaceName": p.palace_name,
                        "branchIndex": p.branch_index,
                        "branchVi": p.branch_vi,
                        "natalScore": p.score,
                        "annualDelta": p.annual_delta,
                        "annualScore": p.annual_score,
                    })
                })
                .collect();

            let dt = self.east.detect_dinh_tap_cuc(
                sheet,
                temporal.lunar_active.lunar_year,
                Some(target_year),
            );
            let active_dinh_tap_hits: Vec<Value> = dt
                .active_hits
                .into_iter()
                .map(|h| {
                    json!({
                        "id": h.id,
                        "nameVi": h.name_vi,
                        "unit": h.unit,
                        "polarity": h.polarity,
                        "startAge": h.start_age,
                        "endAge": h.end_age,
                        "palaceName": h.palace_name,
                        "palaceBranchVi": h.palace_branch_vi,
                    })
                })
                .collect();

            year_rows.push(json!({
                "year": target_year,
                "nominalAge": ln.nominal_age,
                "yearCanChiVi": ln.year_can_chi_vi,
                "activeDaiHanPalace": dh_pal.map(|p| json!({
                    "branchIndex": p.branch_index,
                    "branchVi": p.branch_vi,
                    "palaceName": p.palace_name,
                    "startAge": p.dai_han_start_age,
                    "endAge": p.dai_han_end_age,
                })),
                "luuNienPalace": {
                    "branchIndex": ln_pal.branch_index,
                    "branchVi": ln_pal.branch_vi,
                    "palaceName": ln_pal.palace_name,
                },
                "tieuHanPalace": {
                    "branchIndex": th_pal.branch_index,
                    "branchVi": th_pal.branch_vi,
                    "palaceName": th_pal.palace_name,
                },
                "luuNienSihua": ln.luu_nien_sihua,
                "topAnnualShifts": top_annual_shifts,
                "activeDinhTapHits": active_dinh_tap_hits,
            }));
        }

        let payload = json!({
            "chartSha256": chart_sha256,
            "silo": silo,
            "natalMenhBranch": natal_sheet.menh_branch,
            "natalMenhBranchVi": natal_sheet.palaces[natal_sheet.menh_branch].branch_vi,
            "years": year_rows,
        });
        let sweep_sha256 = sha256_canonical(&payload)?;
        let mut out = payload.as_object().expect("object").clone();
        out.insert("sweepSha256".to_string(), json!(sweep_sha256));
        Ok(Value::Object(out))
    }

    pub fn mcp_rectify_birth_hour(&self, params: RectifyBirthHourParams) -> Result<Value, String> {
        let mode = match params.mode.as_deref() {
            None | Some("init") => "init",
            Some("step") => "step",
            Some(other) => {
                return Err(format!("Invalid rectify mode: {other} (expected \"init\" or \"step\")"));
            }
        };
        let year = validate_range_i64(params.year, "year", 1900, 2100)? as i32;
        let month = validate_range_i64(params.month, "month", 1, 12)? as u32;
        let day = validate_range_i64(params.day, "day", 1, 31)? as u32;
        validate_civil_date_str(year, month, day)?;
        let gender = parse_gender(&params.gender)?;
        let location = match params.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let calendar_mode = parse_calendar_mode(params.calendar_mode.as_deref())?;
        let time_mode = parse_time_mode(params.time_mode.as_deref())?;
        let certainty_mode = parse_certainty_mode(params.certainty_mode.as_deref())?;
        let birth_time_window = parse_time_window(params.birth_time_window.as_deref())?;
        let center_branch = params
            .center_branch
            .map(|c| validate_range_i64(c, "centerBranch", 0, 11))
            .transpose()?;
        let ambiguous_branches = params
            .ambiguous_branches
            .map(|arr| {
                if arr.len() > 12 {
                    return Err("Field 'ambiguousBranches' must be an array of at most 12 shichen branches (0..11)".to_string());
                }
                arr.into_iter()
                    .enumerate()
                    .map(|(i, b)| validate_range_i64(b, &format!("ambiguousBranches[{i}]"), 0, 11))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;
        let age = params
            .age
            .map(|a| validate_range_i64(a, "age", 0, 120).map(|v| v as f64))
            .transpose()?;
        let max_questions = params
            .max_questions
            .map(|m| validate_range_i64(m, "maxQuestions", 1, 12).map(|v| v as usize))
            .transpose()?;

        if mode == "init" {
            if let Some(ref ans) = params.answers {
                if !ans.is_empty() {
                    return Err("Field \"answers\" must not be non-empty with mode=\"init\"; use mode=\"step\"".to_string());
                }
            }
        }

        // Build 12 Shichen candidate charts (verbatim algorithm from packages/mcp/src/tools.ts)
        let ref_temp = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
            year,
            month,
            day,
            hour: 12,
            minute: 0,
            second: Some(0),
            location: LocationQuery::NameOrCode(location.clone()),
            iana_time_zone: None,
            calendar_mode: Some(calendar_mode),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode,
            migration_destination: None,
        })?;
        let use_civil = time_mode == Some(TimeMode::Civil);
        let corr_min = if use_civil {
            0
        } else {
            js_round(ref_temp.true_solar_time.total_correction_ms as f64 / 60_000.0)
        };
        let mut candidate_charts = Vec::with_capacity(12);

        for b in 0..12i64 {
            let target_tst_min = if b == 0 { 30 } else { b * 120 };
            let local_min = (target_tst_min - corr_min).clamp(0, 1439);
            let mut temporal = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
                year,
                month,
                day,
                hour: (local_min / 60) as u32,
                minute: (local_min % 60) as u32,
                second: Some(0),
                location: LocationQuery::NameOrCode(location.clone()),
                iana_time_zone: None,
                calendar_mode: Some(calendar_mode),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode,
                migration_destination: None,
            })?;
            let active_branch = temporal
                .effective_shichen_branch
                .unwrap_or(temporal.true_solar_time.shichen_branch);
            if active_branch != b as usize {
                let mut matched = false;
                let mut m_of_day = 0i64;
                while m_of_day < 1440 {
                    let cand = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
                        year,
                        month,
                        day,
                        hour: (m_of_day / 60) as u32,
                        minute: (m_of_day % 60) as u32,
                        second: Some(0),
                        location: LocationQuery::NameOrCode(location.clone()),
                        iana_time_zone: None,
                        calendar_mode: Some(calendar_mode),
                        leap_month_policy: None,
                        late_zi_policy: None,
                        time_mode,
                        migration_destination: None,
                    })?;
                    let cand_branch = cand
                        .effective_shichen_branch
                        .unwrap_or(cand.true_solar_time.shichen_branch);
                    if cand_branch == b as usize {
                        temporal = cand;
                        matched = true;
                        break;
                    }
                    m_of_day += 15;
                }
                if !matched {
                    return Err(format!(
                        "Unable to locate shichenBranch={b} on {year:04}-{month:02}-{day:02} ({location}, {})",
                        calendar_mode.as_str()
                    ));
                }
            }
            candidate_charts.push(self.east.compile_chart_ir(
                &self.geo,
                &CompileChartInput {
                    temporal: &temporal,
                    gender,
                    target_year: None,
                    liuyao_lines: None,
                    liuyao_focus_relative: None,
                    cast_mai_hoa: false,
                    include_bac_phai_phi_tinh: false,
                },
            )?);
        }

        let session = self.solver.create_rectification_session_from_charts(
            &self.east,
            &candidate_charts,
            Some(&CreateRectificationSessionOptions {
                mode: Some(certainty_mode),
                birth_time_window,
                ambiguous_branches: ambiguous_branches.as_deref(),
                center_branch,
                max_questions,
                user_age: age,
                question_bank: None,
            }),
        )?;

        let mut state = session.state;
        if mode == "step" {
            let answers = params.answers.ok_or_else(|| {
                "Field \"answers\" must be an array of { questionId, answer } when mode=\"step\""
                    .to_string()
            })?;
            let mut seen = HashSet::new();
            for (i, ans) in answers.into_iter().enumerate() {
                let qid = validate_non_empty_clean_str(
                    &ans.question_id,
                    &format!("answers[{i}].questionId"),
                )?;
                if !seen.insert(qid.clone()) {
                    return Err(format!(
                        "Duplicate rectification answer for questionId '{qid}'"
                    ));
                }
                let answer =
                    validate_non_empty_clean_str(&ans.answer, &format!("answers[{i}].answer"))?;
                state = self.solver.answer_question(
                    &state,
                    &qid,
                    &answer,
                    Some(&session.compiled_bank),
                )?;
            }
        }

        let status_str = match state.status {
            sovana_solver::RectificationStatus::Active => "COLLECTING",
            sovana_solver::RectificationStatus::Locked => "LOCKED",
            sovana_solver::RectificationStatus::InvariantIntersection => "INVARIANT_INTERSECTION",
        };
        let next_sel = if state.status == sovana_solver::RectificationStatus::Active {
            self.solver
                .select_next_question(&state, Some(&session.compiled_bank))?
        } else {
            None
        };
        let feat_by_branch: HashMap<usize, &_> = session
            .chart_features
            .iter()
            .map(|f| (f.shichen_branch, f))
            .collect();

        let mut sorted_cands = state.candidates.clone();
        sorted_cands.sort_by(|a, b| {
            b.prob_micro
                .cmp(&a.prob_micro)
                .then_with(|| a.shichen_branch.cmp(&b.shichen_branch))
        });

        let candidates: Vec<Value> = sorted_cands
            .iter()
            .map(|c| {
                let prob_pct = (c.prob_micro as f64 / 100.0).round() / 100.0;
                let mut m = Map::new();
                m.insert("shichenBranch".to_string(), json!(c.shichen_branch));
                m.insert("shichenBranchVi".to_string(), json!(c.shichen_branch_vi));
                m.insert("probMicro".to_string(), json!(c.prob_micro));
                m.insert("probPct".to_string(), json!(prob_pct));
                if let Some(feat) = feat_by_branch.get(&c.shichen_branch) {
                    m.insert("menhBranch".to_string(), json!(feat.menh_branch));
                    m.insert(
                        "menhBranchVi".to_string(),
                        json!(BRANCHES_VI[feat.menh_branch]),
                    );
                    m.insert("thanPalaceName".to_string(), json!(feat.than_palace_name));
                    m.insert("cucNumber".to_string(), json!(feat.cuc_number));
                    m.insert("menhVoChinhDieu".to_string(), json!(feat.menh_vo_chinh_dieu));
                    m.insert("menhMajorStars".to_string(), json!(feat.menh_major_stars));
                }
                Value::Object(m)
            })
            .collect();

        let next_question = next_sel.map(|sel| {
            json!({
                "id": sel.question.id,
                "category": sel.question.category,
                "promptVi": sel.question.prompt_vi,
                "options": sel.question.options,
                "expectedInfoGainMillibits": sel.expected_info_gain_millibits,
            })
        });

        let payload = json!({
            "mode": mode,
            "certaintyMode": certainty_mode,
            "status": status_str,
            "lockedShichenBranch": state.locked_shichen_branch,
            "lockedShichenBranchVi": state.locked_shichen_branch.map(|b| BRANCHES_VI[b]),
            "entropyMillibits": state.entropy_millibits,
            "top1ProbMicro": state.top1_prob_micro,
            "top2ProbMicro": state.top2_prob_micro,
            "answeredCount": state.answers.len(),
            "maxQuestions": state.max_questions,
            "askedQuestionIds": state.asked_question_ids,
            "questionBankSize": self.solver.rectification_questions.len(),
            "candidates": candidates,
            "nextQuestion": next_question,
        });
        let sha256 = sha256_canonical(&payload)?;
        let mut out = payload.as_object().expect("object").clone();
        out.insert("sha256".to_string(), json!(sha256));
        Ok(Value::Object(out))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WestBirthMomentParam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub utc_iso: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    #[serde(default)]
    pub elevation_meters: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WestChartOptionsParam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zodiac: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ayanamsa: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house_system: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polar_fallback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_asteroids: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_minor_aspects: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_hellenistic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profection_target_age: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CastWesternNatalParams {
    pub birth: WestBirthMomentParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<WestChartOptionsParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeTransitsParams {
    pub natal: WestBirthMomentParam,
    pub transit_utc_iso: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<WestChartOptionsParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeSynastryParams {
    pub person_a: WestBirthMomentParam,
    pub person_b: WestBirthMomentParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<WestChartOptionsParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeProfectionsParams {
    pub birth: WestBirthMomentParam,
    pub target_age: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<WestChartOptionsParam>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompileJyotishChartParams {
    pub birth: WestBirthMomentParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_utc_iso: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ayanamsa: Option<String>,
}

impl SovanaEngineCore {
    pub fn mcp_cast_western_natal(&self, params: CastWesternNatalParams) -> Result<Value, String> {
        let val = serde_json::to_value(params).map_err(|e| e.to_string())?;
        let req: NatalRequest = serde_json::from_value(val).map_err(|e| e.to_string())?;
        let resp = west_cast_natal(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        serde_json::to_value(resp).map_err(|e| e.to_string())
    }

    pub fn mcp_compute_transits(&self, params: ComputeTransitsParams) -> Result<Value, String> {
        let val = serde_json::to_value(params).map_err(|e| e.to_string())?;
        let req: TransitsRequest = serde_json::from_value(val).map_err(|e| e.to_string())?;
        let resp = west_compute_transits(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        serde_json::to_value(resp).map_err(|e| e.to_string())
    }

    pub fn mcp_compute_synastry(&self, params: ComputeSynastryParams) -> Result<Value, String> {
        let val = serde_json::to_value(params).map_err(|e| e.to_string())?;
        let req: SynastryRequest = serde_json::from_value(val).map_err(|e| e.to_string())?;
        let resp = west_compute_synastry(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        serde_json::to_value(resp).map_err(|e| e.to_string())
    }

    pub fn mcp_compute_profections(&self, params: ComputeProfectionsParams) -> Result<Value, String> {
        let target_age = params.target_age;
        let birth_val = serde_json::to_value(params.birth).map_err(|e| e.to_string())?;
        let opts_val = serde_json::to_value(params.options).map_err(|e| e.to_string())?;
        let req: NatalRequest = serde_json::from_value(json!({
            "birth": birth_val,
            "options": opts_val,
        }))
        .map_err(|e| e.to_string())?;
        let resp =
            west_compute_profections(&self.ephemeris, &req, target_age).map_err(|e| e.to_string())?;
        serde_json::to_value(resp).map_err(|e| e.to_string())
    }

    pub fn mcp_compile_jyotish_chart(&self, params: CompileJyotishChartParams) -> Result<Value, String> {
        let val = serde_json::to_value(params).map_err(|e| e.to_string())?;
        let req: JyotishChartRequest = serde_json::from_value(val).map_err(|e| e.to_string())?;
        let resp = west_compile_jyotish_chart(&self.ephemeris, &req).map_err(|e| e.to_string())?;
        serde_json::to_value(resp).map_err(|e| e.to_string())
    }

    pub fn mcp_cast_qimen_chart(&self, params: CastQimenChartParams) -> Result<Value, String> {
        let year = validate_range_i64(params.year, "year", 1900, 2100)? as i32;
        let month = validate_range_i64(params.month, "month", 1, 12)? as u32;
        let day = validate_range_i64(params.day, "day", 1, 31)? as u32;
        validate_civil_date_str(year, month, day)?;
        let hour = validate_range_i64(params.hour, "hour", 0, 23)? as u32;
        let minute = validate_range_i64(params.minute.unwrap_or(0), "minute", 0, 59)? as u32;
        let second = validate_range_i64(params.second.unwrap_or(0), "second", 0, 59)? as u32;
        let location = match params.location {
            Some(ref s) => validate_non_empty_clean_str(s, "location")?,
            None => "Hà Nội".to_string(),
        };
        let calendar_mode = parse_calendar_mode(params.calendar_mode.as_deref())?;
        let time_mode = parse_time_mode(params.time_mode.as_deref())?;
        let late_zi_policy = parse_late_zi_policy(params.late_zi_policy.as_deref())?;

        let temporal = self.geo.normalize_birth_temporal(&NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second: Some(second),
            location: LocationQuery::NameOrCode(location),
            iana_time_zone: None,
            calendar_mode: Some(calendar_mode),
            leap_month_policy: None,
            late_zi_policy: Some(late_zi_policy),
            time_mode,
            migration_destination: None,
        })?;
        let chart = self.east.cast_qimen_chart(&temporal)?;
        serde_json::to_value(chart).map_err(|e| e.to_string())
    }


    pub fn call_mcp_tool(&self, tool_name: &str, args_json: &str) -> Result<String, String> {
        let val: Value = match tool_name {
            "resolve_vietnam_location" => {
                let p: ResolveVietnamLocationParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid resolve_vietnam_location args: {e}"))?;
                self.mcp_resolve_vietnam_location(p)?
            }
            "convert_vietnam_calendar" => {
                let p: ConvertVietnamCalendarParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid convert_vietnam_calendar args: {e}"))?;
                self.mcp_convert_vietnam_calendar(p)?
            }
            "compile_ziwei_chart" => {
                let p: CompileZiweiChartParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compile_ziwei_chart args: {e}"))?;
                self.mcp_compile_ziwei_chart(p)?
            }
            "compile_bazi_chart" => {
                let p: CompileBaziChartParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compile_bazi_chart args: {e}"))?;
                self.mcp_compile_bazi_chart(p)?
            }
            "cast_iching_hexagram" => {
                let p: CastIchingHexagramParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid cast_iching_hexagram args: {e}"))?;
                self.mcp_cast_iching_hexagram(p)?
            }
            "compare_charts_hopban" => {
                let p: CompareChartsHopBanParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compare_charts_hopban args: {e}"))?;
                self.mcp_compare_charts_hopban(p)?
            }
            "find_auspicious_dates" => {
                let p: FindAuspiciousDatesParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid find_auspicious_dates args: {e}"))?;
                self.mcp_find_auspicious_dates(p)?
            }
            "sweep_past_years" => {
                let p: SweepPastYearsParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid sweep_past_years args: {e}"))?;
                self.mcp_sweep_past_years(p)?
            }
            "rectify_birth_hour" => {
                let p: RectifyBirthHourParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid rectify_birth_hour args: {e}"))?;
                self.mcp_rectify_birth_hour(p)?
            }
            "cast_western_natal" => {
                let p: CastWesternNatalParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid cast_western_natal args: {e}"))?;
                self.mcp_cast_western_natal(p)?
            }
            "compute_transits" => {
                let p: ComputeTransitsParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compute_transits args: {e}"))?;
                self.mcp_compute_transits(p)?
            }
            "compute_synastry" => {
                let p: ComputeSynastryParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compute_synastry args: {e}"))?;
                self.mcp_compute_synastry(p)?
            }
            "compute_profections" => {
                let p: ComputeProfectionsParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compute_profections args: {e}"))?;
                self.mcp_compute_profections(p)?
            }
            "compile_jyotish_chart" => {
                let p: CompileJyotishChartParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid compile_jyotish_chart args: {e}"))?;
                self.mcp_compile_jyotish_chart(p)?
            }
            "cast_qimen_chart" => {
                let p: CastQimenChartParams = serde_json::from_str(args_json)
                    .map_err(|e| format!("Invalid cast_qimen_chart args: {e}"))?;
                self.mcp_cast_qimen_chart(p)?
            }
            other => return Err(format!("Unknown SOVANA MCP tool: {other}")),
        };
        serde_json::to_string(&val).map_err(|e| format!("JSON serialize error: {e}"))
    }
}
