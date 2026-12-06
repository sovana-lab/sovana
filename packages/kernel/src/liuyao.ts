import { BRANCHES_VI, STEMS_VI, floorMod, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadLiuyaoAxiom } from './store.js';
import type {
  LiuyaoAxiomSpec, LiuyaoCastMethod, LiuyaoChartIR, LiuyaoDungThanAnalysisIR, LiuyaoDungThanSource,
  LiuyaoFocusRelative, LiuyaoHexagramSpec, LiuyaoHexagramSummaryIR, LiuyaoLineIR, LiuyaoLineValue,
  LiuyaoNguyetPhaStatus, LiuyaoPhucThanIR, LiuyaoSeasonStrength, LiuyaoStructuralMode, LiuyaoTuanKhongKind,
} from './types.js';

const TT_BITS3 = [0, 7, 3, 5, 1, 6, 2, 4] as const;
const ELS = ['Mộc', 'Hỏa', 'Thổ', 'Kim', 'Thủy'] as const;
const EL_IDX = new Map<string, number>(ELS.map((e, i) => [e, i]));
const PHASE_DIFF = [0, 2, 3, 4, 1] as const;
const RELS_DIFF = ['Huynh Đệ', 'Tử Tôn', 'Thê Tài', 'Quan Quỷ', 'Phụ Mẫu'] as const;
const ALL_RELS = ['Phụ Mẫu', 'Huynh Đệ', 'Tử Tôn', 'Thê Tài', 'Quan Quỷ'] as const;
const VALID_FOCUS = new Set<string>([...ALL_RELS, 'Thế', 'Ứng']);
const NPB: LiuyaoNguyetPhaStatus = 'NGUYET_PHA_BROKEN', NPR: LiuyaoNguyetPhaStatus = 'NGUYET_PHA_RESCUED';
const CK: LiuyaoTuanKhongKind = 'CHAN_KHONG', GK: LiuyaoTuanKhongKind = 'GIA_KHONG';
const LH: LiuyaoStructuralMode = 'LUC_HOP', LX: LiuyaoStructuralMode = 'LUC_XUNG', TW: LiuyaoStructuralMode = 'THUONG';
const HD = 'HUU_DUNG', VD = 'VO_DUNG', gen = (a: number, b: number) => (a + 1) % 5 === b, ctr = (a: number, b: number) => (a + 2) % 5 === b;

export function computeLiuyaoRelativeVi(houseElementVi: string, lineElementVi: string): string {
  const h = EL_IDX.get(houseElementVi), l = EL_IDX.get(lineElementVi);
  if (h === undefined || l === undefined) throw new Error(`Unknown element: ${houseElementVi} / ${lineElementVi}`);
  return RELS_DIFF[floorMod(l - h, 5)]!;
}

const toSummary = (s: LiuyaoHexagramSpec): LiuyaoHexagramSummaryIR => ({
  bitsIndex: s.bitsIndex, code6bit: s.code6bit, kingWenNumber: s.kingWenNumber, nameVi: s.nameVi,
  upperTrigram: s.upperTrigram, lowerTrigram: s.lowerTrigram, houseNameVi: s.houseNameVi,
  houseElementVi: s.houseElementVi, generationType: s.generationType, theLine: s.theLine, ungLine: s.ungLine,
});

export function deriveMaiHoaLines(t: NormalizedBirthTemporal): [LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue] {
  const yb = t.pillars.lunarYearPillar.branchIndex, m = t.lunarActive.effectiveLunarMonth, d = t.lunarActive.lunarDay, hb = t.trueSolarTime.shichenBranch;
  const u = (yb + 1 + m + d) % 8, lo = (u + hb + 1) % 8, mv = ((yb + 1 + m + d + hb + 1) % 6) || 6, b6 = TT_BITS3[lo]! | (TT_BITS3[u]! << 3);
  return Array.from({ length: 6 }, (_, i) => { const y = ((b6 >> i) & 1) === 1; return i + 1 === mv ? (y ? 9 : 6) : y ? 7 : 8; }) as [LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue, LiuyaoLineValue];
}

const stage4At = (ax: LiuyaoAxiomSpec, el: string, br: number): string | null => {
  const row = ax.trangSinhByElement && Object.hasOwn(ax.trangSinhByElement, el) ? ax.trangSinhByElement[el] : undefined;
  const idx = row ? row.indexOf(br) : -1;
  return idx >= 0 ? (ax.stage4LabelsVi?.[idx] ?? null) : null;
};

export function analyzeLiuyaoFocusTarget(
  chart: Pick<LiuyaoChartIR, 'primaryHexagram' | 'monthBranchIndex' | 'nhatThanBranch' | 'lines' | 'phucThan'>,
  focusRelative: LiuyaoFocusRelative | null | undefined,
  bEls?: readonly string[],
): LiuyaoDungThanAnalysisIR {
  const els = bEls ?? loadLiuyaoAxiom().branchElementsVi ?? [], fRel: LiuyaoFocusRelative | null = focusRelative ?? null, tgt: LiuyaoFocusRelative = fRel ?? 'Thế';
  const mEl = EL_IDX.get(els[chart.monthBranchIndex]!)!, dEl = EL_IDX.get(els[chart.nhatThanBranch]!)!, axS = loadLiuyaoAxiom().seasonStrengthLabels ?? [];
  const match = tgt === 'Thế' ? chart.lines.filter((l) => l.isThe) : tgt === 'Ứng' ? chart.lines.filter((l) => l.isUng) : chart.lines.filter((l) => l.relativeVi === tgt);

  let src: LiuyaoDungThanSource, prim: number | null = null, nums: number[] = [], luongHien = false, dElVi = '';
  if (match.length > 0) {
    src = 'HEXAGRAM_LINE'; nums = match.map((l) => l.lineNumber); luongHien = match.length > 1;
    const rnk = (l: LiuyaoLineIR) => (l.isMoving ? 0 : 16) + (l.isThe ? 0 : l.isUng ? 4 : 8) + (l.nguyetPhaStatus === NPB || l.isNhatPha || l.tuanKhongKind === CK ? 2 : 0) + (l.seasonStrength === axS[0] || l.seasonStrength === axS[1] ? 0 : 1);
    const top = [...match].sort((a, b) => rnk(a) - rnk(b) || a.lineNumber - b.lineNumber)[0]!;
    prim = top.lineNumber; dElVi = top.elementVi;
  } else {
    const tEl = (EL_IDX.get(chart.primaryHexagram.houseElementVi)! + Math.max(0, RELS_DIFF.indexOf(tgt as (typeof RELS_DIFF)[number]))) % 5;
    dElVi = ELS[tEl]!;
    if (mEl === tEl || dEl === tEl) src = 'NHAT_NGUYET';
    else { src = 'PHUC_THAN'; prim = chart.phucThan.find((p) => p.missingRelativeVi === tgt)?.lineNumber ?? null; }
  }
  const ed = EL_IDX.get(dElVi)!, hEl = chart.primaryHexagram.houseElementVi;
  const [de, ne, ke, ce] = [ELS[ed]!, ELS[(ed + 4) % 5]!, ELS[(ed + 3) % 5]!, ELS[(ed + 2) % 5]!];
  return {
    focusRelative: fRel, effectiveTargetVi: tgt, dungThanSource: src, primaryDungThanLine: prim, dungThanLineNumbers: nums, isLuongHien: luongHien,
    dungThanElementVi: de, nguyenThanElementVi: ne, kyThanElementVi: ke, cuuThanElementVi: ce,
    dungThanRelativeVi: computeLiuyaoRelativeVi(hEl, de), nguyenThanRelativeVi: computeLiuyaoRelativeVi(hEl, ne),
    kyThanRelativeVi: computeLiuyaoRelativeVi(hEl, ke), cuuThanRelativeVi: computeLiuyaoRelativeVi(hEl, ce),
  };
}

export function castLiuyaoChart(temporal: NormalizedBirthTemporal, lineValues: readonly LiuyaoLineValue[], method: LiuyaoCastMethod = 'manual-lines', focusRelative?: LiuyaoFocusRelative | null): LiuyaoChartIR {
  if (lineValues.length !== 6) throw new RangeError(`Liuyao requires 6 lines; got ${lineValues.length}`);
  for (let i = 0; i < 6; i++) if (![6, 7, 8, 9].includes(lineValues[i]!)) throw new RangeError(`Invalid line ${i + 1}: ${lineValues[i]}`);
  if (focusRelative != null && (typeof focusRelative !== 'string' || !VALID_FOCUS.has(focusRelative))) throw new RangeError(`Invalid focusRelative: ${String(focusRelative)}`);

  const ax = loadLiuyaoAxiom(), bEls = ax.branchElementsVi ?? [], sLbl = (ax.seasonStrengthLabels ?? []) as readonly LiuyaoSeasonStrength[];
  const tLbl = ax.transformationLabels ?? [], tien = new Set(ax.tienThanPairs ?? []), thoai = new Set(ax.thoaiThanPairs ?? []);
  let pBits = 0, tBits = 0; const movingLines: number[] = [];
  for (let i = 0; i < 6; i++) { const v = lineValues[i]!; if (v === 7 || v === 9) pBits |= 1 << i; if (v === 7 || v === 6) tBits |= 1 << i; if (v === 6 || v === 9) movingLines.push(i + 1); }

  const pSpec = ax.hexagramsByBits[pBits]!, tSpec = ax.hexagramsByBits[tBits]!;
  const dStem = temporal.pillars.dayPillar.stemIndex, dBr = temporal.pillars.dayPillar.branchIndex, mBr = temporal.pillars.baziMonthPillar.branchIndex;
  const npBr = floorMod(mBr + 6, 12), tk0 = floorMod(dBr + 9 - dStem + 1, 12), tk1 = floorMod(dBr + 9 - dStem + 2, 12);
  const beasts = ax.sixBeastsByDayStem[String(dStem)]!, mEl = EL_IDX.get(bEls[mBr]!)!, dEl = EL_IDX.get(bEls[dBr]!)!;
  const lBr = pSpec.lineBranches, lEl = pSpec.lineElementsVi, lElIdx = lEl.map((e) => EL_IDX.get(e)!), isMv = lineValues.map((v) => v === 6 || v === 9);

  const pHop = (a: number, b: number) => (a + b) % 12 === 1;
  const lines: LiuyaoLineIR[] = Array.from({ length: 6 }, (_, i) => {
    const raw = lineValues[i]!, mv = isMv[i]!, b = lBr[i]!, eVi = lEl[i]!, eIdx = lElIdx[i]!, pIdx = PHASE_DIFF[floorMod(mEl - eIdx, 5)]!;
    const isTk = b === tk0 || b === tk1, isNp = b === npBr, isDayH = b === dBr || gen(dEl, eIdx) || dEl === eIdx || pHop(b, dBr);
    const hasMvS = isMv.some((m, j) => j !== i && m && (gen(lElIdx[j]!, eIdx) || pHop(lBr[j]!, b))), isStrong = pIdx <= 1 || b === mBr || isDayH || hasMvS;
    const tuanKhongKind: LiuyaoTuanKhongKind = !isTk ? 'NONE' : ((pIdx === 4 && ![1, 4, 7, 10].includes(mBr)) || isNp) && !mv && !isDayH && !hasMvS ? CK : mv || isStrong ? GK : CK;
    const nguyetPhaStatus: LiuyaoNguyetPhaStatus = !isNp ? 'NONE' : mv || isDayH || hasMvS || b === mBr ? NPR : NPB;
    const isNhatXung = floorMod(dBr + 6, 12) === b, tb = mv ? tSpec.lineBranches[i]! : null, teVi = mv ? tSpec.lineElementsVi[i]! : null;
    const tags: string[] = [];
    if (mv && tb !== null && teVi !== null) {
      const te = EL_IDX.get(teVi)!, pair = `${b}->${tb}`, st4 = ax.trangSinhByElement && Object.hasOwn(ax.trangSinhByElement, eVi) ? ax.trangSinhByElement[eVi] : undefined;
      [tien.has(pair), thoai.has(pair), gen(te, eIdx), ctr(te, eIdx), Boolean(st4 && tb === st4[2]), pHop(b, tb), (b + 6) % 12 === tb, Boolean(st4 && tb === st4[3]), tb === tk0 || tb === tk1, tb === npBr]
        .forEach((ok, ti) => { if (ok && tLbl[ti]) tags.push(tLbl[ti]!); });
    }
    return {
      lineNumber: i + 1, rawValue: raw, isYang: raw === 7 || raw === 9, isMoving: mv, isThe: i + 1 === pSpec.theLine, isUng: i + 1 === pSpec.ungLine,
      stemIndex: pSpec.lineStems[i]!, stemVi: STEMS_VI[pSpec.lineStems[i]!]!, branchIndex: b, branchVi: BRANCHES_VI[b]!, elementVi: eVi,
      relativeVi: pSpec.lineRelativesVi[i]!, beastVi: beasts[i]!, isTuanKhong: isTk, isNguyetPha: isNp,
      transformedBranchIndex: tb, transformedBranchVi: tb !== null ? BRANCHES_VI[tb]! : null, transformedElementVi: teVi,
      transformedRelativeVi: teVi ? computeLiuyaoRelativeVi(pSpec.houseElementVi, teVi) : null,
      seasonStrength: sLbl[pIdx]!, monthStage4Vi: stage4At(ax, eVi, mBr), dayStage4Vi: stage4At(ax, eVi, dBr),
      tuanKhongKind, nguyetPhaStatus, isNhatXung, isAmDong: !mv && isNhatXung && isStrong, isNhatPha: !mv && isNhatXung && !isStrong,
      isDongTan: mv && isNhatXung && !isStrong, transformationTags: tags,
    };
  });

  const pure = ax.hexagramsByBits.find((h) => h.houseNameVi === pSpec.houseNameVi && h.upperTrigram === h.lowerTrigram);
  if (!pure) throw new Error(`Pure base not found for '${pSpec.houseNameVi}'`);

  const phucThan: LiuyaoPhucThanIR[] = [], presRels = new Set(pSpec.lineRelativesVi), missing = new Set(ALL_RELS.filter((r) => !presRels.has(r))), msgs = Object.values(ax.phucThanReasonsVi ?? {}), st4L = ax.stage4LabelsVi ?? [];
  if (missing.size > 0) for (let i = 0; i < 6; i++) {
    const bRel = pure.lineRelativesVi[i]!;
    if (!missing.has(bRel as (typeof ALL_RELS)[number])) continue;
    const pb = pure.lineBranches[i]!, pEl = pure.lineElementsVi[i]!, peIdx = EL_IDX.get(pEl)!, phi = lines[i]!, feIdx = EL_IDX.get(phi.elementVi)!;
    const phiSinh = gen(feIdx, peIdx), phiKhac = ctr(feIdx, peIdx), phucKhac = ctr(peIdx, feIdx);
    const mH = pb === mBr || gen(mEl, peIdx) || PHASE_DIFF[floorMod(mEl - peIdx, 5)]! <= 1, dH = pb === dBr || gen(dEl, peIdx) || pHop(pb, dBr);
    const mvH = lines.some((l) => l.isMoving && (gen(EL_IDX.get(l.elementVi)!, peIdx) || pHop(l.branchIndex, pb)));
    const fWk = phi.isTuanKhong || phi.isNguyetPha || PHASE_DIFF[floorMod(mEl - feIdx, 5)]! >= 2 || [phi.monthStage4Vi, phi.dayStage4Vi].some((v) => v === st4L[2] || v === st4L[3]);
    const fCl = (phi.branchIndex + 6) % 12 === mBr || (phi.branchIndex + 6) % 12 === dBr || ctr(mEl, feIdx) || ctr(dEl, feIdx);
    const pEW = (pb === tk0 || pb === tk1 || pb === npBr) && !(mH || dH || mvH), pAt = ctr(mEl, peIdx) || ctr(dEl, peIdx) || (pb + 6) % 12 === dBr || pb === npBr;
    const fBlk = phiKhac && !phi.isTuanKhong && !phi.isNguyetPha && PHASE_DIFF[floorMod(mEl - feIdx, 5)]! <= 1;
    const reasonsVi = [phiSinh, phiKhac, phucKhac, mH, dH, mvH, fWk, fCl, pEW, pAt].flatMap((ok, fi) => (ok && msgs[fi] ? [msgs[fi]!] : []));
    phucThan.push({
      lineNumber: i + 1, missingRelativeVi: bRel, stemIndex: pure.lineStems[i]!, branchIndex: pb, branchVi: BRANCHES_VI[pb]!, elementVi: pEl,
      phiThanBranchVi: phi.branchVi, phiThanElementVi: phi.elementVi, phiThanRelativeVi: phi.relativeVi,
      phiSinhPhuc: phiSinh, phiKhacPhuc: phiKhac, phucKhacPhi: phucKhac,
      status: fBlk || pEW || (pAt && !mH && !dH && !mvH) ? VD : (mH || dH || phiSinh || mvH || fWk || fCl) ? HD : VD, reasonsVi,
    });
  }

  const pHex = toSummary(pSpec), tHex = toSummary(tSpec), hasMv = movingLines.length > 0;
  const dungThanAnalysis = analyzeLiuyaoFocusTarget({ primaryHexagram: pHex, monthBranchIndex: mBr, nhatThanBranch: dBr, lines, phucThan }, focusRelative, bEls);
  const modeOf = (brs: readonly number[]): LiuyaoStructuralMode =>
    [0, 1, 2].every((i) => (brs[i]! + brs[i + 3]!) % 12 === 1) ? LH : [0, 1, 2].every((i) => (brs[i]! + 6) % 12 === brs[i + 3]!) ? LX : TW;
  const pm = modeOf(lBr), tm = hasMv ? modeOf(tSpec.lineBranches) : null;
  const chkTri = (st: number, mod: number) => [0, 1, 2].some((k) => isMv[st + k]) && [0, 1, 2].every((k) => mod ? (lBr[st + k]! + 6) % 12 === tSpec.lineBranches[st + k]! : lBr[st + k]! === tSpec.lineBranches[st + k]!);
  const isPhan = hasMv && (chkTri(0, 1) || chkTri(3, 1)), isPhuc = hasMv && (chkTri(0, 0) || chkTri(3, 0)), isDu = pSpec.generationType === 'Du Hồn', isQuy = pSpec.generationType === 'Quy Hồn';
  const tagL = ax.summaryTagLabels ?? [];
  const summaryTags = [pm === LH, pm === LX, tm === LH, tm === LX, pm === LX && tm === LH, pm === LH && tm === LX, isPhan, isPhuc, isDu, isQuy, !hasMv].flatMap((ok, ti) => (ok && tagL[ti] ? [tagL[ti]!] : []));

  return {
    method, lineValues: [...lineValues], primaryHexagram: pHex, transformedHexagram: tHex, hasMovingLines: hasMv,
    movingLines, monthBranchIndex: mBr, nguyetPhaBranch: npBr, nhatThanBranch: dBr, tuanKhongBranches: [tk0, tk1],
    lines, phucThan, dungThanAnalysis,
    hexagramDiagnostics: { primaryStructuralMode: pm, transformedStructuralMode: tm, isPhanNgam: isPhan, isPhucNgam: isPhuc, isDuHon: isDu, isQuyHon: isQuy, summaryTags },
  };
}
