import { floorMod } from 'sovana-geo-time';
import {
  castZiweiChart,
  detectPalaceTuHoa,
  findZiweiPalace,
  getPalaceGroup,
  normalizePalaceKey,
  resolveLaiNhanCung,
  resolveSihuaPlacements,
  type ChartIR,
  type ZiweiChartIR,
  type ZiweiPalaceIR,
  type ZiweiSilo,
} from 'sovana-kernel';
import { loadSampleRules, loadTerminologyVi } from './store.js';
import type {
  ConditionAST,
  IsomorphicContextFilter,
  LiuyaoStateFlag,
  LiuyaoTheUngRelation,
  ParaconsistentConflict,
  ProvenanceNode,
  RuleIR,
  RuleSilo,
  SolverReportIR,
} from './types.js';

const cmpStr = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

function sortedUnique(items: readonly string[]): string[] {
  return items.length === 0 ? [] : Array.from(new Set(items)).sort(cmpStr);
}

const ELEMENT_INDEX = new Map<string, number>([
  ['Mộc', 0],
  ['Hỏa', 1],
  ['Thổ', 2],
  ['Kim', 3],
  ['Thủy', 4],
]);

const TAG_BY_DIAG = new Map<string, string>([
  ['HOA_TIEN_THAN', 'Hóa Tiến'],
  ['HOA_THOAI_THAN', 'Hóa Thoái'],
  ['HOA_HOI_DAU_SINH', 'Hồi Đầu Sinh'],
  ['HOA_HOI_DAU_KHAC', 'Hồi Đầu Khắc'],
  ['HOA_MO', 'Hóa Mộ'],
  ['HOA_TUYET', 'Hóa Tuyệt'],
]);

const optStr = (v: unknown): string | null | false =>
  v == null || v === '' ? null : typeof v === 'string' ? v : false;

const BRANCH_ELEMENT_INDEX: readonly number[] = [4, 2, 0, 0, 2, 1, 1, 2, 3, 3, 2, 4];

const TIEN_THAN_PAIRS: ReadonlySet<string> = new Set([
  '11->0',
  '2->3',
  '5->6',
  '8->9',
  '1->4',
  '4->7',
  '7->10',
]);

const THOAI_THAN_PAIRS: ReadonlySet<string> = new Set([
  '0->11',
  '3->2',
  '6->5',
  '9->8',
  '4->1',
  '7->4',
  '10->7',
]);

const findPalaceByBranch = (ziwei: ZiweiChartIR, branchIndex: number): ZiweiPalaceIR | undefined => {
  const b = floorMod(branchIndex, 12);
  return ziwei.palaces.find((p) => p.branchIndex === b);
};

function palaceHasStarOrTransform(palace: ZiweiPalaceIR, starOrTransform: string): boolean {
  for (const s of palace.majorStars) {
    if (s.name === starOrTransform || s.sihuaTransform === starOrTransform) return true;
  }
  for (const s of palace.minorStars) {
    if (s.name === starOrTransform || s.sihuaTransform === starOrTransform) return true;
  }
  return (
    palace.thaiTueStar === starOrTransform ||
    palace.trangSinhStar === starOrTransform ||
    palace.bacSyStar === starOrTransform
  );
}

const bacPhaiCache = new WeakMap<ChartIR, ZiweiChartIR>();

function selectZiweiChart(
  chart: ChartIR,
  ruleSilo: RuleSilo,
  explicitSilo?: ZiweiSilo | undefined,
): { siloId: ZiweiSilo; ziwei: ZiweiChartIR } {
  const siloId: ZiweiSilo =
    explicitSilo ||
    (ruleSilo === 'toan-thu' || ruleSilo === 'bac-phai-phi-tinh' ? ruleSilo : 'nam-phai');
  if (siloId === 'toan-thu') return { siloId, ziwei: chart.ziweiToanThu };
  if (siloId === 'bac-phai-phi-tinh') {
    let ziwei = chart.ziweiBacPhaiPhiTinh ?? bacPhaiCache.get(chart);
    if (!ziwei) {
      ziwei = castZiweiChart(
        chart.temporal,
        chart.gender,
        'bac-phai-phi-tinh',
        chart.ziweiNamPhai.luuNien?.targetYear,
      );
      bacPhaiCache.set(chart, ziwei);
    }
    return { siloId, ziwei };
  }
  return { siloId, ziwei: chart.ziweiNamPhai };
}

function baziHasTenGod(chart: ChartIR, tenGod: string): boolean {
  const { yearPillar, monthPillar, dayPillar, hourPillar } = chart.bazi;
  for (const p of [yearPillar, monthPillar, dayPillar, hourPillar]) {
    if (p.position !== 'day' && p.stemTenGod === tenGod) return true;
    if (p.hiddenStems.some((hs) => hs.tenGod === tenGod)) return true;
  }
  return false;
}

const elStep = (fromEl: string | null | undefined, toEl: string | null | undefined, step: number): boolean => {
  if (!fromEl || !toEl) return false;
  const a = ELEMENT_INDEX.get(fromEl);
  const b = ELEMENT_INDEX.get(toEl);
  return a !== undefined && b !== undefined && (a + step) % 5 === b;
};

function computeTheUngRelation(chart: ChartIR): LiuyaoTheUngRelation | null {
  const ly = chart.liuyao;
  if (!ly) return null;
  const theLine = ly.lines.find((l) => l.isThe);
  const ungLine = ly.lines.find((l) => l.isUng);
  if (!theLine || !ungLine) return null;
  const eThe = ELEMENT_INDEX.get(theLine.elementVi);
  const eUng = ELEMENT_INDEX.get(ungLine.elementVi);
  if (eThe === undefined || eUng === undefined) return null;
  if (eThe === eUng) return 'TY_HOA';
  if ((eThe + 1) % 5 === eUng) return 'THE_SINH_UNG';
  if ((eUng + 1) % 5 === eThe) return 'UNG_SINH_THE';
  if ((eThe + 2) % 5 === eUng) return 'THE_KHAC_UNG';
  return 'UNG_KHAC_THE';
}

function evalLiuyaoFlag(chart: ChartIR, flag: LiuyaoStateFlag): boolean {
  const ly = chart.liuyao;
  if (!ly) return false;
  const theLine = ly.lines.find((l) => l.isThe);
  const ungLine = ly.lines.find((l) => l.isUng);
  const isTheVT = (): boolean => {
    if (!theLine) return false;
    const eThe = ELEMENT_INDEX.get(theLine.elementVi);
    const eMonth = BRANCH_ELEMENT_INDEX[floorMod(ly.monthBranchIndex, 12)];
    return eThe !== undefined && eMonth !== undefined && (eThe === eMonth || (eMonth + 1) % 5 === eThe);
  };

  switch (flag) {
    case 'theTuanKhong':
      return Boolean(theLine?.isTuanKhong);
    case 'theNguyetPha':
      return Boolean(theLine?.isNguyetPha);
    case 'ungTuanKhong':
      return Boolean(ungLine?.isTuanKhong);
    case 'ungNguyetPha':
      return Boolean(ungLine?.isNguyetPha);
    case 'theDong':
      return Boolean(theLine?.isMoving);
    case 'ungDong':
      return Boolean(ungLine?.isMoving);
    case 'hoaTienThan':
    case 'hoaThoaiThan': {
      const pairs = flag === 'hoaTienThan' ? TIEN_THAN_PAIRS : THOAI_THAN_PAIRS;
      return ly.lines.some(
        (l) => l.isMoving && l.transformedBranchIndex !== null && pairs.has(`${l.branchIndex}->${l.transformedBranchIndex}`),
      );
    }
    case 'hoaHoiDauSinh':
    case 'hoaHoiDauKhac': {
      const step = flag === 'hoaHoiDauSinh' ? 1 : 2;
      return ly.lines.some((l) => l.isMoving && elStep(l.transformedElementVi, l.elementVi, step));
    }
    case 'theVuongTuong':
      return Boolean(theLine && isTheVT());
    case 'theHuuTu': {
      if (!theLine) return false;
      const eThe = ELEMENT_INDEX.get(theLine.elementVi);
      const eMonth = BRANCH_ELEMENT_INDEX[floorMod(ly.monthBranchIndex, 12)];
      return eThe !== undefined && eMonth !== undefined && !(eThe === eMonth || (eMonth + 1) % 5 === eThe);
    }
    case 'hasPhucThan':
      return ly.phucThan.length > 0;
    case 'phiSinhPhuc':
      return ly.phucThan.some((p) => elStep(p.phiThanElementVi, p.elementVi, 1));
    case 'phiKhacPhuc':
      return ly.phucThan.some((p) => elStep(p.phiThanElementVi, p.elementVi, 2));
    case 'phiLamKhongPha':
      return ly.phucThan.some((p) => {
        const line = ly.lines[p.lineNumber - 1];
        return line !== undefined && (line.isTuanKhong || line.isNguyetPha);
      });
    case 'theAmDong':
      return Boolean(theLine && !theLine.isMoving && isTheVT() && floorMod(ly.nhatThanBranch + 6, 12) === theLine.branchIndex);
  }
}

interface EvalOutcome {
  matched: boolean;
  cost: number;
  parents: string[];
  facts: string[];
}

const UNMATCHED: EvalOutcome = { matched: false, cost: 0, parents: [], facts: [] };
const ok = (fact: string, cost = 0, parents: string[] = []): EvalOutcome => ({
  matched: true,
  cost,
  parents,
  facts: [fact],
});

function evaluateCondition(
  cond: ConditionAST,
  chart: ChartIR,
  ruleSilo: RuleSilo,
  derivedMap: ReadonlyMap<string, ProvenanceNode>,
): EvalOutcome {
  switch (cond.op) {
    case 'year_stem_in': {
      const yStem =
        ruleSilo === 'bazi'
          ? chart.temporal.pillars.baziYearPillar.stemIndex
          : chart.temporal.pillars.lunarYearPillar.stemIndex;
      return cond.stems.includes(yStem) ? ok(`stem:year:${yStem}`) : UNMATCHED;
    }
    case 'bazi_strength_is':
      return chart.bazi.strengthClass === cond.value ? ok(`bazi:strength:${cond.value}`) : UNMATCHED;
    case 'day_stem_in': {
      const dStem = chart.temporal.pillars.dayPillar.stemIndex;
      return cond.stems.includes(dStem) ? ok(`bazi:day_stem:${dStem}`) : UNMATCHED;
    }
    case 'month_branch_in': {
      const mBranch = chart.temporal.pillars.baziMonthPillar.branchIndex;
      return cond.branches.includes(mBranch) ? ok(`bazi:month_branch:${mBranch}`) : UNMATCHED;
    }
    case 'bazi_has_ten_god':
      return baziHasTenGod(chart, cond.tenGod) ? ok(`bazi:ten_god:${cond.tenGod}`) : UNMATCHED;
    case 'liuyao_has_moving':
      return chart.liuyao && (chart.liuyao.movingLines.length > 0) === cond.value
        ? ok(`liuyao:has_moving:${String(cond.value)}`)
        : UNMATCHED;
    case 'liuyao_the_ung_relation':
      return computeTheUngRelation(chart) === cond.relation
        ? ok(`liuyao:the_ung:${cond.relation}`)
        : UNMATCHED;
    case 'liuyao_state_flag':
      return evalLiuyaoFlag(chart, cond.flag) ? ok(`liuyao:flag:${cond.flag}`) : UNMATCHED;
    case 'bazi_has_interaction':
    case 'bazi_luu_nien_interaction': {
      const inter =
        cond.op === 'bazi_has_interaction' ? chart.bazi.interactions : chart.bazi.luuNien?.interactions;
      if (!inter) return UNMATCHED;
      const rawKind = (cond as { kind?: unknown }).kind;
      const hoa = optStr((cond as { hoaStatus?: unknown }).hoaStatus);
      const resEl = optStr((cond as { resultElementVi?: unknown }).resultElementVi);
      const sub = optStr((cond as { subtype?: unknown }).subtype);
      if (typeof rawKind !== 'string' || hoa === false || resEl === false || sub === false) return UNMATCHED;
      const hit =
        inter.stemInteractions.some(
          (x) =>
            x.kind === rawKind &&
            (hoa === null || x.hoaStatus === hoa) &&
            (resEl === null || x.resultElementVi === resEl) &&
            sub === null,
        ) ||
        inter.branchInteractions.some(
          (x) =>
            x.kind === rawKind &&
            (hoa === null || x.hoaStatus === hoa) &&
            (resEl === null || x.resultElementVi === resEl) &&
            (sub === null || x.subtype === sub),
        );
      if (!hit) return UNMATCHED;
      const pfx = cond.op === 'bazi_has_interaction' ? 'bazi:interaction' : 'bazi:luu_nien';
      return ok(`${pfx}:${[rawKind, hoa, resEl, sub].filter(Boolean).join(':')}`);
    }
    case 'bazi_dung_than_is': {
      const rawEl = (cond as { elementVi?: unknown }).elementVi;
      const rawRole = (cond as { role?: unknown }).role;
      if (typeof rawEl !== 'string' || (rawRole != null && typeof rawRole !== 'string')) return UNMATCHED;
      const syn = chart.bazi.dungThanSynthesis;
      const role = rawRole || 'dungThan';
      const matched =
        role === 'dungThan'
          ? syn.dungThanElementVi === rawEl
          : role === 'hyThan'
            ? syn.hyThanElementVi === rawEl
            : role === 'kyThan'
              ? syn.kyThanElementsVi.includes(rawEl)
              : syn.dungThanElementVi === rawEl || syn.hyThanElementVi === rawEl;
      return matched ? ok(`bazi:dung_than:${role}:${rawEl}`) : UNMATCHED;
    }
    case 'bazi_special_pattern_is': {
      const target =
        (cond as { pattern?: unknown }).pattern ?? (cond as { value?: unknown }).value;
      return typeof target === 'string' && target.length > 0 && chart.bazi.strengthBreakdown.specialPattern === target
        ? ok(`bazi:special_pattern:${target}`)
        : UNMATCHED;
    }
    case 'liuyao_line_diagnostic': {
      const ly = chart.liuyao;
      if (!ly) return UNMATCHED;
      const rawTarget = (cond as { target?: unknown }).target;
      const rawDiag = (cond as { diagnostic?: unknown }).diagnostic;
      if (typeof rawTarget !== 'string' || typeof rawDiag !== 'string') return UNMATCHED;
      const dLine = ly.dungThanAnalysis.primaryDungThanLine;
      const targets = ly.lines.filter((l) =>
        rawTarget === 'THE'
          ? l.isThe
          : rawTarget === 'UNG'
            ? l.isUng
            : rawTarget === 'DUNG_THAN'
              ? dLine !== null && l.lineNumber === dLine
              : rawTarget === 'MOVING'
                ? l.isMoving
                : true,
      );
      const hit = targets.some((l) => {
        switch (rawDiag) {
          case 'TUAN_KHONG_CHAN':
            return l.tuanKhongKind === 'CHAN_KHONG';
          case 'TUAN_KHONG_GIA':
            return l.tuanKhongKind === 'GIA_KHONG';
          case 'NGUYET_PHA_BROKEN':
            return l.nguyetPhaStatus === 'NGUYET_PHA_BROKEN';
          case 'NGUYET_PHA_RESCUED':
            return l.nguyetPhaStatus === 'NGUYET_PHA_RESCUED';
          case 'AM_DONG':
            return l.isAmDong;
          case 'NHAT_PHA':
            return l.isNhatPha;
          case 'DONG_TAN':
            return l.isDongTan;
          default: {
            const tag = TAG_BY_DIAG.get(rawDiag);
            return tag !== undefined && l.transformationTags.includes(tag);
          }
        }
      });
      return hit ? ok(`liuyao:diag:${rawTarget}:${rawDiag}`) : UNMATCHED;
    }
    case 'liuyao_dung_than_status': {
      const ly = chart.liuyao;
      if (!ly) return UNMATCHED;
      const src = optStr((cond as { source?: unknown }).source);
      const phucSt = optStr((cond as { phucStatus?: unknown }).phucStatus);
      const rawLh = (cond as { isLuongHien?: unknown }).isLuongHien;
      if (src === false || phucSt === false || (rawLh != null && typeof rawLh !== 'boolean')) return UNMATCHED;
      const dt = ly.dungThanAnalysis;
      if (src !== null && dt.dungThanSource !== src) return UNMATCHED;
      if (rawLh != null && dt.isLuongHien !== rawLh) return UNMATCHED;
      if (phucSt !== null) {
        const phucs =
          dt.dungThanSource === 'PHUC_THAN'
            ? ly.phucThan.filter((p) => p.missingRelativeVi === dt.effectiveTargetVi)
            : ly.phucThan;
        if (!phucs.some((p) => p.status === phucSt)) return UNMATCHED;
      }
      return ok(
        `liuyao:dung_than:${dt.dungThanSource}:${dt.effectiveTargetVi}${phucSt !== null ? `:${phucSt}` : ''}`,
      );
    }
    case 'liuyao_hexagram_flag': {
      const rawFlag = (cond as { flag?: unknown }).flag;
      if (typeof rawFlag !== 'string') return UNMATCHED;
      return chart.liuyao?.hexagramDiagnostics.summaryTags.includes(rawFlag)
        ? ok(`liuyao:hex_flag:${rawFlag}`)
        : UNMATCHED;
    }
    case 'derived_node': {
      const parent = derivedMap.get(cond.nodeId);
      return parent ? ok(`derived:${cond.nodeId}`, parent.proofDepth, [cond.nodeId]) : UNMATCHED;
    }
    case 'and': {
      if (cond.args.length === 0) return { matched: true, cost: 0, parents: [], facts: [] };
      let maxCost = 0;
      const allParents: string[] = [];
      const allFacts: string[] = [];
      for (const arg of cond.args) {
        const sub = evaluateCondition(arg, chart, ruleSilo, derivedMap);
        if (!sub.matched) return UNMATCHED;
        if (sub.cost > maxCost) maxCost = sub.cost;
        allParents.push(...sub.parents);
        allFacts.push(...sub.facts);
      }
      return { matched: true, cost: maxCost, parents: sortedUnique(allParents), facts: sortedUnique(allFacts) };
    }
    case 'or': {
      const matchedSubs: EvalOutcome[] = [];
      for (const arg of cond.args) {
        const sub = evaluateCondition(arg, chart, ruleSilo, derivedMap);
        if (sub.matched) matchedSubs.push(sub);
      }
      if (matchedSubs.length === 0) return UNMATCHED;
      let minCost = matchedSubs[0]!.cost;
      for (const sub of matchedSubs) if (sub.cost < minCost) minCost = sub.cost;
      const bestParents: string[] = [];
      const bestFacts: string[] = [];
      for (const sub of matchedSubs) {
        if (sub.cost === minCost) {
          bestParents.push(...sub.parents);
          bestFacts.push(...sub.facts);
        }
      }
      return { matched: true, cost: minCost, parents: sortedUnique(bestParents), facts: sortedUnique(bestFacts) };
    }
    case 'not':
      return evaluateCondition(cond.arg, chart, ruleSilo, derivedMap).matched
        ? UNMATCHED
        : ok(`not:${cond.arg.op}`);
  }

  const { siloId, ziwei } = selectZiweiChart(chart, ruleSilo, cond.silo);
  switch (cond.op) {
    case 'palace_flies_sihua_to': {
      const src = findZiweiPalace(ziwei, cond.fromPalace);
      const dst = findZiweiPalace(ziwei, cond.toPalace);
      const hit = src && dst ? resolveSihuaPlacements(ziwei, src.stemIndex).find((p) => p.transform === cond.transform) : undefined;
      if (!hit || !dst) return UNMATCHED;
      const mode = cond.mode || 'NHAP_CUNG';
      const isNhap = hit.branchIndex === dst.branchIndex;
      const isXung = (hit.branchIndex + 6) % 12 === dst.branchIndex;
      return (mode === 'NHAP_CUNG' ? isNhap : mode === 'XUNG_CHIEU' ? isXung : isNhap || isXung)
        ? ok(`ziwei:${siloId}:${cond.op}:${cond.fromPalace}:${cond.toPalace}:${cond.transform}:${mode}`)
        : UNMATCHED;
    }
    case 'palace_has_tu_hoa': {
      const pal = findZiweiPalace(ziwei, cond.palace);
      if (!pal) return UNMATCHED;
      const th = detectPalaceTuHoa(ziwei, pal.branchIndex);
      const dir = cond.direction || 'ANY';
      const tr = cond.transform;
      const hit = (es: readonly { transform: string }[]) => es.some((e) => !tr || e.transform === tr);
      const matched =
        dir === 'LY_TAM'
          ? hit(th.selfTransforms)
          : dir === 'HUONG_TAM'
            ? hit(th.centripetalTransforms)
            : dir === 'SONG_TU_HOA'
              ? th.hasSongTuHoa && (!tr || hit(th.selfTransforms) || hit(th.centripetalTransforms))
              : hit(th.selfTransforms) || hit(th.centripetalTransforms);
      return matched ? ok(`ziwei:${siloId}:${cond.op}:${cond.palace}:${dir}:${tr || '*'}`) : UNMATCHED;
    }
    case 'lai_nhan_cung_in': {
      const ln = resolveLaiNhanCung(ziwei, chart.temporal.pillars.lunarYearPillar.stemIndex);
      const pal = ziwei.palaces[ln.primaryBranchIndex]!;
      const group = getPalaceGroup(pal.palaceName);
      if (cond.palaceGroup != null && group !== cond.palaceGroup) return UNMATCHED;
      if (
        cond.palaces != null &&
        !cond.palaces.some((q) =>
          normalizePalaceKey(q) === 'Thân' ? pal.isThan : normalizePalaceKey(q) === normalizePalaceKey(pal.palaceName),
        )
      ) {
        return UNMATCHED;
      }
      return ok(`ziwei:${siloId}:${cond.op}:${pal.palaceName}:${group}`);
    }
    case 'star_in_palace': {
      const p = findZiweiPalace(ziwei, cond.palace);
      return p && palaceHasStarOrTransform(p, cond.star)
        ? ok(`ziwei:${siloId}:star_in_palace:${cond.palace}:${cond.star}`)
        : UNMATCHED;
    }
    case 'star_in_tam_phuong': {
      const base = findZiweiPalace(ziwei, cond.palace);
      if (!base) return UNMATCHED;
      const b = base.branchIndex;
      const hit = [b, (b + 4) % 12, (b + 8) % 12, (b + 6) % 12].some((br) => {
        const pal = findPalaceByBranch(ziwei, br);
        return pal !== undefined && palaceHasStarOrTransform(pal, cond.star);
      });
      return hit ? ok(`ziwei:${siloId}:star_in_tam_phuong:${cond.palace}:${cond.star}`) : UNMATCHED;
    }
    case 'star_brightness_in': {
      const pal = cond.palace != null && cond.palace.length > 0 ? cond.palace : null;
      const searchPalaces = pal
        ? (() => {
            const p = findZiweiPalace(ziwei, pal);
            return p ? [p] : [];
          })()
        : ziwei.palaces;
      for (const p of searchPalaces) {
        for (const s of [...p.majorStars, ...p.minorStars]) {
          if ((s.name === cond.star || s.sihuaTransform === cond.star) && s.brightness !== null && cond.levels.includes(s.brightness)) {
            return ok(`ziwei:${siloId}:star_brightness_in:${pal ?? '*'}:${cond.star}:${s.brightness}`);
          }
        }
      }
      return UNMATCHED;
    }
    case 'sihua_in_palace': {
      const p = findZiweiPalace(ziwei, cond.palace);
      return p && palaceHasStarOrTransform(p, cond.transform)
        ? ok(`ziwei:${siloId}:sihua_in_palace:${cond.palace}:${cond.transform}`)
        : UNMATCHED;
    }
    case 'palace_has_flag': {
      const p = findZiweiPalace(ziwei, cond.palace);
      return p && (cond.flag === 'tuanTrung' ? p.tuanTrung : p.trietLo)
        ? ok(`ziwei:${siloId}:palace_has_flag:${cond.palace}:${cond.flag}`)
        : UNMATCHED;
    }
    case 'palace_branch_in': {
      const p = findZiweiPalace(ziwei, cond.palace);
      return p && cond.branches.includes(p.branchIndex)
        ? ok(`ziwei:${siloId}:palace_branch_in:${cond.palace}:${p.branchIndex}`)
        : UNMATCHED;
    }
    case 'star_in_relative_palace': {
      const base = findZiweiPalace(ziwei, cond.palace);
      if (!base) return UNMATCHED;
      const b = base.branchIndex;
      const rel = cond.relation;
      const offsets: Record<string, number> = { opposite: b + 6, prev: b + 11, next: b + 1, nhi_hop: 13 - b };
      if (!Object.hasOwn(offsets, rel)) {
        throw new RangeError(`Unsupported star_in_relative_palace relation: ${String(rel)}`);
      }
      const target = findPalaceByBranch(ziwei, offsets[rel]! % 12);
      return target && palaceHasStarOrTransform(target, cond.star)
        ? ok(`ziwei:${siloId}:star_in_relative_palace:${cond.palace}:${rel}:${cond.star}`)
        : UNMATCHED;
    }
    case 'palace_major_count': {
      const p = findZiweiPalace(ziwei, cond.palace);
      if (!p) return UNMATCHED;
      const count = p.majorStars.length;
      if (
        (cond.exact != null && count !== cond.exact) ||
        (cond.min != null && count < cond.min) ||
        (cond.max != null && count > cond.max)
      ) {
        return UNMATCHED;
      }
      return ok(`ziwei:${siloId}:palace_major_count:${cond.palace}:${count}`);
    }
    case 'palace_star_count_in': {
      const p = findZiweiPalace(ziwei, cond.palace);
      if (!p) return UNMATCHED;
      let count = 0;
      for (const s of new Set(cond.stars)) if (palaceHasStarOrTransform(p, s)) count++;
      return count < cond.min || (cond.max != null && count > cond.max)
        ? UNMATCHED
        : ok(`ziwei:${siloId}:palace_star_count_in:${cond.palace}:${count}`);
    }
    case 'star_co_located': {
      const uniq = sortedUnique(cond.stars);
      if (uniq.length === 0) return UNMATCHED;
      const joined = uniq.join('+');
      if (cond.palace != null && cond.palace.length > 0) {
        const p = findZiweiPalace(ziwei, cond.palace);
        return p && uniq.every((s) => palaceHasStarOrTransform(p, s))
          ? ok(`ziwei:${siloId}:star_co_located:${cond.palace}:${joined}`)
          : UNMATCHED;
      }
      const hit = [...ziwei.palaces]
        .sort((a, b) => a.branchIndex - b.branchIndex)
        .find((p) => uniq.every((s) => palaceHasStarOrTransform(p, s)));
      return hit ? ok(`ziwei:${siloId}:star_co_located:palace_${hit.branchIndex}:${joined}`) : UNMATCHED;
    }
    case 'vo_chinh_dieu': {
      const p = findZiweiPalace(ziwei, cond.palace);
      return p && p.voChinhDieu === cond.value
        ? ok(`ziwei:${siloId}:vo_chinh_dieu:${cond.palace}:${String(cond.value)}`)
        : UNMATCHED;
    }
    case 'tam_khong_in_tam_phuong': {
      const base = findZiweiPalace(ziwei, cond.palace);
      if (!base) return UNMATCHED;
      const b = base.branchIndex;
      const found = new Set<string>();
      for (const br of [b, (b + 4) % 12, (b + 8) % 12, (b + 6) % 12]) {
        const pal = findPalaceByBranch(ziwei, br);
        if (pal) for (const tok of pal.tamKhongTypes) found.add(tok);
      }
      return found.size < cond.minCount
        ? UNMATCHED
        : ok(`ziwei:${siloId}:tam_khong_in_tam_phuong:${cond.palace}:${found.size}`);
    }
    case 'thai_tue_tu_linh': {
      const tt = ziwei.thaiTueTamHopTuLinh;
      const hasTuLinh =
        cond.scope === 'tam_hop' ? tt.hasFullTuLinhInMenhTamHop : tt.hasFullTuLinhInMenhTamPhuong;
      return tt.menhInThaiTueTamHop && hasTuLinh
        ? ok(`ziwei:${siloId}:thai_tue_tu_linh:${cond.scope}`)
        : UNMATCHED;
    }
  }
}

function passesContextFilter(rule: RuleIR, filter?: IsomorphicContextFilter | undefined): boolean {
  if (!filter) return true;
  if (filter.careerCategory != null) {
    if (rule.careerCategory != null && rule.careerCategory !== filter.careerCategory) return false;
    if (rule.careerCategories?.length && !rule.careerCategories.includes(filter.careerCategory)) return false;
  }
  if (filter.setting != null) {
    if (rule.setting != null && rule.setting !== filter.setting) return false;
    if (rule.settings?.length && !rule.settings.includes(filter.setting)) return false;
  }
  return true;
}

const arraysEqual = (a: readonly string[], b: readonly string[]): boolean =>
  a.length === b.length && a.every((v, i) => v === b[i]);

function getDagMsgs(): Record<string, string> {
  try {
    return (loadTerminologyVi().dagMessages as Record<string, string> | undefined) ?? {};
  } catch {
    return {};
  }
}

function fmtMsg(tpl: string, ...args: string[]): string {
  return tpl.replace(/\{(\d+)\}/g, (_, k) => args[+k] ?? '');
}

function detectParaconsistentConflicts(nodes: readonly ProvenanceNode[]): ParaconsistentConflict[] {
  const domains = sortedUnique(nodes.map((n) => n.domain));
  const conflicts: ParaconsistentConflict[] = [];
  const msgs = getDagMsgs();

  for (const domain of domains) {
    const domNodes = nodes.filter((n) => n.domain === domain);
    const crossPosSet = new Set<string>();
    const crossNegSet = new Set<string>();
    let hasNamPhaiToanThuPair = false;

    for (const u of domNodes) {
      if (u.polarity !== 'CAT') continue;
      for (const v of domNodes) {
        if (v.polarity !== 'HUNG' || v.silo === u.silo) continue;
        crossPosSet.add(u.nodeId);
        crossNegSet.add(v.nodeId);
        if (
          (u.silo === 'nam-phai' && v.silo === 'toan-thu') ||
          (u.silo === 'toan-thu' && v.silo === 'nam-phai')
        ) {
          hasNamPhaiToanThuPair = true;
        }
      }
    }

    if (crossPosSet.size > 0 && crossNegSet.size > 0) {
      conflicts.push({
        conflictId: `conflict:${domain}:CROSS_SILO`,
        domain,
        kind: 'CROSS_SILO',
        positiveNodeIds: Array.from(crossPosSet).sort(cmpStr),
        negativeNodeIds: Array.from(crossNegSet).sort(cmpStr),
        resolutionHintVi: fmtMsg(
          (hasNamPhaiToanThuPair ? msgs.crossNamPhaiToanThu : msgs.crossGeneric) ??
            (hasNamPhaiToanThuPair ? 'Nam Phái ↔ Toàn Thư ({0})' : 'Đối lập liên hệ thống ({0})'),
          domain,
        ),
      });
    }

    for (const silo of sortedUnique(domNodes.map((n) => n.silo))) {
      const posIds = domNodes.filter((n) => n.silo === silo && n.polarity === 'CAT').map((n) => n.nodeId).sort(cmpStr);
      const negIds = domNodes.filter((n) => n.silo === silo && n.polarity === 'HUNG').map((n) => n.nodeId).sort(cmpStr);
      if (posIds.length > 0 && negIds.length > 0) {
        conflicts.push({
          conflictId: `conflict:${domain}:INTRA_SILO_PARACONSISTENT:${silo}`,
          domain,
          kind: 'INTRA_SILO_PARACONSISTENT',
          positiveNodeIds: posIds,
          negativeNodeIds: negIds,
          resolutionHintVi: fmtMsg(msgs.intraSilo ?? 'Lưỡng thuyết nội phái ({0} · {1})', silo, domain),
        });
      }
    }
  }

  conflicts.sort((a, b) => cmpStr(a.conflictId, b.conflictId));
  return conflicts;
}

export function evaluateRulesDAG(
  chart: ChartIR,
  rules?: readonly RuleIR[] | undefined,
  contextFilter?: IsomorphicContextFilter | undefined,
): SolverReportIR {
  const sourceRules = rules ?? loadSampleRules();
  const activeRules = sourceRules.filter((r) => passesContextFilter(r, contextFilter));

  const byId = new Map<string, RuleIR>();
  for (const r of activeRules) {
    if (!Number.isInteger(r.stratum) || r.stratum < 1) {
      throw new Error(`Invalid rule stratum for '${r.id}': ${r.stratum} (must be integer >= 1)`);
    }
    if (!byId.has(r.id)) byId.set(r.id, r);
  }

  const canonicalRules = Array.from(byId.values()).sort((a, b) =>
    a.stratum !== b.stratum ? a.stratum - b.stratum : cmpStr(a.id, b.id),
  );
  const strataEvaluated = Array.from(new Set(canonicalRules.map((r) => r.stratum))).sort((a, b) => a - b);
  const derivedMap = new Map<string, ProvenanceNode>();

  for (const stratum of strataEvaluated) {
    const stratumRules = canonicalRules.filter((r) => r.stratum === stratum);
    let changed = true;
    while (changed) {
      changed = false;
      for (const rule of stratumRules) {
        const outcome = evaluateCondition(rule.when, chart, rule.silo, derivedMap);
        if (!outcome.matched) continue;
        const candidateDepth = 1 + outcome.cost;
        const existing = derivedMap.get(rule.id);

        if (!existing) {
          derivedMap.set(rule.id, {
            nodeId: rule.id,
            silo: rule.silo,
            stratum: rule.stratum,
            proofDepth: candidateDepth,
            domain: rule.domain,
            polarity: rule.polarity,
            claimVi: rule.claimVi,
            actionableAdviceVi: rule.actionableAdviceVi ?? null,
            classicalSource: rule.classicalSource,
            parentNodeIds: outcome.parents,
            matchedFacts: outcome.facts,
          });
          changed = true;
        } else if (
          candidateDepth < existing.proofDepth ||
          (candidateDepth === existing.proofDepth &&
            (!arraysEqual(existing.parentNodeIds, outcome.parents) ||
              !arraysEqual(existing.matchedFacts, outcome.facts)))
        ) {
          const mergedParents =
            candidateDepth < existing.proofDepth
              ? outcome.parents
              : sortedUnique([...existing.parentNodeIds, ...outcome.parents]);
          const mergedFacts =
            candidateDepth < existing.proofDepth
              ? outcome.facts
              : sortedUnique([...existing.matchedFacts, ...outcome.facts]);
          if (
            candidateDepth < existing.proofDepth ||
            !arraysEqual(existing.parentNodeIds, mergedParents) ||
            !arraysEqual(existing.matchedFacts, mergedFacts)
          ) {
            derivedMap.set(rule.id, {
              ...existing,
              proofDepth: candidateDepth,
              parentNodeIds: mergedParents,
              matchedFacts: mergedFacts,
            });
            changed = true;
          }
        }
      }
    }
  }

  const nodes = Array.from(derivedMap.values()).sort((a, b) =>
    a.stratum !== b.stratum ? a.stratum - b.stratum : cmpStr(a.nodeId, b.nodeId),
  );
  const normalizedContextFilter =
    contextFilter != null
      ? { careerCategory: contextFilter.careerCategory ?? null, setting: contextFilter.setting ?? null }
      : null;

  return {
    schemaVersion: '1.0.0',
    totalRulesEvaluated: canonicalRules.length,
    strataEvaluated,
    contextFilter: normalizedContextFilter,
    nodes,
    conflicts: detectParaconsistentConflicts(nodes),
  };
}
