//! Trạch Nhật Electional Engine (12 Trực, 28 Tú, Hoàng/Hắc Đạo day & 6 hours,
//! Nguyệt Kỵ / Tam Nương / Sát Chủ / Thọ Tử / Dương Công Kỵ Nhật, and personal resonance scoring).

use crate::ephemeris::{
    BRANCHES_VI, MS_PER_DAY, STEMS_VI, civil_from_epoch_day, epoch_day_from_civil, floor_mod,
    format_iso_date, is_valid_civil_date, js_round,
};
use crate::geo::{GeoIndex, has_control_char};
use crate::jcs::sha256_canonical;
use crate::lunar::{LunarCache, compute_sexagenary_pillars};
use crate::types::{
    CalendarMode, ElectionalActivity, ElectionalAxiomSpec, ElectionalDayResult, ElectionalHourSlot,
    ElectionalLunarDate, ElectionalPersonalProfile, ElectionalRating, ElectionalTrucInfo,
    ElectionalTu28Info, EphemerisTable, EvaluateElectionalDayInput, FindAuspiciousDatesInput,
    FindAuspiciousDatesPayload, FindAuspiciousDatesResult, LateZiPolicy, LeapMonthPolicy,
    LocationQuery, ResolvedLocation, TimezoneQuery, TzRegimesSpec,
};
use crate::tz::resolve_historical_timezone;
use std::collections::HashSet;

pub const ELECTIONAL_MAX_RANGE_DAYS: i64 = 93;

impl ElectionalAxiomSpec {
    /// Parse `specs/axioms/electional.json` from bytes without filesystem I/O.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes)
            .map_err(|e| format!("Failed to parse ElectionalAxiomSpec: {e}"))
    }
}

struct ParsedCivilDate {
    year: i32,
    month: u32,
    day: u32,
    epoch_day: i64,
    iso_date: String,
}

fn parse_civil_date(date_str: &str, field_name: &str) -> Result<ParsedCivilDate, String> {
    let bytes = date_str.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(format!(
            "Field '{field_name}' must match YYYY-MM-DD, got '{date_str}'"
        ));
    }
    let year: i32 = date_str[0..4].parse().map_err(|e| format!("{e}"))?;
    let month: u32 = date_str[5..7].parse().map_err(|e| format!("{e}"))?;
    let day: u32 = date_str[8..10].parse().map_err(|e| format!("{e}"))?;
    if !is_valid_civil_date(year, month, day) {
        return Err(format!(
            "Invalid Gregorian civil date for '{field_name}': '{date_str}'"
        ));
    }
    if !(1900..=2100).contains(&year) {
        return Err(format!(
            "Date '{date_str}' outside ephemeris range [1900-01-01..2100-12-31]"
        ));
    }
    Ok(ParsedCivilDate {
        year,
        month,
        day,
        epoch_day: epoch_day_from_civil(year, month, day),
        iso_date: format_iso_date(year, month, day),
    })
}

/// Normalize an activity slug or alias against `ElectionalAxiomSpec`.
pub fn normalize_electional_activity(
    raw: Option<&str>,
    spec: &ElectionalAxiomSpec,
) -> Result<ElectionalActivity, String> {
    let Some(raw_str) = raw else {
        return Ok("tong-quat".to_string());
    };
    if has_control_char(raw_str) {
        return Err("Electional activity contains forbidden control characters".to_string());
    }
    let key = raw_str.trim().to_lowercase();
    if key.is_empty() {
        return Err("Electional activity cannot be empty".to_string());
    }
    if spec.activities.contains_key(&key) {
        return Ok(key);
    }
    if let Some(aliased) = spec.activity_aliases.get(&key) {
        if spec.activities.contains_key(aliased) {
            return Ok(aliased.clone());
        }
    }
    Err(format!("Unknown electional activity: '{raw_str}'"))
}

fn validate_location_query(loc: &LocationQuery) -> Result<(), String> {
    match loc {
        LocationQuery::NameOrCode(s) => {
            if has_control_char(s) {
                return Err("Field 'location' contains forbidden control characters".to_string());
            }
            if s.trim().is_empty() {
                return Err("Field 'location' cannot be empty".to_string());
            }
        }
        LocationQuery::Object(obj) => {
            if let Some(code) = &obj.code {
                if has_control_char(code) {
                    return Err(
                        "Field 'location.code' contains forbidden control characters".to_string(),
                    );
                }
            }
            if let Some(name) = &obj.name {
                if has_control_char(name) {
                    return Err(
                        "Field 'location.name' contains forbidden control characters".to_string(),
                    );
                }
            }
            if obj.lat.is_some() || obj.lon.is_some() {
                match (obj.lat, obj.lon) {
                    (Some(la), Some(lo))
                        if la.is_finite()
                            && (-90.0..=90.0).contains(&la)
                            && lo.is_finite()
                            && (-180.0..=180.0).contains(&lo) => {}
                    _ => {
                        return Err(
                            "Field 'location' coordinates must be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])"
                                .to_string(),
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_personal(p: &ElectionalPersonalProfile) -> Result<(), String> {
    if p.natal_year_stem_index > 9 {
        return Err(format!(
            "Field 'personal.natalYearStemIndex' must be an integer in [0, 9], got {}",
            p.natal_year_stem_index
        ));
    }
    if p.natal_year_branch_index > 11 {
        return Err(format!(
            "Field 'personal.natalYearBranchIndex' must be an integer in [0, 11], got {}",
            p.natal_year_branch_index
        ));
    }
    if let Some(s) = p.natal_day_stem_index {
        if s > 9 {
            return Err(format!(
                "Field 'personal.natalDayStemIndex' must be an integer in [0, 9], got {s}"
            ));
        }
    }
    if let Some(b) = p.natal_day_branch_index {
        if b > 11 {
            return Err(format!(
                "Field 'personal.natalDayBranchIndex' must be an integer in [0, 11], got {b}"
            ));
        }
    }
    if let Some(m) = p.menh_branch_index {
        if m > 11 {
            return Err(format!(
                "Field 'personal.menhBranchIndex' must be an integer in [0, 11], got {m}"
            ));
        }
    }
    if let Some(ref d) = p.dung_than_element_vi {
        if has_control_char(d) {
            return Err(
                "Field 'personal.dungThanElementVi' must be a string without control characters"
                    .to_string(),
            );
        }
    }
    if let Some(ref h) = p.hy_than_element_vi {
        if has_control_char(h) {
            return Err(
                "Field 'personal.hyThanElementVi' must be a string without control characters"
                    .to_string(),
            );
        }
    }
    if let Some(ref klist) = p.ky_than_elements_vi {
        for el in klist {
            if has_control_char(el) {
                return Err(
                    "Field 'personal.kyThanElementsVi' entries must be strings without control characters"
                        .to_string(),
                );
            }
        }
    }
    Ok(())
}

fn tier_from_score(score: i64) -> &'static str {
    if score >= 80 {
        "Đại Cát"
    } else if score >= 65 {
        "Thuận Lợi"
    } else if score >= 48 {
        "Trung Hòa"
    } else if score >= 32 {
        "Cần Lưu Tâm"
    } else {
        "Đại Kỵ"
    }
}

fn dedup_preserve_order(items: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn eval_day_internal(
    eph: &EphemerisTable,
    tz_spec: &TzRegimesSpec,
    spec: &ElectionalAxiomSpec,
    lunar_cache: &mut LunarCache,
    loc: &ResolvedLocation,
    year: i32,
    month: u32,
    day: u32,
    epoch_day: i64,
    activity: &str,
    calendar_mode: CalendarMode,
    personal: Option<&ElectionalPersonalProfile>,
) -> Result<ElectionalDayResult, String> {
    let (offset_seconds, effective_cal) = match calendar_mode {
        CalendarMode::VnUtc7 => (25_200, CalendarMode::VnUtc7),
        CalendarMode::CnUtc8 => (28_800, CalendarMode::CnUtc8),
        CalendarMode::VnHistorical => {
            let tz = resolve_historical_timezone(
                tz_spec,
                &TimezoneQuery {
                    year,
                    month,
                    day,
                    hour: 12,
                    minute: 0,
                    second: Some(0),
                    lat: Some(loc.lat),
                    lon: Some(loc.lon),
                    tz_zone: loc.tz_zone,
                    iana_time_zone: None,
                },
            )?;
            let eff = if tz.decision_121_cp_lunar || tz.utc_offset_seconds != 28_800 {
                CalendarMode::VnUtc7
            } else {
                CalendarMode::CnUtc8
            };
            (tz.utc_offset_seconds, eff)
        }
    };

    let instant_unix_ms = epoch_day * MS_PER_DAY + 43_200_000 - offset_seconds * 1000;
    let lunar = lunar_cache.solar_to_lunar(eph, epoch_day, effective_cal, LeapMonthPolicy::Keep);
    let solar_term = eph.find_solar_term_at(instant_unix_ms)?;
    let pillars = compute_sexagenary_pillars(
        eph,
        instant_unix_ms,
        lunar.lunar_year,
        epoch_day,
        6,
        false,
        LateZiPolicy::NextDay,
    );

    let jdn = epoch_day + 2_440_588;
    let day_stem = pillars.day_pillar.stem_index;
    let day_branch = pillars.day_pillar.branch_index;
    let day_branch_vi = BRANCHES_VI[day_branch];
    let can_chi_day = pillars.day_pillar.label_vi.clone();
    let bazi_month_branch = pillars.bazi_month_pillar.branch_index;

    let truc_index = floor_mod(day_branch as i64 - bazi_month_branch as i64, 12) as usize;
    let truc = &spec.truc_12[truc_index];
    let tu28_index = floor_mod(jdn + 11, 28) as usize;
    let tu = &spec.tu_28[tu28_index];

    let thanh_long_day_start = floor_mod(((bazi_month_branch as i64) % 6) * 2 + 8, 12);
    let god_index = floor_mod(day_branch as i64 - thanh_long_day_start, 12) as usize;
    let spirit = &spec.hoang_dao_spirits_12[god_index];
    let hoang_dao_day = spirit.is_hoang_dao;

    let thanh_long_hour_start = floor_mod(((day_branch as i64) % 6) * 2 + 8, 12);
    let first_hour_stem = (day_stem % 5) * 2;
    let mut hoang_dao_hours = Vec::with_capacity(6);
    for (h, &branch_vi) in BRANCHES_VI.iter().enumerate() {
        let h_god_idx = floor_mod(h as i64 - thanh_long_hour_start, 12) as usize;
        let h_spirit = &spec.hoang_dao_spirits_12[h_god_idx];
        if !h_spirit.is_hoang_dao {
            continue;
        }
        let h_stem = (first_hour_stem + h) % 10;
        let is_personal_clash = personal.is_some_and(|p| {
            floor_mod(h as i64 - p.natal_year_branch_index as i64, 12) == 6
                || p.natal_day_branch_index
                    .is_some_and(|db| floor_mod(h as i64 - db as i64, 12) == 6)
        });
        hoang_dao_hours.push(ElectionalHourSlot {
            branch_index: h,
            branch_vi: branch_vi.to_string(),
            can_chi_vi: format!("{} {}", STEMS_VI[h_stem], branch_vi),
            time_range: spec.shichen_time_ranges[h].clone(),
            god_vi: h_spirit.name_vi.clone(),
            is_personal_clash,
        });
    }

    let act_spec = &spec.activities[activity];
    let act_label = &act_spec.label_vi;
    let mut score = spec.base_score as f64;
    let mut taboos = Vec::new();
    let mut clash_reasons = Vec::new();
    let mut auspicious_reasons = Vec::new();

    score += truc.base_score_delta as f64;
    if truc.suitable_activities.iter().any(|a| a == activity) {
        score += 5.0;
        auspicious_reasons.push(format!("Trực {} hợp {}", truc.name_vi, act_label));
    } else if truc.avoid_activities.iter().any(|a| a == activity) {
        score -= 6.0;
        clash_reasons.push(format!("Trực {} bất lợi cho {}", truc.name_vi, act_label));
    } else if truc.rating == ElectionalRating::Cat {
        auspicious_reasons.push(format!("Trực {} thuộc cát trực", truc.name_vi));
    }
    if truc_index == 6 {
        taboos.push("Nguyệt Phá".to_string());
        clash_reasons.push("Nguyệt Phá (Trực Phá): Nhật chi xung Nguyệt lệnh".to_string());
    }

    score += tu.base_score_delta as f64;
    if tu.suitable_activities.iter().any(|a| a == activity) {
        score += 3.0;
        auspicious_reasons.push(format!("Sao {} cát lợi cho {}", tu.full_name_vi, act_label));
    } else if tu.avoid_activities.iter().any(|a| a == activity) {
        score -= 4.0;
        clash_reasons.push(format!("Sao {} kỵ {}", tu.full_name_vi, act_label));
    } else if tu.rating == ElectionalRating::Cat {
        auspicious_reasons.push(format!("Sao {} thuộc cát tú", tu.full_name_vi));
    } else if tu.rating == ElectionalRating::Hung {
        clash_reasons.push(format!("Sao {} thuộc hung tú", tu.full_name_vi));
    }

    score += spirit.base_score_delta as f64;
    if hoang_dao_day {
        auspicious_reasons.push(format!("Ngày Hoàng Đạo ({})", spirit.name_vi));
    } else {
        clash_reasons.push(format!("Ngày Hắc Đạo ({})", spirit.name_vi));
    }

    let scale = act_spec.taboo_penalty_scale;
    let tr = &spec.taboo_rules;
    if tr.nguyet_ky_days.contains(&lunar.lunar_day) {
        score -= 10.0 * scale;
        taboos.push("Nguyệt Kỵ".to_string());
        clash_reasons.push(format!(
            "Phạm ngày Nguyệt Kỵ (ngày {} âm lịch)",
            lunar.lunar_day
        ));
    }
    if tr.tam_nuong_days.contains(&lunar.lunar_day) {
        score -= 10.0 * scale;
        taboos.push("Tam Nương".to_string());
        clash_reasons.push(format!(
            "Phạm ngày Tam Nương (ngày {} âm lịch)",
            lunar.lunar_day
        ));
    }
    let m_idx = (lunar.lunar_month as usize) - 1;
    if tr.sat_chu_by_lunar_month[m_idx] == day_branch {
        score -= 14.0 * scale;
        taboos.push("Sát Chủ".to_string());
        clash_reasons.push(format!(
            "Phạm ngày Sát Chủ (tháng {} âm lịch, chi {})",
            lunar.lunar_month, day_branch_vi
        ));
    }
    if tr.tho_tu_by_lunar_month[m_idx] == day_branch {
        score -= 12.0 * scale;
        taboos.push("Thọ Tử".to_string());
        clash_reasons.push(format!(
            "Phạm ngày Thọ Tử (tháng {} âm lịch, chi {})",
            lunar.lunar_month, day_branch_vi
        ));
    }
    if tr
        .duong_cong_ky_pairs
        .iter()
        .any(|&[m, d]| m == lunar.lunar_month && d == lunar.lunar_day)
    {
        score -= 12.0 * scale;
        taboos.push("Dương Công Kỵ Nhật".to_string());
        clash_reasons.push(format!(
            "Phạm Dương Công Kỵ Nhật ({}/{} âm lịch)",
            lunar.lunar_day, lunar.lunar_month
        ));
    }

    if let Some(p) = personal {
        let day_stem_el = &spec.stem_elements_vi[day_stem];
        let day_branch_el = &spec.branch_elements_vi[day_branch];
        let n_year_branch = p.natal_year_branch_index;
        let n_year_branch_vi = BRANCHES_VI[n_year_branch];

        if floor_mod(day_branch as i64 - n_year_branch as i64, 12) == 6 {
            score -= 26.0;
            clash_reasons.push(format!(
                "Xung Thái Tuế bản mệnh (ngày {} lục xung tuổi {})",
                day_branch_vi, n_year_branch_vi
            ));
        }

        if let Some(n_day_branch) = p.natal_day_branch_index {
            let n_day_branch_vi = BRANCHES_VI[n_day_branch];
            if floor_mod(day_branch as i64 - n_day_branch as i64, 12) == 6 {
                let has_stem_clash = p.natal_day_stem_index.is_some_and(|nds| {
                    spec.element_controls.get(day_stem_el) == Some(&spec.stem_elements_vi[nds])
                        && day_stem % 2 == nds % 2
                });
                if has_stem_clash {
                    let nds = p.natal_day_stem_index.expect("checked");
                    score -= 28.0;
                    clash_reasons.push(format!(
                        "Thiên Khắc Địa Xung Nhật Trụ ({} khắc xung {} {})",
                        can_chi_day, STEMS_VI[nds], n_day_branch_vi
                    ));
                } else {
                    score -= 20.0;
                    clash_reasons.push(format!(
                        "Xung Nhật Chi bản mệnh (ngày {} lục xung chi ngày {})",
                        day_branch_vi, n_day_branch_vi
                    ));
                }
            }
        }

        if let Some(menh_b) = p.menh_branch_index {
            if menh_b != n_year_branch
                && Some(menh_b) != p.natal_day_branch_index
                && floor_mod(day_branch as i64 - menh_b as i64, 12) == 6
            {
                score -= 10.0;
                clash_reasons.push(format!(
                    "Xung cung Mệnh Tử Vi (ngày {} xung cung Mệnh {})",
                    day_branch_vi, BRANCHES_VI[menh_b]
                ));
            }
        }

        if let Some(ref ky_list) = p.ky_than_elements_vi {
            if !ky_list.is_empty()
                && (ky_list.iter().any(|e| e == day_stem_el)
                    || ky_list.iter().any(|e| e == day_branch_el))
            {
                score -= 10.0;
                clash_reasons.push(format!(
                    "Ngũ hành ngày ({}/{}) chạm Kỵ Thần bản mệnh",
                    day_stem_el, day_branch_el
                ));
            }
        }

        if let Some(ref dung) = p.dung_than_element_vi {
            if day_stem_el == dung || day_branch_el == dung {
                score += 12.0;
                auspicious_reasons.push(format!("Đắc Dụng Thần Bát Tự (ngũ hành {})", dung));
            } else if let Some(ref hy) = p.hy_than_element_vi {
                if day_stem_el == hy || day_branch_el == hy {
                    score += 7.0;
                    auspicious_reasons.push(format!("Hợp Hỷ Thần Bát Tự (ngũ hành {})", hy));
                }
            }
        } else if let Some(ref hy) = p.hy_than_element_vi {
            if day_stem_el == hy || day_branch_el == hy {
                score += 7.0;
                auspicious_reasons.push(format!("Hợp Hỷ Thần Bát Tự (ngũ hành {})", hy));
            }
        }

        let ref_branch = p.natal_day_branch_index.unwrap_or(n_year_branch);
        let ref_label = if p.natal_day_branch_index.is_some() {
            "Nhật Chi"
        } else {
            "Thái Tuế"
        };
        let ref_branch_vi = BRANCHES_VI[ref_branch];
        if spec.luc_hop_partner[day_branch] == ref_branch {
            score += 8.0;
            auspicious_reasons.push(format!(
                "Lục Hợp {} ({} – {})",
                ref_label, day_branch_vi, ref_branch_vi
            ));
        } else if day_branch != ref_branch
            && spec.tam_hop_group[day_branch] == spec.tam_hop_group[ref_branch]
        {
            score += 6.0;
            auspicious_reasons.push(format!(
                "Tam Hợp {} ({} – {})",
                ref_label, day_branch_vi, ref_branch_vi
            ));
        }
        if p.natal_day_branch_index.is_some_and(|ndb| ndb != n_year_branch)
            && spec.luc_hop_partner[day_branch] == n_year_branch
        {
            score += 5.0;
            auspicious_reasons.push(format!(
                "Lục Hợp Thái Tuế ({} – {})",
                day_branch_vi, n_year_branch_vi
            ));
        }

        let ref_stem = p.natal_day_stem_index.unwrap_or(p.natal_year_stem_index);
        if spec.thien_at_quy_nhan_by_stem[ref_stem].contains(&day_branch) {
            score += 6.0;
            auspicious_reasons.push(format!("Đắc Thiên Ất Quý Nhân ({})", day_branch_vi));
        }
        if spec.loc_than_by_stem[ref_stem] == day_branch {
            score += 5.0;
            auspicious_reasons.push(format!("Đắc Lộc Thần ({})", day_branch_vi));
        }
    }

    let final_score = js_round(score).clamp(0, 100);
    let lunar_label = format!(
        "{:02}/{:02}{}/{} ÂL",
        lunar.lunar_day,
        lunar.lunar_month,
        if lunar.is_leap_month { " (Nhuận)" } else { "" },
        lunar.lunar_year
    );

    Ok(ElectionalDayResult {
        date: format_iso_date(year, month, day),
        epoch_day,
        jdn,
        lunar_date: ElectionalLunarDate {
            year: lunar.lunar_year,
            month: lunar.lunar_month,
            day: lunar.lunar_day,
            is_leap_month: lunar.is_leap_month,
            label_vi: lunar_label,
        },
        solar_term_vi: solar_term.term_name_vi,
        can_chi_year: pillars.bazi_year_pillar.label_vi,
        can_chi_month: pillars.bazi_month_pillar.label_vi,
        can_chi_day,
        day_stem_index: day_stem,
        day_branch_index: day_branch,
        bazi_month_branch_index: bazi_month_branch,
        truc_12: ElectionalTrucInfo {
            index: truc.index,
            id: truc.id.clone(),
            name_vi: truc.name_vi.clone(),
            han_zi: truc.han_zi.clone(),
            rating: truc.rating,
            is_nguyet_pha: truc_index == 6,
            summary_vi: truc.summary_vi.clone(),
        },
        tu_28: ElectionalTu28Info {
            index: tu.index,
            name_vi: tu.name_vi.clone(),
            han_zi: tu.han_zi.clone(),
            full_name_vi: tu.full_name_vi.clone(),
            element_vi: tu.element_vi.clone(),
            quadrant_vi: tu.quadrant_vi.clone(),
            rating: tu.rating,
            summary_vi: tu.summary_vi.clone(),
        },
        hoang_dao_day,
        hoang_dao_god_index: god_index,
        hoang_dao_god_vi: spirit.name_vi.clone(),
        hoang_dao_hours,
        taboos: dedup_preserve_order(taboos),
        score: final_score,
        tier_vi: tier_from_score(final_score).to_string(),
        clash_reasons: dedup_preserve_order(clash_reasons),
        auspicious_reasons: dedup_preserve_order(auspicious_reasons),
    })
}

/// Evaluate Trạch Nhật quality for a single date (`1900-01-01..2100-12-31`).
#[allow(clippy::too_many_arguments)]
pub fn evaluate_electional_day(
    eph: &EphemerisTable,
    geo: &GeoIndex,
    tz_spec: &TzRegimesSpec,
    spec: &ElectionalAxiomSpec,
    lunar_cache: &mut LunarCache,
    input: &EvaluateElectionalDayInput,
) -> Result<ElectionalDayResult, String> {
    let parsed = parse_civil_date(&input.date, "date")?;
    let activity = normalize_electional_activity(input.activity.as_deref(), spec)?;
    let calendar_mode = input.calendar_mode.unwrap_or(CalendarMode::VnHistorical);
    if let Some(ref p) = input.personal {
        validate_personal(p)?;
    }
    let loc_query = match &input.location {
        Some(lq) => {
            validate_location_query(lq)?;
            lq.clone()
        }
        None => LocationQuery::NameOrCode("Hà Nội".to_string()),
    };
    let loc = geo.resolve_location(&loc_query)?;

    eval_day_internal(
        eph,
        tz_spec,
        spec,
        lunar_cache,
        &loc,
        parsed.year,
        parsed.month,
        parsed.day,
        parsed.epoch_day,
        &activity,
        calendar_mode,
        input.personal.as_ref(),
    )
}

/// Evaluate a date range (up to 93 days inclusive), rank `topDays`, and sign with RFC 8785 SHA-256.
#[allow(clippy::too_many_arguments)]
pub fn find_auspicious_dates(
    eph: &EphemerisTable,
    geo: &GeoIndex,
    tz_spec: &TzRegimesSpec,
    spec: &ElectionalAxiomSpec,
    lunar_cache: &mut LunarCache,
    input: &FindAuspiciousDatesInput,
) -> Result<FindAuspiciousDatesResult, String> {
    let start = parse_civil_date(&input.start_date, "startDate")?;
    let end = match &input.end_date {
        Some(e) => parse_civil_date(e, "endDate")?,
        None => parse_civil_date(&input.start_date, "startDate")?,
    };
    if end.epoch_day < start.epoch_day {
        return Err(format!(
            "endDate ('{}') must be on or after startDate ('{}')",
            end.iso_date, start.iso_date
        ));
    }
    let max_span = if spec.max_range_days > 0 {
        spec.max_range_days
    } else {
        ELECTIONAL_MAX_RANGE_DAYS
    };
    let total_days = end.epoch_day - start.epoch_day + 1;
    if total_days > max_span {
        return Err(format!(
            "Date range spans {total_days} days, exceeding maximum allowed {max_span} days"
        ));
    }

    let activity = normalize_electional_activity(input.activity.as_deref(), spec)?;
    let calendar_mode = input.calendar_mode.unwrap_or(CalendarMode::VnHistorical);
    let top_n = input.top_n.unwrap_or(5);
    if top_n < 1 || (top_n as i64) > max_span {
        return Err(format!(
            "Field 'topN' must be an integer in [1, {max_span}], got {top_n}"
        ));
    }
    if let Some(ref p) = input.personal {
        validate_personal(p)?;
    }
    let loc_query = match &input.location {
        Some(lq) => {
            validate_location_query(lq)?;
            lq.clone()
        }
        None => LocationQuery::NameOrCode("Hà Nội".to_string()),
    };
    let loc = geo.resolve_location(&loc_query)?;

    let mut days = Vec::with_capacity(total_days as usize);
    for ep in start.epoch_day..=end.epoch_day {
        let (y, m, d) = civil_from_epoch_day(ep);
        days.push(eval_day_internal(
            eph,
            tz_spec,
            spec,
            lunar_cache,
            &loc,
            y,
            m,
            d,
            ep,
            &activity,
            calendar_mode,
            input.personal.as_ref(),
        )?);
    }

    let mut top_days = days.clone();
    top_days.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.date.cmp(&b.date)));
    top_days.truncate(top_n);

    let payload = FindAuspiciousDatesPayload {
        basis: spec.basis.clone(),
        calendar_mode,
        location: loc.canonical_name,
        start_date: start.iso_date,
        end_date: end.iso_date,
        activity,
        personalized: input.personal.is_some(),
        total_days_evaluated: days.len(),
        days,
        top_days,
    };

    let sha256 = sha256_canonical(&payload)?;

    Ok(FindAuspiciousDatesResult {
        sha256,
        basis: payload.basis,
        calendar_mode: payload.calendar_mode,
        location: payload.location,
        start_date: payload.start_date,
        end_date: payload.end_date,
        activity: payload.activity,
        personalized: payload.personalized,
        total_days_evaluated: payload.total_days_evaluated,
        days: payload.days,
        top_days: payload.top_days,
    })
}
