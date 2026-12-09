#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-only
// Reproducible multi-school & cross-engine benchmark for SOVANA (generates real metrics for BENCHMARK.md).

import { performance } from 'node:perf_hooks';
import { createRequire } from 'node:module';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

const { normalizeBirthTemporal, sha256Canonical } = await import(
  new URL('../packages/geo-time/dist/index.js', import.meta.url).href
);
const { compileChartIR } = await import(
  new URL('../packages/kernel/dist/index.js', import.meta.url).href
);

// Optional cross-engine reference: iztro@2.5.8 (if installed in parent workspace)
let iztroMod = null;
try {
  const req = createRequire(import.meta.url);
  iztroMod = req(path.resolve(repoRoot, '..', 'node_modules', 'iztro'));
} catch {
  // Standalone run without iztro
}

const BRANCH_CN_TO_IDX = {
  子: 0, 丑: 1, 寅: 2, 卯: 3, 辰: 4, 巳: 5,
  午: 6, 未: 7, 申: 8, 酉: 9, 戌: 10, 亥: 11,
};

const MAJOR_CN_TO_VI = {
  紫微: 'Tử Vi', 天机: 'Thiên Cơ', 太阳: 'Thái Dương', 武曲: 'Vũ Khúc',
  天同: 'Thiên Đồng', 廉贞: 'Liêm Trinh', 天府: 'Thiên Phủ', 太阴: 'Thái Âm',
  贪狼: 'Tham Lang', 巨门: 'Cự Môn', 天相: 'Thiên Tướng', 天梁: 'Thiên Lương',
  七杀: 'Thất Sát', 破军: 'Phá Quân',
};

// 1. 240-chart stratified multi-school benchmark (1900-2100)
const locations = ['Hà Nội', 'TP. Hồ Chí Minh', 'Đà Nẵng', 'Huế', 'Cần Thơ', 'Hải Phòng'];
const hours = [0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22];

const stratifiedCases = [];
for (let i = 0; i < 240; i++) {
  const year = 1905 + ((i * 7) % 190);
  const month = (i % 12) + 1;
  const day = ((i * 5) % 27) + 1;
  const hour = hours[i % 12];
  const minute = (i * 13) % 60;
  const gender = i % 2 === 0 ? 'male' : 'female';
  const location = locations[i % locations.length];
  stratifiedCases.push({ year, month, day, hour, minute, gender, location });
}

let vnCnDivergent = 0;
let sihuaForkCount = 0;
let namPhaiVsToanThuStarDiffs = 0;
let shaDeterminismMismatches = 0;

const t0 = performance.now();
for (const c of stratifiedCases) {
  const temporal = normalizeBirthTemporal({
    year: c.year,
    month: c.month,
    day: c.day,
    hour: c.hour,
    minute: c.minute,
    second: 0,
    location: c.location,
    calendarMode: 'VN_HISTORICAL',
    timeMode: 'civil',
  });
  const ir1 = compileChartIR({ temporal, gender: c.gender, targetYear: 2026 });
  const ir2 = compileChartIR({ temporal, gender: c.gender, targetYear: 2026 });

  if (sha256Canonical(ir1) !== sha256Canonical(ir2)) {
    shaDeterminismMismatches++;
  }
  if (ir1.empiricalForks?.isLunarDivergentVnCn) {
    vnCnDivergent++;
  }
  if (ir1.empiricalForks?.hasSihuaFork) {
    sihuaForkCount++;
  }
  const npHash = sha256Canonical(ir1.ziweiNamPhai.palaces);
  const ttHash = sha256Canonical(ir1.ziweiToanThu.palaces);
  if (npHash !== ttHash) {
    namPhaiVsToanThuStarDiffs++;
  }
}
const elapsedMs = performance.now() - t0;

// 2. Cross-engine parity: SOVANA Toàn Thư (CN_UTC8 civil) vs iztro@2.5.8 across 120 standard civil charts
let iztroTested = 0;
let iztroMenhMatch = 0;
let iztroThanMatch = 0;
let iztroMajor14Match = 0;
const iztroSampleDiffs = [];

if (iztroMod?.astro?.bySolar) {
  for (let i = 0; i < 120; i++) {
    const year = 1955 + ((i * 3) % 68);
    const month = (i % 12) + 1;
    const day = ((i * 7) % 27) + 1;
    const hour = [1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21][i % 11]; // 01..22h non-23h civil
    const shichenIdx = Math.floor((hour + 1) / 2) % 12;
    const gender = i % 2 === 0 ? 'male' : 'female';

    const temporal = normalizeBirthTemporal({
      year,
      month,
      day,
      hour,
      minute: 30,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'CN_UTC8',
      timeMode: 'civil',
    });
    // Skip leap-month boundary differences so we isolate pure 14-star placement parity
    if (temporal.lunarActive.isLeapMonth) continue;

    const ir = compileChartIR({ temporal, gender, targetYear: 2026 });
    const tt = ir.ziweiToanThu;

    const iz = iztroMod.astro.bySolar(
      `${year}-${month}-${day}`,
      shichenIdx,
      gender,
      true,
      'zh-CN',
    );

    iztroTested++;
    const izMenhPalace = iz.palaces.find((p) => p.name === '命宫');
    const izThanPalace = iz.palaces.find((p) => p.isBodyPalace);
    const izMenhBranch = BRANCH_CN_TO_IDX[izMenhPalace?.earthlyBranch];
    const izThanBranch = BRANCH_CN_TO_IDX[izThanPalace?.earthlyBranch];

    const menhOk = tt.menhBranch === izMenhBranch;
    const thanOk = tt.thanBranch === izThanBranch;
    if (menhOk) iztroMenhMatch++;
    if (thanOk) iztroThanMatch++;

    // Compare all 14 major stars by branch
    let all14Match = true;
    for (const izP of iz.palaces) {
      const bIdx = BRANCH_CN_TO_IDX[izP.earthlyBranch];
      const sovP = tt.palaces.find((p) => p.branchIndex === bIdx);
      const izMajors = (izP.majorStars || [])
        .map((s) => MAJOR_CN_TO_VI[s.name])
        .filter(Boolean)
        .sort();
      const sovMajors = (sovP?.majorStars || []).map((s) => s.name).sort();
      if (JSON.stringify(izMajors) !== JSON.stringify(sovMajors)) {
        all14Match = false;
        break;
      }
    }
    if (all14Match) {
      iztroMajor14Match++;
    } else if (iztroSampleDiffs.length < 3) {
      iztroSampleDiffs.push(`${year}-${month}-${day} ${hour}:30 (${gender})`);
    }
  }
}

const summary = {
  stratified: {
    totalCharts: stratifiedCases.length,
    totalMs: Number(elapsedMs.toFixed(1)),
    msPerChart: Number((elapsedMs / (stratifiedCases.length * 2)).toFixed(3)),
    shaDeterminismMismatches,
    vnCnDivergent,
    sihuaForkCount,
    namPhaiVsToanThuStarDiffs,
  },
  crossEngineIztro: iztroMod
    ? {
        version: '2.5.8',
        testedNonLeapCivilCharts: iztroTested,
        menhBranchMatch: iztroMenhMatch,
        thanBranchMatch: iztroThanMatch,
        major14StarsExactMatch: iztroMajor14Match,
        sampleDiffs: iztroSampleDiffs,
      }
    : null,
};

console.log(JSON.stringify(summary, null, 2));
