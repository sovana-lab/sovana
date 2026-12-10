import type { ElectionalAxiomSpec, EphemerisTable, GeoDataset, TzRegimesSpec } from './types.js';

export interface GeoTimeDataLoaders {
  loadEphemeris: () => EphemerisTable;
  loadGeoDataset: () => GeoDataset;
  loadTzRegimes: () => TzRegimesSpec;
  loadElectionalAxiom: () => ElectionalAxiomSpec;
}

export interface SovanaWasmEngineBindings {
  engineInfoJson(): string;
  canonicalJson(inputJson: string): string;
  sha256Canonical(inputJson: string): string;
  resolveLocation(queryJson: string): string;
  map63To34(codeOrName: string): string;
  map34To63(idOrName: string): string;
  listProvinces34(): string;
  listProvinces63(): string;
  resolveHistoricalTimezone(queryJson: string): string;
  computeTrueSolarTime(inputJson: string): string;
  solarToLunar(inputJson: string): string;
  lunarToSolar(inputJson: string): string;
  getLunarYearLeapInfo(inputJson: string): string;
  computeSexagenaryPillars(inputJson: string): string;
  computeMigrationAzimuth(inputJson: string): string;
  normalizeBirthTemporal(inputJson: string): string;
  convertLunarToSolar(inputJson: string): string;
  evaluateElectionalDay(inputJson: string): string;
  findAuspiciousDates(inputJson: string): string;
  compileChartIR(inputJson: string): string;
  castDivinationAtInstant(inputJson: string): string;
  analyzeZiweiMultiLayerSihua(inputJson: string): string;
  detectStructuredPatterns(ziweiChartJson: string): string;
  detectDinhTapCuc(inputJson: string): string;
  castZiweiChart(inputJson: string): string;
  castBaziChart(inputJson: string): string;
  castLiuyaoChart(inputJson: string): string;
  castQimenChart(inputJson: string): string;
  deriveMaiHoaLines(temporalJson: string): string;
  computeEmpiricalForks(inputJson: string): string;
  getLuuNguyetStemIndex(inputJson: string): string;
  getLuuThoiStemIndex(inputJson: string): string;
  evaluateRulesDAG(inputJson: string): string;
  computeExpertPalaceScores(ziweiChartJson: string): string;
  evaluateHopBan(inputJson: string): string;
  createInitialRectificationState(optionsJson: string): string;
  selectNextQuestion(inputJson: string): string;
  answerQuestion(inputJson: string): string;
  createRectificationSessionFromCharts(inputJson: string): string;
  computeInvariantIntersection(inputJson: string): string;
  loadWesternEphemeris(svneph02Bin: Uint8Array): void;
  castWesternNatal(inputJson: string): string;
  computeTransits(inputJson: string): string;
  computeSynastry(inputJson: string): string;
  computeProfections(inputJson: string): string;
  compileJyotishChart(inputJson: string): string;
  computeSolarReturn(inputJson: string): string;
  computeLunarReturn(inputJson: string): string;
  deltaTSeconds(decimalYear: number): number;
  meeusEquationOfTimeSeconds(unixMs: number): number;
  detectPalaceTuHoa(inputJson: string): string;
  buildPhiCungMatrix(inputJson: string): string;
  resolveLaiNhanCung(inputJson: string): string;
  analyzeLiuyaoFocusTarget(inputJson: string): string;
  computeCertaintyPriorWeights(inputJson: string): string;
  evalChartPredicate(inputJson: string): string;
  extractChartRectificationFeatures(chartJson: string): string;
  validateQuestionBank(bankJson: string): string;
  mcpToolDefinitionsJson(): string;
  callMcpTool(toolName: string, argsJson: string): string;
  vanmenhDispatch(op: string, payloadJson: string): string;
}

let activeLoaders: GeoTimeDataLoaders | null = null;
let activeWasmProvider: (() => SovanaWasmEngineBindings) | null = null;

export function registerGeoTimeLoaders(loaders: GeoTimeDataLoaders): void {
  activeLoaders = loaders;
}

export function registerSovanaWasmEngineProvider(
  provider: () => SovanaWasmEngineBindings,
): void {
  activeWasmProvider = provider;
}

export function getSovanaWasmEngine(): SovanaWasmEngineBindings {
  if (activeWasmProvider) {
    return activeWasmProvider();
  }
  const hosted = (globalThis as { __SOVANA_WASM_ENGINE__?: SovanaWasmEngineBindings })
    .__SOVANA_WASM_ENGINE__;
  if (hosted) {
    return hosted;
  }
  throw new Error('SOVANA WASM engine provider not registered.');
}

function requireLoaders(): GeoTimeDataLoaders {
  if (!activeLoaders) {
    throw new Error('sovana-geo-time data loaders not registered.');
  }
  return activeLoaders;
}

export function loadEphemeris(): EphemerisTable {
  return requireLoaders().loadEphemeris();
}

export function loadGeoDataset(): GeoDataset {
  return requireLoaders().loadGeoDataset();
}

export function loadTzRegimes(): TzRegimesSpec {
  return requireLoaders().loadTzRegimes();
}

export function loadElectionalAxiom(): ElectionalAxiomSpec {
  return requireLoaders().loadElectionalAxiom();
}
