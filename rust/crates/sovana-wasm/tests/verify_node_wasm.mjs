import { createHash } from 'node:crypto';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as zlib from 'node:zlib';

import {
  MS_PER_DAY,
  canonicalJson,
  civilFromEpochDay,
  computeMigrationAzimuth,
  computeSexagenaryPillars,
  computeTrueSolarTime,
  convertLunarToSolar,
  epochDayFromCivil,
  evaluateElectionalDay,
  findAuspiciousDates,
  getLunarYearLeapInfo,
  listProvinces34,
  listProvinces63,
  loadEphemeris,
  loadGeoDataset,
  lunarToSolar,
  map34To63,
  map63To34,
  normalizeBirthTemporal,
  resolveHistoricalTimezone,
  resolveLocation,
  sha256Canonical,
  solarToLunar,
} from '../../../../packages/geo-time/dist/index.js';
import {
  analyzeZiweiMultiLayerSihua,
  castBaziChart,
  castDivinationAtInstant,
  castLiuyaoChart,
  castZiweiChart,
  compileChartIR,
  computeEmpiricalForks,
  deriveMaiHoaLines,
  detectDinhTapCuc,
  detectStructuredPatterns,
  getLuuNguyetStemIndex,
  getLuuThoiStemIndex,
} from '../../../../packages/kernel/dist/index.js';
import * as solverPkg from '../../../../packages/solver/dist/index.js';
import {
  canonicalJson as wasmCanonicalJson,
  createSovanaWasmEngine,
  sha256Canonical as wasmSha256Canonical,
} from '../loader.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const wasmBgPath = path.resolve(__dirname, '../dist/sovana_wasm_bg.wasm');

function makeRng(seed) {
  let s = seed >>> 0;
  return () => {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    return s >>> 0;
  };
}

function buildFullStackVectors(targetCount = 1200) {
  const eph = loadEphemeris();
  const geo = loadGeoDataset();
  const rng = makeRng(0x507a2026);
  const calendarModes = ['VN_UTC7', 'CN_UTC8', 'VN_HISTORICAL'];
  const leapPolicies = ['keep', 'split-15', 'next-month', 'prev-month'];
  const lateZiPolicies = ['next-day', 'current-day'];
  const genders = ['male', 'female'];
  const lineChoices = [6, 7, 8, 9];
  const vectors = [];
  const curated = [
    { year: 1968, month: 1, day: 29, hour: 0, minute: 15, location: 'Hà Nội', calendarMode: 'VN_UTC7' },
    { year: 1968, month: 1, day: 29, hour: 0, minute: 15, location: 'Hà Nội', calendarMode: 'CN_UTC8' },
    { year: 1968, month: 5, day: 15, hour: 1, minute: 15, location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL' },
    { year: 1968, month: 5, day: 15, hour: 1, minute: 15, location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
    { year: 1980, month: 8, day: 15, hour: 9, minute: 30, location: 'Đà Nẵng', migrationDestination: 'TP. Hồ Chí Minh', calendarMode: 'VN_UTC7' },
    { year: 1985, month: 3, day: 25, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'split-15' },
    { year: 1985, month: 4, day: 10, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'split-15' },
    { year: 1985, month: 4, day: 10, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'keep' },
    { year: 1992, month: 10, day: 12, hour: 23, minute: 10, location: 'Cần Thơ', lateZiPolicy: 'next-day' },
    { year: 1992, month: 10, day: 12, hour: 23, minute: 10, location: 'Cần Thơ', lateZiPolicy: 'current-day' },
    { year: 2004, month: 2, day: 4, hour: 19, minute: 50, location: 'Hải Phòng', calendarMode: 'VN_UTC7' },
    { year: 2007, month: 2, day: 17, hour: 23, minute: 45, location: 'Đà Nẵng', calendarMode: 'VN_HISTORICAL' },
  ];

  for (let i = 0; i < curated.length; i++) {
    vectors.push({
      birth: { second: 0, calendarMode: 'VN_HISTORICAL', leapMonthPolicy: 'split-15', lateZiPolicy: 'next-day', ...curated[i] },
      gender: genders[i % 2],
      targetYear: i % 2 === 0 ? 2026 : 2027,
      liuyaoMode: i % 3 === 0 ? 'manual' : i % 3 === 1 ? 'mai-hoa' : 'none',
      liuyaoLines: i % 3 === 0 ? [6, 7, 8, 9, 7, 8] : undefined,
      userAge: 28 + (i % 35),
      answerOptionIdx: i % 3,
      candidateBranches: i % 2 === 0 ? [0, 1] : [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    });
  }

  const startDay = epochDayFromCivil(1905, 1, 1);
  const endDay = epochDayFromCivil(2095, 12, 31);
  const spanDays = endDay - startDay + 1;

  for (let idx = vectors.length; idx < targetCount; idx++) {
    let ed, hour, minute, second;
    if (idx < 250) {
      const termMs = eph.solarTerms[40 + ((idx * 17) % (eph.solarTerms.length - 80))] + 25_200_000;
      const wallMs = termMs + ((idx % 5) - 2) * 180_000;
      ed = Math.floor(wallMs / MS_PER_DAY);
      const secDay = Math.floor((wallMs - ed * MS_PER_DAY) / 1000);
      hour = Math.floor(secDay / 3600);
      minute = Math.floor((secDay % 3600) / 60);
      second = secDay % 60;
    } else {
      ed = startDay + (rng() % spanDays);
      hour = rng() % 24;
      minute = rng() % 60;
      second = idx % 4 === 0 ? rng() % 60 : 0;
    }
    const c = civilFromEpochDay(ed);
    let location;
    if (idx % 5 === 0) location = geo.provincesPost2025[rng() % geo.provincesPost2025.length].id;
    else if (idx % 5 === 1) location = geo.provincesLegacy63[rng() % geo.provincesLegacy63.length].code;
    else if (idx % 11 === 0) location = geo.specialZones[rng() % geo.specialZones.length].id;
    else location = geo.districtsLegacy[rng() % geo.districtsLegacy.length].code;

    const migrationDestination = idx % 3 === 0 ? geo.provincesPost2025[rng() % geo.provincesPost2025.length].id : undefined;
    const liuyaoMode = idx % 3 === 0 ? 'manual' : idx % 3 === 1 ? 'mai-hoa' : 'none';
    const liuyaoLines = liuyaoMode === 'manual' ? Array.from({ length: 6 }, () => lineChoices[rng() % 4]) : undefined;
    const b0 = rng() % 12;
    const candidateBranches = idx % 2 === 0 ? [b0, (b0 + 1) % 12] : [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

    vectors.push({
      birth: {
        year: c.year, month: c.month, day: c.day, hour, minute, second, location,
        calendarMode: calendarModes[rng() % 3],
        leapMonthPolicy: leapPolicies[rng() % 4],
        lateZiPolicy: lateZiPolicies[rng() % 2],
        migrationDestination,
      },
      gender: genders[rng() % 2],
      targetYear: idx % 4 === 0 ? undefined : 2025 + (rng() % 4),
      liuyaoMode, liuyaoLines,
      userAge: 16 + (rng() % 60),
      answerOptionIdx: rng() % 6,
      candidateBranches,
    });
  }
  return vectors;
}

function assertShaMatch(label, tsObj, wasmJsonStr) {
  const tsSha = sha256Canonical(tsObj);
  const wasmSha = wasmSha256Canonical(wasmJsonStr);
  if (tsSha !== wasmSha) {
    throw new Error(`Node WASM lockstep mismatch for '${label}': ts=${tsSha} !== wasm=${wasmSha}`);
  }
  return tsSha;
}

function main() {
  const engine = createSovanaWasmEngine();
  const info = JSON.parse(engine.engineInfoJson());
  if (info.engine !== 'sovana-wasm' || info.runtime !== 'server-only-wasm') {
    throw new Error(`Unexpected WASM engine info: ${JSON.stringify(info)}`);
  }

  let mismatches = 0;

  // 1. Canonical JSON & SHA-256 micro-test (negative zero & RFC 8785 UTF-16 key sort: U+10000 = 0xD800 < U+E000)
  const jcsInput = { b: 1, a: -0, '\uE000': 3, '\u{10000}': 2 };
  if (
    wasmCanonicalJson(jcsInput) !== '{"a":0,"b":1,"\u{10000}":2,"\uE000":3}' ||
    wasmCanonicalJson(jcsInput) !== canonicalJson(jcsInput)
  ) {
    throw new Error(`JCS canonical mismatch in WASM: ${wasmCanonicalJson(jcsInput)}`);
  }

  // 2. Full 1,200 full-stack lockstep through Node 22 WASM
  const vectors = buildFullStackVectors(1200);
  const fullAgg = createHash('sha256');
  const psAgg = createHash('sha256');
  const t0 = performance.now();

  for (let i = 0; i < vectors.length; i++) {
    const v = vectors[i];
    const temporalJson = engine.normalizeBirthTemporal(JSON.stringify(v.birth));
    const temporal = JSON.parse(temporalJson);

    const chartJson = engine.compileChartIR(
      JSON.stringify({
        temporal,
        gender: v.gender,
        targetYear: v.targetYear,
        liuyaoLines: v.liuyaoMode === 'manual' ? v.liuyaoLines : undefined,
        castMaiHoa: v.liuyaoMode === 'mai-hoa',
      }),
    );
    const chart = JSON.parse(chartJson);

    const dagJson = engine.evaluateRulesDAG(JSON.stringify({ chart }));
    const dagReport = JSON.parse(dagJson);

    const rectInitJson = engine.createInitialRectificationState(
      JSON.stringify({
        candidateBranches: v.candidateBranches,
        userAge: v.userAge,
        maxQuestions: 5,
      }),
    );
    const rectInit = JSON.parse(rectInitJson);

    const nextPickJson = engine.selectNextQuestion(JSON.stringify({ state: rectInit }));
    const nextPick = JSON.parse(nextPickJson);
    let rectAfter = rectInit;
    let chosenOptionId = null;
    if (nextPick && nextPick.question && nextPick.question.options.length > 0) {
      const opt = nextPick.question.options[v.answerOptionIdx % nextPick.question.options.length];
      chosenOptionId = opt.id;
      rectAfter = JSON.parse(
        engine.answerQuestion(
          JSON.stringify({
            state: rectInit,
            questionId: nextPick.questionId,
            answerValue: chosenOptionId,
          }),
        ),
      );
    }

    const rectification = {
      initial: rectInit,
      selectedQuestionId: nextPick ? nextPick.questionId : null,
      expectedInfoGainMillibits: nextPick ? nextPick.expectedInfoGainMillibits : 0,
      chosenOptionId,
      updated: rectAfter,
    };

    const wasmFullSha = wasmSha256Canonical({ chart, dagReport, rectification });
    const wasmPsSha = wasmSha256Canonical({
      namPhai: JSON.parse(engine.computeExpertPalaceScores(JSON.stringify(chart.ziweiNamPhai))),
      toanThu: JSON.parse(engine.computeExpertPalaceScores(JSON.stringify(chart.ziweiToanThu))),
    });

    // Spot-check live TS directly on every 100th vector as well as aggregate root across all 1200
    if (i % 100 === 0) {
      const tsTemporal = normalizeBirthTemporal(v.birth);
      const tsChart = compileChartIR({
        temporal: tsTemporal,
        gender: v.gender,
        targetYear: v.targetYear,
        liuyaoLines: v.liuyaoMode === 'manual' ? v.liuyaoLines : undefined,
        castMaiHoa: v.liuyaoMode === 'mai-hoa',
      });
      const tsDag = solverPkg.evaluateRulesDAG(tsChart);
      const tsRectInit = solverPkg.createInitialRectificationState({
        candidateBranches: v.candidateBranches,
        userAge: v.userAge,
        maxQuestions: 5,
      });
      const tsPick = solverPkg.selectNextQuestion(tsRectInit);
      let tsRectAfter = tsRectInit;
      let tsOptId = null;
      if (tsPick && tsPick.question && tsPick.question.options.length > 0) {
        const opt = tsPick.question.options[v.answerOptionIdx % tsPick.question.options.length];
        tsOptId = opt.id;
        tsRectAfter = solverPkg.answerQuestion(tsRectInit, tsPick.questionId, tsOptId);
      }
      const tsRect = {
        initial: tsRectInit,
        selectedQuestionId: tsPick ? tsPick.questionId : null,
        expectedInfoGainMillibits: tsPick ? tsPick.expectedInfoGainMillibits : 0,
        chosenOptionId: tsOptId,
        updated: tsRectAfter,
      };
      const tsFullSha = sha256Canonical({ chart: tsChart, dagReport: tsDag, rectification: tsRect });
      if (tsFullSha !== wasmFullSha) {
        mismatches++;
        throw new Error(`Full-stack spot mismatch at index ${i}: ts=${tsFullSha} !== wasm=${wasmFullSha}`);
      }
    }

    fullAgg.update(wasmFullSha, 'ascii');
    psAgg.update(wasmPsSha, 'ascii');
  }

  const wasmElapsedMs = performance.now() - t0;
  const wasmFullRoot = fullAgg.digest('hex');
  const wasmPsRoot = psAgg.digest('hex');

  if (wasmFullRoot !== '2c234cb8a3a26a46942b3ded26f1ef001e2bf0957148e15cf82bf0c14e7f3791') {
    throw new Error(`1200 full-stack WASM aggregate SHA-256 mismatch: ${wasmFullRoot}`);
  }
  if (wasmPsRoot !== 'f64015c7f38b64afe34c84220e3ca5ce08c50494b75a219bf6cd1a9e07730c07') {
    throw new Error(`1200 palace-score WASM aggregate SHA-256 mismatch: ${wasmPsRoot}`);
  }

  // 3. Geo-time APIs vs live TS
  assertShaMatch('resolveLocation:Sài Gòn', resolveLocation('Sài Gòn'), engine.resolveLocation('"Sài Gòn"'));
  assertShaMatch('resolveLocation:coords', resolveLocation({ lat: 16.0544, lon: 108.2022 }), engine.resolveLocation('{"lat":16.0544,"lon":108.2022}'));
  assertShaMatch('map63To34:79', map63To34('79'), engine.map63To34('79'));
  assertShaMatch('map34To63:tp-ho-chi-minh', map34To63('tp-ho-chi-minh'), engine.map34To63('tp-ho-chi-minh'));
  const l2sIn = { lunarYear: 1985, lunarMonth: 2, lunarDay: 15, isLeapMonth: true, location: 'Huế' };
  assertShaMatch('convertLunarToSolar', convertLunarToSolar(l2sIn), engine.convertLunarToSolar(JSON.stringify(l2sIn)));
  const elecDayIn = { date: '2026-06-15', activity: 'khai-truong', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' };
  assertShaMatch('evaluateElectionalDay', evaluateElectionalDay(elecDayIn), engine.evaluateElectionalDay(JSON.stringify(elecDayIn)));
  const findDatesIn = {
    startDate: '2026-06-01', endDate: '2026-06-14', activity: 'khai-truong', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 5,
    personal: { natalYearStemIndex: 6, natalYearBranchIndex: 6, natalDayStemIndex: 0, natalDayBranchIndex: 2, dungThanElementVi: 'Thủy', hyThanElementVi: 'Kim', kyThanElementsVi: ['Hỏa'], menhBranchIndex: 4 },
  };
  assertShaMatch('findAuspiciousDates', findAuspiciousDates(findDatesIn), engine.findAuspiciousDates(JSON.stringify(findDatesIn)));

  // 3b. Category B Geo-time bindings vs live TS
  const eph = loadEphemeris();
  assertShaMatch('listProvinces34', listProvinces34(), engine.listProvinces34());
  assertShaMatch('listProvinces63', listProvinces63(), engine.listProvinces63());
  const tzQ = { year: 1968, month: 5, day: 15, hour: 23, minute: 30, tzZone: 'VN_SOUTH_RVN' };
  assertShaMatch('resolveHistoricalTimezone', resolveHistoricalTimezone(tzQ), engine.resolveHistoricalTimezone(JSON.stringify(tzQ)));
  const tstIn = { year: 2025, month: 2, day: 15, hour: 23, minute: 5, lon: 105.8542, utcOffsetSeconds: 25200 };
  const tsTst = computeTrueSolarTime(tstIn);
  assertShaMatch('computeTrueSolarTime', tsTst, engine.computeTrueSolarTime(JSON.stringify(tstIn)));
  assertShaMatch('solarToLunar', solarToLunar(eph, 20308, 'VN_UTC7', 'keep'), engine.solarToLunar(JSON.stringify({ epochDay: 20308, calendarMode: 'VN_UTC7', leapMonthPolicy: 'keep' })));
  assertShaMatch('lunarToSolar', lunarToSolar(eph, 2025, 6, 15, true, 'VN_UTC7'), engine.lunarToSolar(JSON.stringify({ lunarYear: 2025, lunarMonth: 6, lunarDay: 15, isLeapMonth: true, calendarMode: 'VN_UTC7' })));
  assertShaMatch('getLunarYearLeapInfo', getLunarYearLeapInfo(2025, 'VN_UTC7'), engine.getLunarYearLeapInfo(JSON.stringify({ lunarYear: 2025, calendarMode: 'VN_UTC7' })));
  assertShaMatch(
    'computeSexagenaryPillars',
    computeSexagenaryPillars(eph, tsTst.instantUnixMs, 2025, tsTst.trueSolarEpochDay, tsTst.shichenBranch, tsTst.isLateZi, 'next-day'),
    engine.computeSexagenaryPillars(JSON.stringify({ instantUnixMs: tsTst.instantUnixMs, lunarYear: 2025, trueSolarEpochDay: tsTst.trueSolarEpochDay, shichenBranch: tsTst.shichenBranch, isLateZi: tsTst.isLateZi, lateZiPolicy: 'next-day' })),
  );
  assertShaMatch(
    'computeMigrationAzimuth',
    computeMigrationAzimuth(21.0285, 105.8542, 10.7769, 106.7009),
    engine.computeMigrationAzimuth(JSON.stringify({ originLatDeg: 21.0285, originLonDeg: 105.8542, destLatDeg: 10.7769, destLonDeg: 106.7009 })),
  );

  // 4. East Kernel extras vs live TS
  const inqIn = { nowMs: Date.UTC(2026, 4, 15, 16, 30, 0), location: 'Sài Gòn', lines: [6, 7, 8, 9, 7, 8] };
  assertShaMatch('castDivinationAtInstant', castDivinationAtInstant(inqIn), engine.castDivinationAtInstant(JSON.stringify(inqIn)));

  const tCanh = normalizeBirthTemporal({ year: 1980, month: 8, day: 15, hour: 10, minute: 30, location: 'Đà Nẵng' });
  const cCanh = compileChartIR({ temporal: tCanh, gender: 'male', targetYear: 2026, includeBacPhaiPhiTinh: true });
  const mlOpts = { gengVariant: 'duong-vu-dong-am', nhamVariant: 'luong-tu-phu-vu', targetYear: 2026, inquiryDayStemIndex: 4, inquiryHourBranch: 6 };
  assertShaMatch(
    'analyzeZiweiMultiLayerSihua',
    analyzeZiweiMultiLayerSihua(cCanh.ziweiBacPhaiPhiTinh, tCanh, mlOpts),
    engine.analyzeZiweiMultiLayerSihua(JSON.stringify({ chart: cCanh.ziweiBacPhaiPhiTinh, temporal: tCanh, options: mlOpts })),
  );
  assertShaMatch(
    'detectStructuredPatterns',
    detectStructuredPatterns(cCanh.ziweiBacPhaiPhiTinh),
    engine.detectStructuredPatterns(JSON.stringify(cCanh.ziweiBacPhaiPhiTinh)),
  );
  assertShaMatch(
    'detectDinhTapCuc',
    detectDinhTapCuc(cCanh.ziweiBacPhaiPhiTinh, tCanh.lunarActive.lunarYear, { targetYear: 2026 }),
    engine.detectDinhTapCuc(JSON.stringify({ chart: cCanh.ziweiBacPhaiPhiTinh, lunarBirthYear: tCanh.lunarActive.lunarYear, targetYear: 2026 })),
  );

  // 4b. Category B East bindings vs live TS
  const tsZwNp = castZiweiChart(tCanh, 'male', 'nam-phai', 2026);
  const tsZwTt = castZiweiChart(tCanh, 'male', 'toan-thu', 2026);
  assertShaMatch('castZiweiChart:nam-phai', tsZwNp, engine.castZiweiChart(JSON.stringify({ temporal: tCanh, gender: 'male', silo: 'nam-phai', targetYear: 2026 })));
  assertShaMatch('castZiweiChart:toan-thu', tsZwTt, engine.castZiweiChart(JSON.stringify({ temporal: tCanh, gender: 'male', silo: 'toan-thu', targetYear: 2026 })));
  assertShaMatch('computeEmpiricalForks', computeEmpiricalForks(tCanh, tsZwNp, tsZwTt), engine.computeEmpiricalForks(JSON.stringify({ temporal: tCanh, namPhai: tsZwNp, toanThu: tsZwTt })));
  assertShaMatch('castBaziChart', castBaziChart(tCanh, 'male', 2026), engine.castBaziChart(JSON.stringify({ temporal: tCanh, gender: 'male', targetYear: 2026 })));
  const tsMhLines = deriveMaiHoaLines(tCanh);
  assertShaMatch('deriveMaiHoaLines', tsMhLines, engine.deriveMaiHoaLines(JSON.stringify(tCanh)));
  assertShaMatch('castLiuyaoChart', castLiuyaoChart(tCanh, tsMhLines, 'mai-hoa'), engine.castLiuyaoChart(JSON.stringify({ temporal: tCanh, lineValues: tsMhLines, method: 'mai-hoa' })));
  assertShaMatch('getLuuNguyetStemIndex', getLuuNguyetStemIndex(0, 6, { isLeapMonth: true, lunarDay: 20 }), engine.getLuuNguyetStemIndex(JSON.stringify({ yearStemIndex: 0, lunarMonth: 6, options: { isLeapMonth: true, lunarDay: 20 } })));
  assertShaMatch('getLuuThoiStemIndex', getLuuThoiStemIndex(0, 3), engine.getLuuThoiStemIndex(JSON.stringify({ dayStemIndex: 0, hourBranch: 3 })));

  // 4c. West Solar/Lunar Return smoke check via Node WASM
  const srOut = JSON.parse(engine.computeSolarReturn(JSON.stringify({
    birth: { utcIso: '1995-08-18T05:30:00Z', latitudeDeg: 21.0285, longitudeDeg: 105.8542 },
    returnYear: 2026,
  })));
  if (srOut.contractVersion !== 'west-v1' || srOut.returnKind !== 'solar_return' || srOut.sha256.length !== 64) {
    throw new Error(`Unexpected computeSolarReturn output: ${JSON.stringify(srOut)}`);
  }
  const lrOut = JSON.parse(engine.computeLunarReturn(JSON.stringify({
    birth: { utcIso: '1995-08-18T05:30:00Z', latitudeDeg: 21.0285, longitudeDeg: 105.8542 },
    afterUtcIso: '2026-06-01T00:00:00Z',
  })));
  if (lrOut.contractVersion !== 'west-v1' || lrOut.returnKind !== 'lunar_return' || lrOut.sha256.length !== 64) {
    throw new Error(`Unexpected computeLunarReturn output: ${JSON.stringify(lrOut)}`);
  }

  // 5. Solver extras: Hop Ban (all 3 silos), chart-conditioned session, invariant intersection, fractional age clamp
  const tB = normalizeBirthTemporal({ year: 2006, month: 8, day: 20, hour: 14, minute: 15, location: 'Hà Nội' });
  const cB = compileChartIR({ temporal: tB, gender: 'female', targetYear: 2026, includeBacPhaiPhiTinh: true });
  for (const silo of ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh']) {
    const hbOpts = { silo, targetYear: 2026, labelA: 'Phụ Huynh', labelB: 'Con Gái' };
    assertShaMatch(
      `evaluateHopBan:${silo}`,
      solverPkg.evaluateHopBan(cCanh, cB, hbOpts),
      engine.evaluateHopBan(JSON.stringify({ chartA: cCanh, chartB: cB, options: hbOpts })),
    );
  }

  const candCharts = [];
  for (let b = 0; b < 4; b++) {
    const t = normalizeBirthTemporal({ year: 1990, month: 6, day: 15, hour: b * 2, minute: 30, location: 'Hà Nội', calendarMode: 'VN_UTC7' });
    candCharts.push(compileChartIR({ temporal: t, gender: 'female', targetYear: 2026 }));
  }
  const sessOpts = { mode: 'EXACT_TIME', centerBranch: 2, ambiguousBranches: [0, 2, 4], userAge: 24.9 };
  const tsSess = solverPkg.createRectificationSessionFromCharts(candCharts, sessOpts);
  const wasmSessJson = engine.createRectificationSessionFromCharts(JSON.stringify({ candidateCharts: candCharts, options: sessOpts }));
  assertShaMatch('createRectificationSessionFromCharts', tsSess, wasmSessJson);

  const candReports = candCharts.map((c) => solverPkg.evaluateRulesDAG(c));
  const tsInv = solverPkg.computeInvariantIntersection(candReports, candCharts[0].bazi, tsSess.state);
  const wasmInvJson = engine.computeInvariantIntersection(
    JSON.stringify({ candidateReports: candReports, bazi: candCharts[0].bazi, state: tsSess.state }),
  );
  assertShaMatch('computeInvariantIntersection', tsInv, wasmInvJson);

  const wasmBuf = fs.readFileSync(wasmBgPath);
  const wasmGzip = zlib.gzipSync(wasmBuf, { level: 9 });

  console.log(
    JSON.stringify(
      {
        engineInfo: info,
        fullStackVectors: vectors.length,
        fullStackAggSha256: wasmFullRoot,
        palaceScoreAggSha256: wasmPsRoot,
        wasmElapsedMs: Math.round(wasmElapsedMs * 100) / 100,
        wasmMsPerVector: Math.round((wasmElapsedMs / vectors.length) * 10000) / 10000,
        wasmRawBytes: wasmBuf.byteLength,
        wasmGzipBytes: wasmGzip.byteLength,
        mismatches,
      },
      null,
      2,
    ),
  );
}

main();
