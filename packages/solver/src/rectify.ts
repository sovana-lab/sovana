import { BRANCHES_VI, floorMod, getSovanaWasmEngine } from 'sovana-geo-time';
import {
  findZiweiPalace,
  normalizePalaceKey,
  type BaziChartIR,
  type ChartIR,
} from 'sovana-kernel';
import { loadRectificationQuestions } from './store.js';
import type {
  BirthTimeCertaintyMode,
  BirthTimeWindow,
  ChartPredicate,
  ChartRectificationFeatures,
  CreateRectificationSessionOptions,
  InitRectificationOptions,
  InvariantIntersectionReport,
  MenhBranchGroup,
  QuestionSelectionResult,
  RectificationCategory,
  RectificationQuestion,
  RectificationSession,
  RectificationState,
  SolverReportIR,
  WeightedCandidateReport,
} from './types.js';

const MICRO_SCALE = 1_000_000;
const MICRO_SCALE_BIG = 1_000_000n;

const ALLOWED_CATEGORIES: ReadonlySet<string> = new Set<RectificationCategory>([
  'RETRODICTIVE_TIMELINE',
  'SOMATIC_MEDICAL',
  'KINSHIP_TOPOLOGY',
]);

function jsRound(x: number): number {
  return Math.floor(x + 0.5);
}

/**
 * Exact zero-float Largest Remainder (Hamilton) normalization in pure BigInt arithmetic.
 * Guarantees TS and Python produce 100% identical integer micro-probabilities summing to 1_000_000.
 */
export function normalizeMicroProbs(weights: readonly (number | bigint)[]): number[] {
  const n = weights.length;
  if (n === 0) {
    throw new Error('Cannot normalize empty probability weight vector');
  }

  const bigWeights: bigint[] = weights.map((w) => {
    const bw = typeof w === 'bigint' ? w : BigInt(Math.max(0, Math.trunc(w)));
    return bw < 0n ? 0n : bw;
  });

  let sum = 0n;
  for (const bw of bigWeights) {
    sum += bw;
  }

  const effectiveWeights = sum === 0n ? bigWeights.map(() => 1n) : bigWeights;
  const effectiveSum = sum === 0n ? BigInt(n) : sum;

  const quotients: number[] = new Array<number>(n);
  const remainders: Array<{ idx: number; rem: bigint }> = [];
  let qSum = 0;

  for (let i = 0; i < n; i++) {
    const scaled = effectiveWeights[i]! * MICRO_SCALE_BIG;
    const q = Number(scaled / effectiveSum);
    const r = scaled % effectiveSum;
    quotients[i] = q;
    qSum += q;
    remainders.push({ idx: i, rem: r });
  }

  const deficit = MICRO_SCALE - qSum;
  remainders.sort((a, b) => (a.rem > b.rem ? -1 : a.rem < b.rem ? 1 : a.idx - b.idx));

  for (let k = 0; k < deficit; k++) {
    const target = remainders[k]!;
    quotients[target.idx] = quotients[target.idx]! + 1;
  }

  return quotients;
}

function entropyBitsFloat(probsMicro: readonly number[]): number {
  let h = 0.0;
  for (const p of probsMicro) {
    if (p > 0) {
      const ratio = p / MICRO_SCALE;
      h -= ratio * Math.log2(ratio);
    }
  }
  return h < 0 ? 0 : h;
}

export function computeEntropyMillibits(probsMicro: readonly number[]): number {
  return jsRound(entropyBitsFloat(probsMicro) * 1000.0);
}

export function loadPublicRectificationQuestions(): RectificationQuestion[] {
  return [...loadRectificationQuestions()];
}

export const PUBLIC_RECTIFICATION_QUESTIONS: readonly RectificationQuestion[] = new Proxy(
  [] as RectificationQuestion[],
  {
    get(_t, prop) {
      const q = loadRectificationQuestions();
      const v = Reflect.get(q, prop, q);
      return typeof v === 'function' ? v.bind(q) : v;
    },
    ownKeys() {
      return Reflect.ownKeys(loadRectificationQuestions());
    },
    getOwnPropertyDescriptor(_t, prop) {
      return Reflect.getOwnPropertyDescriptor(loadRectificationQuestions(), prop);
    },
  },
);

function getRawLikelihood(
  question: RectificationQuestion,
  optionIdx: number,
  optionId: string,
  branch: number,
): number {
  const b = floorMod(branch, 12);
  const mat = question.likelihoodMatrixMicro;

  if (Array.isArray(mat)) {
    const row = mat[optionIdx];
    if (!row || row[b] === undefined) {
      throw new Error(`Missing likelihood entry for question '${question.id}', option '${optionId}', branch ${b}`);
    }
    return Number(row[b]);
  }

  const entry = (mat as Readonly<Record<string, readonly number[] | Readonly<Record<string, number>>>>)[optionId];
  if (!entry) {
    throw new Error(`Missing likelihood row for question '${question.id}', option '${optionId}'`);
  }
  if (Array.isArray(entry)) {
    const val = entry[b];
    if (val === undefined) {
      throw new Error(`Likelihood array for '${question.id}' option '${optionId}' must cover 12 branches (missing ${b})`);
    }
    return Number(val);
  }

  const dictVal = (entry as Readonly<Record<string, number>>)[String(b)];
  if (dictVal === undefined) {
    throw new Error(`Likelihood map for '${question.id}' option '${optionId}' missing branch '${b}'`);
  }
  return Number(dictVal);
}

export function validateQuestionBank(questionBank: readonly RectificationQuestion[]): void {
  for (const q of questionBank) {
    if (!ALLOWED_CATEGORIES.has(q.category)) {
      throw new Error(
        `Anti-Barnum violation in question '${q.id}': category '${String(q.category)}' is forbidden; allowed categories are RETRODICTIVE_TIMELINE, SOMATIC_MEDICAL, KINSHIP_TOPOLOGY`,
      );
    }
    if (!q.options || q.options.length < 2) {
      throw new Error(`Rectification question '${q.id}' must define at least 2 options`);
    }
    for (let optIdx = 0; optIdx < q.options.length; optIdx++) {
      const opt = q.options[optIdx]!;
      for (let b = 0; b < 12; b++) {
        const val = getRawLikelihood(q, optIdx, opt.id, b);
        if (!Number.isFinite(val) || val <= 0) {
          throw new Error(
            `Invalid likelihood ${val} in question '${q.id}' option '${opt.id}' branch ${b}: must be positive`,
          );
        }
      }
    }
  }
}

export function createInitialRectificationState(
  options?: InitRectificationOptions,
): RectificationState {
  const state = JSON.parse(
    getSovanaWasmEngine().createInitialRectificationState(
      options ? JSON.stringify(options) : '{}',
    ),
  ) as RectificationState;
  if (options?.userAge !== undefined) {
    state.userAge = options.userAge;
  }
  return state;
}

export function selectNextQuestion(
  state: RectificationState,
  questionBank?: readonly RectificationQuestion[],
): QuestionSelectionResult | null {
  return JSON.parse(
    getSovanaWasmEngine().selectNextQuestion(
      JSON.stringify({
        state,
        ...(questionBank !== undefined ? { questionBank } : {}),
      }),
    ),
  ) as QuestionSelectionResult | null;
}

export function answerQuestion(
  state: RectificationState,
  questionId: string,
  answerValue: string,
  questionBank?: readonly RectificationQuestion[],
): RectificationState {
  const next = JSON.parse(
    getSovanaWasmEngine().answerQuestion(
      JSON.stringify({
        state,
        questionId,
        answerValue,
        ...(questionBank !== undefined ? { questionBank } : {}),
      }),
    ),
  ) as RectificationState;
  if (typeof state.userAge === 'number' && !Number.isFinite(state.userAge)) {
    next.userAge = state.userAge;
  }
  return next;
}

function isWeightedReportEntry(
  item: SolverReportIR | WeightedCandidateReport,
): item is WeightedCandidateReport {
  return 'report' in item && 'probMicro' in item;
}

export function computeInvariantIntersection(
  candidateReports: readonly (SolverReportIR | WeightedCandidateReport)[],
  bazi: BaziChartIR,
  probsOrState?: readonly number[] | RectificationState | undefined,
): InvariantIntersectionReport {
  if (candidateReports.length > 0 && isWeightedReportEntry(candidateReports[0]!)) {
    const weighted = candidateReports as readonly WeightedCandidateReport[];
    const syntheticState: RectificationState = {
      schemaVersion: '1.0.0',
      status: 'INVARIANT_INTERSECTION',
      lockedShichenBranch: null,
      maxQuestions: 0,
      userAge: null,
      askedQuestionIds: [],
      entropyMillibits: 0,
      top1ProbMicro: 0,
      top2ProbMicro: 0,
      candidates: weighted.map((w, idx) => {
        const b = floorMod(w.shichenBranch ?? idx, 12);
        return {
          shichenBranch: b,
          shichenBranchVi: BRANCHES_VI[b]!,
          probMicro: w.probMicro,
        };
      }),
      answers: [],
    };
    return JSON.parse(
      getSovanaWasmEngine().computeInvariantIntersection(
        JSON.stringify({
          candidateReports: weighted.map((w) => w.report),
          bazi,
          state: syntheticState,
        }),
      ),
    ) as InvariantIntersectionReport;
  }

  return JSON.parse(
    getSovanaWasmEngine().computeInvariantIntersection(
      JSON.stringify({
        candidateReports,
        bazi,
        ...(Array.isArray(probsOrState)
          ? { probs: probsOrState }
          : probsOrState !== undefined
            ? { state: probsOrState }
            : {}),
      }),
    ),
  ) as InvariantIntersectionReport;
}

const MENH_GROUP_BRANCHES: Readonly<Record<MenhBranchGroup, readonly number[]>> = {
  TU_CHINH: [0, 3, 6, 9],
  TU_MO: [1, 4, 7, 10],
  TU_SINH: [2, 5, 8, 11],
};

export function computeCertaintyPriorWeights(
  mode: BirthTimeCertaintyMode,
  ambiguousBranches: readonly number[] = [],
  centerBranch?: number | undefined,
  window?: BirthTimeWindow | undefined,
): number[] {
  if (mode === 'UNKNOWN') {
    return new Array<number>(12).fill(1);
  }
  if (mode === 'TIME_WINDOW') {
    const w = new Array<number>(12).fill(5);
    if (window === 'SANG') {
      for (const b of [3, 4, 5]) w[b] = 280;
      for (const b of [2, 6]) w[b] = 65;
      return w;
    }
    if (window === 'TRUA') {
      w.fill(8);
      w[6] = 500;
      for (const b of [5, 7]) w[b] = 190;
      for (const b of [4, 8]) w[b] = 30;
      return w;
    }
    if (window === 'CHIEU') {
      for (const b of [7, 8, 9]) w[b] = 280;
      for (const b of [6, 10]) w[b] = 65;
      return w;
    }
    if (window === 'TOI') {
      w.fill(7);
      for (const b of [9, 10]) w[b] = 320;
      w[11] = 220;
      for (const b of [8, 0]) w[b] = 45;
      return w;
    }
    if (window === 'DEM') {
      for (const b of [11, 0, 1, 2]) w[b] = 225;
      for (const b of [10, 3]) w[b] = 35;
      return w;
    }
    return new Array<number>(12).fill(1);
  }

  const uniqueAmbig = Array.from(new Set(ambiguousBranches.map((b) => floorMod(Math.trunc(b), 12))));
  const center =
    centerBranch !== undefined ? floorMod(Math.trunc(centerBranch), 12) : (uniqueAmbig[0] ?? 0);
  if (uniqueAmbig.length >= 2) {
    const w = new Array<number>(12).fill(10);
    for (const b of uniqueAmbig) w[b] = 450;
    w[center] = 480;
    return w;
  }
  const w = new Array<number>(12).fill(20);
  w[floorMod(center - 1, 12)] = 120;
  w[floorMod(center + 1, 12)] = 120;
  w[center] = 700;
  return w;
}

export function evalChartPredicate(predicate: ChartPredicate, chart: ChartIR): boolean {
  const ziwei = chart.ziweiNamPhai;
  switch (predicate.op) {
    case 'always':
      return true;
    case 'otherwise':
      return false;
    case 'shichen_in':
      return predicate.branches.includes(chart.temporal.trueSolarTime.shichenBranch);
    case 'menh_vo_chinh_dieu': {
      const menh = ziwei.palaces[ziwei.menhBranch] ?? findZiweiPalace(ziwei, 'Mệnh');
      return menh ? Boolean(menh.voChinhDieu) === predicate.expected : false;
    }
    case 'menh_branch_parity':
      return floorMod(ziwei.menhBranch, 2) === predicate.parity;
    case 'menh_branch_group':
      return MENH_GROUP_BRANCHES[predicate.group].includes(floorMod(ziwei.menhBranch, 12));
    case 'cuc_in':
      return predicate.cucNumbers.includes(ziwei.cucNumber);
    case 'than_palace_in': {
      const thanPalace = ziwei.palaces.find((p) => p.isThan || p.branchIndex === ziwei.thanBranch);
      if (!thanPalace) return false;
      const actual = normalizePalaceKey(thanPalace.palaceName);
      return predicate.palaces.some((p) => normalizePalaceKey(p) === actual);
    }
    case 'palace_has_any_star': {
      const palace = findZiweiPalace(ziwei, predicate.palace);
      if (!palace) return false;
      const starSet = new Set(predicate.stars);
      return (
        palace.majorStars.some((s) => starSet.has(s.name)) ||
        palace.minorStars.some((s) => starSet.has(s.name))
      );
    }
    case 'palace_has_sihua': {
      const palace = findZiweiPalace(ziwei, predicate.palace);
      if (!palace) return false;
      const tSet = new Set<string>(predicate.transforms);
      return (
        palace.majorStars.some((s) => s.sihuaTransform !== null && tSet.has(s.sihuaTransform)) ||
        palace.minorStars.some((s) => s.sihuaTransform !== null && tSet.has(s.sihuaTransform))
      );
    }
    case 'palace_has_tuan_triet': {
      const palace = findZiweiPalace(ziwei, predicate.palace);
      return palace ? Boolean(palace.tuanTrung || palace.trietLo) : false;
    }
    case 'and':
      return predicate.args.every((arg) => evalChartPredicate(arg, chart));
    case 'or':
      return predicate.args.some((arg) => evalChartPredicate(arg, chart));
  }
}

export function extractChartRectificationFeatures(chart: ChartIR): ChartRectificationFeatures {
  const ziwei = chart.ziweiNamPhai;
  const menhPalace = ziwei.palaces[ziwei.menhBranch] ?? findZiweiPalace(ziwei, 'Mệnh')!;
  const thanPalace =
    ziwei.palaces.find((p) => p.isThan || p.branchIndex === ziwei.thanBranch) ??
    ziwei.palaces[ziwei.thanBranch]!;
  const palaceSignatureTags: Record<string, string[]> = {};
  for (const p of ziwei.palaces) {
    const tags: string[] = [];
    for (const s of p.majorStars) {
      tags.push(s.name);
      if (s.sihuaTransform) tags.push(s.sihuaTransform);
    }
    for (const s of p.minorStars) {
      if (s.category !== 'ring') tags.push(s.name);
      if (s.sihuaTransform) tags.push(s.sihuaTransform);
    }
    if (p.tuanTrung) tags.push('Tuần');
    if (p.trietLo) tags.push('Triệt');
    palaceSignatureTags[p.palaceName] = tags;
  }

  return {
    shichenBranch: chart.temporal.trueSolarTime.shichenBranch,
    shichenBranchVi: chart.temporal.trueSolarTime.shichenBranchVi,
    menhBranch: ziwei.menhBranch,
    thanBranch: ziwei.thanBranch,
    thanPalaceName: thanPalace.palaceName,
    cucNumber: ziwei.cucNumber,
    menhVoChinhDieu: Boolean(menhPalace.voChinhDieu),
    menhParity: (floorMod(ziwei.menhBranch, 2) === 0 ? 0 : 1) as 0 | 1,
    menhMajorStars: menhPalace.majorStars.map((s) => s.name),
    palaceSignatureTags,
  };
}

function distributeIntTotal(total: number, indices: readonly number[], out: number[]): void {
  const n = indices.length;
  if (n === 0) return;
  const base = Math.floor(total / n);
  const rem = total % n;
  for (let i = 0; i < n; i++) {
    out[indices[i]!] = base + (i < rem ? 1 : 0);
  }
}

export function compileChartConditionedBank(
  candidateCharts: readonly ChartIR[],
  bank: readonly RectificationQuestion[] = loadPublicRectificationQuestions(),
): RectificationQuestion[] {
  const chartByBranch = new Map<number, ChartIR>();
  for (const chart of candidateCharts) {
    chartByBranch.set(floorMod(chart.temporal.trueSolarTime.shichenBranch, 12), chart);
  }

  return bank.map((q) => {
    const preds = q.chartPredicates ?? null;
    if (!preds) {
      return {
        id: q.id,
        category: q.category,
        ageCohort: q.ageCohort ?? null,
        minAge: q.minAge ?? null,
        maxAge: q.maxAge ?? null,
        promptVi: q.promptVi,
        options: q.options.map((o) => ({ id: o.id, labelVi: o.labelVi })),
        likelihoodMatrixMicro: q.likelihoodMatrixMicro,
        chartPredicates: null,
      };
    }

    const optCount = q.options.length;
    const cols: number[][] = Array.from({ length: optCount }, () => new Array<number>(12).fill(0));
    const naIndices: number[] = [];
    const subIndices: number[] = [];
    const otherwiseIndices: number[] = [];

    for (let o = 0; o < optCount; o++) {
      const optId = q.options[o]!.id;
      const pred = preds[optId];
      if (!pred && (optId === 'OPT_NA' || optId.endsWith('_NA'))) {
        naIndices.push(o);
      } else {
        subIndices.push(o);
        if (pred && pred.op === 'otherwise') {
          otherwiseIndices.push(o);
        }
      }
    }

    for (let b = 0; b < 12; b++) {
      const chart = chartByBranch.get(b);
      if (!chart) {
        const rawCol: number[] = [];
        for (let o = 0; o < optCount; o++) {
          rawCol.push(getRawLikelihood(q, o, q.options[o]!.id, b));
        }
        const norm = normalizeMicroProbs(rawCol);
        for (let o = 0; o < optCount; o++) {
          cols[o]![b] = norm[o]!;
        }
        continue;
      }

      const naProbTotal = naIndices.length > 0 ? 80_000 : 0;
      const subBudget = MICRO_SCALE - naProbTotal;
      const col = new Array<number>(optCount).fill(0);
      distributeIntTotal(naProbTotal, naIndices, col);

      const hitIndices: number[] = [];
      const missIndices: number[] = [];
      for (const o of subIndices) {
        const pred = preds[q.options[o]!.id];
        if (pred && evalChartPredicate(pred, chart)) {
          hitIndices.push(o);
        } else {
          missIndices.push(o);
        }
      }

      if (hitIndices.length > 0 && missIndices.length > 0) {
        const hitBudget = naIndices.length > 0 ? 760_000 : 820_000;
        const missBudget = subBudget - hitBudget;
        distributeIntTotal(hitBudget, hitIndices, col);
        distributeIntTotal(missBudget, missIndices, col);
      } else if (hitIndices.length === 0 && otherwiseIndices.length > 0 && otherwiseIndices.length < subIndices.length) {
        const nonOther = subIndices.filter((o) => !otherwiseIndices.includes(o));
        const otherBudget = naIndices.length > 0 ? 720_000 : 780_000;
        const remBudget = subBudget - otherBudget;
        distributeIntTotal(otherBudget, otherwiseIndices, col);
        distributeIntTotal(remBudget, nonOther, col);
      } else {
        distributeIntTotal(subBudget, subIndices, col);
      }

      for (let o = 0; o < optCount; o++) {
        cols[o]![b] = col[o]!;
      }
    }

    const matrixRecord: Record<string, number[]> = {};
    for (let o = 0; o < optCount; o++) {
      matrixRecord[q.options[o]!.id] = cols[o]!;
    }

    return {
      id: q.id,
      category: q.category,
      ageCohort: q.ageCohort ?? null,
      minAge: q.minAge ?? null,
      maxAge: q.maxAge ?? null,
      promptVi: q.promptVi,
      options: q.options.map((o) => ({ id: o.id, labelVi: o.labelVi })),
      likelihoodMatrixMicro: matrixRecord,
      chartPredicates: preds,
    };
  });
}

export function createRectificationSessionFromCharts(
  candidateCharts: readonly ChartIR[],
  options?: CreateRectificationSessionOptions,
): RectificationSession {
  return JSON.parse(
    getSovanaWasmEngine().createRectificationSessionFromCharts(
      JSON.stringify({
        candidateCharts,
        ...(options !== undefined ? { options } : {}),
      }),
    ),
  ) as RectificationSession;
}
