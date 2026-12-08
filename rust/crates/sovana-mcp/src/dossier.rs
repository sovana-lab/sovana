//! Opt-in Destiny Memory (`manage_dossier`) local JSON storage under `SOVANA_DOSSIER_DIR`,
//! matching `packages/mcp/src/dossier.ts` contract and security invariants.

use crate::engine::SovanaMcpEngine;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sovana_east::{CompileChartInput, Gender};
use sovana_geo_time::{
    CalendarMode, LocationQuery, NormalizeBirthInput, TimeMode, is_valid_civil_date,
    sha256_canonical,
};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_DOSSIER_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DossierBirthParams {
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
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DossierEventInput {
    pub year: i64,
    pub palace: String,
    pub summary: String,
    pub matched_stars: Option<Vec<String>>,
    pub verified: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DossierPredictionInput {
    pub id: Option<String>,
    pub target_period: String,
    pub claim: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManageDossierParams {
    /// Action: list | get | save_profile | log_verified_event | log_prediction | score_prediction | delete
    pub action: String,
    pub slug: Option<String>,
    pub display_name: Option<String>,
    pub relation: Option<String>,
    pub career_context: Option<String>,
    pub chart_sha256: Option<String>,
    pub birth: Option<DossierBirthParams>,
    pub event: Option<DossierEventInput>,
    pub prediction: Option<DossierPredictionInput>,
    pub prediction_id: Option<String>,
    pub outcome: Option<String>,
    pub accuracy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DossierBirthRecord {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub gender: String,
    pub location: String,
    pub calendar_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DossierVerifiedEvent {
    pub id: String,
    pub year: i32,
    pub palace: String,
    pub summary: String,
    pub matched_stars: Vec<String>,
    pub verified: bool,
    pub logged_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DossierPrediction {
    pub id: String,
    pub created_at: String,
    pub target_period: String,
    pub claim: String,
    pub outcome: Option<String>,
    pub accuracy: String,
    #[serde(default)]
    pub scored_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DossierRecord {
    pub schema_version: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub relation: String,
    pub birth: Option<DossierBirthRecord>,
    pub chart_sha256: String,
    pub career_context: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_context_summary: Option<Value>,
    pub verified_events: Vec<DossierVerifiedEvent>,
    pub predictions: Vec<DossierPrediction>,
    pub created_at: String,
    pub updated_at: String,
}

fn has_control_char(s: &str) -> bool {
    s.chars().any(|c| (c as u32) < 32 || (c as u32) == 127)
}

fn validate_non_empty_str(val: &str, name: &str, max_len: usize) -> Result<String, String> {
    if has_control_char(val) {
        return Err(format!("Field '{name}' contains forbidden control characters"));
    }
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err(format!("Field '{name}' must be a non-empty string"));
    }
    if trimmed.chars().count() > max_len {
        return Err(format!("Field '{name}' exceeds maximum length ({max_len})"));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_str(
    val: Option<&str>,
    name: &str,
    fallback: &str,
    max_len: usize,
) -> Result<String, String> {
    match val {
        None => Ok(fallback.to_string()),
        Some(raw) => {
            if has_control_char(raw) {
                return Err(format!("Field '{name}' contains forbidden control characters"));
            }
            let trimmed = raw.trim();
            if trimmed.chars().count() > max_len {
                return Err(format!("Field '{name}' exceeds maximum length ({max_len})"));
            }
            Ok(trimmed.to_string())
        }
    }
}

pub fn validate_slug(raw: Option<&str>) -> Result<String, String> {
    let s = raw.ok_or_else(|| {
        "Invalid dossier slug: must match /^[a-z0-9][a-z0-9_-]{0,47}$/ (lowercase ASCII alphanumeric, \"_\" or \"-\")"
            .to_string()
    })?;
    let bytes = s.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 48
        || !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        || !bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
    {
        return Err(
            "Invalid dossier slug: must match /^[a-z0-9][a-z0-9_-]{0,47}$/ (lowercase ASCII alphanumeric, \"_\" or \"-\")"
                .to_string(),
        );
    }
    Ok(s.to_string())
}

fn now_iso_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_millis();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = sovana_geo_time::civil_from_epoch_day(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

static RANDOM_HEX_NONCE: AtomicU64 = AtomicU64::new(0);

fn random_hex(n_bytes: usize) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id() as u128;
    let seq = RANDOM_HEX_NONCE.fetch_add(1, Ordering::Relaxed);
    let seed = format!("{nanos:x}-{pid:x}-{seq:x}");
    let digest = sovana_geo_time::sha256_hex(&seed);
    digest.chars().take(n_bytes * 2).collect()
}

fn resolve_dossier_dir() -> Result<Option<PathBuf>, String> {
    let Ok(raw) = std::env::var("SOVANA_DOSSIER_DIR") else {
        return Ok(None);
    };
    if has_control_char(&raw) {
        return Err(
            "Environment variable SOVANA_DOSSIER_DIR contains forbidden control characters"
                .to_string(),
        );
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let expanded = if trimmed == "~" {
        home_dir().ok_or_else(|| "Unable to resolve home directory for '~'".to_string())?
    } else if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        home_dir()
            .ok_or_else(|| "Unable to resolve home directory for '~/'".to_string())?
            .join(rest)
    } else {
        PathBuf::from(trimmed)
    };
    Ok(Some(expanded))
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn ensure_safe_base_dir(abs_dir: &Path, create_if_missing: bool) -> Result<Option<PathBuf>, String> {
    match fs::symlink_metadata(abs_dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(
                    "SOVANA_DOSSIER_DIR must be a real directory (symlinks are forbidden)"
                        .to_string(),
                );
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if !create_if_missing {
                return Ok(None);
            }
            fs::create_dir_all(abs_dir)
                .map_err(|err| format!("Failed to create dossier dir: {err}"))?;
        }
        Err(e) => return Err(format!("Failed to stat dossier dir: {e}")),
    }

    let meta = fs::symlink_metadata(abs_dir)
        .map_err(|e| format!("Failed to stat dossier dir: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(
            "SOVANA_DOSSIER_DIR must be a real directory (symlinks are forbidden)".to_string(),
        );
    }
    let real = fs::canonicalize(abs_dir)
        .map_err(|e| format!("Failed to canonicalize dossier dir: {e}"))?;
    Ok(Some(real))
}

fn resolve_safe_dossier_path(real_base: &Path, slug: &str) -> Result<PathBuf, String> {
    let clean = validate_slug(Some(slug))?;
    let file_name = format!("{clean}.json");
    let candidate = real_base.join(&file_name);
    if candidate.parent() != Some(real_base)
        || candidate.file_name().and_then(|s| s.to_str()) != Some(file_name.as_str())
    {
        return Err(format!("Refusing unsafe dossier path for slug '{clean}'"));
    }
    match fs::symlink_metadata(&candidate) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!(
                    "Refusing to access symlink or non-regular dossier file for '{clean}'"
                ));
            }
            let real_cand = fs::canonicalize(&candidate)
                .map_err(|e| format!("Failed to canonicalize dossier '{clean}': {e}"))?;
            if real_cand != candidate {
                return Err(format!("Refusing path escape for dossier '{clean}'"));
            }
            if meta.len() as usize > MAX_DOSSIER_BYTES {
                return Err(format!(
                    "Dossier file '{clean}.json' ({} B) exceeds max allowed size ({MAX_DOSSIER_BYTES} B)",
                    meta.len()
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Failed to stat dossier '{clean}': {e}")),
    }
    Ok(candidate)
}

fn read_existing_dossier(real_base: &Path, slug: &str) -> Result<Option<DossierRecord>, String> {
    let target = resolve_safe_dossier_path(real_base, slug)?;
    let raw = match fs::read_to_string(&target) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Failed to read dossier '{slug}': {e}")),
    };
    if raw.len() > MAX_DOSSIER_BYTES {
        return Err(format!(
            "Dossier '{slug}.json' exceeds maximum allowed size ({MAX_DOSSIER_BYTES} B)"
        ));
    }
    let rec: DossierRecord = serde_json::from_str(&raw)
        .map_err(|e| format!("Corrupted dossier JSON for '{slug}': {e}"))?;
    if rec.slug != slug {
        return Err(format!("Dossier slug mismatch in '{slug}.json'"));
    }
    Ok(Some(rec))
}

fn atomic_write_dossier(
    real_base: &Path,
    slug: &str,
    record: &DossierRecord,
) -> Result<PathBuf, String> {
    let mut serialized = serde_json::to_string_pretty(record)
        .map_err(|e| format!("Failed to serialize dossier: {e}"))?;
    serialized.push('\n');
    if serialized.len() > MAX_DOSSIER_BYTES {
        return Err(format!(
            "Dossier payload ({} B) exceeds maximum allowed size ({MAX_DOSSIER_BYTES} B)",
            serialized.len()
        ));
    }
    let target = resolve_safe_dossier_path(real_base, slug)?;
    let tmp_name = format!(".{slug}.{}.{}.tmp", std::process::id(), random_hex(6));
    let tmp_path = real_base.join(tmp_name);
    let write_res = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| format!("Failed to create temp dossier file: {e}"))?;
        f.write_all(serialized.as_bytes())
            .map_err(|e| format!("Failed to write temp dossier file: {e}"))?;
        f.sync_all().ok();
        drop(f);
        resolve_safe_dossier_path(real_base, slug)?;
        fs::rename(&tmp_path, &target)
            .map_err(|e| format!("Failed to replace dossier file: {e}"))?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(target)
}

fn prediction_stats(preds: &[DossierPrediction]) -> Value {
    let mut hit = 0usize;
    let mut partial = 0usize;
    let mut miss = 0usize;
    let mut pending = 0usize;
    for p in preds {
        match p.accuracy.as_str() {
            "hit" => hit += 1,
            "partial" => partial += 1,
            "miss" => miss += 1,
            _ => pending += 1,
        }
    }
    json!({
        "total": preds.len(),
        "scored": hit + partial + miss,
        "hit": hit,
        "partial": partial,
        "miss": miss,
        "pending": pending,
    })
}

fn parse_birth_record(raw: DossierBirthParams) -> Result<DossierBirthRecord, String> {
    if !(1900..=2100).contains(&raw.year) {
        return Err("Field 'birth.year' must be an integer in [1900, 2100]".to_string());
    }
    if !(1..=12).contains(&raw.month) {
        return Err("Field 'birth.month' must be an integer in [1, 12]".to_string());
    }
    if !(1..=31).contains(&raw.day) {
        return Err("Field 'birth.day' must be an integer in [1, 31]".to_string());
    }
    let year = raw.year as i32;
    let month = raw.month as u32;
    let day = raw.day as u32;
    if !is_valid_civil_date(year, month, day) {
        return Err(format!(
            "Invalid Gregorian civil date: {year:04}-{month:02}-{day:02}"
        ));
    }
    if !(0..=23).contains(&raw.hour) {
        return Err("Field 'birth.hour' must be an integer in [0, 23]".to_string());
    }
    let minute = raw.minute.unwrap_or(0);
    if !(0..=59).contains(&minute) {
        return Err("Field 'birth.minute' must be an integer in [0, 59]".to_string());
    }
    if raw.gender != "male" && raw.gender != "female" {
        return Err("Field \"birth.gender\" must be \"male\" or \"female\"".to_string());
    }
    let loc_raw = validate_optional_str(raw.location.as_deref(), "birth.location", "Hà Nội", 128)?;
    let location = if loc_raw.is_empty() {
        "Hà Nội".to_string()
    } else {
        loc_raw
    };
    let calendar_mode = raw
        .calendar_mode
        .unwrap_or_else(|| "VN_HISTORICAL".to_string());
    if !matches!(
        calendar_mode.as_str(),
        "VN_HISTORICAL" | "VN_UTC7" | "CN_UTC8"
    ) {
        return Err(
            "Field \"birth.calendarMode\" must be VN_HISTORICAL, VN_UTC7, or CN_UTC8".to_string(),
        );
    }
    if let Some(ref tm) = raw.time_mode {
        if tm != "civil" && tm != "true-solar" {
            return Err("Field \"birth.timeMode\" must be \"civil\" or \"true-solar\"".to_string());
        }
    }
    if let Some(ref silo) = raw.silo {
        if !matches!(silo.as_str(), "nam-phai" | "toan-thu" | "bac-phai-phi-tinh") {
            return Err(
                "Field \"birth.silo\" must be nam-phai, toan-thu, or bac-phai-phi-tinh".to_string(),
            );
        }
    }
    Ok(DossierBirthRecord {
        year,
        month,
        day,
        hour: raw.hour as u32,
        minute: minute as u32,
        gender: raw.gender,
        location,
        calendar_mode,
        time_mode: raw.time_mode,
        silo: raw.silo,
    })
}

fn compute_chart_sha_for_birth(
    engine: &SovanaMcpEngine,
    birth: &DossierBirthRecord,
) -> Result<String, String> {
    let calendar_mode = match birth.calendar_mode.as_str() {
        "VN_UTC7" => CalendarMode::VnUtc7,
        "CN_UTC8" => CalendarMode::CnUtc8,
        _ => CalendarMode::VnHistorical,
    };
    let time_mode = match birth.time_mode.as_deref() {
        Some("civil") => Some(TimeMode::Civil),
        Some("true-solar") => Some(TimeMode::TrueSolar),
        _ => None,
    };
    let gender = if birth.gender == "female" {
        Gender::Female
    } else {
        Gender::Male
    };
    let temporal = engine.geo.normalize_birth_temporal(&NormalizeBirthInput {
        year: birth.year,
        month: birth.month,
        day: birth.day,
        hour: birth.hour,
        minute: birth.minute,
        second: Some(0),
        location: LocationQuery::NameOrCode(birth.location.clone()),
        iana_time_zone: None,
        calendar_mode: Some(calendar_mode),
        leap_month_policy: None,
        late_zi_policy: None,
        time_mode,
        migration_destination: None,
    })?;
    let chart = engine.east.compile_chart_ir(
        &engine.geo,
        &CompileChartInput {
            temporal: &temporal,
            gender,
            target_year: None,
            liuyao_lines: None,
            liuyao_focus_relative: None,
            cast_mai_hoa: false,
            include_bac_phai_phi_tinh: birth.silo.as_deref() == Some("bac-phai-phi-tinh"),
        },
    )?;
    sha256_canonical(&chart)
}

pub fn handle_manage_dossier(
    engine: &SovanaMcpEngine,
    params: ManageDossierParams,
) -> Result<Value, String> {
    let action = params.action.as_str();
    if !matches!(
        action,
        "list"
            | "get"
            | "save_profile"
            | "log_verified_event"
            | "log_prediction"
            | "score_prediction"
            | "delete"
    ) {
        return Err(
            "Field \"action\" must be one of list, get, save_profile, log_verified_event, log_prediction, score_prediction, delete"
                .to_string(),
        );
    }

    let Some(abs_dir) = resolve_dossier_dir()? else {
        return Ok(json!({
            "enabled": false,
            "action": action,
            "message": "Destiny Memory (manage_dossier) is disabled by default for privacy. Set SOVANA_DOSSIER_DIR in your MCP server env to enable local dossier storage.",
            "optInConfigExample": {
                "mcpServers": {
                    "sovana": {
                        "command": "npx",
                        "args": ["-y", "sovana-mcp"],
                        "env": {
                            "SOVANA_DOSSIER_DIR": "~/.sovana/dossiers"
                        }
                    }
                }
            }
        }));
    };

    match action {
        "list" => {
            let Some(real_base) = ensure_safe_base_dir(&abs_dir, false)? else {
                return Ok(json!({ "enabled": true, "action": action, "count": 0, "dossiers": [] }));
            };
            let mut dossiers: Vec<Value> = Vec::new();
            let entries = fs::read_dir(&real_base)
                .map_err(|e| format!("Failed to read dossier directory: {e}"))?;
            for entry in entries.flatten() {
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() || !ft.is_file() {
                    continue;
                }
                let fname = entry.file_name();
                let Some(name_str) = fname.to_str() else {
                    continue;
                };
                let Some(stem) = name_str.strip_suffix(".json") else {
                    continue;
                };
                if validate_slug(Some(stem)).is_err() {
                    continue;
                }
                if let Some(rec) = read_existing_dossier(&real_base, stem)? {
                    let mut item = serde_json::Map::new();
                    item.insert("slug".to_string(), json!(rec.slug));
                    if let Some(dn) = rec.display_name {
                        item.insert("displayName".to_string(), json!(dn));
                    }
                    item.insert("relation".to_string(), json!(rec.relation));
                    item.insert("chartSha256".to_string(), json!(rec.chart_sha256));
                    item.insert("careerContext".to_string(), json!(rec.career_context));
                    item.insert(
                        "verifiedEventsCount".to_string(),
                        json!(rec.verified_events.len()),
                    );
                    item.insert("predictionsCount".to_string(), json!(rec.predictions.len()));
                    item.insert(
                        "hasLifeContextSummary".to_string(),
                        json!(rec.life_context_summary.is_some()),
                    );
                    item.insert("updatedAt".to_string(), json!(rec.updated_at));
                    dossiers.push(Value::Object(item));
                }
            }
            dossiers.sort_by(|a, b| {
                a.get("slug")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .cmp(b.get("slug").and_then(Value::as_str).unwrap_or(""))
            });
            Ok(json!({
                "enabled": true,
                "action": action,
                "count": dossiers.len(),
                "dossiers": dossiers,
            }))
        }

        "get" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let Some(real_base) = ensure_safe_base_dir(&abs_dir, false)? else {
                return Ok(json!({ "enabled": true, "action": action, "found": false, "slug": slug }));
            };
            let Some(dossier) = read_existing_dossier(&real_base, &slug)? else {
                return Ok(json!({ "enabled": true, "action": action, "found": false, "slug": slug }));
            };
            let stats = prediction_stats(&dossier.predictions);
            Ok(json!({
                "enabled": true,
                "action": action,
                "found": true,
                "dossier": dossier,
                "accuracyStats": stats,
            }))
        }

        "save_profile" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let birth_raw = params.birth.ok_or_else(|| {
                "Field \"birth\" must be an object with year, month, day, hour, gender".to_string()
            })?;
            let birth = parse_birth_record(birth_raw)?;
            let explicit_relation = match params.relation.as_deref() {
                Some(r) => {
                    let s = validate_optional_str(Some(r), "relation", "self", 64)?;
                    Some(if s.is_empty() { "self".to_string() } else { s })
                }
                None => None,
            };
            let career_context =
                validate_optional_str(params.career_context.as_deref(), "careerContext", "", 512)?;
            let display_name_raw = match params.display_name.as_deref() {
                Some(dn) => Some(validate_non_empty_str(dn, "displayName", 128)?),
                None => None,
            };
            let chart_sha256 = match params.chart_sha256 {
                Some(s) => {
                    if s.len() != 64
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    {
                        return Err(
                            "Field \"chartSha256\" must be a 64-character lowercase hex SHA-256 digest"
                                .to_string(),
                        );
                    }
                    s
                }
                None => compute_chart_sha_for_birth(engine, &birth)?,
            };

            let real_base = ensure_safe_base_dir(&abs_dir, true)?
                .ok_or_else(|| "Failed to create dossier base dir".to_string())?;
            let existing = read_existing_dossier(&real_base, &slug)?;
            let created = existing.is_none();
            let now = now_iso_utc();
            let relation = explicit_relation
                .or_else(|| existing.as_ref().map(|e| e.relation.clone()))
                .unwrap_or_else(|| "self".to_string());
            let record = DossierRecord {
                schema_version: "1.0.0".to_string(),
                slug: slug.clone(),
                display_name: display_name_raw
                    .or_else(|| existing.as_ref().and_then(|e| e.display_name.clone())),
                relation,
                birth: Some(birth),
                chart_sha256,
                career_context: if !career_context.is_empty() {
                    career_context
                } else {
                    existing
                        .as_ref()
                        .map(|e| e.career_context.clone())
                        .unwrap_or_default()
                },
                life_context_summary: existing
                    .as_ref()
                    .and_then(|e| e.life_context_summary.clone()),
                verified_events: existing
                    .as_ref()
                    .map(|e| e.verified_events.clone())
                    .unwrap_or_default(),
                predictions: existing
                    .as_ref()
                    .map(|e| e.predictions.clone())
                    .unwrap_or_default(),
                created_at: existing
                    .as_ref()
                    .map(|e| e.created_at.clone())
                    .unwrap_or_else(|| now.clone()),
                updated_at: now,
            };
            atomic_write_dossier(&real_base, &slug, &record)?;
            Ok(json!({
                "enabled": true,
                "action": action,
                "created": created,
                "dossier": record,
            }))
        }

        "log_verified_event" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let ev = params.event.ok_or_else(|| {
                "Field \"event\" must be an object with year, palace, summary".to_string()
            })?;
            if !(1900..=2100).contains(&ev.year) {
                return Err("Field 'event.year' must be an integer in [1900, 2100]".to_string());
            }
            let palace = validate_non_empty_str(&ev.palace, "event.palace", 64)?;
            let summary = validate_non_empty_str(&ev.summary, "event.summary", 1024)?;
            let mut matched_stars = Vec::new();
            if let Some(stars) = ev.matched_stars {
                if stars.len() > 32 {
                    return Err(
                        "Field \"event.matchedStars\" must be an array of up to 32 strings"
                            .to_string(),
                    );
                }
                for (i, s) in stars.iter().enumerate() {
                    matched_stars.push(validate_non_empty_str(
                        s,
                        &format!("event.matchedStars[{i}]"),
                        64,
                    )?);
                }
            }
            let verified = ev.verified.unwrap_or(true);
            let real_base = ensure_safe_base_dir(&abs_dir, false)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let mut existing = read_existing_dossier(&real_base, &slug)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let now = now_iso_utc();
            let entry = DossierVerifiedEvent {
                id: format!("evt-{}-{}", ev.year, random_hex(4)),
                year: ev.year as i32,
                palace,
                summary,
                matched_stars,
                verified,
                logged_at: now.clone(),
            };
            existing.verified_events.push(entry.clone());
            existing.updated_at = now;
            let count = existing.verified_events.len();
            atomic_write_dossier(&real_base, &slug, &existing)?;
            Ok(json!({
                "enabled": true,
                "action": action,
                "slug": slug,
                "event": entry,
                "verifiedEventsCount": count,
            }))
        }

        "log_prediction" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let pred = params.prediction.ok_or_else(|| {
                "Field \"prediction\" must be an object with targetPeriod and claim".to_string()
            })?;
            let target_period =
                validate_non_empty_str(&pred.target_period, "prediction.targetPeriod", 64)?;
            let claim = validate_non_empty_str(&pred.claim, "prediction.claim", 1024)?;
            let custom_id = match pred.id.as_deref() {
                Some(id) => Some(validate_non_empty_str(id, "prediction.id", 64)?),
                None => None,
            };
            let real_base = ensure_safe_base_dir(&abs_dir, false)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let mut existing = read_existing_dossier(&real_base, &slug)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let pred_id = custom_id.unwrap_or_else(|| format!("pred-{}", random_hex(4)));
            if existing.predictions.iter().any(|p| p.id == pred_id) {
                return Err(format!(
                    "Prediction id '{pred_id}' already exists in dossier '{slug}'"
                ));
            }
            let now = now_iso_utc();
            let entry = DossierPrediction {
                id: pred_id,
                created_at: now.clone(),
                target_period,
                claim,
                outcome: None,
                accuracy: "pending".to_string(),
                scored_at: None,
            };
            existing.predictions.push(entry.clone());
            existing.updated_at = now;
            let count = existing.predictions.len();
            atomic_write_dossier(&real_base, &slug, &existing)?;
            Ok(json!({
                "enabled": true,
                "action": action,
                "slug": slug,
                "prediction": entry,
                "predictionsCount": count,
            }))
        }

        "score_prediction" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let prediction_id = validate_non_empty_str(
                params.prediction_id.as_deref().unwrap_or(""),
                "predictionId",
                64,
            )?;
            let outcome =
                validate_non_empty_str(params.outcome.as_deref().unwrap_or(""), "outcome", 1024)?;
            let accuracy = match params.accuracy.as_deref() {
                Some("hit") => "hit".to_string(),
                Some("partial") => "partial".to_string(),
                Some("miss") => "miss".to_string(),
                _ => {
                    return Err("Field \"accuracy\" must be \"hit\", \"partial\", or \"miss\"".to_string());
                }
            };
            let real_base = ensure_safe_base_dir(&abs_dir, false)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let mut existing = read_existing_dossier(&real_base, &slug)?
                .ok_or_else(|| format!("Dossier '{slug}' not found; call save_profile first"))?;
            let idx = existing
                .predictions
                .iter()
                .position(|p| p.id == prediction_id)
                .ok_or_else(|| {
                    format!("Prediction '{prediction_id}' not found in dossier '{slug}'")
                })?;
            let now = now_iso_utc();
            existing.predictions[idx].outcome = Some(outcome);
            existing.predictions[idx].accuracy = accuracy;
            existing.predictions[idx].scored_at = Some(now.clone());
            let updated_pred = existing.predictions[idx].clone();
            existing.updated_at = now;
            let stats = prediction_stats(&existing.predictions);
            atomic_write_dossier(&real_base, &slug, &existing)?;
            Ok(json!({
                "enabled": true,
                "action": action,
                "slug": slug,
                "prediction": updated_pred,
                "accuracyStats": stats,
            }))
        }

        "delete" => {
            let slug = validate_slug(params.slug.as_deref())?;
            let Some(real_base) = ensure_safe_base_dir(&abs_dir, false)? else {
                return Ok(json!({ "enabled": true, "action": action, "slug": slug, "deleted": false }));
            };
            let target = resolve_safe_dossier_path(&real_base, &slug)?;
            let existed = match fs::symlink_metadata(&target) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() || !meta.is_file() {
                        return Err(format!(
                            "Refusing to delete symlink or non-regular file '{slug}.json'"
                        ));
                    }
                    fs::remove_file(&target)
                        .map_err(|e| format!("Failed to delete dossier '{slug}': {e}"))?;
                    true
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => return Err(format!("Failed to delete dossier '{slug}': {e}")),
            };
            Ok(json!({
                "enabled": true,
                "action": action,
                "slug": slug,
                "deleted": existed,
            }))
        }

        _ => unreachable!(),
    }
}
