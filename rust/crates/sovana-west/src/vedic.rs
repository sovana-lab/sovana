//! Clean-room pure synchronous Jyotish / Vedic Astrology engine (`AGPL-3.0-only`).
//!
//! Computes:
//! - D1 Rashi (Whole Sign from Sidereal Lagna, default Lahiri Ayanamsa over NASA JPL DE440s `SVNEPH02`)
//! - 9 Navagrahas (`Sun`, `Moon`, `Mars`, `Mercury`, `Jupiter`, `Venus`, `Saturn`, `Rahu/TrueNode`, `Ketu`)
//! - Classical Parashara Essential Dignities (`exalted`, `own`, `debilitated`, `neutral`)
//! - 27 Nakshatras & 4 Padas with Vimshottari Nakshatra Lords
//! - D9 Navamsa & D10 Dasamsa (Parashara odd/even-sign rules)
//! - 120-year Vimshottari Dasha (`365.2425` days/year) with `activeAtTarget` Mahadasha & Antardasha
//! - RFC 8785 JCS SHA-256 verification digest

use crate::engine::{compute_contract_sha256, jd_ut_to_iso, validate_birth_input};
use crate::houses::compute_houses;
use crate::types::{
    AyanamsaId, BirthMomentInput, HouseSystemId, PolarFallbackPolicy, WestError, ZodiacSign,
    ZodiacType,
};
use crate::zodiac::{apply_zodiac_longitude, compute_ayanamsa_deg};
use serde::{Deserialize, Serialize};
use sovana_ephemeris::time::{normalize_deg, parse_utc_iso_to_jd_ut};
use sovana_ephemeris::{BodyId, EphemerisEngine, EphemerisSource};

pub const JYOTISH_CONTRACT_VERSION: &str = "jyotish-v1";
pub const VIMSHOTTARI_YEAR_BASIS_DAYS: f64 = 365.2425;
pub const VIMSHOTTARI_TOTAL_YEARS: f64 = 120.0;
const NAKSHATRA_SPAN_DEG: f64 = 360.0 / 27.0;

const RASHI_NAMES: [&str; 12] = [
    "Mesha",
    "Vrishabha",
    "Mithuna",
    "Karka",
    "Simha",
    "Kanya",
    "Tula",
    "Vrishchika",
    "Dhanu",
    "Makara",
    "Kumbha",
    "Meena",
];

const NAKSHATRA_NAMES: [&str; 27] = [
    "Ashwini",
    "Bharani",
    "Krittika",
    "Rohini",
    "Mrigashira",
    "Ardra",
    "Punarvasu",
    "Pushya",
    "Ashlesha",
    "Magha",
    "Purva Phalguni",
    "Uttara Phalguni",
    "Hasta",
    "Chitra",
    "Swati",
    "Vishakha",
    "Anuradha",
    "Jyeshtha",
    "Mula",
    "Purva Ashadha",
    "Uttara Ashadha",
    "Shravana",
    "Dhanishta",
    "Shatabhisha",
    "Purva Bhadrapada",
    "Uttara Bhadrapada",
    "Revati",
];

/// Canonical 9-lord Vimshottari Dasha cycle (sum = 120.0 years).
pub const VIMSHOTTARI_CYCLE: [(&str, f64); 9] = [
    ("Ketu", 7.0),
    ("Venus", 20.0),
    ("Sun", 6.0),
    ("Moon", 10.0),
    ("Mars", 7.0),
    ("Rahu", 18.0),
    ("Jupiter", 16.0),
    ("Saturn", 19.0),
    ("Mercury", 17.0),
];

/// Supported Sidereal Ayanamsa modes for Jyotish chart compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum JyotishAyanamsa {
    #[default]
    #[serde(rename = "sidereal_lahiri", alias = "lahiri")]
    SiderealLahiri,
    #[serde(rename = "sidereal_raman", alias = "raman")]
    SiderealRaman,
    #[serde(rename = "sidereal_krishnamurti", alias = "krishnamurti")]
    SiderealKrishnamurti,
    #[serde(rename = "sidereal_fagan_bradley", alias = "fagan_bradley")]
    SiderealFaganBradley,
    #[serde(rename = "sidereal_true_citra", alias = "true_citra")]
    SiderealTrueCitra,
}

impl From<JyotishAyanamsa> for AyanamsaId {
    fn from(mode: JyotishAyanamsa) -> Self {
        match mode {
            JyotishAyanamsa::SiderealLahiri => AyanamsaId::Lahiri,
            JyotishAyanamsa::SiderealRaman => AyanamsaId::Raman,
            JyotishAyanamsa::SiderealKrishnamurti => AyanamsaId::Krishnamurti,
            JyotishAyanamsa::SiderealFaganBradley => AyanamsaId::FaganBradley,
            JyotishAyanamsa::SiderealTrueCitra => AyanamsaId::TrueCitra,
        }
    }
}

/// Classical Parashara planetary dignity classification in D1 Rashi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JyotishDignity {
    Exalted,
    Own,
    Debilitated,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JyotishChartRequest {
    pub birth: BirthMomentInput,
    #[serde(default)]
    pub target_utc_iso: Option<String>,
    #[serde(default)]
    pub ayanamsa: Option<JyotishAyanamsa>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JyotishBodyPlacement {
    pub id: String,
    pub sanskrit_name: String,
    pub longitude_deg: f64,
    pub rashi_index: u8,
    pub rashi_name: String,
    pub sign_en: ZodiacSign,
    pub degree_in_sign: f64,
    pub house: u8,
    pub is_retrograde: bool,
    pub dignity: JyotishDignity,
    pub nakshatra_index: u8,
    pub nakshatra_name: String,
    pub pada: u8,
    pub nakshatra_lord: String,
    pub d9_rashi_index: u8,
    pub d9_rashi_name: String,
    pub d9_sign_en: ZodiacSign,
    pub d9_house: u8,
    pub d10_rashi_index: u8,
    pub d10_rashi_name: String,
    pub d10_sign_en: ZodiacSign,
    pub d10_house: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariMahadasha {
    pub lord: String,
    pub start_utc_iso: String,
    pub end_utc_iso: String,
    pub duration_years: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariActiveTarget {
    pub target_utc_iso: String,
    pub mahadasha_lord: String,
    pub antardasha_lord: String,
    pub antardasha_start_utc_iso: String,
    pub antardasha_end_utc_iso: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariDasha {
    pub birth_nakshatra: String,
    pub birth_nakshatra_lord: String,
    pub birth_balance_years: f64,
    pub year_basis_days: f64,
    pub mahadashas: Vec<VimshottariMahadasha>,
    pub active_at_target: VimshottariActiveTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JyotishChartResponse {
    pub contract_version: String,
    pub ephemeris_source: EphemerisSource,
    pub ayanamsa_mode: JyotishAyanamsa,
    pub ayanamsa_deg: f64,
    pub julian_day_ut: f64,
    pub lagna: JyotishBodyPlacement,
    pub grahas: Vec<JyotishBodyPlacement>,
    pub vimshottari_dasha: VimshottariDasha,
    pub sha256: String,
}

#[inline]
fn whole_sign_house(rashi_idx: usize, lagna_rashi_idx: usize) -> u8 {
    (((rashi_idx + 12 - (lagna_rashi_idx % 12)) % 12) + 1) as u8
}

/// Compute Nakshatra index (`0..=26`), name, Pada (`1..=4`), and Vimshottari lord from Sidereal longitude.
pub fn compute_nakshatra(lon_deg: f64) -> (usize, &'static str, u8, &'static str) {
    let norm = normalize_deg(lon_deg);
    let idx = ((norm / NAKSHATRA_SPAN_DEG).floor() as usize).min(26);
    let pos_in_nak = (norm - (idx as f64) * NAKSHATRA_SPAN_DEG).max(0.0);
    let pada_span = NAKSHATRA_SPAN_DEG / 4.0;
    let pada = ((pos_in_nak / pada_span).floor() as i32 + 1).clamp(1, 4) as u8;
    let lord = VIMSHOTTARI_CYCLE[idx % 9].0;
    (idx, NAKSHATRA_NAMES[idx], pada, lord)
}

/// Compute D9 Navamsa rashi index (`0..=11`) using Parashara division (`30° / 9 = 3°20'`).
#[inline]
pub fn compute_d9_rashi_index(lon_deg: f64) -> usize {
    let norm = normalize_deg(lon_deg);
    let rashi = ((norm / 30.0).floor() as usize) % 12;
    let deg_in_sign = (norm - (rashi as f64) * 30.0).clamp(0.0, 29.999_999_999);
    let part = ((deg_in_sign * 9.0 / 30.0).floor() as usize).min(8);
    (rashi * 9 + part) % 12
}

/// Compute D10 Dasamsa rashi index (`0..=11`) using Parashara odd/even sign rule (`3°` per part).
#[inline]
pub fn compute_d10_rashi_index(lon_deg: f64) -> usize {
    let norm = normalize_deg(lon_deg);
    let rashi = ((norm / 30.0).floor() as usize) % 12;
    let deg_in_sign = (norm - (rashi as f64) * 30.0).clamp(0.0, 29.999_999_999);
    let part = ((deg_in_sign / 3.0).floor() as usize).min(9);
    if rashi.is_multiple_of(2) {
        (rashi + part) % 12
    } else {
        (rashi + 8 + part) % 12
    }
}

/// Classical Parashara dignity for a Navagraha in D1 Rashi.
/// Exaltation takes precedence over Own sign (e.g. Mercury in Virgo/Kanya).
pub fn parashara_dignity(graha_id: &str, rashi_index: usize) -> JyotishDignity {
    let idx = rashi_index % 12;
    match graha_id {
        "sun" => match idx {
            0 => JyotishDignity::Exalted,
            4 => JyotishDignity::Own,
            6 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "moon" => match idx {
            1 => JyotishDignity::Exalted,
            3 => JyotishDignity::Own,
            7 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "mars" => match idx {
            9 => JyotishDignity::Exalted,
            0 | 7 => JyotishDignity::Own,
            3 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "mercury" => match idx {
            5 => JyotishDignity::Exalted,
            2 => JyotishDignity::Own,
            11 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "jupiter" => match idx {
            3 => JyotishDignity::Exalted,
            8 | 11 => JyotishDignity::Own,
            9 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "venus" => match idx {
            11 => JyotishDignity::Exalted,
            1 | 6 => JyotishDignity::Own,
            5 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        "saturn" => match idx {
            6 => JyotishDignity::Exalted,
            9 | 10 => JyotishDignity::Own,
            0 => JyotishDignity::Debilitated,
            _ => JyotishDignity::Neutral,
        },
        // Chhaya Grahas (Rahu/Ketu) and Lagna remain neutral due to cross-school BPHS commentary variance.
        _ => JyotishDignity::Neutral,
    }
}

fn build_jyotish_placement(
    id: &str,
    sanskrit_name: &str,
    lon_deg: f64,
    is_retrograde: bool,
    lagna_d1_idx: usize,
    lagna_d9_idx: usize,
    lagna_d10_idx: usize,
) -> JyotishBodyPlacement {
    let norm = normalize_deg(lon_deg);
    let (sign_en, degree_in_sign) = ZodiacSign::from_longitude(norm);
    let rashi_index = sign_en.index();
    let (nak_idx, nak_name, pada, nak_lord) = compute_nakshatra(norm);
    let d9_idx = compute_d9_rashi_index(norm);
    let d10_idx = compute_d10_rashi_index(norm);

    JyotishBodyPlacement {
        id: id.to_string(),
        sanskrit_name: sanskrit_name.to_string(),
        longitude_deg: norm,
        rashi_index: rashi_index as u8,
        rashi_name: RASHI_NAMES[rashi_index].to_string(),
        sign_en,
        degree_in_sign,
        house: whole_sign_house(rashi_index, lagna_d1_idx),
        is_retrograde,
        dignity: parashara_dignity(id, rashi_index),
        nakshatra_index: nak_idx as u8,
        nakshatra_name: nak_name.to_string(),
        pada,
        nakshatra_lord: nak_lord.to_string(),
        d9_rashi_index: d9_idx as u8,
        d9_rashi_name: RASHI_NAMES[d9_idx].to_string(),
        d9_sign_en: ZodiacSign::from_index(d9_idx),
        d9_house: whole_sign_house(d9_idx, lagna_d9_idx),
        d10_rashi_index: d10_idx as u8,
        d10_rashi_name: RASHI_NAMES[d10_idx].to_string(),
        d10_sign_en: ZodiacSign::from_index(d10_idx),
        d10_house: whole_sign_house(d10_idx, lagna_d10_idx),
    }
}

/// Compute 120-year Vimshottari Dasha timeline and active Mahadasha/Antardasha at `target_jd_ut`.
pub fn compute_vimshottari_dasha(
    moon_sidereal_lon_deg: f64,
    birth_jd_ut: f64,
    target_jd_ut: f64,
) -> VimshottariDasha {
    let moon_norm = normalize_deg(moon_sidereal_lon_deg);
    let (nak_idx, nak_name, _pada, birth_lord) = compute_nakshatra(moon_norm);
    let start_cycle_idx = nak_idx % 9;
    let pos_in_nak = (moon_norm - (nak_idx as f64) * NAKSHATRA_SPAN_DEG).max(0.0);
    let frac_elapsed = (pos_in_nak / NAKSHATRA_SPAN_DEG).clamp(0.0, 1.0);

    let first_period_years = VIMSHOTTARI_CYCLE[start_cycle_idx].1;
    let birth_balance_years = first_period_years * (1.0 - frac_elapsed);
    let elapsed_years_at_birth = first_period_years * frac_elapsed;

    // Anchor the 9 full Mahadasha periods at the exact astronomical start of the birth Mahadasha
    // so all 9 periods have their canonical full durations summing to 120.0 years.
    let cycle_start_jd = birth_jd_ut - elapsed_years_at_birth * VIMSHOTTARI_YEAR_BASIS_DAYS;
    let mut mahadashas = Vec::with_capacity(9);
    let mut cursor_jd = cycle_start_jd;
    for offset in 0..9 {
        let (lord, duration_years) = VIMSHOTTARI_CYCLE[(start_cycle_idx + offset) % 9];
        let end_jd = cursor_jd + duration_years * VIMSHOTTARI_YEAR_BASIS_DAYS;
        mahadashas.push(VimshottariMahadasha {
            lord: lord.to_string(),
            start_utc_iso: jd_ut_to_iso(cursor_jd),
            end_utc_iso: jd_ut_to_iso(end_jd),
            duration_years,
        });
        cursor_jd = end_jd;
    }

    // Resolve active Mahadasha & Antardasha at target_jd_ut modulo 120-year cycle.
    let cycle_days = VIMSHOTTARI_TOTAL_YEARS * VIMSHOTTARI_YEAR_BASIS_DAYS;
    let delta_days = target_jd_ut - cycle_start_jd;
    let cycle_index = (delta_days / cycle_days).floor();
    let cycle_origin_jd = cycle_start_jd + cycle_index * cycle_days;
    let offset_in_cycle_days = (target_jd_ut - cycle_origin_jd).clamp(0.0, cycle_days);

    let mut maha_start_days = 0.0;
    let mut active_maha_offset = 8usize;
    let mut active_maha_years = VIMSHOTTARI_CYCLE[(start_cycle_idx + 8) % 9].1;
    for offset in 0..9 {
        let years = VIMSHOTTARI_CYCLE[(start_cycle_idx + offset) % 9].1;
        let span_days = years * VIMSHOTTARI_YEAR_BASIS_DAYS;
        if offset == 8 || offset_in_cycle_days < maha_start_days + span_days {
            active_maha_offset = offset;
            active_maha_years = years;
            break;
        }
        maha_start_days += span_days;
    }

    let maha_cycle_idx = (start_cycle_idx + active_maha_offset) % 9;
    let maha_lord = VIMSHOTTARI_CYCLE[maha_cycle_idx].0;
    let maha_start_jd = cycle_origin_jd + maha_start_days;
    let target_in_maha_days = (target_jd_ut - maha_start_jd).max(0.0);

    let mut antar_start_days = 0.0;
    let mut active_antar_lord = maha_lord;
    let mut active_antar_start_jd = maha_start_jd;
    let mut active_antar_end_jd = maha_start_jd + active_maha_years * VIMSHOTTARI_YEAR_BASIS_DAYS;

    for a_offset in 0..9 {
        let (antar_lord, antar_full_years) = VIMSHOTTARI_CYCLE[(maha_cycle_idx + a_offset) % 9];
        let antar_years = (active_maha_years * antar_full_years) / VIMSHOTTARI_TOTAL_YEARS;
        let antar_span_days = antar_years * VIMSHOTTARI_YEAR_BASIS_DAYS;
        if a_offset == 8 || target_in_maha_days < antar_start_days + antar_span_days {
            active_antar_lord = antar_lord;
            active_antar_start_jd = maha_start_jd + antar_start_days;
            active_antar_end_jd = active_antar_start_jd + antar_span_days;
            break;
        }
        antar_start_days += antar_span_days;
    }

    VimshottariDasha {
        birth_nakshatra: nak_name.to_string(),
        birth_nakshatra_lord: birth_lord.to_string(),
        birth_balance_years,
        year_basis_days: VIMSHOTTARI_YEAR_BASIS_DAYS,
        mahadashas,
        active_at_target: VimshottariActiveTarget {
            target_utc_iso: jd_ut_to_iso(target_jd_ut),
            mahadasha_lord: maha_lord.to_string(),
            antardasha_lord: active_antar_lord.to_string(),
            antardasha_start_utc_iso: jd_ut_to_iso(active_antar_start_jd),
            antardasha_end_utc_iso: jd_ut_to_iso(active_antar_end_jd),
        },
    }
}

/// Compile a deterministic Jyotish / Vedic Astrology chart (D1, D9, D10, 27 Nakshatras, 9 Navagrahas, Vimshottari Dasha).
pub fn compile_jyotish_chart(
    eph: &EphemerisEngine<'_>,
    req: &JyotishChartRequest,
) -> Result<JyotishChartResponse, WestError> {
    validate_birth_input(&req.birth)?;

    let ayanamsa_mode = req.ayanamsa.unwrap_or_default();
    let ayanamsa_id = AyanamsaId::from(ayanamsa_mode);
    let ori = EphemerisEngine::compute_earth_orientation_iso(
        &req.birth.utc_iso,
        req.birth.longitude_deg,
    )?;

    let target_jd_ut = match req.target_utc_iso {
        Some(ref iso) => parse_utc_iso_to_jd_ut(iso)?,
        None => ori.jd_ut,
    };
    if target_jd_ut < ori.jd_ut - 1e-6 {
        return Err(WestError::InvalidInput(
            "targetUtcIso cannot precede birth.utcIso".into(),
        ));
    }

    let ayanamsa_deg = compute_ayanamsa_deg(ZodiacType::Sidereal, ayanamsa_id, ori.jd_tt);
    let (angles, _houses) = compute_houses(
        ori.lst_deg,
        req.birth.latitude_deg,
        ori.obliquity_true_deg,
        HouseSystemId::WholeSign,
        PolarFallbackPolicy::WholeSign,
        ayanamsa_deg,
    );

    let lagna_lon = angles.asc_deg;
    let lagna_d1_idx = ((lagna_lon / 30.0).floor() as usize) % 12;
    let lagna_d9_idx = compute_d9_rashi_index(lagna_lon);
    let lagna_d10_idx = compute_d10_rashi_index(lagna_lon);
    let lagna = build_jyotish_placement(
        "lagna",
        "Lagna",
        lagna_lon,
        false,
        lagna_d1_idx,
        lagna_d9_idx,
        lagna_d10_idx,
    );

    const CLASSICAL_GRAHAS: [(BodyId, &str, &str); 7] = [
        (BodyId::Sun, "sun", "Surya"),
        (BodyId::Moon, "moon", "Chandra"),
        (BodyId::Mars, "mars", "Mangala"),
        (BodyId::Mercury, "mercury", "Budha"),
        (BodyId::Jupiter, "jupiter", "Guru"),
        (BodyId::Venus, "venus", "Shukra"),
        (BodyId::Saturn, "saturn", "Shani"),
    ];

    let mut grahas = Vec::with_capacity(9);
    let mut ephemeris_source = EphemerisSource::Vsop87dElp2000Fallback;
    let mut moon_sidereal_lon = 0.0;

    for (idx, &(body_id, id, sanskrit_name)) in CLASSICAL_GRAHAS.iter().enumerate() {
        let st = eph.compute_body(body_id, ori.jd_tt);
        if idx == 0 {
            ephemeris_source = st.source;
        }
        let lon = apply_zodiac_longitude(st.longitude_deg, ayanamsa_deg);
        if body_id == BodyId::Moon {
            moon_sidereal_lon = lon;
        }
        grahas.push(build_jyotish_placement(
            id,
            sanskrit_name,
            lon,
            st.is_retrograde,
            lagna_d1_idx,
            lagna_d9_idx,
            lagna_d10_idx,
        ));
    }

    let rahu_st = eph.compute_body(BodyId::TrueNorthNode, ori.jd_tt);
    let rahu_lon = apply_zodiac_longitude(rahu_st.longitude_deg, ayanamsa_deg);
    let ketu_lon = normalize_deg(rahu_lon + 180.0);

    grahas.push(build_jyotish_placement(
        "rahu",
        "Rahu",
        rahu_lon,
        true,
        lagna_d1_idx,
        lagna_d9_idx,
        lagna_d10_idx,
    ));
    grahas.push(build_jyotish_placement(
        "ketu",
        "Ketu",
        ketu_lon,
        true,
        lagna_d1_idx,
        lagna_d9_idx,
        lagna_d10_idx,
    ));

    let vimshottari_dasha = compute_vimshottari_dasha(moon_sidereal_lon, ori.jd_ut, target_jd_ut);

    let mut resp = JyotishChartResponse {
        contract_version: JYOTISH_CONTRACT_VERSION.to_string(),
        ephemeris_source,
        ayanamsa_mode,
        ayanamsa_deg,
        julian_day_ut: ori.jd_ut,
        lagna,
        grahas,
        vimshottari_dasha,
        sha256: String::new(),
    };
    resp.sha256 = compute_contract_sha256(&resp)?;
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sovana_geo_time::sha256_canonical;

    #[test]
    fn verifies_all_27_nakshatras_padas_and_vimshottari_lords() {
        let span = 360.0 / 27.0;
        for i in 0..27 {
            for p in 1u8..=4 {
                let lon = (i as f64) * span + (f64::from(p) - 0.5) * (span / 4.0);
                let (idx, name, pada, lord) = compute_nakshatra(lon);
                assert_eq!(idx, i);
                assert_eq!(name, NAKSHATRA_NAMES[i]);
                assert_eq!(pada, p);
                assert_eq!(lord, VIMSHOTTARI_CYCLE[i % 9].0);
            }
        }
        // Boundary near 360° stays in Revati Pada 4
        let (idx, name, pada, lord) = compute_nakshatra(359.999_999);
        assert_eq!((idx, name, pada, lord), (26, "Revati", 4, "Mercury"));
    }

    #[test]
    fn verifies_d9_navamsa_and_d10_dasamsa_odd_even_rules() {
        // D9 Navamsa checks
        assert_eq!(compute_d9_rashi_index(0.0), 0); // 0° Mesha -> Mesha
        assert_eq!(compute_d9_rashi_index(3.4), 1); // 3°24' Mesha -> Vrishabha
        assert_eq!(compute_d9_rashi_index(29.9), 8); // 29°54' Mesha -> Dhanu
        assert_eq!(compute_d9_rashi_index(30.0), 9); // 0° Vrishabha (Earth) -> Makara
        assert_eq!(compute_d9_rashi_index(60.0), 6); // 0° Mithuna (Air) -> Tula
        assert_eq!(compute_d9_rashi_index(90.0), 3); // 0° Karka (Water) -> Karka
        assert_eq!(compute_d9_rashi_index(359.9), 11); // 29°54' Meena -> Meena

        // D10 Dasamsa checks — Odd signs (rashi % 2 == 0): start from same sign
        assert_eq!(compute_d10_rashi_index(0.0), 0); // 0° Mesha -> Mesha (0)
        assert_eq!(compute_d10_rashi_index(15.5), 5); // 15°30' Mesha (part 5) -> Kanya (5)
        assert_eq!(compute_d10_rashi_index(29.9), 9); // 29°54' Mesha (part 9) -> Makara (9)
        assert_eq!(compute_d10_rashi_index(123.5), 5); // 3°30' Simha (4, part 1) -> Kanya (5)

        // D10 Dasamsa checks — Even signs (rashi % 2 == 1): start from 9th sign (rashi + 8)
        assert_eq!(compute_d10_rashi_index(30.0), 9); // 0° Vrishabha (1) -> 9th is Makara (9)
        assert_eq!(compute_d10_rashi_index(45.5), 2); // 15°30' Vrishabha (1, part 5) -> (1+8+5)%12 = 2 (Mithuna)
        assert_eq!(compute_d10_rashi_index(330.0), 7); // 0° Meena (11) -> (11+8)%12 = 7 (Vrishchika)
        assert_eq!(compute_d10_rashi_index(342.5), 11); // 12°30' Meena (11, part 4) -> (11+8+4)%12 = 11 (Meena)
    }

    #[test]
    fn verifies_parashara_dignities_and_vimshottari_120_years() {
        assert_eq!(parashara_dignity("sun", 0), JyotishDignity::Exalted);
        assert_eq!(parashara_dignity("sun", 4), JyotishDignity::Own);
        assert_eq!(parashara_dignity("sun", 6), JyotishDignity::Debilitated);
        assert_eq!(parashara_dignity("mercury", 5), JyotishDignity::Exalted);
        assert_eq!(parashara_dignity("mercury", 2), JyotishDignity::Own);
        assert_eq!(parashara_dignity("mercury", 11), JyotishDignity::Debilitated);
        assert_eq!(parashara_dignity("jupiter", 3), JyotishDignity::Exalted);
        assert_eq!(parashara_dignity("venus", 11), JyotishDignity::Exalted);
        assert_eq!(parashara_dignity("saturn", 6), JyotishDignity::Exalted);
        assert_eq!(parashara_dignity("rahu", 1), JyotishDignity::Neutral);

        let birth_jd = parse_utc_iso_to_jd_ut("1995-08-18T05:30:00Z").unwrap();
        let target_jd = parse_utc_iso_to_jd_ut("2026-06-21T12:00:00Z").unwrap();
        // Moon at 20° Aries (midpoint of Bharani = Venus 20y)
        let dasha = compute_vimshottari_dasha(20.0, birth_jd, target_jd);
        assert_eq!(dasha.birth_nakshatra, "Bharani");
        assert_eq!(dasha.birth_nakshatra_lord, "Venus");
        assert!((dasha.birth_balance_years - 10.0).abs() < 1e-9);
        assert_eq!(dasha.mahadashas.len(), 9);
        let total_years: f64 = dasha.mahadashas.iter().map(|m| m.duration_years).sum();
        assert!((total_years - 120.0).abs() < 1e-12);
        assert!(
            dasha.active_at_target.antardasha_start_utc_iso
                <= dasha.active_at_target.target_utc_iso
                && dasha.active_at_target.target_utc_iso
                    <= dasha.active_at_target.antardasha_end_utc_iso
        );
    }

    #[test]
    fn verifies_rahu_ketu_opposition_and_sha256_determinism() {
        let eph = EphemerisEngine::fallback_only();
        let req = JyotishChartRequest {
            birth: BirthMomentInput {
                name: Some("Hanoi Jyotish".into()),
                utc_iso: "1995-08-18T05:30:00Z".into(),
                latitude_deg: 21.0285,
                longitude_deg: 105.8542,
                elevation_meters: 10.0,
                timezone_id: None,
            },
            target_utc_iso: Some("2026-06-21T12:00:00Z".into()),
            ayanamsa: None,
        };
        let chart1 = compile_jyotish_chart(&eph, &req).expect("compile_jyotish_chart");
        let chart2 = compile_jyotish_chart(&eph, &req).expect("compile_jyotish_chart repeat");
        assert_eq!(chart1, chart2);
        assert_eq!(chart1.contract_version, "jyotish-v1");
        assert_eq!(chart1.ayanamsa_mode, JyotishAyanamsa::SiderealLahiri);
        assert_eq!(chart1.grahas.len(), 9);
        assert_eq!(chart1.lagna.house, 1);
        assert_eq!(chart1.lagna.d9_house, 1);
        assert_eq!(chart1.lagna.d10_house, 1);

        let rahu = chart1.grahas.iter().find(|g| g.id == "rahu").unwrap();
        let ketu = chart1.grahas.iter().find(|g| g.id == "ketu").unwrap();
        assert!(rahu.is_retrograde && ketu.is_retrograde);
        let diff = (ketu.longitude_deg - rahu.longitude_deg).rem_euclid(360.0);
        assert!((diff - 180.0).abs() < 1e-9, "rahu/ketu diff = {diff}");

        let total_years: f64 = chart1
            .vimshottari_dasha
            .mahadashas
            .iter()
            .map(|m| m.duration_years)
            .sum();
        assert!((total_years - 120.0).abs() < 1e-12);

        let mut val = serde_json::to_value(&chart1).unwrap();
        val.as_object_mut().unwrap().remove("sha256");
        assert_eq!(sha256_canonical(&val).unwrap(), chart1.sha256);
    }
}
