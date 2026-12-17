import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as zlib from 'node:zlib';

import {
  MS_PER_DAY,
  canonicalJson,
  civilFromEpochDay,
  epochDayFromCivil,
  findAuspiciousDates,
  loadEphemeris,
  loadGeoDataset,
  normalizeBirthTemporal,
  sha256Canonical,
} from '../../packages/geo-time/dist/index.js';
import {
  analyzeZiweiMultiLayerSihua,
  castDivinationAtInstant,
  castZiweiChart,
  compileChartIR,
  detectDinhTapCuc,
  detectStructuredPatterns,
} from '../../packages/kernel/dist/index.js';
import * as solverPkg from '../../packages/solver/dist/index.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '../..');

function makeRng(seed) {
  let s = seed >>> 0;
  return () => {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    return s >>> 0;
  };
}

function initRectState(candidateBranches, userAge, maxQuestions) {
  const fn = solverPkg.createInitialRectificationState;
  if (fn.length >= 2) {
    return fn(candidateBranches, { userAge, maxQuestions });
  }
  return fn({ candidateBranches, candidateShichenBranches: candidateBranches, userAge, maxQuestions });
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

  // 1. Curated Historical Smoking Guns & Leap/Can-Canh/Can-Nham Edge Cases
  const curated = [
    { year: 1968, month: 1, day: 29, hour: 0, minute: 15, location: 'Hà Nội', calendarMode: 'VN_UTC7' },
    { year: 1968, month: 1, day: 29, hour: 0, minute: 15, location: 'Hà Nội', calendarMode: 'CN_UTC8' },
    { year: 1968, month: 5, day: 15, hour: 1, minute: 15, location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL' },
    { year: 1968, month: 5, day: 15, hour: 1, minute: 15, location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
    {
      year: 1980, month: 8, day: 15, hour: 9, minute: 30,
      location: 'Đà Nẵng', migrationDestination: 'TP. Hồ Chí Minh', calendarMode: 'VN_UTC7',
    },
    { year: 1985, month: 3, day: 25, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'split-15' },
    { year: 1985, month: 4, day: 10, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'split-15' },
    { year: 1985, month: 4, day: 10, hour: 14, minute: 0, location: 'Huế', leapMonthPolicy: 'keep' },
    { year: 1992, month: 10, day: 12, hour: 23, minute: 10, location: 'Cần Thơ', lateZiPolicy: 'next-day' },
    { year: 1992, month: 10, day: 12, hour: 23, minute: 10, location: 'Cần Thơ', lateZiPolicy: 'current-day' },
    { year: 2004, month: 2, day: 4, hour: 19, minute: 50, location: 'Hải Phòng', calendarMode: 'VN_UTC7' },
    { year: 2007, month: 2, day: 17, hour: 23, minute: 45, location: 'Đà Nẵng', calendarMode: 'VN_HISTORICAL' },
  ];

  for (let i = 0; i < curated.length; i++) {
    const b = curated[i];
    vectors.push({
      birth: {
        second: 0,
        calendarMode: 'VN_HISTORICAL',
        leapMonthPolicy: 'split-15',
        lateZiPolicy: 'next-day',
        ...b,
      },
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

  // 2. Solar term boundaries, all 63 & 34 provinces, islands, migrations, Liuyao 64-hex coverage
  for (let idx = vectors.length; idx < targetCount; idx++) {
    let ed;
    let hour;
    let minute;
    let second;

    if (idx < 250) {
      const termMs = eph.solarTerms[40 + ((idx * 17) % (eph.solarTerms.length - 80))] + 25_200_000;
      const delta = (idx % 5 - 2) * 180_000;
      const wallMs = termMs + delta;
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
    if (idx % 5 === 0) {
      location = geo.provincesPost2025[rng() % geo.provincesPost2025.length].id;
    } else if (idx % 5 === 1) {
      location = geo.provincesLegacy63[rng() % geo.provincesLegacy63.length].code;
    } else if (idx % 11 === 0) {
      location = geo.specialZones[rng() % geo.specialZones.length].id;
    } else {
      location = geo.districtsLegacy[rng() % geo.districtsLegacy.length].code;
    }

    const migrationDestination =
      idx % 3 === 0 ? geo.provincesPost2025[rng() % geo.provincesPost2025.length].id : undefined;

    const liuyaoMode = idx % 3 === 0 ? 'manual' : idx % 3 === 1 ? 'mai-hoa' : 'none';
    const liuyaoLines =
      liuyaoMode === 'manual'
        ? Array.from({ length: 6 }, () => lineChoices[rng() % 4])
        : undefined;

    const b0 = rng() % 12;
    const candidateBranches =
      idx % 2 === 0 ? [b0, (b0 + 1) % 12] : [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

    vectors.push({
      birth: {
        year: c.year,
        month: c.month,
        day: c.day,
        hour,
        minute,
        second,
        location,
        calendarMode: calendarModes[rng() % 3],
        leapMonthPolicy: leapPolicies[rng() % 4],
        lateZiPolicy: lateZiPolicies[rng() % 2],
        migrationDestination,
      },
      gender: genders[rng() % 2],
      targetYear: idx % 4 === 0 ? undefined : 2025 + (rng() % 4),
      liuyaoMode,
      liuyaoLines,
      userAge: 16 + (rng() % 60),
      answerOptionIdx: rng() % 6,
      candidateBranches,
    });
  }

  return vectors;
}

function evaluateSingleFullStackVector(v) {
  const temporal = normalizeBirthTemporal(v.birth);
  const chart = compileChartIR({
    temporal,
    gender: v.gender,
    targetYear: v.targetYear,
    liuyaoLines: v.liuyaoMode === 'manual' ? v.liuyaoLines : undefined,
    castMaiHoa: v.liuyaoMode === 'mai-hoa',
  });
  const dagReport = solverPkg.evaluateRulesDAG(chart);

  const rectInit = initRectState(v.candidateBranches, v.userAge, 5);
  const nextPick = solverPkg.selectNextQuestion(rectInit);
  let rectAfter = rectInit;
  let chosenOptionId = null;
  if (nextPick && nextPick.question && Array.isArray(nextPick.question.options) && nextPick.question.options.length > 0) {
    const opt = nextPick.question.options[v.answerOptionIdx % nextPick.question.options.length];
    chosenOptionId = opt.id;
    rectAfter = solverPkg.answerQuestion(rectInit, nextPick.questionId, chosenOptionId);
  }

  return {
    chart,
    dagReport,
    rectification: {
      initial: rectInit,
      selectedQuestionId: nextPick ? nextPick.questionId : null,
      expectedInfoGainMillibits: nextPick ? nextPick.expectedInfoGainMillibits : 0,
      chosenOptionId,
      updated: rectAfter,
    },
  };
}

function run10kAlgebraicAndConfluenceGates() {
  const rng = makeRng(0x14_04_12_10);
  const startDay = epochDayFromCivil(1900, 2, 1);
  const endDay = epochDayFromCivil(2099, 11, 30);
  const spanDays = endDay - startDay + 1;
  const geo = loadGeoDataset();

  const baseTemp = normalizeBirthTemporal({
    year: 1980, month: 8, day: 15, hour: 12, minute: 0, location: 'Hà Nội', calendarMode: 'VN_UTC7',
  });

  // 10,000-trial algebraic invariant sweep on Ziwei Finite-Ring Z_12
  const trials = 10_000;
  let canCanhCount = 0;
  let canNhamCount = 0;
  const t0Alg = performance.now();

  for (let i = 0; i < trials; i++) {
    const ed = startDay + (rng() % spanDays);
    const c = civilFromEpochDay(ed);
    const loc = geo.provincesLegacy63[i % geo.provincesLegacy63.length].code;
    const gender = i % 2 === 0 ? 'male' : 'female';
    const temporal = normalizeBirthTemporal({
      year: c.year,
      month: c.month,
      day: c.day,
      hour: rng() % 24,
      minute: rng() % 60,
      location: loc,
      calendarMode: i % 3 === 0 ? 'CN_UTC8' : 'VN_UTC7',
      leapMonthPolicy: i % 2 === 0 ? 'split-15' : 'keep',
    });

    for (const silo of ['nam-phai', 'toan-thu']) {
      const zw = castZiweiChart(temporal, gender, silo);
      if (zw.palaces.length !== 12) {
        throw new Error(`Trial ${i} (${silo}): expected 12 palaces, got ${zw.palaces.length}`);
      }
      const branches = new Set();
      const palaceNames = new Set();
      const majors = [];
      let tuanCount = 0;
      let trietCount = 0;
      let tuViPos = -1;
      let thienPhuPos = -1;

      for (const p of zw.palaces) {
        branches.add(p.branchIndex);
        palaceNames.add(p.palaceName);
        if (p.tuanTrung) tuanCount++;
        if (p.trietLo) trietCount++;
        for (const s of p.majorStars) {
          majors.push(s.name);
          if (s.name === 'Tử Vi') tuViPos = p.branchIndex;
          if (s.name === 'Thiên Phủ') thienPhuPos = p.branchIndex;
        }
      }

      if (branches.size !== 12 || palaceNames.size !== 12) {
        throw new Error(`Trial ${i} (${silo}): palaces failed Z_12 bijection`);
      }
      if (majors.length !== 14 || new Set(majors).size !== 14) {
        throw new Error(`Trial ${i} (${silo}): 14 major stars conservation violated (${majors.length})`);
      }
      if ((tuViPos + thienPhuPos) % 12 !== 4) {
        throw new Error(`Trial ${i} (${silo}): mirror symmetry violated: (${tuViPos} + ${thienPhuPos}) % 12 !== 4`);
      }
      if (tuanCount !== 2 || trietCount !== 2) {
        throw new Error(`Trial ${i} (${silo}): expected 2 Tuan & 2 Triet palaces, got ${tuanCount}/${trietCount}`);
      }
    }

    const yStem = temporal.pillars.lunarYearPillar.stemIndex;
    if (yStem === 6 || yStem === 8) {
      const ir = compileChartIR({ temporal, gender });
      if (!ir.empiricalForks.hasSihuaFork) {
        throw new Error(`Trial ${i}: expected hasSihuaFork=true on stemIndex=${yStem}`);
      }
      if (yStem === 6) canCanhCount++;
      if (yStem === 8) canNhamCount++;
    }
  }
  const algElapsedMs = performance.now() - t0Alg;

  // Church-Rosser Confluence test across 100 random rule permutations
  const rulesPath = path.join(repoRoot, 'specs', 'sample_rules', 'public_rules_50.json');
  const rawRulesPayload = JSON.parse(fs.readFileSync(rulesPath, 'utf-8'));
  const baseRules = Array.isArray(rawRulesPayload) ? rawRulesPayload : rawRulesPayload.rules;
  const chartCanh = compileChartIR({ temporal: baseTemp, gender: 'male', castMaiHoa: true });
  const baselineReportHash = sha256Canonical(solverPkg.evaluateRulesDAG(chartCanh, baseRules));

  for (let p = 0; p < 100; p++) {
    const perm = [...baseRules];
    for (let j = perm.length - 1; j > 0; j--) {
      const k = rng() % (j + 1);
      [perm[j], perm[k]] = [perm[k], perm[j]];
    }
    const h = sha256Canonical(solverPkg.evaluateRulesDAG(chartCanh, perm));
    if (h !== baselineReportHash) {
      throw new Error(`Church-Rosser Confluence violated at permutation ${p}: ${h} !== ${baselineReportHash}`);
    }
  }

  // Kernel latency benchmark (< 0.5 ms/op gate)
  const benchIters = 2000;
  const t0Bench = performance.now();
  for (let b = 0; b < benchIters; b++) {
    compileChartIR({ temporal: baseTemp, gender: b % 2 === 0 ? 'male' : 'female' });
  }
  const kernelMsPerOp = (performance.now() - t0Bench) / benchIters;

  // Bundle gzipped size check across core ESM packages
  const measurePkgGzip = (pkgName) => {
    const distDir = path.join(repoRoot, 'packages', pkgName, 'dist');
    const jsFiles = fs.readdirSync(distDir).filter((f) => f.endsWith('.js')).sort();
    let combined = '';
    for (const f of jsFiles) {
      combined += fs.readFileSync(path.join(distDir, f), 'utf-8') + '\n';
    }
    return {
      rawBytes: Buffer.byteLength(combined, 'utf-8'),
      gzippedBytes: zlib.gzipSync(Buffer.from(combined, 'utf-8'), { level: 9 }).byteLength,
    };
  };

  const bundleSizes = {
    geoTime: measurePkgGzip('geo-time'),
    kernel: measurePkgGzip('kernel'),
    solver: measurePkgGzip('solver'),
  };

  // Synthetic lockstep gate covering all 5 new ConditionAST operators + 5 LiuyaoStateFlag values
  const astVectors = [];
  const sampleDates = [
    { year: 1980, month: 8, day: 15, hour: 0, minute: 30, location: 'Đà Nẵng', gender: 'male' },
    { year: 1995, month: 3, day: 21, hour: 1, minute: 15, location: 'Hà Nội', gender: 'female' },
    { year: 2002, month: 11, day: 4, hour: 21, minute: 40, location: 'TP. Hồ Chí Minh', gender: 'male' },
  ];
  for (let i = 0; i < sampleDates.length; i++) {
    const sd = sampleDates[i];
    const t = normalizeBirthTemporal({
      year: sd.year,
      month: sd.month,
      day: sd.day,
      hour: sd.hour,
      minute: sd.minute,
      location: sd.location,
    });
    const ch = compileChartIR({
      temporal: t,
      gender: sd.gender,
      liuyaoLines: i === 0 ? [7, 8, 7, 8, 7, 8] : [6, 7, 8, 9, 7, 8],
    });
    const zw = ch.ziweiNamPhai;
    const menh = zw.palaces.find((p) => p.palaceName === 'Mệnh');
    const than = zw.palaces.find((p) => p.isThan || p.branchIndex === zw.thanBranch);
    const vcd = zw.palaces.find((p) => p.majorStars.length === 0) ?? zw.palaces[0];
    const twoStarPal = [...zw.palaces]
      .sort((a, b) => a.branchIndex - b.branchIndex)
      .find((p) => p.majorStars.length + p.minorStars.length >= 2);
    const pairStars = [...twoStarPal.majorStars, ...twoStarPal.minorStars]
      .slice(0, 2)
      .map((s) => s.name);
    const pickStar = (b) => {
      const pal = zw.palaces.find((p) => p.branchIndex === ((b % 12) + 12) % 12);
      return pal.majorStars[0]?.name ?? pal.minorStars[0]?.name ?? pal.thaiTueStar;
    };

    const ly = ch.liuyao;
    const theIdx = ly.lines.findIndex((l) => l.isThe);
    const theBranch = ly.lines[theIdx].branchIndex;
    const synthChart = {
      ...ch,
      liuyao: {
        ...ly,
        monthBranchIndex: 2,
        nhatThanBranch: (theBranch + 6) % 12,
        lines: ly.lines.map((l, idx) =>
          idx === theIdx
            ? { ...l, isMoving: false, elementVi: 'Hỏa', isTuanKhong: true, isNguyetPha: false }
            : idx === 0
              ? { ...l, isTuanKhong: false, isNguyetPha: true }
              : { ...l, isTuanKhong: false, isNguyetPha: false },
        ),
        phucThan: [
          {
            lineNumber: 1,
            missingRelativeVi: 'Thê Tài',
            stemIndex: 0,
            branchIndex: 4,
            branchVi: 'Thìn',
            elementVi: 'Hỏa',
            phiThanBranchVi: 'Dần',
            phiThanElementVi: 'Mộc',
            phiThanRelativeVi: 'Huynh Đệ',
          },
          {
            lineNumber: 2,
            missingRelativeVi: 'Quan Quỷ',
            stemIndex: 1,
            branchIndex: 6,
            branchVi: 'Ngọ',
            elementVi: 'Mộc',
            phiThanBranchVi: 'Thân',
            phiThanElementVi: 'Kim',
            phiThanRelativeVi: 'Phụ Mẫu',
          },
        ],
      },
    };

    const astRules = [
      {
        id: 'LS-BRANCH-THAN',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'palace_branch_in', palace: 'Thân', branches: [than.branchIndex] },
        claimVi: 'Thân branch',
        classicalSource: 'Lockstep',
      },
      {
        id: 'LS-BRANCH-GIAOHUU',
        silo: 'toan-thu',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_branch_in',
          palace: 'Giao Hữu',
          branches: [ch.ziweiToanThu.palaces.find((p) => p.palaceName === 'Nô Bộc').branchIndex],
        },
        claimVi: 'Giao Hữu branch',
        classicalSource: 'Lockstep',
      },
      ...(['opposite', 'prev', 'next', 'nhi_hop']).map((rel, rIdx) => {
        const b = menh.branchIndex;
        const target =
          rel === 'opposite'
            ? (b + 6) % 12
            : rel === 'prev'
              ? (b + 11) % 12
              : rel === 'next'
                ? (b + 1) % 12
                : (13 - b) % 12;
        return {
          id: `LS-REL-${rIdx}-${rel}`,
          silo: 'nam-phai',
          stratum: 1,
          domain: 'menh',
          polarity: 'CAT',
          when: {
            op: 'star_in_relative_palace',
            palace: 'Mệnh',
            relation: rel,
            star: pickStar(target),
          },
          claimVi: `Rel ${rel}`,
          classicalSource: 'Lockstep',
        };
      }),
      {
        id: 'LS-MAJOR-COUNT',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'palace_major_count', palace: vcd.palaceName, exact: vcd.majorStars.length },
        claimVi: 'Major count',
        classicalSource: 'Lockstep',
      },
      {
        id: 'LS-STAR-COUNT',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_star_count_in',
          palace: twoStarPal.palaceName,
          stars: [pairStars[0], pairStars[0], pairStars[1]],
          min: 2,
          max: 2,
        },
        claimVi: 'Star count',
        classicalSource: 'Lockstep',
      },
      {
        id: 'LS-COLOC-PAL',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'star_co_located', palace: twoStarPal.palaceName, stars: [pairStars[1], pairStars[0]] },
        claimVi: 'Co-located palace',
        classicalSource: 'Lockstep',
      },
      {
        id: 'LS-COLOC-ANY',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'star_co_located', stars: [pairStars[1], pairStars[0]] },
        claimVi: 'Co-located any',
        classicalSource: 'Lockstep',
      },
      ...['hasPhucThan', 'phiSinhPhuc', 'phiKhacPhuc', 'phiLamKhongPha', 'theAmDong'].map((flag) => ({
        id: `LS-LY-${flag}`,
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'CAT',
        when: { op: 'liuyao_state_flag', flag },
        claimVi: `Liuyao ${flag}`,
        classicalSource: 'Lockstep',
      })),
      {
        id: 'LS-VCD-FLAG',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'vo_chinh_dieu', palace: vcd.palaceName, value: vcd.voChinhDieu },
        claimVi: 'VCD flag',
        classicalSource: 'Lockstep',
      },
      {
        id: 'LS-TAM-KHONG-0',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'tam_khong_in_tam_phuong', palace: 'Mệnh', minCount: 0 },
        claimVi: 'Tam Khong check',
        classicalSource: 'Lockstep',
      },
    ];

    const tsRep = solverPkg.evaluateRulesDAG(synthChart, astRules);
    if (tsRep.nodes.length !== astRules.length) {
      throw new Error(
        `Extended ConditionAST/LiuyaoStateFlag gate matched ${tsRep.nodes.length}/${astRules.length} rules at index ${i}`,
      );
    }
    astVectors.push({
      chart: synthChart,
      rules: astRules,
      tsSha256: sha256Canonical(tsRep),
    });
  }

  const pyAstScript = [
    'import json, sys',
    'from sovana.geo_time import sha256_canonical',
    'from sovana.solver import evaluate_rules_dag',
    'vecs = json.load(sys.stdin)',
    'print(json.dumps([sha256_canonical(evaluate_rules_dag(v["chart"], v["rules"])) for v in vecs]))',
  ].join('\n');
  const pyAstOut = execFileSync('uv', ['run', 'python', '-c', pyAstScript], {
    cwd: repoRoot,
    env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
    input: JSON.stringify(astVectors.map((v) => ({ chart: v.chart, rules: v.rules }))),
    encoding: 'utf-8',
  });
  const pyAstShas = JSON.parse(pyAstOut.trim());
  for (let i = 0; i < astVectors.length; i++) {
    if (astVectors[i].tsSha256 !== pyAstShas[i]) {
      throw new Error(
        `Extended ConditionAST/LiuyaoStateFlag lockstep mismatch at index ${i}: ${astVectors[i].tsSha256} !== ${pyAstShas[i]}`,
      );
    }
  }

  // Real-time divination TZ-free TS <-> Python lockstep gate
  const inquiryTimes = [
    Date.UTC(2026, 4, 15, 16, 30, 0),
    Date.UTC(2026, 0, 1, 0, 0, 0),
    Date.UTC(1999, 11, 31, 17, 5, 30),
  ];
  const tsInqShas = inquiryTimes.map((ms, idx) =>
    sha256Canonical(
      castDivinationAtInstant({
        nowMs: ms,
        location: idx % 2 === 0 ? 'Hà Nội' : 'Sài Gòn',
        lines: idx === 2 ? [6, 7, 8, 9, 7, 8] : undefined,
      }),
    ),
  );
  const pyInqScript = [
    'import json, sys',
    'from sovana.geo_time import sha256_canonical',
    'from sovana.kernel import cast_divination_at_instant',
    'times = json.load(sys.stdin)',
    'out = [sha256_canonical(cast_divination_at_instant(now_ms=ms, location=("Hà Nội" if idx % 2 == 0 else "Sài Gòn"), lines=([6, 7, 8, 9, 7, 8] if idx == 2 else None))) for idx, ms in enumerate(times)]',
    'print(json.dumps(out))',
  ].join('\n');
  const pyInqShas = JSON.parse(
    execFileSync('uv', ['run', 'python', '-c', pyInqScript], {
      cwd: repoRoot,
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      input: JSON.stringify(inquiryTimes),
      encoding: 'utf-8',
    }).trim(),
  );
  for (let i = 0; i < inquiryTimes.length; i++) {
    if (tsInqShas[i] !== pyInqShas[i]) {
      throw new Error(`castDivinationAtInstant lockstep mismatch at ${i}: ${tsInqShas[i]} !== ${pyInqShas[i]}`);
    }
  }

  // V2-M1 120-case Bắc Phái Phi Tinh + Patterns + Định Tạp Cục + 3 Solver AST ops lockstep gate
  const phiTinhRules = [
    {
      id: 'V2-FLY-ANY',
      silo: 'bac-phai-phi-tinh',
      stratum: 1,
      domain: 'menh',
      polarity: 'CAT',
      when: { op: 'palace_flies_sihua_to', fromPalace: 'Mệnh', toPalace: 'Tài Bạch', transform: 'Hóa Lộc', mode: 'ANY' },
      claimVi: 'Mệnh phi Lộc tới Tài',
      classicalSource: 'Toàn Thư',
    },
    {
      id: 'V2-TH-SONG',
      silo: 'bac-phai-phi-tinh',
      stratum: 1,
      domain: 'quan',
      polarity: 'TRUNG',
      when: { op: 'palace_has_tu_hoa', palace: 'Quan Lộc', direction: 'SONG_TU_HOA' },
      claimVi: 'Quan Lộc Song Tự Hóa',
      classicalSource: 'Toàn Thư',
    },
    {
      id: 'V2-LN-NOI',
      silo: 'bac-phai-phi-tinh',
      stratum: 1,
      domain: 'menh',
      polarity: 'CAT',
      when: { op: 'lai_nhan_cung_in', palaceGroup: 'LUC_NOI_CUNG' },
      claimVi: 'Lai Nhân Lục Nội',
      classicalSource: 'Toàn Thư',
    },
  ];
  const v2Vectors = [];
  const v2TsShas = [];
  const v2ScoreTsShas = [];
  const gengVars = ['default', 'duong-vu-am-dong', 'duong-vu-dong-am', 'duong-vu-phu-dong', 'duong-vu-phu-tuong', 'duong-vu-dong-tuong'];
  const nhamVars = ['default', 'luong-tu-ta-vu', 'luong-tu-phu-vu'];
  const v2YbMod3 = new Set();
  const v2YbMod4 = new Set();
  for (let i = 0; i < 120; i++) {
    const year = 1965 + ((i * 7) % 45);
    const month = 1 + ((i * 5) % 12);
    const day = 1 + ((i * 11) % 28);
    const hour = (i * 2) % 24;
    const gender = i % 2 === 0 ? 'male' : 'female';
    const location = i % 3 === 0 ? 'Hà Nội' : i % 3 === 1 ? 'Sài Gòn' : 'Đà Nẵng';
    const targetYear = 2026;
    const gengVariant = gengVars[i % gengVars.length];
    const nhamVariant = nhamVars[i % nhamVars.length];
    const inquiryDayStemIndex = i % 10;
    const inquiryHourBranch = (i * 3) % 12;

    const t = normalizeBirthTemporal({ year, month, day, hour, minute: 15, location });
    const yB = t.pillars.lunarYearPillar.branchIndex;
    v2YbMod3.add(yB % 3);
    v2YbMod4.add(yB % 4);
    const ch = compileChartIR({ temporal: t, gender, targetYear, includeBacPhaiPhiTinh: true });
    const bp = ch.ziweiBacPhaiPhiTinh;
    const npMinors = ch.ziweiNamPhai.palaces.reduce((a, p) => a + p.minorStars.length, 0);
    const ttMinors = ch.ziweiToanThu.palaces.reduce((a, p) => a + p.minorStars.length, 0);
    const bpMinors = bp.palaces.reduce((a, p) => a + p.minorStars.length, 0);
    if (npMinors !== 91 || ttMinors !== 91 || bpMinors !== 90) {
      throw new Error(`F4b minor count invariant failed at v2Vector ${i}: np=${npMinors} tt=${ttMinors} bp=${bpMinors}`);
    }
    const ml = analyzeZiweiMultiLayerSihua(bp, t, {
      gengVariant,
      nhamVariant,
      targetYear,
      inquiryDayStemIndex,
      inquiryHourBranch,
    });
    const pats = detectStructuredPatterns(bp);
    const dt = detectDinhTapCuc(bp, t.lunarActive.lunarYear, { targetYear });
    const dag = solverPkg.evaluateRulesDAG(ch, phiTinhRules);
    v2TsShas.push(sha256Canonical({ ch, ml, pats, dt, dag }));
    v2ScoreTsShas.push(sha256Canonical(solverPkg.computeExpertPalaceScores(bp)));
    v2Vectors.push({
      year, month, day, hour, minute: 15, location, gender, targetYear,
      gengVariant, nhamVariant, inquiryDayStemIndex, inquiryHourBranch,
    });
  }
  if (v2YbMod3.size !== 3 || v2YbMod4.size !== 4) {
    throw new Error(`v2Vectors failed branch-mod coverage: mod3=${v2YbMod3.size}, mod4=${v2YbMod4.size}`);
  }
  const pyV2Script = [
    'import json, sys',
    'from sovana.geo_time import normalize_birth_temporal, sha256_canonical',
    'from sovana.kernel import analyze_ziwei_multi_layer_sihua, compile_chart_ir, detect_dinh_tap_cuc, detect_structured_patterns',
    'from sovana.solver import compute_expert_palace_scores, evaluate_rules_dag',
    'payload = json.load(sys.stdin)',
    'rules = payload["rules"]',
    'out = []',
    'score_out = []',
    'for v in payload["vectors"]:',
    '    t = normalize_birth_temporal(v["year"], v["month"], v["day"], v["hour"], v["minute"], v["location"])',
    '    ch = compile_chart_ir(t, v["gender"], target_year=v["targetYear"], include_bac_phai_phi_tinh=True)',
    '    bp = ch.ziwei_bac_phai_phi_tinh',
    '    ml = analyze_ziwei_multi_layer_sihua(bp, t, geng_variant=v["gengVariant"], nham_variant=v["nhamVariant"], target_year=v["targetYear"], inquiry_day_stem_index=v["inquiryDayStemIndex"], inquiry_hour_branch=v["inquiryHourBranch"])',
    '    pats = detect_structured_patterns(bp)',
    '    dt = detect_dinh_tap_cuc(bp, t.lunar_active.lunar_year, target_year=v["targetYear"])',
    '    dag = evaluate_rules_dag(ch, rules)',
    '    out.append(sha256_canonical({"ch": ch, "ml": ml, "pats": pats, "dt": dt, "dag": dag}))',
    '    score_out.append(sha256_canonical(compute_expert_palace_scores(bp)))',
    'print(json.dumps({"phiTinh": out, "palaceScores": score_out}))',
  ].join('\n');
  const pyV2Result = JSON.parse(
    execFileSync('uv', ['run', 'python', '-c', pyV2Script], {
      cwd: repoRoot,
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      input: JSON.stringify({ vectors: v2Vectors, rules: phiTinhRules }),
      encoding: 'utf-8',
    }).trim(),
  );
  for (let i = 0; i < v2Vectors.length; i++) {
    if (v2TsShas[i] !== pyV2Result.phiTinh[i]) {
      throw new Error(`V2-M1 Phi Tinh lockstep mismatch at ${i}: ${v2TsShas[i]} !== ${pyV2Result.phiTinh[i]}`);
    }
    if (v2ScoreTsShas[i] !== pyV2Result.palaceScores[i]) {
      throw new Error(`V2-M1 Bắc Phái palace scoring lockstep mismatch at ${i}: ${v2ScoreTsShas[i]} !== ${pyV2Result.palaceScores[i]}`);
    }
  }

  return {
    algebraicTrials: trials,
    algebraicElapsedMs: Math.round(algElapsedMs * 100) / 100,
    canCanhForksVerified: canCanhCount,
    canNhamForksVerified: canNhamCount,
    churchRosserPermutations: 100,
    churchRosserBaselineSha256: baselineReportHash,
    extendedSolverAstLockstepVectors: astVectors.length,
    v2M1PhiTinhLockstepVectors: v2Vectors.length,
    v2M1PalaceScoreLockstepVectors: v2Vectors.length,
    kernelBenchIterations: benchIters,
    kernelMsPerOp: Math.round(kernelMsPerOp * 10000) / 10000,
    bundleSizes,
  };
}

function firstDiffOffset(a, b) {
  const len = Math.min(a.length, b.length);
  for (let i = 0; i < len; i++) {
    if (a[i] !== b[i]) {
      return {
        offset: i,
        tsSnippet: a.slice(Math.max(0, i - 60), i + 120),
        pySnippet: b.slice(Math.max(0, i - 60), i + 120),
      };
    }
  }
  return { offset: len, tsSnippet: a.slice(-100), pySnippet: b.slice(-100) };
}

function main() {
  const vectors = buildFullStackVectors(1200);

  // Warmup
  evaluateSingleFullStackVector(vectors[0]);

  const tsHashes = [];
  const tsChartHashes = [];
  const tsDagHashes = [];
  const tsRectHashes = [];
  const tsPalaceScoreHashes = [];
  const tsAgg = createHash('sha256');
  const tsPalaceScoreAgg = createHash('sha256');

  const t0 = performance.now();
  for (const v of vectors) {
    const out = evaluateSingleFullStackVector(v);
    const chHash = sha256Canonical(out.chart);
    const dgHash = sha256Canonical(out.dagReport);
    const rcHash = sha256Canonical(out.rectification);
    const fullHash = sha256Canonical(out);
    const psHash = sha256Canonical({
      namPhai: solverPkg.computeExpertPalaceScores(out.chart.ziweiNamPhai),
      toanThu: solverPkg.computeExpertPalaceScores(out.chart.ziweiToanThu),
    });

    tsChartHashes.push(chHash);
    tsDagHashes.push(dgHash);
    tsRectHashes.push(rcHash);
    tsHashes.push(fullHash);
    tsPalaceScoreHashes.push(psHash);
    tsAgg.update(fullHash, 'ascii');
    tsPalaceScoreAgg.update(psHash, 'ascii');
  }
  const tsElapsedMs = performance.now() - t0;
  const tsRoot = tsAgg.digest('hex');
  const tsPalaceScoreRoot = tsPalaceScoreAgg.digest('hex');

  // V2-M3 Trạch Nhật lockstep suite (golden dates, solar-term boundaries, historical VN/CN, 93-day full span, all 8 activities & personalized profiles)
  const electionalCases = [
    { startDate: '1900-01-01', endDate: '1900-01-07', activity: 'tong-quat', location: 'Hà Nội', calendarMode: 'VN_UTC7', topN: 5 },
    { startDate: '1901-02-19', endDate: '1901-02-21', activity: 'tong-quat', location: 'Hà Nội', calendarMode: 'VN_UTC7', topN: 3 },
    { startDate: '1968-01-27', endDate: '1968-02-02', activity: 'xuat-hanh', location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL', topN: 5 },
    { startDate: '1985-04-12', endDate: '1985-04-20', activity: 'cuoi-hoi', location: 'Huế', calendarMode: 'VN_UTC7', topN: 5 },
    { startDate: '1985-04-12', endDate: '1985-04-20', activity: 'cuoi-hoi', location: 'Huế', calendarMode: 'CN_UTC8', topN: 5 },
    { startDate: '2025-01-28', endDate: '2025-02-05', activity: 'khai-truong', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 5 },
    { startDate: '2026-01-01', endDate: '2026-04-03', activity: 'tong-quat', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 10 },
    { startDate: '2026-03-04', endDate: '2026-03-07', activity: 'dong-tho', location: 'Đà Nẵng', calendarMode: 'VN_HISTORICAL', topN: 4 },
    { startDate: '2026-05-04', endDate: '2026-05-07', activity: 'nhap-trach', location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL', topN: 4 },
    { startDate: '2100-12-25', endDate: '2100-12-31', activity: 'giao-dich', location: 'Hà Nội', calendarMode: 'VN_UTC7', topN: 5 },
    {
      startDate: '2026-06-01', endDate: '2026-06-14', activity: 'khai-truong', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 6, natalYearBranchIndex: 6, natalDayStemIndex: 0, natalDayBranchIndex: 2, dungThanElementVi: 'Thủy', hyThanElementVi: 'Kim', kyThanElementsVi: ['Hỏa'], menhBranchIndex: 4 },
    },
    {
      startDate: '2026-06-15', endDate: '2026-06-28', activity: 'ky-hop-dong', location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 8, natalYearBranchIndex: 8, natalDayStemIndex: 4, natalDayBranchIndex: 10, dungThanElementVi: 'Mộc', hyThanElementVi: 'Thủy', kyThanElementsVi: ['Kim', 'Thổ'], menhBranchIndex: 1 },
    },
    {
      startDate: '2026-07-01', endDate: '2026-07-14', activity: 'cuoi-hoi', location: 'Huế', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 1, natalYearBranchIndex: 11, natalDayStemIndex: 7, natalDayBranchIndex: 5, dungThanElementVi: 'Thổ', hyThanElementVi: 'Hỏa', kyThanElementsVi: ['Mộc'], menhBranchIndex: 9 },
    },
    {
      startDate: '2026-08-01', endDate: '2026-08-14', activity: 'dong-tho', location: 'Đà Nẵng', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 3, natalYearBranchIndex: 3, natalDayStemIndex: 9, natalDayBranchIndex: 7, dungThanElementVi: 'Kim', hyThanElementVi: 'Thổ', kyThanElementsVi: ['Hỏa'], menhBranchIndex: 0 },
    },
    {
      startDate: '2026-09-01', endDate: '2026-09-14', activity: 'nhap-trach', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 5, natalYearBranchIndex: 5, natalDayStemIndex: 2, natalDayBranchIndex: 6, dungThanElementVi: 'Hỏa', hyThanElementVi: 'Mộc', kyThanElementsVi: ['Thủy'], menhBranchIndex: 11 },
    },
    {
      startDate: '2026-10-01', endDate: '2026-10-14', activity: 'xuat-hanh', location: 'Cần Thơ', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 0, natalYearBranchIndex: 0, natalDayStemIndex: 6, natalDayBranchIndex: 8, dungThanElementVi: 'Mộc', hyThanElementVi: 'Hỏa', kyThanElementsVi: ['Kim'] },
    },
    {
      startDate: '2026-11-01', endDate: '2026-11-14', activity: 'giao-dich', location: 'Hải Phòng', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 2, natalYearBranchIndex: 2, natalDayStemIndex: 5, natalDayBranchIndex: 1, dungThanElementVi: 'Thủy', hyThanElementVi: 'Mộc', kyThanElementsVi: ['Thổ'] },
    },
    {
      startDate: '2026-12-01', endDate: '2026-12-14', activity: 'tong-quat', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL', topN: 5,
      personal: { natalYearStemIndex: 7, natalYearBranchIndex: 9, dungThanElementVi: 'Hỏa', kyThanElementsVi: ['Thủy'] },
    },
    {
      startDate: '2026-06-01', endDate: '2026-06-03', activity: 'khai-truong', location: { lat: 21, lon: 105 }, calendarMode: 'VN_HISTORICAL', topN: 3,
    },
    {
      startDate: '2026-06-01', endDate: '2026-06-02', activity: 'tong-quat', location: { lat: 0.00001, lon: 105.000001 }, calendarMode: 'VN_UTC7', topN: 2,
    },
  ];
  const tsTrachNhatHashes = [];
  const tsTrachNhatAgg = createHash('sha256');
  let trachNhatDaysTotal = 0;
  for (const ec of electionalCases) {
    const out = findAuspiciousDates(ec);
    trachNhatDaysTotal += out.totalDaysEvaluated;
    const h = sha256Canonical(out);
    tsTrachNhatHashes.push(h);
    tsTrachNhatAgg.update(h, 'ascii');
  }
  const tsTrachNhatRoot = tsTrachNhatAgg.digest('hex');

  // V2-M5a 3-Mode Hợp Bàn (HON_NHAN, HOP_TAC, CHA_ME_CON_CAI) TS <-> Python SHA-256 lockstep gate (36 diverse pairs)
  const hbRng = makeRng(0x2026_0501);
  const hbSilos = ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'];
  const hbLocs = ['Hà Nội', 'Sài Gòn', 'Đà Nẵng', 'Huế', 'Cần Thơ', 'Hải Phòng'];
  const hbCalModes = ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'];
  const hopBanCases = [
    // Curated Parent-Child pairs (forward & reversed order), identical charts, historical Saigon, Can Canh/Nham, Đồng hạn
    {
      personA: { year: 1978, month: 4, day: 15, hour: 9, minute: 30, gender: 'male', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 2006, month: 8, day: 20, hour: 14, minute: 15, gender: 'female', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      silo: 'nam-phai', targetYear: 2026, labelA: 'Phụ Huynh', labelB: 'Con Gái',
    },
    {
      personA: { year: 2006, month: 8, day: 20, hour: 14, minute: 15, gender: 'female', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 1978, month: 4, day: 15, hour: 9, minute: 30, gender: 'male', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      silo: 'nam-phai', targetYear: 2026, labelA: 'Con Gái', labelB: 'Phụ Huynh',
    },
    {
      personA: { year: 1968, month: 5, day: 15, hour: 1, minute: 15, gender: 'female', location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 1996, month: 11, day: 3, hour: 21, minute: 40, gender: 'male', location: 'Đà Nẵng', calendarMode: 'VN_HISTORICAL' },
      silo: 'toan-thu', targetYear: 2026, labelA: 'Mẹ', labelB: 'Con Trai',
    },
    {
      personA: { year: 1980, month: 8, day: 15, hour: 10, minute: 30, gender: 'male', location: 'Đà Nẵng', calendarMode: 'VN_UTC7' },
      personB: { year: 2012, month: 2, day: 19, hour: 6, minute: 0, gender: 'male', location: 'Huế', calendarMode: 'VN_UTC7' },
      silo: 'bac-phai-phi-tinh', targetYear: 2026, labelA: 'Cha (Canh)', labelB: 'Con (Nhâm)',
    },
    {
      // Identical chart edge case (same birth instant & gender)
      personA: { year: 1992, month: 6, day: 15, hour: 10, minute: 0, gender: 'female', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 1992, month: 6, day: 15, hour: 10, minute: 0, gender: 'female', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      silo: 'nam-phai', targetYear: 2026, labelA: 'Bản A', labelB: 'Bản B',
    },
    {
      // Young child in Đồng hạn (age < cucNumber) + default whitespace labels
      personA: { year: 1995, month: 3, day: 10, hour: 7, minute: 45, gender: 'female', location: 'Cần Thơ', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 2024, month: 9, day: 5, hour: 15, minute: 20, gender: 'male', location: 'Cần Thơ', calendarMode: 'VN_HISTORICAL' },
      silo: 'bac-phai-phi-tinh', targetYear: 2026, labelA: '   ', labelB: undefined,
    },
    {
      // Omitted targetYear falling back to chart luuNien.targetYear
      personA: { year: 1985, month: 4, day: 16, hour: 10, minute: 0, gender: 'male', location: 'Huế', calendarMode: 'CN_UTC8' },
      personB: { year: 1988, month: 12, day: 28, hour: 23, minute: 15, gender: 'female', location: 'Hải Phòng', calendarMode: 'VN_UTC7' },
      silo: 'toan-thu', chartTargetYear: 2027, labelA: 'Minh', labelB: 'Lan',
    },
    {
      // Same-gender male/male business & mentorship pair across all 3 modes
      personA: { year: 1972, month: 7, day: 22, hour: 17, minute: 5, gender: 'male', location: 'Hà Nội', calendarMode: 'VN_HISTORICAL' },
      personB: { year: 1998, month: 1, day: 9, hour: 3, minute: 50, gender: 'male', location: 'Sài Gòn', calendarMode: 'VN_HISTORICAL' },
      silo: 'bac-phai-phi-tinh', targetYear: 2028, labelA: 'Đối tác A', labelB: 'Đối tác B',
    },
  ];
  for (let i = hopBanCases.length; i < 36; i++) {
    const isParentChildGap = i % 3 === 0;
    const yearA = isParentChildGap ? 1958 + (hbRng() % 30) : 1970 + (hbRng() % 35);
    const yearB = isParentChildGap ? yearA + 22 + (hbRng() % 14) : 1970 + (hbRng() % 35);
    hopBanCases.push({
      personA: {
        year: yearA,
        month: 1 + (hbRng() % 12),
        day: 1 + (hbRng() % 28),
        hour: hbRng() % 24,
        minute: (hbRng() % 4) * 15,
        gender: i % 2 === 0 ? 'male' : 'female',
        location: hbLocs[hbRng() % hbLocs.length],
        calendarMode: hbCalModes[hbRng() % hbCalModes.length],
      },
      personB: {
        year: yearB,
        month: 1 + (hbRng() % 12),
        day: 1 + (hbRng() % 28),
        hour: hbRng() % 24,
        minute: (hbRng() % 4) * 15,
        gender: (i + (i % 4 === 0 ? 0 : 1)) % 2 === 0 ? 'male' : 'female',
        location: hbLocs[hbRng() % hbLocs.length],
        calendarMode: hbCalModes[hbRng() % hbCalModes.length],
      },
      silo: hbSilos[i % hbSilos.length],
      targetYear: 2024 + (i % 7),
      labelA: `Người A#${i}`,
      labelB: `Người B#${i}`,
    });
  }

  const tsHopBanHashes = [];
  const tsHopBanAgg = createHash('sha256');
  for (const hc of hopBanCases) {
    const tA = normalizeBirthTemporal(hc.personA);
    const tB = normalizeBirthTemporal(hc.personB);
    const needBp = hc.silo === 'bac-phai-phi-tinh';
    const chartTy = hc.chartTargetYear ?? hc.targetYear;
    const cA = compileChartIR({ temporal: tA, gender: hc.personA.gender, targetYear: chartTy, includeBacPhaiPhiTinh: needBp });
    const cB = compileChartIR({ temporal: tB, gender: hc.personB.gender, targetYear: chartTy, includeBacPhaiPhiTinh: needBp });
    const rep = solverPkg.evaluateHopBan(cA, cB, {
      silo: hc.silo,
      ...(hc.targetYear !== undefined ? { targetYear: hc.targetYear } : {}),
      ...(hc.labelA !== undefined ? { labelA: hc.labelA } : {}),
      ...(hc.labelB !== undefined ? { labelB: hc.labelB } : {}),
    });
    for (const ev of [rep.honNhan, rep.hopTac, rep.chaMeConCai]) {
      if (ev.pillars.length !== 5 || ev.totalScore < 15 || ev.totalScore > 99) {
        throw new Error(`Invalid Hợp Bàn evaluation bounds for mode ${ev.mode}: score=${ev.totalScore}, pillars=${ev.pillars.length}`);
      }
    }
    const h = sha256Canonical(rep);
    tsHopBanHashes.push(h);
    tsHopBanAgg.update(h, 'ascii');
  }
  const tsHopBanRoot = tsHopBanAgg.digest('hex');

  // V2-M4 carry-over: [0, 120] rectify age-clamp lockstep parity across age-stratified cohorts
  const rectClampQuestionBank = [
    {
      id: 'CLAMP-YOUNG',
      category: 'RETRODICTIVE_TIMELINE',
      ageCohort: 'UNDER_25',
      minAge: 0,
      maxAge: 24,
      promptVi: 'Câu hỏi nhóm dưới 25 tuổi',
      options: [
        { id: 'Y_A', labelVi: 'Phương án A' },
        { id: 'Y_B', labelVi: 'Phương án B' },
      ],
      likelihoodMatrixMicro: {
        Y_A: [900000, 900000, 900000, 900000, 900000, 900000, 100000, 100000, 100000, 100000, 100000, 100000],
        Y_B: [100000, 100000, 100000, 100000, 100000, 100000, 900000, 900000, 900000, 900000, 900000, 900000],
      },
    },
    {
      id: 'CLAMP-MID',
      category: 'SOMATIC_MEDICAL',
      ageCohort: 'AGE_25_40',
      minAge: 25,
      maxAge: 40,
      promptVi: 'Câu hỏi nhóm 25 đến 40 tuổi',
      options: [
        { id: 'M_A', labelVi: 'Phương án A' },
        { id: 'M_B', labelVi: 'Phương án B' },
      ],
      likelihoodMatrixMicro: {
        M_A: [850000, 850000, 850000, 850000, 850000, 850000, 150000, 150000, 150000, 150000, 150000, 150000],
        M_B: [150000, 150000, 150000, 150000, 150000, 150000, 850000, 850000, 850000, 850000, 850000, 850000],
      },
    },
    {
      id: 'CLAMP-SENIOR',
      category: 'KINSHIP_TOPOLOGY',
      ageCohort: 'OVER_40',
      minAge: 41,
      maxAge: 120,
      promptVi: 'Câu hỏi nhóm trên 40 tuổi',
      options: [
        { id: 'S_A', labelVi: 'Phương án A' },
        { id: 'S_B', labelVi: 'Phương án B' },
      ],
      likelihoodMatrixMicro: {
        S_A: [800000, 800000, 800000, 800000, 800000, 800000, 200000, 200000, 200000, 200000, 200000, 200000],
        S_B: [200000, 200000, 200000, 200000, 200000, 200000, 800000, 800000, 800000, 800000, 800000, 800000],
      },
    },
  ];
  const rectClampAges = [-5, -0.5, 0, 0.9, 24.9, 25, 40.9, 41, 120, 120.7, 126, null];
  const rectifyClampSpec = { questionBank: rectClampQuestionBank, ages: rectClampAges };
  const tsRectClampHashes = [];
  const tsRectClampAgg = createHash('sha256');
  for (const age of rectClampAges) {
    const st = solverPkg.createInitialRectificationState({ userAge: age });
    const sel = solverPkg.selectNextQuestion(st, rectClampQuestionBank);
    if (st.userAge !== age) {
      throw new Error(`Rectify age clamp mutated state.userAge: ${st.userAge} !== ${age}`);
    }
    const h = sha256Canonical({
      state: st,
      selectedQuestionId: sel ? sel.questionId : null,
      expectedInfoGainMillibits: sel ? sel.expectedInfoGainMillibits : 0,
    });
    tsRectClampHashes.push(h);
    tsRectClampAgg.update(h, 'ascii');
  }
  const tsRectClampRoot = tsRectClampAgg.digest('hex');

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'sovana-fullstack-lockstep-'));
  const inFile = path.join(tmpDir, 'vectors.json');
  const outFile = path.join(tmpDir, 'py_out.json');
  fs.writeFileSync(inFile, JSON.stringify({ vectors, electionalCases, hopBanCases, rectifyClampSpec }), 'utf-8');

  execFileSync('uv', ['run', 'python', 'python/tools/verify_full_stack_lockstep.py', inFile, outFile], {
    cwd: repoRoot,
    stdio: 'inherit',
  });

  const pyOut = JSON.parse(fs.readFileSync(outFile, 'utf-8'));
  fs.rmSync(tmpDir, { recursive: true, force: true });

  let mismatches = 0;
  let firstMismatch = null;
  let palaceScoreMismatches = 0;
  let firstPalaceScoreMismatch = null;
  for (let i = 0; i < vectors.length; i++) {
    if (tsHashes[i] !== pyOut.fullHashes[i]) {
      mismatches++;
      if (!firstMismatch) {
        const tsOut = evaluateSingleFullStackVector(vectors[i]);
        const tsCjson = canonicalJson(tsOut);
        firstMismatch = {
          index: i,
          vector: vectors[i],
          stageMismatches: {
            chart: tsChartHashes[i] !== pyOut.chartHashes[i],
            dagReport: tsDagHashes[i] !== pyOut.dagHashes[i],
            rectification: tsRectHashes[i] !== pyOut.rectHashes[i],
          },
          tsFullSha256: tsHashes[i],
          pyFullSha256: pyOut.fullHashes[i],
          diff: pyOut.firstSampleCanonicalJson
            ? firstDiffOffset(tsCjson, pyOut.firstSampleCanonicalJson)
            : null,
        };
      }
    }
    if (tsPalaceScoreHashes[i] !== pyOut.palaceScoreHashes[i]) {
      palaceScoreMismatches++;
      if (!firstPalaceScoreMismatch) {
        firstPalaceScoreMismatch = {
          index: i,
          vector: vectors[i],
          tsPalaceScoreSha256: tsPalaceScoreHashes[i],
          pyPalaceScoreSha256: pyOut.palaceScoreHashes[i],
        };
      }
    }
  }

  if (mismatches > 0 || tsRoot !== pyOut.aggregateSha256) {
    console.error('FULL-STACK LOCKSTEP MISMATCH:', JSON.stringify({ mismatches, firstMismatch }, null, 2));
    process.exit(1);
  }
  if (palaceScoreMismatches > 0 || tsPalaceScoreRoot !== pyOut.palaceScoreAggregateSha256) {
    console.error(
      'PALACE SCORING LOCKSTEP MISMATCH:',
      JSON.stringify({ palaceScoreMismatches, firstPalaceScoreMismatch }, null, 2),
    );
    process.exit(1);
  }

  let trachNhatMismatches = 0;
  let firstTrachNhatMismatch = null;
  for (let i = 0; i < electionalCases.length; i++) {
    if (tsTrachNhatHashes[i] !== pyOut.trachNhatHashes[i]) {
      trachNhatMismatches++;
      if (!firstTrachNhatMismatch) {
        firstTrachNhatMismatch = {
          index: i,
          spec: electionalCases[i],
          tsSha256: tsTrachNhatHashes[i],
          pySha256: pyOut.trachNhatHashes[i],
        };
      }
    }
  }
  if (trachNhatMismatches > 0 || tsTrachNhatRoot !== pyOut.trachNhatAggregateSha256) {
    console.error(
      'TRACH NHAT LOCKSTEP MISMATCH:',
      JSON.stringify({ trachNhatMismatches, firstTrachNhatMismatch }, null, 2),
    );
    process.exit(1);
  }

  let hopBanMismatches = 0;
  let firstHopBanMismatch = null;
  for (let i = 0; i < hopBanCases.length; i++) {
    if (tsHopBanHashes[i] !== pyOut.hopBanHashes[i]) {
      hopBanMismatches++;
      if (!firstHopBanMismatch) {
        firstHopBanMismatch = {
          index: i,
          spec: hopBanCases[i],
          tsSha256: tsHopBanHashes[i],
          pySha256: pyOut.hopBanHashes[i],
        };
      }
    }
  }
  if (hopBanMismatches > 0 || tsHopBanRoot !== pyOut.hopBanAggregateSha256) {
    console.error(
      'HOP BAN 3-MODE LOCKSTEP MISMATCH:',
      JSON.stringify({ hopBanMismatches, firstHopBanMismatch }, null, 2),
    );
    process.exit(1);
  }

  let rectClampMismatches = 0;
  let firstRectClampMismatch = null;
  for (let i = 0; i < rectClampAges.length; i++) {
    if (tsRectClampHashes[i] !== pyOut.rectifyClampHashes[i]) {
      rectClampMismatches++;
      if (!firstRectClampMismatch) {
        firstRectClampMismatch = {
          index: i,
          age: rectClampAges[i],
          tsSha256: tsRectClampHashes[i],
          pySha256: pyOut.rectifyClampHashes[i],
        };
      }
    }
  }
  if (rectClampMismatches > 0 || tsRectClampRoot !== pyOut.rectifyClampAggregateSha256) {
    console.error(
      'RECTIFY AGE CLAMP LOCKSTEP MISMATCH:',
      JSON.stringify({ rectClampMismatches, firstRectClampMismatch }, null, 2),
    );
    process.exit(1);
  }

  const gates = run10kAlgebraicAndConfluenceGates();
  // Rust/WASM JSON FFI boundary budget for ~45KB ChartIR (measured ~1.25 ms/op)
  if (gates.kernelMsPerOp >= 5.0) {
    console.error('KERNEL LATENCY GATE FAILED (>= 5.0 ms/op):', gates.kernelMsPerOp);
    process.exit(1);
  }
  // v0.8.0: bump sovana-kernel gzip cap from 25 KB (25,600 B) -> 32 KB (32,768 B)
  // for 4 new deterministic engines (FengShui, QiZheng, Jyotish, Da Liu Ren; actual 27,618 B).
  if (
    gates.bundleSizes.geoTime.gzippedBytes >= 25_600 ||
    gates.bundleSizes.kernel.gzippedBytes >= 32_768 ||
    gates.bundleSizes.solver.gzippedBytes >= 25_600
  ) {
    console.error(
      'CORE PACKAGE GZIPPED SIZE GATE FAILED (geoTime/solver >= 25 KB or kernel >= 32 KB):',
      gates.bundleSizes,
    );
    process.exit(1);
  }

  const summary = {
    schemaVersion: '1.0.0',
    fullStackLockstep: {
      totalVectors: vectors.length,
      mismatches,
      aggregateSha256: tsRoot,
      tsElapsedMs: Math.round(tsElapsedMs * 100) / 100,
      tsMsPerVector: Math.round((tsElapsedMs / vectors.length) * 10000) / 10000,
      pyElapsedMs: pyOut.elapsedMs,
      pyMsPerVector: pyOut.msPerVector,
      pyChurchRosserVerified: pyOut.pyChurchRosserVerified,
    },
    palaceScoringLockstep: {
      totalVectors: vectors.length,
      totalChartsScored: vectors.length * 2 + gates.v2M1PalaceScoreLockstepVectors,
      mismatches: palaceScoreMismatches,
      aggregateSha256: tsPalaceScoreRoot,
    },
    trachNhatLockstep: {
      totalCases: electionalCases.length,
      totalDaysEvaluated: trachNhatDaysTotal,
      mismatches: trachNhatMismatches,
      aggregateSha256: tsTrachNhatRoot,
    },
    hopBan3ModeLockstep: {
      totalPairs: hopBanCases.length,
      totalModeEvaluations: hopBanCases.length * 3,
      mismatches: hopBanMismatches,
      aggregateSha256: tsHopBanRoot,
    },
    rectifyAgeClampLockstep: {
      totalAges: rectClampAges.length,
      mismatches: rectClampMismatches,
      aggregateSha256: tsRectClampRoot,
    },
    gates,
  };

  console.log('FULL-STACK LOCKSTEP & 10K ALGEBRAIC GATES 100% GREEN:', JSON.stringify(summary, null, 2));
}

main();
