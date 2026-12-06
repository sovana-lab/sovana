import { normalizeBirthTemporal } from 'sovana-geo-time';
import {
  analyzeZiweiMultiLayerSihua,
  buildPhiCungMatrix,
  compileChartIR,
  detectDinhTapCuc,
  detectPalaceTuHoa,
  detectStructuredPatterns,
  getLuuNguyetStemIndex,
  getLuuThoiStemIndex,
  getSihuaTupleByStem,
  loadZiweiAxiom,
  normalizePalaceKey,
  resolveDongHan,
  resolveLaiNhanCung,
} from '../src/index.js';
import { describe, expect, it } from 'vitest';

describe('Multi-Layer Si Hua, Phi Tinh / Tự Hóa, Đồng Hạn & 3-Tier Patterns', () => {
  it('computes Đồng Hạn (1..cucNumber-1), Lai Nhân Cung, Đại Hạn Tứ Hóa, 12 Lưu Nguyệt Tứ Hóa & Tự Hóa accurately', () => {
    const temporal = normalizeBirthTemporal({
      year: 2006,
      month: 8,
      day: 31,
      hour: 1,
      minute: 45,
      location: 'Thái Bình',
      calendarMode: 'VN_HISTORICAL',
      leapMonthPolicy: 'keep',
    });
    const chart = compileChartIR({ temporal, gender: 'male', targetYear: 2026 });

    // Kim Tứ Cục (cucNumber = 4) -> Đồng Hạn covers nominal ages 1, 2, 3 (2006, 2007, 2008)
    const dh2007 = resolveDongHan(chart.ziweiNamPhai, temporal.lunarActive.lunarYear, 2007);
    expect(dh2007.hasDongHan).toBe(true);
    expect(dh2007.entries).toHaveLength(3);
    expect(dh2007.entries[0]?.palaceName).toBe('Mệnh'); // Nhất Mệnh
    expect(dh2007.entries[1]?.palaceName).toBe('Tài Bạch'); // Nhị Tài
    expect(dh2007.entries[2]?.palaceName).toBe('Tật Ách'); // Tam Tật
    expect(dh2007.isTargetYearInDongHan).toBe(true);
    expect(dh2007.activeEntry?.nominalAge).toBe(2);

    // Multi-layer Si Hua in 2026 (Age 21 -> Đại Hạn 14–23)
    const ml2026 = analyzeZiweiMultiLayerSihua(chart.ziweiNamPhai, temporal, {
      targetYear: 2026,
      inquiryDayStemIndex: 8, // Nhâm
      inquiryHourBranch: 1, // Sửu
    });
    expect(ml2026.laiNhanCung.stemVi).toBe('Bính');
    expect(ml2026.laiNhanCung.primaryBranchIndex).toBeGreaterThanOrEqual(2);
    expect(ml2026.banMenhSihua).toHaveLength(4);
    expect(ml2026.daiHanSihua?.sourceKind).toBe('DAI_HAN');
    expect(ml2026.daiHanSihua?.startAge).toBe(14);
    expect(ml2026.daiHanSihua?.endAge).toBe(23);
    expect(ml2026.daiHanSihua?.transforms).toHaveLength(4);
    expect(ml2026.luuNienSihua).toHaveLength(4);
    expect(ml2026.luuNguyetSihua).toHaveLength(12);
    expect(ml2026.luuNhatSihua?.transforms).toHaveLength(4);
    expect(ml2026.luuThoiSihua?.transforms).toHaveLength(4);
    expect(ml2026.tuHoaByBranch).toHaveLength(12);
    expect(ml2026.incomingPhiTinhByBranch).toHaveLength(12);

    // Multi-layer Si Hua in childhood year 2006 (Age 1 -> Đồng Hạn Mệnh)
    const ml2006 = analyzeZiweiMultiLayerSihua(chart.ziweiNamPhai, temporal, { targetYear: 2006 });
    expect(ml2006.daiHanSihua?.sourceKind).toBe('DONG_HAN');
    expect(ml2006.daiHanSihua?.palaceName).toBe('Mệnh');

    // Geng variants & Ngũ Hổ / Ngũ Thử Độn
    expect(getSihuaTupleByStem(6, 'toan-thu', 'duong-vu-phu-dong')).toEqual([
      'Thái Dương',
      'Vũ Khúc',
      'Thiên Phủ',
      'Thiên Đồng',
    ]);
    expect(getLuuNguyetStemIndex(0, 1)).toBe(2); // Giáp Kỷ chi niên Bính tác thủ (Tháng Giêng = Bính Dần)
    expect(getLuuNguyetStemIndex(0, 4, { isLeapMonth: true, lunarDay: 20 })).toBe(6); // Nhuận sau rằm -> tính sang tháng 5
    expect(getLuuThoiStemIndex(0, 0)).toBe(0); // Giáp Kỷ hoàn gia Giáp (Giờ Tý = Giáp Tý)
    expect(detectPalaceTuHoa(chart.ziweiNamPhai, chart.ziweiNamPhai.menhBranch).branchIndex).toBe(
      chart.ziweiNamPhai.menhBranch,
    );
  });

  it('detects 3-tier classical patterns (required / bonus / breaking) and 8 Định Tạp Cục transit patterns without CJK/Hangul leaks', () => {
    const samples = [
      { year: 2006, month: 8, day: 31, hour: 1, minute: 45, gender: 'male' as const },
      { year: 1990, month: 5, day: 15, hour: 10, minute: 0, gender: 'female' as const },
      { year: 1984, month: 11, day: 8, hour: 23, minute: 15, gender: 'male' as const },
      { year: 1992, month: 3, day: 9, hour: 10, minute: 0, gender: 'female' as const },
    ];

    let totalPatterns = 0;
    let totalDinhTap = 0;
    const forbiddenScriptRe = /[\uAC00-\uD7AF\u3040-\u30FF\u0400-\u04FF]/u;

    for (const s of samples) {
      const t = normalizeBirthTemporal({
        ...s,
        location: 'Hà Nội',
        calendarMode: 'VN_HISTORICAL',
      });
      const chart = compileChartIR({ temporal: t, gender: s.gender, targetYear: 2026 });
      const pats = detectStructuredPatterns(chart.ziweiNamPhai);
      const dt = detectDinhTapCuc(chart.ziweiNamPhai, t.lunarActive.lunarYear, { targetYear: 2026 });

      totalPatterns += pats.length;
      totalDinhTap += dt.allHits.length;

      for (const p of pats) {
        expect(p.conditions.required.length).toBeGreaterThanOrEqual(1);
        expect(forbiddenScriptRe.test(p.descriptionVi)).toBe(false);
        expect(forbiddenScriptRe.test(p.adviceVi)).toBe(false);
        if (p.conditions.breaking.length > 0 && p.baseLevel !== 'CANH_BAO') {
          expect(p.effectiveLevel).toBe('PHA_CACH');
          expect(p.isBroken).toBe(true);
        }
      }

      for (const h of dt.allHits) {
        expect(h.endAge).toBeGreaterThanOrEqual(h.startAge);
        expect(forbiddenScriptRe.test(h.detailVi)).toBe(false);
        expect(forbiddenScriptRe.test(h.adviceVi)).toBe(false);
      }
    }

    expect(totalPatterns).toBeGreaterThanOrEqual(4);
    expect(totalDinhTap).toBeGreaterThanOrEqual(4);
  });

  it('compiles bac-phai-phi-tinh silo, Phi Cung 12x12 matrix, LY_TAM/HUONG_TAM/SONG_TU_HOA, Lai Nhân Thể/Dụng, and nhamVariant', () => {
    const bpAxiom = loadZiweiAxiom('bac-phai-phi-tinh');
    expect(bpAxiom.siloId).toBe('bac-phai-phi-tinh');
    expect(bpAxiom.phiTinhMeta?.lucNoiCung).toHaveLength(6);
    expect(bpAxiom.phiTinhMeta?.lucNgoaiCung).toHaveLength(6);

    const temporalBase = normalizeBirthTemporal({
      year: 1992,
      month: 6,
      day: 15,
      hour: 10,
      minute: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const chartWithout = compileChartIR({ temporal: temporalBase, gender: 'female', targetYear: 2026 });
    const chartWith = compileChartIR({
      temporal: temporalBase,
      gender: 'female',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });
    expect(chartWithout.ziweiBacPhaiPhiTinh).toBeUndefined();
    expect(chartWith.ziweiBacPhaiPhiTinh).toBeDefined();
    const bp = chartWith.ziweiBacPhaiPhiTinh!;
    expect(bp.silo).toBe('bac-phai-phi-tinh');
    expect(bp.palaces.some((p) => p.minorStars.some((s) => s.name === 'Thiên Không'))).toBe(false);

    // Nhâm variants on stem 8
    expect(getSihuaTupleByStem(8, 'bac-phai-phi-tinh')).toEqual(['Thiên Lương', 'Tử Vi', 'Tả Phụ', 'Vũ Khúc']);
    expect(getSihuaTupleByStem(8, 'bac-phai-phi-tinh', 'default', 'luong-tu-phu-vu')).toEqual([
      'Thiên Lương',
      'Tử Vi',
      'Thiên Phủ',
      'Vũ Khúc',
    ]);

    const ml = analyzeZiweiMultiLayerSihua(bp, temporalBase, {
      targetYear: 2026,
      nhamVariant: 'luong-tu-phu-vu',
      inquiryDayStemIndex: 2,
      inquiryHourBranch: 4,
    });
    expect(ml.nhamVariant).toBe('luong-tu-phu-vu');
    expect(ml.outboundPhiTinhByBranch).toHaveLength(12);
    expect(ml.phiCungMatrix).toHaveLength(12);
    expect(ml.phiCungMatrix.flat(2)).toHaveLength(48);

    // Opposite-symmetry theorem: oppositeOutwardTransforms(a -> b) === centripetalTransforms(b <- a)
    // and Non-Kỵ flights never trigger isXungMenh / isXungDoiCung / isNhapMenh
    for (let b = 0; b < 12; b++) {
      const opp = (b + 6) % 12;
      const outA = ml.tuHoaByBranch[b]!.oppositeOutwardTransforms;
      const inB = ml.tuHoaByBranch[opp]!.centripetalTransforms;
      expect(outA.map((e) => `${e.transform}:${e.starName}`)).toEqual(
        inB.map((e) => `${e.transform}:${e.starName}`),
      );
      for (const fl of ml.outboundPhiTinhByBranch[b]!) {
        expect(ml.phiCungMatrix[b]![fl.targetBranchIndex]!).toContainEqual(fl);
        if (fl.transform !== 'Hóa Kỵ') {
          expect(fl.isXungMenh).toBe(false);
          expect(fl.isXungDoiCung).toBe(false);
          expect(fl.isNhapMenh).toBe(false);
        }
        expect(fl.isNhapKho).toBe(fl.targetBranchIndex % 3 === 1 || fl.targetPalaceName === 'Điền Trạch');
      }
    }

    // Lai Nhân Cung Thể/Dụng totals
    expect(ml.laiNhanCung.flights).toHaveLength(4);
    expect(
      ml.laiNhanCung.theDung.noiCungFlightCount + ml.laiNhanCung.theDung.ngoaiCungFlightCount,
    ).toBe(4);
    expect(['LUC_NOI_CUNG', 'LUC_NGOAI_CUNG']).toContain(ml.laiNhanCung.palaceGroup);
    expect(ml.laiNhanCung.isTuHoaOnLaiNhan).toBe(
      ml.laiNhanCung.hasLyTamOnLaiNhan || ml.laiNhanCung.hasHuongTamOnLaiNhan,
    );

    // Sweep multiple charts to verify LY_TAM, HUONG_TAM, and SONG_TU_HOA classes all occur cleanly
    const seenClasses = new Set<string>();
    const seenSongKinds = new Set<string>();
    for (let h = 0; h < 24; h += 2) {
      const t = normalizeBirthTemporal({ year: 1984, month: 4, day: 12, hour: h, minute: 0, location: 'Hà Nội' });
      const ch = compileChartIR({ temporal: t, gender: 'male', includeBacPhaiPhiTinh: true });
      const mtx = buildPhiCungMatrix(ch.ziweiBacPhaiPhiTinh!);
      expect(mtx.outboundByBranch.flat()).toHaveLength(48);
      for (let b = 0; b < 12; b++) {
        const th = detectPalaceTuHoa(ch.ziweiBacPhaiPhiTinh!, b);
        seenClasses.add(th.tuHoaClass);
        seenSongKinds.add(th.songTuHoaKind);
        if (th.hasSongTuHoa) {
          expect(th.tuHoaClass).toBe('SONG_TU_HOA');
        }
      }
      const ln = resolveLaiNhanCung(ch.ziweiBacPhaiPhiTinh!, t.pillars.lunarYearPillar.stemIndex);
      expect(ln.theDung.theRoleVi.length).toBeGreaterThan(0);
    }
    expect(seenClasses.has('LY_TAM')).toBe(true);
    expect(seenClasses.has('HUONG_TAM')).toBe(true);
    expect(seenClasses.has('SONG_TU_HOA')).toBe(true);
    expect(seenSongKinds.size).toBeGreaterThanOrEqual(2);

    // Case/diacritic/whitespace-resilient normalizePalaceKey
    expect(normalizePalaceKey('Giao Hữu')).toBe('Nô Bộc');
    expect(normalizePalaceKey('  giao   hữu  ')).toBe('Nô Bộc');
    expect(normalizePalaceKey('GIAO HỮU')).toBe('Nô Bộc');
    expect(normalizePalaceKey('Giao Huu')).toBe('Nô Bộc');
    expect(normalizePalaceKey('nô bộc')).toBe('Nô Bộc');
    expect(normalizePalaceKey('thân')).toBe('Thân');
    expect(normalizePalaceKey('Than')).toBe('Thân');
    expect(normalizePalaceKey('mệnh')).toBe('Mệnh');
    expect(normalizePalaceKey('ĐIỀN TRẠCH')).toBe('Điền Trạch');
    expect(normalizePalaceKey('dien trach')).toBe('Điền Trạch');
    expect(normalizePalaceKey('  CustomPalace  ')).toBe('CustomPalace');

    // Object.prototype keys must never leak non-string prototype values
    for (const [input, expected] of [
      ['__proto__', '__proto__'],
      ['__PROTO__', '__PROTO__'],
      ['  __proto__  ', '__proto__'],
      ['constructor', 'constructor'],
      ['toString', 'toString'],
      ['valueOf', 'valueOf'],
      ['hasOwnProperty', 'hasOwnProperty'],
      ['isPrototypeOf', 'isPrototypeOf'],
      ['toLocaleString', 'toLocaleString'],
      ['propertyIsEnumerable', 'propertyIsEnumerable'],
    ] as const) {
      const out = normalizePalaceKey(input);
      expect(typeof out).toBe('string');
      expect(out).toBe(expected);
    }
  });
});
