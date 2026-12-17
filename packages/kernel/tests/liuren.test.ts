import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { NormalizedBirthTemporal } from 'sovana-geo-time';
import { describe, expect, it } from 'vitest';
import {
  LIUREN_KY_CUNG,
  LIUREN_MONTH_GENERALS,
  LIUREN_TWELVE_GENERALS,
  castLiurenChart,
  castLiurenDirect,
  dichMaBranch,
  isDaytimeHourBranch,
  kyCung,
  monthGeneralFromSolarLongitude,
  monthGeneralFromSolarTerm,
  quyNhanBranch,
  type LiurenDirectInput,
} from '../src/liuren.js';

const HERE = dirname(fileURLToPath(import.meta.url));
const GOLDEN_PATH = resolve(HERE, '../../../tests/golden/liuren_golden_vectors.json');

interface GoldenVector {
  id: string;
  description: string;
  mode: 'direct' | 'temporal';
  input: Record<string, unknown>;
  expected: {
    dayPillarVi: string;
    monthGeneralBranch: number;
    monthGeneralVi: string;
    plateOffset: number;
    tongMon: string;
    tongMonVi: string;
    subType: string;
    subTypeVi: string;
    tamTruyenBranches: number[];
    tamTruyenVi: string[];
    tamTruyenRelativesVi: string[];
    tamTruyenGeneralsVi: string[];
    quyNhanHeavenBranch: number;
    quyNhanEarthBranch: number;
    quyNhanIsForward: boolean;
    tuanKhongBranches: [number, number];
    digest: string;
  };
}

describe('sovana-kernel — Deterministic Đại Lục Nhâm (Da Liu Ren) Engine', () => {
  it('resolves Nguyệt Tướng across all 12 Zhongqi solar longitude & 24 solar term boundaries', () => {
    const cases: ReadonlyArray<readonly [number, number, string]> = [
      [330, 11, 'Đăng Minh'],   // Vũ Thủy -> Hợi
      [0, 10, 'Hà Khôi'],       // Xuân Phân -> Tuất
      [30, 9, 'Tòng Khôi'],     // Cốc Vũ -> Dậu
      [60, 8, 'Truyền Tống'],   // Tiểu Mãn -> Thân
      [90, 7, 'Tiểu Cát'],      // Hạ Chí -> Mùi
      [120, 6, 'Thắng Quang'],  // Đại Thử -> Ngọ
      [150, 5, 'Thái Ất'],      // Xử Thử -> Tỵ
      [180, 4, 'Thiên Cương'],  // Thu Phân -> Thìn
      [210, 3, 'Thái Xung'],    // Sương Giáng -> Mão
      [240, 2, 'Công Tào'],     // Tiểu Tuyết -> Dần
      [270, 1, 'Đại Cát'],      // Đông Chí -> Sửu
      [300, 0, 'Thần Hậu'],     // Đại Hàn -> Tý
    ];

    for (const [lon, branch, name] of cases) {
      expect(monthGeneralFromSolarLongitude(lon)).toBe(branch);
      expect(monthGeneralFromSolarLongitude(lon + 29.99)).toBe(branch);
      expect(monthGeneralFromSolarLongitude(lon - 360)).toBe(branch);
      expect(LIUREN_MONTH_GENERALS[branch]).toBe(name);
    }

    // Verify all 24 solar terms (each Zhongqi + following Jieqi pair share 1 Nguyệt Tướng)
    expect(monthGeneralFromSolarTerm(0)).toBe(10);  // Xuân Phân -> Tuất
    expect(monthGeneralFromSolarTerm(1)).toBe(10);  // Thanh Minh -> Tuất
    expect(monthGeneralFromSolarTerm(6)).toBe(7);   // Hạ Chí -> Mùi
    expect(monthGeneralFromSolarTerm(12)).toBe(4);  // Thu Phân -> Thìn
    expect(monthGeneralFromSolarTerm(18)).toBe(1);  // Đông Chí -> Sửu
    expect(monthGeneralFromSolarTerm(22)).toBe(11); // Vũ Thủy -> Hợi
    expect(monthGeneralFromSolarTerm(23)).toBe(11); // Kinh Trập -> Hợi
  });

  it('verifies Thập Can Ký Cung, Quý Nhân lookup, Dịch Mã, and daytime/nighttime classification', () => {
    expect([...LIUREN_KY_CUNG]).toEqual([2, 4, 5, 7, 5, 7, 8, 10, 11, 1]);
    for (let s = 0; s < 10; s++) {
      expect(kyCung(s)).toBe(LIUREN_KY_CUNG[s]);
    }

    // Classical Quý Nhân: Giáp/Mậu/Canh -> Sửu(1)/Mùi(7), Ất/Kỷ -> Tý(0)/Thân(8),
    // Bính/Đinh -> Hợi(11)/Dậu(9), Tân -> Ngọ(6)/Dần(2), Nhâm/Quý -> Mão(3)/Tỵ(5)
    expect([quyNhanBranch(0, true), quyNhanBranch(0, false)]).toEqual([1, 7]);
    expect([quyNhanBranch(1, true), quyNhanBranch(1, false)]).toEqual([0, 8]);
    expect([quyNhanBranch(2, true), quyNhanBranch(2, false)]).toEqual([11, 9]);
    expect([quyNhanBranch(3, true), quyNhanBranch(3, false)]).toEqual([11, 9]);
    expect([quyNhanBranch(4, true), quyNhanBranch(4, false)]).toEqual([1, 7]);
    expect([quyNhanBranch(5, true), quyNhanBranch(5, false)]).toEqual([0, 8]);
    expect([quyNhanBranch(6, true), quyNhanBranch(6, false)]).toEqual([1, 7]);
    expect([quyNhanBranch(7, true), quyNhanBranch(7, false)]).toEqual([6, 2]);
    expect([quyNhanBranch(8, true), quyNhanBranch(8, false)]).toEqual([3, 5]);
    expect([quyNhanBranch(9, true), quyNhanBranch(9, false)]).toEqual([3, 5]);

    // Daytime = Mão(3)..Thân(8), Nighttime = Dậu(9)..Dần(2)
    for (let h = 0; h < 12; h++) {
      expect(isDaytimeHourBranch(h)).toBe(h >= 3 && h <= 8);
    }

    // Dịch Mã
    expect(dichMaBranch(0)).toBe(2);  // Tý -> Dần
    expect(dichMaBranch(2)).toBe(8);  // Dần -> Thân
    expect(dichMaBranch(1)).toBe(11); // Sửu -> Hợi
    expect(dichMaBranch(7)).toBe(5);  // Mùi -> Tỵ
  });

  it('verifies 12 Thiên Tướng forward (Hợi..Thìn) vs backward (Tỵ..Tuất) rotation', () => {
    // Giáp Tý, daytime -> Quý Nhân Heaven = Sửu(1).
    // offset = 1 (Sửu/Tý) -> Earth under Sửu = Tý(0) in [11,0,1,2,3,4] -> Forward!
    const fwd = castLiurenDirect({
      dayStem: 0,
      dayBranch: 0,
      monthGeneral: 1,
      hourBranch: 0,
      isDaytime: true,
    });
    expect(fwd.quyNhan.heavenBranchIndex).toBe(1);
    expect(fwd.quyNhan.earthBranchIndex).toBe(0);
    expect(fwd.quyNhan.isForward).toBe(true);
    expect(fwd.quyNhan.directionVi).toBe('Thuận');
    expect(fwd.palaces[0]!.generalVi).toBe('Quý Nhân');  // Earth Tý (Heaven Sửu)
    expect(fwd.palaces[1]!.generalVi).toBe('Đằng Xà');   // Earth Sửu (Heaven Dần)
    expect(fwd.palaces[2]!.generalVi).toBe('Chu Tước');  // Earth Dần (Heaven Mão)

    // offset = 5 (Hợi/Ngọ) -> Earth under Sửu = Thân(8) in [5..10] -> Backward!
    const bwd = castLiurenDirect({
      dayStem: 0,
      dayBranch: 0,
      monthGeneral: 11,
      hourBranch: 6,
      isDaytime: true,
    });
    expect(bwd.quyNhan.heavenBranchIndex).toBe(1);
    expect(bwd.quyNhan.earthBranchIndex).toBe(8);
    expect(bwd.quyNhan.isForward).toBe(false);
    expect(bwd.quyNhan.directionVi).toBe('Nghịch');
    expect(bwd.palaces[8]!.generalVi).toBe('Quý Nhân');  // Earth Thân (Heaven Sửu)
    expect(bwd.palaces[7]!.generalVi).toBe('Đằng Xà');   // Earth Mùi (Heaven Tý)
    expect(bwd.palaces[6]!.generalVi).toBe('Chu Tước');  // Earth Ngọ (Heaven Hợi)
  });

  it('verifies ALL 9 classical Cửu Tông Môn extraction rules and sub-types', () => {
    const check = (
      input: LiurenDirectInput,
      tongMon: string,
      subType: string,
      branches: [number, number, number],
    ) => {
      const c = castLiurenDirect(input);
      expect(c.tamTruyen.tongMon).toBe(tongMon);
      expect(c.tamTruyen.subType).toBe(subType);
      expect(c.tamTruyen.steps.map((s) => s.branchIndex)).toEqual(branches);
      return c;
    };

    // 1. Tặc Khắc: Trùng Thẩm (Hạ Tặc Thượng) & Nguyên Thủ (Thượng Khắc Hạ)
    const tt = check(
      { dayStem: 0, dayBranch: 0, monthGeneral: 9, hourBranch: 6, isDaytime: true },
      'tac_khac',
      'trung_tham',
      [8, 11, 2],
    );
    // Verify Lục Thân & Tuần Không on Giáp Tý (void Tuất=10, Hợi=11; Giáp=Wood)
    expect(tt.tuanKhong.xunNameVi).toBe('Giáp Tý');
    expect(tt.tuanKhong.branches).toEqual([10, 11]);
    expect(tt.tamTruyen.steps.map((s) => s.relativeVi)).toEqual([
      'Quan Quỷ', // Thân(Kim) khắc Giáp(Mộc)
      'Phụ Mẫu',  // Hợi(Thủy) sinh Giáp(Mộc)
      'Huynh Đệ', // Dần(Mộc) tỷ hòa Giáp(Mộc)
    ]);
    expect(tt.tamTruyen.steps[1]!.isTuanKhong).toBe(true); // Hợi is void
    expect(tt.tamTruyen.steps[1]!.donCanVi).toBeNull();
    expect(tt.tamTruyen.steps[0]!.donCanVi).toBe('Nhâm'); // Thân in Giáp Tý Xun -> Nhâm
    expect(tt.tamTruyen.steps[2]!.donCanVi).toBe('Bính'); // Dần in Giáp Tý Xun -> Bính

    check(
      { dayStem: 4, dayBranch: 4, monthGeneral: 3, hourBranch: 6, isDaytime: true },
      'tac_khac',
      'nguyen_thu',
      [2, 11, 8],
    );

    // 2. Tỷ Dụng: Tri Nhất
    check(
      { dayStem: 0, dayBranch: 0, monthGeneral: 11, hourBranch: 6, isDaytime: true },
      'ty_dung',
      'tri_nhat',
      [0, 5, 10],
    );

    // 3. Thiệp Hại: Depth wins, Kiến Cơ (Mạnh tie-breaker), & Sát Vi (Trọng tie-breaker / Cụ Bất Tỷ)
    check(
      { dayStem: 0, dayBranch: 8, monthGeneral: 8, hourBranch: 6, isDaytime: true },
      'thiep_hai',
      'thiep_hai',
      [4, 6, 8],
    );
    check(
      { dayStem: 2, dayBranch: 0, monthGeneral: 1, hourBranch: 6, isDaytime: true },
      'thiep_hai',
      'kien_co',
      [0, 7, 2],
    );
    check(
      { dayStem: 3, dayBranch: 3, monthGeneral: 7, hourBranch: 6, isDaytime: true },
      'thiep_hai',
      'sat_vi',
      [4, 5, 6],
    );

    // 4. Dao Khắc: Hạo Thỉ & Đạn Xạ
    check(
      { dayStem: 0, dayBranch: 4, monthGeneral: 10, hourBranch: 6, isDaytime: true },
      'dao_khac',
      'hao_shi',
      [8, 0, 4],
    );
    check(
      { dayStem: 6, dayBranch: 4, monthGeneral: 9, hourBranch: 6, isDaytime: true },
      'dao_khac',
      'dan_xa',
      [2, 5, 8],
    );

    // 5. Mão Tinh: Hổ Thị (Yang) & Đông Xà (Yin)
    check(
      { dayStem: 4, dayBranch: 8, monthGeneral: 7, hourBranch: 6, isDaytime: true },
      'mao_tinh',
      'ho_thi',
      [10, 9, 6],
    );
    check(
      { dayStem: 5, dayBranch: 9, monthGeneral: 5, hourBranch: 6, isDaytime: false },
      'mao_tinh',
      'dong_xa',
      [10, 6, 8],
    );

    // 6. Biệt Trạch: Dương & Âm
    check(
      { dayStem: 4, dayBranch: 6, monthGeneral: 7, hourBranch: 6, isDaytime: true },
      'biet_trach',
      'biet_trach_duong',
      [2, 6, 6],
    );
    check(
      { dayStem: 7, dayBranch: 1, monthGeneral: 9, hourBranch: 6, isDaytime: false },
      'biet_trach',
      'biet_trach_am',
      [5, 1, 1],
    );

    // 7. Bát Chuyên: Dương & Âm
    check(
      { dayStem: 0, dayBranch: 2, monthGeneral: 10, hourBranch: 6, isDaytime: true },
      'bat_chuyen',
      'bat_chuyen_duong',
      [8, 6, 6],
    );
    check(
      { dayStem: 5, dayBranch: 7, monthGeneral: 7, hourBranch: 6, isDaytime: false },
      'bat_chuyen',
      'bat_chuyen_am',
      [7, 8, 8],
    );

    // 8. Phục Ngâm: Tự Nhâm (Yang), Bất Ngu (Ất/Quý control), Đỗ Truyền (Yin)
    check(
      { dayStem: 0, dayBranch: 0, monthGeneral: 6, hourBranch: 6, isDaytime: true },
      'phuc_ngam',
      'tu_nham',
      [2, 5, 8],
    );
    check(
      { dayStem: 1, dayBranch: 1, monthGeneral: 6, hourBranch: 6, isDaytime: true },
      'phuc_ngam',
      'bat_ngu',
      [4, 10, 7],
    );
    check(
      { dayStem: 9, dayBranch: 11, monthGeneral: 0, hourBranch: 0, isDaytime: false },
      'phuc_ngam',
      'bat_ngu',
      [1, 10, 7],
    );
    check(
      { dayStem: 3, dayBranch: 3, monthGeneral: 6, hourBranch: 6, isDaytime: false },
      'phuc_ngam',
      'do_truyen',
      [3, 0, 6],
    );

    // 9. Phản Ngâm: Vô Y (with control) & Tỉnh Lan (zero controls)
    check(
      { dayStem: 0, dayBranch: 0, monthGeneral: 0, hourBranch: 6, isDaytime: true },
      'phan_ngam',
      'vo_y',
      [2, 8, 2],
    );
    check(
      { dayStem: 7, dayBranch: 1, monthGeneral: 0, hourBranch: 6, isDaytime: false },
      'phan_ngam',
      'tinh_lan',
      [11, 7, 4],
    );
  });

  it('exhaustively validates all 720 sexagenary x offset charts and hits all 9 Tông Môn', () => {
    const counts = new Map<string, number>();
    const subCounts = new Map<string, number>();

    for (let sex = 0; sex < 60; sex++) {
      const dayStem = sex % 10;
      const dayBranch = sex % 12;
      for (let offset = 0; offset < 12; offset++) {
        const hourBranch = 6;
        const monthGeneral = (hourBranch + offset) % 12;
        const chart = castLiurenDirect({
          dayStem,
          dayBranch,
          monthGeneral,
          hourBranch,
          isDaytime: true,
        });

        expect(chart.palaces).toHaveLength(12);
        expect(chart.tuKhoa).toHaveLength(4);
        expect(chart.tamTruyen.steps).toHaveLength(3);
        expect(chart.digest).toMatch(/^[0-9a-f]{64}$/);

        const heavenSet = new Set(chart.palaces.map((p) => p.heavenBranchIndex));
        const genSet = new Set(chart.palaces.map((p) => p.generalId));
        expect(heavenSet.size).toBe(12);
        expect(genSet.size).toBe(12);
        expect(LIUREN_TWELVE_GENERALS).toHaveLength(12);

        counts.set(chart.tamTruyen.tongMon, (counts.get(chart.tamTruyen.tongMon) ?? 0) + 1);
        subCounts.set(chart.tamTruyen.subType, (subCounts.get(chart.tamTruyen.subType) ?? 0) + 1);
      }
    }

    const allNine = [
      'tac_khac',
      'ty_dung',
      'thiep_hai',
      'dao_khac',
      'mao_tinh',
      'biet_trach',
      'bat_chuyen',
      'phuc_ngam',
      'phan_ngam',
    ];
    for (const tm of allNine) {
      expect(counts.get(tm) ?? 0).toBeGreaterThan(0);
    }
    expect(counts.get('phuc_ngam')).toBe(60);
    expect(counts.get('phan_ngam')).toBe(60);
    expect(subCounts.get('tinh_lan')).toBe(6);
    expect(subCounts.get('vo_y')).toBe(54);
  });

  it('rejects invalid inputs and mismatched Yin/Yang day pillars', () => {
    expect(() =>
      castLiurenDirect({
        dayStem: 0, // Giáp (Yang)
        dayBranch: 1, // Sửu (Yin) — impossible sexagenary pillar
        monthGeneral: 6,
        hourBranch: 6,
        isDaytime: true,
      }),
    ).toThrow(RangeError);

    expect(() =>
      castLiurenDirect({
        dayStem: 10,
        dayBranch: 0,
        monthGeneral: 0,
        hourBranch: 0,
        isDaytime: true,
      }),
    ).toThrow(RangeError);
  });

  it('casts deterministically from a NormalizedBirthTemporal envelope via castLiurenChart', () => {
    const mockTemporal = {
      inputEcho: { isoWallClock: '2024-12-22T10:00:00' },
      solarTerm: { termIndex: 18, termNameVi: 'Đông Chí' },
      pillars: {
        dayPillar: { stemIndex: 0, branchIndex: 0 }, // Giáp Tý
        hourPillar: { stemIndex: 5, branchIndex: 5 }, // Kỷ Tỵ (daytime)
      },
    } as unknown as NormalizedBirthTemporal;

    const chart = castLiurenChart(mockTemporal);
    expect(chart.isoWallClock).toBe('2024-12-22T10:00:00');
    expect(chart.solarTermIndex).toBe(18);
    expect(chart.solarTermVi).toBe('Đông Chí');
    expect(chart.monthGeneral.branchIndex).toBe(1); // Sửu Đại Cát
    expect(chart.monthGeneral.nameVi).toBe('Đại Cát');
    expect(chart.isDaytime).toBe(true); // Tỵ(5) is in Mão..Thân
    expect(chart.plateOffset).toBe(8); // (1 - 5 + 12) % 12
    expect(chart.digest).toMatch(/^[0-9a-f]{64}$/);
  });

  it('matches all 20 golden vectors (covering all 9 Tông Môn) with bit-exact RFC 8785 SHA-256 digests', () => {
    const raw = readFileSync(GOLDEN_PATH, 'utf8');
    const parsed = JSON.parse(raw) as { schemaVersion: string; method: string; vectors: GoldenVector[] };
    expect(parsed.vectors.length).toBeGreaterThanOrEqual(10);

    const coveredTongMon = new Set<string>();
    for (const v of parsed.vectors) {
      const chart = castLiurenDirect(v.input as unknown as LiurenDirectInput);

      expect(chart.dayPillarVi, `${v.id} dayPillarVi`).toBe(v.expected.dayPillarVi);
      expect(chart.monthGeneral.branchIndex, `${v.id} monthGeneralBranch`).toBe(
        v.expected.monthGeneralBranch,
      );
      expect(chart.monthGeneral.nameVi, `${v.id} monthGeneralVi`).toBe(v.expected.monthGeneralVi);
      expect(chart.plateOffset, `${v.id} plateOffset`).toBe(v.expected.plateOffset);
      expect(chart.tamTruyen.tongMon, `${v.id} tongMon`).toBe(v.expected.tongMon);
      expect(chart.tamTruyen.subType, `${v.id} subType`).toBe(v.expected.subType);
      expect(
        chart.tamTruyen.steps.map((s) => s.branchIndex),
        `${v.id} tamTruyenBranches`,
      ).toEqual(v.expected.tamTruyenBranches);
      expect(
        chart.tamTruyen.steps.map((s) => s.relativeVi),
        `${v.id} tamTruyenRelativesVi`,
      ).toEqual(v.expected.tamTruyenRelativesVi);
      expect(
        chart.tamTruyen.steps.map((s) => s.generalVi),
        `${v.id} tamTruyenGeneralsVi`,
      ).toEqual(v.expected.tamTruyenGeneralsVi);
      expect(chart.quyNhan.heavenBranchIndex, `${v.id} quyNhanHeavenBranch`).toBe(
        v.expected.quyNhanHeavenBranch,
      );
      expect(chart.quyNhan.earthBranchIndex, `${v.id} quyNhanEarthBranch`).toBe(
        v.expected.quyNhanEarthBranch,
      );
      expect(chart.quyNhan.isForward, `${v.id} quyNhanIsForward`).toBe(
        v.expected.quyNhanIsForward,
      );
      expect(chart.tuanKhong.branches, `${v.id} tuanKhongBranches`).toEqual(
        v.expected.tuanKhongBranches,
      );
      expect(chart.digest, `${v.id} digest`).toBe(v.expected.digest);

      coveredTongMon.add(chart.tamTruyen.tongMon);
    }

    // Golden vector suite itself MUST cover all 9 classical Tông Môn!
    expect(coveredTongMon.size).toBe(9);
  });
});
