import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  FENGSHUI_OUTER_RING,
  TWENTY_FOUR_MOUNTAINS,
  castFengshuiChart,
  computeAnnualFlyingStar,
  computeBatDuNien,
  computeBatTrach,
  computeKuaNumber,
  computePeriodFromYear,
  flyStarGrid,
  resolveMountainFromAzimuth,
  type BatDuNienId,
  type ChartStructureKind,
  type FengshuiInput,
} from '../src/index.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const GOLDEN_PATH = resolve(__dirname, '../../../tests/golden/fengshui_golden_vectors.json');

interface GoldenVector {
  id: string;
  description: string;
  input: FengshuiInput;
  expected: {
    axisLabelVi: string;
    voidKind: string;
    period: number;
    structure: ChartStructureKind;
    mountainCenterStar: number;
    mountainFlightForward: boolean;
    facingCenterStar: number;
    facingFlightForward: boolean;
    annualCenterStar: number;
    kuaNumber: number | null;
    lifeGroup: string | null;
    compatibilityVerdict: string | null;
    digest: string;
  };
}

describe('sovana-kernel — Deterministic Huyền Không Phi Tinh × Bát Trạch Engine', () => {
  it('maps 24 Mountains, opposite sitting azimuth, polarities, and Đại/Tiểu Không Vong boundaries', () => {
    expect(TWENTY_FOUR_MOUNTAINS).toHaveLength(24);
    const yangCount = TWENTY_FOUR_MOUNTAINS.filter((m) => m.isYang).length;
    expect(yangCount).toBe(12);

    // 0° = Tý center (352.5°..7.5°), opposite 180° = Ngọ
    const ty = resolveMountainFromAzimuth(0);
    expect(ty.facing.nameVi).toBe('Tý');
    expect(ty.sitting.nameVi).toBe('Ngọ');
    expect(ty.facing.palace).toBe(1);
    expect(ty.sitting.palace).toBe(9);
    expect(ty.facing.yuanLong).toBe('thien');
    expect(ty.facing.isYang).toBe(false);
    expect(ty.voidKind).toBe('none');
    expect(ty.isBoundaryAmbiguous).toBe(false);
    expect(ty.distanceToMountainBoundaryDeg).toBe(7.5);
    expect(ty.distanceToTrigramBoundaryDeg).toBe(22.5);

    // Wrap-around near 360° and negative degrees
    expect(resolveMountainFromAzimuth(355).facing.nameVi).toBe('Tý');
    const nham = resolveMountainFromAzimuth(-15);
    expect(nham.facingAzimuthDeg).toBe(345);
    expect(nham.sittingAzimuthDeg).toBe(165);
    expect(nham.facing.nameVi).toBe('Nhâm');
    expect(nham.sitting.nameVi).toBe('Bính');
    expect(nham.facing.yuanLong).toBe('dia');
    expect(nham.facing.isYang).toBe(true);

    // Exact boundary check for all 24 centers
    for (let i = 0; i < 24; i++) {
      const res = resolveMountainFromAzimuth(i * 15);
      expect(res.facing.index).toBe(i);
      expect(res.sitting.index).toBe((i + 12) % 24);
      expect(res.facing.palace + res.sitting.palace).toBe(10);
      expect(res.voidKind).toBe('none');
    }

    // Tiểu Không Vong (within ±1.5° of intra-trigram boundary 7.5°)
    const tieu = resolveMountainFromAzimuth(6.5);
    expect(tieu.facing.nameVi).toBe('Tý');
    expect(tieu.voidKind).toBe('tieu-khong-vong');
    expect(tieu.isBoundaryAmbiguous).toBe(true);
    expect(tieu.distanceToMountainBoundaryDeg).toBe(1);

    // Đại Không Vong (within ±1.5° of trigram boundary 22.5° between Khảm & Cấn)
    const daiLow = resolveMountainFromAzimuth(21.0);
    expect(daiLow.facing.nameVi).toBe('Quý');
    expect(daiLow.voidKind).toBe('dai-khong-vong');
    expect(daiLow.isBoundaryAmbiguous).toBe(true);
    expect(daiLow.distanceToTrigramBoundaryDeg).toBe(1.5);

    const daiHigh = resolveMountainFromAzimuth(23.25);
    expect(daiHigh.facing.nameVi).toBe('Sửu');
    expect(daiHigh.voidKind).toBe('dai-khong-vong');
    expect(daiHigh.distanceToTrigramBoundaryDeg).toBe(0.75);

    // Outside ±1.5° -> safe
    expect(resolveMountainFromAzimuth(20.9).voidKind).toBe('none');
    expect(resolveMountainFromAzimuth(20.9).isBoundaryAmbiguous).toBe(false);
  });

  it('maps Tam Nguyên Cửu Vận Periods 1–9 cleanly across century boundaries', () => {
    const cases: Array<[number, number, 'upper' | 'middle' | 'lower']> = [
      [1864, 1, 'upper'],
      [1883, 1, 'upper'],
      [1884, 2, 'upper'],
      [1924, 4, 'middle'],
      [1944, 5, 'middle'],
      [1964, 6, 'middle'],
      [1983, 6, 'middle'],
      [1984, 7, 'lower'],
      [2003, 7, 'lower'],
      [2004, 8, 'lower'],
      [2023, 8, 'lower'],
      [2024, 9, 'lower'],
      [2043, 9, 'lower'],
      [2044, 1, 'upper'],
    ];
    for (const [year, expectedPeriod, expectedYuan] of cases) {
      const p = computePeriodFromYear(year);
      expect(p.period).toBe(expectedPeriod);
      expect(p.yuan).toBe(expectedYuan);
      expect(year).toBeGreaterThanOrEqual(p.startYear);
      expect(year).toBeLessThanOrEqual(p.endYear);
    }
  });

  it('computes Lưu Niên Phi Tinh (Annual Flying Stars) matching classical table 2020–2028', () => {
    const table: Array<[number, number]> = [
      [2020, 7],
      [2021, 6],
      [2022, 5],
      [2023, 4],
      [2024, 3],
      [2025, 2],
      [2026, 1],
      [2027, 9],
      [2028, 8],
    ];
    for (const [year, expectedStar] of table) {
      expect(computeAnnualFlyingStar(year).centerStar).toBe(expectedStar);
    }
    const y2026 = computeAnnualFlyingStar(2026);
    expect(y2026.nguHoangPalace).toBe(9); // Ly (Nam)
    expect(y2026.nhiHacPalace).toBe(6); // Càn (Tây Bắc)
    const y2025 = computeAnnualFlyingStar(2025);
    expect(y2025.nguHoangPalace).toBe(8); // Cấn (Đông Bắc)
    expect(y2025.nhiHacPalace).toBe(5); // Trung Cung
  });

  it('verifies all 216 (9 Periods × 24 Mountains) Flying Star invariants and Period 8/9 theorems', () => {
    const periodYears = [1870, 1890, 1910, 1930, 1950, 1970, 1990, 2010, 2025];
    let p9Vuong = 0;
    let p9Thuong = 0;
    const p8VuongAxes: string[] = [];

    for (let pi = 0; pi < periodYears.length; pi++) {
      const expectedPeriod = pi + 1;
      const year = periodYears[pi]!;
      for (let m = 0; m < 24; m++) {
        const chart = castFengshuiChart({
          facingAzimuthDeg: m * 15,
          constructionYear: year,
          targetYear: 2026,
        });
        expect(chart.flyingStars.period.period).toBe(expectedPeriod);
        expect(chart.flyingStars.palaces).toHaveLength(9);
        expect(chart.digest).toMatch(/^[0-9a-f]{64}$/);

        // Every plate must be a permutation of 1..9
        const baseSet = new Set(chart.flyingStars.palaces.map((p) => p.baseStar));
        const mSet = new Set(chart.flyingStars.palaces.map((p) => p.mountainStar));
        const fSet = new Set(chart.flyingStars.palaces.map((p) => p.facingStar));
        const aSet = new Set(chart.flyingStars.palaces.map((p) => p.annualStar));
        expect(baseSet.size).toBe(9);
        expect(mSet.size).toBe(9);
        expect(fSet.size).toBe(9);
        expect(aSet.size).toBe(9);

        // Exact 1-to-1 structure theorem
        const { mountainFlightForward: mf, facingFlightForward: ff, structure } = chart.flyingStars;
        const expectedStruct: ChartStructureKind =
          !mf && !ff
            ? 'vuong-son-vuong-huong'
            : mf && ff
              ? 'thuong-son-ha-thuy'
              : mf && !ff
                ? 'song-tinh-dao-huong'
                : 'song-tinh-dao-toa';
        expect(structure).toBe(expectedStruct);

        if (expectedPeriod === 9) {
          if (structure === 'vuong-son-vuong-huong') p9Vuong++;
          if (structure === 'thuong-son-ha-thuy') p9Thuong++;
        }
        if (expectedPeriod === 8 && structure === 'vuong-son-vuong-huong') {
          p8VuongAxes.push(chart.compass.axisLabelVi);
        }
      }
    }

    // Classical Period 9 Theorem: ZERO Vượng Sơn Vượng Hướng & ZERO Thượng Sơn Hạ Thủy
    expect(p9Vuong).toBe(0);
    expect(p9Thuong).toBe(0);

    // Classical Period 8: exactly 6 Vượng Sơn Vượng Hướng axes
    expect(p8VuongAxes.sort()).toEqual(
      [
        'Tọa Càn Hướng Tốn',
        'Tọa Hợi Hướng Tỵ',
        'Tọa Mùi Hướng Sửu',
        'Tọa Sửu Hướng Mùi',
        'Tọa Tốn Hướng Càn',
        'Tọa Tỵ Hướng Hợi',
      ].sort(),
    );
  });

  it('detects all 4 classical structures and special formations (Phụ Mẫu & Liên Châu Tam Ban Quái)', () => {
    // 1. Vượng Sơn Vượng Hướng (Period 8 Tọa Càn Hướng Tốn)
    const vsvh = castFengshuiChart({ facingAzimuthDeg: 135, constructionYear: 2010 });
    expect(vsvh.flyingStars.structure).toBe('vuong-son-vuong-huong');

    // 2. Song Tinh Đáo Hướng (Period 8 Tọa Tý Hướng Ngọ)
    const stdh = castFengshuiChart({ facingAzimuthDeg: 180, constructionYear: 2015 });
    expect(stdh.flyingStars.structure).toBe('song-tinh-dao-huong');
    const lyPalace = stdh.flyingStars.palaces.find((p) => p.palace === 9)!;
    expect(lyPalace.mountainStar).toBe(8);
    expect(lyPalace.facingStar).toBe(8);

    // 3. Song Tinh Đáo Tọa (Period 8 Tọa Ngọ Hướng Tý)
    const stdt = castFengshuiChart({ facingAzimuthDeg: 0, constructionYear: 2015 });
    expect(stdt.flyingStars.structure).toBe('song-tinh-dao-toa');

    // 4. Thượng Sơn Hạ Thủy + Phụ Mẫu Tam Ban Quái + Phục Ngâm Sơn (Period 8 Tọa Khôn Hướng Cấn)
    const tsht = castFengshuiChart({ facingAzimuthDeg: 45, constructionYear: 2010 });
    expect(tsht.flyingStars.structure).toBe('thuong-son-ha-thuy');
    expect(tsht.flyingStars.specialFormations.phuMauTamBanQuai).toBe(true);
    expect(tsht.flyingStars.specialFormations.phucNgamSon).toBe(true);

    // Liên Châu Tam Ban Quái (Period 7 Tọa Càn Hướng Tốn)
    const lienChau = castFengshuiChart({ facingAzimuthDeg: 135, constructionYear: 1995 });
    expect(lienChau.flyingStars.specialFormations.lienChauTamBanQuai).toBe(true);

    // Phản Ngâm Sơn (Period 8 Tọa Mùi Hướng Sửu — Star 5 flies backward)
    const phanNgam = castFengshuiChart({ facingAzimuthDeg: 30, constructionYear: 2020 });
    expect(phanNgam.flyingStars.structure).toBe('vuong-son-vuong-huong');
    expect(phanNgam.flyingStars.specialFormations.phanNgamSon).toBe(true);

    // Direct flyStarGrid check for Period 8 base chart
    expect(flyStarGrid(8, true)).toEqual([4, 5, 6, 7, 8, 9, 1, 2, 3]);
    expect(flyStarGrid(4, false)).toEqual([8, 7, 6, 5, 4, 3, 2, 1, 9]);
  });

  it('computes Bát Trạch Kua 1..9 (including Male 5->2 & Female 5->8), Bát Du Niên, and compatibility', () => {
    // Kua 5 exception: Male 5 -> 2 (Khôn), Female 5 -> 8 (Cấn)
    for (const y of [1986, 1995, 2004]) {
      expect(computeKuaNumber(y, 'male')).toEqual({ rawKua: 5, kuaNumber: 2, kuaFiveMapped: true });
    }
    for (const y of [1990, 1999, 2008]) {
      expect(computeKuaNumber(y, 'female')).toEqual({
        rawKua: 5,
        kuaNumber: 8,
        kuaFiveMapped: true,
      });
    }

    // Specific birth years across centuries
    expect(computeKuaNumber(1984, 'male').kuaNumber).toBe(7); // Đoài
    expect(computeKuaNumber(1984, 'female').kuaNumber).toBe(8); // Cấn
    expect(computeKuaNumber(2000, 'male').kuaNumber).toBe(9); // Ly
    expect(computeKuaNumber(2000, 'female').kuaNumber).toBe(6); // Càn
    expect(computeKuaNumber(2006, 'male').kuaNumber).toBe(3); // Chấn
    expect(computeKuaNumber(1990, 'male').kuaNumber).toBe(1); // Khảm

    // Verify all 8 trigrams: symmetry, 4 Cát + 4 Hung, classical spot-checks
    const catSet = new Set<BatDuNienId>(['sinh-khi', 'thien-y', 'dien-nien', 'phuc-vi']);
    for (const a of FENGSHUI_OUTER_RING) {
      let cat = 0;
      let hung = 0;
      for (const b of FENGSHUI_OUTER_RING) {
        const sAB = computeBatDuNien(a, b);
        const sBA = computeBatDuNien(b, a);
        expect(sAB).toBe(sBA);
        if (catSet.has(sAB)) cat++;
        else hung++;
      }
      expect(cat).toBe(4);
      expect(hung).toBe(4);
    }

    // Classical Bát Trạch Minh Cảnh spot checks (Càn 6 & Khảm 1)
    expect(computeBatDuNien(6, 7)).toBe('sinh-khi');
    expect(computeBatDuNien(6, 8)).toBe('thien-y');
    expect(computeBatDuNien(6, 2)).toBe('dien-nien');
    expect(computeBatDuNien(6, 6)).toBe('phuc-vi');
    expect(computeBatDuNien(6, 4)).toBe('hoa-hai');
    expect(computeBatDuNien(6, 1)).toBe('luc-sat');
    expect(computeBatDuNien(6, 3)).toBe('ngu-quy');
    expect(computeBatDuNien(6, 9)).toBe('tuyet-menh');

    expect(computeBatDuNien(1, 4)).toBe('sinh-khi');
    expect(computeBatDuNien(1, 3)).toBe('thien-y');
    expect(computeBatDuNien(1, 9)).toBe('dien-nien');
    expect(computeBatDuNien(1, 1)).toBe('phuc-vi');
    expect(computeBatDuNien(1, 7)).toBe('hoa-hai');
    expect(computeBatDuNien(1, 6)).toBe('luc-sat');
    expect(computeBatDuNien(1, 8)).toBe('ngu-quy');
    expect(computeBatDuNien(1, 2)).toBe('tuyet-menh');

    // Compatibility verdicts
    expect(computeBatTrach(2006, 'male', 1, 9).houseCompatibility.verdict).toBe('full-match');
    expect(computeBatTrach(1988, 'female', 7, 3).houseCompatibility.verdict).toBe(
      'facing-match-only',
    );
    expect(computeBatTrach(1984, 'male', 6, 4).houseCompatibility.verdict).toBe(
      'sitting-match-only',
    );
    expect(computeBatTrach(2000, 'female', 1, 9).houseCompatibility.verdict).toBe('mismatch');

    // Validation guards
    expect(() =>
      castFengshuiChart({ facingAzimuthDeg: Number.NaN, constructionYear: 2024 }),
    ).toThrow();
    expect(() =>
      castFengshuiChart({ facingAzimuthDeg: 180, constructionYear: 2024, birthYear: 2000 }),
    ).toThrow();
  });

  it('matches all canonical golden vectors in tests/golden/fengshui_golden_vectors.json (100% SHA-256 lockstep)', () => {
    const raw = readFileSync(GOLDEN_PATH, 'utf8');
    const doc = JSON.parse(raw) as { schemaVersion: string; vectors: GoldenVector[] };
    expect(doc.vectors.length).toBeGreaterThanOrEqual(10);

    for (const v of doc.vectors) {
      const chart = castFengshuiChart(v.input);
      const exp = v.expected;
      expect(chart.compass.axisLabelVi, `${v.id} axisLabelVi`).toBe(exp.axisLabelVi);
      expect(chart.compass.voidKind, `${v.id} voidKind`).toBe(exp.voidKind);
      expect(chart.flyingStars.period.period, `${v.id} period`).toBe(exp.period);
      expect(chart.flyingStars.structure, `${v.id} structure`).toBe(exp.structure);
      expect(chart.flyingStars.mountainCenterStar, `${v.id} mountainCenterStar`).toBe(
        exp.mountainCenterStar,
      );
      expect(chart.flyingStars.mountainFlightForward, `${v.id} mountainFlightForward`).toBe(
        exp.mountainFlightForward,
      );
      expect(chart.flyingStars.facingCenterStar, `${v.id} facingCenterStar`).toBe(
        exp.facingCenterStar,
      );
      expect(chart.flyingStars.facingFlightForward, `${v.id} facingFlightForward`).toBe(
        exp.facingFlightForward,
      );
      expect(chart.flyingStars.annual.centerStar, `${v.id} annualCenterStar`).toBe(
        exp.annualCenterStar,
      );
      if (exp.kuaNumber !== null) {
        expect(chart.batTrach, `${v.id} batTrach`).not.toBeNull();
        expect(chart.batTrach!.kuaNumber, `${v.id} kuaNumber`).toBe(exp.kuaNumber);
        expect(chart.batTrach!.group, `${v.id} lifeGroup`).toBe(exp.lifeGroup);
        expect(chart.batTrach!.houseCompatibility.verdict, `${v.id} verdict`).toBe(
          exp.compatibilityVerdict,
        );
      } else {
        expect(chart.batTrach, `${v.id} expected null batTrach`).toBeNull();
      }
      expect(chart.digest, `${v.id} canonical SHA-256 digest`).toBe(exp.digest);
    }
  });
});
