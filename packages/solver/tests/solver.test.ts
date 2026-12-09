import { execFileSync } from 'node:child_process';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { normalizeBirthTemporal } from 'sovana-geo-time';
import { compileChartIR } from 'sovana-kernel';
import {
  CAT_AUX_STARS,
  PUBLIC_RECTIFICATION_QUESTIONS,
  SAT_AUX_STARS,
  STRONG_SAT_STARS,
  answerQuestion,
  canonicalJson,
  computeCertaintyPriorWeights,
  computeEntropyMillibits,
  computeExpertPalaceScores,
  computeInvariantIntersection,
  createInitialRectificationState,
  createRectificationSessionFromCharts,
  evalChartPredicate,
  evaluateRulesDAG,
  getEffectiveMajorStars,
  loadPublicRectificationQuestions,
  loadSampleRules,
  normalizeMicroProbs,
  scoreTierFromNumber,
  selectNextQuestion,
  sha256Canonical,
  validateQuestionBank,
} from '../src/index.js';
import type {
  BirthTimeWindow,
  IsomorphicContextFilter,
  RectificationQuestion,
  RuleIR,
} from '../src/index.js';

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

describe('sovana-solver — Stratified Forward-Chaining DAG & Confluence', () => {
  it('loads all 72 public sample rules and satisfies Church-Rosser Confluence across 20 permutations', () => {
    const rules = loadSampleRules();
    expect(rules.length).toBe(72);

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
    expect(baselineReport.totalRulesEvaluated).toBe(72);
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

  it('evaluates all 5 new Ziwei ConditionAST ops and all 5 new LiuyaoStateFlag values accurately', () => {
    // 1980-08-15 00:30 Đà Nẵng (male) has Vô Chính Diệu Mệnh + populated palaces
    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 0,
      minute: 30,
      location: 'Đà Nẵng',
    });
    const baseChart = compileChartIR({
      temporal,
      gender: 'male',
      liuyaoLines: [7, 8, 7, 8, 7, 8],
    });

    const zwNp = baseChart.ziweiNamPhai;
    const zwTt = baseChart.ziweiToanThu;
    const menhP = zwNp.palaces.find((p) => p.palaceName === 'Mệnh')!;
    const thanP = zwNp.palaces.find((p) => p.isThan || p.branchIndex === zwNp.thanBranch)!;
    const noBocTt = zwTt.palaces.find((p) => p.palaceName === 'Nô Bộc')!;
    const vcdPalace = zwNp.palaces.find((p) => p.majorStars.length === 0)!;
    const populatedPalace = zwNp.palaces.find((p) => p.majorStars.length >= 1)!;
    expect(vcdPalace).toBeDefined();
    expect(populatedPalace).toBeDefined();

    const relTargets = {
      opposite: (menhP.branchIndex + 6) % 12,
      prev: (menhP.branchIndex + 11) % 12,
      next: (menhP.branchIndex + 1) % 12,
      nhi_hop: (13 - menhP.branchIndex) % 12,
    } as const;

    const getFirstStar = (branchIdx: number): string => {
      const p = zwNp.palaces.find((pal) => pal.branchIndex === branchIdx)!;
      return p.majorStars[0]?.name ?? p.minorStars[0]?.name ?? p.thaiTueStar;
    };

    const twoStarPalace = [...zwNp.palaces]
      .sort((a, b) => a.branchIndex - b.branchIndex)
      .find((p) => p.majorStars.length + p.minorStars.length >= 2)!;
    const twoStars = [...twoStarPalace.majorStars, ...twoStarPalace.minorStars]
      .slice(0, 2)
      .map((s) => s.name);
    const sortedTwoStars = [...new Set(twoStars)].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));

    // Craft deterministic Liuyao chart state to verify all 5 new LiuyaoStateFlag conditions
    const lyBase = baseChart.liuyao!;
    const theIdx = lyBase.lines.findIndex((l) => l.isThe);
    const theLineOrig = lyBase.lines[theIdx]!;
    // Make month=Dần (2, Mộc), theLine=Hỏa (Tướng in Mộc), static, nhatThan=(theLine.branch + 6)%12
    const modifiedLines = lyBase.lines.map((l, idx) => {
      if (idx === theIdx) {
        return {
          ...l,
          isMoving: false,
          elementVi: 'Hỏa',
          isTuanKhong: true,
          isNguyetPha: false,
        };
      }
      if (idx === 0) {
        return { ...l, isTuanKhong: false, isNguyetPha: true };
      }
      return { ...l, isTuanKhong: false, isNguyetPha: false };
    });

    const chartAmDong = {
      ...baseChart,
      liuyao: {
        ...lyBase,
        monthBranchIndex: 2, // Dần (Mộc) -> Mộc sinh Hỏa (Tướng)
        nhatThanBranch: (theLineOrig.branchIndex + 6) % 12,
        lines: modifiedLines,
        phucThan: [
          {
            lineNumber: 1,
            missingRelativeVi: 'Thê Tài',
            stemIndex: 0,
            branchIndex: 4,
            branchVi: 'Thìn',
            elementVi: 'Hỏa',
            phiThanBranchVi: 'Dần',
            phiThanElementVi: 'Mộc', // Mộc sinh Hỏa -> phiSinhPhuc
            phiThanRelativeVi: 'Huynh Đệ',
            phiSinhPhuc: true,
            phiKhacPhuc: false,
            phucKhacPhi: false,
            phiBlocksPhuc: false,
            status: 'HUU_DUNG',
            reasonsVi: [],
          },
          {
            lineNumber: 2,
            missingRelativeVi: 'Quan Quỷ',
            stemIndex: 1,
            branchIndex: 6,
            branchVi: 'Ngọ',
            elementVi: 'Mộc',
            phiThanBranchVi: 'Thân',
            phiThanElementVi: 'Kim', // Kim khắc Mộc -> phiKhacPhuc
            phiThanRelativeVi: 'Phụ Mẫu',
            phiSinhPhuc: false,
            phiKhacPhuc: true,
            phucKhacPhi: false,
            phiBlocksPhuc: false,
            status: 'VO_DUNG',
            reasonsVi: [],
          },
        ],
      },
    };

    const rules: RuleIR[] = [
      {
        id: 'OP-BRANCH-THAN',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'palace_branch_in', palace: 'Thân', branches: [thanP.branchIndex] },
        claimVi: 'Cung Thân hợp chi',
        classicalSource: 'Test',
      },
      {
        id: 'OP-BRANCH-NOBOC-TT',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_branch_in',
          palace: 'Giao Hữu',
          branches: [noBocTt.branchIndex],
          silo: 'toan-thu',
        },
        claimVi: 'Giao Hữu (Nô Bộc) Toàn Thư hợp chi',
        classicalSource: 'Test',
      },
      {
        id: 'OP-BRANCH-MISS',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: {
          op: 'palace_branch_in',
          palace: 'Mệnh',
          branches: [(menhP.branchIndex + 1) % 12],
        },
        claimVi: 'Không khớp chi Mệnh',
        classicalSource: 'Test',
      },
      {
        id: 'OP-REL-OPP',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_in_relative_palace',
          palace: 'Mệnh',
          relation: 'opposite',
          star: getFirstStar(relTargets.opposite),
        },
        claimVi: 'Đối cung',
        classicalSource: 'Test',
      },
      {
        id: 'OP-REL-PREV',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_in_relative_palace',
          palace: 'Mệnh',
          relation: 'prev',
          star: getFirstStar(relTargets.prev),
        },
        claimVi: 'Giáp tiền',
        classicalSource: 'Test',
      },
      {
        id: 'OP-REL-NEXT',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_in_relative_palace',
          palace: 'Mệnh',
          relation: 'next',
          star: getFirstStar(relTargets.next),
        },
        claimVi: 'Giáp hậu',
        classicalSource: 'Test',
      },
      {
        id: 'OP-REL-NHIHOP',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_in_relative_palace',
          palace: 'Mệnh',
          relation: 'nhi_hop',
          star: getFirstStar(relTargets.nhi_hop),
        },
        claimVi: 'Nhị hợp',
        classicalSource: 'Test',
      },
      {
        id: 'OP-MAJOR-VCD',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'palace_major_count', palace: vcdPalace.palaceName, exact: 0 },
        claimVi: 'Vô Chính Diệu',
        classicalSource: 'Test',
      },
      {
        id: 'OP-MAJOR-RANGE',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_major_count',
          palace: populatedPalace.palaceName,
          min: populatedPalace.majorStars.length,
          max: populatedPalace.majorStars.length,
        },
        claimVi: 'Đúng số chính tinh',
        classicalSource: 'Test',
      },
      {
        id: 'OP-MAJOR-MISS',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'palace_major_count', palace: vcdPalace.palaceName, min: 1 },
        claimVi: 'Không khớp min 1',
        classicalSource: 'Test',
      },
      {
        id: 'OP-STAR-COUNT-DEDUP',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_star_count_in',
          palace: twoStarPalace.palaceName,
          stars: [twoStars[0]!, twoStars[0]!, twoStars[1]!, 'SaoKhongTonTai'],
          min: 2,
          max: 2,
        },
        claimVi: 'Đếm sao duy nhất đúng 2',
        classicalSource: 'Test',
      },
      {
        id: 'OP-STAR-COUNT-MISS',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: {
          op: 'palace_star_count_in',
          palace: twoStarPalace.palaceName,
          stars: [twoStars[0]!, twoStars[0]!, twoStars[1]!],
          min: 3, // duplicate should not inflate count to 3
        },
        claimVi: 'Trùng tên không tính 2 lần',
        classicalSource: 'Test',
      },
      {
        id: 'OP-COLOC-PALACE',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_co_located',
          palace: twoStarPalace.palaceName,
          stars: [twoStars[1]!, twoStars[0]!, twoStars[1]!],
        },
        claimVi: 'Đồng cung tại cung chỉ định',
        classicalSource: 'Test',
      },
      {
        id: 'OP-COLOC-ANY',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'star_co_located',
          stars: [twoStars[1]!, twoStars[0]!],
        },
        claimVi: 'Đồng cung bất kỳ',
        classicalSource: 'Test',
      },
      {
        id: 'OP-COLOC-EMPTY',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'star_co_located', stars: [] },
        claimVi: 'Rỗng không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'LY-PHUC-HAS',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'TRUNG',
        when: { op: 'liuyao_state_flag', flag: 'hasPhucThan' },
        claimVi: 'Có Phục Thần',
        classicalSource: 'Test',
      },
      {
        id: 'LY-PHUC-SINH',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'CAT',
        when: { op: 'liuyao_state_flag', flag: 'phiSinhPhuc' },
        claimVi: 'Phi sinh Phục',
        classicalSource: 'Test',
      },
      {
        id: 'LY-PHUC-KHAC',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'HUNG',
        when: { op: 'liuyao_state_flag', flag: 'phiKhacPhuc' },
        claimVi: 'Phi khắc Phục',
        classicalSource: 'Test',
      },
      {
        id: 'LY-PHUC-KP',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'HUNG',
        when: { op: 'liuyao_state_flag', flag: 'phiLamKhongPha' },
        claimVi: 'Phi lâm Không/Phá',
        classicalSource: 'Test',
      },
      {
        id: 'LY-THE-AMDONG',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'CAT',
        when: { op: 'liuyao_state_flag', flag: 'theAmDong' },
        claimVi: 'Thế Ám Động',
        classicalSource: 'Test',
      },
    ];

    const rep = evaluateRulesDAG(chartAmDong, rules);
    const byId = new Map(rep.nodes.map((n) => [n.nodeId, n]));

    expect(byId.get('OP-BRANCH-THAN')?.matchedFacts).toEqual([
      `ziwei:nam-phai:palace_branch_in:Thân:${thanP.branchIndex}`,
    ]);
    expect(byId.get('OP-BRANCH-NOBOC-TT')?.matchedFacts).toEqual([
      `ziwei:toan-thu:palace_branch_in:Giao Hữu:${noBocTt.branchIndex}`,
    ]);
    expect(byId.has('OP-BRANCH-MISS')).toBe(false);

    expect(byId.get('OP-REL-OPP')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_in_relative_palace:Mệnh:opposite:${getFirstStar(relTargets.opposite)}`,
    ]);
    expect(byId.get('OP-REL-PREV')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_in_relative_palace:Mệnh:prev:${getFirstStar(relTargets.prev)}`,
    ]);
    expect(byId.get('OP-REL-NEXT')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_in_relative_palace:Mệnh:next:${getFirstStar(relTargets.next)}`,
    ]);
    expect(byId.get('OP-REL-NHIHOP')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_in_relative_palace:Mệnh:nhi_hop:${getFirstStar(relTargets.nhi_hop)}`,
    ]);

    expect(byId.get('OP-MAJOR-VCD')?.matchedFacts).toEqual([
      `ziwei:nam-phai:palace_major_count:${vcdPalace.palaceName}:0`,
    ]);
    expect(byId.get('OP-MAJOR-RANGE')?.matchedFacts).toEqual([
      `ziwei:nam-phai:palace_major_count:${populatedPalace.palaceName}:${populatedPalace.majorStars.length}`,
    ]);
    expect(byId.has('OP-MAJOR-MISS')).toBe(false);

    expect(byId.get('OP-STAR-COUNT-DEDUP')?.matchedFacts).toEqual([
      `ziwei:nam-phai:palace_star_count_in:${twoStarPalace.palaceName}:2`,
    ]);
    expect(byId.has('OP-STAR-COUNT-MISS')).toBe(false);

    expect(byId.get('OP-COLOC-PALACE')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_co_located:${twoStarPalace.palaceName}:${sortedTwoStars.join('+')}`,
    ]);
    expect(byId.get('OP-COLOC-ANY')?.matchedFacts).toEqual([
      `ziwei:nam-phai:star_co_located:palace_${twoStarPalace.branchIndex}:${sortedTwoStars.join('+')}`,
    ]);
    expect(byId.has('OP-COLOC-EMPTY')).toBe(false);

    expect(byId.get('LY-PHUC-HAS')?.matchedFacts).toEqual(['liuyao:flag:hasPhucThan']);
    expect(byId.get('LY-PHUC-SINH')?.matchedFacts).toEqual(['liuyao:flag:phiSinhPhuc']);
    expect(byId.get('LY-PHUC-KHAC')?.matchedFacts).toEqual(['liuyao:flag:phiKhacPhuc']);
    expect(byId.get('LY-PHUC-KP')?.matchedFacts).toEqual(['liuyao:flag:phiLamKhongPha']);
    expect(byId.get('LY-THE-AMDONG')?.matchedFacts).toEqual(['liuyao:flag:theAmDong']);

    // Negative checks for the 5 Liuyao flags
    const chartNegativeLy = {
      ...baseChart,
      liuyao: {
        ...lyBase,
        monthBranchIndex: 8, // Thân (Kim) -> Hỏa is Tù in Kim (not Vượng/Tướng)
        nhatThanBranch: (theLineOrig.branchIndex + 6) % 12,
        lines: modifiedLines.map((l) => ({ ...l, isTuanKhong: false, isNguyetPha: false })),
        phucThan: [],
      },
    };
    const negRep = evaluateRulesDAG(chartNegativeLy, rules.filter((r) => r.silo === 'liuyao'));
    expect(negRep.nodes).toEqual([]);

    // Moving Thế cannot be Ám Động even when Nhật Xung + Vượng/Tướng
    const chartMovingThe = {
      ...chartAmDong,
      liuyao: {
        ...chartAmDong.liuyao,
        lines: chartAmDong.liuyao.lines.map((l, idx) =>
          idx === theIdx ? { ...l, isMoving: true } : l,
        ),
      },
    };
    const movingRep = evaluateRulesDAG(chartMovingThe, [rules.find((r) => r.id === 'LY-THE-AMDONG')!]);
    expect(movingRep.nodes).toEqual([]);

    // Verify exact TS <-> Python SHA-256 lockstep on these extended rules + chartAmDong
    const tsSha = sha256Canonical(rep);
    const pyCheckScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'rep = evaluate_rules_dag(payload["chart"], payload["rules"])',
      'print(sha256_canonical(rep))',
    ].join('\n');
    const pySha = execFileSync('uv', ['run', 'python', '-c', pyCheckScript], {
      cwd: repoRoot,
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      input: JSON.stringify({ chart: chartAmDong, rules }),
      encoding: 'utf-8',
    }).trim();
    expect(tsSha).toBe(pySha);
  });
});

describe('sovana-solver — Shannon-Entropy Anti-Barnum Bayesian Rectification', () => {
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
      const bank = loadPublicRectificationQuestions();
      while (state.status === 'ACTIVE') {
        const next = selectNextQuestion(state, bank);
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

        state = answerQuestion(state, q.id, bestOptId, bank);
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
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      encoding: 'utf-8',
    });
    const pyVectorHashes = JSON.parse(pyStdout.trim()) as string[];

    expect(pyVectorHashes.length).toBe(100);
    expect(tsVectorHashes).toEqual(pyVectorHashes);
  });

  it('evaluates vo_chinh_dieu, tam_khong_in_tam_phuong, and thai_tue_tu_linh in TS <-> Python lockstep', () => {
    // 1985-06-15 12:00 Hà Nội (female): let's also pair with 1980-08-15 00:30 (VCD Mệnh)
    const tVcd = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 0,
      minute: 30,
      location: 'Đà Nẵng',
    });
    const chartVcd = compileChartIR({ temporal: tVcd, gender: 'male' });
    const menhVcd = chartVcd.ziweiNamPhai.palaces[chartVcd.ziweiNamPhai.menhBranch]!;
    expect(menhVcd.voChinhDieu).toBe(true);

    // Find a date where menhInThaiTueTamHop && hasFullTuLinhInMenhTamHop (any Yin year with Mệnh in Thái Tuế Tam Hợp)
    let chartTuLinh = chartVcd;
    for (let h = 0; h < 24; h += 2) {
      const tCand = normalizeBirthTemporal({
        year: 1985,
        month: 6,
        day: 15,
        hour: h,
        minute: 0,
        location: 'Hà Nội',
      });
      const cCand = compileChartIR({ temporal: tCand, gender: 'female' });
      if (cCand.ziweiNamPhai.thaiTueTamHopTuLinh.isThaiTueTuLinhWay) {
        chartTuLinh = cCand;
        break;
      }
    }
    expect(chartTuLinh.ziweiNamPhai.thaiTueTamHopTuLinh.isThaiTueTuLinhWay).toBe(true);

    const vcdPopulated = chartVcd.ziweiNamPhai.palaces.find((p) => !p.voChinhDieu)!;
    const tamKhongRules: RuleIR[] = [
      {
        id: 'M3-VCD-TRUE',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'vo_chinh_dieu', palace: 'Mệnh', value: true },
        claimVi: 'Mệnh Vô Chính Diệu',
        classicalSource: 'Test',
      },
      {
        id: 'M3-VCD-FALSE',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'vo_chinh_dieu', palace: vcdPopulated.palaceName, value: false },
        claimVi: 'Cung có chính tinh',
        classicalSource: 'Test',
      },
      {
        id: 'M3-TAM-KHONG',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'tam_khong_in_tam_phuong', palace: 'Mệnh', minCount: 1 },
        claimVi: 'Tam Không hội chiếu',
        classicalSource: 'Test',
      },
      {
        id: 'M3-TAM-KHONG-MISS',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'tam_khong_in_tam_phuong', palace: 'Mệnh', minCount: 5 },
        claimVi: 'Không thể đạt 5 Không',
        classicalSource: 'Test',
      },
    ];

    const tuLinhRules: RuleIR[] = [
      {
        id: 'M3-TULINH-HOP',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'thai_tue_tu_linh', scope: 'tam_hop' },
        claimVi: 'Thái Tuế Tứ Linh tam hợp',
        classicalSource: 'Test',
      },
      {
        id: 'M3-TULINH-PHUONG',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'thai_tue_tu_linh', scope: 'tam_phuong' },
        claimVi: 'Thái Tuế Tứ Linh tam phương',
        classicalSource: 'Test',
      },
    ];

    const repVcd = evaluateRulesDAG(chartVcd, tamKhongRules);
    expect(repVcd.nodes.map((n) => n.nodeId)).toEqual(['M3-TAM-KHONG', 'M3-VCD-FALSE', 'M3-VCD-TRUE']);

    const repTuLinh = evaluateRulesDAG(chartTuLinh, tuLinhRules);
    expect(repTuLinh.nodes.map((n) => n.nodeId)).toEqual(['M3-TULINH-HOP', 'M3-TULINH-PHUONG']);

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'out = [sha256_canonical(evaluate_rules_dag(item["chart"], item["rules"])) for item in payload]',
      'print(json.dumps(out))',
    ].join('\n');
    const pyShas = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify([
          { chart: chartVcd, rules: tamKhongRules },
          { chart: chartTuLinh, rules: tuLinhRules },
        ]),
        encoding: 'utf-8',
      }).trim(),
    ) as string[];
    expect(pyShas).toEqual([sha256Canonical(repVcd), sha256Canonical(repTuLinh)]);
  });

  it('has 0 Địa Chi / Dương chi / Âm chi leaks across all 12 PUBLIC_RECTIFICATION_QUESTIONS', () => {
    const leakRe = /\b(Tý|Sửu|Dần|Mão|Thìn|Tỵ|Ngọ|Mùi|Thân|Dậu|Tuất|Hợi|Dương chi|Âm chi)\b/u;
    const questions = loadPublicRectificationQuestions();
    expect(questions).toHaveLength(12);
    expect([...PUBLIC_RECTIFICATION_QUESTIONS]).toEqual(questions);
    for (const q of questions) {
      expect(q.promptVi).not.toMatch(leakRe);
      for (const opt of q.options) {
        expect(opt.labelVi).not.toMatch(leakRe);
      }
      expect(q.chartPredicates).toBeTruthy();
    }
  });

  it('evalChartPredicate ignores borrowedMajorStars on VCD palaces and distinguishes native stars', () => {
    const tVcd = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 0,
      minute: 30,
      location: 'Đà Nẵng',
    });
    const chart = compileChartIR({ temporal: tVcd, gender: 'male' });
    const vcdPalace = chart.ziweiNamPhai.palaces.find(
      (p) => p.voChinhDieu && p.borrowedMajorStars.length > 0,
    )!;
    const borrowedStarName = vcdPalace.borrowedMajorStars[0]!.name;
    expect(
      evalChartPredicate(
        { op: 'palace_has_any_star', palace: vcdPalace.palaceName, stars: [borrowedStarName] },
        chart,
      ),
    ).toBe(false);
    expect(
      evalChartPredicate(
        { op: 'menh_vo_chinh_dieu', expected: chart.ziweiNamPhai.palaces[chart.ziweiNamPhai.menhBranch]!.voChinhDieu },
        chart,
      ),
    ).toBe(true);
  });

  it('converges via 12-ChartIR Blind Bayesian Rectification across dates, certainty modes, and TS<->Python lockstep', () => {
    const build12Charts = (year: number, month: number, day: number, gender: 'male' | 'female') =>
      Array.from({ length: 12 }, (_, b) => {
        const hour = (b * 2) % 24;
        const temporal = normalizeBirthTemporal({
          year,
          month,
          day,
          hour,
          minute: 0,
          location: 'Hà Nội',
        });
        return compileChartIR({ temporal, gender });
      });

    const dates: Array<[number, number, number, 'male' | 'female']> = [
      [1990, 6, 15, 'male'],
      [1980, 8, 15, 'male'],
      [1985, 3, 25, 'female'],
      [1968, 1, 29, 'female'],
    ];

    const windowBranches: Record<BirthTimeWindow, readonly number[]> = {
      SANG: [3, 4, 5],
      TRUA: [6],
      CHIEU: [7, 8, 9],
      TOI: [9, 10, 11],
      DEM: [11, 0, 1, 2],
    };

    const runToLock = (
      charts: ReturnType<typeof build12Charts>,
      session: ReturnType<typeof createRectificationSessionFromCharts>,
      trueBranch: number,
    ) => {
      let state = session.state;
      let steps = 0;
      while (state.status === 'ACTIVE') {
        const next = selectNextQuestion(state, session.compiledBank);
        expect(next).not.toBeNull();
        const q = next!.question;
        const mat = q.likelihoodMatrixMicro as Record<string, readonly number[]>;
        let bestOpt = q.options[0]!.id;
        let bestVal = -1;
        for (const opt of q.options) {
          const val = mat[opt.id]![trueBranch]!;
          if (val > bestVal) {
            bestVal = val;
            bestOpt = opt.id;
          }
        }
        state = answerQuestion(state, q.id, bestOpt, session.compiledBank);
        steps++;
      }
      return { state, steps };
    };

    for (const [y, m, d, g] of dates) {
      const charts = build12Charts(y, m, d, g);

      for (let b = 0; b < 12; b++) {
        // EXACT_TIME
        const exactSess = createRectificationSessionFromCharts(charts, {
          mode: 'EXACT_TIME',
          centerBranch: b,
          userAge: 28,
        });
        const exactRes = runToLock(charts, exactSess, b);
        expect(exactRes.state.status).toBe('LOCKED');
        expect(exactRes.state.lockedShichenBranch).toBe(b);
        expect(exactRes.steps).toBeLessThanOrEqual(5);

        // UNKNOWN
        const unkSess = createRectificationSessionFromCharts(charts, {
          mode: 'UNKNOWN',
          userAge: 28,
        });
        expect(unkSess.state.entropyMillibits).toBe(3585);
        const unkRes = runToLock(charts, unkSess, b);
        expect(unkRes.state.status).toBe('LOCKED');
        expect(unkRes.state.lockedShichenBranch).toBe(b);
        expect(unkRes.steps).toBeLessThanOrEqual(6);
      }

      // All 5 TIME_WINDOWs
      for (const win of ['SANG', 'TRUA', 'CHIEU', 'TOI', 'DEM'] as const) {
        for (const b of windowBranches[win]) {
          const winSess = createRectificationSessionFromCharts(charts, {
            mode: 'TIME_WINDOW',
            birthTimeWindow: win,
            userAge: 32,
          });
          const winRes = runToLock(charts, winSess, b);
          expect(winRes.state.status).toBe('LOCKED');
          expect(winRes.state.lockedShichenBranch).toBe(b);
          expect(winRes.steps).toBeLessThanOrEqual(5);
        }
      }
    }

    // TS <-> Python sha256Canonical(session) lockstep check across all 3 modes
    expect(computeCertaintyPriorWeights('UNKNOWN')).toEqual(new Array(12).fill(1));
    const sampleCharts = build12Charts(1980, 8, 15, 'male');
    const sessExact = createRectificationSessionFromCharts(sampleCharts, {
      mode: 'EXACT_TIME',
      ambiguousBranches: [0, 1],
      centerBranch: 0,
      userAge: 30,
    });
    const sessWin = createRectificationSessionFromCharts(sampleCharts, {
      mode: 'TIME_WINDOW',
      birthTimeWindow: 'SANG',
      userAge: 30,
    });
    const sessUnk = createRectificationSessionFromCharts(sampleCharts, {
      mode: 'UNKNOWN',
      userAge: 30,
    });
    const pickUnk = selectNextQuestion(sessUnk.state, sessUnk.compiledBank);
    expect(pickUnk).not.toBeNull();
    const afterUnk = answerQuestion(
      sessUnk.state,
      pickUnk!.questionId,
      pickUnk!.question.options[0]!.id,
      sessUnk.compiledBank,
    );

    const tsSessionShas = [
      sha256Canonical(sessExact),
      sha256Canonical(sessWin),
      sha256Canonical(sessUnk),
      sha256Canonical(pickUnk),
      sha256Canonical(afterUnk),
    ];

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import answer_question, create_rectification_session_from_charts, select_next_question',
      'charts = json.load(sys.stdin)',
      's_ex = create_rectification_session_from_charts(charts, mode="EXACT_TIME", ambiguous_branches=[0, 1], center_branch=0, user_age=30)',
      's_wn = create_rectification_session_from_charts(charts, mode="TIME_WINDOW", birth_time_window="SANG", user_age=30)',
      's_uk = create_rectification_session_from_charts(charts, mode="UNKNOWN", user_age=30)',
      'pk = select_next_question(s_uk.state, s_uk.compiled_bank)',
      'af = answer_question(s_uk.state, pk.question_id, pk.question.options[0].id, s_uk.compiled_bank)',
      'print(json.dumps([sha256_canonical(s_ex), sha256_canonical(s_wn), sha256_canonical(s_uk), sha256_canonical(pk), sha256_canonical(af)]))',
    ].join('\n');
    const pyShas = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify(sampleCharts),
        encoding: 'utf-8',
      }).trim(),
    ) as string[];
    expect(tsSessionShas).toEqual(pyShas);
  });

  it('evaluates bac-phai-phi-tinh silo and all 3 Phi Tinh AST ops in TS <-> Python lockstep', () => {
    const temporal = normalizeBirthTemporal({
      year: 1992,
      month: 6,
      day: 15,
      hour: 10,
      minute: 0,
      location: 'Hà Nội',
    });
    const chartLazy = compileChartIR({ temporal, gender: 'female', targetYear: 2026 });
    const chartExplicit = compileChartIR({
      temporal,
      gender: 'female',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });

    const bpRules: RuleIR[] = [
      {
        id: 'PT-FLIES-MENH-ANY',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: {
          op: 'palace_flies_sihua_to',
          fromPalace: 'Mệnh',
          toPalace: 'Tài Bạch',
          transform: 'Hóa Lộc',
          mode: 'ANY',
        },
        claimVi: 'Mệnh phi Lộc tới Tài',
        classicalSource: 'Tử Vi Đẩu Số Toàn Thư',
      },
      {
        id: 'PT-TUHOA-ANY',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'palace_has_tu_hoa', palace: 'Mệnh', direction: 'ANY' },
        claimVi: 'Mệnh có Tự Hóa',
        classicalSource: 'Tử Vi Đẩu Số Toàn Thư',
      },
      {
        id: 'PT-LAINHAN-NOI',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'lai_nhan_cung_in', palaceGroup: 'LUC_NOI_CUNG' },
        claimVi: 'Lai Nhân nhập Lục Nội',
        classicalSource: 'Tử Vi Đẩu Số Toàn Thư',
      },
      {
        id: 'PT-LAINHAN-NGOAI',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'lai_nhan_cung_in', palaceGroup: 'LUC_NGOAI_CUNG' },
        claimVi: 'Lai Nhân nhập Lục Ngoại',
        classicalSource: 'Tử Vi Đẩu Số Toàn Thư',
      },
      {
        id: 'PT-FLIES-ALL-OPS',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'tai',
        polarity: 'CAT',
        when: {
          op: 'or',
          args: [
            { op: 'palace_flies_sihua_to', fromPalace: 'Tài Bạch', toPalace: 'Mệnh', transform: 'Hóa Lộc', mode: 'NHAP_CUNG' },
            { op: 'palace_flies_sihua_to', fromPalace: 'Tài Bạch', toPalace: 'Mệnh', transform: 'Hóa Kỵ', mode: 'XUNG_CHIEU' },
            { op: 'palace_has_tu_hoa', palace: 'Giao Hữu', direction: 'HUONG_TAM' },
            { op: 'palace_has_tu_hoa', palace: 'Phu Thê', direction: 'LY_TAM' },
            { op: 'palace_has_tu_hoa', palace: 'Quan Lộc', direction: 'SONG_TU_HOA' },
            { op: 'lai_nhan_cung_in', palaces: ['Mệnh', 'Tài Bạch', 'Quan Lộc', 'Phúc Đức', 'Điền Trạch', 'Tật Ách', 'Phụ Mẫu', 'Huynh Đệ', 'Phu Thê', 'Tử Tức', 'Thiên Di', 'Giao Hữu'] },
          ],
        },
        claimVi: 'Kiểm định tổng hợp Phi Tinh AST',
        classicalSource: 'Tử Vi Đẩu Số Toàn Thư',
      },
    ];

    const repLazy = evaluateRulesDAG(chartLazy, bpRules);
    const repExplicit = evaluateRulesDAG(chartExplicit, bpRules);
    expect(sha256Canonical(repLazy)).toBe(sha256Canonical(repExplicit));
    expect(repExplicit.nodes.some((n) => n.nodeId === 'PT-FLIES-ALL-OPS')).toBe(true);
    expect(
      repExplicit.nodes.some((n) => n.nodeId === 'PT-LAINHAN-NOI' || n.nodeId === 'PT-LAINHAN-NGOAI'),
    ).toBe(true);

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'r_lazy = evaluate_rules_dag(payload["lazy"], payload["rules"])',
      'r_exp = evaluate_rules_dag(payload["explicit"], payload["rules"])',
      'print(json.dumps([sha256_canonical(r_lazy), sha256_canonical(r_exp)]))',
    ].join('\n');
    const pyShas = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify({ lazy: chartLazy, explicit: chartExplicit, rules: bpRules }),
        encoding: 'utf-8',
      }).trim(),
    ) as string[];
    expect(pyShas).toEqual([sha256Canonical(repLazy), sha256Canonical(repExplicit)]);
  });

  it('maintains TS <-> Python parity on empty-string optional ConditionAST fields and case/diacritic palace aliases', () => {
    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 4,
      day: 12,
      hour: 0,
      minute: 0,
      location: 'Hà Nội',
    });
    const chart = compileChartIR({ temporal, gender: 'male', includeBacPhaiPhiTinh: true });

    const edgeRules: RuleIR[] = [];
    const palaces = chart.ziweiBacPhaiPhiTinh!.palaces.map((p) => p.palaceName);
    for (const fromP of palaces) {
      for (const toP of palaces) {
        edgeRules.push({
          id: `EDGE-FLY-${fromP}-${toP}`,
          silo: 'bac-phai-phi-tinh',
          stratum: 1,
          domain: 'menh',
          polarity: 'CAT',
          when: {
            op: 'palace_flies_sihua_to',
            fromPalace: fromP,
            toPalace: toP,
            transform: 'Hóa Lộc',
            mode: '' as unknown as 'NHAP_CUNG',
          },
          claimVi: 'Empty mode defaults to NHAP_CUNG',
          classicalSource: 'Test',
        });
      }
    }
    edgeRules.push(
      {
        id: 'EDGE-TH-EMPTY',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'tai',
        polarity: 'TRUNG',
        when: {
          op: 'palace_has_tu_hoa',
          palace: 'Tài Bạch',
          direction: '' as unknown as 'ANY',
          transform: '',
        },
        claimVi: 'Empty direction/transform defaults to ANY/*',
        classicalSource: 'Test',
      },
      {
        id: 'EDGE-ALIAS-GIAOHUU-LOWER',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'noboc',
        polarity: 'TRUNG',
        when: { op: 'palace_has_tu_hoa', palace: 'giao hữu', direction: 'ANY' },
        claimVi: 'Lowercase alias',
        classicalSource: 'Test',
      },
      {
        id: 'EDGE-ALIAS-GIAOHUU-UPPER',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'noboc',
        polarity: 'TRUNG',
        when: { op: 'palace_has_tu_hoa', palace: 'GIAO HỮU', direction: 'ANY' },
        claimVi: 'Uppercase alias',
        classicalSource: 'Test',
      },
      {
        id: 'EDGE-ALIAS-GIAOHUU-ASCII',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'noboc',
        polarity: 'TRUNG',
        when: { op: 'palace_has_tu_hoa', palace: 'Giao Huu', direction: 'ANY' },
        claimVi: 'ASCII alias',
        classicalSource: 'Test',
      },
      {
        id: 'EDGE-ALIAS-MENH-LOWER',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'palace_major_count', palace: 'mệnh', min: 0 },
        claimVi: 'Lowercase menh',
        classicalSource: 'Test',
      },
      {
        id: 'EDGE-ALIAS-THAN-LOWER',
        silo: 'bac-phai-phi-tinh',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'palace_major_count', palace: 'thân', min: 0 },
        claimVi: 'Lowercase than',
        classicalSource: 'Test',
      },
    );

    const tsRep = evaluateRulesDAG(chart, edgeRules);
    const byId = new Map(tsRep.nodes.map((n) => [n.nodeId, n]));
    for (const n of tsRep.nodes) {
      if (n.nodeId.startsWith('EDGE-FLY-')) {
        expect(n.matchedFacts[0]).toMatch(/:NHAP_CUNG$/);
      }
    }
    expect(byId.get('EDGE-TH-EMPTY')?.matchedFacts).toEqual([
      'ziwei:bac-phai-phi-tinh:palace_has_tu_hoa:Tài Bạch:ANY:*',
    ]);
    expect(byId.has('EDGE-ALIAS-GIAOHUU-LOWER')).toBe(true);
    expect(byId.has('EDGE-ALIAS-GIAOHUU-UPPER')).toBe(true);
    expect(byId.has('EDGE-ALIAS-GIAOHUU-ASCII')).toBe(true);
    expect(byId.has('EDGE-ALIAS-MENH-LOWER')).toBe(true);
    expect(byId.has('EDGE-ALIAS-THAN-LOWER')).toBe(true);

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'print(sha256_canonical(evaluate_rules_dag(payload["chart"], payload["rules"])))',
    ].join('\n');
    const pySha = execFileSync('uv', ['run', 'python', '-c', pyScript], {
      cwd: repoRoot,
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      input: JSON.stringify({ chart, rules: edgeRules }),
      encoding: 'utf-8',
    }).trim();
    expect(sha256Canonical(tsRep)).toBe(pySha);
  });

  it('handles nullable star_brightness_in palace and null contextFilter in TS <-> Python lockstep', () => {
    const temporal = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      location: 'Hà Nội',
    });
    const chart = compileChartIR({ temporal, gender: 'male' });
    const tuViBrightness = chart.ziweiNamPhai.palaces
      .flatMap((p) => p.majorStars)
      .find((s) => s.name === 'Tử Vi')!.brightness!;

    const nullPalaceRules: RuleIR[] = [
      {
        id: 'NULL-PALACE-BRIGHTNESS',
        silo: 'nam-phai',
        stratum: 1,
        domain: 'su_nghiep',
        polarity: 'CAT',
        when: {
          op: 'star_brightness_in',
          palace: null as unknown as string,
          star: 'Tử Vi',
          levels: ['Miếu', 'Vượng', 'Đắc', 'Bình', 'Hãm'],
        },
        claimVi: 'Null palace brightness test',
        classicalSource: 'Test',
      },
    ];

    const tsNullPalRep = evaluateRulesDAG(chart, nullPalaceRules);
    expect(tsNullPalRep.nodes).toHaveLength(1);
    expect(tsNullPalRep.nodes[0]!.matchedFacts).toEqual([
      `ziwei:nam-phai:star_brightness_in:*:Tử Vi:${tuViBrightness}`,
    ]);

    const tsNullCtxRep = evaluateRulesDAG(
      chart,
      undefined,
      null as unknown as IsomorphicContextFilter,
    );
    expect(tsNullCtxRep.contextFilter).toBeNull();
    expect(sha256Canonical(tsNullCtxRep)).toBe(sha256Canonical(evaluateRulesDAG(chart)));

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'r_pal = evaluate_rules_dag(payload["chart"], payload["rules"])',
      'r_ctx = evaluate_rules_dag(payload["chart"], None, None)',
      'print(json.dumps({',
      '    "palSha": sha256_canonical(r_pal),',
      '    "palFacts": r_pal.nodes[0].matched_facts,',
      '    "ctxSha": sha256_canonical(r_ctx),',
      '    "ctxVal": r_ctx.context_filter,',
      '}))',
    ].join('\n');
    const pyOut = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify({ chart, rules: nullPalaceRules }),
        encoding: 'utf-8',
      }).trim(),
    ) as { palSha: string; palFacts: string[]; ctxSha: string; ctxVal: unknown };

    expect(pyOut.palFacts).toEqual(tsNullPalRep.nodes[0]!.matchedFacts);
    expect(sha256Canonical(tsNullPalRep)).toBe(pyOut.palSha);
    expect(pyOut.ctxVal).toBeNull();
    expect(sha256Canonical(tsNullCtxRep)).toBe(pyOut.ctxSha);
  });

  it('evaluates all 7 V2-M2 Bazi & Liuyao AST operators and matches Python across 120 lockstep vectors', () => {
    const temporal = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      location: 'Hà Nội',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
      liuyaoLines: [9, 7, 8, 6, 7, 8],
    });
    const dungEl = chart.bazi.dungThanSynthesis.dungThanElementVi;
    const sp = chart.bazi.strengthBreakdown.specialPattern;
    const firstInter = chart.bazi.interactions.branchInteractions[0] ?? chart.bazi.interactions.stemInteractions[0];
    const firstTag = chart.liuyao!.hexagramDiagnostics.summaryTags[0]!;
    const v2Rules: RuleIR[] = [
      ...(firstInter
        ? [
            {
              id: 'V2-BZ-INTER',
              silo: 'bazi' as const,
              stratum: 1,
              domain: 'menh',
              polarity: 'CAT' as const,
              when: { op: 'bazi_has_interaction' as const, kind: firstInter.kind },
              claimVi: 'Khớp tương tác Bát Tự',
              classicalSource: 'Test',
            },
          ]
        : []),
      {
        id: 'V2-BZ-DUNG',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_dung_than_is', elementVi: dungEl, role: 'dungThan' },
        claimVi: 'Khớp Dụng Thần tổng hợp',
        classicalSource: 'Test',
      },
      {
        id: 'V2-BZ-SP',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'bazi_special_pattern_is', pattern: sp },
        claimVi: 'Khớp Đặc Cách Bát Tự',
        classicalSource: 'Test',
      },
      {
        id: 'V2-BZ-LN-XUNG',
        silo: 'bazi',
        stratum: 1,
        domain: 'tai',
        polarity: 'HUNG',
        when: { op: 'bazi_luu_nien_interaction', kind: 'LUC_XUNG' },
        claimVi: 'Lưu Niên Lục Xung',
        classicalSource: 'Test',
      },
      {
        id: 'V2-LY-DIAG-MOV',
        silo: 'liuyao',
        stratum: 1,
        domain: 'quan',
        polarity: 'TRUNG',
        when: { op: 'liuyao_line_diagnostic', target: 'MOVING', diagnostic: 'HOA_HOI_DAU_KHAC' },
        claimVi: 'Hào động Hồi Đầu Khắc',
        classicalSource: 'Test',
      },
      {
        id: 'V2-LY-DT-STAT',
        silo: 'liuyao',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'liuyao_dung_than_status', source: chart.liuyao!.dungThanAnalysis.dungThanSource },
        claimVi: 'Trạng thái Dụng Thần Lục Hào',
        classicalSource: 'Test',
      },
      {
        id: 'V2-LY-HEX-FLAG',
        silo: 'liuyao',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'liuyao_hexagram_flag', flag: firstTag },
        claimVi: 'Cờ tổng hợp Quái',
        classicalSource: 'Test',
      },
    ];

    const singleRep = evaluateRulesDAG(chart, v2Rules);
    expect(singleRep.nodes.some((n) => n.nodeId === 'V2-BZ-DUNG')).toBe(true);
    expect(singleRep.nodes.some((n) => n.nodeId === 'V2-BZ-SP')).toBe(true);
    expect(singleRep.nodes.some((n) => n.nodeId === 'V2-LY-DT-STAT')).toBe(true);
    expect(singleRep.nodes.some((n) => n.nodeId === 'V2-LY-HEX-FLAG')).toBe(true);

    // 120-vector V2-M2 public_rules_50 (72 rules) TS <-> Python SHA-256 lockstep
    const years = [1968, 1974, 1980, 1985, 1990, 1996, 2004, 2006];
    const focusRels = ['Thế', 'Ứng', 'Thê Tài', 'Quan Quỷ', 'Phụ Mẫu', 'Tử Tôn', 'Huynh Đệ'] as const;
    const vectors = Array.from({ length: 120 }, (_, i) => ({
      year: years[i % years.length]!,
      month: 1 + ((i * 5) % 12),
      day: 1 + ((i * 7) % 28),
      hour: (i * 2) % 24,
      minute: 15,
      location: i % 3 === 0 ? 'Hà Nội' : i % 3 === 1 ? 'Sài Gòn' : 'Đà Nẵng',
      gender: (i % 2 === 0 ? 'male' : 'female') as 'male' | 'female',
      targetYear: 2026 + (i % 3),
      focusRelative: focusRels[i % focusRels.length]!,
      lines: [6 + (i % 4), 7 + (i % 3), 8, 9 - (i % 4), 7, 8] as [6 | 7 | 8 | 9, 6 | 7 | 8 | 9, 6 | 7 | 8 | 9, 6 | 7 | 8 | 9, 6 | 7 | 8 | 9, 6 | 7 | 8 | 9],
    }));

    const tsShas = vectors.map((v) => {
      const t = normalizeBirthTemporal({
        year: v.year,
        month: v.month,
        day: v.day,
        hour: v.hour,
        minute: v.minute,
        location: v.location,
      });
      const c = compileChartIR({
        temporal: t,
        gender: v.gender,
        targetYear: v.targetYear,
        liuyaoLines: v.lines,
        liuyaoFocusRelative: v.focusRelative,
      });
      return sha256Canonical(evaluateRulesDAG(c));
    });

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import normalize_birth_temporal, sha256_canonical',
      'from sovana.kernel import compile_chart_ir',
      'from sovana.solver import evaluate_rules_dag',
      'vecs = json.load(sys.stdin)',
      'out = []',
      'for v in vecs:',
      '    t = normalize_birth_temporal(v["year"], v["month"], v["day"], v["hour"], v["minute"], v["location"])',
      '    c = compile_chart_ir(t, v["gender"], target_year=v["targetYear"], liuyao_lines=v["lines"], liuyao_focus_relative=v["focusRelative"])',
      '    out.append(sha256_canonical(evaluate_rules_dag(c)))',
      'print(json.dumps(out))',
    ].join('\n');

    const pyShas = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify(vectors),
        encoding: 'utf-8',
      }).trim(),
    ) as string[];
    expect(pyShas).toEqual(tsShas);
  });

  it('maintains TS <-> Python parity on AST edge coercions, subtype matching, and prototype-safe relation rejections', () => {
    const temporal = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      location: 'Hà Nội',
    });
    const chart = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
      liuyaoLines: [7, 8, 7, 8, 7, 8],
      liuyaoFocusRelative: 'Thê Tài',
    });

    // 1. Prototype-safe relation validation on star_in_relative_palace
    for (const badRel of ['__proto__', 'constructor', 'toString', 'valueOf', 'hasOwnProperty', 'BOGUS']) {
      expect(() =>
        evaluateRulesDAG(chart, [
          {
            id: 'BAD-REL',
            silo: 'nam-phai',
            stratum: 1,
            domain: 'menh',
            polarity: 'CAT',
            when: { op: 'star_in_relative_palace', palace: 'Mệnh', relation: badRel as never, star: 'Tử Vi' },
            claimVi: 'Bad relation',
            classicalSource: 'Test',
          },
        ]),
      ).toThrow(/Unsupported star_in_relative_palace relation/);
    }

    // 2. Comprehensive edge-case rules across V2-M2 AST ops & prototype keys on TAG_BY_DIAG
    const edgeRules: RuleIR[] = [
      {
        id: 'E-BI-SUB-MATCH',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'bazi_has_interaction', kind: 'TAM_HINH', subtype: 'TU_HINH' },
        claimVi: 'Tự hình bản mệnh',
        classicalSource: 'Test',
      },
      {
        id: 'E-BI-SUB-BOGUS',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'bazi_has_interaction', kind: 'TAM_HINH', subtype: 'BOGUS_SUBTYPE' },
        claimVi: 'Không khớp subtype giả',
        classicalSource: 'Test',
      },
      {
        id: 'E-BI-EMPTY-OPTS',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_has_interaction', kind: 'LUC_HOP', hoaStatus: '' as never, resultElementVi: '', subtype: '' },
        claimVi: 'Chuỗi rỗng là wildcard',
        classicalSource: 'Test',
      },
      {
        id: 'E-BI-ZERO-OPTS',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_has_interaction', kind: 'LUC_HOP', hoaStatus: 0 as never },
        claimVi: 'Số 0 không phải wildcard',
        classicalSource: 'Test',
      },
      {
        id: 'E-BI-FALSE-OPTS',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_has_interaction', kind: 'LUC_HOP', resultElementVi: false as never },
        claimVi: 'Boolean false không phải wildcard',
        classicalSource: 'Test',
      },
      {
        id: 'E-LN-SUB-MATCH',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'bazi_luu_nien_interaction', kind: 'TAM_HINH', subtype: 'TU_HINH' },
        claimVi: 'Lưu niên Tự Hình',
        classicalSource: 'Test',
      },
      {
        id: 'E-LN-SUB-BOGUS',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'HUNG',
        when: { op: 'bazi_luu_nien_interaction', kind: 'TAM_HINH', subtype: 'BOGUS_SUBTYPE' },
        claimVi: 'Lưu niên subtype giả không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'E-LN-ZERO-OPT',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_luu_nien_interaction', kind: 'LUC_HOP', hoaStatus: 0 as never },
        claimVi: 'Lưu niên hoaStatus=0 không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'E-LN-EMPTY-OPT',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_luu_nien_interaction', kind: 'LUC_HOP', hoaStatus: '' as never, resultElementVi: '', subtype: '' },
        claimVi: 'Lưu niên chuỗi rỗng là wildcard',
        classicalSource: 'Test',
      },
      {
        id: 'E-DT-TRUE-ROLE',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_dung_than_is', elementVi: chart.bazi.dungThanSynthesis.dungThanElementVi, role: true as never },
        claimVi: 'role=true bị từ chối',
        classicalSource: 'Test',
      },
      {
        id: 'E-DT-EMPTY-ROLE',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_dung_than_is', elementVi: chart.bazi.dungThanSynthesis.dungThanElementVi, role: '' as never },
        claimVi: 'role rỗng mặc định dungThan',
        classicalSource: 'Test',
      },
      {
        id: 'E-DT-NULL-ROLE',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'CAT',
        when: { op: 'bazi_dung_than_is', elementVi: chart.bazi.dungThanSynthesis.dungThanElementVi, role: null as never },
        claimVi: 'role null mặc định dungThan',
        classicalSource: 'Test',
      },
      {
        id: 'E-SP-EMPTY-PAT',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'bazi_special_pattern_is', pattern: '' as never, value: 'NONE' },
        claimVi: 'pattern rỗng chặn fallback',
        classicalSource: 'Test',
      },
      {
        id: 'E-SP-ZERO-PAT',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'bazi_special_pattern_is', pattern: 0 as never, value: 'NONE' },
        claimVi: 'pattern 0 chặn fallback',
        classicalSource: 'Test',
      },
      {
        id: 'E-SP-VALUE-ONLY',
        silo: 'bazi',
        stratum: 1,
        domain: 'menh',
        polarity: 'TRUNG',
        when: { op: 'bazi_special_pattern_is', value: 'NONE' },
        claimVi: 'value fallback khi pattern vắng mặt',
        classicalSource: 'Test',
      },
      {
        id: 'E-LY-LUONG-ONE',
        silo: 'liuyao',
        stratum: 1,
        domain: 'tai',
        polarity: 'CAT',
        when: { op: 'liuyao_dung_than_status', isLuongHien: 1 as never },
        claimVi: 'isLuongHien=1 không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'E-LY-LUONG-STR-FALSE',
        silo: 'liuyao',
        stratum: 1,
        domain: 'tai',
        polarity: 'CAT',
        when: { op: 'liuyao_dung_than_status', isLuongHien: 'false' as never },
        claimVi: 'isLuongHien="false" không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'E-LY-LUONG-ZERO',
        silo: 'liuyao',
        stratum: 1,
        domain: 'tai',
        polarity: 'CAT',
        when: { op: 'liuyao_dung_than_status', isLuongHien: 0 as never },
        claimVi: 'isLuongHien=0 không khớp',
        classicalSource: 'Test',
      },
      {
        id: 'E-LY-EMPTY-OPTS',
        silo: 'liuyao',
        stratum: 1,
        domain: 'tai',
        polarity: 'CAT',
        when: { op: 'liuyao_dung_than_status', source: '' as never, phucStatus: '' as never },
        claimVi: 'Chuỗi rỗng Dụng Thần Lục Hào là wildcard',
        classicalSource: 'Test',
      },
      {
        id: 'E-LY-DIAG-PROTO',
        silo: 'liuyao',
        stratum: 1,
        domain: 'tai',
        polarity: 'TRUNG',
        when: { op: 'liuyao_line_diagnostic', target: 'ANY', diagnostic: 'toString' as never },
        claimVi: 'Khóa prototype an toàn',
        classicalSource: 'Test',
      },
    ];

    const tsRep = evaluateRulesDAG(chart, edgeRules);
    const byId = new Map(tsRep.nodes.map((n) => [n.nodeId, n]));
    expect(Array.from(byId.keys())).toEqual([
      'E-BI-EMPTY-OPTS',
      'E-BI-SUB-MATCH',
      'E-DT-EMPTY-ROLE',
      'E-DT-NULL-ROLE',
      'E-LN-EMPTY-OPT',
      'E-LN-SUB-MATCH',
      'E-LY-EMPTY-OPTS',
      'E-SP-VALUE-ONLY',
    ]);
    expect(byId.get('E-BI-SUB-MATCH')?.matchedFacts).toEqual(['bazi:interaction:TAM_HINH:TU_HINH']);
    expect(byId.get('E-LN-SUB-MATCH')?.matchedFacts).toEqual(['bazi:luu_nien:TAM_HINH:TU_HINH']);
    expect(byId.get('E-LY-EMPTY-OPTS')?.matchedFacts).toEqual(['liuyao:dung_than:NHAT_NGUYET:Thê Tài']);

    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import evaluate_rules_dag',
      'payload = json.load(sys.stdin)',
      'print(sha256_canonical(evaluate_rules_dag(payload["chart"], payload["rules"])))',
    ].join('\n');
    const pySha = execFileSync('uv', ['run', 'python', '-c', pyScript], {
      cwd: repoRoot,
      env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
      input: JSON.stringify({ chart, rules: edgeRules }),
      encoding: 'utf-8',
    }).trim();
    expect(sha256Canonical(tsRep)).toBe(pySha);
  });

  it('computes unified deterministic 12-palace scores covering tiers, VCD, Tuần/Triệt, Lưu Niên Tứ Hóa, clamping, and TS<->Python lockstep', () => {
    expect(CAT_AUX_STARS.size).toBe(30);
    expect(SAT_AUX_STARS.size).toBe(23);
    expect(STRONG_SAT_STARS.size).toBe(8);

    // Exact tier boundary checks
    expect(scoreTierFromNumber(98)).toBe('Đại Cát');
    expect(scoreTierFromNumber(82)).toBe('Đại Cát');
    expect(scoreTierFromNumber(81)).toBe('Thuận Lợi');
    expect(scoreTierFromNumber(70)).toBe('Thuận Lợi');
    expect(scoreTierFromNumber(69)).toBe('Trung Hòa');
    expect(scoreTierFromNumber(56)).toBe('Trung Hòa');
    expect(scoreTierFromNumber(55)).toBe('Cần Lưu Tâm');
    expect(scoreTierFromNumber(45)).toBe('Cần Lưu Tâm');
    expect(scoreTierFromNumber(44)).toBe('Báo Động');
    expect(scoreTierFromNumber(25)).toBe('Báo Động');

    const temporal = normalizeBirthTemporal({
      year: 1980,
      month: 8,
      day: 15,
      hour: 0,
      minute: 30,
      location: 'Đà Nẵng',
    });
    const chartWithLn = compileChartIR({
      temporal,
      gender: 'male',
      targetYear: 2026,
      includeBacPhaiPhiTinh: true,
    });
    const scores = computeExpertPalaceScores(chartWithLn.ziweiNamPhai);
    expect(scores).toHaveLength(12);
    for (let i = 0; i < 12; i++) {
      const s = scores[i]!;
      expect(s.branchIndex).toBe(i);
      expect(Number.isInteger(s.score)).toBe(true);
      expect(s.score).toBeGreaterThanOrEqual(25);
      expect(s.score).toBeLessThanOrEqual(98);
      expect(s.tierVi).toBe(scoreTierFromNumber(s.score));
      expect(s.catStars.length).toBeLessThanOrEqual(4);
      expect(s.satStars.length).toBeLessThanOrEqual(4);
      expect(s.externalSupports.length).toBeLessThanOrEqual(2);
      expect(s.externalPressures.length).toBeLessThanOrEqual(2);
      expect(s.summaryVi.length).toBeGreaterThan(0);
    }

    // VCD palace borrows major stars from opposite palace
    const vcdPalace = chartWithLn.ziweiNamPhai.palaces.find((p) => p.voChinhDieu)!;
    expect(vcdPalace).toBeDefined();
    expect(getEffectiveMajorStars(vcdPalace)).toEqual(vcdPalace.borrowedMajorStars);
    const vcdScore = scores[vcdPalace.branchIndex]!;
    expect(vcdScore.isVoChinhDieu).toBe(true);
    expect(vcdScore.summaryVi.startsWith('Vô Chính Diệu (mượn ')).toBe(true);

    // Deterministic synthetic chart testing clamping [25, 98], Tuần/Triệt rescue vs delay, VCD Tam Không, and Lưu Niên Tứ Hóa delta
    const baseSheet = structuredClone(chartWithLn.ziweiNamPhai);
    for (const p of baseSheet.palaces) {
      p.majorStars = [{ name: 'Tử Vi', category: 'major', brightness: 'Bình', sihuaTransform: null }];
      p.minorStars = [];
      p.voChinhDieu = false;
      p.borrowedMajorStars = [];
      p.tamKhongTypes = [];
      p.tuanTrung = false;
      p.trietLo = false;
    }
    baseSheet.luuNien = null;

    // Palace 0: Extreme upper clamp -> 98 (Miếu + Hóa Lộc + capped +22 aux + strong neighbors)
    baseSheet.palaces[0]!.majorStars = [
      { name: 'Tử Vi', category: 'major', brightness: 'Miếu', sihuaTransform: 'Hóa Lộc' },
    ];
    baseSheet.palaces[0]!.minorStars = [
      { name: 'Lộc Tồn', category: 'auxiliary', brightness: 'Miếu', sihuaTransform: null },
      { name: 'Tả Phụ', category: 'auxiliary', brightness: 'Miếu', sihuaTransform: null },
      { name: 'Hữu Bật', category: 'auxiliary', brightness: 'Miếu', sihuaTransform: null },
      { name: 'Thiên Khôi', category: 'auxiliary', brightness: 'Miếu', sihuaTransform: null },
      { name: 'Thiên Việt', category: 'auxiliary', brightness: 'Miếu', sihuaTransform: null },
    ];
    // Palace 4 & 8 (tam hợp with 0) and 6 (opposite 0) also strong so 64 + 36 + opp*0.25 + tri*0.18 > 98
    for (const idx of [4, 6, 8]) {
      baseSheet.palaces[idx]!.majorStars = [
        { name: 'Thiên Phủ', category: 'major', brightness: 'Miếu', sihuaTransform: 'Hóa Lộc' },
      ];
      baseSheet.palaces[idx]!.minorStars = [
        { name: 'Lộc Tồn', category: 'auxiliary', brightness: null, sihuaTransform: null },
        { name: 'Tả Phụ', category: 'auxiliary', brightness: null, sihuaTransform: null },
        { name: 'Hữu Bật', category: 'auxiliary', brightness: null, sihuaTransform: null },
      ];
    }

    // Palace 1: Extreme lower clamp -> 25 (Hãm + Hóa Kỵ + heavy sát + weak opposite 7 & tam hợp 5, 9)
    for (const idx of [1, 5, 7, 9]) {
      baseSheet.palaces[idx]!.majorStars = [
        { name: 'Thái Dương', category: 'major', brightness: 'Hãm', sihuaTransform: 'Hóa Kỵ' },
      ];
      baseSheet.palaces[idx]!.minorStars = [
        { name: 'Kình Dương', category: 'sha', brightness: 'Hãm', sihuaTransform: null },
        { name: 'Đà La', category: 'sha', brightness: 'Hãm', sihuaTransform: null },
        { name: 'Hỏa Tinh', category: 'sha', brightness: 'Hãm', sihuaTransform: null },
        { name: 'Linh Tinh', category: 'sha', brightness: 'Hãm', sihuaTransform: null },
      ];
    }

    // Palace 2: Tuần/Triệt delay on Miếu major star (-5) vs neutral
    const neutralBeforeTt = computeExpertPalaceScores(baseSheet);
    expect(neutralBeforeTt[0]!.score).toBe(98);
    expect(neutralBeforeTt[0]!.tierVi).toBe('Đại Cát');
    expect(neutralBeforeTt[1]!.score).toBe(25);
    expect(neutralBeforeTt[1]!.tierVi).toBe('Báo Động');

    // Tuần/Triệt rescue (+4 on Hãm major star) vs delay (-5 on Miếu major star)
    const ttSheet = structuredClone(baseSheet);
    ttSheet.palaces[2]!.majorStars = [
      { name: 'Thiên Cơ', category: 'major', brightness: 'Miếu', sihuaTransform: null },
    ];
    ttSheet.palaces[3]!.majorStars = [
      { name: 'Cự Môn', category: 'major', brightness: 'Hãm', sihuaTransform: null },
    ];
    const withoutTt = computeExpertPalaceScores(ttSheet);
    ttSheet.palaces[2]!.trietLo = true;
    ttSheet.palaces[3]!.tuanTrung = true;
    ttSheet.palaces[3]!.trietLo = true;
    const withTt = computeExpertPalaceScores(ttSheet);
    expect(withTt[2]!.score).toBe(withoutTt[2]!.score - 5);
    expect(withTt[2]!.tuanTrietFlags).toEqual(['Triệt']);
    expect(withTt[2]!.summaryVi).toContain('có Triệt án ngữ');
    expect(withTt[3]!.score).toBe(withoutTt[3]!.score + 4);
    expect(withTt[3]!.tuanTrietFlags).toEqual(['Tuần', 'Triệt']);
    expect(withTt[3]!.summaryVi).toContain('gặp cả Tuần lẫn Triệt');

    // VCD Tam Không boost (+3) vs without Tam Không (-4) = +7 delta
    const vcdSheet = structuredClone(baseSheet);
    vcdSheet.palaces[10]!.voChinhDieu = true;
    vcdSheet.palaces[10]!.majorStars = [];
    vcdSheet.palaces[10]!.borrowedMajorStars = [
      { name: 'Thiên Đồng', category: 'major', brightness: 'Vượng', sihuaTransform: null },
    ];
    vcdSheet.palaces[10]!.tamKhongTypes = [];
    const vcdNoTk = computeExpertPalaceScores(vcdSheet);
    vcdSheet.palaces[10]!.tamKhongTypes = ['Tuần Không'];
    const vcdWithTk = computeExpertPalaceScores(vcdSheet);
    expect(vcdWithTk[10]!.score).toBe(vcdNoTk[10]!.score + 7);

    // Lưu Niên Tứ Hóa is separated into annualDelta / annualScore; natal score stays 100% invariant
    const lnSheet = structuredClone(baseSheet);
    const noLnScores = computeExpertPalaceScores(lnSheet);
    for (const ps of noLnScores) {
      expect(ps.annualYear).toBeNull();
      expect(ps.annualDelta).toBe(0);
      expect(ps.annualScore).toBe(ps.score);
    }
    lnSheet.luuNien = {
      ...chartWithLn.ziweiNamPhai.luuNien!,
      luuNienSihua: [
        { transform: 'Hóa Lộc', starName: 'Tử Vi', branchIndex: 2, palaceName: lnSheet.palaces[2]!.palaceName },
        { transform: 'Hóa Kỵ', starName: 'Tử Vi', branchIndex: 11, palaceName: lnSheet.palaces[11]!.palaceName },
      ],
    };
    const withLnScores = computeExpertPalaceScores(lnSheet);
    for (let i = 0; i < 12; i += 1) {
      expect(withLnScores[i]!.score).toBe(noLnScores[i]!.score);
      expect(withLnScores[i]!.tierVi).toBe(noLnScores[i]!.tierVi);
      expect(withLnScores[i]!.annualYear).toBe(lnSheet.luuNien.targetYear);
    }
    expect(withLnScores[2]!.annualDelta).toBe(4);
    expect(withLnScores[2]!.annualScore).toBe(noLnScores[2]!.score + 4);
    expect(withLnScores[11]!.annualDelta).toBe(-6);
    expect(withLnScores[11]!.annualScore).toBe(noLnScores[11]!.score - 6);

    // Cross-runtime TS <-> Python SHA-256 lockstep across real + synthetic sheets
    const sheetsToVerify = [
      chartWithLn.ziweiNamPhai,
      chartWithLn.ziweiToanThu,
      chartWithLn.ziweiBacPhaiPhiTinh!,
      ttSheet,
      vcdSheet,
      lnSheet,
    ];
    const tsShas = sheetsToVerify.map((sh) => sha256Canonical(computeExpertPalaceScores(sh)));
    const pyScript = [
      'import json, sys',
      'from sovana.geo_time import sha256_canonical',
      'from sovana.solver import compute_expert_palace_scores',
      'sheets = json.load(sys.stdin)',
      'print(json.dumps([sha256_canonical(compute_expert_palace_scores(s)) for s in sheets]))',
    ].join('\n');
    const pyShas = JSON.parse(
      execFileSync('uv', ['run', 'python', '-c', pyScript], {
        cwd: repoRoot,
        env: { ...process.env, PYTHONUTF8: '1', PYTHONIOENCODING: 'utf-8' },
        input: JSON.stringify(sheetsToVerify),
        encoding: 'utf-8',
      }).trim(),
    ) as string[];
    expect(pyShas).toEqual(tsShas);
  });
});
