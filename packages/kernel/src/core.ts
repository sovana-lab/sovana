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
export {
  LUNAR_MANSIONS_28,
  QIZHENG_DAYS_PER_JULIAN_CENTURY,
  QIZHENG_DAYS_PER_JULIAN_YEAR,
  QIZHENG_JD_J2000,
  QIZHENG_PALACES_12,
  YUE_BEI_APOGEE_J2000_DEG,
  YUE_BEI_DEG_PER_JULIAN_YEAR,
  YUE_BEI_PERIGEE_J2000_DEG,
  ZI_QI_DEG_PER_DAY,
  ZI_QI_J2000_DEFAULT_LON_DEG,
  ZI_QI_PERIOD_DAYS,
  castQizhengChart,
  computeKetuLongitude,
  computeRahuLongitude,
  computeYueBeiLongitude,
  computeZiQiLongitude,
  normalizeEclipticDeg,
  quantizeMicroDeg,
  resolveLunarMansion,
  resolveZodiacPalace,
  type LunarMansionGroupVi,
  type LunarMansionPlacement,
  type LunarMansionSpec,
  type QizhengBodyCategory,
  type QizhengBodyIR,
  type QizhengBodyId,
  type QizhengChartIR,
  type QizhengInput,
  type QizhengLuminariesInput,
  type QizhengPalaceIR,
  type ZodiacPalaceMeta,
  type ZodiacPalacePlacement,
} from './qizheng.js';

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
