//! Full birth temporal normalization matching `packages/geo-time/src/canonical.ts`.

use crate::ephemeris::{BRANCHES_VI, floor_mod, format_iso_date, js_round};
use crate::geo::GeoIndex;
use crate::lunar::{LunarCache, compute_sexagenary_pillars};
use crate::solar_time::{branch_from_solar_ms_of_day, compute_true_solar_time};
use crate::types::{
    BoundaryUncertainty, CalendarMode, EphemerisTable, InputEcho, LateZiPolicy, LeapMonthPolicy,
    NormalizeBirthInput, NormalizedBirthTemporal, TimeMode, TimezoneQuery, TrueSolarTimeInput,
    TzRegimesSpec,
};
use crate::tz::resolve_historical_timezone;
use crate::vincenty::compute_migration_azimuth;

/// Normalize birth temporal inputs into a deterministic temporal, lunisolar, sexagenary,
/// uncertainty, and optional migration envelope.
pub fn normalize_birth_temporal(
    eph: &EphemerisTable,
    geo: &GeoIndex,
    tz_spec: &TzRegimesSpec,
    lunar_cache: &mut LunarCache,
    input: &NormalizeBirthInput,
) -> Result<NormalizedBirthTemporal, String> {
    let second = input.second.unwrap_or(0);
    let calendar_mode = input.calendar_mode.unwrap_or(CalendarMode::VnHistorical);
    let leap_month_policy = input.leap_month_policy.unwrap_or(LeapMonthPolicy::Keep);
    let late_zi_policy = input.late_zi_policy.unwrap_or(LateZiPolicy::NextDay);

    let location = geo.resolve_location(&input.location)?;
    let timezone = resolve_historical_timezone(
        tz_spec,
        &TimezoneQuery {
            year: input.year,
            month: input.month,
            day: input.day,
            hour: input.hour,
            minute: input.minute,
            second: Some(second),
            lat: Some(location.lat),
            lon: Some(location.lon),
            tz_zone: location.tz_zone,
            iana_time_zone: input.iana_time_zone.clone(),
        },
    )?;

    let true_solar_time = compute_true_solar_time(&TrueSolarTimeInput {
        year: input.year,
        month: input.month,
        day: input.day,
        hour: input.hour,
        minute: input.minute,
        second: Some(second),
        lon: location.lon,
        utc_offset_seconds: timezone.utc_offset_seconds,
    });

    let solar_term = eph.find_solar_term_at(true_solar_time.instant_unix_ms)?;
    let time_mode = input.time_mode;
    let use_civil_time = time_mode == Some(TimeMode::Civil);
    let civil_ms_of_day =
        ((input.hour as i64) * 3600 + (input.minute as i64) * 60 + (second as i64)) * 1000;
    let civil_shichen_branch = branch_from_solar_ms_of_day(civil_ms_of_day);
    let civil_is_late_zi = civil_shichen_branch == 0 && civil_ms_of_day >= 82_800_000;
    let active_epoch_day = if use_civil_time {
        true_solar_time.local_epoch_day
    } else {
        true_solar_time.true_solar_epoch_day
    };
    let active_shichen_branch = if use_civil_time {
        civil_shichen_branch
    } else {
        true_solar_time.shichen_branch
    };
    let active_is_late_zi = if use_civil_time {
        civil_is_late_zi
    } else {
        true_solar_time.is_late_zi
    };

    let lunar_vn = lunar_cache.solar_to_lunar(
        eph,
        active_epoch_day,
        CalendarMode::VnUtc7,
        leap_month_policy,
    );
    let lunar_cn = lunar_cache.solar_to_lunar(
        eph,
        active_epoch_day,
        CalendarMode::CnUtc8,
        leap_month_policy,
    );
    let lunar_active = match calendar_mode {
        CalendarMode::CnUtc8 => lunar_cn,
        CalendarMode::VnUtc7 => lunar_vn,
        CalendarMode::VnHistorical => {
            if timezone.decision_121_cp_lunar || timezone.utc_offset_seconds != 28_800 {
                lunar_vn
            } else {
                lunar_cn
            }
        }
    };

    let pillars = compute_sexagenary_pillars(
        eph,
        true_solar_time.instant_unix_ms,
        lunar_active.lunar_year,
        active_epoch_day,
        active_shichen_branch,
        active_is_late_zi,
        late_zi_policy,
    );

    let is_shichen_boundary_ambiguous = true_solar_time.seconds_to_shichen_boundary <= 900;
    let is_solar_term_boundary_ambiguous = solar_term.min_seconds_to_term_boundary <= 600;
    let mut candidate_shichen_branches = vec![true_solar_time.shichen_branch];
    if is_shichen_boundary_ambiguous {
        let ms_mod = ((true_solar_time.hour as i64) * 3600
            + (true_solar_time.minute as i64) * 60
            + true_solar_time.second as i64)
            * 1000;
        let nearest_odd_idx = js_round((ms_mod - 3_600_000) as f64 / 7_200_000.0);
        let boundary_ms = nearest_odd_idx * 7_200_000 + 3_600_000;
        let sb = true_solar_time.shichen_branch as i64;
        let adj = if ms_mod >= boundary_ms {
            floor_mod(sb - 1, 12) as usize
        } else {
            floor_mod(sb + 1, 12) as usize
        };
        if !candidate_shichen_branches.contains(&adj) {
            candidate_shichen_branches.push(adj);
        }
    }

    let migration = match &input.migration_destination {
        Some(dest_q) => {
            let dest = geo.resolve_location(dest_q)?;
            Some(compute_migration_azimuth(
                location.lat,
                location.lon,
                dest.lat,
                dest.lon,
            ))
        }
        None => None,
    };

    let is_boundary_ambiguous = is_shichen_boundary_ambiguous
        || is_solar_term_boundary_ambiguous
        || timezone.is_contested_zone
        || timezone.is_dst_gap_or_fold;

    let uncertainty = BoundaryUncertainty {
        is_shichen_boundary_ambiguous,
        seconds_to_shichen_boundary: true_solar_time.seconds_to_shichen_boundary,
        is_solar_term_boundary_ambiguous,
        min_seconds_to_term_boundary: solar_term.min_seconds_to_term_boundary,
        is_contested_timezone: timezone.is_contested_zone,
        is_dst_gap_or_fold: timezone.is_dst_gap_or_fold,
        wide_longitude_warning: location.wide_longitude_warning,
        is_boundary_ambiguous,
        candidate_shichen_branches,
    };

    Ok(NormalizedBirthTemporal {
        schema_version: "1.0.0".to_string(),
        input_echo: InputEcho {
            iso_wall_clock: format!(
                "{}T{:02}:{:02}:{:02}",
                format_iso_date(input.year, input.month, input.day),
                input.hour,
                input.minute,
                second
            ),
            calendar_mode,
            leap_month_policy,
            late_zi_policy,
            time_mode,
        },
        location,
        timezone,
        true_solar_time,
        effective_shichen_branch: if use_civil_time {
            Some(active_shichen_branch)
        } else {
            None
        },
        effective_shichen_branch_vi: if use_civil_time {
            Some(BRANCHES_VI[active_shichen_branch].to_string())
        } else {
            None
        },
        solar_term,
        lunar_vn,
        lunar_cn,
        lunar_active,
        pillars,
        uncertainty,
        migration,
    })
}
