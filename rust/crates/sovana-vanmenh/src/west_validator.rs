//! Pure-Rust 1:1 port of `vanmenh/api/_lib/westEngine.ts` request validation,
//! IANA DST timezone offset resolution, and Rust-payload normalization.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone};
use chrono_tz::Tz;
use serde_json::{Map, Value, json};
use sovana_geo_time::{canonical_json, is_valid_civil_date, sha256_canonical};

const VALID_HOUSE_SYSTEMS: [&str; 9] = [
    "placidus",
    "whole_sign",
    "equal",
    "porphyry",
    "koch",
    "regiomontanus",
    "campanus",
    "alcabitius",
    "topocentric",
];

fn parse_date_parts(s: &str) -> Option<(i32, u32, u32)> {
    let t = s.trim();
    let b = t.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let y: i32 = t[0..4].parse().ok()?;
    let m: u32 = t[5..7].parse().ok()?;
    let d: u32 = t[8..10].parse().ok()?;
    if !(1800..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    if !is_valid_civil_date(y, m, d) {
        return None;
    }
    Some((y, m, d))
}

fn parse_time_parts(s: &str) -> Option<(u32, u32, u32)> {
    let t = s.trim();
    let b = t.as_bytes();
    let (h_str, m_str, s_str) = if b.len() == 5 && b[2] == b':' {
        (&t[0..2], &t[3..5], "00")
    } else if b.len() == 8 && b[2] == b':' && b[5] == b':' {
        (&t[0..2], &t[3..5], &t[6..8])
    } else {
        return None;
    };
    if !h_str.bytes().all(|c| c.is_ascii_digit())
        || !m_str.bytes().all(|c| c.is_ascii_digit())
        || !s_str.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let hh: u32 = h_str.parse().ok()?;
    let mm: u32 = m_str.parse().ok()?;
    let ss: u32 = s_str.parse().ok()?;
    if hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    Some((hh, mm, ss))
}

fn parse_strict_finite_number(raw: Option<&Value>) -> Option<f64> {
    let v = raw?;
    if let Some(f) = v.as_f64() {
        return f.is_finite().then_some(f);
    }
    if let Some(s) = v.as_str() {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        let n = t.parse::<f64>().ok()?;
        return n.is_finite().then_some(n);
    }
    None
}

fn parse_iana_tz(tz: &str) -> Option<Tz> {
    tz.parse::<Tz>().ok()
}

#[allow(clippy::too_many_arguments)]
fn resolve_tz_offset_minutes(
    y: i32,
    m: u32,
    d: u32,
    hh: u32,
    mm: u32,
    ss: u32,
    tz_offset_minutes: Option<f64>,
    timezone: Option<&str>,
) -> f64 {
    if let Some(off) = tz_offset_minutes.filter(|v| v.is_finite()) {
        return off;
    }
    let Some(tz_str) = timezone.map(str::trim).filter(|s| !s.is_empty()) else {
        return 0.0;
    };
    let Some(tz) = parse_iana_tz(tz_str) else {
        return 0.0;
    };
    let Some(nd) = NaiveDate::from_ymd_opt(y, m, d) else {
        return 0.0;
    };
    let Some(nt) = NaiveTime::from_hms_opt(hh, mm, ss) else {
        return 0.0;
    };
    let ndt = NaiveDateTime::new(nd, nt);
    let offset_secs = match tz.from_local_datetime(&ndt) {
        chrono::LocalResult::Single(dt) => dt.offset().fix().local_minus_utc(),
        chrono::LocalResult::Ambiguous(dt1, _) => dt1.offset().fix().local_minus_utc(),
        chrono::LocalResult::None => {
            // Spring-forward gap: use offset right before transition
            let utc_guess = chrono::Utc.from_utc_datetime(&ndt);
            utc_guess.with_timezone(&tz).offset().fix().local_minus_utc()
        }
    };
    (offset_secs as f64 / 60.0).round()
}

pub fn validate_west_natal_request(raw: &Value, label: &str) -> Value {
    let Some(rec) = raw.as_object() else {
        return json!({ "ok": false, "message": format!("Invalid {label} request object.") });
    };
    let date_str = match rec.get("date").and_then(|v| v.as_str()) {
        Some(s) if parse_date_parts(s).is_some() => s.trim().to_string(),
        _ => {
            return json!({
                "ok": false,
                "message": format!("{label}.date must be a valid YYYY-MM-DD calendar date (1800–2200).")
            });
        }
    };
    let time_str = match rec.get("time").and_then(|v| v.as_str()) {
        Some(s) if parse_time_parts(s).is_some() => s.trim().to_string(),
        _ => {
            return json!({
                "ok": false,
                "message": format!("{label}.time must be a valid HH:MM or HH:MM:SS 24-hour time.")
            });
        }
    };
    let Some(lat) = parse_strict_finite_number(rec.get("latitudeDeg")) else {
        return json!({
            "ok": false,
            "message": format!("{label}.latitudeDeg must be between -89.99 and 89.99.")
        });
    };
    if !(-89.99..=89.99).contains(&lat) {
        return json!({
            "ok": false,
            "message": format!("{label}.latitudeDeg must be between -89.99 and 89.99.")
        });
    }
    let Some(lon) = parse_strict_finite_number(rec.get("longitudeDeg")) else {
        return json!({
            "ok": false,
            "message": format!("{label}.longitudeDeg must be between -180 and 180.")
        });
    };
    if !(-180.0..=180.0).contains(&lon) {
        return json!({
            "ok": false,
            "message": format!("{label}.longitudeDeg must be between -180 and 180.")
        });
    }

    let house_system = match rec.get("houseSystem") {
        None => "placidus".to_string(),
        Some(v) => {
            let s = match v.as_str() {
                Some(x) => x.to_lowercase(),
                None => v.to_string().to_lowercase(),
            };
            if !VALID_HOUSE_SYSTEMS.contains(&s.as_str()) {
                return json!({
                    "ok": false,
                    "message": format!("{label}.houseSystem must be one of: {}.", VALID_HOUSE_SYSTEMS.join(", "))
                });
            }
            s
        }
    };

    let zodiac = match rec.get("zodiac") {
        None => "tropical".to_string(),
        Some(v) => {
            let s = match v.as_str() {
                Some(x) => x.to_lowercase(),
                None => v.to_string().to_lowercase(),
            };
            if s != "tropical" && s != "sidereal" {
                return json!({
                    "ok": false,
                    "message": format!("{label}.zodiac must be \"tropical\" or \"sidereal\".")
                });
            }
            s
        }
    };

    let mut tz_offset_minutes: Option<f64> = None;
    if let Some(v) = rec.get("tzOffsetMinutes") {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(n) = parse_strict_finite_number(Some(v)) else {
                return json!({
                    "ok": false,
                    "message": format!("{label}.tzOffsetMinutes must be between -720 and 840.")
                });
            };
            if !(-720.0..=840.0).contains(&n) {
                return json!({
                    "ok": false,
                    "message": format!("{label}.tzOffsetMinutes must be between -720 and 840.")
                });
            }
            tz_offset_minutes = Some(n);
        }
    }

    let mut profection_year: Option<i64> = None;
    if let Some(v) = rec.get("profectionYear") {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(n) = parse_strict_finite_number(Some(v)) else {
                return json!({
                    "ok": false,
                    "message": format!("{label}.profectionYear must be an integer between 1800 and 2200.")
                });
            };
            if n.fract() != 0.0 || !(1800.0..=2200.0).contains(&n) {
                return json!({
                    "ok": false,
                    "message": format!("{label}.profectionYear must be an integer between 1800 and 2200.")
                });
            }
            profection_year = Some(n as i64);
        }
    }

    let mut timezone: Option<String> = None;
    if let Some(v) = rec.get("timezone") {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(s) = v.as_str() else {
                return json!({
                    "ok": false,
                    "message": format!("{label}.timezone must be a valid IANA time zone identifier.")
                });
            };
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed.len() > 64 || parse_iana_tz(trimmed).is_none() {
                return json!({
                    "ok": false,
                    "message": format!("{label}.timezone must be a valid IANA time zone identifier.")
                });
            }
            timezone = Some(trimmed.to_string());
        }
    }

    let name = rec
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().chars().take(120).collect::<String>())
        .filter(|s| !s.is_empty());

    let mut data = Map::new();
    if let Some(n) = name {
        data.insert("name".to_string(), json!(n));
    }
    data.insert("date".to_string(), json!(date_str));
    data.insert("time".to_string(), json!(time_str));
    if let Some(tz_off) = tz_offset_minutes {
        data.insert("tzOffsetMinutes".to_string(), json!(tz_off));
    }
    if let Some(tz) = timezone {
        data.insert("timezone".to_string(), json!(tz));
    }
    data.insert("latitudeDeg".to_string(), json!(lat));
    data.insert("longitudeDeg".to_string(), json!(lon));
    data.insert("houseSystem".to_string(), json!(house_system));
    data.insert("zodiac".to_string(), json!(zodiac));
    if let Some(py) = profection_year {
        data.insert("profectionYear".to_string(), json!(py));
    }

    json!({ "ok": true, "data": Value::Object(data) })
}

pub fn to_rust_birth_and_options(req: &Value) -> Result<Value, String> {
    let rec = req
        .as_object()
        .ok_or_else(|| "Expected object for WestNatalRequest".to_string())?;
    let date_s = rec
        .get("date")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Invalid date or time format.".to_string())?;
    let time_s = rec
        .get("time")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Invalid date or time format.".to_string())?;
    let (y, m, d) =
        parse_date_parts(date_s).ok_or_else(|| "Invalid date or time format.".to_string())?;
    let (hh, mm, ss) =
        parse_time_parts(time_s).ok_or_else(|| "Invalid date or time format.".to_string())?;

    let tz_off = resolve_tz_offset_minutes(
        y,
        m,
        d,
        hh,
        mm,
        ss,
        rec.get("tzOffsetMinutes").and_then(|v| v.as_f64()),
        rec.get("timezone").and_then(|v| v.as_str()),
    );
    let nd = NaiveDate::from_ymd_opt(y, m, d)
        .ok_or_else(|| "Invalid date or time format.".to_string())?;
    let nt = NaiveTime::from_hms_opt(hh, mm, ss)
        .ok_or_else(|| "Invalid date or time format.".to_string())?;
    let local_utc_ms = NaiveDateTime::new(nd, nt).and_utc().timestamp_millis();
    let utc_ms = local_utc_ms - (tz_off * 60_000.0).round() as i64;
    let utc_dt = chrono::DateTime::from_timestamp_millis(utc_ms)
        .ok_or_else(|| "UTC timestamp out of range".to_string())?;
    let utc_iso = utc_dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();

    let zodiac = rec
        .get("zodiac")
        .and_then(|v| v.as_str())
        .unwrap_or("tropical");
    let house_system = rec
        .get("houseSystem")
        .and_then(|v| v.as_str())
        .unwrap_or("placidus");
    let prof_target_year = rec
        .get("profectionYear")
        .and_then(|v| v.as_i64())
        .unwrap_or(2026);
    let profection_target_age = (prof_target_year - y as i64).clamp(0, 130);

    let mut birth = Map::new();
    if let Some(name) = rec.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        birth.insert("name".to_string(), json!(name));
    }
    birth.insert("utcIso".to_string(), json!(utc_iso));
    birth.insert(
        "latitudeDeg".to_string(),
        rec.get("latitudeDeg").cloned().unwrap_or(json!(0.0)),
    );
    birth.insert(
        "longitudeDeg".to_string(),
        rec.get("longitudeDeg").cloned().unwrap_or(json!(0.0)),
    );
    birth.insert("elevationMeters".to_string(), json!(0));
    if let Some(tz) = rec
        .get("timezone")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        birth.insert("timezoneId".to_string(), json!(tz));
    }

    Ok(json!({
        "birth": Value::Object(birth),
        "options": {
            "zodiac": zodiac,
            "ayanamsa": if zodiac == "sidereal" { "lahiri" } else { "none" },
            "houseSystem": house_system,
            "polarFallback": "whole_sign",
            "includeAsteroids": true,
            "includeMinorAspects": false,
            "includeHellenistic": true,
            "profectionTargetAge": profection_target_age,
        }
    }))
}

pub fn canonicalize_jcs_json(val: &Value) -> Result<String, String> {
    canonical_json(val)
}

pub fn compute_jcs_sha256_json(val: &Value) -> Result<String, String> {
    sha256_canonical(val)
}
