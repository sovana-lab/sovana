// SPDX-License-Identifier: AGPL-3.0-only
// Strict runtime contract validation of all 4 Western MCP tools against specs/west/west-api-contract.v1.json.

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { sha256Canonical } from 'sovana-geo-time';
import { callSovanaTool } from '../src/tools.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const CONTRACT_PATH = resolve(__dirname, '../../../specs/west/west-api-contract.v1.json');

interface SchemaNode {
  required?: string[];
  enum?: string[];
  properties?: Record<string, SchemaNode>;
  items?: SchemaNode;
}

const CONTRACT = JSON.parse(readFileSync(CONTRACT_PATH, 'utf-8')) as {
  $defs: Record<string, SchemaNode>;
};

const VALID_BODY_IDS = new Set(CONTRACT.$defs.BodyId!.enum!);
const VALID_SIGNS = new Set(CONTRACT.$defs.ZodiacSign!.enum!);
const VALID_HOUSES = new Set(CONTRACT.$defs.HouseSystemId!.enum!);
const VALID_SOURCES = new Set(CONTRACT.$defs.NatalResponse!.properties!.ephemerisSource!.enum!);
const VALID_ASPECTS = new Set(CONTRACT.$defs.AspectType!.enum!);
const VALID_DIGNITIES = new Set(
  CONTRACT.$defs.BodyPlacement!.properties!.dignities!.properties!.tags!.items!.enum as string[],
);

function assertSha256Integrity(payload: Record<string, unknown>): void {
  const { sha256, ...rest } = payload;
  expect(sha256).toMatch(/^[0-9a-f]{64}$/);
  expect(sha256Canonical(rest)).toBe(sha256);
}

function assertNatalConforms(natal: Record<string, unknown>): void {
  for (const reqKey of CONTRACT.$defs.NatalResponse!.required!) {
    expect(natal).toHaveProperty(reqKey);
  }
  expect(natal.contractVersion).toBe('west-v1');
  expect(VALID_SOURCES.has(String(natal.ephemerisSource))).toBe(true);
  expect(['day', 'night']).toContain(natal.sect);

  const houses = natal.houses as Record<string, unknown>;
  for (const reqKey of ['requestedSystem', 'effectiveSystem', 'houseFallbackApplied', 'cuspsDeg']) {
    expect(houses).toHaveProperty(reqKey);
  }
  expect(VALID_HOUSES.has(String(houses.effectiveSystem))).toBe(true);
  const cusps = houses.cuspsDeg as number[];
  expect(cusps).toHaveLength(12);
  for (const c of cusps) {
    expect(c).toBeGreaterThanOrEqual(0);
    expect(c).toBeLessThan(360);
  }

  const bodies = natal.bodies as Array<Record<string, unknown>>;
  expect(bodies.length).toBeGreaterThanOrEqual(14);
  for (const body of bodies) {
    for (const reqKey of CONTRACT.$defs.BodyPlacement!.required!) {
      expect(body).toHaveProperty(reqKey);
    }
    expect(VALID_BODY_IDS.has(String(body.id))).toBe(true);
    expect(VALID_SIGNS.has(String(body.sign))).toBe(true);
    expect(Number(body.longitudeDeg)).toBeGreaterThanOrEqual(0);
    expect(Number(body.longitudeDeg)).toBeLessThan(360);
    expect(Number(body.degreeInSign)).toBeGreaterThanOrEqual(0);
    expect(Number(body.degreeInSign)).toBeLessThan(30);
    expect(Number(body.house)).toBeGreaterThanOrEqual(1);
    expect(Number(body.house)).toBeLessThanOrEqual(12);
    const dignities = body.dignities as { essentialScore: number; tags: string[] };
    expect(typeof dignities.essentialScore).toBe('number');
    for (const tag of dignities.tags) {
      expect(VALID_DIGNITIES.has(tag)).toBe(true);
    }
  }

  for (const asp of natal.aspects as Array<Record<string, unknown>>) {
    for (const reqKey of CONTRACT.$defs.AspectEntry!.required!) {
      expect(asp).toHaveProperty(reqKey);
    }
    expect(VALID_ASPECTS.has(String(asp.aspect))).toBe(true);
  }

  assertSha256Integrity(natal);
}

describe('packages/mcp Western tools conformance to specs/west/west-api-contract.v1.json', () => {
  const birthA = {
    name: 'Hanoi Sample',
    utcIso: '1995-08-18T05:30:00Z',
    latitudeDeg: 21.0285,
    longitudeDeg: 105.8542,
    elevationMeters: 10,
  };
  const birthB = {
    name: 'Paris Sample',
    utcIso: '1997-03-21T14:15:00Z',
    latitudeDeg: 48.8566,
    longitudeDeg: 2.3522,
  };

  it('validates cast_western_natal (tropical, sidereal lahiri, polar fallback) against contract', () => {
    const natal = callSovanaTool('cast_western_natal', {
      birth: birthA,
      options: {
        zodiac: 'tropical',
        houseSystem: 'placidus',
        includeMinorAspects: true,
        profectionTargetAge: 30,
      },
    }) as Record<string, unknown>;
    assertNatalConforms(natal);
    expect(natal.ephemerisSource).toBe('SVNEPH02_JPL_DE440S');

    const sidereal = callSovanaTool('cast_western_natal', {
      birth: birthA,
      options: {
        zodiac: 'sidereal',
        ayanamsa: 'lahiri',
        houseSystem: 'whole_sign',
      },
    }) as Record<string, unknown>;
    assertNatalConforms(sidereal);
    expect(sidereal.zodiac).toBe('sidereal');
    expect(Number(sidereal.ayanamsaDeg)).toBeGreaterThan(23);

    const polar = callSovanaTool('cast_western_natal', {
      birth: { ...birthA, latitudeDeg: 72.0 },
      options: { houseSystem: 'placidus', polarFallback: 'porphyry' },
    }) as Record<string, unknown>;
    assertNatalConforms(polar);
    const polarHouses = polar.houses as Record<string, unknown>;
    expect(polarHouses.houseFallbackApplied).toBe(true);
    expect(polarHouses.effectiveSystem).toBe('porphyry');
  });

  it('validates compute_transits, compute_synastry, and compute_profections against contract', () => {
    const transits = callSovanaTool('compute_transits', {
      natal: birthA,
      transitUtcIso: '2026-06-21T12:00:00Z',
    }) as Record<string, unknown>;
    for (const reqKey of CONTRACT.$defs.TransitsResponse!.required!) {
      expect(transits).toHaveProperty(reqKey);
    }
    expect(transits.contractVersion).toBe('west-v1');
    assertSha256Integrity(transits);

    const synastry = callSovanaTool('compute_synastry', {
      personA: birthA,
      personB: birthB,
    }) as Record<string, unknown>;
    for (const reqKey of CONTRACT.$defs.SynastryResponse!.required!) {
      expect(synastry).toHaveProperty(reqKey);
    }
    expect(synastry.contractVersion).toBe('west-v1');
    assertNatalConforms(synastry.chartA as Record<string, unknown>);
    assertNatalConforms(synastry.chartB as Record<string, unknown>);
    expect((synastry.compositeMidpoints as unknown[]).length).toBe(19);
    assertSha256Integrity(synastry);

    const prof = callSovanaTool('compute_profections', {
      birth: birthA,
      targetAge: 30,
    }) as Record<string, unknown>;
    expect(prof.contractVersion).toBe('west-v1');
    expect((prof.annualProfection as { age: number }).age).toBe(30);
    assertSha256Integrity(prof);
  });

  it('validates compile_jyotish_chart (D1, D9, D10, 27 Nakshatras, 9 Navagrahas, 120y Vimshottari Dasha)', () => {
    const jyotish = callSovanaTool('compile_jyotish_chart', {
      birth: birthA,
      targetUtcIso: '2026-06-21T12:00:00Z',
    }) as Record<string, unknown>;
    expect(jyotish.contractVersion).toBe('jyotish-v1');
    expect(jyotish.ephemerisSource).toBe('SVNEPH02_JPL_DE440S');
    expect(jyotish.ayanamsaMode).toBe('sidereal_lahiri');
    expect(Number(jyotish.ayanamsaDeg)).toBeGreaterThan(23);
    expect(typeof jyotish.julianDayUt).toBe('number');

    const lagna = jyotish.lagna as Record<string, unknown>;
    expect(lagna.id).toBe('lagna');
    expect(lagna.house).toBe(1);
    expect(lagna.d9House).toBe(1);
    expect(lagna.d10House).toBe(1);
    expect(Number(lagna.nakshatraIndex)).toBeGreaterThanOrEqual(0);
    expect(Number(lagna.nakshatraIndex)).toBeLessThanOrEqual(26);
    expect(Number(lagna.pada)).toBeGreaterThanOrEqual(1);
    expect(Number(lagna.pada)).toBeLessThanOrEqual(4);

    const grahas = jyotish.grahas as Array<Record<string, unknown>>;
    expect(grahas).toHaveLength(9);
    expect(grahas.map((g) => g.id)).toEqual([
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
    for (const g of grahas) {
      expect(VALID_SIGNS.has(String(g.signEn))).toBe(true);
      expect(VALID_SIGNS.has(String(g.d9SignEn))).toBe(true);
      expect(VALID_SIGNS.has(String(g.d10SignEn))).toBe(true);
      expect(Number(g.house)).toBeGreaterThanOrEqual(1);
      expect(Number(g.house)).toBeLessThanOrEqual(12);
      expect(Number(g.d9House)).toBeGreaterThanOrEqual(1);
      expect(Number(g.d9House)).toBeLessThanOrEqual(12);
      expect(Number(g.d10House)).toBeGreaterThanOrEqual(1);
      expect(Number(g.d10House)).toBeLessThanOrEqual(12);
      expect(['exalted', 'own', 'debilitated', 'neutral']).toContain(g.dignity);
    }

    const rahu = grahas.find((g) => g.id === 'rahu')!;
    const ketu = grahas.find((g) => g.id === 'ketu')!;
    expect(rahu.isRetrograde).toBe(true);
    expect(ketu.isRetrograde).toBe(true);
    const rkDiff = (Number(ketu.longitudeDeg) - Number(rahu.longitudeDeg) + 360) % 360;
    expect(Math.abs(rkDiff - 180)).toBeLessThan(1e-9);

    const dasha = jyotish.vimshottariDasha as {
      birthNakshatra: string;
      birthNakshatraLord: string;
      birthBalanceYears: number;
      yearBasisDays: number;
      mahadashas: Array<{ lord: string; durationYears: number; startUtcIso: string; endUtcIso: string }>;
      activeAtTarget: {
        targetUtcIso: string;
        mahadashaLord: string;
        antardashaLord: string;
        antardashaStartUtcIso: string;
        antardashaEndUtcIso: string;
      };
    };
    expect(dasha.mahadashas).toHaveLength(9);
    const totalYears = dasha.mahadashas.reduce((acc, m) => acc + m.durationYears, 0);
    expect(totalYears).toBeCloseTo(120.0, 9);
    expect(dasha.activeAtTarget.targetUtcIso).toBe('2026-06-21T12:00:00.000Z');
    expect(dasha.activeAtTarget.antardashaStartUtcIso <= dasha.activeAtTarget.targetUtcIso).toBe(true);
    expect(dasha.activeAtTarget.targetUtcIso <= dasha.activeAtTarget.antardashaEndUtcIso).toBe(true);

    assertSha256Integrity(jyotish);
  });
});
