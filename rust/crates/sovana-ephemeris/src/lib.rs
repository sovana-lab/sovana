//! Pure synchronous clean-room astrodynamics & ephemeris crate for SOVANA (`AGPL-3.0-only`).
//!
//! Combines:
//! - `Svneph02Kernel`: compact `< 1.5 MB` Chebyshev binary built from NASA JPL DE440s + Small-Body SPK (`1900..2100`, `< 0.5"` error across all 19 bodies)
//! - `SpkType2Kernel`: clean-room NASA NAIF DAF/SPK Type 2 binary reader
//! - Analytical `VSOP87D + ELP2000-82B + Keplerian` fallback for out-of-range dates
//! - Official IAU 2000B 77-term nutation, IAU 2006 P03 precession, Espenak & Meeus `Delta-T`, and IAU 2006 GMST/GAST/LST

pub mod fallback;
mod fallback_data;
pub mod nutation;
pub mod reduction;
pub mod spk;
pub mod svneph02;
pub mod time;

use core::fmt;
use serde::{Deserialize, Serialize};

pub use nutation::iau2000b_nutation;
pub use spk::SpkType2Kernel;
pub use svneph02::Svneph02Kernel;
pub use time::{
    calendar_to_jd, delta_t_seconds, gast_deg, gmst_deg, jd_ut_to_jd_tt, lst_deg, normalize_deg,
    parse_utc_iso_to_jd_ut, wrap_deg_signed,
};

/// Canonical 19 Western astrological bodies defined in `specs/west/west-api-contract.v1.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyId {
    Sun,
    Moon,
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
    Pluto,
    Chiron,
    Ceres,
    Pallas,
    Juno,
    Vesta,
    MeanNorthNode,
    TrueNorthNode,
    MeanLilith,
    TrueLilith,
}

impl BodyId {
    /// Canonical body ordering (Sun..Pluto, Chiron..Vesta, Mean/True Nodes & Lilith).
    pub const ALL: [BodyId; 19] = [
        BodyId::Sun,
        BodyId::Moon,
        BodyId::Mercury,
        BodyId::Venus,
        BodyId::Mars,
        BodyId::Jupiter,
        BodyId::Saturn,
        BodyId::Uranus,
        BodyId::Neptune,
        BodyId::Pluto,
        BodyId::Chiron,
        BodyId::Ceres,
        BodyId::Pallas,
        BodyId::Juno,
        BodyId::Vesta,
        BodyId::MeanNorthNode,
        BodyId::TrueNorthNode,
        BodyId::MeanLilith,
        BodyId::TrueLilith,
    ];

    /// Primary bodies when `includeAsteroids == false` (Sun..Pluto + Mean/True Nodes + Mean/True Lilith).
    pub const CORE_ONLY: [BodyId; 14] = [
        BodyId::Sun,
        BodyId::Moon,
        BodyId::Mercury,
        BodyId::Venus,
        BodyId::Mars,
        BodyId::Jupiter,
        BodyId::Saturn,
        BodyId::Uranus,
        BodyId::Neptune,
        BodyId::Pluto,
        BodyId::MeanNorthNode,
        BodyId::TrueNorthNode,
        BodyId::MeanLilith,
        BodyId::TrueLilith,
    ];

    /// Canonical snake_case identifier matching `west-api-contract.v1.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            BodyId::Sun => "sun",
            BodyId::Moon => "moon",
            BodyId::Mercury => "mercury",
            BodyId::Venus => "venus",
            BodyId::Mars => "mars",
            BodyId::Jupiter => "jupiter",
            BodyId::Saturn => "saturn",
            BodyId::Uranus => "uranus",
            BodyId::Neptune => "neptune",
            BodyId::Pluto => "pluto",
            BodyId::Chiron => "chiron",
            BodyId::Ceres => "ceres",
            BodyId::Pallas => "pallas",
            BodyId::Juno => "juno",
            BodyId::Vesta => "vesta",
            BodyId::MeanNorthNode => "mean_north_node",
            BodyId::TrueNorthNode => "true_north_node",
            BodyId::MeanLilith => "mean_lilith",
            BodyId::TrueLilith => "true_lilith",
        }
    }
}

/// Active calculation engine backing a planetary state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EphemerisSource {
    #[serde(rename = "SVNEPH02_JPL_DE440S")]
    Svneph02JplDe440s,
    #[serde(rename = "JPL_SPK_DIRECT")]
    JplSpkDirect,
    #[serde(rename = "VSOP87D_ELP2000_FALLBACK")]
    Vsop87dElp2000Fallback,
}

/// Apparent geocentric True-Ecliptic & True-Equatorial state of a celestial body.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyState {
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub distance_au: f64,
    pub speed_lon_deg_per_day: f64,
    pub declination_deg: f64,
    pub right_ascension_deg: f64,
    pub is_retrograde: bool,
    pub is_stationary: bool,
    pub is_out_of_bounds: bool,
    pub source: EphemerisSource,
}

/// Time scales, Earth orientation, nutation, obliquity, and sidereal time at an observation instant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EarthOrientation {
    pub jd_ut: f64,
    pub jd_tt: f64,
    pub delta_t_seconds: f64,
    pub dpsi_arcsec: f64,
    pub deps_arcsec: f64,
    pub obliquity_mean_deg: f64,
    pub obliquity_true_deg: f64,
    pub gmst_deg: f64,
    pub gast_deg: f64,
    pub lst_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EphemerisError {
    InvalidHeader(String),
    CorruptChecksum,
    OutOfRange(f64),
    InvalidSpk(String),
    UnsupportedBody(String),
    InvalidDateTime(String),
}

impl fmt::Display for EphemerisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EphemerisError::InvalidHeader(m) => write!(f, "invalid ephemeris header: {m}"),
            EphemerisError::CorruptChecksum => write!(f, "SVNEPH02 SHA-256 trailer mismatch"),
            EphemerisError::OutOfRange(jd) => write!(f, "Julian Date {jd} outside kernel coverage"),
            EphemerisError::InvalidSpk(m) => write!(f, "invalid DAF/SPK binary: {m}"),
            EphemerisError::UnsupportedBody(m) => write!(f, "unsupported body: {m}"),
            EphemerisError::InvalidDateTime(m) => write!(f, "invalid ISO datetime: {m}"),
        }
    }
}

impl std::error::Error for EphemerisError {}

/// Unified pure-synchronous ephemeris engine cascading cleanly through:
/// `SVNEPH02` (`1900..2100`) -> loaded `DAF/SPK Type 2` -> `VSOP87D + ELP2000-82B` fallback.
pub struct EphemerisEngine<'a> {
    svneph02: Option<Svneph02Kernel<'a>>,
    spk: Option<SpkType2Kernel<'a>>,
}

impl EphemerisEngine<'static> {
    /// Construct an owned `'static` engine backed by an in-memory `SVNEPH02` byte vector.
    pub fn from_svneph02_owned(bytes: Vec<u8>) -> Result<Self, EphemerisError> {
        Ok(Self {
            svneph02: Some(Svneph02Kernel::from_owned(bytes)?),
            spk: None,
        })
    }
}

impl<'a> EphemerisEngine<'a> {
    /// Construct an engine backed primarily by an in-memory `SVNEPH02` slice.
    pub fn from_svneph02_bytes(bytes: &'a [u8]) -> Result<Self, EphemerisError> {
        Ok(Self {
            svneph02: Some(Svneph02Kernel::from_bytes(bytes)?),
            spk: None,
        })
    }

    /// Construct an engine backed primarily by an in-memory NASA NAIF DAF/SPK Type 2 slice.
    pub fn from_spk_bytes(bytes: &'a [u8]) -> Result<Self, EphemerisError> {
        Ok(Self {
            svneph02: None,
            spk: Some(SpkType2Kernel::from_bytes(bytes)?),
        })
    }

    /// Construct an engine backed by both `SVNEPH02` and a supplementary `DAF/SPK Type 2` buffer.
    pub fn from_svneph02_and_spk(
        svneph02_bytes: &'a [u8],
        spk_bytes: &'a [u8],
    ) -> Result<Self, EphemerisError> {
        Ok(Self {
            svneph02: Some(Svneph02Kernel::from_bytes(svneph02_bytes)?),
            spk: Some(SpkType2Kernel::from_bytes(spk_bytes)?),
        })
    }

    /// Construct a fallback-only analytical engine (zero binary payload required).
    pub fn fallback_only() -> Self {
        Self {
            svneph02: None,
            spk: None,
        }
    }

    /// Compute Earth orientation, `Delta-T`, IAU 2000B nutation, true obliquity, and GMST/GAST/LST.
    pub fn compute_earth_orientation(jd_ut: f64, east_longitude_deg: f64) -> EarthOrientation {
        let (jd_tt, dt_sec) = jd_ut_to_jd_tt(jd_ut);
        let rot = nutation::frame_rotation_at(jd_tt);
        let gmst = gmst_deg(jd_ut, jd_tt);
        let gast = gast_deg(gmst, rot.dpsi_rad, rot.eps_mean_rad);
        let lst = lst_deg(gast, east_longitude_deg);
        let rad2as = 180.0 * 3600.0 / core::f64::consts::PI;
        EarthOrientation {
            jd_ut,
            jd_tt,
            delta_t_seconds: dt_sec,
            dpsi_arcsec: rot.dpsi_rad * rad2as,
            deps_arcsec: rot.deps_rad * rad2as,
            obliquity_mean_deg: rot.eps_mean_rad.to_degrees(),
            obliquity_true_deg: rot.eps_true_rad.to_degrees(),
            gmst_deg: gmst,
            gast_deg: gast,
            lst_deg: lst,
        }
    }

    /// Compute Earth orientation directly from an ISO-8601 timestamp string.
    pub fn compute_earth_orientation_iso(
        utc_iso: &str,
        east_longitude_deg: f64,
    ) -> Result<EarthOrientation, EphemerisError> {
        let jd_ut = parse_utc_iso_to_jd_ut(utc_iso)?;
        Ok(Self::compute_earth_orientation(jd_ut, east_longitude_deg))
    }

    /// Compute apparent state of `body` at `jd_tt`, cascading across `SVNEPH02 -> SPK -> Fallback`.
    pub fn compute_body(&self, body: BodyId, jd_tt: f64) -> BodyState {
        if let Some(ref sv) = self.svneph02 {
            // Leave a tiny safety margin for central-difference speed steps inside [jd_start, jd_end]
            if jd_tt >= sv.jd_start + 0.02 && jd_tt <= sv.jd_end - 0.02 {
                if let Some(state) = reduction::reduce_body_with_provider(
                    sv,
                    body,
                    jd_tt,
                    EphemerisSource::Svneph02JplDe440s,
                ) {
                    return state;
                }
            }
        }
        if let Some(ref spk) = self.spk {
            if let Some(state) = reduction::reduce_body_with_provider(
                spk,
                body,
                jd_tt,
                EphemerisSource::JplSpkDirect,
            ) {
                return state;
            }
        }
        fallback::compute_fallback_body(body, jd_tt)
    }

    /// Compute all 19 (or 14 core) bodies cleanly at `jd_tt`.
    pub fn compute_all_bodies(&self, jd_tt: f64, include_asteroids: bool) -> Vec<(BodyId, BodyState)> {
        let list: &[BodyId] = if include_asteroids {
            &BodyId::ALL
        } else {
            &BodyId::CORE_ONLY
        };
        list.iter().map(|&b| (b, self.compute_body(b, jd_tt))).collect()
    }
}
