import { BRANCHES_VI, floorMod } from 'sovana-geo-time';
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
  ProvenanceNode,
  QuestionSelectionResult,
  RectificationCandidate,
  RectificationCategory,
  RectificationQuestion,
  RectificationSession,
  RectificationState,
  SolverReportIR,
  WeightedCandidateReport,
} from './types.js';

const MICRO_SCALE = 1_000_000;
const MICRO_SCALE_BIG = 1_000_000n;
const SURVIVING_THRESHOLD_MICRO = 50_000;
const LOCK_PROB_THRESHOLD_MICRO = 800_000;
const LOCK_RATIO_MULTIPLIER = 3;

const ALLOWED_CATEGORIES: ReadonlySet<string> = new Set<RectificationCategory>([
  'RETRODICTIVE_TIMELINE',
  'SOMATIC_MEDICAL',
  'KINSHIP_TOPOLOGY',
]);

function cmpStr(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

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

/**
 * Returns a [options.length][12] table where each branch column sums to 1_000_000.
 */
function buildNormalizedColumnMatrix(question: RectificationQuestion): number[][] {
  const optCount = question.options.length;
  const table: number[][] = Array.from({ length: optCount }, () => new Array<number>(12).fill(0));

  for (let b = 0; b < 12; b++) {
    const rawCol: number[] = [];
    for (let o = 0; o < optCount; o++) {
      rawCol.push(getRawLikelihood(question, o, question.options[o]!.id, b));
    }
    const normCol = normalizeMicroProbs(rawCol);
    for (let o = 0; o < optCount; o++) {
      table[o]![b] = normCol[o]!;
    }
  }
  return table;
}

function isQuestionEligibleForAge(q: RectificationQuestion, userAge: number | null): boolean {
  if (userAge === null || !Number.isFinite(userAge)) return true;
  const clampedAge = Math.max(0, Math.min(120, Math.floor(userAge)));
  if (q.minAge !== undefined && q.minAge !== null && clampedAge < q.minAge) return false;
  if (q.maxAge !== undefined && q.maxAge !== null && clampedAge > q.maxAge) return false;
  return true;
}

function summarizeTopTwo(candidates: readonly RectificationCandidate[]): {
  top1ProbMicro: number;
  top2ProbMicro: number;
  topBranch: number;
} {
  const sorted = [...candidates].sort((a, b) =>
    b.probMicro !== a.probMicro ? b.probMicro - a.probMicro : a.shichenBranch - b.shichenBranch,
  );
  const top1 = sorted[0];
  const top2 = sorted[1];
  return {
    top1ProbMicro: top1 ? top1.probMicro : 0,
    top2ProbMicro: top2 ? top2.probMicro : 0,
    topBranch: top1 ? top1.shichenBranch : 0,
  };
}

function isBayesianLocked(top1ProbMicro: number, top2ProbMicro: number): boolean {
  return top1ProbMicro >= LOCK_PROB_THRESHOLD_MICRO && top1ProbMicro >= LOCK_RATIO_MULTIPLIER * top2ProbMicro;
}

export function createInitialRectificationState(options?: InitRectificationOptions): RectificationState {
  const rawBranches = options?.candidateBranches ?? [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
  const branchSet = new Set<number>();
  for (const b of rawBranches) {
    branchSet.add(floorMod(Math.trunc(b), 12));
  }
  const branches = Array.from(branchSet).sort((a, b) => a - b);
  if (branches.length === 0) {
    throw new Error('createInitialRectificationState requires at least 1 candidate Shichen branch');
  }

  let rawWeights: number[];
  if (options?.priorWeights === undefined) {
    rawWeights = branches.map(() => 1);
  } else if (Array.isArray(options.priorWeights)) {
    const arr = options.priorWeights as readonly number[];
    if (arr.length === branches.length) {
      rawWeights = [...arr];
    } else if (arr.length === 12) {
      rawWeights = branches.map((b) => arr[b] ?? 1);
    } else {
      throw new Error('priorWeights array length must match candidateBranches length or 12');
    }
  } else {
    const rec = options.priorWeights as Readonly<Record<number, number>>;
    rawWeights = branches.map((b) => rec[b] ?? 1);
  }

  const probsMicro = normalizeMicroProbs(rawWeights);
  const candidates: RectificationCandidate[] = branches.map((b, i) => ({
    shichenBranch: b,
    shichenBranchVi: BRANCHES_VI[b]!,
    probMicro: probsMicro[i]!,
  }));

  const entropyMillibits = computeEntropyMillibits(probsMicro);
  const maxQuestions = options?.maxQuestions ?? 5;
  const userAge = options?.userAge ?? null;
  const { top1ProbMicro, top2ProbMicro, topBranch } = summarizeTopTwo(candidates);
  const locked = isBayesianLocked(top1ProbMicro, top2ProbMicro);

  return {
    schemaVersion: '1.0.0',
    status: locked ? 'LOCKED' : maxQuestions <= 0 ? 'INVARIANT_INTERSECTION' : 'ACTIVE',
    candidates,
    entropyMillibits,
    askedQuestionIds: [],
    answers: [],
    maxQuestions,
    userAge,
    lockedShichenBranch: locked ? topBranch : null,
    top1ProbMicro,
    top2ProbMicro,
  };
}

export function selectNextQuestion(
  state: RectificationState,
  questionBank: readonly RectificationQuestion[] = loadPublicRectificationQuestions(),
): QuestionSelectionResult | null {
  validateQuestionBank(questionBank);

  if (state.status !== 'ACTIVE' || state.answers.length >= state.maxQuestions) {
    return null;
  }

  const askedSet = new Set(state.askedQuestionIds);
  const eligible = questionBank.filter(
    (q) => !askedSet.has(q.id) && isQuestionEligibleForAge(q, state.userAge),
  );
  if (eligible.length === 0) {
    return null;
  }

  const priorProbs = state.candidates.map((c) => c.probMicro);
  const currentHFloat = entropyBitsFloat(priorProbs);
  const currentEntropyMillibits = jsRound(currentHFloat * 1000.0);

  let bestQuestion: RectificationQuestion | null = null;
  let bestExpectedPostMillibits = currentEntropyMillibits;
  let bestGainMillibits = -1;
  let bestGainMicrobits = -1;

  for (const q of eligible) {
    const colMatrix = buildNormalizedColumnMatrix(q);
    let expectedPostHFloat = 0.0;

    for (let o = 0; o < q.options.length; o++) {
      const optRow = colMatrix[o]!;
      let marginalPico = 0n;
      const unnormWeights: bigint[] = [];

      for (const cand of state.candidates) {
        const lMicro = BigInt(optRow[cand.shichenBranch]!);
        const wPico = BigInt(cand.probMicro) * lMicro;
        unnormWeights.push(wPico);
        marginalPico += wPico;
      }

      if (marginalPico > 0n) {
        const postMicro = normalizeMicroProbs(unnormWeights);
        const postH = entropyBitsFloat(postMicro);
        const pOption = Number(marginalPico) / 1_000_000_000_000.0;
        expectedPostHFloat += pOption * postH;
      }
    }

    const expectedPostMillibits = jsRound(expectedPostHFloat * 1000.0);
    const gainMillibits = Math.max(0, currentEntropyMillibits - expectedPostMillibits);
    const gainMicrobits = Math.max(0, jsRound((currentHFloat - expectedPostHFloat) * 1_000_000.0));

    const isBetter =
      bestQuestion === null ||
      gainMillibits > bestGainMillibits ||
      (gainMillibits === bestGainMillibits && gainMicrobits > bestGainMicrobits) ||
      (gainMillibits === bestGainMillibits &&
        gainMicrobits === bestGainMicrobits &&
        cmpStr(q.id, bestQuestion.id) < 0);

    if (isBetter) {
      bestQuestion = q;
      bestExpectedPostMillibits = expectedPostMillibits;
      bestGainMillibits = gainMillibits;
      bestGainMicrobits = gainMicrobits;
    }
  }

  if (!bestQuestion) return null;

  const canonicalQuestion: RectificationQuestion = {
    id: bestQuestion.id,
    category: bestQuestion.category,
    ageCohort: bestQuestion.ageCohort ?? null,
    minAge: bestQuestion.minAge ?? null,
    maxAge: bestQuestion.maxAge ?? null,
    promptVi: bestQuestion.promptVi,
    options: bestQuestion.options.map((o) => ({ id: o.id, labelVi: o.labelVi })),
    likelihoodMatrixMicro: bestQuestion.likelihoodMatrixMicro,
    chartPredicates: bestQuestion.chartPredicates ?? null,
  };

  return {
    question: canonicalQuestion,
    questionId: bestQuestion.id,
    currentEntropyMillibits,
    expectedPosteriorEntropyMillibits: bestExpectedPostMillibits,
    expectedInfoGainMillibits: bestGainMillibits,
  };
}

export function answerQuestion(
  state: RectificationState,
  questionId: string,
  answerValue: string,
  questionBank: readonly RectificationQuestion[] = loadPublicRectificationQuestions(),
): RectificationState {
  validateQuestionBank(questionBank);

  const question = questionBank.find((q) => q.id === questionId);
  if (!question) {
    throw new Error(`Rectification question '${questionId}' not found in question bank`);
  }

  const optIndex = question.options.findIndex((o) => o.id === answerValue);
  if (optIndex < 0) {
    throw new Error(`Invalid option '${answerValue}' for rectification question '${questionId}'`);
  }

  const colMatrix = buildNormalizedColumnMatrix(question);
  const optRow = colMatrix[optIndex]!;

  const unnormWeights: bigint[] = state.candidates.map(
    (c) => BigInt(c.probMicro) * BigInt(optRow[c.shichenBranch]!),
  );
  const postMicro = normalizeMicroProbs(unnormWeights);

  const newCandidates: RectificationCandidate[] = state.candidates.map((c, idx) => ({
    shichenBranch: c.shichenBranch,
    shichenBranchVi: c.shichenBranchVi,
    probMicro: postMicro[idx]!,
  }));

  const entropyBeforeMillibits = state.entropyMillibits;
  const entropyAfterMillibits = computeEntropyMillibits(postMicro);

  const askedQuestionIds = state.askedQuestionIds.includes(questionId)
    ? [...state.askedQuestionIds]
    : [...state.askedQuestionIds, questionId];

  const answers = [
    ...state.answers,
    {
      questionId,
      optionId: answerValue,
      entropyBeforeMillibits,
      entropyAfterMillibits,
    },
  ];

  const { top1ProbMicro, top2ProbMicro, topBranch } = summarizeTopTwo(newCandidates);
  const locked = isBayesianLocked(top1ProbMicro, top2ProbMicro);

  const askedSet = new Set(askedQuestionIds);
  const remainingCount = questionBank.filter(
    (q) => !askedSet.has(q.id) && isQuestionEligibleForAge(q, state.userAge),
  ).length;

  let status: RectificationState['status'];
  let lockedShichenBranch: number | null = null;
  if (locked) {
    status = 'LOCKED';
    lockedShichenBranch = topBranch;
  } else if (answers.length >= state.maxQuestions || remainingCount === 0) {
    status = 'INVARIANT_INTERSECTION';
  } else {
    status = 'ACTIVE';
  }

  return {
    schemaVersion: '1.0.0',
    status,
    candidates: newCandidates,
    entropyMillibits: entropyAfterMillibits,
    askedQuestionIds,
    answers,
    maxQuestions: state.maxQuestions,
    userAge: state.userAge,
    lockedShichenBranch,
    top1ProbMicro,
    top2ProbMicro,
  };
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
  let survivingReports: SolverReportIR[] = [];
  let survivingBranches: number[] = [];

  if (candidateReports.length > 0 && isWeightedReportEntry(candidateReports[0]!)) {
    const weighted = candidateReports as readonly WeightedCandidateReport[];
    const filtered = weighted.filter((w) => w.probMicro >= SURVIVING_THRESHOLD_MICRO);
    const chosen = filtered.length > 0 ? filtered : [weighted.reduce((a, b) => (b.probMicro > a.probMicro ? b : a))];
    survivingReports = chosen.map((w) => w.report);
    survivingBranches = chosen.map((w, idx) => w.shichenBranch ?? idx).sort((a, b) => a - b);
  } else {
    const plain = candidateReports as readonly SolverReportIR[];
    if (probsOrState === undefined) {
      survivingReports = [...plain];
      survivingBranches = plain.map((_, idx) => idx);
    } else {
      const isArr = Array.isArray(probsOrState);
      const probs = isArr ? (probsOrState as readonly number[]) : null;
      const cands = isArr ? null : (probsOrState as RectificationState).candidates;
      const len = probs ? plain.length : Math.min(plain.length, cands!.length);
      const probAt = (i: number): number => (probs ? (probs[i] ?? 0) : cands![i]!.probMicro);
      const branchAt = (i: number): number => (probs ? i : cands![i]!.shichenBranch);
      const indices: number[] = [];
      for (let i = 0; i < len; i++) if (probAt(i) >= SURVIVING_THRESHOLD_MICRO) indices.push(i);
      if (indices.length === 0 && len > 0) {
        let best = 0;
        for (let i = 1; i < len; i++) if (probAt(i) > probAt(best)) best = i;
        indices.push(best);
      }
      survivingReports = indices.map((i) => plain[i]!);
      survivingBranches = probs ? indices : indices.map(branchAt).sort((a, b) => a - b);
    }
  }

  let invariantNodes: ProvenanceNode[] = [];
  let invariantClaimsVi: string[] = [];

  if (survivingReports.length > 0) {
    const firstReport = survivingReports[0]!;
    const intersect = (pick: (n: ProvenanceNode) => string): Set<string> => {
      const s = new Set(firstReport.nodes.map(pick));
      for (let i = 1; i < survivingReports.length; i++) {
        const cur = new Set(survivingReports[i]!.nodes.map(pick));
        for (const x of s) if (!cur.has(x)) s.delete(x);
      }
      return s;
    };
    const commonNodeIds = intersect((n) => n.nodeId);
    invariantNodes = firstReport.nodes
      .filter((n) => commonNodeIds.has(n.nodeId))
      .sort((a, b) => (a.stratum !== b.stratum ? a.stratum - b.stratum : cmpStr(a.nodeId, b.nodeId)));

    const commonClaims = intersect((n) => n.claimVi);
    const seenClaims = new Set<string>();
    for (const node of firstReport.nodes) {
      if (commonClaims.has(node.claimVi) && !seenClaims.has(node.claimVi)) {
        seenClaims.add(node.claimVi);
        invariantClaimsVi.push(node.claimVi);
      }
    }
  }

  return {
    schemaVersion: '1.0.0',
    mode: 'INVARIANT_INTERSECTION',
    survivingCandidateCount: survivingReports.length,
    survivingBranches,
    invariantNodes,
    invariantClaimsVi,
    invariantBaziPillars: {
      yearPillar: bazi.yearPillar.pillar,
      monthPillar: bazi.monthPillar.pillar,
      dayPillar: bazi.dayPillar.pillar,
    },
  };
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

  // EXACT_TIME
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
  if (candidateCharts.length === 0) {
    throw new Error('createRectificationSessionFromCharts requires at least 1 candidate ChartIR');
  }
  const sortedCharts = [...candidateCharts].sort(
    (a, b) => a.temporal.trueSolarTime.shichenBranch - b.temporal.trueSolarTime.shichenBranch,
  );
  const candidateBranches = Array.from(
    new Set(sortedCharts.map((c) => floorMod(c.temporal.trueSolarTime.shichenBranch, 12))),
  ).sort((a, b) => a - b);

  const mode: BirthTimeCertaintyMode = options?.mode ?? 'UNKNOWN';
  const priorWeights = computeCertaintyPriorWeights(
    mode,
    options?.ambiguousBranches ?? [],
    options?.centerBranch,
    options?.birthTimeWindow,
  );
  const maxQuestions = options?.maxQuestions ?? (mode === 'UNKNOWN' ? 6 : 5);
  const state = createInitialRectificationState({
    candidateBranches,
    priorWeights,
    maxQuestions,
    userAge: options?.userAge ?? null,
  });
  const compiledBank = compileChartConditionedBank(
    sortedCharts,
    options?.questionBank ?? loadPublicRectificationQuestions(),
  );
  const chartFeatures = sortedCharts.map(extractChartRectificationFeatures);

  return {
    state,
    compiledBank,
    chartFeatures,
  };
}
