#!/usr/bin/env node
/**
 * Deterministic CLI parity probe harness for SOVANA (`sovana-geo-time`, `sovana-kernel`, `sovana-solver`).
 * Used by `vibecode-anything` differential verification gate across pre/post-cutover builds.
 *
 * Usage:
 *   node scripts/sovana-parity-probe.mjs <case-id>
 *   node scripts/sovana-parity-probe.mjs --case <case-id>
 *   node scripts/sovana-parity-probe.mjs --list
 */

import {
  canonicalJson,
  epochDayFromCivil,
  findAuspiciousDates,
  getLunarYearLeapInfo,
  listProvinces34,
  listProvinces63,
  loadEphemeris,
  lunarToSolar,
  map34To63,
  map63To34,
  normalizeBirthTemporal,
  resolveLocation,
  sha256Canonical,
  solarToLunar,
} from '../packages/geo-time/dist/index.js';
import {
  castBaziChart,
  castDivinationAtInstant,
  compileChartIR,
  detectStructuredPatterns,
} from '../packages/kernel/dist/index.js';
import {
  answerQuestion,
  computeEntropyMillibits,
  computeExpertPalaceScores,
  createInitialRectificationState,
  evaluateHopBan,
  selectNextQuestion,
} from '../packages/solver/dist/index.js';

function summarizeZiwei(sheet) {
  return {
    silo: sheet.silo,
    sha256: sha256Canonical(sheet),
    cucNumber: sheet.cucNumber,
    cucNameVi: sheet.cucNameVi,
    menhBranch: sheet.menhBranch,
    thanBranch: sheet.thanBranch,
    menhChuStar: sheet.menhChuStar,
    thanChuStar: sheet.thanChuStar,
    palaces: sheet.palaces.map((p) => ({
      branchIndex: p.branchIndex,
      branchVi: p.branchVi,
      stemVi: p.stemVi,
      palaceName: p.palaceName,
      majorStars: p.majorStars.map((s) => `${s.name}:${s.brightness ?? ''}:${s.sihuaTransform ?? ''}`),
      minorStarCount: p.minorStars.length,
    })),
  };
}

function summarizeEmpiricalForks(forks) {
  return {
    sha256: sha256Canonical(forks),
    hasForks: Boolean(forks.hasForks),
    forkedStars: (forks.forkedStars ?? []).map((f) => ({
      starName: String(f.starName ?? ''),
      namPhaiSihua: String(f.namPhaiSihua ?? ''),
      toanThuSihua: String(f.toanThuSihua ?? ''),
    })),
  };
}

function summarizeChart(chart) {
  return {
    schemaVersion: chart.schemaVersion,
    gender: chart.gender,
    chartSha256: sha256Canonical(chart),
    temporalSha256: sha256Canonical(chart.temporal),
    isoWallClock: chart.temporal.inputEcho.isoWallClock,
    tzOffsetSeconds: chart.temporal.timezone.offsetSeconds,
    isContestedTimezone: chart.temporal.timezone.isContestedTimezone ?? false,
    lunarActive: {
      year: chart.temporal.lunarActive.lunarYear,
      month: chart.temporal.lunarActive.lunarMonth,
      day: chart.temporal.lunarActive.lunarDay,
      isLeapMonth: chart.temporal.lunarActive.isLeapMonth,
    },
    pillars: chart.temporal.pillars,
    ziweiNamPhaiSha256: sha256Canonical(chart.ziweiNamPhai),
    ziweiToanThuSha256: sha256Canonical(chart.ziweiToanThu),
    ziweiBacPhaiSha256: chart.ziweiBacPhaiPhiTinh ? sha256Canonical(chart.ziweiBacPhaiPhiTinh) : null,
    baziSha256: sha256Canonical(chart.bazi),
    empiricalForks: summarizeEmpiricalForks(chart.empiricalForks),
  };
}

const CASES = {
  'geo-provinces': () => {
    const p34 = listProvinces34();
    const p63 = listProvinces63();
    const hanoi = resolveLocation('Hà Nội');
    const saigon = resolveLocation('Sài Gòn');
    const mapped34 = map63To34('Bình Dương');
    const mapped63 = map34To63('TP. Hồ Chí Minh');
    return {
      caseId: 'geo-provinces',
      count34: p34.length,
      count63: p63.length,
      hanoi,
      saigon,
      map63To34BinhDuong: mapped34,
      map34To63Hcm: mapped63.map((x) => ({ code: x.code, name: x.name })),
      datasetSha256: sha256Canonical({ p34, p63 }),
    };
  },

  'cal-leap-2020': () => {
    const eph = loadEphemeris();
    const leapInfo = getLunarYearLeapInfo(2020, 'VN_UTC7');
    const solar = lunarToSolar(eph, 2020, 4, 15, true, 'VN_UTC7');
    const ed = epochDayFromCivil(solar.year, solar.month, solar.day);
    const roundtrip = solarToLunar(eph, ed, 'VN_UTC7', 'keep');
    return {
      caseId: 'cal-leap-2020',
      leapInfo,
      solar,
      roundtrip,
    };
  },

  'cal-leap-2025': () => {
    const eph = loadEphemeris();
    const leapInfo = getLunarYearLeapInfo(2025, 'VN_UTC7');
    const solar = lunarToSolar(eph, 2025, 6, 15, true, 'VN_UTC7');
    const ed = epochDayFromCivil(solar.year, solar.month, solar.day);
    const roundtrip = solarToLunar(eph, ed, 'VN_UTC7', 'keep');
    return {
      caseId: 'cal-leap-2025',
      leapInfo,
      solar,
      roundtrip,
    };
  },

  'tz-pre1975-south': () => {
    const beforeMidnight = normalizeBirthTemporal({
      year: 1968,
      month: 5,
      day: 15,
      hour: 23,
      minute: 30,
      second: 0,
      location: 'Sài Gòn',
      calendarMode: 'VN_HISTORICAL',
      leapMonthPolicy: 'split-15',
      lateZiPolicy: 'next-day',
    });
    const afterMidnight = normalizeBirthTemporal({
      year: 1968,
      month: 5,
      day: 16,
      hour: 0,
      minute: 30,
      second: 0,
      location: 'Sài Gòn',
      calendarMode: 'VN_HISTORICAL',
      leapMonthPolicy: 'split-15',
      lateZiPolicy: 'next-day',
    });
    return {
      caseId: 'tz-pre1975-south',
      beforeMidnight,
      afterMidnight,
      sha256: sha256Canonical({ beforeMidnight, afterMidnight }),
    };
  },

  'tz-late-ty-hanoi': () => {
    const civilNextDay = normalizeBirthTemporal({
      year: 2025,
      month: 2,
      day: 15,
      hour: 23,
      minute: 5,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
      timeMode: 'civil',
      lateZiPolicy: 'next-day',
    });
    const trueSolarNextDay = normalizeBirthTemporal({
      year: 2025,
      month: 2,
      day: 15,
      hour: 23,
      minute: 5,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
      timeMode: 'true-solar',
      lateZiPolicy: 'next-day',
    });
    const trueSolarCurrentDay = normalizeBirthTemporal({
      year: 2025,
      month: 2,
      day: 15,
      hour: 23,
      minute: 5,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
      timeMode: 'true-solar',
      lateZiPolicy: 'current-day',
    });
    return {
      caseId: 'tz-late-ty-hanoi',
      civilNextDay,
      trueSolarNextDay,
      trueSolarCurrentDay,
      sha256: sha256Canonical({ civilNextDay, trueSolarNextDay, trueSolarCurrentDay }),
    };
  },

  'boundary-1900': () => {
    const temporal = normalizeBirthTemporal({
      year: 1900,
      month: 1,
      day: 15,
      hour: 10,
      minute: 0,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });
    return {
      caseId: 'boundary-1900',
      summary: summarizeChart(chart),
    };
  },

  'boundary-2100': () => {
    const temporal = normalizeBirthTemporal({
      year: 2100,
      month: 12,
      day: 15,
      hour: 14,
      minute: 30,
      second: 0,
      location: 'TP. Hồ Chí Minh',
      calendarMode: 'VN_UTC7',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'female',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });
    return {
      caseId: 'boundary-2100',
      summary: summarizeChart(chart),
    };
  },

  'ziwei-3schools': () => {
    const temporal = normalizeBirthTemporal({
      year: 1992,
      month: 3,
      day: 9,
      hour: 10,
      minute: 0,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });
    return {
      caseId: 'ziwei-3schools',
      chartSha256: sha256Canonical(chart),
      empiricalForks: summarizeEmpiricalForks(chart.empiricalForks),
      namPhai: summarizeZiwei(chart.ziweiNamPhai),
      toanThu: summarizeZiwei(chart.ziweiToanThu),
      bacPhaiPhiTinh: summarizeZiwei(chart.ziweiBacPhaiPhiTinh),
    };
  },

  'bazi-pillars': () => {
    const temporal = normalizeBirthTemporal({
      year: 1992,
      month: 3,
      day: 9,
      hour: 10,
      minute: 0,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
    });
    const directBazi = castBaziChart(temporal, 'male', 2026);
    return {
      caseId: 'bazi-pillars',
      baziSha256: sha256Canonical(chart.bazi),
      directMatchesCompiled: sha256Canonical(directBazi) === sha256Canonical(chart.bazi),
      pillars: {
        year: chart.bazi.yearPillar,
        month: chart.bazi.monthPillar,
        day: chart.bazi.dayPillar,
        hour: chart.bazi.hourPillar,
      },
      dayMasterStemVi: chart.bazi.dayMasterStemVi,
      dayMasterElementVi: chart.bazi.dayMasterElementVi,
      dayMasterScoreBps: chart.bazi.dayMasterScoreBps,
      strengthClass: chart.bazi.strengthClass,
      dieuHau: chart.bazi.dieuHau,
      daiVan: chart.bazi.daiVan,
    };
  },

  'liuyao-divination': () => {
    const manual = castDivinationAtInstant({
      nowMs: 1775000000000,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
      lines: [6, 7, 8, 9, 7, 8],
    });
    const maiHoa = castDivinationAtInstant({
      nowMs: 1775000000000,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
    });
    return {
      caseId: 'liuyao-divination',
      manualSha256: sha256Canonical(manual),
      maiHoaSha256: sha256Canonical(maiHoa),
      manualHexagram: {
        method: manual.liuyao.method,
        primary: manual.liuyao.primaryHexagram,
        transformed: manual.liuyao.transformedHexagram,
        movingLines: manual.liuyao.movingLines,
      },
      maiHoaHexagram: {
        method: maiHoa.liuyao.method,
        primary: maiHoa.liuyao.primaryHexagram,
        transformed: maiHoa.liuyao.transformedHexagram,
        movingLines: maiHoa.liuyao.movingLines,
      },
    };
  },

  'trach-nhat': () => {
    const res = findAuspiciousDates({
      startDate: '2026-06-01',
      endDate: '2026-06-07',
      activity: 'khai-truong',
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
      topN: 3,
    });
    return {
      caseId: 'trach-nhat',
      sha256: res.sha256,
      canonicalSha256: sha256Canonical(res),
      totalDaysEvaluated: res.totalDaysEvaluated,
      activity: res.activity,
      topDays: res.topDays.map((d) => ({
        date: d.date,
        score: d.score,
        tierVi: d.tierVi,
        truc12: d.truc12,
        tu28: d.tu28,
        hoangDaoDay: d.hoangDaoDay,
        hoangDaoGodVi: d.hoangDaoGodVi,
      })),
    };
  },

  'hop-ban-and-solver': () => {
    const tA = normalizeBirthTemporal({
      year: 1992,
      month: 3,
      day: 9,
      hour: 10,
      minute: 0,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
    });
    const tB = normalizeBirthTemporal({
      year: 1994,
      month: 8,
      day: 18,
      hour: 15,
      minute: 20,
      second: 0,
      location: 'TP. Hồ Chí Minh',
      calendarMode: 'VN_UTC7',
    });
    const chartA = compileChartIR({ temporal: tA, gender: 'male', targetYear: 2026, includeBacPhaiPhiTinh: true });
    const chartB = compileChartIR({ temporal: tB, gender: 'female', targetYear: 2026, includeBacPhaiPhiTinh: true });
    const hopBan = evaluateHopBan(chartA, chartB, {
      silo: 'nam-phai',
      targetYear: 2026,
      labelA: 'A',
      labelB: 'B',
    });
    const scoresA = computeExpertPalaceScores(chartA.ziweiNamPhai);
    const rectState = createInitialRectificationState({
      candidateBranches: [0, 1, 2, 3],
      userAge: 34,
      maxQuestions: 5,
    });
    const nextQ = selectNextQuestion(rectState);
    return {
      caseId: 'hop-ban-and-solver',
      hopBanSha256: sha256Canonical(hopBan),
      honNhanScore: hopBan.honNhan.score,
      hopTacScore: hopBan.hopTac.score,
      chaMeConCaiScore: hopBan.chaMeConCai.score,
      scoresASha256: sha256Canonical(scoresA),
      scoresATop3: scoresA.slice(0, 3).map((x) => ({
        palaceName: x.palaceName,
        score: x.score,
        tierVi: x.tierVi,
      })),
      rectStateSha256: sha256Canonical(rectState),
      nextQuestionId: nextQ ? nextQ.questionId : null,
      expectedInfoGainMillibits: nextQ ? nextQ.expectedInfoGainMillibits : null,
    };
  },

  // --- Holdout probes for external vault ---
  'holdout-vn-cn-divergence': () => {
    const tVn = normalizeBirthTemporal({
      year: 1968,
      month: 1,
      day: 29,
      hour: 0,
      minute: 15,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_UTC7',
    });
    const tCn = normalizeBirthTemporal({
      year: 1968,
      month: 1,
      day: 29,
      hour: 0,
      minute: 15,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'CN_UTC8',
    });
    const cVn = compileChartIR({ temporal: tVn, gender: 'male', targetYear: 2026 });
    const cCn = compileChartIR({ temporal: tCn, gender: 'male', targetYear: 2026 });
    return {
      caseId: 'holdout-vn-cn-divergence',
      vn: summarizeChart(cVn),
      cn: summarizeChart(cCn),
      isLunarDivergentVnCn: tVn.uncertainty.isLunarDivergentVnCn,
    };
  },

  'holdout-migration-azimuth': () => {
    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 9,
      minute: 30,
      second: 0,
      location: 'Đà Nẵng',
      migrationDestination: 'TP. Hồ Chí Minh',
      calendarMode: 'VN_UTC7',
    });
    const chart = compileChartIR({ temporal, gender: 'female', targetYear: 2026 });
    const patterns = detectStructuredPatterns(chart.ziweiNamPhai);
    return {
      caseId: 'holdout-migration-azimuth',
      migration: temporal.migration,
      chartSummary: summarizeChart(chart),
      patternsSha256: sha256Canonical(patterns),
      patternCount: patterns.length,
    };
  },

  'holdout-rectify-step': () => {
    const init = createInitialRectificationState({
      candidateBranches: [4, 5, 6, 7],
      userAge: 42,
      maxQuestions: 6,
    });
    const q1 = selectNextQuestion(init);
    const after = q1 ? answerQuestion(init, q1.questionId, q1.question.options[0].id) : init;
    const tetDates = findAuspiciousDates({
      startDate: '2026-02-17',
      endDate: '2026-02-20',
      activity: 'xuat-hanh',
      location: 'TP. Hồ Chí Minh',
      calendarMode: 'VN_UTC7',
      topN: 2,
    });
    return {
      caseId: 'holdout-rectify-step',
      initEntropy: init.entropyMillibits,
      afterEntropy: after.entropyMillibits,
      recomputedEntropy: computeEntropyMillibits(after.candidates.map((c) => c.probMicro)),
      q1Id: q1 ? q1.questionId : null,
      afterSha256: sha256Canonical(after),
      tetDatesSha256: tetDates.sha256,
      tetTopDays: tetDates.topDays.map((d) => ({ date: d.date, score: d.score, tierVi: d.tierVi })),
    };
  },
};

function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args[0] === '--help' || args[0] === '-h') {
    console.error('Usage: node scripts/sovana-parity-probe.mjs <case-id> | --case <case-id> | --list');
    process.exit(2);
  }
  if (args[0] === '--list') {
    process.stdout.write(`${canonicalJson({ cases: Object.keys(CASES) })}\n`);
    return;
  }
  const caseId = args[0] === '--case' ? args[1] : args[0];
  const fn = CASES[caseId];
  if (!fn) {
    console.error(`Unknown probe case: ${caseId}`);
    process.exit(1);
  }
  const result = fn();
  process.stdout.write(`${canonicalJson(result)}\n`);
}

main();
