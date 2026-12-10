import { floorMod, getSovanaWasmEngine, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { ELEMENTS_VI as ELS } from './bazi.js';
import type {
  LiuyaoCastMethod,
  LiuyaoChartIR,
  LiuyaoDungThanAnalysisIR,
  LiuyaoFocusRelative,
  LiuyaoLineValue,
} from './types.js';

const EL_IDX = new Map<string, number>(ELS.map((e, i) => [e, i]));
const RELS_DIFF = ['Huynh Đệ', 'Tử Tôn', 'Thê Tài', 'Quan Quỷ', 'Phụ Mẫu'] as const;
const VALID_FOCUS = new Set<string>([...RELS_DIFF, 'Thế', 'Ứng']);

export function computeLiuyaoRelativeVi(houseElementVi: string, lineElementVi: string): string {
  const h = EL_IDX.get(houseElementVi);
  const l = EL_IDX.get(lineElementVi);
  if (h === undefined || l === undefined) {
    throw new Error(`Unknown element: ${houseElementVi} / ${lineElementVi}`);
  }
  return RELS_DIFF[floorMod(l - h, 5)]!;
}

export function deriveMaiHoaLines(
  t: NormalizedBirthTemporal,
): [LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue] {
  return JSON.parse(getSovanaWasmEngine().deriveMaiHoaLines(JSON.stringify(t))) as [
    LiuyaoLineValue,
    LiuyaoLineValue,
    LiuyaoLineValue,
    LiuyaoLineValue,
    LiuyaoLineValue,
    LiuyaoLineValue,
  ];
}

const chkFocus = (f: unknown): LiuyaoFocusRelative | null => {
  if (f == null) return null;
  if (typeof f !== 'string' || !VALID_FOCUS.has(f)) {
    throw new RangeError(`Invalid focusRelative: ${String(f)}`);
  }
  return f as LiuyaoFocusRelative;
};

export function analyzeLiuyaoFocusTarget(
  chart: Pick<LiuyaoChartIR, 'primaryHexagram' | 'monthBranchIndex' | 'nhatThanBranch' | 'lines' | 'phucThan'>,
  focusRelative: LiuyaoFocusRelative | null | undefined,
  _bEls?: readonly string[],
): LiuyaoDungThanAnalysisIR {
  const validFocus = chkFocus(focusRelative);
  return JSON.parse(
    getSovanaWasmEngine().analyzeLiuyaoFocusTarget(
      JSON.stringify({
        primaryHexagram: chart.primaryHexagram,
        monthBranchIndex: chart.monthBranchIndex,
        nhatThanBranch: chart.nhatThanBranch,
        lines: chart.lines,
        phucThan: chart.phucThan,
        ...(validFocus !== null ? { focusRelative: validFocus } : {}),
      }),
    ),
  ) as LiuyaoDungThanAnalysisIR;
}

export function castLiuyaoChart(
  temporal: NormalizedBirthTemporal,
  lineValues: readonly LiuyaoLineValue[],
  method: LiuyaoCastMethod = 'manual-lines',
  focusRelative?: LiuyaoFocusRelative | null,
): LiuyaoChartIR {
  if (lineValues.length !== 6) {
    throw new RangeError(`Liuyao requires 6 lines; got ${lineValues.length}`);
  }
  for (let i = 0; i < 6; i++) {
    if (![6, 7, 8, 9].includes(lineValues[i]!)) {
      throw new RangeError(`Invalid line ${i + 1}: ${lineValues[i]}`);
    }
  }
  const validFocus = chkFocus(focusRelative);
  return JSON.parse(
    getSovanaWasmEngine().castLiuyaoChart(
      JSON.stringify({
        temporal,
        lineValues,
        method,
        ...(validFocus !== null ? { focusRelative: validFocus } : {}),
      }),
    ),
  ) as LiuyaoChartIR;
}
