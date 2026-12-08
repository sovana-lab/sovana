//! Pure synchronous clean-room Western & Hellenistic astrology engine for SOVANA (`AGPL-3.0-only`).

pub mod aspects;
pub mod houses;
pub mod types;
pub mod zodiac;

pub use aspects::{
    antiscion_deg, compute_antiscia, compute_cross_aspects, compute_declination_aspects,
    compute_natal_aspects, contra_antiscion_deg,
};
pub use houses::{assign_house, compute_houses, compute_tropical_angles, POLAR_THRESHOLD_DEG};
pub use sovana_ephemeris::{BodyId, BodyState, EphemerisEngine, EphemerisSource};
pub use types::*;
pub use zodiac::{apply_zodiac_longitude, compute_ayanamsa_deg, true_citra_ayanamsa_deg};
