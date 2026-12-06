import { describe, expect, it } from 'vitest';
import {
  ELECTIONAL_MAX_RANGE_DAYS,
  evaluateElectionalDay,
  findAuspiciousDates,
  normalizeElectionalActivity,
  type ElectionalPersonalProfile,
} from '../src/index.js';

describe('sovana-geo-time — Trạch Nhật Electional Engine', () => {
  it('matches all 7 classical golden dates for 12 Trực, 28 Tú, Hoàng/Hắc Đạo day & 6 Hoàng Đạo hours', () => {
    const d1901_02_19 = evaluateElectionalDay({ date: '1901-02-19' });
    expect(d1901_02_19.truc12.index).toBe(2);
    expect(d1901_02_19.truc12.nameVi).toBe('Mãn');
    expect(d1901_02_19.tu28.index).toBe(26);
    expect(d1901_02_19.tu28.nameVi).toBe('Dực');
    expect(d1901_02_19.hoangDaoHours).toHaveLength(6);

    const d1901_02_20 = evaluateElectionalDay({ date: '1901-02-20' });
    expect(d1901_02_20.tu28.index).toBe(27);
    expect(d1901_02_20.tu28.nameVi).toBe('Chẩn');

    const d1901_02_21 = evaluateElectionalDay({ date: '1901-02-21' });
    expect(d1901_02_21.tu28.index).toBe(0);
    expect(d1901_02_21.tu28.nameVi).toBe('Giác');

    const d2025_01_29 = evaluateElectionalDay({ date: '2025-01-29' });
    expect(d2025_01_29.truc12.index).toBe(9);
    expect(d2025_01_29.truc12.nameVi).toBe('Thu');
    expect(d2025_01_29.tu28.index).toBe(20);
    expect(d2025_01_29.tu28.nameVi).toBe('Sâm');
    expect(d2025_01_29.hoangDaoHours).toHaveLength(6);

    const d2026_01_01 = evaluateElectionalDay({ date: '2026-01-01' });
    expect(d2026_01_01.truc12.index).toBe(11);
    expect(d2026_01_01.truc12.nameVi).toBe('Bế');
    expect(d2026_01_01.tu28.index).toBe(21);
    expect(d2026_01_01.tu28.nameVi).toBe('Tỉnh');
    expect(d2026_01_01.hoangDaoDay).toBe(false);
    expect(d2026_01_01.hoangDaoGodIndex).toBe(3);
    expect(d2026_01_01.hoangDaoGodVi).toBe('Chu Tước');
    expect(d2026_01_01.hoangDaoHours).toHaveLength(6);

    const d2026_02_17 = evaluateElectionalDay({ date: '2026-02-17' });
    expect(d2026_02_17.dayBranchIndex).toBe(10);
    expect(d2026_02_17.truc12.index).toBe(8);
    expect(d2026_02_17.truc12.nameVi).toBe('Thành');
    expect(d2026_02_17.tu28.index).toBe(12);
    expect(d2026_02_17.tu28.nameVi).toBe('Thất');
    expect(d2026_02_17.hoangDaoDay).toBe(true);
    expect(d2026_02_17.hoangDaoGodIndex).toBe(10);
    expect(d2026_02_17.hoangDaoGodVi).toBe('Tư Mệnh');
    expect(d2026_02_17.hoangDaoHours.map((h) => h.branchIndex)).toEqual([2, 4, 5, 8, 9, 11]);
    expect(d2026_02_17.hoangDaoHours.map((h) => h.branchVi)).toEqual([
      'Dần',
      'Thìn',
      'Tỵ',
      'Thân',
      'Dậu',
      'Hợi',
    ]);

    const d2026_06_01 = evaluateElectionalDay({ date: '2026-06-01' });
    expect(d2026_06_01.truc12.index).toBe(1);
    expect(d2026_06_01.truc12.nameVi).toBe('Trừ');
    expect(d2026_06_01.tu28.index).toBe(4);
    expect(d2026_06_01.tu28.nameVi).toBe('Tâm');
    expect(d2026_06_01.hoangDaoDay).toBe(true);
    expect(d2026_06_01.hoangDaoGodIndex).toBe(0);
    expect(d2026_06_01.hoangDaoGodVi).toBe('Thanh Long');
  });

  it('repeats 12 Trực naturally across solar-term Jie transitions (Giao Tiết Trùng Trực)', () => {
    const preKinhTrap = evaluateElectionalDay({ date: '2026-03-05' });
    const onKinhTrap = evaluateElectionalDay({ date: '2026-03-06' });
    expect(preKinhTrap.baziMonthBranchIndex).toBe(2);
    expect(onKinhTrap.baziMonthBranchIndex).toBe(3);
    expect(preKinhTrap.truc12.index).toBe(0);
    expect(onKinhTrap.truc12.index).toBe(0);
    expect(preKinhTrap.truc12.nameVi).toBe('Kiến');
    expect(onKinhTrap.truc12.nameVi).toBe('Kiến');

    const preLapHa = evaluateElectionalDay({ date: '2026-05-05' });
    const onLapHa = evaluateElectionalDay({ date: '2026-05-06' });
    expect(preLapHa.truc12.index).toBe(11);
    expect(onLapHa.truc12.index).toBe(11);
  });

  it('scores personalized 14-day range with guaranteed Thái Tuế / Nhật Chi clashes and Dụng Thần boosts', () => {
    const personal: ElectionalPersonalProfile = {
      natalYearStemIndex: 6, // Canh
      natalYearBranchIndex: 6, // Ngọ (clashes Tý=0)
      natalDayStemIndex: 0, // Giáp (clashed by Canh=6)
      natalDayBranchIndex: 2, // Dần (clashes Thân=8)
      dungThanElementVi: 'Thủy',
      hyThanElementVi: 'Kim',
      kyThanElementsVi: ['Hỏa'],
      menhBranchIndex: 4, // Thìn (clashes Tuất=10)
    };
    const res = findAuspiciousDates({
      startDate: '2026-06-01',
      endDate: '2026-06-14',
      activity: 'khai-truong',
      location: 'Hà Nội',
      personal,
    });

    expect(res.sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(res.basis).toBe('SOLAR_TERM_MONTH');
    expect(res.personalized).toBe(true);
    expect(res.totalDaysEvaluated).toBe(14);
    expect(res.days).toHaveLength(14);
    expect(res.topDays).toHaveLength(5);

    for (const d of res.days) {
      expect(Number.isInteger(d.score)).toBe(true);
      expect(d.score).toBeGreaterThanOrEqual(0);
      expect(d.score).toBeLessThanOrEqual(100);
      expect(d.hoangDaoHours).toHaveLength(6);
      expect(d.lunarDate.labelVi).toContain('ÂL');
    }

    // Deterministic topDays ordering (-score, date)
    for (let i = 1; i < res.topDays.length; i++) {
      const prev = res.topDays[i - 1]!;
      const cur = res.topDays[i]!;
      expect(prev.score > cur.score || (prev.score === cur.score && prev.date < cur.date)).toBe(
        true,
      );
    }

    // Thái Tuế clash (dayBranch === 0 Tý) must trigger
    const thaiTueClashDay = res.days.find((d) => d.dayBranchIndex === 0);
    expect(thaiTueClashDay).toBeDefined();
    expect(thaiTueClashDay!.clashReasons.some((r) => r.includes('Xung Thái Tuế'))).toBe(true);

    // Nhật Chi clash (dayBranch === 8 Thân) must trigger
    const dayBranchClashDay = res.days.find((d) => d.dayBranchIndex === 8);
    expect(dayBranchClashDay).toBeDefined();
    expect(
      dayBranchClashDay!.clashReasons.some(
        (r) => r.includes('Xung Nhật Chi') || r.includes('Thiên Khắc Địa Xung'),
      ),
    ).toBe(true);

    // Dụng Thần / Hợp / Quý Nhân resonance must trigger on at least one day
    expect(res.days.some((d) => d.auspiciousReasons.some((r) => r.includes('Dụng Thần')))).toBe(
      true,
    );
    expect(res.days.some((d) => d.auspiciousReasons.some((r) => r.includes('Lục Hợp')))).toBe(true);
    expect(res.days.some((d) => d.hoangDaoHours.some((h) => h.isPersonalClash))).toBe(true);

    // Determinism check
    const res2 = findAuspiciousDates({
      startDate: '2026-06-01',
      endDate: '2026-06-14',
      activity: 'KHAI_TRUONG',
      location: 'Hà Nội',
      personal,
    });
    expect(res2.activity).toBe('khai-truong');
    expect(res2.sha256).toBe(res.sha256);
  });

  it('detects classical lunar taboos and enforces strict validation limits', () => {
    expect(normalizeElectionalActivity(undefined)).toBe('tong-quat');
    expect(normalizeElectionalActivity('CHUNG')).toBe('tong-quat');
    expect(normalizeElectionalActivity('KY_KET')).toBe('ky-hop-dong');

    // Exact 93-day inclusive boundary succeeds
    const maxRes = findAuspiciousDates({
      startDate: '2026-01-01',
      endDate: '2026-04-03',
      activity: 'tong-quat',
    });
    expect(maxRes.totalDaysEvaluated).toBe(ELECTIONAL_MAX_RANGE_DAYS);
    expect(maxRes.days.some((d) => d.taboos.includes('Nguyệt Kỵ'))).toBe(true);
    expect(maxRes.days.some((d) => d.taboos.includes('Tam Nương'))).toBe(true);
    expect(maxRes.days.some((d) => d.taboos.includes('Nguyệt Phá'))).toBe(true);
    expect(maxRes.days.some((d) => d.taboos.includes('Sát Chủ'))).toBe(true);
    expect(maxRes.days.some((d) => d.taboos.includes('Thọ Tử'))).toBe(true);
    expect(maxRes.days.some((d) => d.taboos.includes('Dương Công Kỵ Nhật'))).toBe(true);

    // 94-day span rejected
    expect(() =>
      findAuspiciousDates({ startDate: '2026-01-01', endDate: '2026-04-04' }),
    ).toThrow(/exceeding maximum allowed 93 days/);

    // Reversed range rejected
    expect(() =>
      findAuspiciousDates({ startDate: '2026-06-14', endDate: '2026-06-01' }),
    ).toThrow(/must be on or after/);

    // Invalid calendar dates & out-of-range years rejected
    expect(() => evaluateElectionalDay({ date: '2026-02-30' })).toThrow(/Invalid Gregorian/);
    expect(() => evaluateElectionalDay({ date: '2026-13-01' })).toThrow(/Invalid Gregorian/);
    expect(() => evaluateElectionalDay({ date: '1899-12-31' })).toThrow(/outside ephemeris/);
    expect(() => evaluateElectionalDay({ date: '2101-01-01' })).toThrow(/outside ephemeris/);

    // Control characters, empty, and unknown activities rejected
    expect(() =>
      findAuspiciousDates({ startDate: '2026-06-01', activity: 'khai\u0000truong' }),
    ).toThrow(/control characters/);
    expect(() =>
      findAuspiciousDates({ startDate: '2026-06-01', activity: 'khai\ntruong' }),
    ).toThrow(/control characters/);
    expect(() => findAuspiciousDates({ startDate: '2026-06-01', activity: '   ' })).toThrow(
      /empty/,
    );
    expect(() => findAuspiciousDates({ startDate: '2026-06-01', activity: 'unknown-act' })).toThrow(
      /Unknown electional activity/,
    );
  });

  it('rejects control chars, invalid location/coordinate/date/personal inputs and formats integer & -0 coords identically', () => {
    // Defect #1: ASCII control chars & invalid types in location (string and object)
    for (const badLoc of [
      'Hà Nội\n',
      'Hà\rNội',
      'Hà\tNội',
      'Hà\u0000Nội',
      'Hà\x7fNội',
      '',
      '   ',
      { name: 'Hà Nội\n' },
      { code: '01\n' },
      { name: 123 },
      { code: null },
      null,
      123,
      [],
    ] as unknown[]) {
      expect(() =>
        findAuspiciousDates({
          startDate: '2026-06-01',
          location: badLoc as string,
        }),
      ).toThrow();
      expect(() =>
        evaluateElectionalDay({
          date: '2026-06-01',
          location: badLoc as string,
        }),
      ).toThrow();
    }

    // Defect #2: NaN, Infinity, out-of-range WGS-84 coordinates rejected
    for (const badCoord of [
      { lat: Number.NaN, lon: 105 },
      { lat: 21, lon: Number.POSITIVE_INFINITY },
      { lat: Number.NEGATIVE_INFINITY, lon: 105 },
      { lat: 999, lon: 105 },
      { lat: -91, lon: 105 },
      { lat: 21, lon: 181 },
      { lat: 21, lon: -181 },
      { lat: 21 },
      { lat: '21', lon: 105 },
      { lat: true, lon: 105 },
    ] as unknown[]) {
      expect(() =>
        findAuspiciousDates({
          startDate: '2026-06-01',
          location: badCoord as { lat: number; lon: number },
        }),
      ).toThrow(/WGS-84/);
    }

    // Defect #2: Valid integer & -0 coordinates format cleanly and deterministically
    const intCoordRes = findAuspiciousDates({
      startDate: '2026-06-01',
      endDate: '2026-06-03',
      location: { lat: 21, lon: 105 },
    });
    expect(intCoordRes.location).toBe('21, 105');
    expect(intCoordRes.sha256).toMatch(/^[0-9a-f]{64}$/);

    const negZeroRes = findAuspiciousDates({
      startDate: '2026-06-01',
      location: { lat: -0, lon: -0 },
    });
    expect(negZeroRes.location).toBe('0, 0');

    const tinyCoordRes = findAuspiciousDates({
      startDate: '2026-06-01',
      location: { lat: 0.00001, lon: 105.000001 },
    });
    expect(tinyCoordRes.location).toBe('0.00001, 105.000001');

    // Defect #3: Trailing newline & non-ASCII Unicode digits rejected in dates
    for (const badDate of ['2026-06-01\n', '٢٠٢٦-٠٦-٠١', '２０２６-０６-０１']) {
      expect(() => evaluateElectionalDay({ date: badDate })).toThrow(RangeError);
    }
    expect(() =>
      findAuspiciousDates({ startDate: '2026-06-01', endDate: '2026-06-02\n' }),
    ).toThrow(RangeError);

    // Defect #5: personal non-object/null/array & kyThanElementsVi bare string / control chars rejected cleanly
    for (const badPersonal of [
      null,
      [],
      'invalid',
      123,
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, kyThanElementsVi: 'Mộc' },
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, kyThanElementsVi: ['Mộc\n'] },
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, kyThanElementsVi: [123] },
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, dungThanElementVi: 'Thủy\n' },
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, dungThanElementVi: 123 },
      { natalYearStemIndex: 0, natalYearBranchIndex: 0, hyThanElementVi: 'Kim\r' },
      { natalYearStemIndex: true, natalYearBranchIndex: 0 },
      { natalYearStemIndex: '5', natalYearBranchIndex: 0 },
    ] as unknown[]) {
      expect(() =>
        evaluateElectionalDay({
          date: '2026-06-01',
          personal: badPersonal as ElectionalPersonalProfile,
        }),
      ).toThrow(RangeError);
    }
  });
});
