//! Historical Vietnam timezone resolver (separating 1960–1975 North DRV UTC+7 vs South RVN UTC+8
//! across the 17th parallel) plus embedded IANA tzdb fallback via `chrono-tz`.

use crate::ephemeris::{epoch_day_from_civil, format_iso_date, js_round};
use crate::types::{TimezoneQuery, TimezoneResolution, TimezoneSource, TzRegimesSpec, VietnamTzZone};
use chrono::{Datelike, Timelike};
use chrono_tz::Tz;
use std::str::FromStr;

fn is_vn_iana_alias(iana: &str) -> bool {
    matches!(iana, "Asia/Ho_Chi_Minh" | "Asia/Saigon" | "Asia/Hanoi")
}

fn parse_wall_seconds(iso_wall: &str) -> Result<i64, String> {
    if iso_wall.len() < 19 {
        return Err(format!("Invalid ISO wall clock string: {iso_wall}"));
    }
    let year: i32 = iso_wall[0..4].parse().map_err(|e| format!("year: {e}"))?;
    let month: u32 = iso_wall[5..7].parse().map_err(|e| format!("month: {e}"))?;
    let day: u32 = iso_wall[8..10].parse().map_err(|e| format!("day: {e}"))?;
    let hour: i64 = iso_wall[11..13].parse().map_err(|e| format!("hour: {e}"))?;
    let minute: i64 = iso_wall[14..16].parse().map_err(|e| format!("minute: {e}"))?;
    let second: i64 = iso_wall[17..19].parse().map_err(|e| format!("second: {e}"))?;
    let ed = epoch_day_from_civil(year, month, day);
    Ok(ed * 86_400 + hour * 3600 + minute * 60 + second)
}

fn format_offset_label(offset_seconds: i64) -> String {
    let sign = if offset_seconds >= 0 { '+' } else { '-' };
    let abs = offset_seconds.abs();
    let hh = abs / 3600;
    let mm = (abs % 3600) / 60;
    let ss = abs % 60;
    if ss == 0 {
        format!("{sign}{hh:02}:{mm:02}")
    } else {
        format!("{sign}{hh:02}:{mm:02}:{ss:02}")
    }
}

fn resolve_intl_offset_seconds(
    iana_time_zone: &str,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> Result<(i64, bool), String> {
    let tz = Tz::from_str(iana_time_zone)
        .map_err(|_| format!("Unknown IANA timezone: {iana_time_zone}"))?;

    if let Some(naive) = chrono::NaiveDate::from_ymd_opt(year, month, day)
        .and_then(|d| d.and_hms_opt(hour, minute, second))
    {
        use chrono::{LocalResult, Offset, TimeZone};
        match tz.from_local_datetime(&naive) {
            LocalResult::Single(dt) => {
                let off = dt.offset().fix().local_minus_utc() as i64;
                let ts_ms = dt.timestamp_millis();
                let off_minus = chrono::DateTime::from_timestamp_millis(ts_ms - 3_600_000)
                    .map(|t| t.with_timezone(&tz).offset().fix().local_minus_utc() as i64)
                    .unwrap_or(off);
                let off_plus = chrono::DateTime::from_timestamp_millis(ts_ms + 3_600_000)
                    .map(|t| t.with_timezone(&tz).offset().fix().local_minus_utc() as i64)
                    .unwrap_or(off);
                return Ok((off, off_minus != off || off_plus != off));
            }
            LocalResult::Ambiguous(earliest, _latest) => {
                let off = earliest.offset().fix().local_minus_utc() as i64;
                return Ok((off, true));
            }
            LocalResult::None => {
                // Spring-forward gap: fall through to iterative offset resolution with ambiguous=true.
            }
        }
    }

    let wall_utc_ms = epoch_day_from_civil(year, month, day) * 86_400_000
        + ((hour as i64) * 3600 + (minute as i64) * 60 + second as i64) * 1000;

    let parts_to_utc_ms = |utc_guess_ms: i64| -> Result<i64, String> {
        let dt_utc = chrono::DateTime::from_timestamp_millis(utc_guess_ms)
            .ok_or_else(|| format!("Timestamp out of range: {utc_guess_ms}"))?;
        let local = dt_utc.with_timezone(&tz);
        let ed = epoch_day_from_civil(local.year(), local.month(), local.day());
        let sec = (local.hour() as i64) * 3600
            + (local.minute() as i64) * 60
            + (local.second() as i64);
        Ok(ed * 86_400_000 + sec * 1000)
    };

    let mut guess = wall_utc_ms;
    for _ in 0..3 {
        let local_at_guess = parts_to_utc_ms(guess)?;
        guess += wall_utc_ms - local_at_guess;
    }
    let offset_seconds = js_round((wall_utc_ms - guess) as f64 / 1000.0);

    let off_minus =
        js_round((parts_to_utc_ms(guess - 3_600_000)? - (guess - 3_600_000)) as f64 / 1000.0);
    let off_plus =
        js_round((parts_to_utc_ms(guess + 3_600_000)? - (guess + 3_600_000)) as f64 / 1000.0);

    Ok((
        offset_seconds,
        off_minus != offset_seconds || off_plus != offset_seconds,
    ))
}

impl TzRegimesSpec {
    /// Parse `vn_tz_regimes.json` from bytes without filesystem I/O.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse TzRegimesSpec: {e}"))
    }
}

/// Resolve historical timezone offset, contested regimes, and DST gap/fold state.
pub fn resolve_historical_timezone(
    spec: &TzRegimesSpec,
    query: &TimezoneQuery,
) -> Result<TimezoneResolution, String> {
    let sec = query.second.unwrap_or(0);
    let bb = &spec.vietnam_bounding_box;

    let in_vn_box = match (query.lat, query.lon) {
        (Some(lat), Some(lon)) => {
            lat >= bb.min_lat && lat <= bb.max_lat && lon >= bb.min_lon && lon <= bb.max_lon
        }
        _ => false,
    };

    let is_vn = query.tz_zone.is_some()
        || in_vn_box
        || query
            .iana_time_zone
            .as_deref()
            .is_some_and(is_vn_iana_alias)
        || (query.iana_time_zone.is_none() && query.lat.is_none() && query.lon.is_none());

    if is_vn {
        let zone = query.tz_zone.unwrap_or_else(|| {
            if query
                .lat
                .is_some_and(|lat| lat >= spec.parallel_17_lat_deg)
            {
                VietnamTzZone::VnNorthDrv
            } else {
                VietnamTzZone::VnSouthRvn
            }
        });
        let (zone_id, intervals) = match zone {
            VietnamTzZone::VnNorthDrv => ("VN_NORTH_DRV", &spec.zones.vn_north_drv),
            VietnamTzZone::VnSouthRvn => ("VN_SOUTH_RVN", &spec.zones.vn_south_rvn),
        };
        let local_iso = format!(
            "{}T{:02}:{:02}:{:02}",
            format_iso_date(query.year, query.month, query.day),
            query.hour,
            query.minute,
            sec
        );
        let local_sec = parse_wall_seconds(&local_iso)?;

        let mut matched_idx: Option<usize> = None;
        for (i, iv) in intervals.iter().enumerate() {
            if local_iso >= iv.start_local && local_iso < iv.end_local {
                matched_idx = Some(i);
                break;
            }
        }

        let mut is_gap_or_fold = false;
        let idx = match matched_idx {
            Some(i) => i,
            None => {
                let mut found = None;
                for (i, iv) in intervals.iter().enumerate() {
                    if local_iso < iv.start_local {
                        found = Some(i);
                        is_gap_or_fold = true;
                        break;
                    }
                }
                found.unwrap_or_else(|| intervals.len() - 1)
            }
        };

        let iv = &intervals[idx];
        if !is_gap_or_fold {
            if idx > 0 {
                let prev_iv = &intervals[idx - 1];
                if prev_iv.utc_offset_seconds != iv.utc_offset_seconds {
                    let diff = local_sec - parse_wall_seconds(&iv.start_local)?;
                    if (0..3600).contains(&diff) {
                        is_gap_or_fold = true;
                    }
                }
            }
            if idx + 1 < intervals.len() {
                let next_iv = &intervals[idx + 1];
                if next_iv.utc_offset_seconds != iv.utc_offset_seconds {
                    let diff = parse_wall_seconds(&iv.end_local)? - local_sec;
                    if diff > 0 && diff <= 3600 {
                        is_gap_or_fold = true;
                    }
                }
            }
        }

        return Ok(TimezoneResolution {
            source: TimezoneSource::VnRegime,
            zone_id: zone_id.to_string(),
            regime_id: iv.id.clone(),
            utc_offset_seconds: iv.utc_offset_seconds,
            utc_offset_label: iv.utc_offset_label.clone(),
            is_contested_zone: iv.is_contested_zone,
            candidate_offsets_seconds: iv.candidate_offsets_seconds.clone(),
            decision_121_cp_lunar: iv.decision_121_cp_lunar,
            is_dst_gap_or_fold: is_gap_or_fold,
            historical_note: iv.historical_note.clone(),
        });
    }

    let iana = query.iana_time_zone.as_deref().unwrap_or("UTC");
    let (offset_seconds, is_dst_gap_or_fold) = resolve_intl_offset_seconds(
        iana,
        query.year,
        query.month,
        query.day,
        query.hour,
        query.minute,
        sec,
    )?;

    Ok(TimezoneResolution {
        source: TimezoneSource::IntlIana,
        zone_id: iana.to_string(),
        regime_id: format!("IANA_{iana}"),
        utc_offset_seconds: offset_seconds,
        utc_offset_label: format_offset_label(offset_seconds),
        is_contested_zone: false,
        candidate_offsets_seconds: vec![offset_seconds],
        decision_121_cp_lunar: false,
        is_dst_gap_or_fold,
        historical_note: format!("OS Intl/IANA tzdb resolution for {iana}"),
    })
}
