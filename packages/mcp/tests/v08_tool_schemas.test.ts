// SPDX-License-Identifier: AGPL-3.0-only
// Vitest suite verifying all 4 SOVANA v0.8.0 MCP tool schemas, input bounds,
// error handling, RFC 8785 digest contracts, and MCP 2025-06-18 compliance.

import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sha256Canonical } from 'sovana-geo-time';
import {
  V08_GOLDEN_SUITES,
  runV08GoldenVerification,
} from '../../../scripts/verify-v08-golden-vectors.mjs';
import { SOVANA_MCP_TOOLS } from '../src/tools.js';
import {
  CAST_LIUREN_CHART_TOOL,
  COMPILE_FENGSHUI_CHART_TOOL,
  COMPILE_JYOTISH_CHART_TOOL,
  COMPILE_QIZHENG_SIYU_CHART_TOOL,
  JYOTISH_AYANAMSAS,
  MCP_SPEC_VERSION_2025_06_18,
  MCP_TOOL_NAME_REGEX,
  RFC8785_SHA256_REGEX,
  V08_MCP_TOOL_MAP,
  V08_MCP_TOOLS,
  V08_STRING_ENUM_FIELDS,
  V08_TOOL_NAMES,
  V08_WASM_ONLY_TOOLS,
  assertRfc8785DigestContract,
  computeRfc8785Digest,
  isV08ToolName,
  toMcpWireToolDefinition,
  validateFengshuiInput,
  validateJyotishInput,
  validateLiurenInput,
  validateMcp2025ToolSpec,
  validateQizhengSiyuInput,
  validateV08ToolInput,
  verifyRfc8785DigestContract,
} from '../src/v08ToolSchemas.js';

describe('SOVANA v0.8.0 MCP Tool Schemas — MCP 2025-06-18 Compliance', () => {
  it('declares all 4 v0.8.0 tools with compliant MCP 2025-06-18 metadata, schemas, and annotations', () => {
    expect(MCP_SPEC_VERSION_2025_06_18).toBe('2025-06-18');
    expect(V08_MCP_TOOLS).toHaveLength(4);
    expect(V08_MCP_TOOLS.map((t) => t.name)).toEqual([
      'compile_fengshui_chart',
      'compile_jyotish_chart',
      'cast_liuren_chart',
      'compile_qizheng_siyu_chart',
    ]);

    const seenNames = new Set<string>();
    const seenTitles = new Set<string>();
    const seenGoldenFiles = new Set<string>();

    for (const tool of V08_MCP_TOOLS) {
      expect(validateMcp2025ToolSpec(tool), tool.name).toEqual([]);
      expect(tool.name).toMatch(MCP_TOOL_NAME_REGEX);
      expect(tool.name).toMatch(/^(compile|cast)_/);
      expect(isV08ToolName(tool.name)).toBe(true);
      expect(V08_WASM_ONLY_TOOLS.has(tool.name)).toBe(true);
      expect(V08_MCP_TOOL_MAP[tool.name]).toBe(tool);

      expect(seenNames.has(tool.name)).toBe(false);
      expect(seenTitles.has(tool.title)).toBe(false);
      expect(seenGoldenFiles.has(tool.meta.goldenVectorFile)).toBe(false);
      seenNames.add(tool.name);
      seenTitles.add(tool.title);
      seenGoldenFiles.add(tool.meta.goldenVectorFile);

      expect(tool.annotations).toEqual({
        readOnlyHint: true,
        destructiveHint: false,
        idempotentHint: true,
        openWorldHint: false,
      });
      expect(tool.meta.version).toBe('0.8.0');
      expect(tool.meta.wasmOnly).toBe(true);

      const wire = toMcpWireToolDefinition(tool);
      expect('meta' in wire).toBe(false);
      expect(Object.keys(wire).sort()).toEqual([
        'annotations',
        'description',
        'inputSchema',
        'name',
        'outputSchema',
        'title',
      ]);
      // Round-trip JSON serializability for JSON-RPC 2.0 tools/list frames
      expect(() => JSON.parse(JSON.stringify(wire))).not.toThrow();
    }

    expect(COMPILE_FENGSHUI_CHART_TOOL.meta.issue).toBe('#12');
    expect(COMPILE_QIZHENG_SIYU_CHART_TOOL.meta.issue).toBe('#13');
    expect(COMPILE_JYOTISH_CHART_TOOL.meta.issue).toBe('#14');
    expect(CAST_LIUREN_CHART_TOOL.meta.issue).toBe('#15');
    expect(V08_STRING_ENUM_FIELDS.size).toBeGreaterThanOrEqual(12);
    expect(isV08ToolName('cast_nonexistent_chart')).toBe(false);
  });

  it('keeps compile_jyotish_chart strictly backwards-compatible with v0.7.0 live schema', () => {
    const liveJyotish = SOVANA_MCP_TOOLS.find((t) => t.name === 'compile_jyotish_chart');
    expect(liveJyotish).toBeDefined();

    const liveSchema = liveJyotish!.inputSchema as {
      required: string[];
      properties: {
        birth: { required: string[]; properties: Record<string, unknown> };
        ayanamsa: { enum: string[] };
      };
    };
    const v08Schema = COMPILE_JYOTISH_CHART_TOOL.inputSchema as {
      required: string[];
      properties: {
        birth: { required: string[]; properties: Record<string, unknown> };
        ayanamsa: { enum: string[] };
      };
    };

    expect(v08Schema.required).toEqual(liveSchema.required);
    expect(v08Schema.properties.birth.required).toEqual(liveSchema.properties.birth.required);
    for (const key of Object.keys(liveSchema.properties.birth.properties)) {
      expect(v08Schema.properties.birth.properties).toHaveProperty(key);
    }
    for (const ayanamsa of liveSchema.properties.ayanamsa.enum) {
      expect(JYOTISH_AYANAMSAS).toContain(ayanamsa);
    }
  });
});

describe('compile_fengshui_chart (#12) — Input Validation & Bounds', () => {
  it('accepts valid minimal and full Feng Shui chart inputs', () => {
    expect(
      validateFengshuiInput({
        facingDeg: 180,
        constructionYear: 2024,
      }),
    ).toEqual({
      facingDeg: 180,
      constructionYear: 2024,
    });

    const full = validateV08ToolInput('compile_fengshui_chart', {
      facingDeg: 359.99,
      constructionYear: 1864,
      period: 1,
      targetYear: 2026,
      targetMonth: 4,
      ownerBirthYear: 1990,
      ownerGender: 'male',
      useReplacementStars: true,
      school: 'combined',
      magneticDeclinationDeg: -1.25,
      location: '  Hà Nội  ',
    });
    expect(full).toEqual({
      facingDeg: 359.99,
      constructionYear: 1864,
      period: 1,
      targetYear: 2026,
      targetMonth: 4,
      ownerBirthYear: 1990,
      ownerGender: 'male',
      useReplacementStars: true,
      school: 'combined',
      magneticDeclinationDeg: -1.25,
      location: 'Hà Nội',
    });

    // Lower boundary facingDeg = 0 is valid
    expect(validateFengshuiInput({ facingDeg: 0, constructionYear: 2100 }).facingDeg).toBe(0);
  });

  it('rejects out-of-bounds bearings, invalid periods, unpaired cross-fields, nulls, and unknown keys', () => {
    expect(() => validateFengshuiInput({ facingDeg: 360, constructionYear: 2024 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: -0.01, constructionYear: 2024 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: Number.NaN, constructionYear: 2024 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: Number.POSITIVE_INFINITY, constructionYear: 2024 })).toThrow(
      RangeError,
    );
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 1863 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2101 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024.5 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, period: 0 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, period: 10 })).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, targetMonth: 6 })).toThrow(
      /targetYear/,
    );
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, ownerBirthYear: 1995 })).toThrow(
      /ownerGender/,
    );
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, ownerGender: 'female' })).toThrow(
      /ownerBirthYear/,
    );
    expect(() =>
      validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, magneticDeclinationDeg: 45.1 }),
    ).toThrow(RangeError);
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, school: 'san_he' })).toThrow(
      RangeError,
    );
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, location: null })).toThrow(
      /must not be null/,
    );
    expect(() => validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, extraKey: 1 })).toThrow(
      /Unknown field/,
    );
    expect(() =>
      validateFengshuiInput({ facingDeg: 180, constructionYear: 2024, location: 'Hà Nội\u0007' }),
    ).toThrow(/control characters/);
  });
});

describe('compile_jyotish_chart (#14) — Input Validation & Bounds', () => {
  const validBirth = {
    name: 'Hanoi Sample',
    utcIso: '1995-08-18T05:30:00Z',
    latitudeDeg: 21.0285,
    longitudeDeg: 105.8542,
    elevationMeters: 10,
    timezoneId: 'Asia/Ho_Chi_Minh',
  };

  it('accepts v0.7.0 compatible and v0.8.0 expanded Jyotish inputs', () => {
    expect(
      validateJyotishInput({
        birth: {
          utcIso: '1995-08-18T05:30:00Z',
          latitudeDeg: 21.0285,
          longitudeDeg: 105.8542,
        },
        targetUtcIso: '2026-06-21T12:00:00Z',
        ayanamsa: 'sidereal_lahiri',
      }),
    ).toEqual({
      birth: {
        utcIso: '1995-08-18T05:30:00Z',
        latitudeDeg: 21.0285,
        longitudeDeg: 105.8542,
      },
      targetUtcIso: '2026-06-21T12:00:00Z',
      ayanamsa: 'sidereal_lahiri',
    });

    const expanded = validateV08ToolInput('compile_jyotish_chart', {
      birth: validBirth,
      targetUtcIso: '2026-12-17T12:30:00+07:00',
      ayanamsa: 'true_citra',
      nodeMode: 'true',
      vargas: ['D1', 'D9', 'D10', 'D60'],
      includeAshtakavarga: true,
      includePanchanga: true,
      includeYogas: true,
      dashaDepth: 3,
    });
    expect(expanded.nodeMode).toBe('true');
    expect(expanded.dashaDepth).toBe(3);
    expect(expanded.vargas).toEqual(['D1', 'D9', 'D10', 'D60']);
  });

  it('rejects invalid ISO timestamps, polar/coord bounds, duplicate vargas, and unknown fields', () => {
    expect(() => validateJyotishInput({})).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, utcIso: '2025-02-29T12:00:00Z' },
      }),
    ).toThrow(/invalid civil calendar date/);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, utcIso: '1995-08-18 05:30:00' },
      }),
    ).toThrow(/ISO-8601/);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, utcIso: '1899-12-31T23:59:59Z' },
      }),
    ).toThrow(/1900, 2100/);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, latitudeDeg: 90.01 },
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, longitudeDeg: -180.01 },
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, elevationMeters: 9001 },
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: { ...validBirth, extraNested: true },
      }),
    ).toThrow(/Unknown field 'birth.extraNested'/);
    expect(() =>
      validateJyotishInput({
        birth: validBirth,
        vargas: ['D1', 'D9', 'D1'],
      }),
    ).toThrow(/Duplicate varga/);
    expect(() =>
      validateJyotishInput({
        birth: validBirth,
        vargas: [],
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: validBirth,
        vargas: ['D99'],
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: validBirth,
        dashaDepth: 4,
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateJyotishInput({
        birth: validBirth,
        ayanamsa: 'tropical',
      }),
    ).toThrow(RangeError);
  });
});

describe('cast_liuren_chart (#15) — Input Validation & Bounds', () => {
  it('accepts valid minimal, leap-day, and full Da Liu Ren inputs', () => {
    expect(
      validateLiurenInput({
        year: 2024,
        month: 2,
        day: 29,
        hour: 12,
      }),
    ).toEqual({
      year: 2024,
      month: 2,
      day: 29,
      hour: 12,
    });

    const full = validateV08ToolInput('cast_liuren_chart', {
      year: 2026,
      month: 6,
      day: 21,
      hour: 23,
      minute: 30,
      second: 15,
      location: 'TP. Hồ Chí Minh',
      calendarMode: 'VN_HISTORICAL',
      timeMode: 'true-solar',
      lateZiPolicy: 'next-day',
      guiRenMode: 'day_night_auto',
      guiRenTable: 'classical_jia_wu_geng',
      monthGeneralMode: 'zhongqi_true',
      birthYearBranch: 10,
      querentGender: 'male',
      querentAge: 21,
    });
    expect(full.guiRenMode).toBe('day_night_auto');
    expect(full.birthYearBranch).toBe(10);
  });

  it('rejects invalid civil dates, out-of-range hour/branch, unpaired querentAge, and bad enums', () => {
    expect(() => validateLiurenInput({ year: 2025, month: 2, day: 29, hour: 10 })).toThrow(/Invalid civil/);
    expect(() => validateLiurenInput({ year: 2026, month: 4, day: 31, hour: 10 })).toThrow(/Invalid civil/);
    expect(() => validateLiurenInput({ year: 1899, month: 1, day: 1, hour: 0 })).toThrow(RangeError);
    expect(() => validateLiurenInput({ year: 2101, month: 1, day: 1, hour: 0 })).toThrow(RangeError);
    expect(() => validateLiurenInput({ year: 2026, month: 1, day: 1, hour: 24 })).toThrow(RangeError);
    expect(() =>
      validateLiurenInput({ year: 2026, month: 1, day: 1, hour: 10, birthYearBranch: 12 }),
    ).toThrow(RangeError);
    expect(() =>
      validateLiurenInput({ year: 2026, month: 1, day: 1, hour: 10, querentAge: 30 }),
    ).toThrow(/querentGender/);
    expect(() =>
      validateLiurenInput({ year: 2026, month: 1, day: 1, hour: 10, monthGeneralMode: 'mean_sun' }),
    ).toThrow(RangeError);
    expect(() =>
      validateLiurenInput({ year: 2026, month: 1, day: 1, hour: 10, guiRenTable: null }),
    ).toThrow(/must not be null/);
  });
});

describe('compile_qizheng_siyu_chart (#13) — Input Validation & Bounds', () => {
  it('accepts valid minimal and full Qi Zheng Si Yu inputs', () => {
    expect(
      validateQizhengSiyuInput({
        year: 2006,
        month: 8,
        day: 31,
        hour: 1,
        gender: 'male',
      }),
    ).toEqual({
      year: 2006,
      month: 8,
      day: 31,
      hour: 1,
      gender: 'male',
    });

    const full = validateV08ToolInput('compile_qizheng_siyu_chart', {
      year: 2006,
      month: 8,
      day: 31,
      hour: 1,
      minute: 45,
      second: 0,
      gender: 'male',
      location: 'Thái Bình',
      latitudeDeg: 20.4461,
      longitudeDeg: 106.3422,
      calendarMode: 'VN_HISTORICAL',
      timeMode: 'true-solar',
      lateZiPolicy: 'next-day',
      coordinateFrame: 'tropical_ecliptic',
      mansionSystem: 'modern_true_j2000',
      ascendantMode: 'mao_an_ming_solar',
      ziQiEpoch: 'guo_lao_xing_zong',
      targetYear: 2026,
    });
    expect(full.mansionSystem).toBe('modern_true_j2000');
    expect(full.ziQiEpoch).toBe('guo_lao_xing_zong');
  });

  it('rejects unpaired coordinates, missing gender, invalid dates, and bad enums', () => {
    expect(() =>
      validateQizhengSiyuInput({ year: 2006, month: 8, day: 31, hour: 1 }),
    ).toThrow(/gender/);
    expect(() =>
      validateQizhengSiyuInput({
        year: 2006,
        month: 8,
        day: 31,
        hour: 1,
        gender: 'male',
        latitudeDeg: 21.0285,
      }),
    ).toThrow(/longitudeDeg/);
    expect(() =>
      validateQizhengSiyuInput({
        year: 2006,
        month: 8,
        day: 31,
        hour: 1,
        gender: 'male',
        longitudeDeg: 105.8542,
      }),
    ).toThrow(/latitudeDeg/);
    expect(() =>
      validateQizhengSiyuInput({ year: 2025, month: 2, day: 29, hour: 1, gender: 'female' }),
    ).toThrow(/Invalid civil/);
    expect(() =>
      validateQizhengSiyuInput({
        year: 2006,
        month: 8,
        day: 31,
        hour: 1,
        gender: 'male',
        coordinateFrame: 'galactic',
      }),
    ).toThrow(RangeError);
    expect(() =>
      validateQizhengSiyuInput({
        year: 2006,
        month: 8,
        day: 31,
        hour: 1,
        gender: 'male',
        targetYear: 2101,
      }),
    ).toThrow(RangeError);
  });

  it('rejects unknown tools and non-object argument payloads', () => {
    expect(() => validateV08ToolInput('unknown_tool', {})).toThrow(RangeError);
    expect(() => validateV08ToolInput('compile_fengshui_chart', null)).toThrow(RangeError);
    expect(() => validateV08ToolInput('compile_jyotish_chart', [])).toThrow(RangeError);
    expect(() => validateV08ToolInput('cast_liuren_chart', '2026-06-21')).toThrow(RangeError);
  });
});

describe('RFC 8785 JCS SHA-256 Digest Contract Verification', () => {
  it('computes key-order-independent digests matching sovana-geo-time sha256Canonical', () => {
    const a = { z: 1, a: { d: -0, b: 'Hà Nội' }, arr: [3, 1, 2] };
    const b = { arr: [3, 1, 2], a: { b: 'Hà Nội', d: 0 }, z: 1 };

    const digestA = computeRfc8785Digest(a, 'sha256');
    const digestB = computeRfc8785Digest(b, 'sha256');
    expect(digestA).toMatch(RFC8785_SHA256_REGEX);
    expect(digestA).toBe(digestB);
    expect(digestA).toBe(sha256Canonical(a));
  });

  it('verifies valid signed outputs across all 4 v0.8.0 tools and catches tampering or malformed digests', () => {
    for (const toolName of V08_TOOL_NAMES) {
      const def = V08_MCP_TOOL_MAP[toolName];
      const field = def.meta.digestField;
      const body: Record<string, unknown> = {
        contractVersion: def.meta.contractVersion,
        tool: toolName,
        deterministic: true,
      };
      const digest = computeRfc8785Digest(body, field);
      const signed = { ...body, [field]: digest };

      const okRes = verifyRfc8785DigestContract(toolName, signed);
      expect(okRes.ok, toolName).toBe(true);
      expect(okRes.field).toBe(field);
      expect(okRes.actual).toBe(digest);
      expect(okRes.expected).toBe(digest);
      expect(okRes.canonicalByteLength).toBeGreaterThan(20);
      expect(() => assertRfc8785DigestContract(toolName, signed)).not.toThrow();

      // Tampered payload must fail
      const tampered = { ...signed, deterministic: false };
      const tamperedRes = verifyRfc8785DigestContract(toolName, tampered);
      expect(tamperedRes.ok, `${toolName} tamper`).toBe(false);
      expect(tamperedRes.error).toMatch(/mismatch/i);
      expect(() => assertRfc8785DigestContract(toolName, tampered)).toThrow(/mismatch/i);

      // Uppercase or truncated digest must fail
      const badHex = { ...body, [field]: digest.toUpperCase() };
      expect(verifyRfc8785DigestContract(toolName, badHex).ok).toBe(false);

      // Wrong digest field name must fail
      const wrongField = field === 'sha256' ? 'digest' : 'sha256';
      const misnamed = { ...body, [wrongField]: digest };
      expect(verifyRfc8785DigestContract(toolName, misnamed).ok).toBe(false);
    }

    // Non-object & non-finite payload edge cases
    expect(verifyRfc8785DigestContract('compile_fengshui_chart', null).ok).toBe(false);
    expect(
      verifyRfc8785DigestContract('compile_fengshui_chart', {
        val: Number.NaN,
        sha256: '0'.repeat(64),
      }).ok,
    ).toBe(false);
  });
});

describe('scripts/verify-v08-golden-vectors.mjs — Golden Lockstep Harness', () => {
  it('gracefully skips unmerged files by default and enforces presence under strict mode', () => {
    const dir = mkdtempSync(join(tmpdir(), 'sovana-v08-golden-empty-'));
    try {
      const relaxed = runV08GoldenVerification({ goldenDir: dir, strict: false });
      expect(relaxed.ok).toBe(true);
      expect(relaxed.summary.totalSuites).toBe(5);
      expect(relaxed.summary.skippedSuites).toBe(5);
      expect(relaxed.summary.failedSuites).toBe(0);

      const strict = runV08GoldenVerification({ goldenDir: dir, strict: true });
      expect(strict.ok).toBe(false);
      expect(strict.summary.skippedSuites).toBe(5);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('validates structure, digest format, unique IDs, and count requirements on present golden files', () => {
    const dir = mkdtempSync(join(tmpdir(), 'sovana-v08-golden-check-'));
    try {
      // Write a valid Feng Shui golden suite (8 vectors with valid 64-hex sha256)
      const validVectors = Array.from({ length: 8 }, (_, idx) => {
        const input = { facingDeg: idx * 45, constructionYear: 2024 };
        const payload = { period: 9, facingDeg: input.facingDeg };
        return {
          id: `fs-0${idx + 1}`,
          description: `Period 9 facing ${idx * 45} degrees`,
          input,
          expected: {
            ...payload,
            sha256: computeRfc8785Digest(payload, 'sha256'),
          },
        };
      });
      writeFileSync(
        join(dir, 'fengshui_golden_vectors.json'),
        JSON.stringify({ schemaVersion: '1.0.0', vectors: validVectors }, null, 2),
        'utf8',
      );

      // Write an invalid Liuren suite (too few vectors, duplicate ID, uppercase digest)
      writeFileSync(
        join(dir, 'liuren_golden_vectors.json'),
        JSON.stringify(
          {
            schemaVersion: '1.0.0',
            vectors: [
              {
                id: 'lr-01',
                description: 'Duplicate and uppercase digest test',
                input: { year: 2026, month: 6, day: 21, hour: 12 },
                expected: { digest: 'A'.repeat(64) },
              },
              {
                id: 'lr-01',
                description: 'Missing digest test',
                input: { year: 2026, month: 6, day: 22, hour: 12 },
                expected: { zongMenRule: 'zei_ke' },
              },
            ],
          },
          null,
          2,
        ),
        'utf8',
      );

      const report = runV08GoldenVerification({ goldenDir: dir, strict: false });
      expect(report.ok).toBe(false);
      expect(report.summary.passedSuites).toBe(1);
      expect(report.summary.failedSuites).toBe(1);
      expect(report.summary.skippedSuites).toBe(3);
      expect(V08_GOLDEN_SUITES.map((s) => s.filename)).toEqual([
        'fengshui_golden_vectors.json',
        'jyotish_golden_vectors.json',
        'liuren_golden_vectors.json',
        'qizheng_golden_vectors.json',
        'rvn_drv_boundary_golden_vectors.json',
      ]);

      const fsSuite = report.suites.find((s) => s.id === 'fengshui')!;
      expect(fsSuite.status).toBe('passed');
      expect(fsSuite.vectorCount).toBe(8);
      expect(fsSuite.digestsVerified).toBe(8);

      const lrSuite = report.suites.find((s) => s.id === 'liuren')!;
      expect(lrSuite.status).toBe('failed');
      expect(lrSuite.errors.some((e: string) => /at least 8/.test(e))).toBe(true);
      expect(lrSuite.errors.some((e: string) => /duplicates 'lr-01'/.test(e))).toBe(true);
      expect(lrSuite.errors.some((e: string) => /64 lowercase hex/.test(e))).toBe(true);
      expect(lrSuite.errors.some((e: string) => /missing required RFC 8785/.test(e))).toBe(true);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
