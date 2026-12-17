import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  normalizeBirthTemporal,
  resolveHistoricalTimezone,
  resolveLocation,
  sha256Canonical,
  type NormalizeBirthInput,
} from '../src/index.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '../../..');

interface BoundaryVectorFile {
  schemaVersion: string;
  parallel17LatDeg: number;
  vectors: Array<{
    id: string;
    description: string;
    input: NormalizeBirthInput;
    expected: {
      location: {
        canonicalName: string;
        matchedBy: string;
        province63Code: string | null;
        post2025Id: string | null;
        lat: number;
        lon: number;
        tzZone: string;
        sha256: string;
      };
      timezone: {
        zoneId: string;
        regimeId: string;
        utcOffsetSeconds: number;
        utcOffsetLabel: string;
        isContestedZone: boolean;
        candidateOffsetsSeconds: number[];
        decision121CpLunar: boolean;
        isDstGapOrFold: boolean;
      };
      uncertainty: {
        isContestedTimezone: boolean;
        isDstGapOrFold: boolean;
      };
      trueSolarTime: {
        formattedTime: string;
        shichenBranch: number;
        shichenBranchVi: string;
      };
      lunarActive: {
        lunarYear: number;
        lunarMonth: number;
        lunarDay: number;
        isLeapMonth: boolean;
        offsetSeconds: number;
      };
      temporalSha256: string;
    };
  }>;
}

function loadGoldenVectors(): BoundaryVectorFile {
  const goldenPath = path.join(repoRoot, 'tests', 'golden', 'rvn_drv_boundary_vectors.json');
  return JSON.parse(fs.readFileSync(goldenPath, 'utf8')) as BoundaryVectorFile;
}

describe('Pre-1975 RVN/DRV 17th Parallel Boundary Towns (Issue #3)', () => {
  it('matches all >= 8 empirical golden vectors with RFC 8785 SHA-256 lockstep parity', () => {
    const golden = loadGoldenVectors();
    expect(golden.parallel17LatDeg).toBe(17.006);
    expect(golden.vectors.length).toBeGreaterThanOrEqual(8);

    const coveredLocations = new Set<string>();

    for (const vec of golden.vectors) {
      const loc = resolveLocation(vec.input.location);
      const temporal = normalizeBirthTemporal(vec.input);
      const temporalSha256 = sha256Canonical(temporal);
      const locSha256 = sha256Canonical(loc);

      coveredLocations.add(loc.canonicalName);

      expect(loc.canonicalName, `${vec.id} canonicalName`).toBe(vec.expected.location.canonicalName);
      expect(loc.matchedBy, `${vec.id} matchedBy`).toBe(vec.expected.location.matchedBy);
      expect(loc.province63Code, `${vec.id} province63Code`).toBe(vec.expected.location.province63Code);
      expect(loc.post2025Id, `${vec.id} post2025Id`).toBe(vec.expected.location.post2025Id);
      expect(loc.lat, `${vec.id} lat`).toBe(vec.expected.location.lat);
      expect(loc.lon, `${vec.id} lon`).toBe(vec.expected.location.lon);
      expect(loc.tzZone, `${vec.id} tzZone`).toBe(vec.expected.location.tzZone);
      expect(locSha256, `${vec.id} location sha256`).toBe(vec.expected.location.sha256);

      expect(temporal.timezone.zoneId, `${vec.id} zoneId`).toBe(vec.expected.timezone.zoneId);
      expect(temporal.timezone.regimeId, `${vec.id} regimeId`).toBe(vec.expected.timezone.regimeId);
      expect(temporal.timezone.utcOffsetSeconds, `${vec.id} utcOffsetSeconds`).toBe(
        vec.expected.timezone.utcOffsetSeconds,
      );
      expect(temporal.timezone.utcOffsetLabel, `${vec.id} utcOffsetLabel`).toBe(
        vec.expected.timezone.utcOffsetLabel,
      );
      expect(temporal.timezone.isContestedZone, `${vec.id} isContestedZone`).toBe(
        vec.expected.timezone.isContestedZone,
      );
      expect(temporal.timezone.candidateOffsetsSeconds, `${vec.id} candidateOffsetsSeconds`).toEqual(
        vec.expected.timezone.candidateOffsetsSeconds,
      );
      expect(temporal.timezone.decision121CpLunar, `${vec.id} decision121CpLunar`).toBe(
        vec.expected.timezone.decision121CpLunar,
      );
      expect(temporal.timezone.isDstGapOrFold, `${vec.id} isDstGapOrFold`).toBe(
        vec.expected.timezone.isDstGapOrFold,
      );

      expect(temporal.uncertainty.isContestedTimezone, `${vec.id} isContestedTimezone`).toBe(
        vec.expected.uncertainty.isContestedTimezone,
      );
      expect(temporal.uncertainty.isDstGapOrFold, `${vec.id} uncertainty.isDstGapOrFold`).toBe(
        vec.expected.uncertainty.isDstGapOrFold,
      );

      expect(temporal.trueSolarTime.formattedTime, `${vec.id} TST formattedTime`).toBe(
        vec.expected.trueSolarTime.formattedTime,
      );
      expect(temporal.trueSolarTime.shichenBranch, `${vec.id} TST shichenBranch`).toBe(
        vec.expected.trueSolarTime.shichenBranch,
      );
      expect(temporal.trueSolarTime.shichenBranchVi, `${vec.id} TST shichenBranchVi`).toBe(
        vec.expected.trueSolarTime.shichenBranchVi,
      );

      expect(temporal.lunarActive.lunarYear, `${vec.id} lunarYear`).toBe(
        vec.expected.lunarActive.lunarYear,
      );
      expect(temporal.lunarActive.lunarMonth, `${vec.id} lunarMonth`).toBe(
        vec.expected.lunarActive.lunarMonth,
      );
      expect(temporal.lunarActive.lunarDay, `${vec.id} lunarDay`).toBe(
        vec.expected.lunarActive.lunarDay,
      );
      expect(temporal.lunarActive.isLeapMonth, `${vec.id} isLeapMonth`).toBe(
        vec.expected.lunarActive.isLeapMonth,
      );
      expect(temporal.lunarActive.offsetSeconds, `${vec.id} lunar offsetSeconds`).toBe(
        vec.expected.lunarActive.offsetSeconds,
      );

      expect(temporalSha256, `${vec.id} temporal RFC 8785 SHA-256`).toBe(vec.expected.temporalSha256);
    }

    // Verify all 8 required 17th-parallel boundary towns & provinces are explicitly represented
    for (const required of [
      'Huyện Vĩnh Linh, Quảng Trị',
      'Huyện Gio Linh, Quảng Trị',
      'Thành phố Đông Hà, Quảng Trị',
      'Thành Phố Đồng Hới, Quảng Bình',
      'Thành phố Huế',
      'Thành phố Đà Nẵng',
      'Tỉnh Quảng Trị',
      'Tỉnh Quảng Bình',
    ]) {
      expect(coveredLocations.has(required), `Missing required boundary location: ${required}`).toBe(true);
    }
  });

  it('separates DRV UTC+7 vs RVN UTC+8 across the 17th parallel (Vĩnh Linh vs Gio Linh & Đồng Hới vs Huế)', () => {
    // 1962-03-10 01:15: Vĩnh Linh (North of Bến Hải, 17.016°N) vs Gio Linh (South, 16.91667°N)
    const vinhLinh1962 = normalizeBirthTemporal({
      year: 1962,
      month: 3,
      day: 10,
      hour: 1,
      minute: 15,
      location: 'Vĩnh Linh, Quảng Trị',
      calendarMode: 'VN_HISTORICAL',
    });
    const gioLinh1962 = normalizeBirthTemporal({
      year: 1962,
      month: 3,
      day: 10,
      hour: 1,
      minute: 15,
      location: 'Gio Linh, Quảng Trị',
      calendarMode: 'VN_HISTORICAL',
    });

    expect(vinhLinh1962.timezone.zoneId).toBe('VN_NORTH_DRV');
    expect(vinhLinh1962.timezone.utcOffsetSeconds).toBe(25_200);
    expect(vinhLinh1962.uncertainty.isContestedTimezone).toBe(false);
    expect(vinhLinh1962.trueSolarTime.shichenBranchVi).toBe('Sửu');

    expect(gioLinh1962.timezone.zoneId).toBe('VN_SOUTH_RVN');
    expect(gioLinh1962.timezone.utcOffsetSeconds).toBe(28_800);
    expect(gioLinh1962.uncertainty.isContestedTimezone).toBe(false);
    expect(gioLinh1962.trueSolarTime.shichenBranchVi).toBe('Tý');

    // 1954 Geneva contested window flags isContestedTimezone=true on both banks of the Bến Hải river
    const vinhLinh1954 = normalizeBirthTemporal({
      year: 1954,
      month: 10,
      day: 15,
      hour: 8,
      minute: 30,
      location: 'Vĩnh Linh, Quảng Trị',
    });
    const gioLinh1954 = normalizeBirthTemporal({
      year: 1954,
      month: 10,
      day: 15,
      hour: 8,
      minute: 30,
      location: 'Gio Linh, Quảng Trị',
    });
    expect(vinhLinh1954.uncertainty.isContestedTimezone).toBe(true);
    expect(gioLinh1954.uncertainty.isContestedTimezone).toBe(true);
    expect(vinhLinh1954.timezone.utcOffsetSeconds).toBe(25_200);
    expect(gioLinh1954.timezone.utcOffsetSeconds).toBe(28_800);

    // Coordinate-only boundary probe right across 17.006°N in 1968
    const northCoord = resolveHistoricalTimezone({
      year: 1968,
      month: 5,
      day: 1,
      hour: 12,
      minute: 0,
      lat: 17.01,
      lon: 107.05,
    });
    const southCoord = resolveHistoricalTimezone({
      year: 1968,
      month: 5,
      day: 1,
      hour: 12,
      minute: 0,
      lat: 17.0,
      lon: 107.05,
    });
    expect(northCoord.zoneId).toBe('VN_NORTH_DRV');
    expect(northCoord.utcOffsetSeconds).toBe(25_200);
    expect(southCoord.zoneId).toBe('VN_SOUTH_RVN');
    expect(southCoord.utcOffsetSeconds).toBe(28_800);

    // Bi-temporal 2025 merger preserves pre-1975 statutory zone split:
    // Quảng Bình (44 -> quang-tri) remains VN_NORTH_DRV; Quảng Trị (45 -> quang-tri) remains VN_SOUTH_RVN
    const qb = resolveLocation('Quảng Bình');
    const qt = resolveLocation('Quảng Trị');
    expect(qb.post2025Id).toBe('quang-tri');
    expect(qt.post2025Id).toBe('quang-tri');
    expect(qb.tzZone).toBe('VN_NORTH_DRV');
    expect(qt.tzZone).toBe('VN_SOUTH_RVN');
  });
});
