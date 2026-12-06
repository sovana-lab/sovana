import { BRANCHES_VI, STEMS_VI, floorMod, stripAccents, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadBaziAxiom, loadZiweiAxiom } from './store.js';
import type {
  GengSihuaVariant, NhamSihuaVariant, SihuaTransform, ZiweiCentripetalTuHoaEntryIR,
  ZiweiChartIR, ZiweiDongHanIR, ZiweiFlowRelation, ZiweiIncomingPhiTinhEntryIR,
  ZiweiLaiNhanCungIR, ZiweiLuuNguyetSihuaIR, ZiweiMultiLayerSihuaIR, ZiweiNhapKhoKind,
  ZiweiPalaceGroup, ZiweiPalaceIR, ZiweiPalaceTuHoaClass, ZiweiPalaceTuHoaIR,
  ZiweiPhiCungMatrixIR, ZiweiPhiTinhFlightIR, ZiweiSihuaPlacementIR, ZiweiSilo,
  ZiweiSongTuHoaKind, ZiweiTuHoaDirection, ZiweiTuHoaEntryIR,
} from './types.js';

const LY: ZiweiTuHoaDirection = 'LY_TAM', HT: ZiweiTuHoaDirection = 'HUONG_TAM', LN: ZiweiPalaceGroup = 'LUC_NOI_CUNG', LG: ZiweiPalaceGroup = 'LUC_NGOAI_CUNG';
const LUC_NOI = new Set(['Mệnh', 'Tài Bạch', 'Tật Ách', 'Quan Lộc', 'Điền Trạch', 'Phúc Đức']);
const sm = () => loadBaziAxiom().ziweiMeta!.sihuaMeta!;
const sh = () => loadBaziAxiom().ziweiMeta!.sihua;
let canonMap: Map<string, string> | null = null;
const getCanon = () => {
  if (canonMap) return canonMap;
  canonMap = new Map<string, string>([['giao huu', 'Nô Bộc']]);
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
  return t === 'Thân' ? ziwei.palaces.find((p) => p.isThan || p.branchIndex === ziwei.thanBranch)
    : ziwei.palaces.find((p) => normalizePalaceKey(p.palaceName) === t);
};

export const getPalaceGroup = (palaceName: string): ZiweiPalaceGroup =>
  LUC_NOI.has(normalizePalaceKey(palaceName)) ? LN : LG;

export function getSihuaTupleByStem(stem: number, silo: ZiweiSilo, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): readonly [string, string, string, string] {
  const s = floorMod(Math.trunc(stem), 10);
  if (s === 6 && gv !== 'default') { const g = sm().geng; if (!Object.hasOwn(g, gv)) throw new RangeError(gv); return ['Thái Dương', 'Vũ Khúc', ...g[gv]!]; }
  if (s === 8 && nv !== 'default') { const n = sm().nham; if (!Object.hasOwn(n, nv)) throw new RangeError(nv); return ['Thiên Lương', 'Tử Vi', n[nv]!, 'Vũ Khúc']; }
  return loadZiweiAxiom(silo).sihuaByStem[String(s)]!;
}

export function getLuuNguyetStemIndex(yStem: number, lMonth: number, o?: LuuNguyetOptions): number {
  let em = Math.max(1, Math.min(12, Math.trunc(lMonth))), es = floorMod(Math.trunc(yStem), 10);
  if (o?.isLeapMonth && (o.lunarDay ?? 1) > 15) {
    if (em >= 12) { em = 1; es = o.nextYearStemIndex !== undefined ? floorMod(Math.trunc(o.nextYearStemIndex), 10) : floorMod(es + 1, 10); }
    else em += 1;
  }
  return (((es % 5) * 2 + 2) % 10 + (em - 1)) % 10;
}

export const getLuuThoiStemIndex = (dayStem: number, hBr: number) => ((floorMod(Math.trunc(dayStem), 10) % 5) * 2 + floorMod(Math.trunc(hBr), 12)) % 10;
const hasStar = (pal: ZiweiPalaceIR, name: string) => pal.majorStars.some((s) => s.name === name) || pal.minorStars.some((s) => s.name === name);

export function resolveSihuaPlacements(chart: ZiweiChartIR, stem: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): ZiweiSihuaPlacementIR[] {
  const S = sh();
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

const mkTu = (transform: SihuaTransform, starName: string, kind: ZiweiTuHoaEntryIR['kind'], tuHoaDirection: ZiweiTuHoaDirection, tgt: ZiweiPalaceIR): ZiweiTuHoaEntryIR =>
  ({ transform, starName, kind, tuHoaDirection, targetBranchIndex: tgt.branchIndex, targetBranchVi: tgt.branchVi, targetPalaceName: tgt.palaceName });

export function detectPalaceTuHoa(chart: ZiweiChartIR, branch: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default'): ZiweiPalaceTuHoaIR {
  const b = floorMod(Math.trunc(branch), 12), pal = chart.palaces[b]!, opp = chart.palaces[(b + 6) % 12]!, S = sh();
  const tup = getSihuaTupleByStem(pal.stemIndex, chart.silo, gv, nv), oppTup = getSihuaTupleByStem(opp.stemIndex, chart.silo, gv, nv);
  const selfTransforms: ZiweiTuHoaEntryIR[] = [], oppositeOutwardTransforms: ZiweiTuHoaEntryIR[] = [], centripetalTransforms: ZiweiCentripetalTuHoaEntryIR[] = [];
  for (let i = 0; i < 4; i++) {
    const tr = S[i]!, st = tup[i]!, os = oppTup[i]!;
    if (hasStar(pal, st)) selfTransforms.push(mkTu(tr, st, 'TU_HOA_BAN_CUNG', LY, pal));
    else if (hasStar(opp, st)) oppositeOutwardTransforms.push(mkTu(tr, st, 'HOA_XUAT_DOI_CUNG', HT, opp));
    if (hasStar(pal, os)) centripetalTransforms.push({ ...(mkTu(tr, os, 'TU_HOA_HUONG_TAM', HT, pal) as ZiweiCentripetalTuHoaEntryIR), sourceBranchIndex: opp.branchIndex, sourceBranchVi: opp.branchVi, sourcePalaceName: opp.palaceName });
  }
  const lc = selfTransforms.length, hc = centripetalTransforms.length;
  const songTuHoaKind: ZiweiSongTuHoaKind = lc >= 1 && hc >= 1 ? 'LY_TAM_VA_HUONG_TAM' : lc >= 2 ? 'SONG_LY_TAM' : hc >= 2 ? 'SONG_HUONG_TAM' : 'NONE';
  const hasSongTuHoa = songTuHoaKind !== 'NONE';
  const tuHoaClass: ZiweiPalaceTuHoaClass = hasSongTuHoa ? 'SONG_TU_HOA' : lc === 1 ? LY : hc === 1 ? HT : 'NONE';
  return { branchIndex: pal.branchIndex, branchVi: pal.branchVi, stemIndex: pal.stemIndex, stemVi: pal.stemVi, palaceName: pal.palaceName, selfTransforms, oppositeOutwardTransforms, centripetalTransforms, tuHoaClass, hasSongTuHoa, songTuHoaKind };
}

const fromF = (p: ZiweiPalaceIR) => ({ fromBranchIndex: p.branchIndex, fromBranchVi: p.branchVi, fromStemIndex: p.stemIndex, fromStemVi: p.stemVi, fromPalaceName: p.palaceName });

function buildFlights(chart: ZiweiChartIR, srcB: number, gv: GengSihuaVariant, nv: NhamSihuaVariant, byBr: readonly ZiweiPalaceTuHoaIR[]): ZiweiPhiTinhFlightIR[] {
  const src = chart.palaces[srcB]!, ff = fromF(src), kyLbl = sh()[3]!;
  return resolveSihuaPlacements(chart, src.stemIndex, gv, nv).map((pl) => {
    const tgt = pl.branchIndex, tPal = chart.palaces[tgt]!, oppB = (tgt + 6) % 12, opp = chart.palaces[oppB]!, d = floorMod(tgt - srcB, 12);
    const flowRelation: ZiweiFlowRelation = d === 0 ? 'SELF_PALACE' : d === 6 ? 'OPPOSITE_PALACE' : d === 4 || d === 8 ? 'TAM_HOP' : 'OTHER';
    const isKy = pl.transform === kyLbl, inTM = tgt % 3 === 1, inDT = tPal.palaceName === 'Điền Trạch', isNhapKho = inTM || inDT;
    const nhapKhoKind: ZiweiNhapKhoKind = inTM && inDT ? 'BOTH' : inTM ? 'TU_MO_BRANCH' : inDT ? 'DIEN_TRACH_KHO' : 'NONE';
    return {
      ...ff, transform: pl.transform, starName: pl.starName, targetBranchIndex: tgt, targetBranchVi: tPal.branchVi, targetPalaceName: tPal.palaceName,
      oppositeBranchIndex: oppB, oppositeBranchVi: opp.branchVi, oppositePalaceName: opp.palaceName, flowRelation,
      isSelfTransform: tgt === srcB, isXungMenh: isKy && oppB === chart.menhBranch, isXungDoiCung: isKy && tgt === (srcB + 6) % 12,
      isNhapMenh: isKy && tgt === chart.menhBranch, isNhapKho, nhapKhoKind,
      isKhoLeaking: Boolean(isNhapKho && byBr[tgt]!.selfTransforms.some((t) => t.starName === pl.starName || t.transform === pl.transform)),
    };
  });
}

export function buildPhiCungMatrix(chart: ZiweiChartIR, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default', byBr?: readonly ZiweiPalaceTuHoaIR[]): ZiweiPhiCungMatrixIR {
  const res = byBr ?? chart.palaces.map((_, b) => detectPalaceTuHoa(chart, b, gv, nv));
  const b12 = (): ZiweiPhiTinhFlightIR[][] => Array.from({ length: 12 }, () => []);
  const outboundByBranch: ZiweiPhiTinhFlightIR[][] = [], inboundByBranch: ZiweiIncomingPhiTinhEntryIR[][] = Array.from({ length: 12 }, () => []);
  const matrix12x12 = Array.from({ length: 12 }, b12);
  for (let sb = 0; sb < 12; sb++) {
    const fls = buildFlights(chart, sb, gv, nv, res), ff = fromF(chart.palaces[sb]!);
    outboundByBranch.push(fls);
    for (const fl of fls) {
      matrix12x12[sb]![fl.targetBranchIndex]!.push(fl);
      const pushIn = (b: number, relation: 'NHAP_CUNG' | 'XUNG_CHIEU') => inboundByBranch[b]!.push({
        ...ff, transform: fl.transform, starName: fl.starName, relation,
        landingBranchIndex: fl.targetBranchIndex, landingBranchVi: fl.targetBranchVi, landingPalaceName: fl.targetPalaceName,
        isXungMenh: fl.isXungMenh, isXungDoiCung: fl.isXungDoiCung, isNhapKho: fl.isNhapKho,
      });
      if (fl.targetBranchIndex !== sb) pushIn(fl.targetBranchIndex, 'NHAP_CUNG');
      if (fl.oppositeBranchIndex !== sb) pushIn(fl.oppositeBranchIndex, 'XUNG_CHIEU');
    }
  }
  return { outboundByBranch, inboundByBranch, matrix12x12 };
}

export function resolveLaiNhanCung(chart: ZiweiChartIR, yStem: number, gv: GengSihuaVariant = 'default', nv: NhamSihuaVariant = 'default', byBr?: readonly ZiweiPalaceTuHoaIR[], outByBr?: readonly ZiweiPhiTinhFlightIR[][]): ZiweiLaiNhanCungIR {
  const ys = floorMod(Math.trunc(yStem), 10), match = chart.palaces.filter((p) => p.stemIndex === ys).map((p) => p.branchIndex);
  const pb = match.find((b) => b >= 2) ?? match[0] ?? chart.menhBranch, pal = chart.palaces[pb]!, pg = getPalaceGroup(pal.palaceName);
  const res = byBr ?? chart.palaces.map((_, b) => detectPalaceTuHoa(chart, b, gv, nv));
  const th = res[pb]!, fls = outByBr ? outByBr[pb]! : buildFlights(chart, pb, gv, nv, res);
  const hasLy = th.selfTransforms.length > 0, hasHt = th.centripetalTransforms.length > 0, isTu = hasLy || hasHt;
  let noi = 0, ngoai = 0;
  const dungTargets = fls.map(({ transform, starName, targetBranchIndex, targetBranchVi, targetPalaceName, oppositeBranchIndex, oppositePalaceName, isSelfTransform, isXungMenh, isXungDoiCung, isNhapKho }) => {
    const targetPalaceGroup = getPalaceGroup(targetPalaceName);
    if (targetPalaceGroup === LN) noi++; else ngoai++;
    return { transform, starName, targetBranchIndex, targetBranchVi, targetPalaceName, targetPalaceGroup, oppositeBranchIndex, oppositePalaceName, isSelfTransform, isXungMenh, isXungDoiCung, isNhapKho };
  });
  const theRoleVi = (chart.silo === 'bac-phai-phi-tinh' ? loadZiweiAxiom('bac-phai-phi-tinh').phiTinhMeta?.theRoleVi?.[pg] : undefined) ?? sm().role[pg]!;
  return {
    stemIndex: ys, stemVi: STEMS_VI[ys]!, primaryBranchIndex: pb, primaryBranchVi: pal.branchVi, primaryPalaceName: pal.palaceName,
    allMatchingBranches: match, palaceGroup: pg, flights: fls, hasLyTamOnLaiNhan: hasLy, hasHuongTamOnLaiNhan: hasHt, isTuHoaOnLaiNhan: isTu, tuHoaClass: th.tuHoaClass,
    theDung: {
      thePalaceName: pal.palaceName, thePalaceGroup: pg, theRoleVi, dungTargets, noiCungFlightCount: noi, ngoaiCungFlightCount: ngoai,
      summaryVi: `Lai Nhân Cung tại ${pal.palaceName} (${pg === LN ? 'Lục Nội / Ngã Cung' : 'Lục Ngoại / Tha Cung'}): ${noi} hóa nhập Lục Nội, ${ngoai} hóa nhập Lục Ngoại${isTu ? ' (có Tự Hóa trên trục Thể)' : ''}.`,
    },
  };
}

export function analyzeZiweiMultiLayerSihua(chart: ZiweiChartIR, temporal: NormalizedBirthTemporal, o?: MultiLayerSihuaOptions): ZiweiMultiLayerSihuaIR {
  const gv: GengSihuaVariant = o?.gengVariant ?? 'default', nv: NhamSihuaVariant = o?.nhamVariant ?? 'default';
  const yStem = temporal.pillars.lunarYearPillar.stemIndex, lYear = temporal.lunarActive.lunarYear, ty = o?.targetYear ?? chart.luuNien?.targetYear;
  const rSh = (s: number) => resolveSihuaPlacements(chart, s, gv, nv);
  const dongHan = resolveDongHan(chart, lYear, ty), banMenhSihua = rSh(yStem);
  const mkDai = (sourceKind: 'DAI_HAN' | 'DONG_HAN', p: { branchIndex: number; branchVi: string; palaceName: string; stemIndex: number; stemVi: string }, startAge: number, endAge: number) =>
    ({ sourceKind, palaceBranchIndex: p.branchIndex, palaceBranchVi: p.branchVi, palaceName: p.palaceName, stemIndex: p.stemIndex, stemVi: p.stemVi, startAge, endAge, transforms: rSh(p.stemIndex) });
  let daiHanSihua: ZiweiMultiLayerSihuaIR['daiHanSihua'] = null, luuNienSihua: ZiweiSihuaPlacementIR[] = [];
  const luuNguyetSihua: ZiweiLuuNguyetSihuaIR[] = [];
  if (ty !== undefined) {
    const nAge = Math.trunc(ty) - lYear + 1;
    if (dongHan.activeEntry) daiHanSihua = mkDai('DONG_HAN', dongHan.activeEntry, dongHan.activeEntry.nominalAge, dongHan.activeEntry.nominalAge);
    else {
      const dx = chart.palaces.find((p) => nAge >= p.daiHanStartAge && nAge <= p.daiHanEndAge) ?? (chart.luuNien?.activeDaiHanPalaceBranch != null ? chart.palaces[chart.luuNien.activeDaiHanPalaceBranch] : undefined);
      if (dx) daiHanSihua = mkDai('DAI_HAN', dx, dx.daiHanStartAge, dx.daiHanEndAge);
    }
    const tyStem = floorMod(Math.trunc(ty) - 4, 10), nEs = chart.luuNien?.nguyetHan ?? [];
    luuNienSihua = rSh(tyStem);
    for (let m = 1; m <= 12; m++) {
      const mStem = getLuuNguyetStemIndex(tyStem, m), nh = nEs.find((e) => e.lunarMonth === m), bIdx = nh ? nh.branchIndex : floorMod(chart.menhBranch + (m - 1), 12), pal = chart.palaces[bIdx]!;
      luuNguyetSihua.push({ lunarMonth: m, stemIndex: mStem, stemVi: STEMS_VI[mStem]!, nguyetHanBranchIndex: bIdx, nguyetHanBranchVi: pal.branchVi, nguyetHanPalaceName: pal.palaceName, transforms: rSh(mStem) });
    }
  }
  let luuNhatSihua: ZiweiMultiLayerSihuaIR['luuNhatSihua'] = null, luuThoiSihua: ZiweiMultiLayerSihuaIR['luuThoiSihua'] = null;
  if (o?.inquiryDayStemIndex !== undefined) {
    const ds = floorMod(Math.trunc(o.inquiryDayStemIndex), 10);
    luuNhatSihua = { stemIndex: ds, stemVi: STEMS_VI[ds]!, transforms: rSh(ds) };
    if (o.inquiryHourBranch !== undefined) {
      const hb = floorMod(Math.trunc(o.inquiryHourBranch), 12), hs = getLuuThoiStemIndex(ds, hb);
      luuThoiSihua = { stemIndex: hs, stemVi: STEMS_VI[hs]!, hourBranch: hb, hourBranchVi: BRANCHES_VI[hb]!, transforms: rSh(hs) };
    }
  }
  const tuHoaByBranch = chart.palaces.map((_, b) => detectPalaceTuHoa(chart, b, gv, nv));
  const { outboundByBranch, inboundByBranch, matrix12x12 } = buildPhiCungMatrix(chart, gv, nv, tuHoaByBranch);
  return {
    silo: chart.silo, gengVariant: gv, nhamVariant: nv,
    laiNhanCung: resolveLaiNhanCung(chart, yStem, gv, nv, tuHoaByBranch, outboundByBranch), dongHan, banMenhSihua, daiHanSihua,
    luuNienSihua, luuNguyetSihua, luuNhatSihua, luuThoiSihua, tuHoaByBranch,
    incomingPhiTinhByBranch: inboundByBranch, outboundPhiTinhByBranch: outboundByBranch, phiCungMatrix: matrix12x12,
  };
}
