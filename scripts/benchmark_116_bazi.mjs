#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const sovanaRoot = path.resolve(__dirname, "..");
const repoRoot = path.resolve(sovanaRoot, "..");
const jsonlPath =
  process.env.BAZI_116_JSONL ||
  path.join(repoRoot, "tools", "ultra_research", "staged", "golden_bazi_cases.jsonl");
const reportPath =
  process.env.BAZI_116_REPORT ||
  path.join(repoRoot, "vanmenh", "tests", "benchmarks", "bazi_116_report.json");

const tmpOut = path.join(os.tmpdir(), `bazi_116_eval_${process.pid}.json`);

function detectCargoToolchain() {
  if (process.env.CARGO_TOOLCHAIN) return [process.env.CARGO_TOOLCHAIN];
  if (process.platform === "win32") {
    try {
      const toolchains = execFileSync("rustup", ["toolchain", "list"], { encoding: "utf8" });
      if (toolchains.includes("stable-x86_64-pc-windows-gnullvm")) {
        return ["+stable-x86_64-pc-windows-gnullvm"];
      }
      if (toolchains.includes("stable-x86_64-pc-windows-gnu")) {
        return ["+stable-x86_64-pc-windows-gnu"];
      }
    } catch {
      // fall back to default cargo
    }
  }
  return [];
}

const cargoArgs = [
  ...detectCargoToolchain(),
  "test",
  "-p",
  "sovana-east",
  "--test",
  "bazi_116_benchmark",
  "--",
  "--nocapture",
];

execFileSync("cargo", cargoArgs, {
  cwd: path.join(sovanaRoot, "rust"),
  env: {
    ...process.env,
    BAZI_116_JSONL: jsonlPath,
    BAZI_116_OUT_JSON: tmpOut,
  },
  stdio: "inherit",
});

const rows = JSON.parse(fs.readFileSync(tmpOut, "utf8"));
fs.rmSync(tmpOut, { force: true });

const SPECIAL_PATTERNS = new Set([
  "TONG_TAI",
  "TONG_SAT",
  "TONG_NHI",
  "TONG_VUONG",
  "CHUYEN_VUONG",
]);

const WEAK_SPECIALS = new Set(["TONG_TAI", "TONG_SAT", "TONG_NHI"]);
const STRONG_SPECIALS = new Set(["TONG_VUONG", "CHUYEN_VUONG"]);

let exactMatches = 0;
let borderlineAccepted = 0;
const obviousFlips = [];
const misses = [];
const byCategory = {};

for (const r of rows) {
  const exp = r.expectedStrength;
  const predCls = r.predictedStrengthClass;
  const predPat = r.predictedSpecialPattern;
  const eff = r.effectiveDayMasterScoreBps;
  const inBorderlineBand = (eff >= 4400 && eff <= 5400) || predCls === "CAN_BANG";

  if (!byCategory[exp]) {
    byCategory[exp] = { total: 0, exact: 0, borderline: 0, miss: 0 };
  }
  byCategory[exp].total += 1;

  let isExact = false;
  let isBorderline = false;

  if (SPECIAL_PATTERNS.has(exp)) {
    if (predPat === exp) {
      isExact = true;
    } else if (
      (exp === "TONG_VUONG" && predPat === "CHUYEN_VUONG") ||
      (exp === "CHUYEN_VUONG" && predPat === "TONG_VUONG")
    ) {
      // Closely related extreme-strong special pattern (Tòng Vượng / Chuyên Vượng)
      isBorderline = true;
    }
  } else if (exp === "THAN_VUONG" || exp === "THAN_NHUOC" || exp === "CAN_BANG") {
    if (predCls === exp) {
      isExact = true;
    } else if (exp === "CAN_BANG" && inBorderlineBand) {
      isBorderline = true;
    }
  } else if (exp === "BORDERLINE") {
    if (inBorderlineBand) {
      isBorderline = true;
    }
  }

  // Check obvious flips: THAN_VUONG <-> THAN_NHUOC outside borderline (4600..5400)
  const isObviousFlip =
    ((exp === "THAN_VUONG" || STRONG_SPECIALS.has(exp)) &&
      predCls === "THAN_NHUOC" &&
      eff < 4600) ||
    ((exp === "THAN_NHUOC" || WEAK_SPECIALS.has(exp)) &&
      predCls === "THAN_VUONG" &&
      eff > 5400);

  if (isObviousFlip) {
    obviousFlips.push({
      id: r.id,
      pillars: r.pillars.join(" "),
      expectedStrength: exp,
      predictedStrengthClass: predCls,
      predictedSpecialPattern: predPat,
      rawScoreBps: r.dayMasterScoreBps,
      adjBps: r.interactionAdjustmentBps,
      effectiveScoreBps: eff,
      classicalSource: r.classicalSource,
    });
  }

  if (isExact) {
    exactMatches += 1;
    byCategory[exp].exact += 1;
  } else if (isBorderline) {
    borderlineAccepted += 1;
    byCategory[exp].borderline += 1;
  } else {
    byCategory[exp].miss += 1;
    misses.push({
      id: r.id,
      pillars: r.pillars.join(" "),
      expectedStrength: exp,
      predictedStrengthClass: predCls,
      predictedSpecialPattern: predPat,
      rawScoreBps: r.dayMasterScoreBps,
      adjBps: r.interactionAdjustmentBps,
      effectiveScoreBps: eff,
      dacLenh: r.dacLenh,
      dacDia: r.dacDia,
      dacTro: r.dacTro,
      rootedPositions: r.rootedPositions,
      elementScoresBps: r.elementScoresBps,
      classicalSource: r.classicalSource,
      notes: r.notes,
    });
  }
}

const totalCases = rows.length;
const effectiveMatchPct = Number(
  (((exactMatches + borderlineAccepted) / totalCases) * 100).toFixed(2)
);

console.log("\n=== 116 CLASSICAL BAZI BENCHMARK ===");
console.log(
  `Total: ${totalCases} | Exact: ${exactMatches} | BorderlineAccepted: ${borderlineAccepted} | EffectiveMatch: ${effectiveMatchPct}% | ObviousFlips: ${obviousFlips.length}`
);
console.log("\nBy Category:");
for (const [k, v] of Object.entries(byCategory)) {
  console.log(
    `  ${k.padEnd(14)} total=${String(v.total).padStart(2)} exact=${String(v.exact).padStart(2)} borderline=${String(v.borderline).padStart(2)} miss=${String(v.miss).padStart(2)}`
  );
}

if (obviousFlips.length > 0) {
  console.log(`\nObvious Flips (${obviousFlips.length}):`);
  for (const f of obviousFlips) {
    console.log(
      `  ${f.id} [${f.pillars}] exp=${f.expectedStrength} pred=${f.predictedStrengthClass}/${f.predictedSpecialPattern} raw=${f.rawScoreBps} adj=${f.adjBps} eff=${f.effectiveScoreBps}`
    );
  }
}

if (process.argv.includes("--verbose") || process.argv.includes("-v")) {
  console.log(`\nAll Misses (${misses.length}):`);
  for (const m of misses) {
    console.log(
      `  ${m.id} [${m.pillars}] exp=${m.expectedStrength} pred=${m.predictedStrengthClass}/${m.predictedSpecialPattern} raw=${m.rawScoreBps} adj=${m.adjBps} eff=${m.effectiveScoreBps} L=${m.dacLenh?1:0} D=${m.dacDia?1:0} T=${m.dacTro?1:0} roots=[${m.rootedPositions.join(",")}]`
    );
  }
}

if (process.argv.includes("--write-report")) {
  const pkg = JSON.parse(fs.readFileSync(path.join(sovanaRoot, "package.json"), "utf8"));
  const report = {
    totalCases,
    exactMatches,
    borderlineAccepted,
    effectiveMatchPct,
    obviousFlips: obviousFlips.length,
    obviousFlipDetails: obviousFlips,
    byCategory,
    contestedNotes: misses.map((m) => ({
      id: m.id,
      pillars: m.pillars,
      expectedStrength: m.expectedStrength,
      predictedStrengthClass: m.predictedStrengthClass,
      predictedSpecialPattern: m.predictedSpecialPattern,
      effectiveScoreBps: m.effectiveScoreBps,
      classicalSource: m.classicalSource,
    })),
    engineVersion: pkg.version || "0.7.0",
    runDateUtc: new Date().toISOString(),
  };
  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(reportPath, JSON.stringify(report, null, 2) + "\n", "utf8");
  console.log(`\nWrote report to ${reportPath}`);
}
