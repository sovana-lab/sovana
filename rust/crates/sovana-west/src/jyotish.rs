//! Pure synchronous deterministic Jyotish / Vedic Astrology engine (`AGPL-3.0-only`).
//!
//! 100% bit-exact lockstep with `packages/kernel/src/jyotish.ts` (RFC 8785 JCS SHA-256).
//!
//! Implements:
//! - Lahiri (Chitrapaksha) Ayanamsa matching `sovana-west::zodiac` (`23.857092333°` @ J2000.0 + IAU 2006 P03 general precession)
//! - 9 Navagrahas (`Surya`, `Chandra`, `Mangala`, `Budha`, `Guru`, `Shukra`, `Shani`, `Rahu`, `Ketu = Rahu + 180°`) + `Lagna`
//! - 27 Nakshatras (`13°20'`) & 4 Padas (`3°20'`) with Vimshottari Nakshatra Lords
//! - Divisional Charts (Vargas): D1 (Rashi + Whole-Sign houses), D9 (Navamsa — element triplicity & continuous `floor(lon * 108 / 360) % 12`), D10 (Dasamsa — Parashara odd/even rule)
//! - 120-Year Vimshottari Dasha with exact balance-at-birth, all 9 Mahadashas, and all 81 proportional Antardashas (Bhuktis)
//! - Canonical RFC 8785 JCS SHA-256 verification digest

use crate::engine::compute_contract_sha256;
use crate::houses::compute_tropical_angles;
use crate::types::{AyanamsaId, WestError, ZodiacType};
use crate::zodiac::compute_ayanamsa_deg;
use serde::{Deserialize, Serialize};
use sovana_ephemeris::time::{DAYS_PER_CENTURY, JD_J2000};
use sovana_ephemeris::{BodyId, EphemerisEngine};

pub const JYOTISH_CONTRACT_VERSION: &str = "jyotish-v1";
pub const JYOTISH_AYANAMSA_NAME: &str = "lahiri_chitrapaksha";
pub const LAHIRI_J2000_DEG: f64 = 23.857_092_333;
pub const VIMSHOTTARI_YEAR_BASIS_DAYS: f64 = 365.2425;
pub const VIMSHOTTARI_TOTAL_YEARS: f64 = 120.0;
pub const NAKSHATRA_SPAN_DEG: f64 = 360.0 / 27.0;
pub const PADA_SPAN_DEG: f64 = 360.0 / 108.0;

pub const RASHI_NAMES: [&str; 12] = [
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

pub const RASHI_NAMES_EN: [&str; 12] = [
    "Aries",
    "Taurus",
    "Gemini",
    "Cancer",
    "Leo",
    "Virgo",
    "Libra",
    "Scorpio",
    "Sagittarius",
    "Capricorn",
    "Aquarius",
    "Pisces",
];

pub const NAKSHATRA_NAMES: [&str; 27] = [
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

/// Tropical longitudes for the 8 primary points from which all 9 Navagrahas are derived
/// (`Ketu = normalize_deg(Rahu_sidereal + 180°)`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TropicalGrahaLongitudes {
    pub sun: f64,
    pub moon: f64,
    pub mars: f64,
    pub mercury: f64,
    pub jupiter: f64,
    pub venus: f64,
    pub saturn: f64,
    pub rahu: f64,
}

/// Optional retrograde state flags for the 9 Navagrahas (Rahu & Ketu default to `true`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrahaRetrogradeFlags {
    #[serde(default)]
    pub sun: bool,
    #[serde(default)]
    pub moon: bool,
    #[serde(default)]
    pub mars: bool,
    #[serde(default)]
    pub mercury: bool,
    #[serde(default)]
    pub jupiter: bool,
    #[serde(default)]
    pub venus: bool,
    #[serde(default)]
    pub saturn: bool,
    #[serde(default = "default_true")]
    pub rahu: bool,
    #[serde(default = "default_true")]
    pub ketu: bool,
}

fn default_true() -> bool {
    true
}

impl Default for GrahaRetrogradeFlags {
    fn default() -> Self {
        Self {
            sun: false,
            moon: false,
            mars: false,
            mercury: false,
            jupiter: false,
            venus: false,
            saturn: false,
            rahu: true,
            ketu: true,
        }
    }
}

/// Pure deterministic input for cross-language (Rust <-> TypeScript) Jyotish chart compilation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JyotishTropicalInput {
    pub julian_day: f64,
    pub tropical_lagna_deg: f64,
    pub tropical_grahas: TropicalGrahaLongitudes,
    #[serde(default)]
    pub retrograde: Option<GrahaRetrogradeFlags>,
}

/// Nakshatra & Pada placement for any sidereal longitude.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NakshatraPlacement {
    pub nakshatra_index: u8,
    pub nakshatra_name: String,
    pub pada: u8,
    pub lord: String,
    pub elapsed_fraction: f64,
    pub remaining_fraction: f64,
}

/// Complete D1 / Nakshatra / D9 / D10 placement for Lagna or a Navagraha.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JyotishPointPlacement {
    pub id: String,
    pub sanskrit_name: String,
    pub tropical_lon_deg: f64,
    pub sidereal_lon_deg: f64,
    pub degree_in_sign: f64,
    pub is_retrograde: bool,
    pub d1_rashi_index: u8,
    pub d1_rashi_name: String,
    pub d1_sign_en: String,
    pub d1_house: u8,
    pub nakshatra_index: u8,
    pub nakshatra_name: String,
    pub pada: u8,
    pub nakshatra_lord: String,
    pub d9_rashi_index: u8,
    pub d9_rashi_name: String,
    pub d9_sign_en: String,
    pub d9_house: u8,
    pub d10_rashi_index: u8,
    pub d10_rashi_name: String,
    pub d10_sign_en: String,
    pub d10_house: u8,
}

/// Proportional Antardasha (Bhukti) period inside a Mahadasha.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariAntardashaPeriod {
    pub lord: String,
    pub start_year_float: f64,
    pub end_year_float: f64,
    pub duration_years: f64,
}

/// Full Mahadasha period containing its 9 proportional Antardashas (Bhuktis).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariMahadashaPeriod {
    pub lord: String,
    pub start_year_float: f64,
    pub end_year_float: f64,
    pub duration_years: f64,
    pub antardashas: Vec<VimshottariAntardashaPeriod>,
}

/// Active Mahadasha & Antardasha resolved at a target decimal year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariActivePeriod {
    pub target_year_float: f64,
    pub mahadasha_lord: String,
    pub antardasha_lord: String,
    pub mahadasha_start_year_float: f64,
    pub mahadasha_end_year_float: f64,
    pub antardasha_start_year_float: f64,
    pub antardasha_end_year_float: f64,
}

/// Full 120-year Vimshottari Dasha report with birth balance, 9 Mahadashas, and 81 Antardashas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VimshottariDashaReport {
    pub birth_year_float: f64,
    pub birth_nakshatra_index: u8,
    pub birth_nakshatra_name: String,
    pub birth_nakshatra_lord: String,
    pub remaining_fraction: f64,
    pub birth_balance_years: f64,
    pub total_cycle_years: f64,
    pub mahadashas: Vec<VimshottariMahadashaPeriod>,
    pub active_at_birth: VimshottariActivePeriod,
}

/// Deterministic Jyotish chart response with RFC 8785 JCS SHA-256 verification digest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JyotishDeterministicChart {
    pub contract_version: String,
    pub ayanamsa_name: String,
    pub julian_day: f64,
    pub ayanamsa_deg: f64,
    pub lagna: JyotishPointPlacement,
    pub grahas: Vec<JyotishPointPlacement>,
    pub vimshottari: VimshottariDashaReport,
    pub sha256: String,
}

/// Normalize an angle in degrees into `[0.0, 360.0)` with IEEE-754 parity to JS.
#[inline]
pub fn normalize_deg(deg: f64) -> f64 {
    let r = deg % 360.0;
    let pos = if r < 0.0 { r + 360.0 } else { r };
    if pos >= 360.0 || pos == 0.0 {
        0.0
    } else {
        pos
    }
}

/// Exact deterministic Lahiri (Chitrapaksha) Ayanamsa for any Julian Day `jd`,
/// matching `sovana-west::zodiac::compute_ayanamsa_deg(Sidereal, Lahiri, jd)`.
#[inline]
pub fn lahiri_ayanamsa_deg(jd: f64) -> f64 {
    compute_ayanamsa_deg(ZodiacType::Sidereal, AyanamsaId::Lahiri, jd)
}

/// Pure polynomial form of Lahiri Ayanamsa (identical to `lahiri_ayanamsa_deg`, exposed for verification).
#[inline]
pub fn lahiri_ayanamsa_polynomial_deg(jd: f64) -> f64 {
    let t = (jd - JD_J2000) / DAYS_PER_CENTURY;
    LAHIRI_J2000_DEG + (5_028.796_195 * t + (1.105_434_8 * t) * t) / 3600.0
}

/// Convert Tropical ecliptic longitude to Sidereal longitude in `[0.0, 360.0)`.
#[inline]
pub fn tropical_to_sidereal(tropical_lon_deg: f64, ayanamsa_deg: f64) -> f64 {
    normalize_deg(tropical_lon_deg - ayanamsa_deg)
}

/// Convert Julian Day to deterministic decimal year anchored at J2000.0 using the
/// canonical Gregorian Vimshottari year basis (`365.2425` days/year).
#[inline]
pub fn jd_to_decimal_year(jd: f64) -> f64 {
    2000.0 + (jd - JD_J2000) / VIMSHOTTARI_YEAR_BASIS_DAYS
}

/// Compute Whole-Sign house (`1..=12`) from a Rashi index and the Lagna Rashi index.
#[inline]
pub fn whole_sign_house(rashi_index: usize, lagna_rashi_index: usize) -> u8 {
    (((rashi_index + 12 - (lagna_rashi_index % 12)) % 12) + 1) as u8
}

/// Compute D1 Rashi index (`0..=11`, Mesha..Meena) from Sidereal longitude.
#[inline]
pub fn compute_d1_rashi_index(sidereal_lon_deg: f64) -> usize {
    let norm = normalize_deg(sidereal_lon_deg);
    ((norm / 30.0).floor() as usize).min(11)
}

/// Compute D9 Navamsa rashi index (`0..=11`) via classical Parashara element triplicity:
/// Fire (0,4,8) -> Aries (0); Earth (1,5,9) -> Capricorn (9);
/// Air (2,6,10) -> Libra (6); Water (3,7,11) -> Cancer (3).
#[inline]
pub fn compute_d9_navamsa_index(sidereal_lon_deg: f64) -> usize {
    let norm = normalize_deg(sidereal_lon_deg);
    let rashi = compute_d1_rashi_index(norm);
    let deg_in_sign = (norm - (rashi as f64) * 30.0).max(0.0);
    let part = (((deg_in_sign * 9.0) / 30.0).floor() as usize).min(8);
    let start_sign = match rashi % 4 {
        0 => 0, // Fire -> Mesha
        1 => 9, // Earth -> Makara
        2 => 6, // Air -> Tula
        _ => 3, // Water -> Karka
    };
    (start_sign + part) % 12
}

/// Equivalent continuous D9 Navamsa formula: `floor(siderealLon / (30/9)) % 12`.
#[inline]
pub fn compute_d9_navamsa_continuous_index(sidereal_lon_deg: f64) -> usize {
    let norm = normalize_deg(sidereal_lon_deg);
    let total_navamsa = (((norm * 108.0) / 360.0).floor() as usize).min(107);
    total_navamsa % 12
}

/// Compute D10 Dasamsa rashi index (`0..=11`) via Parashara odd/even sign rule (`3°` per part):
/// Odd signs (`0,2,4,6,8,10` -> Mesha, Mithuna...) start from same sign `(sign + part) % 12`;
/// Even signs (`1,3,5,7,9,11` -> Vrishabha, Karka...) start from 9th sign `(sign + 8 + part) % 12`.
#[inline]
pub fn compute_d10_dasamsa_index(sidereal_lon_deg: f64) -> usize {
    let norm = normalize_deg(sidereal_lon_deg);
    let rashi = compute_d1_rashi_index(norm);
    let deg_in_sign = (norm - (rashi as f64) * 30.0).max(0.0);
    let part = ((deg_in_sign / 3.0).floor() as usize).min(9);
    if rashi % 2 == 0 {
        (rashi + part) % 12
    } else {
        (rashi + 8 + part) % 12
    }
}

/// Map a Sidereal longitude to its Nakshatra (`0..=26`), Pada (`1..=4`), Vimshottari lord,
/// and exact elapsed/remaining fractional arc inside the Nakshatra.
pub fn compute_nakshatra(sidereal_lon_deg: f64) -> NakshatraPlacement {
    let norm = normalize_deg(sidereal_lon_deg);
    let nak_coord = (norm * 27.0) / 360.0;
    let nak_idx = (nak_coord.floor() as usize).min(26);
    let elapsed_fraction = (nak_coord - (nak_idx as f64)).clamp(0.0, 1.0);
    let remaining_fraction = 1.0 - elapsed_fraction;
    let total_pada = (((norm * 108.0) / 360.0).floor() as usize).min(107);
    let pada = ((total_pada % 4) + 1) as u8;
    let lord = VIMSHOTTARI_CYCLE[nak_idx % 9].0;

    NakshatraPlacement {
        nakshatra_index: nak_idx as u8,
        nakshatra_name: NAKSHATRA_NAMES[nak_idx].to_string(),
        pada,
        lord: lord.to_string(),
        elapsed_fraction,
        remaining_fraction,
    }
}

/// Compute full 120-year Vimshottari Dasha timeline (9 Mahadashas x 9 proportional Antardashas)
/// with exact balance-at-birth from Moon's Sidereal longitude.
pub fn compute_vimshottari_dasha(
    moon_sidereal_lon_deg: f64,
    birth_year_float: f64,
) -> VimshottariDashaReport {
    let nak = compute_nakshatra(moon_sidereal_lon_deg);
    let start_cycle_idx = (nak.nakshatra_index as usize) % 9;
    let first_period_years = VIMSHOTTARI_CYCLE[start_cycle_idx].1;
    let birth_balance_years = first_period_years * nak.remaining_fraction;
    let elapsed_years_at_birth = first_period_years * nak.elapsed_fraction;

    // Anchor at the exact start of the birth Mahadasha so all 9 Mahadashas have their canonical
    // full durations summing to 120.0 years and every Bhukti aligns exactly with birth.
    let cycle_start_year = birth_year_float - elapsed_years_at_birth;
    let mut mahadashas = Vec::with_capacity(9);
    let mut maha_cursor = cycle_start_year;

    for offset in 0..9 {
        let maha_cycle_idx = (start_cycle_idx + offset) % 9;
        let (maha_lord, maha_years) = VIMSHOTTARI_CYCLE[maha_cycle_idx];
        let maha_end = maha_cursor + maha_years;

        let mut antardashas = Vec::with_capacity(9);
        let mut antar_cursor = maha_cursor;
        for a_offset in 0..9 {
            let (antar_lord, antar_lord_years) = VIMSHOTTARI_CYCLE[(maha_cycle_idx + a_offset) % 9];
            let antar_years = (maha_years * antar_lord_years) / VIMSHOTTARI_TOTAL_YEARS;
            let antar_end = antar_cursor + antar_years;
            antardashas.push(VimshottariAntardashaPeriod {
                lord: antar_lord.to_string(),
                start_year_float: antar_cursor,
                end_year_float: antar_end,
                duration_years: antar_years,
            });
            antar_cursor = antar_end;
        }

        mahadashas.push(VimshottariMahadashaPeriod {
            lord: maha_lord.to_string(),
            start_year_float: maha_cursor,
            end_year_float: maha_end,
            duration_years: maha_years,
            antardashas,
        });
        maha_cursor = maha_end;
    }

    let active_at_birth = resolve_active_period_from_mahadashas(&mahadashas, birth_year_float);

    VimshottariDashaReport {
        birth_year_float,
        birth_nakshatra_index: nak.nakshatra_index,
        birth_nakshatra_name: nak.nakshatra_name,
        birth_nakshatra_lord: nak.lord,
        remaining_fraction: nak.remaining_fraction,
        birth_balance_years,
        total_cycle_years: VIMSHOTTARI_TOTAL_YEARS,
        mahadashas,
        active_at_birth,
    }
}

fn resolve_active_period_from_mahadashas(
    mahadashas: &[VimshottariMahadashaPeriod],
    target_year_float: f64,
) -> VimshottariActivePeriod {
    let cycle_start = mahadashas[0].start_year_float;
    let delta = target_year_float - cycle_start;
    let cycle_index = (delta / VIMSHOTTARI_TOTAL_YEARS).floor();
    let cycle_origin = cycle_start + cycle_index * VIMSHOTTARI_TOTAL_YEARS;
    let offset_in_cycle = (target_year_float - cycle_origin).clamp(0.0, VIMSHOTTARI_TOTAL_YEARS);

    let mut maha_elapsed = 0.0;
    let mut chosen_maha = &mahadashas[8];
    for (idx, m) in mahadashas.iter().enumerate() {
        if idx == 8 || offset_in_cycle < maha_elapsed + m.duration_years {
            chosen_maha = m;
            break;
        }
        maha_elapsed += m.duration_years;
    }

    let maha_start = cycle_origin + maha_elapsed;
    let maha_end = maha_start + chosen_maha.duration_years;
    let offset_in_maha = (target_year_float - maha_start).max(0.0);

    let mut antar_elapsed = 0.0;
    let mut chosen_antar = &chosen_maha.antardashas[8];
    for (a_idx, a) in chosen_maha.antardashas.iter().enumerate() {
        if a_idx == 8 || offset_in_maha < antar_elapsed + a.duration_years {
            chosen_antar = a;
            break;
        }
        antar_elapsed += a.duration_years;
    }

    let antar_start = maha_start + antar_elapsed;
    let antar_end = antar_start + chosen_antar.duration_years;

    VimshottariActivePeriod {
        target_year_float,
        mahadasha_lord: chosen_maha.lord.clone(),
        antardasha_lord: chosen_antar.lord.clone(),
        mahadasha_start_year_float: maha_start,
        mahadasha_end_year_float: maha_end,
        antardasha_start_year_float: antar_start,
        antardasha_end_year_float: antar_end,
    }
}

/// Resolve the active Mahadasha & Antardasha for any `target_year_float` modulo the 120-year cycle.
pub fn resolve_vimshottari_at_year(
    dasha: &VimshottariDashaReport,
    target_year_float: f64,
) -> VimshottariActivePeriod {
    resolve_active_period_from_mahadashas(&dasha.mahadashas, target_year_float)
}

#[allow(clippy::too_many_arguments)]
fn build_point_placement(
    id: &str,
    sanskrit_name: &str,
    tropical_lon_deg: f64,
    sidereal_lon_deg: f64,
    is_retrograde: bool,
    lagna_d1_idx: usize,
    lagna_d9_idx: usize,
    lagna_d10_idx: usize,
) -> JyotishPointPlacement {
    let trop = normalize_deg(tropical_lon_deg);
    let sid = normalize_deg(sidereal_lon_deg);
    let d1_idx = compute_d1_rashi_index(sid);
    let degree_in_sign = (sid - (d1_idx as f64) * 30.0).max(0.0);
    let nak = compute_nakshatra(sid);
    let d9_idx = compute_d9_navamsa_index(sid);
    let d10_idx = compute_d10_dasamsa_index(sid);

    JyotishPointPlacement {
        id: id.to_string(),
        sanskrit_name: sanskrit_name.to_string(),
        tropical_lon_deg: trop,
        sidereal_lon_deg: sid,
        degree_in_sign,
        is_retrograde,
        d1_rashi_index: d1_idx as u8,
        d1_rashi_name: RASHI_NAMES[d1_idx].to_string(),
        d1_sign_en: RASHI_NAMES_EN[d1_idx].to_string(),
        d1_house: whole_sign_house(d1_idx, lagna_d1_idx),
        nakshatra_index: nak.nakshatra_index,
        nakshatra_name: nak.nakshatra_name,
        pada: nak.pada,
        nakshatra_lord: nak.lord,
        d9_rashi_index: d9_idx as u8,
        d9_rashi_name: RASHI_NAMES[d9_idx].to_string(),
        d9_sign_en: RASHI_NAMES_EN[d9_idx].to_string(),
        d9_house: whole_sign_house(d9_idx, lagna_d9_idx),
        d10_rashi_index: d10_idx as u8,
        d10_rashi_name: RASHI_NAMES[d10_idx].to_string(),
        d10_sign_en: RASHI_NAMES_EN[d10_idx].to_string(),
        d10_house: whole_sign_house(d10_idx, lagna_d10_idx),
    }
}

fn validate_finite(name: &str, value: f64) -> Result<(), WestError> {
    if !value.is_finite() {
        return Err(WestError::InvalidInput(format!("{name} must be finite")));
    }
    Ok(())
}

/// Compile a deterministic Jyotish chart directly from Julian Day and Tropical longitudes.
/// Produces bit-identical JSON and RFC 8785 JCS SHA-256 to TypeScript `compileJyotishFromTropical`.
pub fn compile_jyotish_from_tropical(
    input: &JyotishTropicalInput,
) -> Result<JyotishDeterministicChart, WestError> {
    validate_finite("julianDay", input.julian_day)?;
    validate_finite("tropicalLagnaDeg", input.tropical_lagna_deg)?;
    validate_finite("tropicalGrahas.sun", input.tropical_grahas.sun)?;
    validate_finite("tropicalGrahas.moon", input.tropical_grahas.moon)?;
    validate_finite("tropicalGrahas.mars", input.tropical_grahas.mars)?;
    validate_finite("tropicalGrahas.mercury", input.tropical_grahas.mercury)?;
    validate_finite("tropicalGrahas.jupiter", input.tropical_grahas.jupiter)?;
    validate_finite("tropicalGrahas.venus", input.tropical_grahas.venus)?;
    validate_finite("tropicalGrahas.saturn", input.tropical_grahas.saturn)?;
    validate_finite("tropicalGrahas.rahu", input.tropical_grahas.rahu)?;

    let retro = input.retrograde.unwrap_or_default();
    let ayanamsa_deg = lahiri_ayanamsa_deg(input.julian_day);

    let lagna_sid = tropical_to_sidereal(input.tropical_lagna_deg, ayanamsa_deg);
    let lagna_d1_idx = compute_d1_rashi_index(lagna_sid);
    let lagna_d9_idx = compute_d9_navamsa_index(lagna_sid);
    let lagna_d10_idx = compute_d10_dasamsa_index(lagna_sid);

    let lagna = build_point_placement(
        "lagna",
        "Lagna",
        input.tropical_lagna_deg,
        lagna_sid,
        false,
        lagna_d1_idx,
        lagna_d9_idx,
        lagna_d10_idx,
    );

    let g = &input.tropical_grahas;
    let sun_sid = tropical_to_sidereal(g.sun, ayanamsa_deg);
    let moon_sid = tropical_to_sidereal(g.moon, ayanamsa_deg);
    let mars_sid = tropical_to_sidereal(g.mars, ayanamsa_deg);
    let mercury_sid = tropical_to_sidereal(g.mercury, ayanamsa_deg);
    let jupiter_sid = tropical_to_sidereal(g.jupiter, ayanamsa_deg);
    let venus_sid = tropical_to_sidereal(g.venus, ayanamsa_deg);
    let saturn_sid = tropical_to_sidereal(g.saturn, ayanamsa_deg);
    let rahu_sid = tropical_to_sidereal(g.rahu, ayanamsa_deg);
    let ketu_trop = normalize_deg(g.rahu + 180.0);
    let ketu_sid = normalize_deg(rahu_sid + 180.0);

    let grahas = vec![
        build_point_placement("sun", "Surya", g.sun, sun_sid, retro.sun, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("moon", "Chandra", g.moon, moon_sid, retro.moon, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("mars", "Mangala", g.mars, mars_sid, retro.mars, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("mercury", "Budha", g.mercury, mercury_sid, retro.mercury, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("jupiter", "Guru", g.jupiter, jupiter_sid, retro.jupiter, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("venus", "Shukra", g.venus, venus_sid, retro.venus, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("saturn", "Shani", g.saturn, saturn_sid, retro.saturn, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("rahu", "Rahu", g.rahu, rahu_sid, retro.rahu, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
        build_point_placement("ketu", "Ketu", ketu_trop, ketu_sid, retro.ketu, lagna_d1_idx, lagna_d9_idx, lagna_d10_idx),
    ];

    let birth_year_float = jd_to_decimal_year(input.julian_day);
    let vimshottari = compute_vimshottari_dasha(moon_sid, birth_year_float);

    let mut chart = JyotishDeterministicChart {
        contract_version: JYOTISH_CONTRACT_VERSION.to_string(),
        ayanamsa_name: JYOTISH_AYANAMSA_NAME.to_string(),
        julian_day: input.julian_day,
        ayanamsa_deg,
        lagna,
        grahas,
        vimshottari,
        sha256: String::new(),
    };
    chart.sha256 = compute_contract_sha256(&chart)?;
    Ok(chart)
}

/// Extract deterministic tropical inputs from `sovana-ephemeris` for a UTC ISO timestamp & coordinates.
pub fn extract_tropical_input_from_ephemeris(
    eph: &EphemerisEngine<'_>,
    utc_iso: &str,
    latitude_deg: f64,
    longitude_deg: f64,
) -> Result<JyotishTropicalInput, WestError> {
    if !latitude_deg.is_finite() || !(-90.0..=90.0).contains(&latitude_deg) {
        return Err(WestError::InvalidInput(format!(
            "latitudeDeg out of range [-90, 90]: {latitude_deg}"
        )));
    }
    if !longitude_deg.is_finite() || !(-180.0..=180.0).contains(&longitude_deg) {
        return Err(WestError::InvalidInput(format!(
            "longitudeDeg out of range [-180, 180]: {longitude_deg}"
        )));
    }

    let ori = EphemerisEngine::compute_earth_orientation_iso(utc_iso, longitude_deg)?;
    let trop_angles = compute_tropical_angles(ori.lst_deg, latitude_deg, ori.obliquity_true_deg);

    let sun = eph.compute_body(BodyId::Sun, ori.jd_tt);
    let moon = eph.compute_body(BodyId::Moon, ori.jd_tt);
    let mars = eph.compute_body(BodyId::Mars, ori.jd_tt);
    let mercury = eph.compute_body(BodyId::Mercury, ori.jd_tt);
    let jupiter = eph.compute_body(BodyId::Jupiter, ori.jd_tt);
    let venus = eph.compute_body(BodyId::Venus, ori.jd_tt);
    let saturn = eph.compute_body(BodyId::Saturn, ori.jd_tt);
    let rahu = eph.compute_body(BodyId::TrueNorthNode, ori.jd_tt);

    Ok(JyotishTropicalInput {
        julian_day: ori.jd_tt,
        tropical_lagna_deg: trop_angles.asc_deg,
        tropical_grahas: TropicalGrahaLongitudes {
            sun: sun.longitude_deg,
            moon: moon.longitude_deg,
            mars: mars.longitude_deg,
            mercury: mercury.longitude_deg,
            jupiter: jupiter.longitude_deg,
            venus: venus.longitude_deg,
            saturn: saturn.longitude_deg,
            rahu: rahu.longitude_deg,
        },
        retrograde: Some(GrahaRetrogradeFlags {
            sun: sun.is_retrograde,
            moon: moon.is_retrograde,
            mars: mars.is_retrograde,
            mercury: mercury.is_retrograde,
            jupiter: jupiter.is_retrograde,
            venus: venus.is_retrograde,
            saturn: saturn.is_retrograde,
            rahu: true,
            ketu: true,
        }),
    })
}

/// Compile a full deterministic Jyotish chart directly from `sovana-ephemeris` (SVNEPH02 JPL DE440s or fallback).
pub fn compile_jyotish_from_ephemeris(
    eph: &EphemerisEngine<'_>,
    utc_iso: &str,
    latitude_deg: f64,
    longitude_deg: f64,
) -> Result<JyotishDeterministicChart, WestError> {
    let tropical = extract_tropical_input_from_ephemeris(eph, utc_iso, latitude_deg, longitude_deg)?;
    compile_jyotish_from_tropical(&tropical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BirthMomentInput;
    use crate::vedic::{compile_jyotish_chart, JyotishAyanamsa, JyotishChartRequest};
    use sovana_geo_time::sha256_canonical;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenBirthContext {
        utc_iso: String,
        latitude_deg: f64,
        longitude_deg: f64,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenPointExpectation {
        sidereal_lon_deg: f64,
        d1_rashi_index: u8,
        d1_rashi_name: String,
        d1_house: u8,
        nakshatra_index: u8,
        nakshatra_name: String,
        pada: u8,
        nakshatra_lord: String,
        d9_rashi_index: u8,
        d9_rashi_name: String,
        d9_house: u8,
        d10_rashi_index: u8,
        d10_rashi_name: String,
        d10_house: u8,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenExpected {
        ayanamsa_deg: f64,
        lagna: GoldenPointExpectation,
        sun: GoldenPointExpectation,
        moon: GoldenPointExpectation,
        rahu_sidereal_lon_deg: f64,
        ketu_sidereal_lon_deg: f64,
        birth_nakshatra_name: String,
        birth_nakshatra_lord: String,
        birth_balance_years: f64,
        mahadasha_lords: Vec<String>,
        active_at_birth_mahadasha: String,
        active_at_birth_antardasha: String,
        sha256: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenVector {
        id: String,
        description: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        birth_context: Option<GoldenBirthContext>,
        input: JyotishTropicalInput,
        expected: GoldenExpected,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GoldenFile {
        schema_version: String,
        contract_version: String,
        ayanamsa_name: String,
        vectors: Vec<GoldenVector>,
    }

    fn assert_point_matches(actual: &JyotishPointPlacement, expected: &GoldenPointExpectation, label: &str) {
        assert!(
            (actual.sidereal_lon_deg - expected.sidereal_lon_deg).abs() < 1e-12,
            "{label} sidereal_lon_deg mismatch: {} vs {}",
            actual.sidereal_lon_deg,
            expected.sidereal_lon_deg
        );
        assert_eq!(actual.d1_rashi_index, expected.d1_rashi_index, "{label} d1_rashi_index");
        assert_eq!(actual.d1_rashi_name, expected.d1_rashi_name, "{label} d1_rashi_name");
        assert_eq!(actual.d1_house, expected.d1_house, "{label} d1_house");
        assert_eq!(actual.nakshatra_index, expected.nakshatra_index, "{label} nakshatra_index");
        assert_eq!(actual.nakshatra_name, expected.nakshatra_name, "{label} nakshatra_name");
        assert_eq!(actual.pada, expected.pada, "{label} pada");
        assert_eq!(actual.nakshatra_lord, expected.nakshatra_lord, "{label} nakshatra_lord");
        assert_eq!(actual.d9_rashi_index, expected.d9_rashi_index, "{label} d9_rashi_index");
        assert_eq!(actual.d9_rashi_name, expected.d9_rashi_name, "{label} d9_rashi_name");
        assert_eq!(actual.d9_house, expected.d9_house, "{label} d9_house");
        assert_eq!(actual.d10_rashi_index, expected.d10_rashi_index, "{label} d10_rashi_index");
        assert_eq!(actual.d10_rashi_name, expected.d10_rashi_name, "{label} d10_rashi_name");
        assert_eq!(actual.d10_house, expected.d10_house, "{label} d10_house");
    }

    #[test]
    fn jyotish_lahiri_ayanamsa_matches_zodiac_and_precession() {
        assert!((lahiri_ayanamsa_deg(JD_J2000) - LAHIRI_J2000_DEG).abs() < 1e-12);
        for offset_years in [-100.0, -50.0, 0.0, 25.0, 50.0, 100.0] {
            let jd = JD_J2000 + offset_years * 365.25;
            let a1 = lahiri_ayanamsa_deg(jd);
            let a2 = lahiri_ayanamsa_polynomial_deg(jd);
            assert_eq!(a1.to_bits(), a2.to_bits(), "bit-exact match at offset {offset_years}");
        }
        // ~50.29"/year forward precession
        let rate_arcsec_per_yr = (lahiri_ayanamsa_deg(JD_J2000 + 365.25) - lahiri_ayanamsa_deg(JD_J2000)) * 3600.0;
        assert!((rate_arcsec_per_yr - 50.288).abs() < 0.01, "rate = {rate_arcsec_per_yr}");
    }

    #[test]
    fn jyotish_verifies_all_27_nakshatras_4_padas_and_exact_boundaries() {
        let span = NAKSHATRA_SPAN_DEG;
        for i in 0..27 {
            for p in 1u8..=4 {
                let lon = (i as f64) * span + (f64::from(p) - 0.5) * PADA_SPAN_DEG;
                let nak = compute_nakshatra(lon);
                assert_eq!(nak.nakshatra_index as usize, i);
                assert_eq!(nak.nakshatra_name, NAKSHATRA_NAMES[i]);
                assert_eq!(nak.pada, p);
                assert_eq!(nak.lord, VIMSHOTTARI_CYCLE[i % 9].0);
                assert!((nak.elapsed_fraction + nak.remaining_fraction - 1.0).abs() < 1e-15);
            }
        }
        // Exact 40-degree multiples (no IEEE-754 floor underflow)
        for mult in 0..9 {
            let lon = (mult as f64) * 40.0;
            let nak = compute_nakshatra(lon);
            assert_eq!(nak.nakshatra_index as usize, mult * 3);
            assert_eq!(nak.pada, 1);
            assert_eq!(nak.elapsed_fraction, 0.0);
            assert_eq!(nak.remaining_fraction, 1.0);
        }
        // Upper wrap near 360 deg stays in Revati Pada 4
        let revati = compute_nakshatra(359.999_999);
        assert_eq!(revati.nakshatra_index, 26);
        assert_eq!(revati.nakshatra_name, "Revati");
        assert_eq!(revati.pada, 4);
        assert_eq!(revati.lord, "Mercury");
    }

    #[test]
    fn jyotish_d9_triplicity_and_continuous_formulas_are_identical() {
        // Explicit element triplicity start checks
        assert_eq!(compute_d9_navamsa_index(0.0), 0);   // Fire Mesha -> Mesha (0)
        assert_eq!(compute_d9_navamsa_index(120.0), 0); // Fire Simha -> Mesha (0)
        assert_eq!(compute_d9_navamsa_index(240.0), 0); // Fire Dhanu -> Mesha (0)
        assert_eq!(compute_d9_navamsa_index(30.0), 9);  // Earth Vrishabha -> Makara (9)
        assert_eq!(compute_d9_navamsa_index(150.0), 9); // Earth Kanya -> Makara (9)
        assert_eq!(compute_d9_navamsa_index(270.0), 9); // Earth Makara -> Makara (9)
        assert_eq!(compute_d9_navamsa_index(60.0), 6);  // Air Mithuna -> Tula (6)
        assert_eq!(compute_d9_navamsa_index(180.0), 6); // Air Tula -> Tula (6)
        assert_eq!(compute_d9_navamsa_index(300.0), 6); // Air Kumbha -> Tula (6)
        assert_eq!(compute_d9_navamsa_index(90.0), 3);  // Water Karka -> Karka (3)
        assert_eq!(compute_d9_navamsa_index(210.0), 3); // Water Vrishchika -> Karka (3)
        assert_eq!(compute_d9_navamsa_index(330.0), 3); // Water Meena -> Karka (3)

        // Verify equivalence across all 108 pada midpoints and 3,600 dense points (0.1 deg step)
        for p in 0..108 {
            let lon = (p as f64 + 0.5) * PADA_SPAN_DEG;
            assert_eq!(
                compute_d9_navamsa_index(lon),
                compute_d9_navamsa_continuous_index(lon),
                "mismatch at pada {p} lon={lon}"
            );
            assert_eq!(compute_d9_navamsa_index(lon), p % 12);
        }
        for step in 0..3600 {
            let lon = (step as f64) * 0.1 + 0.01;
            assert_eq!(
                compute_d9_navamsa_index(lon),
                compute_d9_navamsa_continuous_index(lon),
                "mismatch at lon={lon}"
            );
        }
    }

    #[test]
    fn jyotish_d10_odd_and_even_parashara_rules() {
        for rashi in 0..12 {
            for part in 0..10 {
                let lon = (rashi as f64) * 30.0 + (part as f64) * 3.0 + 1.5;
                let expected = if rashi % 2 == 0 {
                    (rashi + part) % 12
                } else {
                    (rashi + 8 + part) % 12
                };
                assert_eq!(
                    compute_d10_dasamsa_index(lon),
                    expected,
                    "D10 mismatch rashi={rashi} part={part}"
                );
            }
        }
    }

    #[test]
    fn jyotish_vimshottari_120_year_and_antardasha_exact_sums() {
        // Moon at 20.0 deg = exact midpoint of Bharani (Venus 20y -> balance = 10.0y)
        let dasha = compute_vimshottari_dasha(20.0, 2000.0);
        assert_eq!(dasha.birth_nakshatra_name, "Bharani");
        assert_eq!(dasha.birth_nakshatra_lord, "Venus");
        assert!((dasha.remaining_fraction - 0.5).abs() < 1e-12);
        assert!((dasha.birth_balance_years - 10.0).abs() < 1e-12);
        assert_eq!(dasha.mahadashas.len(), 9);
        assert!((dasha.mahadashas[0].start_year_float - 1990.0).abs() < 1e-12);
        assert!((dasha.mahadashas[0].end_year_float - 2010.0).abs() < 1e-12);

        let maha_sum: f64 = dasha.mahadashas.iter().map(|m| m.duration_years).sum();
        assert!((maha_sum - 120.0).abs() < 1e-12);

        for (i, m) in dasha.mahadashas.iter().enumerate() {
            assert_eq!(m.antardashas.len(), 9);
            assert_eq!(m.antardashas[0].lord, m.lord, "Antardasha must start with Mahadasha lord");
            let antar_sum: f64 = m.antardashas.iter().map(|a| a.duration_years).sum();
            assert!(
                (antar_sum - m.duration_years).abs() < 1e-11,
                "Antardasha sum {antar_sum} != Maha {}",
                m.duration_years
            );
            assert!((m.antardashas[8].end_year_float - m.end_year_float).abs() < 1e-11);
            if i > 0 {
                assert_eq!(m.start_year_float, dasha.mahadashas[i - 1].end_year_float);
            }
            for j in 1..9 {
                assert_eq!(m.antardashas[j].start_year_float, m.antardashas[j - 1].end_year_float);
            }
        }

        // Active at birth must bracket birth_year_float (2000.0) inside Venus Mahadasha
        assert_eq!(dasha.active_at_birth.mahadasha_lord, "Venus");
        assert!(dasha.active_at_birth.antardasha_start_year_float <= 2000.0);
        assert!(2000.0 <= dasha.active_at_birth.antardasha_end_year_float);

        // Wrapping past 120 years resolves cleanly into 2nd cycle
        let future = resolve_vimshottari_at_year(&dasha, 2120.0);
        assert_eq!(future.mahadasha_lord, "Venus");
        assert_eq!(future.antardasha_lord, dasha.active_at_birth.antardasha_lord);
    }

    #[test]
    fn jyotish_rejects_non_finite_inputs() {
        let bad = JyotishTropicalInput {
            julian_day: f64::NAN,
            tropical_lagna_deg: 0.0,
            tropical_grahas: TropicalGrahaLongitudes {
                sun: 0.0,
                moon: 0.0,
                mars: 0.0,
                mercury: 0.0,
                jupiter: 0.0,
                venus: 0.0,
                saturn: 0.0,
                rahu: 0.0,
            },
            retrograde: None,
        };
        assert!(compile_jyotish_from_tropical(&bad).is_err());
    }

    #[test]
    fn jyotish_verifies_golden_vectors_and_vedic_parity() {
        let golden_path = repo_root().join("tests/golden/jyotish_golden_vectors.json");
        let raw = std::fs::read_to_string(&golden_path).expect("read jyotish_golden_vectors.json");
        let golden: GoldenFile = serde_json::from_str(&raw).expect("parse golden file");
        assert!(golden.vectors.len() >= 10, "expected >= 10 golden vectors");

        let eph_bytes = std::fs::read(repo_root().join("specs/ephemeris/svneph02_1900_2100.bin"))
            .expect("read svneph02");
        let eph = EphemerisEngine::from_svneph02_bytes(&eph_bytes).expect("parse svneph02");

        for v in &golden.vectors {
            let chart = compile_jyotish_from_tropical(&v.input).expect("compile vector");
            assert_eq!(chart.sha256, v.expected.sha256, "SHA-256 mismatch for {}", v.id);
            assert!(
                (chart.ayanamsa_deg - v.expected.ayanamsa_deg).abs() < 1e-12,
                "ayanamsa mismatch for {}",
                v.id
            );
            assert_point_matches(&chart.lagna, &v.expected.lagna, &format!("{}:lagna", v.id));
            assert_point_matches(&chart.grahas[0], &v.expected.sun, &format!("{}:sun", v.id));
            assert_point_matches(&chart.grahas[1], &v.expected.moon, &format!("{}:moon", v.id));
            assert!((chart.grahas[7].sidereal_lon_deg - v.expected.rahu_sidereal_lon_deg).abs() < 1e-12);
            assert!((chart.grahas[8].sidereal_lon_deg - v.expected.ketu_sidereal_lon_deg).abs() < 1e-12);
            let rk_diff = normalize_deg(chart.grahas[8].sidereal_lon_deg - chart.grahas[7].sidereal_lon_deg);
            assert!((rk_diff - 180.0).abs() < 1e-9, "Rahu/Ketu diff for {}", v.id);
            assert_eq!(chart.vimshottari.birth_nakshatra_name, v.expected.birth_nakshatra_name);
            assert_eq!(chart.vimshottari.birth_nakshatra_lord, v.expected.birth_nakshatra_lord);
            assert!((chart.vimshottari.birth_balance_years - v.expected.birth_balance_years).abs() < 1e-12);
            let actual_lords: Vec<String> = chart.vimshottari.mahadashas.iter().map(|m| m.lord.clone()).collect();
            assert_eq!(actual_lords, v.expected.mahadasha_lords);
            assert_eq!(chart.vimshottari.active_at_birth.mahadasha_lord, v.expected.active_at_birth_mahadasha);
            assert_eq!(chart.vimshottari.active_at_birth.antardasha_lord, v.expected.active_at_birth_antardasha);

            // Recompute canonical SHA-256 independently
            let mut val = serde_json::to_value(&chart).unwrap();
            val.as_object_mut().unwrap().remove("sha256");
            assert_eq!(sha256_canonical(&val).unwrap(), chart.sha256);

            // For ephemeris-backed vectors, verify SVNEPH02 extraction + parity with vedic.rs
            if let Some(ref ctx) = v.birth_context {
                let from_eph = compile_jyotish_from_ephemeris(
                    &eph,
                    &ctx.utc_iso,
                    ctx.latitude_deg,
                    ctx.longitude_deg,
                )
                .expect("compile_jyotish_from_ephemeris");
                let from_eph_repeat = compile_jyotish_from_ephemeris(
                    &eph,
                    &ctx.utc_iso,
                    ctx.latitude_deg,
                    ctx.longitude_deg,
                )
                .expect("compile_jyotish_from_ephemeris repeat");
                assert_eq!(from_eph.sha256, from_eph_repeat.sha256, "ephemeris determinism for {}", v.id);
                assert!((from_eph.ayanamsa_deg - v.expected.ayanamsa_deg).abs() < 1e-5);
                assert_eq!(from_eph.lagna.d1_rashi_index, v.expected.lagna.d1_rashi_index);
                assert_eq!(from_eph.lagna.d9_rashi_index, v.expected.lagna.d9_rashi_index);
                assert_eq!(from_eph.lagna.d10_rashi_index, v.expected.lagna.d10_rashi_index);
                assert_eq!(from_eph.grahas[1].nakshatra_name, v.expected.birth_nakshatra_name);
                assert_eq!(
                    from_eph.vimshottari.active_at_birth.mahadasha_lord,
                    v.expected.active_at_birth_mahadasha
                );
                assert_eq!(
                    from_eph.vimshottari.active_at_birth.antardasha_lord,
                    v.expected.active_at_birth_antardasha
                );

                let vedic_chart = compile_jyotish_chart(
                    &eph,
                    &JyotishChartRequest {
                        birth: BirthMomentInput {
                            name: None,
                            utc_iso: ctx.utc_iso.clone(),
                            latitude_deg: ctx.latitude_deg,
                            longitude_deg: ctx.longitude_deg,
                            elevation_meters: 0.0,
                            timezone_id: None,
                        },
                        target_utc_iso: None,
                        ayanamsa: Some(JyotishAyanamsa::SiderealLahiri),
                    },
                )
                .expect("vedic parity");
                assert!((from_eph.ayanamsa_deg - vedic_chart.ayanamsa_deg).abs() < 1e-12);
                assert_eq!(from_eph.lagna.d1_rashi_index, vedic_chart.lagna.rashi_index);
                assert_eq!(from_eph.lagna.d9_rashi_index, vedic_chart.lagna.d9_rashi_index);
                assert_eq!(from_eph.lagna.d10_rashi_index, vedic_chart.lagna.d10_rashi_index);
                for (a, b) in from_eph.grahas.iter().zip(vedic_chart.grahas.iter()) {
                    assert_eq!(a.id, b.id);
                    assert!((a.sidereal_lon_deg - b.longitude_deg).abs() < 1e-12);
                    assert_eq!(a.d1_rashi_index, b.rashi_index);
                    assert_eq!(a.d9_rashi_index, b.d9_rashi_index);
                    assert_eq!(a.d10_rashi_index, b.d10_rashi_index);
                    assert_eq!(a.nakshatra_index, b.nakshatra_index);
                    assert_eq!(a.pada, b.pada);
                }
            }
        }
    }
}
