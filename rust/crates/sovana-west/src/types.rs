//! Serde-serializable Western astrology contract types conforming 100% to `specs/west/west-api-contract.v1.json`.

use core::fmt;
use serde::{Deserialize, Serialize};
use sovana_ephemeris::{normalize_deg, BodyId, EphemerisError, EphemerisSource};

pub const CONTRACT_VERSION: &str = "west-v1";
pub const ENGINE_VERSION: &str = concat!("sovana-west/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZodiacType {
    #[default]
    Tropical,
    Sidereal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AyanamsaId {
    #[default]
    None,
    Lahiri,
    FaganBradley,
    Raman,
    Krishnamurti,
    TrueCitra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HouseSystemId {
    WholeSign,
    #[default]
    Placidus,
    Koch,
    Porphyry,
    Equal,
    Regiomontanus,
    Campanus,
    Alcabitius,
    Topocentric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolarFallbackPolicy {
    Porphyry,
    #[default]
    WholeSign,
    Equal,
}

impl From<PolarFallbackPolicy> for HouseSystemId {
    fn from(value: PolarFallbackPolicy) -> Self {
        match value {
            PolarFallbackPolicy::Porphyry => HouseSystemId::Porphyry,
            PolarFallbackPolicy::WholeSign => HouseSystemId::WholeSign,
            PolarFallbackPolicy::Equal => HouseSystemId::Equal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZodiacSign {
    Aries,
    Taurus,
    Gemini,
    Cancer,
    Leo,
    Virgo,
    Libra,
    Scorpio,
    Sagittarius,
    Capricorn,
    Aquarius,
    Pisces,
}

impl ZodiacSign {
    pub const ALL: [ZodiacSign; 12] = [
        ZodiacSign::Aries,
        ZodiacSign::Taurus,
        ZodiacSign::Gemini,
        ZodiacSign::Cancer,
        ZodiacSign::Leo,
        ZodiacSign::Virgo,
        ZodiacSign::Libra,
        ZodiacSign::Scorpio,
        ZodiacSign::Sagittarius,
        ZodiacSign::Capricorn,
        ZodiacSign::Aquarius,
        ZodiacSign::Pisces,
    ];

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(idx: usize) -> Self {
        Self::ALL[idx % 12]
    }

    #[inline]
    pub fn from_longitude(lon_deg: f64) -> (Self, f64) {
        let norm = normalize_deg(lon_deg);
        let idx = ((norm / 30.0).floor() as usize) % 12;
        let deg_in_sign = norm - (idx as f64) * 30.0;
        let clamped_deg = if deg_in_sign >= 30.0 {
            29.999_999_999
        } else if deg_in_sign < 0.0 {
            0.0
        } else {
            deg_in_sign
        };
        (Self::ALL[idx], clamped_deg)
    }

    /// Masculine (Fire/Air) signs are even indices (Aries=0, Gemini=2, ...).
    #[inline]
    pub fn is_masculine(self) -> bool {
        self.index().is_multiple_of(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AspectType {
    Conjunction,
    Opposition,
    Trine,
    Square,
    Sextile,
    Quincunx,
    Semisextile,
    Semisquare,
    Sesquiquadrate,
    Quintile,
    Parallel,
    Contraparallel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DignityTag {
    Domicile,
    Exaltation,
    Triplicity,
    EgyptianTerm,
    PtolemaicTerm,
    Decan,
    Detriment,
    Fall,
    Peregrine,
    MutualReception,
    Hayz,
    Combust,
    Cazimi,
    UnderBeams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sect {
    Day,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LotId {
    Fortune,
    Spirit,
    Eros,
    Necessity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BirthMomentInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub utc_iso: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    #[serde(default)]
    pub elevation_meters: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WestChartOptions {
    #[serde(default)]
    pub zodiac: ZodiacType,
    #[serde(default)]
    pub ayanamsa: AyanamsaId,
    #[serde(default)]
    pub house_system: HouseSystemId,
    #[serde(default)]
    pub polar_fallback: PolarFallbackPolicy,
    #[serde(default = "default_true")]
    pub include_asteroids: bool,
    #[serde(default)]
    pub include_minor_aspects: bool,
    #[serde(default = "default_true")]
    pub include_hellenistic: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profection_target_age: Option<u32>,
}

const fn default_true() -> bool {
    true
}

impl Default for WestChartOptions {
    fn default() -> Self {
        Self {
            zodiac: ZodiacType::Tropical,
            ayanamsa: AyanamsaId::None,
            house_system: HouseSystemId::Placidus,
            polar_fallback: PolarFallbackPolicy::WholeSign,
            include_asteroids: true,
            include_minor_aspects: false,
            include_hellenistic: true,
            profection_target_age: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Angles {
    pub asc_deg: f64,
    pub mc_deg: f64,
    pub desc_deg: f64,
    pub ic_deg: f64,
    pub vertex_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HousesOutput {
    pub requested_system: HouseSystemId,
    pub effective_system: HouseSystemId,
    pub house_fallback_applied: bool,
    pub fallback_reason: Option<String>,
    pub cusps_deg: [f64; 12],
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DignitySummary {
    pub essential_score: i32,
    pub tags: Vec<DignityTag>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyPlacement {
    pub id: BodyId,
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub distance_au: f64,
    pub speed_lon_deg_per_day: f64,
    pub declination_deg: f64,
    pub is_retrograde: bool,
    pub is_stationary: bool,
    pub is_out_of_bounds: bool,
    pub sign: ZodiacSign,
    pub degree_in_sign: f64,
    pub house: u8,
    pub dignities: DignitySummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AspectEntry {
    pub body_a: String,
    pub body_b: String,
    pub aspect: AspectType,
    pub exact_angle_deg: f64,
    pub orb_deg: f64,
    pub applying: bool,
    pub out_of_sign: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntisciaEntry {
    pub body_a: String,
    pub body_b: String,
    pub kind: &'static str,
    pub mirror_lon_deg: f64,
    pub orb_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HellenisticLot {
    pub id: LotId,
    pub name: String,
    pub longitude_deg: f64,
    pub sign: ZodiacSign,
    pub degree_in_sign: f64,
    pub house: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnualProfection {
    pub age: u32,
    pub profected_house: u8,
    pub profected_sign: ZodiacSign,
    pub lord_of_the_year: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HellenisticSection {
    pub lots: Vec<HellenisticLot>,
    pub annual_profection: AnnualProfection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NatalRequest {
    pub birth: BirthMomentInput,
    #[serde(default)]
    pub options: Option<WestChartOptions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatalResponse {
    pub contract_version: String,
    pub engine: String,
    pub ephemeris_source: EphemerisSource,
    pub julian_day_ut: f64,
    pub julian_day_tt: f64,
    pub delta_t_seconds: f64,
    pub gmst_deg: f64,
    pub lst_deg: f64,
    pub obliquity_true_deg: f64,
    pub zodiac: ZodiacType,
    pub ayanamsa_deg: f64,
    pub sect: Sect,
    pub angles: Angles,
    pub houses: HousesOutput,
    pub bodies: Vec<BodyPlacement>,
    pub aspects: Vec<AspectEntry>,
    pub hellenistic: HellenisticSection,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransitsRequest {
    pub natal: BirthMomentInput,
    pub transit_utc_iso: String,
    #[serde(default)]
    pub options: Option<WestChartOptions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitsResponse {
    pub contract_version: String,
    pub engine: String,
    pub ephemeris_source: EphemerisSource,
    pub transit_utc_iso: String,
    pub transit_bodies: Vec<BodyPlacement>,
    pub natal_to_transit_aspects: Vec<AspectEntry>,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SynastryRequest {
    pub person_a: BirthMomentInput,
    pub person_b: BirthMomentInput,
    #[serde(default)]
    pub options: Option<WestChartOptions>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositeMidpoint {
    pub id: BodyId,
    pub longitude_deg: f64,
    pub sign: ZodiacSign,
    pub degree_in_sign: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SynastryResponse {
    pub contract_version: String,
    pub engine: String,
    pub ephemeris_source: EphemerisSource,
    pub chart_a: NatalResponse,
    pub chart_b: NatalResponse,
    pub inter_aspects: Vec<AspectEntry>,
    pub composite_midpoints: Vec<CompositeMidpoint>,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfectionResponse {
    pub contract_version: String,
    pub annual_profection: AnnualProfection,
    pub lord_placement: BodyPlacement,
    pub activated_bodies: Vec<BodyPlacement>,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnChartResponse {
    pub contract_version: String,
    pub return_kind: String,
    pub exact_utc_iso: String,
    pub natal_longitude_deg: f64,
    pub return_chart: NatalResponse,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WestError {
    InvalidInput(String),
    Ephemeris(String),
    Serialization(String),
}

impl From<EphemerisError> for WestError {
    fn from(value: EphemerisError) -> Self {
        WestError::Ephemeris(value.to_string())
    }
}

impl fmt::Display for WestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WestError::InvalidInput(m) => write!(f, "invalid western chart input: {m}"),
            WestError::Ephemeris(m) => write!(f, "ephemeris error: {m}"),
            WestError::Serialization(m) => write!(f, "serialization error: {m}"),
        }
    }
}

impl std::error::Error for WestError {}
