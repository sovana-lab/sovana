//! Pure synchronous clean-room Western & Hellenistic astrology engine for SOVANA (`AGPL-3.0-only`).

pub mod aspects;
pub mod engine;
pub mod hellenistic;
pub mod houses;
pub mod jyotish;
pub mod types;
pub mod vedic;
pub mod zodiac;

pub use aspects::{
    antiscion_deg, compute_antiscia, compute_cross_aspects, compute_declination_aspects,
    compute_natal_aspects, contra_antiscion_deg,
};
pub use engine::{
    cast_western_natal, compute_contract_sha256, compute_lunar_return, compute_profections,
    compute_solar_return, compute_synastry, compute_transits, jd_ut_to_iso,
};
pub use hellenistic::{
    compute_annual_profection, compute_lots, compute_sect, evaluate_dignities,
    traditional_domicile_ruler,
};
pub use houses::{assign_house, compute_houses, compute_tropical_angles, POLAR_THRESHOLD_DEG};
pub use sovana_ephemeris::{BodyId, BodyState, EphemerisEngine, EphemerisSource};
pub use types::*;
pub use vedic::{
    compile_jyotish_chart, compute_d10_rashi_index, compute_d9_rashi_index, compute_nakshatra,
    compute_vimshottari_dasha, parashara_dignity, JyotishAyanamsa, JyotishBodyPlacement,
    JyotishChartRequest, JyotishChartResponse, JyotishDignity, VimshottariActiveTarget,
    VimshottariDasha, VimshottariMahadasha, JYOTISH_CONTRACT_VERSION, VIMSHOTTARI_CYCLE,
    VIMSHOTTARI_TOTAL_YEARS, VIMSHOTTARI_YEAR_BASIS_DAYS,
};
pub use zodiac::{apply_zodiac_longitude, compute_ayanamsa_deg, true_citra_ayanamsa_deg};
