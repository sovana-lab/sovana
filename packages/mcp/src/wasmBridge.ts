// SPDX-License-Identifier: AGPL-3.0-only
// Thin Node 22 WASM bridge for packages/mcp delegating to sovana-geo-time's shared WASM singleton.

import {
  convertLunarToSolar,
  findAuspiciousDates,
  getSovanaWasmEngine,
  map34To63,
  map63To34,
  normalizeBirthTemporal,
  resetNodeSovanaWasmCache,
  resolveLocation,
  sha256Canonical,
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
  type SovanaWasmEngineBindings,
} from 'sovana-geo-time';
import {
  analyzeZiweiMultiLayerSihua,
  castDivinationAtInstant,
  compileChartIR,
  detectDinhTapCuc,
  detectStructuredPatterns,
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
  answerQuestion,
  computeExpertPalaceScores,
  createRectificationSessionFromCharts,
  evaluateHopBan,
  selectNextQuestion,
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

function requestedMode(): SovanaBackendMode {
  const raw = (process.env.SOVANA_BACKEND ?? 'auto').trim().toLowerCase();
  return raw === 'ts' || raw === 'wasm' ? raw : 'auto';
}

function getEngineOrNull(): SovanaWasmEngineBindings | null {
  const mode = requestedMode();
  if (mode === 'ts') return null;
  try {
    return getSovanaWasmEngine();
  } catch (err) {
    if (mode === 'wasm') throw err;
    return null;
  }
}

export function resetBackendCache(): void {
  resetNodeSovanaWasmCache();
}

export function getActiveBackend(): ActiveBackend {
  return getEngineOrNull() !== null ? 'wasm' : 'ts';
}

export const bridgeSha256Canonical = (value: unknown): string => sha256Canonical(value);
export const bridgeResolveLocation = (query: LocationQuery): ResolvedLocation =>
  resolveLocation(query);
export const bridgeMap63To34 = (codeOrName: string): ProvincePost2025 => map63To34(codeOrName);
export const bridgeMap34To63 = (idOrName: string): ProvinceLegacy63[] => map34To63(idOrName);
export const bridgeNormalizeBirthTemporal = (
  input: NormalizeBirthInput,
): NormalizedBirthTemporal => normalizeBirthTemporal(input);
export const bridgeConvertLunarToSolar = (
  input: ConvertLunarToSolarInput,
): ConvertLunarToSolarResult => convertLunarToSolar(input);
export const bridgeFindAuspiciousDates = (
  input: FindAuspiciousDatesInput,
): FindAuspiciousDatesResult => findAuspiciousDates(input);
export const bridgeCompileChartIR = (input: CompileChartInput): ChartIR => compileChartIR(input);
export const bridgeCastDivinationAtInstant = (input: CastDivinationInput): InquiryDivinationIR =>
  castDivinationAtInstant({ ...input, nowMs: input.nowMs ?? Date.now() });
export const bridgeAnalyzeZiweiMultiLayerSihua = (
  chart: ZiweiChartIR,
  temporal: NormalizedBirthTemporal,
  options?: MultiLayerSihuaOptions,
): ZiweiMultiLayerSihuaIR => analyzeZiweiMultiLayerSihua(chart, temporal, options);
export const bridgeDetectStructuredPatterns = (chart: ZiweiChartIR): ZiweiStructuredPatternIR[] =>
  detectStructuredPatterns(chart);
export const bridgeDetectDinhTapCuc = (
  chart: ZiweiChartIR,
  lunarBirthYear: number,
  options?: { targetYear?: number },
): ZiweiDinhTapReportIR => detectDinhTapCuc(chart, lunarBirthYear, options);
export const bridgeComputeExpertPalaceScores = (chart: ZiweiChartIR): ExpertPalaceScore[] =>
  computeExpertPalaceScores(chart);
export const bridgeEvaluateHopBan = (
  chartA: ChartIR,
  chartB: ChartIR,
  options?: HopBanOptions,
): HopBanReportIR => evaluateHopBan(chartA, chartB, options);
export const bridgeCreateRectificationSessionFromCharts = (
  candidateCharts: readonly ChartIR[],
  options?: CreateRectificationSessionOptions,
): RectificationSession => createRectificationSessionFromCharts(candidateCharts, options);
export const bridgeSelectNextQuestion = (
  state: RectificationState,
  questionBank?: readonly RectificationQuestion[],
): QuestionSelectionResult | null => selectNextQuestion(state, questionBank);
export const bridgeAnswerQuestion = (
  state: RectificationState,
  questionId: string,
  answerValue: string,
  questionBank?: readonly RectificationQuestion[],
): RectificationState => answerQuestion(state, questionId, answerValue, questionBank);

function requireWasmForTool(toolName: string, label: string): SovanaWasmEngineBindings {
  const engine = getEngineOrNull();
  if (!engine) {
    throw new Error(
      `${label} tool '${toolName}' requires the compiled SOVANA WASM backend (do not force SOVANA_BACKEND=ts).`,
    );
  }
  return engine;
}

export const bridgeCastWesternNatal = (input: Record<string, unknown>): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('cast_western_natal', 'Western astrology').castWesternNatal(
      JSON.stringify(input),
    ),
  ) as Record<string, unknown>;
export const bridgeComputeTransits = (input: Record<string, unknown>): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('compute_transits', 'Western astrology').computeTransits(
      JSON.stringify(input),
    ),
  ) as Record<string, unknown>;
export const bridgeComputeSynastry = (input: Record<string, unknown>): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('compute_synastry', 'Western astrology').computeSynastry(
      JSON.stringify(input),
    ),
  ) as Record<string, unknown>;
export const bridgeComputeProfections = (
  input: Record<string, unknown>,
): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('compute_profections', 'Western astrology').computeProfections(
      JSON.stringify(input),
    ),
  ) as Record<string, unknown>;
export const bridgeCompileJyotishChart = (
  input: Record<string, unknown>,
): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('compile_jyotish_chart', 'Western astrology').compileJyotishChart(
      JSON.stringify(input),
    ),
  ) as Record<string, unknown>;
export const bridgeCastQimenChart = (input: Record<string, unknown>): Record<string, unknown> =>
  JSON.parse(
    requireWasmForTool('cast_qimen_chart', 'QiMen Dun Jia').castQimenChart(JSON.stringify(input)),
  ) as Record<string, unknown>;
