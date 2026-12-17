import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  LUNAR_MANSIONS_28,
  QIZHENG_JD_J2000,
  QIZHENG_PALACES_12,
  ZI_QI_PERIOD_DAYS,
  castQizhengChart,
  computeKetuLongitude,
  computeRahuLongitude,
  computeYueBeiLongitude,
  computeZiQiLongitude,
  resolveLunarMansion,
  resolveZodiacPalace,
  type QizhengInput,
} from '../src/index.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '../../..');

interface GoldenBodyExpected {
  longitudeDeg: number;
  mansionVi: string;
  mansionHan: string;
  groupVi: string;
  degreeInMansion: number;
  palaceBranchIndex: number;
  palaceBranchVi: string;
  degreeInPalace: number;
}

interface QizhengGoldenFile {
  schemaVersion: string;
  engine: string;
  vectors: Array<{
    id: string;
    description: string;
    input: QizhengInput;
    expected: {
      bodies: Record<string, GoldenBodyExpected>;
      digest: string;
    };
  }>;
}

describe('sovana-kernel — Thất Chính Tứ Dư (七政四余)', () => {
  it('defines all 28 Lunar Mansions (Giác..Chẩn) summing to exactly 360.0° with zero gaps', () => {
    expect(LUNAR_MANSIONS_28).toHaveLength(28);
    expect(LUNAR_MANSIONS_28[0]!.nameVi).toBe('Giác');
    expect(LUNAR_MANSIONS_28[0]!.nameHan).toBe('角');
    expect(LUNAR_MANSIONS_28[27]!.nameVi).toBe('Chẩn');
    expect(LUNAR_MANSIONS_28[27]!.nameHan).toBe('軫');

    const totalHundredths = LUNAR_MANSIONS_28.reduce(
      (acc, m) => acc + Math.round(m.spanDeg * 100),
      0,
    );
    expect(totalHundredths).toBe(36_000);

    const totalDeg = LUNAR_MANSIONS_28.reduce((acc, m) => acc + m.spanDeg, 0);
    expect(Math.abs(totalDeg - 360.0)).toBeLessThan(1e-12);

    const expectedGroups = [
      'Đông Thanh Long',
      'Bắc Huyền Vũ',
      'Tây Bạch Hổ',
      'Nam Chu Tước',
    ] as const;
    const sevenElements = ['Mộc', 'Kim', 'Thổ', 'Nhật', 'Nguyệt', 'Hỏa', 'Thủy'] as const;

    for (let i = 0; i < 28; i++) {
      const cur = LUNAR_MANSIONS_28[i]!;
      const next = LUNAR_MANSIONS_28[(i + 1) % 28]!;
      expect(cur.index).toBe(i);
      expect(cur.spanDeg).toBeGreaterThan(0);
      expect(cur.groupVi).toBe(expectedGroups[Math.floor(i / 7)]);
      expect(cur.elementVi).toBe(sevenElements[i % 7]);

      const expectedNext = Math.round(((cur.startDeg + cur.spanDeg) % 360) * 100);
      const actualNext = Math.round(next.startDeg * 100);
      expect(expectedNext).toBe(actualNext);

      const placed = resolveLunarMansion(cur.startDeg);
      expect(placed.index).toBe(i);
      expect(placed.degreeInMansion).toBe(0);
    }

    // Wrap boundary at 0° Aries lies inside Thất (353.49°..9.16°)
    const zeroAries = resolveLunarMansion(0.0);
    expect(zeroAries.nameVi).toBe('Thất');
    expect(zeroAries.degreeInMansion).toBeCloseTo(6.51, 6);
  });

  it('maps 12 Zodiacal Palaces (Tý..Hợi) and 4 Virtual Points (La Hầu, Kế Đô, Nguyệt Bột, Tử Khí)', () => {
    expect(QIZHENG_PALACES_12).toHaveLength(12);
    expect(resolveZodiacPalace(0.0).branchVi).toBe('Tuất'); // 0° Aries
    expect(resolveZodiacPalace(90.0).branchVi).toBe('Mùi'); // 0° Cancer
    expect(resolveZodiacPalace(120.0).branchVi).toBe('Ngọ'); // 0° Leo (Sun ruler)
    expect(resolveZodiacPalace(180.0).branchVi).toBe('Thìn'); // 0° Libra
    expect(resolveZodiacPalace(270.0).branchVi).toBe('Sửu'); // 0° Capricorn
    expect(resolveZodiacPalace(300.0).branchVi).toBe('Tý'); // 0° Aquarius
    expect(resolveZodiacPalace(330.0).branchVi).toBe('Hợi'); // 0° Pisces

    // Rahu <-> Ketu exact 180° opposition
    const rahu = computeRahuLongitude(QIZHENG_JD_J2000);
    const ketu = computeKetuLongitude(rahu);
    expect(rahu).toBeCloseTo(125.0445479, 6);
    expect(((ketu - rahu + 360) % 360)).toBeCloseTo(180.0, 6);

    // Nguyệt Bột (Mean Lunar Apogee / Black Moon Lilith) at J2000.0
    const yueBeiJ2000 = computeYueBeiLongitude(QIZHENG_JD_J2000);
    expect(yueBeiJ2000).toBeCloseTo(263.3532465, 6);
    const yueBeiPlus1Yr = computeYueBeiLongitude(QIZHENG_JD_J2000 + 365.25);
    expect(((yueBeiPlus1Yr - yueBeiJ2000 + 360) % 360)).toBeCloseTo(40.690137287, 6);

    // Tử Khí 28-year uniform cycle
    expect(computeZiQiLongitude(QIZHENG_JD_J2000)).toBe(0);
    expect(computeZiQiLongitude(QIZHENG_JD_J2000 + ZI_QI_PERIOD_DAYS / 2)).toBeCloseTo(180.0, 6);
    const fullTurn = computeZiQiLongitude(QIZHENG_JD_J2000 + ZI_QI_PERIOD_DAYS);
    expect(Math.min(fullTurn, 360 - fullTurn)).toBeLessThan(1e-9);
  });

  it('matches all >= 8 golden vectors with bit-exact RFC 8785 SHA-256 digests', () => {
    const goldenPath = path.join(repoRoot, 'tests', 'golden', 'qizheng_golden_vectors.json');
    const golden = JSON.parse(fs.readFileSync(goldenPath, 'utf8')) as QizhengGoldenFile;
    expect(golden.vectors.length).toBeGreaterThanOrEqual(8);

    for (const vec of golden.vectors) {
      const chart = castQizhengChart(vec.input);
      expect(chart.bodies).toHaveLength(11);
      expect(chart.palaces).toHaveLength(12);
      expect(chart.digest).toBe(vec.expected.digest);

      const totalOccupants = chart.palaces.reduce((acc, p) => acc + p.occupants.length, 0);
      expect(totalOccupants).toBe(11);

      for (const body of chart.bodies) {
        const exp = vec.expected.bodies[body.id]!;
        expect(exp, `missing expected body ${body.id} in ${vec.id}`).toBeDefined();
        expect(body.longitudeDeg).toBe(exp.longitudeDeg);
        expect(body.mansion.nameVi).toBe(exp.mansionVi);
        expect(body.mansion.nameHan).toBe(exp.mansionHan);
        expect(body.mansion.groupVi).toBe(exp.groupVi);
        expect(body.mansion.degreeInMansion).toBe(exp.degreeInMansion);
        expect(body.palaceBranchIndex).toBe(exp.palaceBranchIndex);
        expect(body.palaceBranchVi).toBe(exp.palaceBranchVi);
        expect(body.degreeInPalace).toBe(exp.degreeInPalace);
      }
    }
  });

  it('rejects non-finite longitudes and timestamps cleanly', () => {
    expect(() =>
      castQizhengChart({
        jdTt: Number.NaN,
        luminaries: { sun: 0, moon: 0, mercury: 0, venus: 0, mars: 0, jupiter: 0, saturn: 0 },
      }),
    ).toThrow(RangeError);
    expect(() => resolveLunarMansion(Number.POSITIVE_INFINITY)).toThrow(RangeError);
  });
});
