//! Hellenistic astrology engine: Sect (Day/Night), Traditional Essential Dignities,
//! Mutual Reception, Peregrine, Hayz, Solar Proximity (Cazimi/Combust/Under Beams),
//! 4 Hellenistic Lots (Fortune, Spirit, Eros, Necessity), and Annual Profections.

use crate::houses::assign_house;
use crate::types::{
    AnnualProfection, BodyPlacement, DignityTag, HellenisticLot, HouseSystemId, LotId, Sect,
    ZodiacSign,
};
use sovana_ephemeris::time::{normalize_deg, wrap_deg_signed};
use sovana_ephemeris::BodyId;

/// Determine chart Sect (`Day` when Sun lies above the Ascendant–Descendant horizon).
#[inline]
pub fn compute_sect(sun_lon_deg: f64, asc_deg: f64) -> Sect {
    if normalize_deg(asc_deg - sun_lon_deg) < 180.0 {
        Sect::Day
    } else {
        Sect::Night
    }
}

/// Traditional domicile ruler of each Zodiac sign.
#[inline]
pub fn traditional_domicile_ruler(sign: ZodiacSign) -> BodyId {
    match sign {
        ZodiacSign::Aries | ZodiacSign::Scorpio => BodyId::Mars,
        ZodiacSign::Taurus | ZodiacSign::Libra => BodyId::Venus,
        ZodiacSign::Gemini | ZodiacSign::Virgo => BodyId::Mercury,
        ZodiacSign::Cancer => BodyId::Moon,
        ZodiacSign::Leo => BodyId::Sun,
        ZodiacSign::Sagittarius | ZodiacSign::Pisces => BodyId::Jupiter,
        ZodiacSign::Capricorn | ZodiacSign::Aquarius => BodyId::Saturn,
    }
}

/// Sign of traditional exaltation (if any) for a planet.
#[inline]
fn traditional_exaltation_sign(body: BodyId) -> Option<ZodiacSign> {
    match body {
        BodyId::Sun => Some(ZodiacSign::Aries),
        BodyId::Moon => Some(ZodiacSign::Taurus),
        BodyId::Mercury => Some(ZodiacSign::Virgo),
        BodyId::Venus => Some(ZodiacSign::Pisces),
        BodyId::Mars => Some(ZodiacSign::Capricorn),
        BodyId::Jupiter => Some(ZodiacSign::Cancer),
        BodyId::Saturn => Some(ZodiacSign::Libra),
        _ => None,
    }
}

/// Traditional ruler exalted in `sign`, if any.
#[inline]
fn exaltation_lord_of_sign(sign: ZodiacSign) -> Option<BodyId> {
    match sign {
        ZodiacSign::Aries => Some(BodyId::Sun),
        ZodiacSign::Taurus => Some(BodyId::Moon),
        ZodiacSign::Cancer => Some(BodyId::Jupiter),
        ZodiacSign::Virgo => Some(BodyId::Mercury),
        ZodiacSign::Libra => Some(BodyId::Saturn),
        ZodiacSign::Capricorn => Some(BodyId::Mars),
        ZodiacSign::Pisces => Some(BodyId::Venus),
        _ => None,
    }
}

#[inline]
fn is_in_domicile(body: BodyId, sign: ZodiacSign) -> bool {
    traditional_domicile_ruler(sign) == body
}

#[inline]
fn is_in_detriment(body: BodyId, sign: ZodiacSign) -> bool {
    let opp = ZodiacSign::from_index(sign.index() + 6);
    traditional_domicile_ruler(opp) == body
}

#[inline]
fn is_in_exaltation(body: BodyId, sign: ZodiacSign) -> bool {
    traditional_exaltation_sign(body) == Some(sign)
}

#[inline]
fn is_in_fall(body: BodyId, sign: ZodiacSign) -> bool {
    let opp = ZodiacSign::from_index(sign.index() + 6);
    traditional_exaltation_sign(body) == Some(opp)
}

/// Dorothean Triplicity lords `(day_ruler, night_ruler, participating_ruler)` for `sign`.
#[inline]
fn dorothean_triplicity(sign: ZodiacSign) -> (BodyId, BodyId, BodyId) {
    match sign.index() % 4 {
        0 => (BodyId::Sun, BodyId::Jupiter, BodyId::Saturn),    // Fire
        1 => (BodyId::Venus, BodyId::Moon, BodyId::Mars),       // Earth
        2 => (BodyId::Saturn, BodyId::Mercury, BodyId::Jupiter), // Air
        _ => (BodyId::Venus, BodyId::Mars, BodyId::Moon),       // Water
    }
}

#[inline]
fn has_triplicity_dignity(body: BodyId, sign: ZodiacSign, sect: Sect) -> bool {
    let (day_r, night_r, part_r) = dorothean_triplicity(sign);
    match sect {
        Sect::Day => body == day_r || body == part_r,
        Sect::Night => body == night_r || body == part_r,
    }
}

const CHALDEAN_ASC_ORDER: [BodyId; 7] = [
    BodyId::Moon,
    BodyId::Mercury,
    BodyId::Venus,
    BodyId::Sun,
    BodyId::Mars,
    BodyId::Jupiter,
    BodyId::Saturn,
];

/// Classical Chaldean decan (10-deg face) ruler starting with Mars at 0° Aries.
#[inline]
fn decan_ruler(sign: ZodiacSign, deg_in_sign: f64) -> BodyId {
    let dec = ((deg_in_sign / 10.0).floor() as usize).min(2);
    let global_decan = sign.index() * 3 + dec;
    // Descending Chaldean order starting with Mars (index 4 in CHALDEAN_ASC_ORDER, descending step -1 -> +6 mod 7)
    let idx = (4 + 7 * 12 - (global_decan % 7)) % 7;
    CHALDEAN_ASC_ORDER[idx]
}

const EGYPTIAN_TERMS: [[(BodyId, f64); 5]; 12] = [
    [(BodyId::Jupiter, 6.0), (BodyId::Venus, 12.0), (BodyId::Mercury, 20.0), (BodyId::Mars, 25.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Venus, 8.0), (BodyId::Mercury, 14.0), (BodyId::Jupiter, 22.0), (BodyId::Saturn, 27.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 6.0), (BodyId::Jupiter, 12.0), (BodyId::Venus, 17.0), (BodyId::Mars, 24.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Mars, 7.0), (BodyId::Venus, 13.0), (BodyId::Mercury, 19.0), (BodyId::Jupiter, 26.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Jupiter, 6.0), (BodyId::Venus, 11.0), (BodyId::Saturn, 18.0), (BodyId::Mercury, 24.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 7.0), (BodyId::Venus, 17.0), (BodyId::Jupiter, 21.0), (BodyId::Mars, 28.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Saturn, 6.0), (BodyId::Mercury, 14.0), (BodyId::Jupiter, 21.0), (BodyId::Venus, 28.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mars, 7.0), (BodyId::Venus, 11.0), (BodyId::Mercury, 19.0), (BodyId::Jupiter, 24.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Jupiter, 12.0), (BodyId::Venus, 17.0), (BodyId::Mercury, 21.0), (BodyId::Saturn, 26.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 7.0), (BodyId::Jupiter, 14.0), (BodyId::Venus, 22.0), (BodyId::Saturn, 26.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 7.0), (BodyId::Venus, 13.0), (BodyId::Jupiter, 20.0), (BodyId::Mars, 25.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Venus, 12.0), (BodyId::Jupiter, 16.0), (BodyId::Mercury, 19.0), (BodyId::Mars, 28.0), (BodyId::Saturn, 30.0)],
];

const PTOLEMAIC_TERMS: [[(BodyId, f64); 5]; 12] = [
    [(BodyId::Jupiter, 6.0), (BodyId::Venus, 14.0), (BodyId::Mercury, 21.0), (BodyId::Mars, 26.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Venus, 8.0), (BodyId::Mercury, 15.0), (BodyId::Jupiter, 22.0), (BodyId::Saturn, 26.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 7.0), (BodyId::Jupiter, 14.0), (BodyId::Venus, 21.0), (BodyId::Saturn, 25.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mars, 6.0), (BodyId::Jupiter, 13.0), (BodyId::Mercury, 20.0), (BodyId::Venus, 27.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Saturn, 6.0), (BodyId::Mercury, 13.0), (BodyId::Venus, 19.0), (BodyId::Jupiter, 25.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mercury, 7.0), (BodyId::Venus, 13.0), (BodyId::Jupiter, 18.0), (BodyId::Saturn, 24.0), (BodyId::Mars, 30.0)],
    [(BodyId::Saturn, 6.0), (BodyId::Venus, 11.0), (BodyId::Jupiter, 19.0), (BodyId::Mercury, 24.0), (BodyId::Mars, 30.0)],
    [(BodyId::Mars, 6.0), (BodyId::Jupiter, 14.0), (BodyId::Venus, 21.0), (BodyId::Mercury, 27.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Jupiter, 8.0), (BodyId::Venus, 14.0), (BodyId::Mercury, 19.0), (BodyId::Saturn, 25.0), (BodyId::Mars, 30.0)],
    [(BodyId::Venus, 6.0), (BodyId::Mercury, 12.0), (BodyId::Jupiter, 19.0), (BodyId::Mars, 25.0), (BodyId::Saturn, 30.0)],
    [(BodyId::Saturn, 6.0), (BodyId::Mercury, 12.0), (BodyId::Venus, 20.0), (BodyId::Jupiter, 25.0), (BodyId::Mars, 30.0)],
    [(BodyId::Venus, 8.0), (BodyId::Jupiter, 14.0), (BodyId::Mercury, 20.0), (BodyId::Mars, 26.0), (BodyId::Saturn, 30.0)],
];

#[inline]
fn lookup_term(table: &[[(BodyId, f64); 5]; 12], sign: ZodiacSign, deg_in_sign: f64) -> BodyId {
    for &(ruler, upper) in &table[sign.index()] {
        if deg_in_sign < upper {
            return ruler;
        }
    }
    table[sign.index()][4].0
}

#[inline]
fn is_classical_planet(id: BodyId) -> bool {
    matches!(
        id,
        BodyId::Sun
            | BodyId::Moon
            | BodyId::Mercury
            | BodyId::Venus
            | BodyId::Mars
            | BodyId::Jupiter
            | BodyId::Saturn
    )
}

#[inline]
fn is_non_solar_point(id: BodyId) -> bool {
    matches!(
        id,
        BodyId::Moon
            | BodyId::Mercury
            | BodyId::Venus
            | BodyId::Mars
            | BodyId::Jupiter
            | BodyId::Saturn
            | BodyId::Uranus
            | BodyId::Neptune
            | BodyId::Pluto
            | BodyId::Chiron
            | BodyId::Ceres
            | BodyId::Pallas
            | BodyId::Juno
            | BodyId::Vesta
    )
}

/// Evaluate Sect-based Essential Dignities, Mutual Reception, Peregrine, Hayz, and Solar Proximity.
pub fn evaluate_dignities(bodies: &mut [BodyPlacement], sect: Sect, asc_deg: f64) {
    let sun_lon = bodies
        .iter()
        .find(|b| b.id == BodyId::Sun)
        .map(|b| b.longitude_deg);

    // 1. Essential Dignities & Debilities + Solar Proximity + Hayz
    for b in bodies.iter_mut() {
        b.dignities.tags.clear();
        b.dignities.essential_score = 0;

        if is_classical_planet(b.id) {
            if is_in_domicile(b.id, b.sign) {
                b.dignities.tags.push(DignityTag::Domicile);
                b.dignities.essential_score += 5;
            }
            if is_in_exaltation(b.id, b.sign) {
                b.dignities.tags.push(DignityTag::Exaltation);
                b.dignities.essential_score += 4;
            }
            if has_triplicity_dignity(b.id, b.sign, sect) {
                b.dignities.tags.push(DignityTag::Triplicity);
                b.dignities.essential_score += 3;
            }
            let eg_term = lookup_term(&EGYPTIAN_TERMS, b.sign, b.degree_in_sign) == b.id;
            let pt_term = lookup_term(&PTOLEMAIC_TERMS, b.sign, b.degree_in_sign) == b.id;
            if eg_term {
                b.dignities.tags.push(DignityTag::EgyptianTerm);
            }
            if pt_term {
                b.dignities.tags.push(DignityTag::PtolemaicTerm);
            }
            if eg_term || pt_term {
                b.dignities.essential_score += 2;
            }
            if decan_ruler(b.sign, b.degree_in_sign) == b.id {
                b.dignities.tags.push(DignityTag::Decan);
                b.dignities.essential_score += 1;
            }
            if is_in_detriment(b.id, b.sign) {
                b.dignities.tags.push(DignityTag::Detriment);
                b.dignities.essential_score -= 5;
            }
            if is_in_fall(b.id, b.sign) {
                b.dignities.tags.push(DignityTag::Fall);
                b.dignities.essential_score -= 4;
            }

            // Hayz: Sect planet in sect hemisphere and matching sign gender
            let above_horizon = normalize_deg(asc_deg - b.longitude_deg) < 180.0;
            let is_diurnal_planet = match b.id {
                BodyId::Sun | BodyId::Jupiter | BodyId::Saturn => Some(true),
                BodyId::Moon | BodyId::Venus | BodyId::Mars => Some(false),
                BodyId::Mercury => sun_lon.map(|sl| normalize_deg(sl - b.longitude_deg) < 180.0),
                _ => None,
            };
            if let Some(diurnal) = is_diurnal_planet {
                let in_hayz = match sect {
                    Sect::Day => diurnal && above_horizon && b.sign.is_masculine(),
                    Sect::Night => !diurnal && !above_horizon && !b.sign.is_masculine(),
                };
                if in_hayz {
                    b.dignities.tags.push(DignityTag::Hayz);
                }
            }
        }

        if is_non_solar_point(b.id) {
            if let Some(sl) = sun_lon {
                let dist = wrap_deg_signed(b.longitude_deg - sl).abs();
                if dist <= 17.0 / 60.0 {
                    b.dignities.tags.push(DignityTag::Cazimi);
                } else if dist <= 8.5 {
                    b.dignities.tags.push(DignityTag::Combust);
                } else if dist <= 15.0 {
                    b.dignities.tags.push(DignityTag::UnderBeams);
                }
            }
        }
    }

    // 2. Mutual Reception across domicile & exaltation among classical planets
    let n = bodies.len();
    let mut mr = vec![false; n];
    for i in 0..n {
        let bi = &bodies[i];
        if !is_classical_planet(bi.id) {
            continue;
        }
        let dom_i = traditional_domicile_ruler(bi.sign);
        let ex_i = exaltation_lord_of_sign(bi.sign);
        for j in (i + 1)..n {
            let bj = &bodies[j];
            if !is_classical_planet(bj.id) || bi.id == bj.id {
                continue;
            }
            let i_in_j = dom_i == bj.id || ex_i == Some(bj.id);
            let dom_j = traditional_domicile_ruler(bj.sign);
            let ex_j = exaltation_lord_of_sign(bj.sign);
            let j_in_i = dom_j == bi.id || ex_j == Some(bi.id);
            if i_in_j && j_in_i {
                mr[i] = true;
                mr[j] = true;
            }
        }
    }
    for (i, b) in bodies.iter_mut().enumerate() {
        if mr[i] {
            b.dignities.tags.push(DignityTag::MutualReception);
        }
        if is_classical_planet(b.id) {
            let has_pos = b.dignities.tags.iter().any(|t| {
                matches!(
                    t,
                    DignityTag::Domicile
                        | DignityTag::Exaltation
                        | DignityTag::Triplicity
                        | DignityTag::EgyptianTerm
                        | DignityTag::PtolemaicTerm
                        | DignityTag::Decan
                        | DignityTag::MutualReception
                )
            });
            if !has_pos {
                b.dignities.tags.push(DignityTag::Peregrine);
                b.dignities.essential_score -= 5;
            }
        }
    }
}

/// Compute the 4 classical Hellenistic Lots (`Fortune`, `Spirit`, `Eros`, `Necessity`).
#[allow(clippy::too_many_arguments)]
pub fn compute_lots(
    sect: Sect,
    asc_deg: f64,
    sun_lon: f64,
    moon_lon: f64,
    mercury_lon: f64,
    venus_lon: f64,
    cusps_deg: &[f64; 12],
    effective_system: HouseSystemId,
) -> Vec<HellenisticLot> {
    let fortune_lon = match sect {
        Sect::Day => normalize_deg(asc_deg + moon_lon - sun_lon),
        Sect::Night => normalize_deg(asc_deg + sun_lon - moon_lon),
    };
    let spirit_lon = match sect {
        Sect::Day => normalize_deg(asc_deg + sun_lon - moon_lon),
        Sect::Night => normalize_deg(asc_deg + moon_lon - sun_lon),
    };
    let eros_lon = match sect {
        Sect::Day => normalize_deg(asc_deg + venus_lon - spirit_lon),
        Sect::Night => normalize_deg(asc_deg + spirit_lon - venus_lon),
    };
    let necessity_lon = match sect {
        Sect::Day => normalize_deg(asc_deg + fortune_lon - mercury_lon),
        Sect::Night => normalize_deg(asc_deg + mercury_lon - fortune_lon),
    };

    let make_lot = |id: LotId, name: &str, lon: f64| -> HellenisticLot {
        let (sign, deg_in_sign) = ZodiacSign::from_longitude(lon);
        let house = assign_house(lon, cusps_deg, effective_system);
        HellenisticLot {
            id,
            name: name.to_string(),
            longitude_deg: lon,
            sign,
            degree_in_sign: deg_in_sign,
            house,
        }
    };

    vec![
        make_lot(LotId::Fortune, "Lot of Fortune", fortune_lon),
        make_lot(LotId::Spirit, "Lot of Spirit", spirit_lon),
        make_lot(LotId::Eros, "Lot of Eros", eros_lon),
        make_lot(LotId::Necessity, "Lot of Necessity", necessity_lon),
    ]
}

/// Compute Whole-Sign Annual Profection for integer age `age >= 0`.
pub fn compute_annual_profection(asc_deg: f64, age: u32) -> AnnualProfection {
    let (asc_sign, _) = ZodiacSign::from_longitude(asc_deg);
    let offset = (age % 12) as usize;
    let profected_house = (offset + 1) as u8;
    let profected_sign = ZodiacSign::from_index(asc_sign.index() + offset);
    let lord_of_the_year = traditional_domicile_ruler(profected_sign).as_str().to_string();

    AnnualProfection {
        age,
        profected_house,
        profected_sign,
        lord_of_the_year,
    }
}
