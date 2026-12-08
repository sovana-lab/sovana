//! Tropical & Sidereal Zodiac conversions (`Lahiri`, `Fagan-Bradley`, `Raman`, `Krishnamurti`, `True Citra`).

use crate::types::{AyanamsaId, ZodiacType};
use sovana_ephemeris::nutation::{frame_rotation_at, mat_vec, rot_x};
use sovana_ephemeris::time::{normalize_deg, DAYS_PER_CENTURY, JD_J2000};

/// Ayanamsa values at J2000.0 (degrees).
const LAHIRI_J2000_DEG: f64 = 23.857_092_333;
const FAGAN_BRADLEY_J2000_DEG: f64 = 24.736_555_556;
const RAMAN_J2000_DEG: f64 = 22.410_722_222;
const KRISHNAMURTI_J2000_DEG: f64 = 23.854_444_444;

/// Hipparcos / ICRS J2000.0 coordinates of Alpha Virginis (Spica / Citra) + proper motion.
const SPICA_RA_J2000_DEG: f64 = 201.298_247_36;
const SPICA_DEC_J2000_DEG: f64 = -11.161_319_49;
const SPICA_PM_RA_COSDEC_MAS_YR: f64 = -42.35;
const SPICA_PM_DEC_MAS_YR: f64 = -30.67;

/// Accumulated general precession in ecliptic longitude from J2000.0 to `jd_tt` (degrees).
#[inline]
fn precession_lon_deg(jd_tt: f64) -> f64 {
    let t = (jd_tt - JD_J2000) / DAYS_PER_CENTURY;
    (5_028.796_195 * t + 1.105_434_8 * t * t) / 3600.0
}

/// True Citra ayanamsa placing True Ecliptic longitude of Spica at exact 180.0 deg (0 deg Libra).
pub fn true_citra_ayanamsa_deg(jd_tt: f64) -> f64 {
    let years = (jd_tt - JD_J2000) / 365.25;
    let dec0_cos = SPICA_DEC_J2000_DEG.to_radians().cos();
    let ra_deg = SPICA_RA_J2000_DEG + (SPICA_PM_RA_COSDEC_MAS_YR * 1e-3 / 3600.0) * years / dec0_cos;
    let dec_deg = SPICA_DEC_J2000_DEG + (SPICA_PM_DEC_MAS_YR * 1e-3 / 3600.0) * years;

    let (sdec, cdec) = dec_deg.to_radians().sin_cos();
    let (sra, cra) = ra_deg.to_radians().sin_cos();
    let icrf = [cdec * cra, cdec * sra, sdec];

    let rot = frame_rotation_at(jd_tt);
    let tod = mat_vec(&rot.npb, icrf);
    let ecl = mat_vec(&rot_x(rot.eps_true_rad), tod);
    let spica_lon_deg = normalize_deg(ecl[1].atan2(ecl[0]).to_degrees());
    normalize_deg(spica_lon_deg - 180.0)
}

/// Compute ayanamsa offset (degrees to subtract from Tropical longitude) for `zodiac` + `ayanamsa`.
pub fn compute_ayanamsa_deg(zodiac: ZodiacType, ayanamsa: AyanamsaId, jd_tt: f64) -> f64 {
    if zodiac == ZodiacType::Tropical {
        return 0.0;
    }
    let effective = match ayanamsa {
        AyanamsaId::None => AyanamsaId::Lahiri,
        other => other,
    };
    let prec = precession_lon_deg(jd_tt);
    match effective {
        AyanamsaId::None | AyanamsaId::Lahiri => LAHIRI_J2000_DEG + prec,
        AyanamsaId::FaganBradley => FAGAN_BRADLEY_J2000_DEG + prec,
        AyanamsaId::Raman => RAMAN_J2000_DEG + prec,
        AyanamsaId::Krishnamurti => KRISHNAMURTI_J2000_DEG + prec,
        AyanamsaId::TrueCitra => true_citra_ayanamsa_deg(jd_tt),
    }
}

/// Transform a Tropical ecliptic longitude into the active zodiac (`[0.0, 360.0)`).
#[inline]
pub fn apply_zodiac_longitude(tropical_lon_deg: f64, ayanamsa_deg: f64) -> f64 {
    normalize_deg(tropical_lon_deg - ayanamsa_deg)
}
