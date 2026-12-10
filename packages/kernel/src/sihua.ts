import { floorMod, getSovanaWasmEngine, stripAccents, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadBaziAxiom, loadZiweiAxiom } from './store.js';
import type {
  GengSihuaVariant, NhamSihuaVariant, ZiweiChartIR, ZiweiDongHanIR, ZiweiLaiNhanCungIR,
  ZiweiMultiLayerSihuaIR, ZiweiPalaceGroup, ZiweiPalaceIR, ZiweiPalaceTuHoaIR,
  ZiweiPhiCungMatrixIR, ZiweiPhiTinhFlightIR, ZiweiSihuaPlacementIR, ZiweiSilo,
} from './types.js';

const LUC_NOI = new Set(['Mệnh', 'Tài Bạch', 'Tật Ách', 'Quan Lộc', 'Điền Trạch', 'Phúc Đức']);
const sm = () => loadBaziAxiom().ziweiMeta!.sihuaMeta!;
const sh = () => loadBaziAxiom().ziweiMeta!.sihua;
let canonMap: Map<string, string> | null = null;
const getCanon = () => {
  if (canonMap) return canonMap;
  canonMap = new Map<string, string>([['giao huu', 'Nô Bộc'], ['Thân', 'Thân'], ['than', 'Thân']]);
  for (const p of sm().palNames) { canonMap.set(p, p); canonMap.set(stripAccents(p).toLowerCase(), p); }
  return canonMap;
};

export interface LuuNguyetOptions { readonly isLeapMonth?: boolean | undefined; readonly lunarDay?: number | undefined; readonly nextYearStemIndex?: number | undefined; }
export interface MultiLayerSihuaOptions { readonly gengVariant?: GengSihuaVariant | undefined; readonly nhamVariant?: NhamSihuaVariant | undefined; readonly targetYear?: number | undefined; readonly inquiryDayStemIndex?: number | undefined; readonly inquiryHourBranch?: number | undefined; }

export const normalizePalaceKey = (name: string): string => {
  const t = name.trim(), m = getCanon();
  return m.get(t) ?? m.get(stripAccents(t).toLowerCase().replace(/\s+/g, ' ')) ?? t;
};

export const findZiweiPalace = (ziwei: ZiweiChartIR, q: string): ZiweiPalaceIR | undefined => {
  const t = normalizePalaceKey(q);
  return t === 'Thân'
    ? ziwei.palaces.find((p) => p.isThan || p.branchIndex === ziwei.thanBranch)
    : ziwei.palaces.find((p) => normalizePalaceKey(p.palaceName) === t);
};

export const getPalaceGroup = (palaceName: string): ZiweiPalaceGroup =>
  LUC_NOI.has(normalizePalaceKey(palaceName)) ? 'LUC_NOI_CUNG' : 'LUC_NGOAI_CUNG';

export function getSihuaTupleByStem(stem: number, silo: ZiweiSilo, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): readonly [string, string, string, string] {
  const s = floorMod(Math.trunc(stem), 10);
  if (s === 6 && gv !== 'default') { const g = sm().geng; if (!Object.hasOwn(g, gv)) throw new RangeError(gv); return ['Thái Dương', 'Vũ Khúc', ...g[gv]!]; }
  if (s === 8 && nv !== 'default') { const n = sm().nham; if (!Object.hasOwn(n, nv)) throw new RangeError(nv); return ['Thiên Lương', 'Tử Vi', n[nv]!, 'Vũ Khúc']; }
  return loadZiweiAxiom(silo).sihuaByStem[String(s)]!;
}

export const getLuuNguyetStemIndex = (yStem: number, lMonth: number, o?: LuuNguyetOptions): number =>
  JSON.parse(getSovanaWasmEngine().getLuuNguyetStemIndex(JSON.stringify({ yearStemIndex: Math.trunc(yStem), lunarMonth: Math.trunc(lMonth), ...(o ? { options: o } : {}) }))) as number;

export const getLuuThoiStemIndex = (dayStem: number, hBr: number): number =>
  JSON.parse(getSovanaWasmEngine().getLuuThoiStemIndex(JSON.stringify({ dayStemIndex: Math.trunc(dayStem), hourBranch: Math.trunc(hBr) }))) as number;

export function resolveSihuaPlacements(chart: ZiweiChartIR, stem: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): ZiweiSihuaPlacementIR[] {
  const S = sh();
  const hasStar = (pal: ZiweiPalaceIR, name: string) => pal.majorStars.some((s) => s.name === name) || pal.minorStars.some((s) => s.name === name);
  return getSihuaTupleByStem(stem, chart.silo, gv, nv).map((starName, i) => {
    const h = chart.palaces.find((p) => hasStar(p, starName)) ?? chart.palaces[chart.menhBranch]!;
    return { transform: S[i]!, starName, branchIndex: h.branchIndex, branchVi: h.branchVi, palaceName: h.palaceName };
  });
}

export function resolveDongHan(chart: ZiweiChartIR, lunarBirthYear: number, targetYear?: number): ZiweiDongHanIR {
  const endAge = Math.max(0, chart.cucNumber - 1);
  if (endAge < 1) return { hasDongHan: false, startAge: 1, endAge: 0, entries: [], isTargetYearInDongHan: false, activeEntry: null };
  const entries = [], dhOff = sm().dhOff;
  for (let idx = 0; idx < endAge; idx++) {
    const age = idx + 1, b = floorMod(chart.menhBranch + (dhOff[String(age)] ?? 0), 12), pal = chart.palaces[b]!;
    entries.push({ nominalAge: age, year: lunarBirthYear + idx, branchIndex: b, branchVi: pal.branchVi, palaceName: pal.palaceName, stemIndex: pal.stemIndex, stemVi: pal.stemVi });
  }
  const ty = targetYear ?? chart.luuNien?.targetYear;
  const activeEntry = ty !== undefined ? (entries.find((e) => e.nominalAge === Math.trunc(ty) - lunarBirthYear + 1) ?? null) : null;
  return { hasDongHan: entries.length > 0, startAge: 1, endAge, entries, isTargetYearInDongHan: activeEntry !== null, activeEntry };
}

export const detectPalaceTuHoa = (chart: ZiweiChartIR, branch: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): ZiweiPalaceTuHoaIR =>
  JSON.parse(getSovanaWasmEngine().detectPalaceTuHoa(JSON.stringify({ chart, branchIndex: Math.trunc(branch), gengVariant: gv, nhamVariant: nv }))) as ZiweiPalaceTuHoaIR;

export const buildPhiCungMatrix = (chart: ZiweiChartIR, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default', _byBr?: readonly ZiweiPalaceTuHoaIR[]): ZiweiPhiCungMatrixIR =>
  JSON.parse(getSovanaWasmEngine().buildPhiCungMatrix(JSON.stringify({ chart, gengVariant: gv, nhamVariant: nv }))) as ZiweiPhiCungMatrixIR;

export const resolveLaiNhanCung = (chart: ZiweiChartIR, yStem: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default', _byBr?: readonly ZiweiPalaceTuHoaIR[], _outByBr?: readonly ZiweiPhiTinhFlightIR[][]): ZiweiLaiNhanCungIR =>
  JSON.parse(getSovanaWasmEngine().resolveLaiNhanCung(JSON.stringify({ chart, yearStemIndex: Math.trunc(yStem), gengVariant: gv, nhamVariant: nv }))) as ZiweiLaiNhanCungIR;

export const analyzeZiweiMultiLayerSihua = (chart: ZiweiChartIR, temporal: NormalizedBirthTemporal, o?: MultiLayerSihuaOptions): ZiweiMultiLayerSihuaIR =>
  JSON.parse(getSovanaWasmEngine().analyzeZiweiMultiLayerSihua(JSON.stringify({ chart, temporal, ...(o ? { options: o } : {}) }))) as ZiweiMultiLayerSihuaIR;
