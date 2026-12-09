import { floorMod, getSovanaWasmEngine, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { ELEMENTS_VI as ELS } from './bazi.js';
import { loadLiuyaoAxiom } from './store.js';
import type {
  LiuyaoCastMethod,
  LiuyaoChartIR,
  LiuyaoDungThanAnalysisIR,
  LiuyaoDungThanSource,
  LiuyaoFocusRelative,
  LiuyaoLineIR,
  LiuyaoLineValue,
  LiuyaoNguyetPhaStatus,
  LiuyaoTuanKhongKind,
} from './types.js';

const EL_IDX = new Map<string, number>(ELS.map((e, i) => [e, i]));
const RELS_DIFF = ['Huynh Đệ', 'Tử Tôn', 'Thê Tài', 'Quan Quỷ', 'Phụ Mẫu'] as const;
const VALID_FOCUS = new Set<string>([...RELS_DIFF, 'Thế', 'Ứng']);
const NPB: LiuyaoNguyetPhaStatus = 'NGUYET_PHA_BROKEN';
const CK: LiuyaoTuanKhongKind = 'CHAN_KHONG';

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
  bEls?: readonly string[],
): LiuyaoDungThanAnalysisIR {
  const fRel = chkFocus(focusRelative);
  const tgt: LiuyaoFocusRelative = fRel ?? 'Thế';
  const els = bEls ?? loadLiuyaoAxiom().branchElementsVi ?? [];
  const mEl = EL_IDX.get(els[chart.monthBranchIndex]!)!;
  const dEl = EL_IDX.get(els[chart.nhatThanBranch]!)!;
  const axS = loadLiuyaoAxiom().seasonStrengthLabels ?? [];
  const match =
    tgt === 'Thế'
      ? chart.lines.filter((l) => l.isThe)
      : tgt === 'Ứng'
        ? chart.lines.filter((l) => l.isUng)
        : chart.lines.filter((l) => l.relativeVi === tgt);

  let src: LiuyaoDungThanSource;
  let prim: number | null = null;
  let nums: number[] = [];
  let luongHien = false;
  let dElVi = '';
  if (match.length > 0) {
    src = 'HEXAGRAM_LINE';
    nums = match.map((l) => l.lineNumber);
    luongHien = match.length > 1;
    const rnk = (l: LiuyaoLineIR) =>
      (l.isMoving ? 0 : 16) +
      (l.isThe ? 0 : l.isUng ? 4 : 8) +
      (l.nguyetPhaStatus === NPB || l.isNhatPha || l.tuanKhongKind === CK ? 2 : 0) +
      (l.seasonStrength === axS[0] || l.seasonStrength === axS[1] ? 0 : 1);
    const top = [...match].sort((a, b) => rnk(a) - rnk(b) || a.lineNumber - b.lineNumber)[0]!;
    prim = top.lineNumber;
    dElVi = top.elementVi;
  } else {
    const tEl =
      (EL_IDX.get(chart.primaryHexagram.houseElementVi)! +
        Math.max(0, RELS_DIFF.indexOf(tgt as (typeof RELS_DIFF)[number]))) %
      5;
    dElVi = ELS[tEl]!;
    if (mEl === tEl || dEl === tEl) src = 'NHAT_NGUYET';
    else {
      src = 'PHUC_THAN';
      prim = chart.phucThan.find((p) => p.missingRelativeVi === tgt)?.lineNumber ?? null;
    }
  }
  const ed = EL_IDX.get(dElVi)!;
  const hEl = chart.primaryHexagram.houseElementVi;
  const [de, ne, ke, ce] = [
    ELS[ed]!,
    ELS[(ed + 4) % 5]!,
    ELS[(ed + 3) % 5]!,
    ELS[(ed + 2) % 5]!,
  ];
  const rel = (e: string) => computeLiuyaoRelativeVi(hEl, e);
  return {
    focusRelative: fRel,
    effectiveTargetVi: tgt,
    dungThanSource: src,
    primaryDungThanLine: prim,
    dungThanLineNumbers: nums,
    isLuongHien: luongHien,
    dungThanElementVi: de,
    nguyenThanElementVi: ne,
    kyThanElementVi: ke,
    cuuThanElementVi: ce,
    dungThanRelativeVi: rel(de),
    nguyenThanRelativeVi: rel(ne),
    kyThanRelativeVi: rel(ke),
    cuuThanRelativeVi: rel(ce),
  };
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
