import type { PillarPair } from 'sovana-geo-time';
import type { BaziChartIR, BaziStrengthClass, ChartIR, ZiweiSilo } from 'sovana-kernel';

export type RuleSilo = 'nam-phai' | 'toan-thu' | 'bac-phai-phi-tinh' | 'bazi' | 'liuyao' | 'cross';
export type RulePolarity = 'CAT' | 'HUNG' | 'TRUNG';
export type ConflictKind = 'CROSS_SILO' | 'INTRA_SILO_PARACONSISTENT';

export type LiuyaoTheUngRelation =
  | 'UNG_SINH_THE'
  | 'THE_SINH_UNG'
  | 'UNG_KHAC_THE'
  | 'THE_KHAC_UNG'
  | 'TY_HOA';

export type LiuyaoStateFlag =
  | 'theTuanKhong'
  | 'theNguyetPha'
  | 'ungTuanKhong'
  | 'ungNguyetPha'
  | 'theDong'
  | 'ungDong'
  | 'hoaTienThan'
  | 'hoaThoaiThan'
  | 'hoaHoiDauSinh'
  | 'hoaHoiDauKhac'
  | 'theVuongTuong'
  | 'theHuuTu'
  | 'hasPhucThan'
  | 'phiSinhPhuc'
  | 'phiKhacPhuc'
  | 'phiLamKhongPha'
  | 'theAmDong';

export type ZiweiRelativePalaceRelation = 'opposite' | 'prev' | 'next' | 'nhi_hop';

export type ConditionAST =
  | {
      readonly op: 'star_in_palace';
      readonly star: string;
      readonly palace: string;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'star_in_tam_phuong';
      readonly star: string;
      readonly palace: string;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'star_brightness_in';
      readonly star: string;
      readonly palace?: string | undefined;
      readonly levels: readonly string[];
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'sihua_in_palace';
      readonly transform: string;
      readonly palace: string;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_has_flag';
      readonly palace: string;
      readonly flag: 'tuanTrung' | 'trietLo';
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_branch_in';
      readonly palace: string;
      readonly branches: readonly number[];
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'star_in_relative_palace';
      readonly star: string;
      readonly palace: string;
      readonly relation: ZiweiRelativePalaceRelation;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_major_count';
      readonly palace: string;
      readonly min?: number | undefined;
      readonly max?: number | undefined;
      readonly exact?: number | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_star_count_in';
      readonly palace: string;
      readonly stars: readonly string[];
      readonly min: number;
      readonly max?: number | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'star_co_located';
      readonly stars: readonly string[];
      readonly palace?: string | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'vo_chinh_dieu';
      readonly palace: string;
      readonly value: boolean;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'tam_khong_in_tam_phuong';
      readonly palace: string;
      readonly minCount: number;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'thai_tue_tu_linh';
      readonly scope: 'tam_hop' | 'tam_phuong';
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_flies_sihua_to';
      readonly fromPalace: string;
      readonly toPalace: string;
      readonly transform: string;
      readonly mode?: 'NHAP_CUNG' | 'XUNG_CHIEU' | 'ANY' | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'palace_has_tu_hoa';
      readonly palace: string;
      readonly direction?: 'LY_TAM' | 'HUONG_TAM' | 'SONG_TU_HOA' | 'ANY' | undefined;
      readonly transform?: string | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'lai_nhan_cung_in';
      readonly palaces?: readonly string[] | undefined;
      readonly palaceGroup?: 'LUC_NOI_CUNG' | 'LUC_NGOAI_CUNG' | undefined;
      readonly silo?: ZiweiSilo | undefined;
    }
  | {
      readonly op: 'year_stem_in';
      readonly stems: readonly number[];
    }
  | {
      readonly op: 'bazi_strength_is';
      readonly value: BaziStrengthClass;
    }
  | {
      readonly op: 'day_stem_in';
      readonly stems: readonly number[];
    }
  | {
      readonly op: 'month_branch_in';
      readonly branches: readonly number[];
    }
  | {
      readonly op: 'bazi_has_ten_god';
      readonly tenGod: string;
    }
  | {
      readonly op: 'liuyao_has_moving';
      readonly value: boolean;
    }
  | {
      readonly op: 'liuyao_the_ung_relation';
      readonly relation: LiuyaoTheUngRelation;
    }
  | {
      readonly op: 'liuyao_state_flag';
      readonly flag: LiuyaoStateFlag;
    }
  | {
      readonly op: 'bazi_has_interaction';
      readonly kind:
        | 'NGU_HOP'
        | 'THIEN_CAN_XUNG'
        | 'LUC_HOP'
        | 'LUC_XUNG'
        | 'TAM_HOP'
        | 'BAN_TAM_HOP'
        | 'TAM_HOI'
        | 'TAM_HINH'
        | 'LUC_HAI'
        | 'TUONG_PHA';
      readonly hoaStatus?: 'HOP_HOA' | 'HOP_BAN' | 'TRANH_HOP' | undefined;
      readonly resultElementVi?: string | undefined;
      readonly subtype?: string | undefined;
    }
  | {
      readonly op: 'bazi_dung_than_is';
      readonly elementVi: string;
      readonly role?: 'dungThan' | 'hyThan' | 'kyThan' | 'any' | undefined;
    }
  | {
      readonly op: 'bazi_special_pattern_is';
      readonly pattern?: 'NONE' | 'TONG_TAI' | 'TONG_SAT' | 'TONG_NHI' | 'TONG_VUONG' | 'CHUYEN_VUONG' | undefined;
      readonly value?: 'NONE' | 'TONG_TAI' | 'TONG_SAT' | 'TONG_NHI' | 'TONG_VUONG' | 'CHUYEN_VUONG' | undefined;
    }
  | {
      readonly op: 'bazi_luu_nien_interaction';
      readonly kind:
        | 'NGU_HOP'
        | 'THIEN_CAN_XUNG'
        | 'LUC_HOP'
        | 'LUC_XUNG'
        | 'TAM_HOP'
        | 'BAN_TAM_HOP'
        | 'TAM_HOI'
        | 'TAM_HINH'
        | 'LUC_HAI'
        | 'TUONG_PHA';
      readonly hoaStatus?: 'HOP_HOA' | 'HOP_BAN' | 'TRANH_HOP' | undefined;
      readonly resultElementVi?: string | undefined;
      readonly subtype?: string | undefined;
    }
  | {
      readonly op: 'liuyao_line_diagnostic';
      readonly target: 'THE' | 'UNG' | 'DUNG_THAN' | 'MOVING' | 'ANY';
      readonly diagnostic:
        | 'TUAN_KHONG_CHAN'
        | 'TUAN_KHONG_GIA'
        | 'NGUYET_PHA_BROKEN'
        | 'NGUYET_PHA_RESCUED'
        | 'AM_DONG'
        | 'NHAT_PHA'
        | 'DONG_TAN'
        | 'HOA_TIEN_THAN'
        | 'HOA_THOAI_THAN'
        | 'HOA_HOI_DAU_SINH'
        | 'HOA_HOI_DAU_KHAC'
        | 'HOA_MO'
        | 'HOA_TUYET';
    }
  | {
      readonly op: 'liuyao_dung_than_status';
      readonly source?: 'HEXAGRAM_LINE' | 'NHAT_NGUYET' | 'PHUC_THAN' | undefined;
      readonly isLuongHien?: boolean | undefined;
      readonly phucStatus?: 'HUU_DUNG' | 'VO_DUNG' | undefined;
    }
  | {
      readonly op: 'liuyao_hexagram_flag';
      readonly flag:
        | 'QUE_LUC_HOP'
        | 'QUE_LUC_XUNG'
        | 'HOA_LUC_HOP'
        | 'HOA_LUC_XUNG'
        | 'XUNG_HOA_HOP'
        | 'HOP_HOA_XUNG'
        | 'PHAN_NGAM'
        | 'PHUC_NGAM'
        | 'DU_HON'
        | 'QUY_HON'
        | 'TINH_QUAI';
    }
  | {
      readonly op: 'derived_node';
      readonly nodeId: string;
    }
  | {
      readonly op: 'and';
      readonly args: readonly ConditionAST[];
    }
  | {
      readonly op: 'or';
      readonly args: readonly ConditionAST[];
    }
  | {
      readonly op: 'not';
      readonly arg: ConditionAST;
    };

export interface RuleIR {
  readonly id: string;
  readonly silo: RuleSilo;
  readonly stratum: number;
  readonly domain: string;
  readonly polarity: RulePolarity;
  readonly when: ConditionAST;
  readonly claimVi: string;
  readonly classicalSource: string;
  readonly actionableAdviceVi?: string | null | undefined;
  readonly careerCategory?: string | null | undefined;
  readonly careerCategories?: readonly string[] | null | undefined;
  readonly setting?: string | null | undefined;
  readonly settings?: readonly string[] | null | undefined;
}

export interface IsomorphicContextFilter {
  readonly careerCategory?: string | null | undefined;
  readonly setting?: string | null | undefined;
}

export interface ContextFilterEcho {
  careerCategory: string | null;
  setting: string | null;
}

export interface ProvenanceNode {
  nodeId: string;
  silo: RuleSilo;
  stratum: number;
  proofDepth: number;
  domain: string;
  polarity: RulePolarity;
  claimVi: string;
  actionableAdviceVi: string | null;
  classicalSource: string;
  parentNodeIds: string[];
  matchedFacts: string[];
}

export interface ParaconsistentConflict {
  conflictId: string;
  domain: string;
  kind: ConflictKind;
  positiveNodeIds: string[];
  negativeNodeIds: string[];
  resolutionHintVi: string;
}

export interface SolverReportIR {
  schemaVersion: string;
  totalRulesEvaluated: number;
  strataEvaluated: number[];
  contextFilter: ContextFilterEcho | null;
  nodes: ProvenanceNode[];
  conflicts: ParaconsistentConflict[];
}

export type RectificationCategory =
  | 'RETRODICTIVE_TIMELINE'
  | 'SOMATIC_MEDICAL'
  | 'KINSHIP_TOPOLOGY';

export type RectificationStatus = 'ACTIVE' | 'LOCKED' | 'INVARIANT_INTERSECTION';

export type BirthTimeCertaintyMode = 'EXACT_TIME' | 'TIME_WINDOW' | 'UNKNOWN';
export type BirthTimeWindow = 'SANG' | 'TRUA' | 'CHIEU' | 'TOI' | 'DEM';
export type MenhBranchGroup = 'TU_CHINH' | 'TU_MO' | 'TU_SINH';

export type ChartPredicate =
  | { readonly op: 'always' }
  | { readonly op: 'otherwise' }
  | { readonly op: 'shichen_in'; readonly branches: readonly number[] }
  | { readonly op: 'menh_vo_chinh_dieu'; readonly expected: boolean }
  | { readonly op: 'menh_branch_parity'; readonly parity: 0 | 1 }
  | { readonly op: 'menh_branch_group'; readonly group: MenhBranchGroup }
  | { readonly op: 'cuc_in'; readonly cucNumbers: readonly number[] }
  | { readonly op: 'than_palace_in'; readonly palaces: readonly string[] }
  | { readonly op: 'palace_has_any_star'; readonly palace: string; readonly stars: readonly string[] }
  | {
      readonly op: 'palace_has_sihua';
      readonly palace: string;
      readonly transforms: readonly ('Hóa Lộc' | 'Hóa Quyền' | 'Hóa Khoa' | 'Hóa Kỵ')[];
    }
  | { readonly op: 'palace_has_tuan_triet'; readonly palace: string }
  | { readonly op: 'and'; readonly args: readonly ChartPredicate[] }
  | { readonly op: 'or'; readonly args: readonly ChartPredicate[] };

export interface RectificationOption {
  readonly id: string;
  readonly labelVi: string;
}

export type LikelihoodMatrixInput =
  | Readonly<Record<string, readonly number[] | Readonly<Record<string, number>>>>
  | readonly (readonly number[])[];

export interface RectificationQuestion {
  readonly id: string;
  readonly category: RectificationCategory;
  readonly ageCohort?: string | null | undefined;
  readonly minAge?: number | null | undefined;
  readonly maxAge?: number | null | undefined;
  readonly promptVi: string;
  readonly options: readonly RectificationOption[];
  readonly likelihoodMatrixMicro: LikelihoodMatrixInput;
  readonly chartPredicates?: Readonly<Record<string, ChartPredicate>> | null | undefined;
}

export interface ChartRectificationFeatures {
  shichenBranch: number;
  shichenBranchVi: string;
  menhBranch: number;
  thanBranch: number;
  thanPalaceName: string;
  cucNumber: number;
  menhVoChinhDieu: boolean;
  menhParity: 0 | 1;
  menhMajorStars: string[];
  palaceSignatureTags: Record<string, string[]>;
}

export interface RectificationSession {
  state: RectificationState;
  compiledBank: RectificationQuestion[];
  chartFeatures: ChartRectificationFeatures[];
}

export interface CreateRectificationSessionOptions {
  readonly mode?: BirthTimeCertaintyMode | undefined;
  readonly birthTimeWindow?: BirthTimeWindow | undefined;
  readonly ambiguousBranches?: readonly number[] | undefined;
  readonly centerBranch?: number | undefined;
  readonly maxQuestions?: number | undefined;
  readonly userAge?: number | null | undefined;
  readonly questionBank?: readonly RectificationQuestion[] | undefined;
}

export interface RectificationCandidate {
  shichenBranch: number;
  shichenBranchVi: string;
  probMicro: number;
}

export interface RectificationAnswerRecord {
  questionId: string;
  optionId: string;
  entropyBeforeMillibits: number;
  entropyAfterMillibits: number;
}

export interface RectificationState {
  schemaVersion: string;
  status: RectificationStatus;
  candidates: RectificationCandidate[];
  entropyMillibits: number;
  askedQuestionIds: string[];
  answers: RectificationAnswerRecord[];
  maxQuestions: number;
  userAge: number | null;
  lockedShichenBranch: number | null;
  top1ProbMicro: number;
  top2ProbMicro: number;
}

export interface InitRectificationOptions {
  readonly candidateBranches?: readonly number[] | undefined;
  readonly priorWeights?: readonly number[] | Readonly<Record<number, number>> | undefined;
  readonly maxQuestions?: number | undefined;
  readonly userAge?: number | null | undefined;
}

export interface QuestionSelectionResult {
  question: RectificationQuestion;
  questionId: string;
  currentEntropyMillibits: number;
  expectedPosteriorEntropyMillibits: number;
  expectedInfoGainMillibits: number;
}

export interface WeightedCandidateReport {
  readonly report: SolverReportIR;
  readonly probMicro: number;
  readonly shichenBranch?: number | undefined;
}

export interface InvariantBaziPillars {
  yearPillar: PillarPair;
  monthPillar: PillarPair;
  dayPillar: PillarPair;
}

export interface InvariantIntersectionReport {
  schemaVersion: string;
  mode: 'INVARIANT_INTERSECTION';
  survivingCandidateCount: number;
  survivingBranches: number[];
  invariantNodes: ProvenanceNode[];
  invariantClaimsVi: string[];
  invariantBaziPillars: InvariantBaziPillars;
}

export type { BaziChartIR, ChartIR };

export type HopBanMode = 'HON_NHAN' | 'HOP_TAC' | 'CHA_ME_CON_CAI';

export type HopBanBondType =
  | 'SONG_LOC_GIAO_DUYEN'
  | 'KHOA_LOC_TUONG_TRO'
  | 'QUYEN_LOC_BO_KHUYET'
  | 'NGHICH_DUYEN_CAN_TU'
  | 'BINH_HOA_DONG_HANH';

export interface HopBanCrossPhiHoaFlightIR {
  direction: 'A_TO_B' | 'B_TO_A';
  fromPersonLabel: string;
  toPersonLabel: string;
  stemIndex: number;
  stemVi: string;
  transform: 'Hóa Lộc' | 'Hóa Quyền' | 'Hóa Khoa' | 'Hóa Kỵ';
  starName: string;
  targetBranchIndex: number;
  targetBranchVi: string;
  targetPalaceName: string;
  impact: 'CAT' | 'TRUNG' | 'CANH_BAO';
  noteVi: string;
}

export interface HopBanPillarScoreIR {
  id:
    | 'cot_cach_menh_phuc'
    | 'doi_chieu_cung_chuyen_trach'
    | 'phi_hoa_tuong_tac_cheo'
    | 'bo_khuyet_bat_tu_ngu_hanh'
    | 'dong_pha_dai_han_luu_nien';
  titleVi: string;
  score: number;
  maxScore: number;
  verdictVi: string;
  highlightsVi: string[];
  cautionsVi: string[];
}

export interface HopBanModeEvaluationIR {
  mode: HopBanMode;
  modeLabelVi: string;
  totalScore: number;
  starRating: 1 | 2 | 3 | 4 | 5;
  ratingLabelVi: string;
  bondType: HopBanBondType;
  bondTypeLabelVi: string;
  headlineVi: string;
  pillars: HopBanPillarScoreIR[];
  strengthsVi: string[];
  frictionPointsVi: string[];
  actionableAdviceVi: string[];
  bestTimingHintVi: string;
}

export interface HopBanPersonSummaryIR {
  label: string;
  gender: 'male' | 'female';
  lunarYearCanChiVi: string;
  cucNameVi: string;
  napAmVi: string;
  archetypeId: 'TU_PHU_VU_TUONG' | 'CO_NGUYET_DONG_LUONG' | 'SAT_PHA_THAM' | 'CU_NHAT' | 'HON_HOP';
  archetypeLabelVi: string;
  menhBranchVi: string;
  menhMajorStars: string[];
  phuTheMajorStars: string[];
  phucDucMajorStars: string[];
  quanLocMajorStars: string[];
  taiBachMajorStars: string[];
  phuMauMajorStars: string[];
  tuTucMajorStars: string[];
  dayMasterVi: string;
  dayMasterElementVi: string;
  dungThanElementVi: string;
  hyThanElementVi: string;
  activeDaiHanRange: string;
  activeDaiHanPalaceName: string;
}

export interface HopBanOptions {
  readonly silo?: ZiweiSilo | undefined;
  readonly targetYear?: number | undefined;
  readonly labelA?: string | undefined;
  readonly labelB?: string | undefined;
}

export interface HopBanReportIR {
  schemaVersion: string;
  silo: ZiweiSilo;
  targetYear: number;
  personA: HopBanPersonSummaryIR;
  personB: HopBanPersonSummaryIR;
  crossPhiHoaFlights: HopBanCrossPhiHoaFlightIR[];
  honNhan: HopBanModeEvaluationIR;
  hopTac: HopBanModeEvaluationIR;
  chaMeConCai: HopBanModeEvaluationIR;
}

