//! Pure-Rust 1:1 port of `vanmenh/api/_lib/validation.ts`.
//!
//! Validates every Vận Mệnh API request payload (`locationQuery`, `calendarConvert`, `birthInput`,
//! `chartBundle`, `rectificationInit`, `rectificationStep`, `hopBan`, `expertAsk`, `trachNhat`)
//! with identical Vietnamese error messages and Frozen Contract `v0.7.0` semantics.

use serde_json::{Map, Value, json};
use sovana_geo_time::{
    ELECTIONAL_MAX_RANGE_DAYS, GeoTimeContext, civil_from_epoch_day, epoch_day_from_civil,
    get_civil_month_days, is_valid_civil_date, normalize_electional_activity,
};
use std::collections::HashSet;

fn has_control_chars(s: &str) -> bool {
    s.chars().any(|c| {
        let cp = c as u32;
        cp <= 0x1F || (0x7F..=0x9F).contains(&cp)
    })
}

fn bad(msg: impl Into<String>) -> Value {
    json!({ "ok": false, "message": msg.into() })
}

fn ok(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

fn as_obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}

fn parse_int_in_range(raw: Option<&Value>, min: i64, max: i64) -> Option<i64> {
    let v = raw?;
    if let Some(i) = v.as_i64() {
        return (i >= min && i <= max).then_some(i);
    }
    if let Some(f) = v.as_f64() {
        if f.is_finite() && f.fract() == 0.0 {
            let i = f as i64;
            if i as f64 == f && i >= min && i <= max {
                return Some(i);
            }
        }
    }
    None
}

fn is_valid_silo(s: &str) -> bool {
    matches!(s, "nam-phai" | "toan-thu" | "bac-phai-phi-tinh")
}

fn is_valid_geng_variant(s: &str) -> bool {
    matches!(
        s,
        "default"
            | "duong-vu-am-dong"
            | "duong-vu-dong-am"
            | "duong-vu-phu-dong"
            | "duong-vu-phu-tuong"
            | "duong-vu-dong-tuong"
    )
}

fn is_valid_liuyao_focus(s: &str) -> bool {
    matches!(
        s,
        "Phụ Mẫu" | "Huynh Đệ" | "Tử Tôn" | "Thê Tài" | "Quan Quỷ" | "Thế" | "Ứng"
    )
}

fn is_valid_life_event_category(s: &str) -> bool {
    matches!(
        s,
        "RELOCATION" | "CAREER_EXAM" | "FINANCE_LOSS" | "RELATIONSHIP" | "HEALTH_ACCIDENT"
    )
}

fn is_valid_expert_topic(s: &str) -> bool {
    matches!(
        s,
        "cong-danh" | "tien-bac" | "tinh-duyen" | "nha-dat" | "suc-khoe" | "con-cai" | "nam-hien-tai"
    )
}

fn parse_calendar_mode(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        None => Some("VN_HISTORICAL"),
        Some(v) => match v.as_str()? {
            "VN_UTC7" => Some("VN_UTC7"),
            "CN_UTC8" => Some("CN_UTC8"),
            "VN_HISTORICAL" => Some("VN_HISTORICAL"),
            _ => None,
        },
    }
}

fn parse_leap_month_policy(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        None => Some("keep"),
        Some(v) => match v.as_str()? {
            "keep" => Some("keep"),
            "split-15" => Some("split-15"),
            "next-month" => Some("next-month"),
            "prev-month" => Some("prev-month"),
            _ => None,
        },
    }
}

fn parse_late_zi_policy(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        None => Some("next-day"),
        Some(v) => match v.as_str()? {
            "next-day" => Some("next-day"),
            "current-day" => Some("current-day"),
            _ => None,
        },
    }
}

fn parse_certainty_mode(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        None => Some("EXACT_TIME"),
        Some(v) => match v.as_str()? {
            "EXACT_TIME" => Some("EXACT_TIME"),
            "TIME_WINDOW" => Some("TIME_WINDOW"),
            "UNKNOWN" => Some("UNKNOWN"),
            _ => None,
        },
    }
}

fn parse_time_window(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        None => Some("SANG"),
        Some(v) => match v.as_str()? {
            "SANG" => Some("SANG"),
            "TRUA" => Some("TRUA"),
            "CHIEU" => Some("CHIEU"),
            "TOI" => Some("TOI"),
            "DEM" => Some("DEM"),
            _ => None,
        },
    }
}

fn utc7_year_from_ms(now_ms: i64) -> i64 {
    let vn_ms = now_ms + 7 * 3_600_000;
    let epoch_day = vn_ms.div_euclid(1000).div_euclid(86_400);
    let (y, _, _) = civil_from_epoch_day(epoch_day);
    y as i64
}

fn present<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    obj.get(key)
}

fn coalesce<'a>(obj: &'a Map<String, Value>, a: &str, b: &str) -> Option<&'a Value> {
    match obj.get(a) {
        Some(v) if !v.is_null() => Some(v),
        _ => obj.get(b),
    }
}

pub fn validate_location_query(q: &str, limit_raw: Option<&str>) -> Value {
    if q.chars().count() > 120 {
        return bad("Từ khóa tìm kiếm địa danh không được vượt quá 120 ký tự.");
    }
    if has_control_chars(q) {
        return bad("Từ khóa địa danh chứa ký tự điều khiển không hợp lệ.");
    }
    let mut limit = 10i64;
    if let Some(lr) = limit_raw {
        if !lr.is_empty() {
            if !lr.bytes().all(|b| b.is_ascii_digit()) {
                return bad("Tham số limit phải là số nguyên từ 1 đến 20.");
            }
            let Ok(n) = lr.parse::<i64>() else {
                return bad("Tham số limit phải nằm trong khoảng 1..20.");
            };
            if !(1..=20).contains(&n) {
                return bad("Tham số limit phải nằm trong khoảng 1..20.");
            }
            limit = n;
        }
    }
    ok(json!({ "q": q.trim(), "limit": limit }))
}

pub fn validate_calendar_convert_body(body: &Map<String, Value>) -> Value {
    let mode = body.get("mode").and_then(|v| v.as_str()).unwrap_or("");
    if mode != "solar-to-lunar" && mode != "lunar-to-solar" {
        return bad("mode phải là \"solar-to-lunar\" hoặc \"lunar-to-solar\".");
    }
    let Some(year) = parse_int_in_range(body.get("year"), 1900, 2100) else {
        return bad("year phải là số nguyên trong khoảng 1900..2100.");
    };
    let Some(month) = parse_int_in_range(body.get("month"), 1, 12) else {
        return bad("month phải là số nguyên trong khoảng 1..12.");
    };
    let max_day = if mode == "solar-to-lunar" {
        get_civil_month_days(year as i32, month as u32).unwrap_or(31) as i64
    } else {
        30
    };
    let Some(day) = parse_int_in_range(body.get("day"), 1, max_day) else {
        return bad(format!(
            "day phải là số nguyên hợp lệ trong khoảng 1..{max_day}."
        ));
    };
    let is_leap = match body.get("isLeapMonth") {
        None => false,
        Some(v) => match v.as_bool() {
            Some(b) => b,
            None => return bad("isLeapMonth phải là boolean."),
        },
    };
    let Some(calendar_mode) = parse_calendar_mode(body.get("calendarMode")) else {
        return bad("calendarMode không hợp lệ.");
    };
    let Some(leap_month_policy) = parse_leap_month_policy(body.get("leapMonthPolicy")) else {
        return bad("leapMonthPolicy không hợp lệ.");
    };
    let location = match body.get("location") {
        None => "Hà Nội".to_string(),
        Some(v) => {
            let Some(s) = v.as_str() else {
                return bad("location phải là chuỗi.");
            };
            if has_control_chars(s) {
                return bad("location chứa ký tự điều khiển không hợp lệ.");
            }
            let t = s.trim();
            if t.chars().count() > 120 {
                return bad("location không được vượt quá 120 ký tự.");
            }
            if t.is_empty() {
                "Hà Nội".to_string()
            } else {
                t.to_string()
            }
        }
    };
    ok(json!({
        "mode": mode,
        "year": year,
        "month": month,
        "day": day,
        "isLeapMonth": is_leap,
        "calendarMode": calendar_mode,
        "leapMonthPolicy": leap_month_policy,
        "location": location,
    }))
}

pub fn validate_birth_input(raw: &Map<String, Value>, now_ms: i64) -> Result<Value, String> {
    let name_raw = coalesce(raw, "name", "fullName");
    let full_name = match name_raw {
        None => String::new(),
        Some(v) => {
            let Some(s) = v.as_str() else {
                return Err("name/fullName phải là chuỗi.".to_string());
            };
            if has_control_chars(s) {
                return Err("Họ tên chứa ký tự điều khiển không hợp lệ.".to_string());
            }
            let t = s.trim();
            if t.chars().count() > 120 {
                return Err("Họ tên không được vượt quá 120 ký tự.".to_string());
            }
            t.to_string()
        }
    };

    let gender = match raw.get("gender") {
        None | Some(Value::Null) => "male",
        Some(v) => match v.as_str() {
            Some("male") => "male",
            Some("female") => "female",
            _ => return Err("gender phải là \"male\" hoặc \"female\".".to_string()),
        },
    };

    let Some(year) = parse_int_in_range(raw.get("year"), 1900, 2100) else {
        return Err("year phải là số nguyên trong khoảng 1900..2100.".to_string());
    };
    let Some(month) = parse_int_in_range(raw.get("month"), 1, 12) else {
        return Err("month phải là số nguyên trong khoảng 1..12.".to_string());
    };
    let max_day = get_civil_month_days(year as i32, month as u32).unwrap_or(31) as i64;
    let Some(day) = parse_int_in_range(raw.get("day"), 1, max_day) else {
        return Err(format!(
            "day không hợp lệ cho tháng {month}/{year} (1..{max_day})."
        ));
    };

    let hour_val = match raw.get("hour") {
        None | Some(Value::Null) => json!(12),
        Some(v) => v.clone(),
    };
    let Some(hour) = parse_int_in_range(Some(&hour_val), 0, 23) else {
        return Err("hour phải là số nguyên trong khoảng 0..23.".to_string());
    };

    let min_val = match raw.get("minute") {
        None | Some(Value::Null) => json!(0),
        Some(v) => v.clone(),
    };
    let Some(minute) = parse_int_in_range(Some(&min_val), 0, 59) else {
        return Err("minute phải là số nguyên trong khoảng 0..59.".to_string());
    };

    let Some(calendar_mode) = parse_calendar_mode(raw.get("calendarMode")) else {
        return Err("calendarMode không hợp lệ.".to_string());
    };
    let Some(leap_month_policy) = parse_leap_month_policy(raw.get("leapMonthPolicy")) else {
        return Err("leapMonthPolicy không hợp lệ.".to_string());
    };
    let Some(late_zi_policy) = parse_late_zi_policy(raw.get("lateZiPolicy")) else {
        return Err("lateZiPolicy không hợp lệ.".to_string());
    };

    let time_mode = match raw.get("timeMode") {
        None => "civil",
        Some(v) => match v.as_str() {
            Some("civil") => "civil",
            Some("true-solar") => "true-solar",
            _ => return Err("timeMode phải là \"civil\" hoặc \"true-solar\".".to_string()),
        },
    };

    let birth_loc_raw = if raw.contains_key("birthLocation") {
        raw.get("birthLocation")
    } else {
        raw.get("location")
    };
    let birth_location = match birth_loc_raw {
        None => "Hà Nội".to_string(),
        Some(v) => {
            let Some(s) = v.as_str() else {
                return Err("birthLocation phải là chuỗi.".to_string());
            };
            if has_control_chars(s) {
                return Err("birthLocation chứa ký tự điều khiển không hợp lệ.".to_string());
            }
            let t = s.trim();
            if t.chars().count() > 120 {
                return Err("birthLocation không được vượt quá 120 ký tự.".to_string());
            }
            if t.is_empty() {
                "Hà Nội".to_string()
            } else {
                t.to_string()
            }
        }
    };

    let current_location = match raw.get("currentLocation") {
        None => String::new(),
        Some(v) => {
            let Some(s) = v.as_str() else {
                return Err("currentLocation phải là chuỗi.".to_string());
            };
            if has_control_chars(s) {
                return Err("currentLocation chứa ký tự điều khiển không hợp lệ.".to_string());
            }
            let t = s.trim();
            if t.chars().count() > 120 {
                return Err("currentLocation không được vượt quá 120 ký tự.".to_string());
            }
            t.to_string()
        }
    };

    let active_silo = match raw.get("activeSilo") {
        None | Some(Value::Null) => "nam-phai",
        Some(v) => match v.as_str() {
            Some(s) if is_valid_silo(s) => s,
            _ => {
                return Err(
                    "activeSilo phải là \"nam-phai\", \"toan-thu\" hoặc \"bac-phai-phi-tinh\"."
                        .to_string(),
                );
            }
        },
    };

    let geng_raw = coalesce(raw, "gengSihuaVariant", "gengVariant");
    let mut geng_sihua_variant: Option<&str> = None;
    if let Some(v) = geng_raw {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(s) = v.as_str().filter(|s| is_valid_geng_variant(s)) else {
                return Err("gengSihuaVariant không hợp lệ.".to_string());
            };
            geng_sihua_variant = Some(s);
        }
    }

    let ty_val = match raw.get("targetYear") {
        None | Some(Value::Null) => json!(utc7_year_from_ms(now_ms)),
        Some(v) => v.clone(),
    };
    let Some(target_year) = parse_int_in_range(Some(&ty_val), 1900, 2100) else {
        return Err("targetYear phải là số nguyên trong khoảng 1900..2100.".to_string());
    };

    let cm_raw = coalesce(raw, "birthTimeMode", "hourCertaintyMode");
    let Some(hour_certainty_mode) =
        parse_certainty_mode(cm_raw.filter(|v| !v.is_null()))
    else {
        return Err("birthTimeMode / hourCertaintyMode không hợp lệ.".to_string());
    };

    let tw_raw = coalesce(raw, "twinPosition", "birthTimeWindow");
    let Some(birth_time_window) =
        parse_time_window(tw_raw.filter(|v| !v.is_null()))
    else {
        return Err("twinPosition / birthTimeWindow không hợp lệ.".to_string());
    };

    let hospital_verified_hour = match raw.get("hospitalVerifiedHour") {
        None => false,
        Some(v) => match v.as_bool() {
            Some(b) => b,
            None => return Err("hospitalVerifiedHour phải là boolean.".to_string()),
        },
    };

    let mut locked_shichen_branch: Option<i64> = None;
    if let Some(v) = raw.get("lockedShichenBranch") {
        if !v.is_null() {
            let Some(parsed) = parse_int_in_range(Some(v), 0, 11) else {
                return Err(
                    "lockedShichenBranch phải là null hoặc số nguyên 0..11.".to_string(),
                );
            };
            locked_shichen_branch = Some(parsed);
        }
    }

    let career_category = match raw.get("careerCategory") {
        None => "finance_business".to_string(),
        Some(v) => {
            let Some(s) = v.as_str() else {
                return Err("careerCategory phải là chuỗi.".to_string());
            };
            if has_control_chars(s) {
                return Err("careerCategory chứa ký tự điều khiển không hợp lệ.".to_string());
            }
            let t = s.trim();
            if t.chars().count() > 64 {
                return Err("careerCategory không được vượt quá 64 ký tự.".to_string());
            }
            if t.is_empty() {
                "finance_business".to_string()
            } else {
                t.to_string()
            }
        }
    };

    let id = match raw.get("id").and_then(|v| v.as_str()) {
        Some(s) => {
            if has_control_chars(s) {
                return Err("id chứa ký tự điều khiển không hợp lệ.".to_string());
            }
            let t = s.trim();
            if !t.is_empty() && t.chars().count() <= 64 {
                t.to_string()
            } else {
                "api".to_string()
            }
        }
        None => "api".to_string(),
    };

    let mut out = Map::new();
    out.insert("id".to_string(), json!(id));
    out.insert("fullName".to_string(), json!(full_name));
    out.insert("gender".to_string(), json!(gender));
    out.insert("year".to_string(), json!(year));
    out.insert("month".to_string(), json!(month));
    out.insert("day".to_string(), json!(day));
    out.insert("hour".to_string(), json!(hour));
    out.insert("minute".to_string(), json!(minute));
    out.insert("calendarMode".to_string(), json!(calendar_mode));
    out.insert("leapMonthPolicy".to_string(), json!(leap_month_policy));
    out.insert("lateZiPolicy".to_string(), json!(late_zi_policy));
    out.insert("timeMode".to_string(), json!(time_mode));
    out.insert("birthLocation".to_string(), json!(birth_location));
    out.insert("currentLocation".to_string(), json!(current_location));
    out.insert("activeSilo".to_string(), json!(active_silo));
    if let Some(gv) = geng_sihua_variant {
        out.insert("gengSihuaVariant".to_string(), json!(gv));
    }
    out.insert("targetYear".to_string(), json!(target_year));
    out.insert("hourCertaintyMode".to_string(), json!(hour_certainty_mode));
    out.insert("birthTimeWindow".to_string(), json!(birth_time_window));
    out.insert(
        "hospitalVerifiedHour".to_string(),
        json!(hospital_verified_hour),
    );
    out.insert(
        "lockedShichenBranch".to_string(),
        match locked_shichen_branch {
            Some(b) => json!(b),
            None => Value::Null,
        },
    );
    out.insert("careerCategory".to_string(), json!(career_category));

    Ok(Value::Object(out))
}

fn validate_answers_array(raw: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(v) = raw else {
        return Ok(vec![]);
    };
    if v.is_null() {
        return Ok(vec![]);
    }
    let Some(arr) = v.as_array() else {
        return Err("answers phải là một mảng.".to_string());
    };
    if arr.len() > 12 {
        return Err("Số lượng answers vượt quá giới hạn (12).".to_string());
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(obj) = item.as_object() else {
            return Err("Mỗi phần tử trong answers phải là object.".to_string());
        };
        let q_id = obj.get("questionId").and_then(|x| x.as_str());
        let opt_id = obj.get("optionId").and_then(|x| x.as_str());
        let (Some(q), Some(o)) = (q_id, opt_id) else {
            return Err(
                "questionId và optionId phải là chuỗi hợp lệ không rỗng <= 64 ký tự.".to_string(),
            );
        };
        if q.trim().is_empty()
            || o.trim().is_empty()
            || q.chars().count() > 64
            || o.chars().count() > 64
            || has_control_chars(q)
            || has_control_chars(o)
        {
            return Err(
                "questionId và optionId phải là chuỗi hợp lệ không rỗng <= 64 ký tự.".to_string(),
            );
        }
        let tq = q.trim().to_string();
        if !seen.insert(tq.clone()) {
            return Err(format!("Câu hỏi '{tq}' bị lặp lại trong mảng answers."));
        }
        out.push(json!({ "questionId": tq, "optionId": o.trim() }));
    }
    Ok(out)
}

fn validate_life_events_array(raw: Option<&Value>) -> Result<Option<Vec<Value>>, String> {
    let Some(v) = raw else {
        return Ok(None);
    };
    if v.is_null() {
        return Ok(None);
    }
    let Some(arr) = v.as_array() else {
        return Err("lifeEvents phải là một mảng.".to_string());
    };
    if arr.len() > 5 {
        return Err("Số lượng lifeEvents tối đa là 5 mốc biến cố.".to_string());
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(obj) = item.as_object() else {
            return Err(
                "Mỗi phần tử trong lifeEvents phải là object { year, category }.".to_string(),
            );
        };
        let Some(year) = parse_int_in_range(obj.get("year"), 1900, 2100) else {
            return Err("year trong lifeEvents phải là số nguyên trong khoảng 1900..2100.".to_string());
        };
        let Some(cat) = obj
            .get("category")
            .and_then(|x| x.as_str())
            .filter(|s| is_valid_life_event_category(s))
        else {
            return Err("category trong lifeEvents phải là RELOCATION, CAREER_EXAM, FINANCE_LOSS, RELATIONSHIP hoặc HEALTH_ACCIDENT.".to_string());
        };
        out.push(json!({ "year": year, "category": cat }));
    }
    if out.is_empty() {
        Ok(None)
    } else {
        Ok(Some(out))
    }
}

fn validate_head_to_head_choice(raw: Option<&Value>) -> Result<Option<&'static str>, String> {
    let Some(v) = raw else {
        return Ok(None);
    };
    if v.is_null() {
        return Ok(None);
    }
    match v.as_str() {
        Some("A") => Ok(Some("A")),
        Some("B") => Ok(Some("B")),
        Some("UNSURE") => Ok(Some("UNSURE")),
        _ => Err("headToHeadChoice phải là \"A\", \"B\" hoặc \"UNSURE\".".to_string()),
    }
}

fn parse_rect_status(raw: Option<&Value>) -> Result<Option<&'static str>, String> {
    let Some(v) = raw else {
        return Ok(None);
    };
    if v.is_null() {
        return Ok(None);
    }
    match v.as_str() {
        Some("IN_PROGRESS") => Ok(Some("IN_PROGRESS")),
        Some("LOCKED") => Ok(Some("LOCKED")),
        Some("INVARIANT_INTERSECTION") => Ok(Some("INVARIANT_INTERSECTION")),
        Some("HOSPITAL_VERIFIED") => Ok(Some("HOSPITAL_VERIFIED")),
        _ => Err("rectStatus không hợp lệ.".to_string()),
    }
}

pub fn validate_chart_bundle_body(body: &Map<String, Value>, now_ms: i64) -> Value {
    let birth_obj = body
        .get("birthInput")
        .and_then(as_obj)
        .unwrap_or(body);
    let mut birth_data = match validate_birth_input(birth_obj, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };

    let mut custom_coin_lines: Value = Value::Null;
    if let Some(raw_lines) = body.get("customCoinLines") {
        if !raw_lines.is_null() {
            let Some(arr) = raw_lines.as_array() else {
                return bad(
                    "customCoinLines phải là null hoặc mảng gồm đúng 6 số nguyên (6..9).",
                );
            };
            if arr.len() != 6 {
                return bad(
                    "customCoinLines phải là null hoặc mảng gồm đúng 6 số nguyên (6..9).",
                );
            }
            let mut parsed = Vec::with_capacity(6);
            for v in arr {
                let Some(n) = parse_int_in_range(Some(v), 6, 9) else {
                    return bad("Mỗi hào trong customCoinLines phải là 6, 7, 8 hoặc 9.");
                };
                parsed.push(json!(n));
            }
            custom_coin_lines = Value::Array(parsed);
        }
    }

    let mut inquiry_now_ms = now_ms;
    if let Some(v) = body.get("inquiryNowMs") {
        if !v.is_null() {
            let Some(f) = v.as_f64().filter(|f| f.is_finite() && *f >= 0.0 && *f <= 4_102_444_800_000.0)
            else {
                return bad("inquiryNowMs không hợp lệ.");
            };
            inquiry_now_ms = f.trunc() as i64;
        }
    }

    let answers = match validate_answers_array(coalesce(body, "rectAnswers", "rectificationAnswers"))
    {
        Ok(a) => a,
        Err(m) => return bad(m),
    };

    let rect_status = match parse_rect_status(body.get("rectStatus")) {
        Ok(s) => s,
        Err(m) => return bad(m),
    };

    let top_geng = coalesce(body, "gengSihuaVariant", "gengVariant");
    if let Some(v) = top_geng {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(s) = v.as_str().filter(|s| is_valid_geng_variant(s)) else {
                return bad("gengSihuaVariant không hợp lệ.");
            };
            if let Some(obj) = birth_data.as_object_mut() {
                obj.insert("gengSihuaVariant".to_string(), json!(s));
            }
        }
    }

    let focus_raw = coalesce(body, "focusRelative", "liuyaoFocusRelative");
    let mut focus_relative: Option<&str> = None;
    if let Some(v) = focus_raw {
        if !v.is_null() && v.as_str() != Some("") {
            let Some(s) = v.as_str().filter(|s| is_valid_liuyao_focus(s)) else {
                return bad("focusRelative không hợp lệ.");
            };
            focus_relative = Some(s);
        }
    }

    let mut out = Map::new();
    out.insert("birthInput".to_string(), birth_data);
    out.insert("customCoinLines".to_string(), custom_coin_lines);
    if let Some(fr) = focus_relative {
        out.insert("focusRelative".to_string(), json!(fr));
    }
    out.insert("inquiryNowMs".to_string(), json!(inquiry_now_ms));
    out.insert("rectAnswers".to_string(), Value::Array(answers));
    out.insert(
        "rectStatus".to_string(),
        match rect_status {
            Some(s) => json!(s),
            None => Value::Null,
        },
    );
    ok(Value::Object(out))
}

pub fn validate_rectification_init_body(body: &Map<String, Value>, now_ms: i64) -> Value {
    let birth_obj = body.get("birthInput").and_then(as_obj).unwrap_or(body);
    let birth_data = match validate_birth_input(birth_obj, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };
    let events = match validate_life_events_array(body.get("lifeEvents")) {
        Ok(e) => e,
        Err(m) => return bad(m),
    };
    let mut out = Map::new();
    out.insert("birthInput".to_string(), birth_data);
    if let Some(evs) = events {
        out.insert("lifeEvents".to_string(), Value::Array(evs));
    }
    ok(Value::Object(out))
}

pub fn validate_rectification_step_body(body: &Map<String, Value>, now_ms: i64) -> Value {
    let Some(birth_obj) = body.get("birthInput").and_then(as_obj) else {
        return bad("Thiếu đối tượng birthInput trong yêu cầu.");
    };
    let birth_data = match validate_birth_input(birth_obj, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };
    let answers = match validate_answers_array(body.get("answers")) {
        Ok(a) => a,
        Err(m) => return bad(m),
    };
    let events = match validate_life_events_array(body.get("lifeEvents")) {
        Ok(e) => e,
        Err(m) => return bad(m),
    };
    let h2h = match validate_head_to_head_choice(body.get("headToHeadChoice")) {
        Ok(h) => h,
        Err(m) => return bad(m),
    };
    let mut out = Map::new();
    out.insert("birthInput".to_string(), birth_data);
    out.insert("answers".to_string(), Value::Array(answers));
    if let Some(evs) = events {
        out.insert("lifeEvents".to_string(), Value::Array(evs));
    }
    if let Some(c) = h2h {
        out.insert("headToHeadChoice".to_string(), json!(c));
    }
    ok(Value::Object(out))
}

pub fn validate_hop_ban_body(body: &Map<String, Value>, now_ms: i64) -> Value {
    let (Some(obj_a), Some(obj_b)) = (
        body.get("personA").and_then(as_obj),
        body.get("personB").and_then(as_obj),
    ) else {
        return bad("Yêu cầu Hợp bàn cần đủ thông tin của cả personA và personB.");
    };
    let data_a = match validate_birth_input(obj_a, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };
    let data_b = match validate_birth_input(obj_b, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };

    let silo_raw = body
        .get("activeSilo")
        .filter(|v| !v.is_null())
        .or_else(|| data_a.get("activeSilo"));
    let active_silo = match silo_raw.and_then(|v| v.as_str()) {
        Some(s) if is_valid_silo(s) => s.to_string(),
        _ => return bad("activeSilo phải là \"nam-phai\", \"toan-thu\" hoặc \"bac-phai-phi-tinh\"."),
    };

    let ty_val = body
        .get("targetYear")
        .filter(|v| !v.is_null())
        .cloned()
        .or_else(|| data_a.get("targetYear").cloned())
        .unwrap_or_else(|| json!(utc7_year_from_ms(now_ms)));
    let Some(target_year) = parse_int_in_range(Some(&ty_val), 1900, 2100) else {
        return bad("targetYear phải là số nguyên trong khoảng 1900..2100.");
    };

    let mut mode: Option<&str> = None;
    if let Some(raw_mode) = body.get("mode") {
        let Some(s) = raw_mode
            .as_str()
            .filter(|s| matches!(*s, "HON_NHAN" | "HOP_TAC" | "CHA_ME_CON_CAI"))
        else {
            return bad("mode phải là \"HON_NHAN\", \"HOP_TAC\" hoặc \"CHA_ME_CON_CAI\".");
        };
        mode = Some(s);
    }

    let mut out = Map::new();
    out.insert("personA".to_string(), data_a);
    out.insert("personB".to_string(), data_b);
    out.insert("activeSilo".to_string(), json!(active_silo));
    out.insert("targetYear".to_string(), json!(target_year));
    if let Some(m) = mode {
        out.insert("mode".to_string(), json!(m));
    }
    ok(Value::Object(out))
}

pub fn validate_expert_ask_body(body: &Map<String, Value>, now_ms: i64) -> Value {
    let Some(birth_obj) = body.get("birthInput").and_then(as_obj) else {
        return bad("Thiếu đối tượng birthInput trong yêu cầu hỏi chuyên gia.");
    };
    let birth_data = match validate_birth_input(birth_obj, now_ms) {
        Ok(v) => v,
        Err(m) => return bad(m),
    };
    let answers = match validate_answers_array(coalesce(body, "rectAnswers", "rectificationAnswers"))
    {
        Ok(a) => a,
        Err(m) => return bad(m),
    };
    let rect_status = match parse_rect_status(body.get("rectStatus")) {
        Ok(s) => s,
        Err(m) => return bad(m),
    };
    let mut topic_id: Option<&str> = None;
    if let Some(raw_topic) = body.get("topicId") {
        if !raw_topic.is_null() && raw_topic.as_str() != Some("") {
            let Some(s) = raw_topic.as_str().filter(|s| is_valid_expert_topic(s)) else {
                return bad("Chủ đề câu hỏi không hợp lệ.");
            };
            topic_id = Some(s);
        }
    }
    let Some(raw_q_input) = body.get("questionText").and_then(|v| v.as_str()) else {
        return bad("Vui lòng nhập câu hỏi hoặc chọn một câu hỏi gợi ý.");
    };
    if has_control_chars(raw_q_input) {
        return bad("Câu hỏi chứa ký tự điều khiển không hợp lệ.");
    }
    let raw_q = raw_q_input.trim();
    if raw_q.chars().count() < 2 {
        return bad("Vui lòng nhập câu hỏi hoặc chọn một câu hỏi gợi ý.");
    }
    if raw_q.chars().count() > 600 {
        return bad("Câu hỏi tối đa 600 ký tự để bảo đảm phân tích tập trung.");
    }
    let mut out = Map::new();
    out.insert("birthInput".to_string(), birth_data);
    out.insert("rectAnswers".to_string(), Value::Array(answers));
    out.insert(
        "rectStatus".to_string(),
        match rect_status {
            Some(s) => json!(s),
            None => Value::Null,
        },
    );
    if let Some(t) = topic_id {
        out.insert("topicId".to_string(), json!(t));
    }
    out.insert("questionText".to_string(), json!(raw_q));
    ok(Value::Object(out))
}

fn parse_iso_civil_date_field(
    raw: Option<&Value>,
    field_name: &str,
) -> Result<(String, i64), String> {
    let Some(s) = raw.and_then(|v| v.as_str()) else {
        return Err(format!(
            "{field_name} phải là chuỗi ngày định dạng YYYY-MM-DD."
        ));
    };
    if has_control_chars(s) {
        return Err(format!(
            "{field_name} chứa ký tự điều khiển không hợp lệ."
        ));
    }
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(format!("{field_name} phải đúng định dạng YYYY-MM-DD."));
    }
    let year: i32 = trimmed[0..4].parse().map_err(|_| format!("{field_name} không hợp lệ."))?;
    let month: u32 = trimmed[5..7].parse().map_err(|_| format!("{field_name} không hợp lệ."))?;
    let day: u32 = trimmed[8..10].parse().map_err(|_| format!("{field_name} không hợp lệ."))?;
    if !(1900..=2100).contains(&year) {
        return Err(format!(
            "{field_name} phải nằm trong khoảng 1900-01-01 đến 2100-12-31."
        ));
    }
    if !is_valid_civil_date(year, month, day) {
        return Err(format!("{field_name} không phải là ngày dương lịch hợp lệ."));
    }
    Ok((
        format!("{year:04}-{month:02}-{day:02}"),
        epoch_day_from_civil(year, month, day),
    ))
}

fn validate_trach_nhat_location(raw: Option<&Value>, fallback: &str) -> Result<Value, String> {
    let Some(v) = raw else {
        return Ok(json!(fallback));
    };
    if v.is_null() {
        return Ok(json!(fallback));
    }
    if let Some(s) = v.as_str() {
        if has_control_chars(s) {
            return Err("location chứa ký tự điều khiển không hợp lệ.".to_string());
        }
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err("location không được để trống.".to_string());
        }
        if trimmed.chars().count() > 120 {
            return Err("location không được vượt quá 120 ký tự.".to_string());
        }
        return Ok(json!(trimmed));
    }
    let Some(obj) = v.as_object() else {
        return Err("location phải là chuỗi địa danh hoặc đối tượng tọa độ hợp lệ.".to_string());
    };
    let code = if let Some(cv) = obj.get("code") {
        let Some(cs) = cv.as_str() else {
            return Err("location.code không hợp lệ.".to_string());
        };
        if has_control_chars(cs) || cs.trim().chars().count() > 120 {
            return Err("location.code không hợp lệ.".to_string());
        }
        let t = cs.trim();
        (!t.is_empty()).then_some(t)
    } else {
        None
    };
    let name = if let Some(nv) = obj.get("name") {
        let Some(ns) = nv.as_str() else {
            return Err("location.name không hợp lệ.".to_string());
        };
        if has_control_chars(ns) || ns.trim().chars().count() > 120 {
            return Err("location.name không hợp lệ.".to_string());
        }
        let t = ns.trim();
        (!t.is_empty()).then_some(t)
    } else {
        None
    };
    let lat_v = obj.get("lat");
    let lon_v = obj.get("lon");
    let coords = if lat_v.is_some() || lon_v.is_some() {
        let (Some(lat), Some(lon)) = (
            lat_v.and_then(|x| x.as_f64()),
            lon_v.and_then(|x| x.as_f64()),
        ) else {
            return Err("Tọa độ location phải nằm trong chuẩn WGS-84 (lat [-90..90], lon [-180..180]).".to_string());
        };
        if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) || !lon.is_finite() || !(-180.0..=180.0).contains(&lon) {
            return Err("Tọa độ location phải nằm trong chuẩn WGS-84 (lat [-90..90], lon [-180..180]).".to_string());
        }
        Some((lat, lon))
    } else {
        None
    };
    if code.is_none() && name.is_none() && coords.is_none() {
        return Err(
            "Đối tượng location phải cung cấp code, name hoặc cặp tọa độ lat/lon.".to_string(),
        );
    }
    let mut out = Map::new();
    if let Some(c) = code {
        out.insert("code".to_string(), json!(c));
    }
    if let Some(n) = name {
        out.insert("name".to_string(), json!(n));
    }
    if let Some((lat, lon)) = coords {
        out.insert("lat".to_string(), json!(lat));
        out.insert("lon".to_string(), json!(lon));
    }
    Ok(Value::Object(out))
}

pub fn validate_trach_nhat_body(
    geo: &GeoTimeContext,
    body: &Map<String, Value>,
    now_ms: i64,
) -> Value {
    let (start_iso, start_ep) = match parse_iso_civil_date_field(body.get("startDate"), "startDate")
    {
        Ok(x) => x,
        Err(m) => return bad(m),
    };
    let (end_iso, end_ep) = match body.get("endDate") {
        None | Some(Value::Null) => (start_iso.clone(), start_ep),
        Some(v) if v.as_str() == Some("") => (start_iso.clone(), start_ep),
        Some(v) => match parse_iso_civil_date_field(Some(v), "endDate") {
            Ok(x) => x,
            Err(m) => return bad(m),
        },
    };
    if end_ep < start_ep {
        return bad("endDate phải lớn hơn hoặc bằng startDate.");
    }
    let span_days = end_ep - start_ep + 1;
    if span_days > ELECTIONAL_MAX_RANGE_DAYS {
        return bad(format!(
            "Khoảng ngày tra cứu ({span_days} ngày) vượt quá giới hạn tối đa {ELECTIONAL_MAX_RANGE_DAYS} ngày."
        ));
    }

    let mut activity = "tong-quat".to_string();
    if let Some(raw_act) = body.get("activity") {
        if !raw_act.is_null() {
            let Some(s) = raw_act.as_str() else {
                return bad("activity phải là chuỗi hợp lệ.");
            };
            if has_control_chars(s) {
                return bad("activity chứa ký tự điều khiển không hợp lệ.");
            }
            if s.trim().is_empty() || s.chars().count() > 64 {
                return bad("activity không được rỗng và tối đa 64 ký tự.");
            }
            match normalize_electional_activity(Some(s), &geo.electional) {
                Ok(act) => {
                    activity = serde_json::to_value(act)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_else(|| "tong-quat".to_string());
                }
                Err(_) => {
                    return bad(format!(
                        "Loại việc (activity) không được hỗ trợ: '{}'.",
                        s.trim()
                    ));
                }
            }
        }
    }

    let mut birth_input: Option<Value> = None;
    let raw_birth = if body.contains_key("birthInput") {
        body.get("birthInput")
    } else {
        body.get("birth")
    };
    if let Some(rb) = raw_birth {
        if !rb.is_null() {
            let Some(b_obj) = rb.as_object() else {
                return bad("birthInput phải là một đối tượng hợp lệ.");
            };
            match validate_birth_input(b_obj, now_ms) {
                Ok(b) => birth_input = Some(b),
                Err(m) => return bad(m),
            }
        }
    }

    let cm_raw = present(body, "calendarMode")
        .filter(|v| !v.is_null())
        .or_else(|| birth_input.as_ref().and_then(|b| b.get("calendarMode")));
    let Some(calendar_mode) = parse_calendar_mode(cm_raw) else {
        return bad("calendarMode không hợp lệ.");
    };

    let fallback_loc = birth_input
        .as_ref()
        .and_then(|b| b.get("birthLocation"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Hà Nội");
    let location = match validate_trach_nhat_location(body.get("location"), fallback_loc) {
        Ok(l) => l,
        Err(m) => return bad(m),
    };

    let top_n_val = body
        .get("topN")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!(5));
    let Some(top_n) = parse_int_in_range(Some(&top_n_val), 1, ELECTIONAL_MAX_RANGE_DAYS) else {
        return bad(format!(
            "topN phải là số nguyên trong khoảng 1..{ELECTIONAL_MAX_RANGE_DAYS}."
        ));
    };

    let mut out = Map::new();
    if let Some(bi) = birth_input {
        out.insert("birthInput".to_string(), bi);
    }
    out.insert("startDate".to_string(), json!(start_iso));
    out.insert("endDate".to_string(), json!(end_iso));
    out.insert("activity".to_string(), json!(activity));
    out.insert("location".to_string(), location);
    out.insert("calendarMode".to_string(), json!(calendar_mode));
    out.insert("topN".to_string(), json!(top_n));
    ok(Value::Object(out))
}
