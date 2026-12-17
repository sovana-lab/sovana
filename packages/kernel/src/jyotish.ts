/**
 * Pure deterministic Jyotish / Vedic Astrology engine (`AGPL-3.0-only`).
 *
 * 100% bit-exact lockstep with `rust/crates/sovana-west/src/jyotish.rs` (RFC 8785 JCS SHA-256).
 *
 * Implements:
 * - Lahiri (Chitrapaksha) Ayanamsa matching `sovana-west::zodiac` (`23.857092333°` @ J2000.0 + IAU 2006 P03 precession)
 * - 9 Navagrahas (`Surya`, `Chandra`, `Mangala`, `Budha`, `Guru`, `Shukra`, `Shani`, `Rahu`, `Ketu = Rahu + 180°`) + `Lagna`
 * - 27 Nakshatras (`13°20'`) & 4 Padas (`3°20'`) with Vimshottari Nakshatra Lords
 * - Divisional Charts (Vargas): D1 (Rashi + Whole-Sign houses), D9 (Navamsa — element triplicity & continuous formula), D10 (Dasamsa — Parashara odd/even rule)
 * - 120-Year Vimshottari Dasha with exact balance-at-birth, all 9 Mahadashas, and all 81 proportional Antardashas (Bhuktis)
 * - Canonical RFC 8785 JCS SHA-256 verification digest
 */

import { sha256Canonical } from 'sovana-geo-time';

export const JYOTISH_CONTRACT_VERSION = 'jyotish-v1' as const;
export const JYOTISH_AYANAMSA_NAME = 'lahiri_chitrapaksha' as const;
export const JD_J2000 = 2_451_545.0;
export const DAYS_PER_CENTURY = 36_525.0;
export const LAHIRI_J2000_DEG = 23.857_092_333;
export const VIMSHOTTARI_YEAR_BASIS_DAYS = 365.2425;
export const VIMSHOTTARI_TOTAL_YEARS = 120.0;
export const NAKSHATRA_SPAN_DEG = 360.0 / 27.0;
export const PADA_SPAN_DEG = 360.0 / 108.0;

export const RASHI_NAMES = [
  'Mesha',
  'Vrishabha',
  'Mithuna',
  'Karka',
  'Simha',
  'Kanya',
  'Tula',
  'Vrishchika',
  'Dhanu',
  'Makara',
  'Kumbha',
  'Meena',
] as const;

export const RASHI_NAMES_EN = [
  'Aries',
  'Taurus',
  'Gemini',
  'Cancer',
  'Leo',
  'Virgo',
  'Libra',
  'Scorpio',
  'Sagittarius',
  'Capricorn',
  'Aquarius',
  'Pisces',
] as const;

export const NAKSHATRA_NAMES = [
  'Ashwini',
  'Bharani',
  'Krittika',
  'Rohini',
  'Mrigashira',
  'Ardra',
  'Punarvasu',
  'Pushya',
  'Ashlesha',
  'Magha',
  'Purva Phalguni',
  'Uttara Phalguni',
  'Hasta',
  'Chitra',
  'Swati',
  'Vishakha',
  'Anuradha',
  'Jyeshtha',
  'Mula',
  'Purva Ashadha',
  'Uttara Ashadha',
  'Shravana',
  'Dhanishta',
  'Shatabhisha',
  'Purva Bhadrapada',
  'Uttara Bhadrapada',
  'Revati',
] as const;

export type VimshottariLord =
  | 'Ketu'
  | 'Venus'
  | 'Sun'
  | 'Moon'
  | 'Mars'
  | 'Rahu'
  | 'Jupiter'
  | 'Saturn'
  | 'Mercury';

export type JyotishPointId =
  | 'lagna'
  | 'sun'
  | 'moon'
  | 'mars'
  | 'mercury'
  | 'jupiter'
  | 'venus'
  | 'saturn'
  | 'rahu'
  | 'ketu';

/** Canonical 9-lord Vimshottari Dasha cycle (sum = 120.0 years). */
export const VIMSHOTTARI_CYCLE: ReadonlyArray<readonly [VimshottariLord, number]> = [
  ['Ketu', 7.0],
  ['Venus', 20.0],
  ['Sun', 6.0],
  ['Moon', 10.0],
  ['Mars', 7.0],
  ['Rahu', 18.0],
  ['Jupiter', 16.0],
  ['Saturn', 19.0],
  ['Mercury', 17.0],
] as const;

export interface TropicalGrahaLongitudes {
  sun: number;
  moon: number;
  mars: number;
  mercury: number;
  jupiter: number;
  venus: number;
  saturn: number;
  rahu: number;
}

export interface GrahaRetrogradeFlags {
  sun?: boolean;
  moon?: boolean;
  mars?: boolean;
  mercury?: boolean;
  jupiter?: boolean;
  venus?: boolean;
  saturn?: boolean;
  rahu?: boolean;
  ketu?: boolean;
}

export interface JyotishTropicalInput {
  julianDay: number;
  tropicalLagnaDeg: number;
  tropicalGrahas: TropicalGrahaLongitudes;
  retrograde?: GrahaRetrogradeFlags;
}

export interface NakshatraPlacement {
  nakshatraIndex: number;
  nakshatraName: string;
  pada: number;
  lord: VimshottariLord;
  elapsedFraction: number;
  remainingFraction: number;
}

export interface JyotishPointPlacement {
  id: JyotishPointId;
  sanskritName: string;
  tropicalLonDeg: number;
  siderealLonDeg: number;
  degreeInSign: number;
  isRetrograde: boolean;
  d1RashiIndex: number;
  d1RashiName: string;
  d1SignEn: string;
  d1House: number;
  nakshatraIndex: number;
  nakshatraName: string;
  pada: number;
  nakshatraLord: VimshottariLord;
  d9RashiIndex: number;
  d9RashiName: string;
  d9SignEn: string;
  d9House: number;
  d10RashiIndex: number;
  d10RashiName: string;
  d10SignEn: string;
  d10House: number;
}

export interface VimshottariAntardashaPeriod {
  lord: VimshottariLord;
  startYearFloat: number;
  endYearFloat: number;
  durationYears: number;
}

export interface VimshottariMahadashaPeriod {
  lord: VimshottariLord;
  startYearFloat: number;
  endYearFloat: number;
  durationYears: number;
  antardashas: VimshottariAntardashaPeriod[];
}

export interface VimshottariActivePeriod {
  targetYearFloat: number;
  mahadashaLord: VimshottariLord;
  antardashaLord: VimshottariLord;
  mahadashaStartYearFloat: number;
  mahadashaEndYearFloat: number;
  antardashaStartYearFloat: number;
  antardashaEndYearFloat: number;
}

export interface VimshottariDashaReport {
  birthYearFloat: number;
  birthNakshatraIndex: number;
  birthNakshatraName: string;
  birthNakshatraLord: VimshottariLord;
  remainingFraction: number;
  birthBalanceYears: number;
  totalCycleYears: number;
  mahadashas: VimshottariMahadashaPeriod[];
  activeAtBirth: VimshottariActivePeriod;
}

export interface JyotishDeterministicChart {
  contractVersion: typeof JYOTISH_CONTRACT_VERSION;
  ayanamsaName: typeof JYOTISH_AYANAMSA_NAME;
  julianDay: number;
  ayanamsaDeg: number;
  lagna: JyotishPointPlacement;
  grahas: JyotishPointPlacement[];
  vimshottari: VimshottariDashaReport;
  sha256: string;
}

/** Normalize an angle in degrees into `[0.0, 360.0)` with IEEE-754 parity to Rust. */
export function normalizeDeg(deg: number): number {
  const r = deg % 360.0;
  const pos = r < 0.0 ? r + 360.0 : r;
  return pos >= 360.0 || pos === 0.0 ? 0.0 : pos;
}

/**
 * Exact deterministic Lahiri (Chitrapaksha) Ayanamsa for any Julian Day `jd`,
 * matching `sovana-west::zodiac::compute_ayanamsa_deg(Sidereal, Lahiri, jd)`.
 */
export function lahiriAyanamsaDeg(jd: number): number {
  const t = (jd - JD_J2000) / DAYS_PER_CENTURY;
  return LAHIRI_J2000_DEG + (5_028.796_195 * t + (1.105_434_8 * t) * t) / 3600.0;
}

/** Convert Tropical ecliptic longitude to Sidereal longitude in `[0.0, 360.0)`. */
export function tropicalToSidereal(tropicalLonDeg: number, ayanamsaDeg: number): number {
  return normalizeDeg(tropicalLonDeg - ayanamsaDeg);
}

/** Convert Julian Day to deterministic decimal year anchored at J2000.0 (`365.2425` days/year). */
export function jdToDecimalYear(jd: number): number {
  return 2000.0 + (jd - JD_J2000) / VIMSHOTTARI_YEAR_BASIS_DAYS;
}

/** Compute Whole-Sign house (`1..12`) from a Rashi index and the Lagna Rashi index. */
export function wholeSignHouse(rashiIndex: number, lagnaRashiIndex: number): number {
  return ((rashiIndex + 12 - (lagnaRashiIndex % 12)) % 12) + 1;
}

/** Compute D1 Rashi index (`0..11`, Mesha..Meena) from Sidereal longitude. */
export function computeD1RashiIndex(siderealLonDeg: number): number {
  const norm = normalizeDeg(siderealLonDeg);
  return Math.min(Math.floor(norm / 30.0), 11);
}

/**
 * Compute D9 Navamsa rashi index (`0..11`) via classical Parashara element triplicity:
 * Fire (0,4,8) -> Aries (0); Earth (1,5,9) -> Capricorn (9);
 * Air (2,6,10) -> Libra (6); Water (3,7,11) -> Cancer (3).
 */
export function computeD9NavamsaIndex(siderealLonDeg: number): number {
  const norm = normalizeDeg(siderealLonDeg);
  const rashi = computeD1RashiIndex(norm);
  const degInSign = Math.max(0.0, norm - rashi * 30.0);
  const part = Math.min(Math.floor((degInSign * 9.0) / 30.0), 8);
  const rem = rashi % 4;
  const startSign = rem === 0 ? 0 : rem === 1 ? 9 : rem === 2 ? 6 : 3;
  return (startSign + part) % 12;
}

/** Equivalent continuous D9 Navamsa formula: `floor(siderealLon / (30/9)) % 12`. */
export function computeD9NavamsaContinuousIndex(siderealLonDeg: number): number {
  const norm = normalizeDeg(siderealLonDeg);
  const totalNavamsa = Math.min(Math.floor((norm * 108.0) / 360.0), 107);
  return totalNavamsa % 12;
}

/**
 * Compute D10 Dasamsa rashi index (`0..11`) via Parashara odd/even sign rule (`3°` per part):
 * Odd signs (`0,2,4,6,8,10` -> Mesha, Mithuna...) start from same sign `(sign + part) % 12`;
 * Even signs (`1,3,5,7,9,11` -> Vrishabha, Karka...) start from 9th sign `(sign + 8 + part) % 12`.
 */
export function computeD10DasamsaIndex(siderealLonDeg: number): number {
  const norm = normalizeDeg(siderealLonDeg);
  const rashi = computeD1RashiIndex(norm);
  const degInSign = Math.max(0.0, norm - rashi * 30.0);
  const part = Math.min(Math.floor(degInSign / 3.0), 9);
  return rashi % 2 === 0 ? (rashi + part) % 12 : (rashi + 8 + part) % 12;
}

/**
 * Map a Sidereal longitude to its Nakshatra (`0..26`), Pada (`1..4`), Vimshottari lord,
 * and exact elapsed/remaining fractional arc inside the Nakshatra.
 */
export function computeNakshatra(siderealLonDeg: number): NakshatraPlacement {
  const norm = normalizeDeg(siderealLonDeg);
  const nakCoord = (norm * 27.0) / 360.0;
  const nakIdx = Math.min(Math.floor(nakCoord), 26);
  const elapsedFraction = Math.min(Math.max(nakCoord - nakIdx, 0.0), 1.0);
  const remainingFraction = 1.0 - elapsedFraction;
  const totalPada = Math.min(Math.floor((norm * 108.0) / 360.0), 107);
  const pada = (totalPada % 4) + 1;
  const lord = VIMSHOTTARI_CYCLE[nakIdx % 9]![0];

  return {
    nakshatraIndex: nakIdx,
    nakshatraName: NAKSHATRA_NAMES[nakIdx]!,
    pada,
    lord,
    elapsedFraction,
    remainingFraction,
  };
}

function resolveActivePeriodFromMahadashas(
  mahadashas: readonly VimshottariMahadashaPeriod[],
  targetYearFloat: number,
): VimshottariActivePeriod {
  const cycleStart = mahadashas[0]!.startYearFloat;
  const delta = targetYearFloat - cycleStart;
  const cycleIndex = Math.floor(delta / VIMSHOTTARI_TOTAL_YEARS);
  const cycleOrigin = cycleStart + cycleIndex * VIMSHOTTARI_TOTAL_YEARS;
  const offsetInCycle = Math.min(
    Math.max(targetYearFloat - cycleOrigin, 0.0),
    VIMSHOTTARI_TOTAL_YEARS,
  );

  let mahaElapsed = 0.0;
  let chosenMaha = mahadashas[8]!;
  for (let idx = 0; idx < 9; idx++) {
    const m = mahadashas[idx]!;
    if (idx === 8 || offsetInCycle < mahaElapsed + m.durationYears) {
      chosenMaha = m;
      break;
    }
    mahaElapsed += m.durationYears;
  }

  const mahaStart = cycleOrigin + mahaElapsed;
  const mahaEnd = mahaStart + chosenMaha.durationYears;
  const offsetInMaha = Math.max(targetYearFloat - mahaStart, 0.0);

  let antarElapsed = 0.0;
  let chosenAntar = chosenMaha.antardashas[8]!;
  for (let aIdx = 0; aIdx < 9; aIdx++) {
    const a = chosenMaha.antardashas[aIdx]!;
    if (aIdx === 8 || offsetInMaha < antarElapsed + a.durationYears) {
      chosenAntar = a;
      break;
    }
    antarElapsed += a.durationYears;
  }

  const antarStart = mahaStart + antarElapsed;
  const antarEnd = antarStart + chosenAntar.durationYears;

  return {
    targetYearFloat,
    mahadashaLord: chosenMaha.lord,
    antardashaLord: chosenAntar.lord,
    mahadashaStartYearFloat: mahaStart,
    mahadashaEndYearFloat: mahaEnd,
    antardashaStartYearFloat: antarStart,
    antardashaEndYearFloat: antarEnd,
  };
}

/**
 * Compute full 120-year Vimshottari Dasha timeline (9 Mahadashas x 9 proportional Antardashas)
 * with exact balance-at-birth from Moon's Sidereal longitude.
 */
export function computeVimshottariDasha(
  moonSiderealLonDeg: number,
  birthYearFloat: number,
): VimshottariDashaReport {
  const nak = computeNakshatra(moonSiderealLonDeg);
  const startCycleIdx = nak.nakshatraIndex % 9;
  const firstPeriodYears = VIMSHOTTARI_CYCLE[startCycleIdx]![1];
  const birthBalanceYears = firstPeriodYears * nak.remainingFraction;
  const elapsedYearsAtBirth = firstPeriodYears * nak.elapsedFraction;

  const cycleStartYear = birthYearFloat - elapsedYearsAtBirth;
  const mahadashas: VimshottariMahadashaPeriod[] = [];
  let mahaCursor = cycleStartYear;

  for (let offset = 0; offset < 9; offset++) {
    const mahaCycleIdx = (startCycleIdx + offset) % 9;
    const [mahaLord, mahaYears] = VIMSHOTTARI_CYCLE[mahaCycleIdx]!;
    const mahaEnd = mahaCursor + mahaYears;

    const antardashas: VimshottariAntardashaPeriod[] = [];
    let antarCursor = mahaCursor;
    for (let aOffset = 0; aOffset < 9; aOffset++) {
      const [antarLord, antarLordYears] = VIMSHOTTARI_CYCLE[(mahaCycleIdx + aOffset) % 9]!;
      const antarYears = (mahaYears * antarLordYears) / VIMSHOTTARI_TOTAL_YEARS;
      const antarEnd = antarCursor + antarYears;
      antardashas.push({
        lord: antarLord,
        startYearFloat: antarCursor,
        endYearFloat: antarEnd,
        durationYears: antarYears,
      });
      antarCursor = antarEnd;
    }

    mahadashas.push({
      lord: mahaLord,
      startYearFloat: mahaCursor,
      endYearFloat: mahaEnd,
      durationYears: mahaYears,
      antardashas,
    });
    mahaCursor = mahaEnd;
  }

  const activeAtBirth = resolveActivePeriodFromMahadashas(mahadashas, birthYearFloat);

  return {
    birthYearFloat,
    birthNakshatraIndex: nak.nakshatraIndex,
    birthNakshatraName: nak.nakshatraName,
    birthNakshatraLord: nak.lord,
    remainingFraction: nak.remainingFraction,
    birthBalanceYears,
    totalCycleYears: VIMSHOTTARI_TOTAL_YEARS,
    mahadashas,
    activeAtBirth,
  };
}

/** Resolve the active Mahadasha & Antardasha for any `targetYearFloat` modulo the 120-year cycle. */
export function resolveVimshottariAtYear(
  dasha: VimshottariDashaReport,
  targetYearFloat: number,
): VimshottariActivePeriod {
  return resolveActivePeriodFromMahadashas(dasha.mahadashas, targetYearFloat);
}

function buildPointPlacement(
  id: JyotishPointId,
  sanskritName: string,
  tropicalLonDeg: number,
  siderealLonDeg: number,
  isRetrograde: boolean,
  lagnaD1Idx: number,
  lagnaD9Idx: number,
  lagnaD10Idx: number,
): JyotishPointPlacement {
  const trop = normalizeDeg(tropicalLonDeg);
  const sid = normalizeDeg(siderealLonDeg);
  const d1Idx = computeD1RashiIndex(sid);
  const degreeInSign = Math.max(0.0, sid - d1Idx * 30.0);
  const nak = computeNakshatra(sid);
  const d9Idx = computeD9NavamsaIndex(sid);
  const d10Idx = computeD10DasamsaIndex(sid);

  return {
    id,
    sanskritName,
    tropicalLonDeg: trop,
    siderealLonDeg: sid,
    degreeInSign,
    isRetrograde,
    d1RashiIndex: d1Idx,
    d1RashiName: RASHI_NAMES[d1Idx]!,
    d1SignEn: RASHI_NAMES_EN[d1Idx]!,
    d1House: wholeSignHouse(d1Idx, lagnaD1Idx),
    nakshatraIndex: nak.nakshatraIndex,
    nakshatraName: nak.nakshatraName,
    pada: nak.pada,
    nakshatraLord: nak.lord,
    d9RashiIndex: d9Idx,
    d9RashiName: RASHI_NAMES[d9Idx]!,
    d9SignEn: RASHI_NAMES_EN[d9Idx]!,
    d9House: wholeSignHouse(d9Idx, lagnaD9Idx),
    d10RashiIndex: d10Idx,
    d10RashiName: RASHI_NAMES[d10Idx]!,
    d10SignEn: RASHI_NAMES_EN[d10Idx]!,
    d10House: wholeSignHouse(d10Idx, lagnaD10Idx),
  };
}

function assertFinite(name: string, value: number): void {
  if (!Number.isFinite(value)) {
    throw new Error(`${name} must be finite`);
  }
}

/**
 * Compile a deterministic Jyotish chart directly from Julian Day and Tropical longitudes.
 * Produces bit-identical JSON and RFC 8785 JCS SHA-256 to Rust `compile_jyotish_from_tropical`.
 */
export function compileJyotishFromTropical(input: JyotishTropicalInput): JyotishDeterministicChart {
  assertFinite('julianDay', input.julianDay);
  assertFinite('tropicalLagnaDeg', input.tropicalLagnaDeg);
  assertFinite('tropicalGrahas.sun', input.tropicalGrahas.sun);
  assertFinite('tropicalGrahas.moon', input.tropicalGrahas.moon);
  assertFinite('tropicalGrahas.mars', input.tropicalGrahas.mars);
  assertFinite('tropicalGrahas.mercury', input.tropicalGrahas.mercury);
  assertFinite('tropicalGrahas.jupiter', input.tropicalGrahas.jupiter);
  assertFinite('tropicalGrahas.venus', input.tropicalGrahas.venus);
  assertFinite('tropicalGrahas.saturn', input.tropicalGrahas.saturn);
  assertFinite('tropicalGrahas.rahu', input.tropicalGrahas.rahu);

  const retro = {
    sun: input.retrograde?.sun ?? false,
    moon: input.retrograde?.moon ?? false,
    mars: input.retrograde?.mars ?? false,
    mercury: input.retrograde?.mercury ?? false,
    jupiter: input.retrograde?.jupiter ?? false,
    venus: input.retrograde?.venus ?? false,
    saturn: input.retrograde?.saturn ?? false,
    rahu: input.retrograde?.rahu ?? true,
    ketu: input.retrograde?.ketu ?? true,
  };

  const ayanamsaDeg = lahiriAyanamsaDeg(input.julianDay);

  const lagnaSid = tropicalToSidereal(input.tropicalLagnaDeg, ayanamsaDeg);
  const lagnaD1Idx = computeD1RashiIndex(lagnaSid);
  const lagnaD9Idx = computeD9NavamsaIndex(lagnaSid);
  const lagnaD10Idx = computeD10DasamsaIndex(lagnaSid);

  const lagna = buildPointPlacement(
    'lagna',
    'Lagna',
    input.tropicalLagnaDeg,
    lagnaSid,
    false,
    lagnaD1Idx,
    lagnaD9Idx,
    lagnaD10Idx,
  );

  const g = input.tropicalGrahas;
  const sunSid = tropicalToSidereal(g.sun, ayanamsaDeg);
  const moonSid = tropicalToSidereal(g.moon, ayanamsaDeg);
  const marsSid = tropicalToSidereal(g.mars, ayanamsaDeg);
  const mercurySid = tropicalToSidereal(g.mercury, ayanamsaDeg);
  const jupiterSid = tropicalToSidereal(g.jupiter, ayanamsaDeg);
  const venusSid = tropicalToSidereal(g.venus, ayanamsaDeg);
  const saturnSid = tropicalToSidereal(g.saturn, ayanamsaDeg);
  const rahuSid = tropicalToSidereal(g.rahu, ayanamsaDeg);
  const ketuTrop = normalizeDeg(g.rahu + 180.0);
  const ketuSid = normalizeDeg(rahuSid + 180.0);

  const grahas: JyotishPointPlacement[] = [
    buildPointPlacement('sun', 'Surya', g.sun, sunSid, retro.sun, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('moon', 'Chandra', g.moon, moonSid, retro.moon, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('mars', 'Mangala', g.mars, marsSid, retro.mars, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('mercury', 'Budha', g.mercury, mercurySid, retro.mercury, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('jupiter', 'Guru', g.jupiter, jupiterSid, retro.jupiter, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('venus', 'Shukra', g.venus, venusSid, retro.venus, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('saturn', 'Shani', g.saturn, saturnSid, retro.saturn, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('rahu', 'Rahu', g.rahu, rahuSid, retro.rahu, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
    buildPointPlacement('ketu', 'Ketu', ketuTrop, ketuSid, retro.ketu, lagnaD1Idx, lagnaD9Idx, lagnaD10Idx),
  ];

  const birthYearFloat = jdToDecimalYear(input.julianDay);
  const vimshottari = computeVimshottariDasha(moonSid, birthYearFloat);

  const unsignedPayload = {
    contractVersion: JYOTISH_CONTRACT_VERSION,
    ayanamsaName: JYOTISH_AYANAMSA_NAME,
    julianDay: input.julianDay,
    ayanamsaDeg,
    lagna,
    grahas,
    vimshottari,
  };

  const sha256 = sha256Canonical(unsignedPayload);
  return {
    ...unsignedPayload,
    sha256,
  };
}
