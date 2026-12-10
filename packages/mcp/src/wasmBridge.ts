// SPDX-License-Identifier: AGPL-3.0-only
// Server-side Node 22 WASM bridge for packages/mcp with deterministic TS fallback.

import * as fs from 'node:fs';
import { createRequire } from 'node:module';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  convertLunarToSolar as tsConvertLunarToSolar,
  findAuspiciousDates as tsFindAuspiciousDates,
  map34To63 as tsMap34To63,
  map63To34 as tsMap63To34,
  normalizeBirthTemporal as tsNormalizeBirthTemporal,
  resolveLocation as tsResolveLocation,
  sha256Canonical as tsSha256Canonical,
  type ConvertLunarToSolarInput,
  type ConvertLunarToSolarResult,
  type FindAuspiciousDatesInput,
  type FindAuspiciousDatesResult,
  type LocationQuery,
  type NormalizeBirthInput,
  type NormalizedBirthTemporal,
  type ProvinceLegacy63,
  type ProvincePost2025,
  type ResolvedLocation,
} from 'sovana-geo-time';
import {
  analyzeZiweiMultiLayerSihua as tsAnalyzeZiweiMultiLayerSihua,
  castDivinationAtInstant as tsCastDivinationAtInstant,
  compileChartIR as tsCompileChartIR,
  detectDinhTapCuc as tsDetectDinhTapCuc,
  detectStructuredPatterns as tsDetectStructuredPatterns,
  type CastDivinationInput,
  type ChartIR,
  type CompileChartInput,
  type InquiryDivinationIR,
  type MultiLayerSihuaOptions,
  type ZiweiChartIR,
  type ZiweiDinhTapReportIR,
  type ZiweiMultiLayerSihuaIR,
  type ZiweiStructuredPatternIR,
} from 'sovana-kernel';
import {
  answerQuestion as tsAnswerQuestion,
  computeExpertPalaceScores as tsComputeExpertPalaceScores,
  createRectificationSessionFromCharts as tsCreateRectificationSessionFromCharts,
  evaluateHopBan as tsEvaluateHopBan,
  selectNextQuestion as tsSelectNextQuestion,
  type CreateRectificationSessionOptions,
  type ExpertPalaceScore,
  type HopBanOptions,
  type HopBanReportIR,
  type QuestionSelectionResult,
  type RectificationQuestion,
  type RectificationSession,
  type RectificationState,
} from 'sovana-solver';

export type SovanaBackendMode = 'auto' | 'wasm' | 'ts';
export type ActiveBackend = 'wasm' | 'ts';

interface WasmModuleBindings {
  SovanaWasmEngine: new (...buffers: Uint8Array[]) => WasmEngineInstance;
  sha256Canonical(inputJson: string): string;
}

interface WasmEngineInstance {
  resolveLocation(queryJson: string): string;
  map63To34(codeOrName: string): string;
  map34To63(idOrName: string): string;
  normalizeBirthTemporal(inputJson: string): string;
  convertLunarToSolar(inputJson: string): string;
  findAuspiciousDates(inputJson: string): string;
  compileChartIR(inputJson: string): string;
  castDivinationAtInstant(inputJson: string): string;
  analyzeZiweiMultiLayerSihua(inputJson: string): string;
  detectStructuredPatterns(ziweiChartJson: string): string;
  detectDinhTapCuc(inputJson: string): string;
  computeExpertPalaceScores(ziweiChartJson: string): string;
  evaluateHopBan(inputJson: string): string;
  createRectificationSessionFromCharts(inputJson: string): string;
  selectNextQuestion(inputJson: string): string;
  answerQuestion(inputJson: string): string;
  sha256Canonical(inputJson: string): string;
  loadWesternEphemeris(svneph02Bin: Uint8Array): void;
  castWesternNatal(inputJson: string): string;
  computeTransits(inputJson: string): string;
  computeSynastry(inputJson: string): string;
  computeProfections(inputJson: string): string;
  compileJyotishChart(inputJson: string): string;
  castQimenChart(inputJson: string): string;
}

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));

let cachedBackendKey: string | null = null;
let cachedWasmMod: WasmModuleBindings | null = null;
let cachedWasmEngine: WasmEngineInstance | null = null;

function requestedMode(): SovanaBackendMode {
  const raw = (process.env.SOVANA_BACKEND ?? 'auto').trim().toLowerCase();
  if (raw === 'ts') return 'ts';
  if (raw === 'wasm') return 'wasm';
  return 'auto';
}

function resolvePaths(): { wasmEntry: string | null; specDir: string | null } {
  const envWasmDir = process.env.SOVANA_WASM_DIR?.trim();
  const envSpecDir = process.env.SOVANA_SPEC_DIR?.trim();

  const roots = [
    path.resolve(__dirname, '../../..'),
    path.resolve(__dirname, '../../../..'),
    process.cwd(),
  ];

  let wasmEntry: string | null = null;
  if (envWasmDir) {
    const p = path.join(envWasmDir, 'sovana_wasm.js');
    if (fs.existsSync(p)) wasmEntry = p;
  } else {
    const bundledWasm = path.join(__dirname, 'runtime', 'wasm', 'sovana_wasm.js');
    for (const root of roots) {
      const p = path.join(root, 'rust', 'crates', 'sovana-wasm', 'dist', 'sovana_wasm.js');
      if (fs.existsSync(p)) {
        wasmEntry = p;
        break;
      }
    }
    if (!wasmEntry && fs.existsSync(bundledWasm)) {
      wasmEntry = bundledWasm;
    }
  }

  let specDir: string | null = null;
  if (envSpecDir) {
    if (fs.existsSync(path.join(envSpecDir, 'ephemeris', 'ephemeris_1900_2100.bin'))) {
      specDir = envSpecDir;
    }
  } else {
    const bundledSpec = path.join(__dirname, 'runtime', 'specs');
    for (const root of roots) {
      const p = path.join(root, 'specs');
      if (fs.existsSync(path.join(p, 'ephemeris', 'ephemeris_1900_2100.bin'))) {
        specDir = p;
        break;
      }
    }
    if (!specDir && fs.existsSync(path.join(bundledSpec, 'ephemeris', 'ephemeris_1900_2100.bin'))) {
      specDir = bundledSpec;
    }
  }

  return { wasmEntry, specDir };
}

function readSpecBuffers(specDir: string): Uint8Array[] {
  const read = (rel: string): Uint8Array =>
    new Uint8Array(fs.readFileSync(path.join(specDir, rel)));
  return [
    read('ephemeris/ephemeris_1900_2100.bin'),
    read('geo/vn_bi_temporal_geo.json'),
    read('geo/vn_tz_regimes.json'),
    read('axioms/electional.json'),
    read('axioms/nam-phai.json'),
    read('axioms/toan-thu.json'),
    read('axioms/bac-phai-phi-tinh.json'),
    read('axioms/bazi.json'),
    read('axioms/liuyao.json'),
    read('axioms/ziwei-patterns.json'),
    read('sample_rules/public_rules_50.json'),
    read('sample_rules/terminology_vi.json'),
    read('sample_rules/rectification_questions.json'),
  ];
}

function ensureWasm(): { mod: WasmModuleBindings; engine: WasmEngineInstance } | null {
  const mode = requestedMode();
  if (mode === 'ts') {
    return null;
  }

  const { wasmEntry, specDir } = resolvePaths();
  const cacheKey = `${mode}|${wasmEntry ?? ''}|${specDir ?? ''}`;
  if (cachedBackendKey === cacheKey && cachedWasmMod && cachedWasmEngine) {
    return { mod: cachedWasmMod, engine: cachedWasmEngine };
  }

  if (!wasmEntry || !specDir) {
    if (mode === 'wasm') {
      throw new Error(
        `SOVANA_BACKEND=wasm requested, but missing artifact (${wasmEntry ?? 'sovana_wasm.js'}) or specs (${specDir ?? 'specs'})`,
      );
    }
    return null;
  }

  const mod = require(wasmEntry) as WasmModuleBindings;
  const buffers = readSpecBuffers(specDir);
  const engine = new mod.SovanaWasmEngine(...buffers);
  const svneph02Path = path.join(specDir, 'ephemeris', 'svneph02_1900_2100.bin');
  if (fs.existsSync(svneph02Path)) {
    engine.loadWesternEphemeris(new Uint8Array(fs.readFileSync(svneph02Path)));
  }

  cachedBackendKey = cacheKey;
  cachedWasmMod = mod;
  cachedWasmEngine = engine;
  return { mod, engine };
}

export function resetBackendCache(): void {
  cachedBackendKey = null;
  cachedWasmMod = null;
  cachedWasmEngine = null;
}

export function getActiveBackend(): ActiveBackend {
  return ensureWasm() !== null ? 'wasm' : 'ts';
}

export function bridgeSha256Canonical(value: unknown): string {
  const wasm = ensureWasm();
  if (wasm) {
    return wasm.engine.sha256Canonical(JSON.stringify(value));
  }
  return tsSha256Canonical(value);
}

export function bridgeResolveLocation(query: LocationQuery): ResolvedLocation {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(wasm.engine.resolveLocation(JSON.stringify(query))) as ResolvedLocation;
  }
  return tsResolveLocation(query);
}

export function bridgeMap63To34(codeOrName: string): ProvincePost2025 {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(wasm.engine.map63To34(codeOrName)) as ProvincePost2025;
  }
  return tsMap63To34(codeOrName);
}

export function bridgeMap34To63(idOrName: string): ProvinceLegacy63[] {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(wasm.engine.map34To63(idOrName)) as ProvinceLegacy63[];
  }
  return tsMap34To63(idOrName);
}

export function bridgeNormalizeBirthTemporal(input: NormalizeBirthInput): NormalizedBirthTemporal {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.normalizeBirthTemporal(JSON.stringify(input)),
    ) as NormalizedBirthTemporal;
  }
  return tsNormalizeBirthTemporal(input);
}

export function bridgeConvertLunarToSolar(
  input: ConvertLunarToSolarInput,
): ConvertLunarToSolarResult {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.convertLunarToSolar(JSON.stringify(input)),
    ) as ConvertLunarToSolarResult;
  }
  return tsConvertLunarToSolar(input);
}

export function bridgeFindAuspiciousDates(
  input: FindAuspiciousDatesInput,
): FindAuspiciousDatesResult {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.findAuspiciousDates(JSON.stringify(input)),
    ) as FindAuspiciousDatesResult;
  }
  return tsFindAuspiciousDates(input);
}

export function bridgeCompileChartIR(input: CompileChartInput): ChartIR {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(wasm.engine.compileChartIR(JSON.stringify(input))) as ChartIR;
  }
  return tsCompileChartIR(input);
}

export function bridgeCastDivinationAtInstant(input: CastDivinationInput): InquiryDivinationIR {
  const wasm = ensureWasm();
  if (wasm) {
    const normalizedInput: CastDivinationInput = {
      ...input,
      nowMs: input.nowMs ?? Date.now(),
    };
    return JSON.parse(
      wasm.engine.castDivinationAtInstant(JSON.stringify(normalizedInput)),
    ) as InquiryDivinationIR;
  }
  return tsCastDivinationAtInstant(input);
}

export function bridgeAnalyzeZiweiMultiLayerSihua(
  chart: ZiweiChartIR,
  temporal: NormalizedBirthTemporal,
  options?: MultiLayerSihuaOptions,
): ZiweiMultiLayerSihuaIR {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.analyzeZiweiMultiLayerSihua(JSON.stringify({ chart, temporal, options })),
    ) as ZiweiMultiLayerSihuaIR;
  }
  return tsAnalyzeZiweiMultiLayerSihua(chart, temporal, options);
}

export function bridgeDetectStructuredPatterns(
  chart: ZiweiChartIR,
): ZiweiStructuredPatternIR[] {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.detectStructuredPatterns(JSON.stringify(chart)),
    ) as ZiweiStructuredPatternIR[];
  }
  return tsDetectStructuredPatterns(chart);
}

export function bridgeDetectDinhTapCuc(
  chart: ZiweiChartIR,
  lunarBirthYear: number,
  options?: { targetYear?: number },
): ZiweiDinhTapReportIR {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.detectDinhTapCuc(
        JSON.stringify({ chart, lunarBirthYear, targetYear: options?.targetYear }),
      ),
    ) as ZiweiDinhTapReportIR;
  }
  return tsDetectDinhTapCuc(chart, lunarBirthYear, options);
}

export function bridgeComputeExpertPalaceScores(chart: ZiweiChartIR): ExpertPalaceScore[] {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.computeExpertPalaceScores(JSON.stringify(chart)),
    ) as ExpertPalaceScore[];
  }
  return tsComputeExpertPalaceScores(chart);
}

export function bridgeEvaluateHopBan(
  chartA: ChartIR,
  chartB: ChartIR,
  options?: HopBanOptions,
): HopBanReportIR {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.evaluateHopBan(JSON.stringify({ chartA, chartB, options })),
    ) as HopBanReportIR;
  }
  return tsEvaluateHopBan(chartA, chartB, options);
}

export function bridgeCreateRectificationSessionFromCharts(
  candidateCharts: readonly ChartIR[],
  options?: CreateRectificationSessionOptions,
): RectificationSession {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.createRectificationSessionFromCharts(
        JSON.stringify({ candidateCharts, options }),
      ),
    ) as RectificationSession;
  }
  return tsCreateRectificationSessionFromCharts(candidateCharts, options);
}

export function bridgeSelectNextQuestion(
  state: RectificationState,
  questionBank?: readonly RectificationQuestion[],
): QuestionSelectionResult | null {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.selectNextQuestion(JSON.stringify({ state, questionBank })),
    ) as QuestionSelectionResult | null;
  }
  return tsSelectNextQuestion(state, questionBank);
}

export function bridgeAnswerQuestion(
  state: RectificationState,
  questionId: string,
  answerValue: string,
  questionBank?: readonly RectificationQuestion[],
): RectificationState {
  const wasm = ensureWasm();
  if (wasm) {
    return JSON.parse(
      wasm.engine.answerQuestion(
        JSON.stringify({ state, questionId, answerValue, questionBank }),
      ),
    ) as RectificationState;
  }
  return tsAnswerQuestion(state, questionId, answerValue, questionBank);
}

function ensureWesternWasmEngine(toolName: string): WasmEngineInstance {
  const wasm = ensureWasm();
  if (!wasm) {
    throw new Error(
      `Western astrology tool '${toolName}' requires the compiled SOVANA WASM backend (do not force SOVANA_BACKEND=ts).`,
    );
  }
  return wasm.engine;
}

export function bridgeCastWesternNatal(input: Record<string, unknown>): Record<string, unknown> {
  const engine = ensureWesternWasmEngine('cast_western_natal');
  return JSON.parse(engine.castWesternNatal(JSON.stringify(input))) as Record<string, unknown>;
}

export function bridgeComputeTransits(input: Record<string, unknown>): Record<string, unknown> {
  const engine = ensureWesternWasmEngine('compute_transits');
  return JSON.parse(engine.computeTransits(JSON.stringify(input))) as Record<string, unknown>;
}

export function bridgeComputeSynastry(input: Record<string, unknown>): Record<string, unknown> {
  const engine = ensureWesternWasmEngine('compute_synastry');
  return JSON.parse(engine.computeSynastry(JSON.stringify(input))) as Record<string, unknown>;
}

export function bridgeComputeProfections(input: Record<string, unknown>): Record<string, unknown> {
  const engine = ensureWesternWasmEngine('compute_profections');
  return JSON.parse(engine.computeProfections(JSON.stringify(input))) as Record<string, unknown>;
}

export function bridgeCompileJyotishChart(
  input: Record<string, unknown>,
): Record<string, unknown> {
  const engine = ensureWesternWasmEngine('compile_jyotish_chart');
  return JSON.parse(engine.compileJyotishChart(JSON.stringify(input))) as Record<string, unknown>;
}

export function bridgeCastQimenChart(input: Record<string, unknown>): Record<string, unknown> {
  const wasm = ensureWasm();
  if (!wasm) {
    throw new Error(
      "QiMen Dun Jia tool 'cast_qimen_chart' requires the compiled SOVANA WASM backend (do not force SOVANA_BACKEND=ts).",
    );
  }
  return JSON.parse(wasm.engine.castQimenChart(JSON.stringify(input))) as Record<string, unknown>;
}
