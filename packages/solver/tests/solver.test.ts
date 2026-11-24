import { execFileSync } from 'node:child_process';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { normalizeBirthTemporal } from '@sovana/geo-time';
import { compileChartIR } from '@sovana/kernel';
import {
  PUBLIC_RECTIFICATION_QUESTIONS,
  answerQuestion,
  canonicalJson,
  computeEntropyMillibits,
  computeInvariantIntersection,
  createInitialRectificationState,
  evaluateRulesDAG,
  loadSampleRules,
  normalizeMicroProbs,
  selectNextQuestion,
  sha256Canonical,
  validateQuestionBank,
} from '../src/index.js';
import type { RectificationQuestion, RuleIR } from '../src/index.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '../../..');

function makeRng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s ^= s << 13;
    s ^= s >>> 17;
    s ^= s << 5;
    return s >>> 0;
  };
}

function shuffleDeterministic<T>(items: readonly T[], rng: () => number): T[] {
  const arr = [...items];
  for (let i = arr.length - 1; i > 0; i--) {
    const j = rng() % (i + 1);
    const tmp = arr[i]!;
    arr[i] = arr[j]!;
    arr[j] = tmp;
  }
  return arr;
}

describe('@sovana/solver — Stratified Forward-Chaining DAG & Confluence', () => {
  it('loads all 56 public sample rules and satisfies Church-Rosser Confluence across 20 permutations', () => {
    const rules = loadSampleRules();
    expect(rules.length).toBe(56);

    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 10,
      minute: 30,
      location: 'Đà Nẵng',
      migrationDestination: 'TP. Hồ Chí Minh',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      castMaiHoa: true,
    });

    const baselineReport = evaluateRulesDAG(chart, rules);
    const baselineSha = sha256Canonical(baselineReport);
    expect(baselineReport.totalRulesEvaluated).toBe(56);
    expect(baselineReport.strataEvaluated).toEqual([1, 2]);
    expect(baselineReport.nodes.length).toBeGreaterThan(0);

    const rng = makeRng(0x20261125);
    for (let trial = 0; trial < 20; trial++) {
      const permuted = shuffleDeterministic(rules, rng);
      const report = evaluateRulesDAG(chart, permuted);
      expect(sha256Canonical(report)).toBe(baselineSha);
      expect(canonicalJson(report)).toBe(canonicalJson(baselineReport));
    }
  });

  it('tracks Paraconsistent CROSS_SILO conflicts on Can Canh without overwriting either silo', () => {
    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 10,
      minute: 30,
      location: 'Đà Nẵng',
    });
    const chart = compileChartIR({ temporal, gender: 'male' });
    expect(chart.temporal.pillars.lunarYearPillar.stemIndex).toBe(6); // Can Canh

    const report = evaluateRulesDAG(chart);
    const nodeIds = new Set(report.nodes.map((n) => n.nodeId));

    // Both Nam Phai and Toan Thu Can Canh axioms must coexist in Provenance DAG
    expect(nodeIds.has('NP-017')).toBe(true); // Nam Phái Thái Âm Hóa Kỵ (HUNG, tai)
    expect(nodeIds.has('TT-007')).toBe(true); // Toàn Thư Thái Âm Hóa Khoa (CAT, tai)
    expect(nodeIds.has('NP-018')).toBe(true); // Nam Phái Thiên Đồng Hóa Khoa (CAT, phuc)
    expect(nodeIds.has('TT-008')).toBe(true); // Toàn Thư Thiên Đồng Hóa Kỵ (HUNG, phuc)
    expect(nodeIds.has('CR-006')).toBe(true); // Stratum 2 cross arbiter

    const crossConflicts = report.conflicts.filter((c) => c.kind === 'CROSS_SILO');
    expect(crossConflicts.length).toBeGreaterThanOrEqual(2);

    const taiConflict = crossConflicts.find((c) => c.domain === 'tai');
    expect(taiConflict).toBeDefined();
    expect(taiConflict!.positiveNodeIds).toContain('TT-007');
    expect(taiConflict!.negativeNodeIds).toContain('NP-017');

    const phucConflict = crossConflicts.find((c) => c.domain === 'phuc');
    expect(phucConflict).toBeDefined();
    expect(phucConflict!.positiveNodeIds).toContain('NP-018');
    expect(phucConflict!.negativeNodeIds).toContain('TT-008');
  });

  it('computes shortest proof depth, IsomorphicContextFilter, and extended Bazi/Liuyao AST ops', () => {
    const temporal = normalizeBirthTemporal({
      year: 1996,
      month: 5,
      day: 20,
      hour: 4,
      minute: 0,
      location: 'Hà Nội',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'female',
      liuyaoLines: [9, 7, 8, 6, 7, 8],
    });

    const customRules: RuleIR[] = [
      {
        id: 'R-S1-FAST',
        silo: 'bazi',
        stratum: 1,
        domain: 'quan',
        polarity: 'CAT',
        when: { op: 'day_stem_in', stems: [chart.temporal.pillars.dayPillar.stemIndex] },
        claimVi: 'Nhật can hợp cách',
        actionableAdviceVi: 'Phát huy chuyên môn cốt lõi',
        classicalSource: 'Cùng Thông Bảo Giám',
        careerCategories: ['TECH', 'RESEARCH'],
      },
      {
        id: 'R-S1-MONTH',
        silo: 'bazi',
        stratum: 1,
        domain: 'quan',
        polarity: 'HUNG',
        when: {
          op: 'and',
          args: [
            { op: 'month_branch_in', branches: [chart.temporal.pillars.baziMonthPillar.branchIndex] },
            { op: 'liuyao_has_moving', value: true },
          ],
        },
        claimVi: 'Nguyệt lệnh kiêm hào động cảnh báo biến chuyển',
        classicalSource: 'Tăng San Bốc Dịch',
      },
      {
        id: 'R-S2-CHAIN',
        silo: 'bazi',
        stratum: 2,
        domain: 'quan',
        polarity: 'CAT',
        when: { op: 'derived_node', nodeId: 'R-S1-FAST' },
        claimVi: 'Suy diễn tầng 2',
        classicalSource: 'Test',
      },
      {
        id: 'R-S3-DIAMOND',
        silo: 'cross',
        stratum: 3,
        domain: 'quan',
        polarity: 'CAT',
        when: {
          op: 'or',
          args: [
            { op: 'derived_node', nodeId: 'R-S2-CHAIN' }, // depth 2 -> would give 3
            { op: 'derived_node', nodeId: 'R-S1-FAST' }, // depth 1 -> shortest depth = 2!
          ],
        },
        claimVi: 'Hội tụ đường chứng minh ngắn nhất',
        classicalSource: 'Test',
      },
    ];

    const repAllowed = evaluateRulesDAG(chart, customRules, { careerCategory: 'TECH' });
    const diamond = repAllowed.nodes.find((n) => n.nodeId === 'R-S3-DIAMOND');
    expect(diamond).toBeDefined();
    expect(diamond!.proofDepth).toBe(2);
    expect(diamond!.parentNodeIds).toEqual(['R-S1-FAST']);
    expect(repAllowed.nodes.find((n) => n.nodeId === 'R-S1-FAST')!.actionableAdviceVi).toBe(
      'Phát huy chuyên môn cốt lõi',
    );
    expect(
      repAllowed.conflicts.some(
        (c) => c.kind === 'INTRA_SILO_PARACONSISTENT' && c.domain === 'quan',
      ),
    ).toBe(true);

    const repFilteredOut = evaluateRulesDAG(chart, customRules, { careerCategory: 'FINANCE' });
    expect(repFilteredOut.nodes.some((n) => n.nodeId === 'R-S1-FAST')).toBe(false);
    expect(repFilteredOut.nodes.some((n) => n.nodeId === 'R-S3-DIAMOND')).toBe(false);
  });
});

describe('@sovana/solver — Shannon-Entropy Anti-Barnum Bayesian Rectification', () => {
  it('rejects Barnum / personality questions immediately', () => {
    const barnumBank = [
      {
        id: 'BARNUM-1',
        category: 'PERSONALITY_TRAIT' as unknown as RectificationQuestion['category'],
        promptVi: 'Bạn có phải người đôi khi hướng nội nhưng lúc cần lại hướng ngoại không?',
        options: [
          { id: 'YES', labelVi: 'Đúng' },
          { id: 'NO', labelVi: 'Không' },
        ],
        likelihoodMatrixMicro: {
          YES: new Array<number>(12).fill(500_000),
          NO: new Array<number>(12).fill(500_000),
        },
      },
    ];
    expect(() => validateQuestionBank(barnumBank)).toThrow(/Anti-Barnum violation/);
  });

  it('converges to LOCKED (P >= 0.80, ratio >= 3.0) in <= 4 questions for a true Giờ Dần user (and all 12 Shichen)', () => {
    for (let trueBranch = 0; trueBranch < 12; trueBranch++) {
      let state = createInitialRectificationState({ userAge: 28 });
      expect(state.entropyMillibits).toBe(3585);
      expect(state.candidates.reduce((acc, c) => acc + c.probMicro, 0)).toBe(1_000_000);

      let steps = 0;
      while (state.status === 'ACTIVE') {
        const next = selectNextQuestion(state, PUBLIC_RECTIFICATION_QUESTIONS);
        expect(next).not.toBeNull();
        expect(next!.expectedInfoGainMillibits).toBeGreaterThan(0);

        const q = next!.question;
        const mat = q.likelihoodMatrixMicro as Record<string, readonly number[]>;
        let bestOptId = q.options[0]!.id;
        let bestLikelihood = -1;
        for (const opt of q.options) {
          const l = mat[opt.id]![trueBranch]!;
          if (l > bestLikelihood) {
            bestLikelihood = l;
            bestOptId = opt.id;
          }
        }

        state = answerQuestion(state, q.id, bestOptId, PUBLIC_RECTIFICATION_QUESTIONS);
        expect(state.candidates.reduce((acc, c) => acc + c.probMicro, 0)).toBe(1_000_000);
        steps++;
      }

      expect(steps).toBeLessThanOrEqual(4);
      expect(state.status).toBe('LOCKED');
      expect(state.lockedShichenBranch).toBe(trueBranch);
      expect(state.top1ProbMicro).toBeGreaterThanOrEqual(800_000);
      expect(state.top1ProbMicro).toBeGreaterThanOrEqual(3 * state.top2ProbMicro);
    }
  });

  it('triggers Bayesian Safety Brake -> INVARIANT_INTERSECTION on ambiguous/neutral answers', () => {
    let state = createInitialRectificationState({ candidateBranches: [1, 2], maxQuestions: 5 });
    expect(computeEntropyMillibits(normalizeMicroProbs([1, 1]))).toBe(1000);

    while (state.status === 'ACTIVE') {
      const next = selectNextQuestion(state);
      expect(next).not.toBeNull();
      state = answerQuestion(state, next!.questionId, 'OPT_NA');
    }

    expect(state.status).toBe('INVARIANT_INTERSECTION');
    expect(state.lockedShichenBranch).toBeNull();
    expect(state.answers.length).toBe(5);

    // Build candidate reports for Sửu (02:00) and Dần (04:00) on same date
    const tSuu = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 2,
      minute: 0,
      location: 'Hà Nội',
    });
    const tDan = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 4,
      minute: 0,
      location: 'Hà Nội',
    });
    const cSuu = compileChartIR({ temporal: tSuu, gender: 'male' });
    const cDan = compileChartIR({ temporal: tDan, gender: 'male' });
    const rSuu = evaluateRulesDAG(cSuu);
    const rDan = evaluateRulesDAG(cDan);

    const intersection = computeInvariantIntersection([rSuu, rDan], cDan.bazi, state);
    expect(intersection.mode).toBe('INVARIANT_INTERSECTION');
    expect(intersection.survivingCandidateCount).toBe(2);
    expect(intersection.survivingBranches).toEqual([1, 2]);
    expect(intersection.invariantBaziPillars.dayPillar).toEqual(cSuu.bazi.dayPillar.pillar);

    // Every invariant node must appear in BOTH rSuu and rDan
    const suuIds = new Set(rSuu.nodes.map((n) => n.nodeId));
    const danIds = new Set(rDan.nodes.map((n) => n.nodeId));
    for (const node of intersection.invariantNodes) {
      expect(suuIds.has(node.nodeId)).toBe(true);
      expect(danIds.has(node.nodeId)).toBe(true);
    }
  });

  it('produces 100% Bit-Exact SHA-256 digests matching Python sovana.solver across 100 full-stack vectors', () => {
    const tsVectorHashes: string[] = [];
    for (let i = 0; i < 100; i++) {
      const y = 1910 + ((i * 17) % 180);
      const m = 1 + ((i * 5) % 12);
      const d = 1 + ((i * 7) % 28);
      const h = (i * 3) % 24;
      const min = (i * 11) % 60;
      const gender = i % 2 === 0 ? 'male' : 'female';
      const loc = i % 3 === 0 ? 'Hà Nội' : i % 3 === 1 ? 'Sài Gòn' : 'Đà Nẵng';
      const mig = i % 4 === 0 ? 'TP. Hồ Chí Minh' : undefined;

      const temporal = normalizeBirthTemporal(
        mig !== undefined
          ? { year: y, month: m, day: d, hour: h, minute: min, location: loc, migrationDestination: mig }
          : { year: y, month: m, day: d, hour: h, minute: min, location: loc },
      );
      const chart = compileChartIR({
        temporal,
        gender,
        castMaiHoa: i % 2 === 0,
      });
      const dagReport = evaluateRulesDAG(chart);

      let rectState = createInitialRectificationState(
        i % 4 === 0
          ? { candidateBranches: [h >> 1, ((h >> 1) + 1) % 12], userAge: i % 5 === 0 ? 8 : 30 }
          : { userAge: i % 5 === 0 ? 8 : 30 },
      );
      const firstSel = selectNextQuestion(rectState);
      if (firstSel) {
        const opt = firstSel.question.options[i % firstSel.question.options.length]!.id;
        rectState = answerQuestion(rectState, firstSel.questionId, opt);
      }
      const inter = computeInvariantIntersection([dagReport], chart.bazi);
      tsVectorHashes.push(sha256Canonical({ dagReport, firstSel, rectState, inter }));
    }

    const pyScript = [
      'import json',
      'from sovana.geo_time import normalize_birth_temporal, sha256_canonical',
      'from sovana.kernel import compile_chart_ir',
      'from sovana.solver import answer_question, compute_invariant_intersection, create_initial_rectification_state, evaluate_rules_dag, select_next_question',
      'out = []',
      'for i in range(100):',
      '    y = 1910 + ((i * 17) % 180)',
      '    m = 1 + ((i * 5) % 12)',
      '    d = 1 + ((i * 7) % 28)',
      '    h = (i * 3) % 24',
      '    mn = (i * 11) % 60',
      '    g = "male" if i % 2 == 0 else "female"',
      '    loc = "Hà Nội" if i % 3 == 0 else ("Sài Gòn" if i % 3 == 1 else "Đà Nẵng")',
      '    mig = "TP. Hồ Chí Minh" if i % 4 == 0 else None',
      '    t = normalize_birth_temporal(y, m, d, h, mn, loc, migration_destination=mig)',
      '    c = compile_chart_ir(t, g, cast_mai_hoa=(i % 2 == 0))',
      '    dag_rep = evaluate_rules_dag(c)',
      '    cb = [h >> 1, ((h >> 1) + 1) % 12] if i % 4 == 0 else None',
      '    age = 8 if i % 5 == 0 else 30',
      '    st = create_initial_rectification_state(candidate_branches=cb, user_age=age)',
      '    sel = select_next_question(st)',
      '    if sel is not None:',
      '        opt = sel.question.options[i % len(sel.question.options)].id',
      '        st = answer_question(st, sel.question_id, opt)',
      '    inter = compute_invariant_intersection([dag_rep], c.bazi)',
      '    out.append(sha256_canonical({"dagReport": dag_rep, "firstSel": sel, "rectState": st, "inter": inter}))',
      'print(json.dumps(out))',
    ].join('\n');

    const pyStdout = execFileSync('uv', ['run', 'python', '-c', pyScript], {
      cwd: repoRoot,
      encoding: 'utf-8',
    });
    const pyVectorHashes = JSON.parse(pyStdout.trim()) as string[];

    expect(pyVectorHashes.length).toBe(100);
    expect(tsVectorHashes).toEqual(pyVectorHashes);
  });
});
