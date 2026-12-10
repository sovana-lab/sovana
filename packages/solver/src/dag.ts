import { getSovanaWasmEngine } from 'sovana-geo-time';
import type { ChartIR } from 'sovana-kernel';
import type { ConditionAST, IsomorphicContextFilter, RuleIR, SolverReportIR } from './types.js';

const NEVER_COND: ConditionAST = { op: 'derived_node', nodeId: '__SOVANA_NEVER__' };

const VALID_FLY_MODES = new Set(['NHAP_CUNG', 'XUNG_CHIEU', 'ANY']);
const VALID_TU_HOA_DIRS = new Set(['LY_TAM', 'HUONG_TAM', 'SONG_TU_HOA', 'ANY']);
const VALID_DUNG_THAN_ROLES = new Set(['dungThan', 'hyThan', 'kyThan', 'nhanThan', 'dieuHau']);
const VALID_LY_SOURCES = new Set(['HEXAGRAM_LINE', 'PHUC_THAN', 'NHAT_NGUYET']);
const VALID_PHUC_STATUSES = new Set(['HUU_DUNG', 'VO_DUNG']);
const VALID_LY_DIAGS = new Set([
  'TUAN_KHONG',
  'CHAN_KHONG',
  'GIA_KHONG',
  'TUAN_KHONG_CHAN',
  'TUAN_KHONG_GIA',
  'NGUYET_PHA',
  'NGUYET_PHA_BROKEN',
  'NGUYET_PHA_RESCUED',
  'NHAT_PHA',
  'AM_DONG',
  'DONG_TAN',
  'TIEN_THAN',
  'THOAI_THAN',
  'HOI_DAU_SINH',
  'HOI_DAU_KHAC',
  'HOA_TIEN_THAN',
  'HOA_THOAI_THAN',
  'HOA_HOI_DAU_SINH',
  'HOA_HOI_DAU_KHAC',
  'HOA_MO',
  'HOA_TUYET',
]);

function sanitizeCond(cond: ConditionAST): ConditionAST {
  const c = cond as unknown as Record<string, unknown>;
  if (c.op === 'and' || c.op === 'or') {
    const args = Array.isArray(c.args) ? (c.args as ConditionAST[]).map(sanitizeCond) : [];
    return { ...cond, args } as ConditionAST;
  }
  if (c.op === 'not' && c.arg) {
    return { ...cond, arg: sanitizeCond(c.arg as ConditionAST) } as ConditionAST;
  }
  const copy: Record<string, unknown> = { ...c };
  if (c.op === 'palace_flies_sihua_to') {
    if (copy.mode === '' || copy.mode === null) delete copy.mode;
    else if (copy.mode !== undefined && (typeof copy.mode !== 'string' || !VALID_FLY_MODES.has(copy.mode))) {
      return NEVER_COND;
    }
  } else if (c.op === 'palace_has_tu_hoa') {
    if (copy.direction === '' || copy.direction === null) delete copy.direction;
    else if (copy.direction !== undefined && (typeof copy.direction !== 'string' || !VALID_TU_HOA_DIRS.has(copy.direction))) {
      return NEVER_COND;
    }
    if (copy.transform === '' || copy.transform === null) delete copy.transform;
  } else if (c.op === 'bazi_has_interaction' || c.op === 'bazi_luu_nien_interaction') {
    for (const k of ['hoaStatus', 'resultElementVi', 'subtype']) {
      if (copy[k] === '' || copy[k] === null) delete copy[k];
      else if (copy[k] !== undefined && typeof copy[k] !== 'string') return NEVER_COND;
    }
  } else if (c.op === 'bazi_dung_than_is') {
    if (copy.role === '' || copy.role === null) delete copy.role;
    else if (copy.role !== undefined && (typeof copy.role !== 'string' || !VALID_DUNG_THAN_ROLES.has(copy.role))) {
      return NEVER_COND;
    }
  } else if (c.op === 'bazi_special_pattern_is') {
    if ('pattern' in copy && copy.pattern !== undefined) {
      if (typeof copy.pattern !== 'string' || copy.pattern === '') return NEVER_COND;
    }
  } else if (c.op === 'liuyao_dung_than_status') {
    if (copy.source === '' || copy.source === null) delete copy.source;
    else if (copy.source !== undefined && (typeof copy.source !== 'string' || !VALID_LY_SOURCES.has(copy.source))) {
      return NEVER_COND;
    }
    if (copy.phucStatus === '' || copy.phucStatus === null) delete copy.phucStatus;
    else if (copy.phucStatus !== undefined && (typeof copy.phucStatus !== 'string' || !VALID_PHUC_STATUSES.has(copy.phucStatus))) {
      return NEVER_COND;
    }
    if (copy.isLuongHien !== undefined && copy.isLuongHien !== null && typeof copy.isLuongHien !== 'boolean') {
      return NEVER_COND;
    }
  } else if (c.op === 'liuyao_line_diagnostic') {
    if (typeof copy.diagnostic !== 'string' || !VALID_LY_DIAGS.has(copy.diagnostic)) {
      return NEVER_COND;
    }
  }
  return copy as unknown as ConditionAST;
}

function normalizeChartForWasm(chart: ChartIR): ChartIR {
  const ly = chart.liuyao;
  if (!ly || !Array.isArray(ly.phucThan) || ly.phucThan.length === 0) {
    return chart;
  }
  const needsFill = ly.phucThan.some(
    (pt) =>
      pt.phiSinhPhuc === undefined ||
      pt.phiKhacPhuc === undefined ||
      pt.phucKhacPhi === undefined ||
      pt.phiBlocksPhuc === undefined ||
      pt.status === undefined ||
      pt.reasonsVi === undefined,
  );
  if (!needsFill) return chart;
  return {
    ...chart,
    liuyao: {
      ...ly,
      phucThan: ly.phucThan.map((pt) => ({
        ...pt,
        phiSinhPhuc: pt.phiSinhPhuc ?? false,
        phiKhacPhuc: pt.phiKhacPhuc ?? false,
        phucKhacPhi: pt.phucKhacPhi ?? false,
        phiBlocksPhuc: pt.phiBlocksPhuc ?? false,
        status: pt.status ?? 'HUU_DUNG',
        reasonsVi: pt.reasonsVi ?? [],
      })),
    },
  };
}

export function evaluateRulesDAG(
  chart: ChartIR,
  rules?: readonly RuleIR[],
  contextFilter?: IsomorphicContextFilter,
): SolverReportIR {
  const sanitizedRules = rules?.map((r) => ({ ...r, when: sanitizeCond(r.when) }));
  return JSON.parse(
    getSovanaWasmEngine().evaluateRulesDAG(
      JSON.stringify({
        chart: normalizeChartForWasm(chart),
        ...(sanitizedRules !== undefined ? { rules: sanitizedRules } : {}),
        ...(contextFilter !== undefined ? { contextFilter } : {}),
      }),
    ),
  ) as SolverReportIR;
}
