//! High-level deterministic Western astrology chart & timing engine
//! (`cast_western_natal`, `compute_transits`, `compute_synastry`,
//! `compute_profections`, `compute_solar_return`, `compute_lunar_return`),
//! all carrying RFC 8785 JCS SHA-256 verification digests.

use crate::aspects::{compute_cross_aspects, compute_natal_aspects};
use crate::hellenistic::{
    compute_annual_profection, compute_lots, compute_sect, evaluate_dignities,
};
use crate::houses::{assign_house, compute_houses};
use crate::types::{
    BirthMomentInput, BodyPlacement, CompositeMidpoint, DignitySummary, HellenisticSection,
    HouseSystemId, NatalRequest, NatalResponse, ProfectionResponse, ReturnChartResponse,
    SynastryRequest, SynastryResponse, TransitsRequest, TransitsResponse, WestChartOptions,
    WestError, ZodiacSign, CONTRACT_VERSION, ENGINE_VERSION,
};
use crate::zodiac::{apply_zodiac_longitude, compute_ayanamsa_deg};
use sovana_ephemeris::time::{jd_ut_to_jd_tt, normalize_deg, parse_utc_iso_to_jd_ut, wrap_deg_signed, SEC_PER_DAY};
use sovana_ephemeris::{BodyId, EphemerisEngine};
use sovana_geo_time::sha256_canonical;

/// Canonical RFC 8785 JCS SHA-256 hash over serialized payload excluding the `sha256` field itself.
pub fn compute_contract_sha256<T: serde::Serialize>(payload: &T) -> Result<String, WestError> {
    let mut val = serde_json::to_value(payload)
        .map_err(|e| WestError::Serialization(e.to_string()))?;
    if let Some(obj) = val.as_object_mut() {
        obj.remove("sha256");
    }
    sha256_canonical(&val).map_err(WestError::Serialization)
}

pub(crate) fn validate_birth_input(b: &BirthMomentInput) -> Result<(), WestError> {
    if !b.latitude_deg.is_finite() || !(-90.0..=90.0).contains(&b.latitude_deg) {
        return Err(WestError::InvalidInput(format!(
            "latitudeDeg out of range [-90, 90]: {}",
            b.latitude_deg
        )));
    }
    if !b.longitude_deg.is_finite() || !(-180.0..=180.0).contains(&b.longitude_deg) {
        return Err(WestError::InvalidInput(format!(
            "longitudeDeg out of range [-180, 180]: {}",
            b.longitude_deg
        )));
    }
    if !b.elevation_meters.is_finite() {
        return Err(WestError::InvalidInput(
            "elevationMeters must be finite".into(),
        ));
    }
    if let Some(ref name) = b.name {
        if name.len() > 120 {
            return Err(WestError::InvalidInput(
                "name exceeds maxLength 120".into(),
            ));
        }
    }
    Ok(())
}

fn validate_options(opts: &WestChartOptions) -> Result<(), WestError> {
    if let Some(age) = opts.profection_target_age {
        if age > 130 {
            return Err(WestError::InvalidInput(format!(
                "profectionTargetAge exceeds 130: {age}"
            )));
        }
    }
    Ok(())
}

fn build_placements(
    eph: &EphemerisEngine<'_>,
    jd_tt: f64,
    ayanamsa_deg: f64,
    include_asteroids: bool,
    cusps_deg: &[f64; 12],
    effective_system: HouseSystemId,
) -> (Vec<BodyPlacement>, sovana_ephemeris::EphemerisSource) {
    let states = eph.compute_all_bodies(jd_tt, include_asteroids);
    let source = states[0].1.source;
    let placements = states
        .into_iter()
        .map(|(id, st)| {
            let lon = apply_zodiac_longitude(st.longitude_deg, ayanamsa_deg);
            let (sign, deg_in_sign) = ZodiacSign::from_longitude(lon);
            let house = assign_house(lon, cusps_deg, effective_system);
            BodyPlacement {
                id,
                longitude_deg: lon,
                latitude_deg: st.latitude_deg,
                distance_au: st.distance_au,
                speed_lon_deg_per_day: st.speed_lon_deg_per_day,
                declination_deg: st.declination_deg,
                is_retrograde: st.is_retrograde,
                is_stationary: st.is_stationary,
                is_out_of_bounds: st.is_out_of_bounds,
                sign,
                degree_in_sign: deg_in_sign,
                house,
                dignities: DignitySummary::default(),
            }
        })
        .collect();
    (placements, source)
}

#[inline]
fn find_lon(bodies: &[BodyPlacement], id: BodyId) -> f64 {
    bodies
        .iter()
        .find(|b| b.id == id)
        .map(|b| b.longitude_deg)
        .unwrap_or(0.0)
}

/// Convert Julian Date (UT) to canonical UTC ISO-8601 string `YYYY-MM-DDTHH:MM:SS.fffZ`.
pub fn jd_ut_to_iso(jd_ut: f64) -> String {
    let total_ms = ((jd_ut + 0.5).floor() as i64) * 86_400_000
        + (((jd_ut + 0.5) - (jd_ut + 0.5).floor()) * 86_400_000.0).round() as i64;
    let z = total_ms.div_euclid(86_400_000);
    let ms_of_day = total_ms.rem_euclid(86_400_000);

    // Meeus Ch. 7 integer calendar from JD_0h = z
    let alpha = ((z as f64 - 1_867_216.25) / 36_524.25).floor() as i64;
    let a = if z < 2_299_161 {
        z
    } else {
        z + 1 + alpha - alpha.div_euclid(4)
    };
    let b = a + 1524;
    let c = ((b as f64 - 122.1) / 365.25).floor() as i64;
    let d = (365.25 * (c as f64)).floor() as i64;
    let e = ((b - d) as f64 / 30.6001).floor() as i64;

    let day = b - d - (30.6001 * (e as f64)).floor() as i64;
    let month = if e < 14 { e - 1 } else { e - 13 };
    let year = if month > 2 { c - 4716 } else { c - 4715 };

    let hour = ms_of_day / 3_600_000;
    let minute = (ms_of_day % 3_600_000) / 60_000;
    let second = (ms_of_day % 60_000) / 1000;
    let millis = ms_of_day % 1000;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Compile a full deterministic Natal Chart conforming strictly to `specs/west/west-api-contract.v1.json`.
pub fn cast_western_natal(
    eph: &EphemerisEngine<'_>,
    req: &NatalRequest,
) -> Result<NatalResponse, WestError> {
    validate_birth_input(&req.birth)?;
    let opts = req.options.clone().unwrap_or_default();
    validate_options(&opts)?;

    let ori = EphemerisEngine::compute_earth_orientation_iso(
        &req.birth.utc_iso,
        req.birth.longitude_deg,
    )?;
    let ayanamsa_deg = compute_ayanamsa_deg(opts.zodiac, opts.ayanamsa, ori.jd_tt);
    let (angles, houses) = compute_houses(
        ori.lst_deg,
        req.birth.latitude_deg,
        ori.obliquity_true_deg,
        opts.house_system,
        opts.polar_fallback,
        ayanamsa_deg,
    );

    let (mut bodies, ephemeris_source) = build_placements(
        eph,
        ori.jd_tt,
        ayanamsa_deg,
        opts.include_asteroids,
        &houses.cusps_deg,
        houses.effective_system,
    );

    let sun_lon = find_lon(&bodies, BodyId::Sun);
    let moon_lon = find_lon(&bodies, BodyId::Moon);
    let mercury_lon = find_lon(&bodies, BodyId::Mercury);
    let venus_lon = find_lon(&bodies, BodyId::Venus);
    let sect = compute_sect(sun_lon, angles.asc_deg);

    if opts.include_hellenistic {
        evaluate_dignities(&mut bodies, sect, angles.asc_deg);
    }

    let aspects = compute_natal_aspects(&bodies, opts.include_minor_aspects);
    let lots = if opts.include_hellenistic {
        compute_lots(
            sect,
            angles.asc_deg,
            sun_lon,
            moon_lon,
            mercury_lon,
            venus_lon,
            &houses.cusps_deg,
            houses.effective_system,
        )
    } else {
        Vec::new()
    };
    let age = opts.profection_target_age.unwrap_or(0);
    let annual_profection = compute_annual_profection(angles.asc_deg, age);

    let mut resp = NatalResponse {
        contract_version: CONTRACT_VERSION.to_string(),
        engine: ENGINE_VERSION.to_string(),
        ephemeris_source,
        julian_day_ut: ori.jd_ut,
        julian_day_tt: ori.jd_tt,
        delta_t_seconds: ori.delta_t_seconds,
        gmst_deg: ori.gmst_deg,
        lst_deg: ori.lst_deg,
        obliquity_true_deg: ori.obliquity_true_deg,
        zodiac: opts.zodiac,
        ayanamsa_deg,
        sect,
        angles,
        houses,
        bodies,
        aspects,
        hellenistic: HellenisticSection {
            lots,
            annual_profection,
        },
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

/// Compute transits over a natal chart at `req.transit_utc_iso`.
pub fn compute_transits(
    eph: &EphemerisEngine<'_>,
    req: &TransitsRequest,
) -> Result<TransitsResponse, WestError> {
    let natal_req = NatalRequest {
        birth: req.natal.clone(),
        options: req.options.clone(),
    };
    let natal = cast_western_natal(eph, &natal_req)?;
    let opts = req.options.clone().unwrap_or_default();

    let tr_jd_ut = parse_utc_iso_to_jd_ut(&req.transit_utc_iso)?;
    let (tr_jd_tt, _) = jd_ut_to_jd_tt(tr_jd_ut);
    let ayanamsa_deg = compute_ayanamsa_deg(opts.zodiac, opts.ayanamsa, tr_jd_tt);

    let (mut transit_bodies, transit_source) = build_placements(
        eph,
        tr_jd_tt,
        ayanamsa_deg,
        opts.include_asteroids,
        &natal.houses.cusps_deg,
        natal.houses.effective_system,
    );
    if opts.include_hellenistic {
        evaluate_dignities(&mut transit_bodies, natal.sect, natal.angles.asc_deg);
    }

    let natal_to_transit_aspects = compute_cross_aspects(
        &natal.bodies,
        &transit_bodies,
        opts.include_minor_aspects,
        true,
    );

    let mut resp = TransitsResponse {
        contract_version: CONTRACT_VERSION.to_string(),
        engine: ENGINE_VERSION.to_string(),
        ephemeris_source: transit_source,
        transit_utc_iso: req.transit_utc_iso.clone(),
        transit_bodies,
        natal_to_transit_aspects,
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

/// Compute dual-chart synastry (inter-aspects + shortest-arc composite midpoints).
pub fn compute_synastry(
    eph: &EphemerisEngine<'_>,
    req: &SynastryRequest,
) -> Result<SynastryResponse, WestError> {
    let chart_a = cast_western_natal(
        eph,
        &NatalRequest {
            birth: req.person_a.clone(),
            options: req.options.clone(),
        },
    )?;
    let chart_b = cast_western_natal(
        eph,
        &NatalRequest {
            birth: req.person_b.clone(),
            options: req.options.clone(),
        },
    )?;
    let opts = req.options.clone().unwrap_or_default();

    let inter_aspects = compute_cross_aspects(
        &chart_a.bodies,
        &chart_b.bodies,
        opts.include_minor_aspects,
        false,
    );

    let composite_midpoints = chart_a
        .bodies
        .iter()
        .filter_map(|ba| {
            let bb = chart_b.bodies.iter().find(|b| b.id == ba.id)?;
            let delta = wrap_deg_signed(bb.longitude_deg - ba.longitude_deg);
            let lon = normalize_deg(ba.longitude_deg + 0.5 * delta);
            let (sign, deg_in_sign) = ZodiacSign::from_longitude(lon);
            Some(CompositeMidpoint {
                id: ba.id,
                longitude_deg: lon,
                sign,
                degree_in_sign: deg_in_sign,
            })
        })
        .collect();

    let synastry_source = chart_a.ephemeris_source;
    let mut resp = SynastryResponse {
        contract_version: CONTRACT_VERSION.to_string(),
        engine: ENGINE_VERSION.to_string(),
        ephemeris_source: synastry_source,
        chart_a,
        chart_b,
        inter_aspects,
        composite_midpoints,
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

/// Compute Whole-Sign Annual Profection plus activated Lord of the Year & activated natal bodies.
pub fn compute_profections(
    eph: &EphemerisEngine<'_>,
    req: &NatalRequest,
    target_age: u32,
) -> Result<ProfectionResponse, WestError> {
    let mut r = req.clone();
    let mut opts = r.options.clone().unwrap_or_default();
    opts.profection_target_age = Some(target_age);
    r.options = Some(opts);

    let chart = cast_western_natal(eph, &r)?;
    let prof = chart.hellenistic.annual_profection.clone();
    let lord_placement = chart
        .bodies
        .iter()
        .find(|b| b.id.as_str() == prof.lord_of_the_year)
        .cloned()
        .ok_or_else(|| {
            WestError::Ephemeris(format!("missing lord body {}", prof.lord_of_the_year))
        })?;

    let activated_bodies = chart
        .bodies
        .into_iter()
        .filter(|b| b.sign == prof.profected_sign)
        .collect();

    let mut resp = ProfectionResponse {
        contract_version: CONTRACT_VERSION.to_string(),
        annual_profection: prof,
        lord_placement,
        activated_bodies,
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

fn solve_return_jd_tt(
    eph: &EphemerisEngine<'_>,
    body: BodyId,
    target_lon: f64,
    initial_jd_tt: f64,
    zodiac: crate::types::ZodiacType,
    ayanamsa: crate::types::AyanamsaId,
    max_step_days: f64,
) -> f64 {
    let mut jd = initial_jd_tt;
    for _ in 0..12 {
        let ayan = compute_ayanamsa_deg(zodiac, ayanamsa, jd);
        let st = eph.compute_body(body, jd);
        let cur_lon = apply_zodiac_longitude(st.longitude_deg, ayan);
        let diff = wrap_deg_signed(target_lon - cur_lon);
        if diff.abs() < 1e-8 {
            break;
        }
        let spd = st.speed_lon_deg_per_day;
        let dt = if spd.abs() > 1e-4 {
            (diff / spd).clamp(-max_step_days, max_step_days)
        } else {
            diff.signum() * 0.5
        };
        jd += dt;
    }
    jd
}

fn build_return_response(
    eph: &EphemerisEngine<'_>,
    return_kind: &str,
    birth_template: &BirthMomentInput,
    options: &WestChartOptions,
    natal_lon: f64,
    jd_tt: f64,
    relocation: Option<(f64, f64)>,
) -> Result<ReturnChartResponse, WestError> {
    // Refine UT1/UTC Julian Date from solved TT
    let (_, dt1) = jd_ut_to_jd_tt(jd_tt);
    let jd_ut = jd_tt - dt1 / SEC_PER_DAY;
    let exact_utc_iso = jd_ut_to_iso(jd_ut);

    let (lat, lon) = relocation.unwrap_or((birth_template.latitude_deg, birth_template.longitude_deg));
    let return_birth = BirthMomentInput {
        name: birth_template.name.clone(),
        utc_iso: exact_utc_iso.clone(),
        latitude_deg: lat,
        longitude_deg: lon,
        elevation_meters: birth_template.elevation_meters,
        timezone_id: birth_template.timezone_id.clone(),
    };
    let return_chart = cast_western_natal(
        eph,
        &NatalRequest {
            birth: return_birth,
            options: Some(options.clone()),
        },
    )?;

    let mut resp = ReturnChartResponse {
        contract_version: CONTRACT_VERSION.to_string(),
        return_kind: return_kind.to_string(),
        exact_utc_iso,
        natal_longitude_deg: natal_lon,
        return_chart,
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

/// Compute exact Solar Return for `return_year` (with optional relocation `(lat, lon)`).
pub fn compute_solar_return(
    eph: &EphemerisEngine<'_>,
    req: &NatalRequest,
    return_year: i32,
    relocation: Option<(f64, f64)>,
) -> Result<ReturnChartResponse, WestError> {
    let natal = cast_western_natal(eph, req)?;
    let opts = req.options.clone().unwrap_or_default();
    let birth_year: i32 = req
        .birth
        .utc_iso
        .split('-')
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| WestError::InvalidInput("cannot extract birth year".into()))?;
    let natal_sun = find_lon(&natal.bodies, BodyId::Sun);
    let approx_jd_tt = natal.julian_day_tt + f64::from(return_year - birth_year) * 365.242_190_4;
    let solved_jd_tt = solve_return_jd_tt(
        eph,
        BodyId::Sun,
        natal_sun,
        approx_jd_tt,
        opts.zodiac,
        opts.ayanamsa,
        10.0,
    );
    build_return_response(
        eph,
        "solar_return",
        &req.birth,
        &opts,
        natal_sun,
        solved_jd_tt,
        relocation,
    )
}

/// Compute exact Lunar Return immediately following `after_utc_iso`.
pub fn compute_lunar_return(
    eph: &EphemerisEngine<'_>,
    req: &NatalRequest,
    after_utc_iso: &str,
    relocation: Option<(f64, f64)>,
) -> Result<ReturnChartResponse, WestError> {
    let natal = cast_western_natal(eph, req)?;
    let opts = req.options.clone().unwrap_or_default();
    let natal_moon = find_lon(&natal.bodies, BodyId::Moon);

    let after_jd_ut = parse_utc_iso_to_jd_ut(after_utc_iso)?;
    let (after_jd_tt, _) = jd_ut_to_jd_tt(after_jd_ut);
    let cur_ayan = compute_ayanamsa_deg(opts.zodiac, opts.ayanamsa, after_jd_tt);
    let cur_moon = apply_zodiac_longitude(eph.compute_body(BodyId::Moon, after_jd_tt).longitude_deg, cur_ayan);
    let mut ahead = normalize_deg(natal_moon - cur_moon);
    if ahead < 0.05 {
        ahead += 360.0;
    }
    let approx_jd_tt = after_jd_tt + ahead / 13.176_358;
    let solved_jd_tt = solve_return_jd_tt(
        eph,
        BodyId::Moon,
        natal_moon,
        approx_jd_tt,
        opts.zodiac,
        opts.ayanamsa,
        2.5,
    );
    build_return_response(
        eph,
        "lunar_return",
        &req.birth,
        &opts,
        natal_moon,
        solved_jd_tt,
        relocation,
    )
}
