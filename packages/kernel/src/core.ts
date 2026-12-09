import { getSovanaWasmEngine, type NormalizedBirthTemporal } from 'sovana-geo-time';
import type {
  CastDivinationInput,
  ChartIR,
  CompileChartInput,
  EmpiricalForkIR,
  InquiryDivinationIR,
  ZiweiChartIR,
} from './types.js';

export * from './types.js';
export { castZiweiChart, compareCodePoint, sexagenaryIndex } from './ziwei.js';
export {
  analyzeZiweiMultiLayerSihua,
  buildPhiCungMatrix,
  detectPalaceTuHoa,
  findZiweiPalace,
  getLuuNguyetStemIndex,
  getLuuThoiStemIndex,
  getPalaceGroup,
  getSihuaTupleByStem,
  normalizePalaceKey,
  resolveDongHan,
  resolveLaiNhanCung,
  resolveSihuaPlacements,
  type LuuNguyetOptions,
  type MultiLayerSihuaOptions,
} from './sihua.js';
export { detectDinhTapCuc, detectStructuredPatterns } from './patterns.js';
export {
  ELEMENTS_VI,
  castBaziChart,
  computeBaziTrangSinh,
  computeTenGodIndex,
  stemElementIndex,
} from './bazi.js';
export {
  analyzeLiuyaoFocusTarget,
  castLiuyaoChart,
  computeLiuyaoRelativeVi,
  deriveMaiHoaLines,
} from './liuyao.js';

export function computeEmpiricalForks(
  temporal: NormalizedBirthTemporal,
  namPhai: ZiweiChartIR,
  toanThu: ZiweiChartIR,
): EmpiricalForkIR {
  return JSON.parse(
    getSovanaWasmEngine().computeEmpiricalForks(
      JSON.stringify({ temporal, namPhai, toanThu }),
    ),
  ) as EmpiricalForkIR;
}

export function compileChartIR(input: CompileChartInput): ChartIR {
  return JSON.parse(getSovanaWasmEngine().compileChartIR(JSON.stringify(input))) as ChartIR;
}

export function castDivinationAtInstant(input?: CastDivinationInput): InquiryDivinationIR {
  const normalized: CastDivinationInput = {
    ...input,
    nowMs: Math.trunc(input?.nowMs ?? Date.now()),
  };
  return JSON.parse(
    getSovanaWasmEngine().castDivinationAtInstant(JSON.stringify(normalized)),
  ) as InquiryDivinationIR;
}
