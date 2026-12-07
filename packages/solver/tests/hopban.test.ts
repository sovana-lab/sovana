import { canonicalJson, normalizeBirthTemporal, sha256Canonical } from 'sovana-geo-time';
import { compileChartIR } from 'sovana-kernel';
import {
  createInitialRectificationState,
  evaluateHopBan,
  selectNextQuestion,
  type RectificationQuestion,
} from '../src/index.js';
import { describe, expect, it } from 'vitest';

describe('evaluateHopBan — Deterministic 3-Mode 2-Chart Synastry (Hôn nhân · Hợp tác · Cha mẹ–Con cái)', () => {
  it('evaluates 3-mode 5-pillar synastry, cross-chart Phi Hóa (8 flights), Bát Tự complementarity & Đại Hạn sync deterministically', () => {
    const tempA = normalizeBirthTemporal({
      year: 1994,
      month: 6,
      day: 18,
      hour: 9,
      minute: 30,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const tempB = normalizeBirthTemporal({
      year: 1997,
      month: 10,
      day: 12,
      hour: 14,
      minute: 15,
      location: 'Đà Nẵng',
      calendarMode: 'VN_HISTORICAL',
    });

    const chartA = compileChartIR({ temporal: tempA, gender: 'male', targetYear: 2026 });
    const chartB = compileChartIR({ temporal: tempB, gender: 'female', targetYear: 2026 });

    const rep1 = evaluateHopBan(chartA, chartB, {
      silo: 'nam-phai',
      targetYear: 2026,
      labelA: 'Nguyễn Minh Quân',
      labelB: 'Trần Thu Hà',
    });
    const rep2 = evaluateHopBan(chartA, chartB, {
      silo: 'nam-phai',
      targetYear: 2026,
      labelA: 'Nguyễn Minh Quân',
      labelB: 'Trần Thu Hà',
    });

    expect(rep1).toEqual(rep2);
    expect(rep1.crossPhiHoaFlights).toHaveLength(8);
    expect(rep1.crossPhiHoaFlights.filter((f) => f.direction === 'A_TO_B')).toHaveLength(4);
    expect(rep1.crossPhiHoaFlights.filter((f) => f.direction === 'B_TO_A')).toHaveLength(4);
    expect(Array.isArray(rep1.personA.phuMauMajorStars)).toBe(true);
    expect(Array.isArray(rep1.personA.tuTucMajorStars)).toBe(true);
    expect(Array.isArray(rep1.personB.phuMauMajorStars)).toBe(true);
    expect(Array.isArray(rep1.personB.tuTucMajorStars)).toBe(true);
    expect(rep1.personA.phuMauMajorStars.length).toBeGreaterThanOrEqual(1);
    expect(rep1.personA.tuTucMajorStars.length).toBeGreaterThanOrEqual(1);

    for (const modeEval of [rep1.honNhan, rep1.hopTac, rep1.chaMeConCai]) {
      expect(modeEval.pillars).toHaveLength(5);
      expect(modeEval.totalScore).toBeGreaterThanOrEqual(15);
      expect(modeEval.totalScore).toBeLessThanOrEqual(99);
      expect(modeEval.starRating).toBeGreaterThanOrEqual(1);
      expect(modeEval.starRating).toBeLessThanOrEqual(5);
      expect(modeEval.actionableAdviceVi.length).toBeGreaterThanOrEqual(3);
    }
    expect(rep1.chaMeConCai.mode).toBe('CHA_ME_CON_CAI');
    expect(rep1.chaMeConCai.modeLabelVi).toContain('Cha Mẹ');
    expect(rep1.chaMeConCai.headlineVi).toContain('Tình thân Cha mẹ – Con cái');
    expect(rep1.chaMeConCai.pillars[1]!.titleVi).toContain('Phụ Mẫu');

    const rawStr = JSON.stringify(rep1);
    expect(rawStr).not.toContain('ni_quote');
    expect(/[\u4E00-\u9FFF\uAC00-\uD7AF]/u.test(rawStr)).toBe(false);

    const repBp = evaluateHopBan(chartA, chartB, {
      silo: 'bac-phai-phi-tinh',
      targetYear: 2026,
      labelA: 'Nguyễn Minh Quân',
      labelB: 'Trần Thu Hà',
    });
    expect(repBp.silo).toBe('bac-phai-phi-tinh');
    expect(repBp.crossPhiHoaFlights).toHaveLength(8);
    expect(repBp.chaMeConCai.pillars).toHaveLength(5);
  });

  it('scores CHA_ME_CON_CAI symmetrically for parent/child and reversed order, and handles identical charts cleanly', () => {
    const parentTemp = normalizeBirthTemporal({
      year: 1978,
      month: 5,
      day: 12,
      hour: 8,
      minute: 30,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const childTemp = normalizeBirthTemporal({
      year: 2006,
      month: 9,
      day: 19,
      hour: 15,
      minute: 10,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const parentChart = compileChartIR({ temporal: parentTemp, gender: 'male', targetYear: 2026 });
    const childChart = compileChartIR({ temporal: childTemp, gender: 'female', targetYear: 2026 });

    const fwd = evaluateHopBan(parentChart, childChart, {
      silo: 'nam-phai',
      targetYear: 2026,
      labelA: 'Phụ Huynh',
      labelB: 'Con',
    });
    const rev = evaluateHopBan(childChart, parentChart, {
      silo: 'nam-phai',
      targetYear: 2026,
      labelA: 'Con',
      labelB: 'Phụ Huynh',
    });

    expect(fwd.chaMeConCai.totalScore).toBeGreaterThanOrEqual(15);
    expect(fwd.chaMeConCai.totalScore).toBeLessThanOrEqual(99);
    expect(fwd.chaMeConCai.pillars).toHaveLength(5);
    expect(rev.chaMeConCai.pillars).toHaveLength(5);
    // Symmetric pillar 1, 2, 3, 4, 5 scores regardless of input order
    expect(fwd.chaMeConCai.pillars.map((p) => p.score)).toEqual(
      rev.chaMeConCai.pillars.map((p) => p.score),
    );
    expect(fwd.chaMeConCai.totalScore).toBe(rev.chaMeConCai.totalScore);

    // Identical chart edge case
    const same = evaluateHopBan(parentChart, parentChart, {
      silo: 'toan-thu',
      targetYear: 2026,
      labelA: 'Bản A',
      labelB: 'Bản B',
    });
    for (const ev of [same.honNhan, same.hopTac, same.chaMeConCai]) {
      expect(ev.pillars).toHaveLength(5);
      expect(ev.totalScore).toBeGreaterThanOrEqual(15);
      expect(ev.totalScore).toBeLessThanOrEqual(99);
    }
  });

  it('scores true Bát Tự Lục Hợp pairs (incl. Dần–Hợi & Mão–Tuất) and rejects non-Lục-Hợp (Dần–Mão, Mão–Thìn Lục Hại)', () => {
    const mkDay = (day: number) =>
      compileChartIR({
        temporal: normalizeBirthTemporal({
          year: 1990,
          month: 5,
          day,
          hour: 10,
          minute: 0,
          location: 'Hà Nội',
          calendarMode: 'VN_HISTORICAL',
        }),
        gender: 'male',
        targetYear: 2026,
      });

    // 1990-05-01 = Bính Dần, 02 = Đinh Mão, 03 = Mậu Thìn, ..., 09 = Giáp Tuất, 10 = Ất Hợi
    const dan = mkDay(1);
    const mao = mkDay(2);
    const thin = mkDay(3);
    const tuat = mkDay(9);
    const hoi = mkDay(10);

    const hasLucHopNote = (a: ReturnType<typeof mkDay>, b: ReturnType<typeof mkDay>) =>
      evaluateHopBan(a, b, { targetYear: 2026 }).chaMeConCai.pillars[3]!.highlightsVi.some(
        (h) => h.includes('Trụ Ngày') && h.includes('tương hợp'),
      );

    expect(hasLucHopNote(dan, hoi)).toBe(true); // Dần–Hợi (true Lục Hợp)
    expect(hasLucHopNote(mao, tuat)).toBe(true); // Mão–Tuất (true Lục Hợp)
    expect(hasLucHopNote(dan, mao)).toBe(false); // Dần–Mão (NOT Lục Hợp)
    expect(hasLucHopNote(mao, thin)).toBe(false); // Mão–Thìn (Lục Hại, NOT Lục Hợp)

    // Verify exact 6 Lục Hợp pairs across all 12 day branches (excluding Tam Hợp diff 4/8)
    const days = Array.from({ length: 12 }, (_, idx) => {
      const c = mkDay(idx + 1);
      return {
        b: c.bazi.dayPillar.pillar.branchIndex,
        bv: c.bazi.dayPillar.pillar.branchVi,
        c,
      };
    });
    const detected = new Set<string>();
    for (let i = 0; i < days.length; i++) {
      for (let j = i; j < days.length; j++) {
        const diff = ((days[i]!.b - days[j]!.b) % 12 + 12) % 12;
        if (diff !== 4 && diff !== 8 && hasLucHopNote(days[i]!.c, days[j]!.c)) {
          detected.add([days[i]!.bv, days[j]!.bv].sort().join('-'));
        }
      }
    }
    expect(detected).toEqual(
      new Set(['Dần-Hợi', 'Mão-Tuất', 'Dậu-Thìn', 'Thân-Tỵ', 'Mùi-Ngọ', 'Sửu-Tý']),
    );
  });

  it('reaches TU_PHU_VU_TUONG archetype and Pillar 1 peak synergy (base p1 = 18)', () => {
    const tpvtCharts: ReturnType<typeof compileChartIR>[] = [];
    const cndlCharts: ReturnType<typeof compileChartIR>[] = [];
    for (let m = 1; m <= 12; m++) {
      for (let h = 0; h < 24; h += 2) {
        const c = compileChartIR({
          temporal: normalizeBirthTemporal({
            year: 1984,
            month: m,
            day: 15,
            hour: h,
            minute: 30,
            location: 'Hà Nội',
            calendarMode: 'VN_HISTORICAL',
          }),
          gender: 'male',
          targetYear: 2026,
        });
        const id = evaluateHopBan(c, c, { targetYear: 2026 }).personA.archetypeId;
        if (id === 'TU_PHU_VU_TUONG') tpvtCharts.push(c);
        if (id === 'CO_NGUYET_DONG_LUONG') cndlCharts.push(c);
      }
    }
    // ~12-13% of charts in the 144-chart 1984 sweep
    expect(tpvtCharts.length).toBeGreaterThanOrEqual(15);
    expect(cndlCharts.length).toBeGreaterThanOrEqual(15);

    let hitExact18 = false;
    let hitSynergyText = false;
    for (const b of cndlCharts) {
      const p1 = evaluateHopBan(tpvtCharts[0]!, b, { targetYear: 2026 }).honNhan.pillars[0]!;
      if (p1.highlightsVi.some((h) => h.includes('Quân Thần – Mưu Lược bổ trợ lý tưởng'))) {
        hitSynergyText = true;
        if (p1.score === 18) hitExact18 = true;
      }
    }
    expect(hitSynergyText).toBe(true);
    expect(hitExact18).toBe(true);
  });

  it('preserves full (A, B) === (B, A) Pillar 1-5 & totalScore symmetry across HON_NHAN, HOP_TAC, and CHA_ME_CON_CAI', () => {
    const cA = compileChartIR({
      temporal: normalizeBirthTemporal({
        year: 1900,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        location: 'Sài Gòn',
        calendarMode: 'VN_HISTORICAL',
      }),
      gender: 'male',
      targetYear: 1900,
    });
    const cB = compileChartIR({
      temporal: normalizeBirthTemporal({
        year: 1978,
        month: 6,
        day: 1,
        hour: 3,
        minute: 0,
        location: 'Hà Nội',
        calendarMode: 'CN_UTC8',
      }),
      gender: 'male',
      targetYear: 1900,
    });
    const fwd = evaluateHopBan(cA, cB, { targetYear: 1900 });
    const rev = evaluateHopBan(cB, cA, { targetYear: 1900 });

    for (const key of ['honNhan', 'hopTac', 'chaMeConCai'] as const) {
      expect(fwd[key].pillars.map((p) => p.score)).toEqual(rev[key].pillars.map((p) => p.score));
      expect(fwd[key].totalScore).toBe(rev[key].totalScore);
      expect(fwd[key].bondType).toBe(rev[key].bondType);
    }
  });

  it('enforces strict targetYear & silo guards, canonical-JSON key-order invariance for strongEls, and Unicode label trim parity', () => {
    const c1 = compileChartIR({
      temporal: normalizeBirthTemporal({
        year: 1989,
        month: 10,
        day: 16,
        hour: 0,
        minute: 0,
        location: 'Hà Nội',
        calendarMode: 'VN_HISTORICAL',
      }),
      gender: 'male',
      targetYear: 2026,
    });
    const c2 = compileChartIR({
      temporal: normalizeBirthTemporal({
        year: 2006,
        month: 8,
        day: 20,
        hour: 14,
        minute: 15,
        location: 'Hà Nội',
        calendarMode: 'VN_HISTORICAL',
      }),
      gender: 'female',
      targetYear: 2026,
    });

    // Invalid targetYear rejection
    for (const badYr of [2026.5, Number.NaN, Number.POSITIVE_INFINITY, true, null, Object.create(null)]) {
      expect(() => evaluateHopBan(c1, c2, { targetYear: badYr as never })).toThrow(RangeError);
    }
    // Invalid silo rejection
    for (const badSilo of ['invalid-silo', '', null, 123, Object.create(null)]) {
      expect(() => evaluateHopBan(c1, c2, { silo: badSilo as never })).toThrow(RangeError);
    }

    // strongEls canonical-JSON key-order invariance (1989-10-16 has tied Mộc=2424 & Kim=2424)
    const repMem = evaluateHopBan(c1, c2, { targetYear: 2026 });
    const repCanonical = evaluateHopBan(JSON.parse(canonicalJson(c1)), JSON.parse(canonicalJson(c2)), {
      targetYear: 2026,
    });
    expect(sha256Canonical(repMem)).toBe(sha256Canonical(repCanonical));
    expect(repMem.honNhan.pillars[3]!.score).toBe(repCanonical.honNhan.pillars[3]!.score);

    // Unicode whitespace trim parity (\uFEFF trimmed to default; \u0085 and \u001F preserved)
    const repWs = evaluateHopBan(c1, c2, { targetYear: 2026, labelA: '\uFEFF', labelB: '\u0085' });
    expect(repWs.personA.label).toBe('Người thứ nhất (A)');
    expect(repWs.personB.label).toBe('\u0085');
    const repCtrl = evaluateHopBan(c1, c2, { targetYear: 2026, labelA: '\u001F', labelB: '  \uFEFFMinh\u3000 ' });
    expect(repCtrl.personA.label).toBe('\u001F');
    expect(repCtrl.personB.label).toBe('Minh');
  });
});

describe('isQuestionEligibleForAge — [0, 120] userAge clamp without mutating state.userAge', () => {
  const cohortBank: RectificationQuestion[] = [
    {
      id: 'Q-YOUNG',
      category: 'RETRODICTIVE_TIMELINE',
      ageCohort: 'UNDER_25',
      minAge: 0,
      maxAge: 24,
      promptVi: 'Nhóm dưới 25 tuổi',
      options: [
        { id: 'A', labelVi: 'A' },
        { id: 'B', labelVi: 'B' },
      ],
      likelihoodMatrixMicro: {
        A: [900_000, 900_000, 900_000, 900_000, 900_000, 900_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000],
        B: [100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 900_000, 900_000, 900_000, 900_000, 900_000, 900_000],
      },
    },
    {
      id: 'Q-MID',
      category: 'SOMATIC_MEDICAL',
      ageCohort: 'AGE_25_40',
      minAge: 25,
      maxAge: 40,
      promptVi: 'Nhóm 25-40 tuổi',
      options: [
        { id: 'A', labelVi: 'A' },
        { id: 'B', labelVi: 'B' },
      ],
      likelihoodMatrixMicro: {
        A: [850_000, 850_000, 850_000, 850_000, 850_000, 850_000, 150_000, 150_000, 150_000, 150_000, 150_000, 150_000],
        B: [150_000, 150_000, 150_000, 150_000, 150_000, 150_000, 850_000, 850_000, 850_000, 850_000, 850_000, 850_000],
      },
    },
    {
      id: 'Q-SENIOR',
      category: 'KINSHIP_TOPOLOGY',
      ageCohort: 'OVER_40',
      minAge: 41,
      maxAge: 120,
      promptVi: 'Nhóm trên 40 tuổi',
      options: [
        { id: 'A', labelVi: 'A' },
        { id: 'B', labelVi: 'B' },
      ],
      likelihoodMatrixMicro: {
        A: [800_000, 800_000, 800_000, 800_000, 800_000, 800_000, 200_000, 200_000, 200_000, 200_000, 200_000, 200_000],
        B: [200_000, 200_000, 200_000, 200_000, 200_000, 200_000, 800_000, 800_000, 800_000, 800_000, 800_000, 800_000],
      },
    },
  ];

  it('clamps out-of-range and fractional ages into [0, 120] and treats null/NaN/Infinity as unrestricted without mutating state.userAge', () => {
    const cases: Array<{ age: number | null; expectedId: string }> = [
      { age: -5, expectedId: 'Q-YOUNG' },
      { age: -0.1, expectedId: 'Q-YOUNG' },
      { age: 0, expectedId: 'Q-YOUNG' },
      { age: 24.9, expectedId: 'Q-YOUNG' },
      { age: 25, expectedId: 'Q-MID' },
      { age: 40.9, expectedId: 'Q-MID' },
      { age: 120, expectedId: 'Q-SENIOR' },
      { age: 126, expectedId: 'Q-SENIOR' },
      // Non-finite & null are eligible for all cohorts -> highest info gain is Q-YOUNG
      { age: null, expectedId: 'Q-YOUNG' },
      { age: Number.NaN, expectedId: 'Q-YOUNG' },
      { age: Number.POSITIVE_INFINITY, expectedId: 'Q-YOUNG' },
      { age: Number.NEGATIVE_INFINITY, expectedId: 'Q-YOUNG' },
    ];

    for (const { age, expectedId } of cases) {
      const state = createInitialRectificationState({ userAge: age });
      const sel = selectNextQuestion(state, cohortBank);
      expect(sel?.questionId).toBe(expectedId);
      if (typeof age === 'number' && Number.isNaN(age)) {
        expect(Number.isNaN(state.userAge)).toBe(true);
      } else {
        expect(state.userAge).toBe(age);
      }
    }
  });
});
