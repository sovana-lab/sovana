import {
  BRANCHES_VI, STEMS_VI, civilFromEpochDay, epochDayFromCivil, floorMod,
  formatIsoDate, getCivilMonthDays, loadEphemeris, type NormalizedBirthTemporal, type PillarPair,
} from 'sovana-geo-time';
import { loadBaziAxiom } from './store.js';
import type {
  BaziAxiomSpec, BaziBranchInteractionIR, BaziChartIR, BaziDaiVanIR, BaziDaiVanStartDetailIR,
  BaziDungThanSynthesisIR, BaziHiddenStemIR, BaziInteractionsIR, BaziLuuNguyetIR, BaziLuuNienIR,
  BaziPhuUcDungThanIR, BaziPillarDetailIR, BaziPillarPosition, BaziSpecialPattern,
  BaziStemInteractionIR, BaziStrengthBreakdownIR, BaziStrengthClass, BaziThanSatEntryIR, Gender,
} from './types.js';
import { sexagenaryIndex } from './ziwei.js';

export const ELEMENTS_VI = ['Mộc', 'Hỏa', 'Thổ', 'Kim', 'Thủy'] as const;
const E = ELEMENTS_VI, ELEM_IDX = new Map<string, number>(E.map((e, i) => [e, i])), PHASE_BY_DIFF = [0, 2, 3, 4, 1] as const;
const TV: BaziStrengthClass = 'THAN_VUONG', TN: BaziStrengthClass = 'THAN_NHUOC', CB: BaziStrengthClass = 'CAN_BANG';
const HH = 'HOP_HOA', HB = 'HOP_BAN', TH = 'TAM_HOP', THO = 'TAM_HOI', LX = 'LUC_XUNG', LH = 'LUC_HOP';
const LH_MAP = [0, 0, 1, 2, 3, 4, 5, 5, 4, 3, 2, 1] as const;

export const stemElementIndex = (s: number) => s >> 1;
export const computeTenGodIndex = (dm: number, target: number) =>
  floorMod((target >> 1) - (dm >> 1), 5) * 2 + (dm % 2 === target % 2 ? 0 : 1);

const fmt = (tpl: string, a0: string, a1: string, a2 = '', a3 = '') =>
  tpl.replace('{0}', a0).replace('{1}', a1).replace('{2}', a2).replace('{3}', a3);
const mkPair = (si: number, bi: number): PillarPair => {
  const s = floorMod(si, 10), b = floorMod(bi, 12);
  return { stemIndex: s, branchIndex: b, stemVi: STEMS_VI[s]!, branchVi: BRANCHES_VI[b]!, labelVi: `${STEMS_VI[s]} ${BRANCHES_VI[b]}` };
};
const tkOf = (s: number, b: number): [number, number] => [floorMod(b + 9 - s + 1, 12), floorMod(b + 9 - s + 2, 12)];
const tsOf = (ax: BaziAxiomSpec, dm: number, b: number) =>
  ax.trangSinhStagesVi![floorMod(ax.trangSinhStartByStem![floorMod(dm, 10)]! + (dm % 2 === 0 ? b : -b), 12)] ?? '';
export const computeBaziTrangSinh = (dm: number, b: number): string => tsOf(loadBaziAxiom(), dm, b);
const strOf = (v: number): BaziStrengthClass => (v >= 5200 ? TV : v <= 4400 ? TN : CB);
const tgOf = (ax: BaziAxiomSpec, dm: number, s: number) => ax.tenGodsNamesVi[computeTenGodIndex(dm, s)]!;

function mkHidden(ax: BaziAxiomSpec, dm: number, b: number): BaziHiddenStemIR[] {
  const src = ax.hiddenStemsByBranch[String(b)]!, out: BaziHiddenStemIR[] = [];
  for (let i = 0; i < src.length; i++) {
    const h = src[i]!;
    out.push({ stemIndex: h.stemIndex, stemVi: STEMS_VI[h.stemIndex]!, elementVi: E[h.stemIndex >> 1]!, weightBps: h.weightBps, tenGod: tgOf(ax, dm, h.stemIndex) });
  }
  return out;
}

function mkPil(ax: BaziAxiomSpec, dm: number, bEls: readonly string[], position: BaziPillarPosition, p: PillarPair): BaziPillarDetailIR {
  const s = p.stemIndex, b = p.branchIndex, na = ax.napAm60[sexagenaryIndex(s, b)]!, [tk0, tk1] = tkOf(s, b);
  return {
    position, pillar: p, stemElementVi: E[s >> 1]!, branchElementVi: bEls[b]!, stemTenGod: position === 'day' ? 'Nhật Chủ' : tgOf(ax, dm, s),
    hiddenStems: mkHidden(ax, dm, b), napAmVi: na.napAmVi, napAmElementVi: na.elementVi, trangSinhVi: tsOf(ax, dm, b),
    tuanKhongBranches: [tk0, tk1], tuanKhongVi: [BRANCHES_VI[tk0]!, BRANCHES_VI[tk1]!],
  };
}

function secsToJie(t: NormalizedBirthTemporal, dir: 1 | -1): number {
  const eph = loadEphemeris(), ms = t.trueSolarTime.instantUnixMs, terms = eph.solarTerms, f0 = eph.firstSolarTermIndex;
  for (let k = dir === 1 ? t.solarTerm.index + 1 : t.solarTerm.index; dir === 1 ? k < terms.length : k >= 0; k += dir) {
    if ((f0 + k) % 2 === 1) return Math.max(0, Math.floor((dir === 1 ? terms[k]! - ms : ms - terms[k]!) / 1000));
  }
  throw new RangeError(`Target Jie out of bounds for ${ms}`);
}

function dvStartDetail(t: NormalizedBirthTemporal, secs: number): BaziDaiVanStartDetailIR {
  const tm = Math.floor(secs / 60), years = Math.floor(tm / 4320);
  let r = tm - years * 4320;
  const months = Math.floor(r / 360); r -= months * 360;
  const days = Math.floor(r / 12), hours = (r - days * 12) * 2, b = t.trueSolarTime;
  let sy = b.year + years, sm = b.month, sd = b.day;
  if (sm === 2 && sd > 28 && !((sy % 4 === 0 && sy % 100 !== 0) || sy % 400 === 0)) sd = 28;
  const totM = sy * 12 + (sm - 1) + months;
  sy = Math.floor(totM / 12); sm = (totM % 12) + 1; sd = Math.min(sd, getCivilMonthDays(sy, sm));
  const c = civilFromEpochDay(epochDayFromCivil(sy, sm, sd) + Math.floor((b.hour * 3600 + b.minute * 60 + b.second + (days * 24 + hours) * 3600) / 86400));
  return { years, months, days, hours, startSolarIso: formatIsoDate(c.year, c.month, c.day), startSolarYear: c.year, nominalStartAge: Math.max(1, c.year - b.year + 1) };
}

function computePhuUc(dmE: number, cls: BaziStrengthClass, sArr: readonly number[], tpls: Record<string, string>): BaziPhuUcDungThanIR {
  const sI = dmE, rI = (dmE + 4) % 5, oI = (dmE + 1) % 5, wI = (dmE + 2) % 5, fI = (dmE + 3) % 5;
  const thIdx: number[] = [];
  for (let i = 0; i < 5; i++) if (sArr[i]! < 800) thIdx.push(i);
  thIdx.sort((a, b) => sArr[a]! - sArr[b]!);
  const fav = (m: number) => cls === TV ? (m === oI || m === wI || m === fI) : cls === TN ? (m === rI || m === sI) : true;
  let bS = -1, bM = -1, bT = -1, bC = -1;
  for (let a = 0; a < 5; a++) {
    const b = (a + 2) % 5, m = (a + 1) % 5, c = sArr[a]! + sArr[b]! - sArr[m]!;
    if (sArr[a]! >= 2000 && sArr[b]! >= 2000 && sArr[m]! < 1200 && fav(m) && c > bC) { bS = a; bM = m; bT = b; bC = c; }
  }
  const desc = (xs: number[]) => xs.sort((a, b) => sArr[b]! - sArr[a]!), a5 = [0, 1, 2, 3, 4];
  let method: BaziPhuUcDungThanIR['method'], d: number, h: number, ks: number[], tKey: string;
  if (bM >= 0) {
    method = 'THONG_QUAN'; d = bM; tKey = 'thongQuan';
    if (cls === TV) { h = [bT, bS, oI, wI, fI].find((i) => i !== d && i !== rI && i !== sI)!; ks = [rI, sI]; }
    else if (cls === TN) { h = [bT, bS, rI, sI].find((i) => i !== d && i !== fI && i !== wI && i !== oI)!; ks = desc([fI, wI, oI]).slice(0, 2); }
    else { const st = sArr[bS]! >= sArr[bT]! ? bS : bT; h = st === bS ? bT : bS; const rem = desc(a5.filter((i) => i !== d && i !== h && i !== st)); ks = rem.length && sArr[rem[0]!]! >= 2000 ? [st, rem[0]!] : [st]; }
  } else if (cls === TV) {
    method = 'PHU_UC'; tKey = 'vuong'; d = (sArr[rI]! >= 2500 && sArr[oI]! < 1200) || sArr[oI]! < 800 ? oI : desc([oI, wI, fI])[0]!;
    h = d === oI ? wI : d === wI ? oI : wI; ks = [rI, sI];
  } else if (cls === TN) {
    method = 'PHU_UC'; tKey = 'nhuoc'; d = sArr[wI]! >= 2600 && sArr[sI]! <= sArr[rI]! ? sI : rI; h = d === rI ? sI : rI;
    ks = desc([fI, wI, oI]).slice(0, 2);
  } else {
    method = 'CAN_BANG_DIEU_TIET'; tKey = 'canBang'; const rk = [oI, wI, rI, fI].sort((a, b) => sArr[a]! - sArr[b]!);
    d = rk[0]!; h = rk[1]!; ks = [desc(a5.filter((i) => i !== d && i !== h))[0]!];
  }
  const du = E[d]!, hy = E[h]!, ky = ks.map((i) => E[i]!);
  return { method, dungThanElementVi: du, hyThanElementVi: hy, kyThanElementsVi: ky, thieuHanhElementsVi: thIdx.map((i) => E[i]!), summaryVi: fmt(tpls[tKey] ?? '', du, hy, ky.join(', ')) };
}

const thGrp = (b: number) => (b === 2 || b === 6 || b === 10 ? 0 : b === 8 || b === 0 || b === 4 ? 1 : b === 5 || b === 9 || b === 1 ? 2 : 3);

function computeThanSat(fps: readonly BaziPillarDetailIR[], dm: number, yb: number, mb: number, db: number, ax: BaziAxiomSpec): BaziThanSatEntryIR[] {
  const cat = ax.thanSatCatalog; if (!cat) return [];
  const out: BaziThanSatEntryIR[] = [], bm = (1 << fps[0]!.pillar.branchIndex) | (1 << fps[1]!.pillar.branchIndex) | (1 << fps[2]!.pillar.branchIndex) | (1 << fps[3]!.pillar.branchIndex);
  const add = (nameVi: string, t0: number, t1: number, category: 'cat' | 'hung' | 'trung', meaningVi: string) => {
    if ((bm & ((1 << t0) | (t1 >= 0 ? 1 << t1 : 0))) === 0) return;
    const pos: BaziPillarPosition[] = [], brVi: string[] = [];
    for (const p of fps) { const b = p.pillar.branchIndex; if (b === t0 || b === t1) { pos.push(p.position); if (!brVi.includes(p.pillar.branchVi)) brVi.push(p.pillar.branchVi); } }
    out.push({ nameVi, pillarPositions: pos, branchesVi: brVi, category, meaningVi });
  };
  const dp = fps[2]!;
  if (cat.khoiCuongLabels.includes(dp.pillar.labelVi)) out.push({ nameVi: 'Khôi Cương', pillarPositions: ['day'], branchesVi: [dp.pillar.branchVi], category: 'trung', meaningVi: cat.khoiCuongMeaningVi });
  for (let i = 0; i < cat.byStem.length; i++) {
    const [nm, ctg, rows, mng] = cat.byStem[i]!, r = rows[dm]!;
    add(nm, r[0]!, r[1] ?? -1, ctg, mng);
    if (i === 6) add('Thiên Y', floorMod(mb - 1, 12), -1, 'cat', cat.thienYMeaningVi);
  }
  const yg = thGrp(yb), dg = thGrp(db);
  for (const [nm, ctg, row, mng] of cat.byTamHop) add(nm, row[yg]!, row[dg]!, ctg, mng);
  return out;
}

interface Slot { pos: string; stem: number; branch: number }

function detectInter(slots: readonly Slot[], mb: number, ax: BaziAxiomSpec, focus?: string): BaziInteractionsIR {
  const ic = ax.interactionsCatalog, bEls = ax.branchElementsVi ?? [];
  if (!ic) return { stemInteractions: [], branchInteractions: [], summaryTags: [] };
  const sCnt = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  let brMask = 0;
  for (const s of slots) { sCnt[s.stem] = sCnt[s.stem]! + 1; brMask |= 1 << s.branch; }
  const stemInteractions: BaziStemInteractionIR[] = [], branchInteractions: BaziBranchInteractionIR[] = [];
  let thMask = 0;
  const tri = (b0: number, b1: number, b2: number, el: string, kind: 'TAM_HOP' | 'TAM_HOI', subtype: string | null, elIdx: number) => {
    const m = (1 << b0) | (1 << b1) | (1 << b2);
    if ((brMask & m) !== m) return;
    const f0 = slots.find((s) => s.branch === b0)!, f1 = slots.find((s) => s.branch === b1)!, f2 = slots.find((s) => s.branch === b2)!;
    if (focus && f0.pos !== focus && f1.pos !== focus && f2.pos !== focus) return;
    if (kind === TH) thMask |= 1 << elIdx;
    branchInteractions.push({ kind, positions: [f0.pos, f1.pos, f2.pos], branchesVi: [BRANCHES_VI[b0]!, BRANCHES_VI[b1]!, BRANCHES_VI[b2]!], resultElementVi: el, altElementVi: null, hoaStatus: mb === b0 || mb === b1 || mb === b2 || bEls[mb] === el ? HH : HB, subtype, overriddenByLucHop: false });
  };
  for (let ti = 0; ti < 4; ti++) { const [b0, b1, b2, el] = ic.tamHop[ti]!; tri(b0, b1, b2, el, TH, null, ti); }
  for (const [b0, b1, b2, el, sub] of ic.tamHoi) tri(b0, b1, b2, el, THO, sub, -1);

  const mEl = bEls[mb]!, tagSet = new Set<string>();
  for (const bi of branchInteractions) tagSet.add(bi.kind);
  for (let i = 0; i < slots.length; i++) for (let j = i + 1; j < slots.length; j++) {
    const a = slots[i]!, b = slots[j]!; if (focus && a.pos !== focus && b.pos !== focus) continue;
    const isAdjacent = Boolean(focus) || j === i + 1, pos = [a.pos, b.pos], s1 = a.stem, s2 = b.stem, b1 = a.branch, b2 = b.branch, br = [BRANCHES_VI[b1]!, BRANCHES_VI[b2]!];
    if (Math.abs(s1 - s2) === 5) {
      const h = ic.nguHop[s1 < s2 ? s1 : s2]!; tagSet.add('NGU_HOP');
      stemInteractions.push({ kind: 'NGU_HOP', positions: pos, stemsVi: [STEMS_VI[s1]!, STEMS_VI[s2]!], classicalNameVi: h[3], resultElementVi: h[2], hoaStatus: sCnt[h[0]]! + sCnt[h[1]]! >= 3 ? 'TRANH_HOP' : isAdjacent && h[4].includes(mb) ? HH : HB, isAdjacent });
    } else if (Math.abs(s1 - s2) === 6) {
      tagSet.add('THIEN_CAN_XUNG');
      stemInteractions.push({ kind: 'THIEN_CAN_XUNG', positions: pos, stemsVi: [STEMS_VI[s1]!, STEMS_VI[s2]!], classicalNameVi: 'Thiên Can Tương Xung', resultElementVi: null, hoaStatus: null, isAdjacent });
    }
    const pushB = (kind: BaziBranchInteractionIR['kind'], res: string | null = null, alt: string | null = null, hoa: 'HOP_HOA' | 'HOP_BAN' | null = null, sub: string | null = null, over = false) => {
      tagSet.add(kind); branchInteractions.push({ kind, positions: pos, branchesVi: br, resultElementVi: res, altElementVi: alt, hoaStatus: hoa, subtype: sub, overriddenByLucHop: over });
    };
    if ((b1 + b2) % 12 === 1) { const lh = ic.lucHop[LH_MAP[b1]!]!; pushB(LH, lh[2], lh[3], mEl === lh[2] || (lh[3] !== null && mEl === lh[3]) ? HH : HB); }
    if ((b1 + 6) % 12 === b2) pushB(LX, null, null, null, ic.lucXungSubs![b1 % 3]!);
    if (b1 !== b2 && (b1 & 3) === (b2 & 3)) {
      const thI = (4 - (b1 & 3)) & 3, th = ic.tamHop[thI]!, hasB = (x: number) => b1 === x || b2 === x;
      if ((thMask & (1 << thI)) === 0) pushB('BAN_TAM_HOP', th[3], null, null, ic.banTamHopSubs![hasB(th[0]) && hasB(th[1]) ? 0 : hasB(th[1]) ? 1 : 2]!);
    }
    const hinh = b1 === b2 ? (b1 === 4 || b1 === 6 || b1 === 9 || b1 === 11 ? 'TU_HINH' : null)
      : (b1 + b2 === 3 && (b1 === 0 || b2 === 0)) ? 'VO_LE'
      : (b1 % 3 === 2 && b2 % 3 === 2 && b1 !== 11 && b2 !== 11) ? 'VO_AN'
      : (b1 % 3 === 1 && b2 % 3 === 1 && b1 !== 4 && b2 !== 4) ? 'THI_THE' : null;
    if (hinh) pushB('TAM_HINH', null, null, null, hinh);
    if ((b1 + b2) % 12 === 7) pushB('LUC_HAI');
    if (b2 === (b1 + (b1 % 2 ? 3 : 9)) % 12) pushB('TUONG_PHA', null, null, null, null, (b1 + b2) % 12 === 1);
  }
  return { stemInteractions, branchInteractions, summaryTags: Array.from(tagSet).sort() };
}

export function castBaziChart(temporal: NormalizedBirthTemporal, gender: Gender, targetYear?: number): BaziChartIR {
  if (gender !== 'male' && gender !== 'female') throw new RangeError(`Invalid gender: ${String(gender)}`);
  if (targetYear !== undefined && (!Number.isInteger(targetYear) || targetYear < 1900 || targetYear > 2100)) throw new RangeError(`Invalid targetYear: ${targetYear}`);
  const ax = loadBaziAxiom(), bEls = ax.branchElementsVi ?? [], ps = temporal.pillars;
  const dmStem = ps.dayPillar.stemIndex, dmE = dmStem >> 1, dmElVi = E[dmE]!;
  const mBr = ps.baziMonthPillar.branchIndex, direction: 1 | -1 = (ps.baziYearPillar.stemIndex % 2 === 0) === (gender === 'male') ? 1 : -1;

  const yearPillar = mkPil(ax, dmStem, bEls, 'year', ps.baziYearPillar), monthPillar = mkPil(ax, dmStem, bEls, 'month', ps.baziMonthPillar);
  const dayPillar = mkPil(ax, dmStem, bEls, 'day', ps.dayPillar), hourPillar = mkPil(ax, dmStem, bEls, 'hour', ps.hourPillar);
  const fps = [yearPillar, monthPillar, dayPillar, hourPillar] as const;

  const rawE = [0, 0, 0, 0, 0];
  for (const p of fps) {
    const se = p.pillar.stemIndex >> 1; rawE[se] = rawE[se]! + 1_000_000;
    for (const h of p.hiddenStems) { const he = h.stemIndex >> 1; rawE[he] = rawE[he]! + h.weightBps * ax.seasonalMultiplierBps[E[he]!]![mBr]!; }
  }
  const tot = rawE[0]! + rawE[1]! + rawE[2]! + rawE[3]! + rawE[4]!;
  const rI = (dmE + 4) % 5, oI = (dmE + 1) % 5, wI = (dmE + 2) % 5, fI = (dmE + 3) % 5;
  const dayMasterScoreBps = Math.round(((rawE[dmE]! + rawE[rI]!) * 10_000) / tot), strengthClass = strOf(dayMasterScoreBps);
  const sArr: number[] = [], elementScoresBps: Record<string, number> = {};
  for (let i = 0; i < 5; i++) { const v = Math.round((rawE[i]! * 10_000) / tot); sArr.push(v); elementScoresBps[E[i]!] = v; }

  const secondsToTargetJie = secsToJie(temporal, direction), daiVanStartAgeMonths = Math.floor(secondsToTargetJie / 21_600);
  const daiVanStartDetail = dvStartDetail(temporal, secondsToTargetJie), daiVanStartAgeYears = daiVanStartDetail.nominalStartAge;
  const daiVan: BaziDaiVanIR[] = [];
  for (let idx = 0; idx < 10; idx++) {
    const k = idx + 1, p = mkPair(ps.baziMonthPillar.stemIndex + direction * k, mBr + direction * k);
    const sa = daiVanStartAgeYears + idx * 10, sy = daiVanStartDetail.startSolarYear + idx * 10, [tk0, tk1] = tkOf(p.stemIndex, p.branchIndex);
    daiVan.push({ index: k, pillar: p, startAge: sa, endAge: sa + 9, startYear: sy, endYear: sy + 9, stemTenGod: tgOf(ax, dmStem, p.stemIndex), napAmVi: ax.napAm60[sexagenaryIndex(p.stemIndex, p.branchIndex)]!.napAmVi, elementVi: E[p.stemIndex >> 1]!, truongSinhVi: tsOf(ax, dmStem, p.branchIndex), tuanKhongBranches: [tk0, tk1], tuanKhongVi: [BRANCHES_VI[tk0]!, BRANCHES_VI[tk1]!] });
  }

  const rawDh = ax.cungThongBaoGiamDieuHau[String(dmStem)]![String(mBr)]!;
  const dieuHau = { primaryGodStemIndices: [...rawDh.primaryGodStemIndices], primaryGodStemsVi: rawDh.primaryGodStemIndices.map((i) => STEMS_VI[i]!), summaryVi: rawDh.summaryVi };
  const phuUcDungThan = computePhuUc(dmE, strengthClass, sArr, ax.phuUcTemplatesVi ?? {});
  const taiYuan = mkPair(ps.baziMonthPillar.stemIndex + 1, mBr + 3);
  const mgSum = (floorMod(mBr - 2, 12) + 1) + (floorMod(ps.hourPillar.branchIndex - 2, 12) + 1), mgOff = (mgSum >= 14 ? 26 : 14) - mgSum;
  const mingGong = mkPair((ps.baziYearPillar.stemIndex + 1) * 2 + mgOff - 1, mgOff + 1);
  const thanSat = computeThanSat(fps, dmStem, ps.baziYearPillar.branchIndex, mBr, ps.dayPillar.branchIndex, ax);

  const nSlots: Slot[] = fps.map((p) => ({ pos: p.position, stem: p.pillar.stemIndex, branch: p.pillar.branchIndex }));
  const interactions = detectInter(nSlots, mBr, ax);
  const phaseIdx = PHASE_BY_DIFF[floorMod((ELEM_IDX.get(bEls[mBr]!) ?? 0) - dmE, 5)]!, dacLenh = phaseIdx <= 1;
  const stg = ax.trangSinhStagesVi!, rootedPositions: string[] = [];
  let expSup = 0;
  for (let i = 0; i < 4; i++) {
    const p = fps[i]!, pe = p.pillar.stemIndex >> 1;
    if (i !== 2 && (pe === dmE || pe === rI)) expSup++;
    if (p.hiddenStems.some((h) => h.stemIndex >> 1 === dmE && h.weightBps >= 300) || p.trangSinhVi === stg[0] || p.trangSinhVi === stg[3] || p.trangSinhVi === stg[4]) rootedPositions.push(p.position);
  }
  const dacDia = rootedPositions.length > 0, supportScoreBps = sArr[dmE]! + sArr[rI]!;
  const scOut = sArr[oI]!, scWlt = sArr[wI]!, scOff = sArr[fI]!, tietHaoKhacScoreBps = scOut + scWlt + scOff;
  const dacTro = expSup >= 1 || supportScoreBps >= 4500;

  let adj = 0;
  const isSup = (el: string | null) => el === dmElVi || el === E[rI];
  for (const si of interactions.stemInteractions) if (si.hoaStatus === HH) adj += isSup(si.resultElementVi) ? 300 : -200;
  for (const bi of interactions.branchInteractions) {
    if (bi.kind === TH || bi.kind === THO) adj += isSup(bi.resultElementVi) ? 400 : -250;
    else if (bi.kind === LH && bi.hoaStatus === HH) adj += isSup(bi.resultElementVi) ? 250 : -150;
    else if (bi.kind === LX && bi.positions.some((p) => rootedPositions.includes(p))) adj -= 100;
  }
  adj = Math.max(-1200, Math.min(1200, adj));
  const effBps = Math.max(0, Math.min(10_000, dayMasterScoreBps + adj));
  let sp: BaziSpecialPattern = 'NONE';
  if (!dacLenh && !dacDia && !expSup && effBps <= 2200) {
    if (scWlt >= scOff && scWlt >= scOut && scWlt >= 4200) sp = 'TONG_TAI';
    else if (scOff >= scWlt && scOff >= scOut && scOff >= 4200) sp = 'TONG_SAT';
    else if (scOut >= 4200) sp = 'TONG_NHI';
  } else if (effBps >= 8500 && scOff <= 400) sp = 'TONG_VUONG';
  else if (dacLenh && effBps >= 7800 && scOff <= 800) sp = 'CHUYEN_VUONG';

  const strengthBreakdown: BaziStrengthBreakdownIR = {
    dacLenh, monthPhaseVi: ax.monthPhaseByDiff![phaseIdx] ?? '', dacDia, rootedPositions, dacTro,
    supportScoreBps, tietHaoKhacScoreBps, interactionAdjustmentBps: adj, effectiveDayMasterScoreBps: effBps,
    effectiveStrengthClass: strOf(effBps), specialPattern: sp, specialPatternLabelVi: ax.specialPatternLabelsVi?.[sp] ?? sp,
  };

  const dhElVis: string[] = [];
  for (const i of dieuHau.primaryGodStemIndices) { const el = E[i >> 1]!; if (!dhElVis.includes(el)) dhElVis.push(el); }
  const syn = ax.synthesisTemplatesVi ?? {};
  let pMode: BaziDungThanSynthesisIR['priorityMode'] = 'PHU_UC_PRIMARY';
  let sD = phuUcDungThan.dungThanElementVi, sH = phuUcDungThan.hyThanElementVi, sK = [...phuUcDungThan.kyThanElementsVi], sum = '';
  if (sp !== 'NONE') {
    pMode = 'TONG_CACH';
    const [di, hi, k1, k2] = ax.interactionsCatalog!.tongSpec![sp]!;
    sD = E[(dmE + di) % 5]!; sH = E[(dmE + hi) % 5]!; sK = [E[(dmE + k1) % 5]!, E[(dmE + k2) % 5]!];
    sum = fmt(syn.tongCach ?? '', strengthBreakdown.specialPatternLabelVi, sD, sH, sK.join(', '));
  } else if (dhElVis.includes(sD)) {
    pMode = 'CONVERGENT';
    if (dhElVis.length > 1 && !sK.includes(dhElVis[1]!) && dhElVis[1] !== sD) sH = dhElVis[1]!;
    sum = fmt(syn.convergent ?? '', sD, phuUcDungThan.method, sH);
  } else if ([11, 0, 1, 5, 6, 7].includes(mBr) && dhElVis.length && phuUcDungThan.method !== 'THONG_QUAN') {
    pMode = 'DIEU_HAU_PRIMARY'; sD = dhElVis[0]!; sH = phuUcDungThan.dungThanElementVi; sK = sK.filter((e) => e !== sD);
    sum = fmt(syn.dieuHauPrimary ?? '', sD, sH);
  } else {
    if (dhElVis.length && dhElVis[0] !== sD && !sK.includes(dhElVis[0]!)) sH = dhElVis[0]!;
    sum = fmt(syn.phuUcPrimary ?? '', sD, dhElVis[0] ?? sH);
  }
  const dungThanSynthesis: BaziDungThanSynthesisIR = {
    priorityMode: pMode, dungThanElementVi: sD, hyThanElementVi: sH,
    nhanThanElementVi: E.find((e) => e !== sD && e !== sH && !sK.includes(e)) ?? E.find((e) => e !== sD) ?? dmElVi,
    kyThanElementsVi: sK, dieuHauPrimaryStemsVi: dieuHau.primaryGodStemsVi,
    thongQuanElementVi: phuUcDungThan.method === 'THONG_QUAN' ? phuUcDungThan.dungThanElementVi : null, specialPattern: sp, benhDuocSummaryVi: sum,
  };

  let luuNien: BaziLuuNienIR | null = null;
  const luuNguyet: BaziLuuNguyetIR[] = [];
  if (targetYear !== undefined) {
    const tyS = floorMod(targetYear - 4, 10), tyB = floorMod(targetYear - 4, 12), dv = daiVan.find((x) => targetYear >= x.startYear && targetYear <= x.endYear) ?? null;
    const lnSlots: Slot[] = [...nSlots, ...(dv ? [{ pos: 'dai_van', stem: dv.pillar.stemIndex, branch: dv.pillar.branchIndex }] : []), { pos: 'luu_nien', stem: tyS, branch: tyB }];
    const lnBase = (s: number, b: number) => ({ stemElementVi: E[s >> 1]!, branchElementVi: bEls[b]!, stemTenGod: tgOf(ax, dmStem, s), truongSinhVi: tsOf(ax, dmStem, b) });
    luuNien = {
      targetYear, pillar: mkPair(tyS, tyB), ...lnBase(tyS, tyB), hiddenStems: mkHidden(ax, dmStem, tyB), napAmVi: ax.napAm60[sexagenaryIndex(tyS, tyB)]!.napAmVi,
      nominalAge: targetYear - temporal.trueSolarTime.year + 1, activeDaiVanIndex: dv?.index ?? null, activeDaiVanPillar: dv?.pillar ?? null,
      interactions: detectInter(lnSlots, mBr, ax, 'luu_nien'),
    };
    const janS = ((tyS % 5) * 2 + 2) % 10, terms = ax.interactionsCatalog?.luuNguyetSolarTermsVi ?? [];
    for (let m = 0; m < 12; m++) {
      const mS = (janS + m) % 10, mB = (2 + m) % 12;
      luuNguyet.push({ index: m + 1, solarTermStartVi: terms[m] ?? '', pillar: mkPair(mS, mB), ...lnBase(mS, mB), interactions: detectInter([...lnSlots, { pos: 'luu_nguyet', stem: mS, branch: mB }], mBr, ax, 'luu_nguyet') });
    }
  }

  const koppen = temporal.location.koppenZone;
  const climateAuditNote = (koppen && ax.climateAuditNotes && Object.hasOwn(ax.climateAuditNotes, koppen) ? ax.climateAuditNotes[koppen] : undefined) ?? ax.defaultClimateAuditNote ?? '';

  return {
    gender, direction, dayMasterStemIndex: dmStem, dayMasterStemVi: STEMS_VI[dmStem]!, dayMasterElementVi: dmElVi,
    yearPillar, monthPillar, dayPillar, hourPillar, dayMasterScoreBps, strengthClass, elementScoresBps,
    secondsToTargetJie, daiVanStartAgeMonths, daiVanStartAgeYears, daiVanStartDetail, daiVan, dieuHau,
    phuUcDungThan, taiYuan, mingGong, thanSat, interactions, strengthBreakdown, dungThanSynthesis, luuNien, luuNguyet, climateAuditNote,
  };
}
