import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256Canonical } from 'sovana-geo-time';
import { describe, expect, it } from 'vitest';
import {
  JD_J2000,
  JYOTISH_AYANAMSA_NAME,
  JYOTISH_CONTRACT_VERSION,
  LAHIRI_J2000_DEG,
  NAKSHATRA_NAMES,
  NAKSHATRA_SPAN_DEG,
  PADA_SPAN_DEG,
  VIMSHOTTARI_CYCLE,
  VIMSHOTTARI_TOTAL_YEARS,
  compileJyotishFromTropical,
  computeD10DasamsaIndex,
  computeD1RashiIndex,
  computeD9NavamsaContinuousIndex,
  computeD9NavamsaIndex,
  computeNakshatra,
  computeVimshottariDasha,
  lahiriAyanamsaDeg,
  normalizeDeg,
  resolveVimshottariAtYear,
  wholeSignHouse,
  type JyotishTropicalInput,
} from '../src/jyotish.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const GOLDEN_PATH = path.resolve(__dirname, '../../../tests/golden/jyotish_golden_vectors.json');

interface GoldenPointExpectation {
  siderealLonDeg: number;
  d1RashiIndex: number;
  d1RashiName: string;
  d1House: number;
  nakshatraIndex: number;
  nakshatraName: string;
  pada: number;
  nakshatraLord: string;
  d9RashiIndex: number;
  d9RashiName: string;
  d9House: number;
  d10RashiIndex: number;
  d10RashiName: string;
  d10House: number;
}

interface GoldenVector {
  id: string;
  description: string;
  input: JyotishTropicalInput;
  expected: {
    ayanamsaDeg: number;
    lagna: GoldenPointExpectation;
    sun: GoldenPointExpectation;
    moon: GoldenPointExpectation;
    rahuSiderealLonDeg: number;
    ketuSiderealLonDeg: number;
    birthNakshatraName: string;
    birthNakshatraLord: string;
    birthBalanceYears: number;
    mahadashaLords: string[];
    activeAtBirthMahadasha: string;
    activeAtBirthAntardasha: string;
    sha256: string;
  };
}

interface GoldenFile {
  schemaVersion: string;
  contractVersion: string;
  ayanamsaName: string;
  vectors: GoldenVector[];
}

describe('sovana-kernel Jyotish — Deterministic Vedic Astrology Engine (Issue #14)', () => {
  it('computes Lahiri (Chitrapaksha) Ayanamsa matching sovana-west at J2000.0 and forward precession', () => {
    expect(lahiriAyanamsaDeg(JD_J2000)).toBeCloseTo(LAHIRI_J2000_DEG, 12);
    const rateArcsecPerYear =
      (lahiriAyanamsaDeg(JD_J2000 + 365.25) - lahiriAyanamsaDeg(JD_J2000)) * 3600.0;
    expect(rateArcsecPerYear).toBeGreaterThan(50.28);
    expect(rateArcsecPerYear).toBeLessThan(50.3);
    // Monotonically increases with time from 1900 to 2100
    expect(lahiriAyanamsaDeg(JD_J2000 - 36525.0)).toBeLessThan(lahiriAyanamsaDeg(JD_J2000));
    expect(lahiriAyanamsaDeg(JD_J2000 + 36525.0)).toBeGreaterThan(lahiriAyanamsaDeg(JD_J2000));
  });

  it('maps all 27 Nakshatras, 4 Padas, Vimshottari lords, and exact 40-degree boundaries', () => {
    expect(NAKSHATRA_NAMES).toHaveLength(27);
    for (let i = 0; i < 27; i++) {
      for (let p = 1; p <= 4; p++) {
        const lon = i * NAKSHATRA_SPAN_DEG + (p - 0.5) * PADA_SPAN_DEG;
        const nak = computeNakshatra(lon);
        expect(nak.nakshatraIndex).toBe(i);
        expect(nak.nakshatraName).toBe(NAKSHATRA_NAMES[i]);
        expect(nak.pada).toBe(p);
        expect(nak.lord).toBe(VIMSHOTTARI_CYCLE[i % 9]![0]);
        expect(nak.elapsedFraction + nak.remainingFraction).toBeCloseTo(1.0, 15);
      }
    }

    // Exact 40-degree multiples (no IEEE-754 floor underflow)
    for (let mult = 0; mult < 9; mult++) {
      const nak = computeNakshatra(mult * 40.0);
      expect(nak.nakshatraIndex).toBe(mult * 3);
      expect(nak.pada).toBe(1);
      expect(nak.elapsedFraction).toBe(0);
      expect(nak.remainingFraction).toBe(1);
    }

    // Upper wrap near 360° stays in Revati Pada 4
    const revati = computeNakshatra(359.999_999);
    expect(revati.nakshatraIndex).toBe(26);
    expect(revati.nakshatraName).toBe('Revati');
    expect(revati.pada).toBe(4);
    expect(revati.lord).toBe('Mercury');
  });

  it('computes D1 Rashi + Whole-Sign houses and proves D9 element triplicity equals continuous formula', () => {
    expect(computeD1RashiIndex(0.0)).toBe(0);
    expect(computeD1RashiIndex(359.999)).toBe(11);
    expect(wholeSignHouse(0, 0)).toBe(1);
    expect(wholeSignHouse(11, 0)).toBe(12);
    expect(wholeSignHouse(0, 1)).toBe(12);
    expect(wholeSignHouse(4, 1)).toBe(4);

    // D9 element triplicity starts: Fire->Mesha(0), Earth->Makara(9), Air->Tula(6), Water->Karka(3)
    expect(computeD9NavamsaIndex(0.0)).toBe(0);
    expect(computeD9NavamsaIndex(120.0)).toBe(0);
    expect(computeD9NavamsaIndex(240.0)).toBe(0);
    expect(computeD9NavamsaIndex(30.0)).toBe(9);
    expect(computeD9NavamsaIndex(150.0)).toBe(9);
    expect(computeD9NavamsaIndex(270.0)).toBe(9);
    expect(computeD9NavamsaIndex(60.0)).toBe(6);
    expect(computeD9NavamsaIndex(180.0)).toBe(6);
    expect(computeD9NavamsaIndex(300.0)).toBe(6);
    expect(computeD9NavamsaIndex(90.0)).toBe(3);
    expect(computeD9NavamsaIndex(210.0)).toBe(3);
    expect(computeD9NavamsaIndex(330.0)).toBe(3);

    // Equivalence across all 108 pada midpoints and 3,600 dense longitudes
    for (let p = 0; p < 108; p++) {
      const lon = (p + 0.5) * PADA_SPAN_DEG;
      expect(computeD9NavamsaIndex(lon)).toBe(computeD9NavamsaContinuousIndex(lon));
      expect(computeD9NavamsaIndex(lon)).toBe(p % 12);
    }
    for (let step = 0; step < 3600; step++) {
      const lon = step * 0.1 + 0.01;
      expect(computeD9NavamsaIndex(lon)).toBe(computeD9NavamsaContinuousIndex(lon));
    }
  });

  it('enforces D10 Dasamsa Parashara odd/even rules across all 12 signs x 10 parts', () => {
    for (let rashi = 0; rashi < 12; rashi++) {
      for (let part = 0; part < 10; part++) {
        const lon = rashi * 30.0 + part * 3.0 + 1.5;
        const expected = rashi % 2 === 0 ? (rashi + part) % 12 : (rashi + 8 + part) % 12;
        expect(computeD10DasamsaIndex(lon)).toBe(expected);
      }
    }
    // Spot checks: Odd Mesha part 0 -> Mesha(0), Even Vrishabha part 0 -> 9th sign Makara(9), Even Meena part 4 -> Meena(11)
    expect(computeD10DasamsaIndex(0.0)).toBe(0);
    expect(computeD10DasamsaIndex(30.0)).toBe(9);
    expect(computeD10DasamsaIndex(342.5)).toBe(11);
  });

  it('computes 120-year Vimshottari Dasha with exact birth balance, Mahadasha sum = 120, and Antardasha exact sums', () => {
    // Verify canonical lord durations sum to 120
    const cycleSum = VIMSHOTTARI_CYCLE.reduce((acc, [, years]) => acc + years, 0);
    expect(cycleSum).toBe(VIMSHOTTARI_TOTAL_YEARS);

    // Moon at 20.0° (exact midpoint of Bharani = Venus 20y -> balance 10.0y)
    const dasha = computeVimshottariDasha(20.0, 2000.0);
    expect(dasha.birthNakshatraName).toBe('Bharani');
    expect(dasha.birthNakshatraLord).toBe('Venus');
    expect(dasha.remainingFraction).toBeCloseTo(0.5, 12);
    expect(dasha.birthBalanceYears).toBeCloseTo(10.0, 12);
    expect(dasha.mahadashas).toHaveLength(9);
    expect(dasha.mahadashas[0]!.startYearFloat).toBeCloseTo(1990.0, 12);
    expect(dasha.mahadashas[0]!.endYearFloat).toBeCloseTo(2010.0, 12);

    const mahaSum = dasha.mahadashas.reduce((acc, m) => acc + m.durationYears, 0);
    expect(mahaSum).toBeCloseTo(120.0, 12);

    for (let i = 0; i < 9; i++) {
      const m = dasha.mahadashas[i]!;
      expect(m.antardashas).toHaveLength(9);
      expect(m.antardashas[0]!.lord).toBe(m.lord);
      const antarSum = m.antardashas.reduce((acc, a) => acc + a.durationYears, 0);
      expect(antarSum).toBeCloseTo(m.durationYears, 11);
      expect(m.antardashas[8]!.endYearFloat).toBeCloseTo(m.endYearFloat, 11);
      if (i > 0) {
        expect(m.startYearFloat).toBe(dasha.mahadashas[i - 1]!.endYearFloat);
      }
      for (let j = 1; j < 9; j++) {
        expect(m.antardashas[j]!.startYearFloat).toBe(m.antardashas[j - 1]!.endYearFloat);
      }
      // Verify exact proportional formula: (mahaYears * antarLordYears) / 120
      const startIdx = VIMSHOTTARI_CYCLE.findIndex(([l]) => l === m.lord);
      for (let j = 0; j < 9; j++) {
        const [expectedLord, antarLordYears] = VIMSHOTTARI_CYCLE[(startIdx + j) % 9]!;
        expect(m.antardashas[j]!.lord).toBe(expectedLord);
        expect(m.antardashas[j]!.durationYears).toBeCloseTo(
          (m.durationYears * antarLordYears) / 120.0,
          12,
        );
      }
    }

    // Active at birth and 120-year cycle wrap
    expect(dasha.activeAtBirth.mahadashaLord).toBe('Venus');
    expect(dasha.activeAtBirth.antardashaStartYearFloat).toBeLessThanOrEqual(2000.0);
    expect(dasha.activeAtBirth.antardashaEndYearFloat).toBeGreaterThanOrEqual(2000.0);

    const wrapped = resolveVimshottariAtYear(dasha, 2120.0);
    expect(wrapped.mahadashaLord).toBe('Venus');
    expect(wrapped.antardashaLord).toBe(dasha.activeAtBirth.antardashaLord);

    // Exact 0° Ashwini -> full 7.0y Ketu balance, Ketu/Ketu active at birth
    const zeroDasha = computeVimshottariDasha(0.0, 2000.0);
    expect(zeroDasha.birthNakshatraName).toBe('Ashwini');
    expect(zeroDasha.birthBalanceYears).toBeCloseTo(7.0, 12);
    expect(zeroDasha.activeAtBirth.mahadashaLord).toBe('Ketu');
    expect(zeroDasha.activeAtBirth.antardashaLord).toBe('Ketu');
  });

  it('rejects non-finite inputs', () => {
    expect(() =>
      compileJyotishFromTropical({
        julianDay: Number.NaN,
        tropicalLagnaDeg: 0,
        tropicalGrahas: {
          sun: 0,
          moon: 0,
          mars: 0,
          mercury: 0,
          jupiter: 0,
          venus: 0,
          saturn: 0,
          rahu: 0,
        },
      }),
    ).toThrow(/finite/);
  });

  it('achieves 100% bit-exact SHA-256 lockstep with Rust across all >= 10 golden vectors', () => {
    const golden = JSON.parse(fs.readFileSync(GOLDEN_PATH, 'utf8')) as GoldenFile;
    expect(golden.contractVersion).toBe(JYOTISH_CONTRACT_VERSION);
    expect(golden.ayanamsaName).toBe(JYOTISH_AYANAMSA_NAME);
    expect(golden.vectors.length).toBeGreaterThanOrEqual(10);

    for (const v of golden.vectors) {
      const chart = compileJyotishFromTropical(v.input);
      expect(chart.contractVersion).toBe(JYOTISH_CONTRACT_VERSION);
      expect(chart.ayanamsaName).toBe(JYOTISH_AYANAMSA_NAME);
      expect(chart.grahas).toHaveLength(9);
      expect(chart.grahas.map((g) => g.id)).toEqual([
        'sun',
        'moon',
        'mars',
        'mercury',
        'jupiter',
        'venus',
        'saturn',
        'rahu',
        'ketu',
      ]);

      // Exact Rust <-> TypeScript SHA-256 lockstep
      expect(chart.sha256, `SHA-256 mismatch on ${v.id}`).toBe(v.expected.sha256);

      // Independently verify RFC 8785 JCS SHA-256 over unsigned payload
      const { sha256, ...unsigned } = chart;
      expect(sha256Canonical(unsigned)).toBe(sha256);

      // Verify key astronomical, divisional & dasha invariants
      expect(chart.ayanamsaDeg).toBe(v.expected.ayanamsaDeg);
      expect(chart.lagna.d1RashiIndex).toBe(v.expected.lagna.d1RashiIndex);
      expect(chart.lagna.d1RashiName).toBe(v.expected.lagna.d1RashiName);
      expect(chart.lagna.d1House).toBe(1);
      expect(chart.lagna.d9RashiIndex).toBe(v.expected.lagna.d9RashiIndex);
      expect(chart.lagna.d9House).toBe(1);
      expect(chart.lagna.d10RashiIndex).toBe(v.expected.lagna.d10RashiIndex);
      expect(chart.lagna.d10House).toBe(1);

      const sun = chart.grahas[0]!;
      const moon = chart.grahas[1]!;
      const rahu = chart.grahas[7]!;
      const ketu = chart.grahas[8]!;

      expect(sun.d1RashiName).toBe(v.expected.sun.d1RashiName);
      expect(sun.d9RashiName).toBe(v.expected.sun.d9RashiName);
      expect(sun.d10RashiName).toBe(v.expected.sun.d10RashiName);
      expect(moon.nakshatraName).toBe(v.expected.moon.nakshatraName);
      expect(moon.pada).toBe(v.expected.moon.pada);
      expect(moon.nakshatraLord).toBe(v.expected.moon.nakshatraLord);

      expect(rahu.siderealLonDeg).toBe(v.expected.rahuSiderealLonDeg);
      expect(ketu.siderealLonDeg).toBe(v.expected.ketuSiderealLonDeg);
      expect(Math.abs(normalizeDeg(ketu.siderealLonDeg - rahu.siderealLonDeg) - 180.0)).toBeLessThan(
        1e-9,
      );

      expect(chart.vimshottari.birthNakshatraName).toBe(v.expected.birthNakshatraName);
      expect(chart.vimshottari.birthNakshatraLord).toBe(v.expected.birthNakshatraLord);
      expect(chart.vimshottari.birthBalanceYears).toBe(v.expected.birthBalanceYears);
      expect(chart.vimshottari.mahadashas.map((m) => m.lord)).toEqual(v.expected.mahadashaLords);
      expect(chart.vimshottari.activeAtBirth.mahadashaLord).toBe(v.expected.activeAtBirthMahadasha);
      expect(chart.vimshottari.activeAtBirth.antardashaLord).toBe(
        v.expected.activeAtBirthAntardasha,
      );
    }
  });
});
