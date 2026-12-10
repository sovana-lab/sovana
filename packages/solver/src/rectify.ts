import { BRANCHES_VI, floorMod, getSovanaWasmEngine } from 'sovana-geo-time';
import type { BaziChartIR, ChartIR } from 'sovana-kernel';
import { loadRectificationQuestions } from './store.js';
import type {
  BirthTimeCertaintyMode,
  BirthTimeWindow,
  ChartPredicate,
  ChartRectificationFeatures,
  CreateRectificationSessionOptions,
  InitRectificationOptions,
  InvariantIntersectionReport,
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

export function normalizeMicroProbs(weights: readonly (number | bigint)[]): number[] {
  const n = weights.length;
  if (n === 0) throw new Error('Cannot normalize empty probability weight vector');
  const bigWeights = weights.map((w) => {
    const bw = typeof w === 'bigint' ? w : BigInt(Math.max(0, Math.trunc(w)));
    return bw < 0n ? 0n : bw;
  });
  const sum = bigWeights.reduce((acc, bw) => acc + bw, 0n);
  const eff = sum === 0n ? bigWeights.map(() => 1n) : bigWeights;
  const effSum = sum === 0n ? BigInt(n) : sum;
  const quotients: number[] = new Array<number>(n);
  const remainders: Array<{ idx: number; rem: bigint }> = [];
  let qSum = 0;
  for (let i = 0; i < n; i++) {
    const scaled = eff[i]! * MICRO_SCALE_BIG;
    const q = Number(scaled / effSum);
    quotients[i] = q;
    qSum += q;
    remainders.push({ idx: i, rem: scaled % effSum });
  }
  remainders.sort((a, b) => (a.rem > b.rem ? -1 : a.rem < b.rem ? 1 : a.idx - b.idx));
  for (let k = 0; k < MICRO_SCALE - qSum; k++) {
    const target = remainders[k]!;
    quotients[target.idx] = quotients[target.idx]! + 1;
  }
  return quotients;
}

export function computeEntropyMillibits(probsMicro: readonly number[]): number {
  let h = 0.0;
  for (const p of probsMicro) {
    if (p > 0) {
      const r = p / MICRO_SCALE;
      h -= r * Math.log2(r);
    }
  }
  return Math.floor(Math.max(0, h) * 1000.0 + 0.5);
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

export function validateQuestionBank(questionBank: readonly RectificationQuestion[]): void {
  for (const q of questionBank) {
    if (!ALLOWED_CATEGORIES.has(q.category)) {
      throw new Error(
        `Anti-Barnum violation in question '${q.id}': category '${String(q.category)}' is forbidden; allowed categories are RETRODICTIVE_TIMELINE, SOMATIC_MEDICAL, KINSHIP_TOPOLOGY`,
      );
    }
  }
  getSovanaWasmEngine().validateQuestionBank(JSON.stringify(questionBank));
}

export function createInitialRectificationState(
  options?: InitRectificationOptions,
): RectificationState {
  const state = JSON.parse(
    getSovanaWasmEngine().createInitialRectificationState(options ? JSON.stringify(options) : '{}'),
  ) as RectificationState;
  if (options?.userAge !== undefined) state.userAge = options.userAge;
  return state;
}

export function selectNextQuestion(
  state: RectificationState,
  questionBank?: readonly RectificationQuestion[],
): QuestionSelectionResult | null {
  return JSON.parse(
    getSovanaWasmEngine().selectNextQuestion(
      JSON.stringify({ state, ...(questionBank !== undefined ? { questionBank } : {}) }),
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
      JSON.stringify({ state, questionId, answerValue, ...(questionBank !== undefined ? { questionBank } : {}) }),
    ),
  ) as RectificationState;
  if (typeof state.userAge === 'number' && !Number.isFinite(state.userAge)) next.userAge = state.userAge;
  return next;
}

function isWeightedReportEntry(item: SolverReportIR | WeightedCandidateReport): item is WeightedCandidateReport {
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
        return { shichenBranch: b, shichenBranchVi: BRANCHES_VI[b]!, probMicro: w.probMicro };
      }),
      answers: [],
    };
    return JSON.parse(
      getSovanaWasmEngine().computeInvariantIntersection(
        JSON.stringify({ candidateReports: weighted.map((w) => w.report), bazi, state: syntheticState }),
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

export function computeCertaintyPriorWeights(
  mode: BirthTimeCertaintyMode,
  ambiguousBranches: readonly number[] = [],
  centerBranch?: number | undefined,
  window?: BirthTimeWindow | undefined,
): number[] {
  return JSON.parse(
    getSovanaWasmEngine().computeCertaintyPriorWeights(
      JSON.stringify({
        mode,
        ambiguousBranches: [...ambiguousBranches],
        ...(centerBranch !== undefined ? { centerBranch } : {}),
        ...(window !== undefined ? { window } : {}),
      }),
    ),
  ) as number[];
}

export function evalChartPredicate(predicate: ChartPredicate, chart: ChartIR): boolean {
  return JSON.parse(
    getSovanaWasmEngine().evalChartPredicate(JSON.stringify({ predicate, chart })),
  ) as boolean;
}

export function extractChartRectificationFeatures(chart: ChartIR): ChartRectificationFeatures {
  return JSON.parse(
    getSovanaWasmEngine().extractChartRectificationFeatures(JSON.stringify(chart)),
  ) as ChartRectificationFeatures;
}

export function compileChartConditionedBank(
  candidateCharts: readonly ChartIR[],
  bank: readonly RectificationQuestion[] = loadPublicRectificationQuestions(),
): RectificationQuestion[] {
  return createRectificationSessionFromCharts(candidateCharts, { questionBank: [...bank] }).compiledBank;
}

export function createRectificationSessionFromCharts(
  candidateCharts: readonly ChartIR[],
  options?: CreateRectificationSessionOptions,
): RectificationSession {
  return JSON.parse(
    getSovanaWasmEngine().createRectificationSessionFromCharts(
      JSON.stringify({ candidateCharts, ...(options !== undefined ? { options } : {}) }),
    ),
  ) as RectificationSession;
}
