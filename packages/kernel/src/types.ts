import type {
  CalendarMode,
  LocationQuery,
  NormalizedBirthTemporal,
  PillarPair,
} from 'sovana-geo-time';

export type Gender = 'male' | 'female';
export type ZiweiSilo = 'nam-phai' | 'toan-thu' | 'bac-phai-phi-tinh';
export type SihuaTransform = 'Hóa Lộc' | 'Hóa Quyền' | 'Hóa Khoa' | 'Hóa Kỵ';
export type ZiweiStarCategory = 'major' | 'auxiliary' | 'sha' | 'ring';
export type BaziStrengthClass = 'THAN_VUONG' | 'THAN_NHUOC' | 'CAN_BANG';
export type LiuyaoLineValue = 6 | 7 | 8 | 9;
export type LiuyaoCastMethod = 'manual-lines' | 'mai-hoa';
export type ZiweiPalaceGroup = 'LUC_NOI_CUNG' | 'LUC_NGOAI_CUNG';
export type ZiweiTuHoaDirection = 'LY_TAM' | 'HUONG_TAM';
export type ZiweiPalaceTuHoaClass = 'NONE' | 'LY_TAM' | 'HUONG_TAM' | 'SONG_TU_HOA';
export type ZiweiSongTuHoaKind = 'NONE' | 'SONG_LY_TAM' | 'SONG_HUONG_TAM' | 'LY_TAM_VA_HUONG_TAM';
export type ZiweiFlowRelation = 'SELF_PALACE' | 'OPPOSITE_PALACE' | 'TAM_HOP' | 'OTHER';
export type ZiweiNhapKhoKind = 'NONE' | 'TU_MO_BRANCH' | 'DIEN_TRACH_KHO' | 'BOTH';

export interface ZiweiPhiTinhMetaSpec {
  lucNoiCung: string[];
  lucNgoaiCung: string[];
  theRoleVi: Record<ZiweiPalaceGroup, string>;
  palaceDisplayAliases?: Record<string, { phiTinhVi: string; hanZi: string }> | undefined;
  tuMoBranches?: number[] | undefined;
  khoPalaceNames?: string[] | undefined;
}

export interface ZiweiAxiomSpec {
  siloId: ZiweiSilo;
  nameVi: string;
  palaceOrderCounterClockwise: string[];
  sihuaByStem: Record<string, [string, string, string, string]>;
  brightnessLevels: string[];
  majorStarBrightnessByBranch: Record<string, string[]>;
  minorStarBrightnessByBranch: Record<string, (string | null)[]>;
  thaiTueRing: string[];
  trangSinhStages: string[];
  trangSinhStartByCuc: Record<string, number>;
  bacSyRing: string[];
  locTonByStem: number[];
  thienKhoiVietByStem: [number, number][];
  menhChuByBranch: string[];
  thanChuByBranch: string[];
  trietByStemPair: Record<string, [number, number]>;
  phiTinhMeta?: ZiweiPhiTinhMetaSpec | undefined;
}

export interface NapAmEntrySpec {
  index: number;
  canChiVi: string;
  napAmVi: string;
  elementVi: string;
  cucNumber: 2 | 3 | 4 | 5 | 6;
}

export interface HiddenStemSpec {
  stemIndex: number;
  weightBps: number;
}

export interface DieuHauEntrySpec {
  primaryGodStemIndices: number[];
  summaryVi: string;
}

export type BaziPillarPosition = 'year' | 'month' | 'day' | 'hour';
export type BaziSpecialPattern = 'NONE' | 'TONG_TAI' | 'TONG_SAT' | 'TONG_NHI' | 'TONG_VUONG' | 'CHUYEN_VUONG';
export type LiuyaoFocusRelative = 'Phụ Mẫu' | 'Huynh Đệ' | 'Tử Tôn' | 'Thê Tài' | 'Quan Quỷ' | 'Thế' | 'Ứng';

export interface BaziThanSatCatalogSpec {
  khoiCuongLabels: string[];
  khoiCuongMeaningVi: string;
  thienYMeaningVi: string;
  byStem: Array<[string, 'cat' | 'hung' | 'trung', number[][], string]>;
  byTamHop: Array<[string, 'cat' | 'hung' | 'trung', number[], string]>;
}

export interface BaziInteractionsCatalogSpec {
  nguHop: Array<[number, number, string, string, number[]]>;
  lucHop: Array<[number, number, string, string | null]>;
  tamHop: Array<[number, number, number, string]>;
  tamHoi: Array<[number, number, number, string, string]>;
  lucHai: Array<[number, number]>;
  tuongPha: Array<[number, number, boolean]>;
  tamHinhRules?: Array<[number, number, string]> | undefined;
  lucXungSubs?: string[] | undefined;
  banTamHopSubs?: string[] | undefined;
  tongSpec?: Record<string, [number, number, number, number]> | undefined;
  luuNguyetSolarTermsVi: string[];
}

export interface BaziAxiomSpec {
  hiddenStemsByBranch: Record<string, HiddenStemSpec[]>;
  tenGodsNamesVi: string[];
  napAm60: NapAmEntrySpec[];
  seasonalMultiplierBps: Record<string, number[]>;
  cungThongBaoGiamDieuHau: Record<string, Record<string, DieuHauEntrySpec>>;
  branchElementsVi?: string[] | undefined;
  climateAuditNotes?: Record<string, string> | undefined;
  defaultClimateAuditNote?: string | undefined;
  trangSinhStartByStem?: number[] | undefined;
  trangSinhStagesVi?: string[] | undefined;
  monthPhaseByDiff?: string[] | undefined;
  thanSatCatalog?: BaziThanSatCatalogSpec | undefined;
  phuUcTemplatesVi?: Record<string, string> | undefined;
  interactionsCatalog?: BaziInteractionsCatalogSpec | undefined;
  specialPatternLabelsVi?: Record<string, string> | undefined;
  synthesisTemplatesVi?: Record<string, string> | undefined;
  ziweiMeta?: {
    cucNames: Record<string, string>;
    sihua: SihuaTransform[];
    tuVi: [string, number][];
    thienPhu: [string, number][];
    quans: number[];
    phucs: number[];
    toais: number[];
    toaisNamPhai?: number[] | undefined;
    has: number[];
    trus: number[];
    tuLinh: string[];
    minors: string[];
    minCats?: string | undefined;
    luuStars: string[];
    sihuaMeta?: {
      geng: Record<string, [string, string]>;
      nham: Record<string, string>;
      role: Record<string, string>;
      dhOff: Record<string, number>;
      palNames: string[];
    } | undefined;
  } | undefined;
}

export interface LiuyaoHexagramSpec {
  bitsIndex: number;
  code6bit: string;
  kingWenNumber: number;
  nameVi: string;
  upperTrigram: string;
  lowerTrigram: string;
  houseNameVi: string;
  houseElementVi: string;
  generationType: string;
  theLine: number;
  ungLine: number;
  lineBranches: number[];
  lineStems: number[];
  lineElementsVi: string[];
  lineRelativesVi: string[];
}

export interface LiuyaoAxiomSpec {
  hexagramsByBits: LiuyaoHexagramSpec[];
  sixBeastsByDayStem: Record<string, string[]>;
  branchElementsVi?: string[] | undefined;
  seasonStrengthLabels?: string[] | undefined;
  trangSinhByElement?: Record<string, number[]> | undefined;
  stage4LabelsVi?: string[] | undefined;
  tienThanPairs?: string[] | undefined;
  thoaiThanPairs?: string[] | undefined;
  transformationLabels?: string[] | undefined;
  phucThanReasonsVi?: Record<string, string> | undefined;
  summaryTagLabels?: string[] | undefined;
}

export interface ZiweiStarIR {
  name: string;
  category: ZiweiStarCategory;
  brightness: string | null;
  sihuaTransform: SihuaTransform | null;
}

export interface ZiweiPalaceIR {
  branchIndex: number;
  branchVi: string;
  stemIndex: number;
  stemVi: string;
  palaceName: string;
  isMenh: boolean;
  isThan: boolean;
  tuanTrung: boolean;
  trietLo: boolean;
  daiHanStartAge: number;
  daiHanEndAge: number;
  tieuHanBranchIndex: number;
  tieuHanBranchVi: string;
  thaiTueStar: string;
  trangSinhStar: string;
  bacSyStar: string;
  majorStars: ZiweiStarIR[];
  minorStars: ZiweiStarIR[];
  voChinhDieu: boolean;
  borrowedMajorStars: ZiweiStarIR[];
  tamKhongTypes: string[];
  tuLinhPresent: string[];
}

export interface ZiweiLuuNienSihuaIR {
  transform: SihuaTransform;
  starName: string;
  branchIndex: number;
  palaceName: string;
}

export interface ZiweiNguyetHanEntryIR {
  lunarMonth: number;
  branchIndex: number;
  branchVi: string;
  palaceName: string;
}

export interface ZiweiThaiTueTuLinhIR {
  menhInThaiTueTamHop: boolean;
  thanInThaiTueTamHop: boolean;
  menhTamHopTuLinhStars: string[];
  menhTamPhuongTuLinhStars: string[];
  hasFullTuLinhInMenhTamHop: boolean;
  hasFullTuLinhInMenhTamPhuong: boolean;
  isThaiTueTuLinhWay: boolean;
}

export interface ZiweiLuuNienIR {
  targetYear: number;
  yearStemIndex: number;
  yearBranchIndex: number;
  yearCanChiVi: string;
  nominalAge: number;
  luuNienPalaceBranch: number;
  tieuHanPalaceBranch: number;
  activeDaiHanPalaceBranch: number | null;
  luuDongTinhByBranch: string[][];
  luuNienSihua: ZiweiLuuNienSihuaIR[];
  nguyetHan: ZiweiNguyetHanEntryIR[];
}

export interface ZiweiChartIR {
  silo: ZiweiSilo;
  siloNameVi: string;
  gender: Gender;
  yinYangLabelVi: string;
  direction: 1 | -1;
  menhBranch: number;
  thanBranch: number;
  menhChuStar: string;
  thanChuStar: string;
  cucNumber: 2 | 3 | 4 | 5 | 6;
  cucNameVi: string;
  banMenhNapAmVi: string;
  tuViBranch: number;
  thienPhuBranch: number;
  tuanTrungBranches: [number, number];
  trietLoBranches: [number, number];
  palaces: ZiweiPalaceIR[];
  thaiTueTamHopTuLinh: ZiweiThaiTueTuLinhIR;
  luuNien: ZiweiLuuNienIR | null;
}

export interface ForkedStarDetailIR {
  starName: string;
  branchIndex: number;
  palaceName: string;
  namPhaiSihua: SihuaTransform | null;
  toanThuSihua: SihuaTransform | null;
}

export interface EmpiricalForkIR {
  hasSihuaFork: boolean;
  forkedStars: ForkedStarDetailIR[];
  brightnessDiffCount: number;
  isLunarDivergentVnCn: boolean;
  isBoundaryAmbiguous: boolean;
  consensusMode: boolean;
}

export interface BaziHiddenStemIR {
  stemIndex: number;
  stemVi: string;
  elementVi: string;
  weightBps: number;
  tenGod: string;
}

export interface BaziPillarDetailIR {
  position: BaziPillarPosition;
  pillar: PillarPair;
  stemElementVi: string;
  branchElementVi: string;
  stemTenGod: string;
  hiddenStems: BaziHiddenStemIR[];
  napAmVi: string;
  napAmElementVi: string;
  trangSinhVi: string;
  tuanKhongBranches: [number, number];
  tuanKhongVi: [string, string];
}

export interface BaziDaiVanStartDetailIR {
  years: number;
  months: number;
  days: number;
  hours: number;
  startSolarIso: string;
  startSolarYear: number;
  nominalStartAge: number;
}

export interface BaziDaiVanIR {
  index: number;
  pillar: PillarPair;
  startAge: number;
  endAge: number;
  startYear: number;
  endYear: number;
  stemTenGod: string;
  napAmVi: string;
  elementVi: string;
  truongSinhVi: string;
  tuanKhongBranches: [number, number];
  tuanKhongVi: [string, string];
}

export interface BaziDieuHauIR {
  primaryGodStemIndices: number[];
  primaryGodStemsVi: string[];
  summaryVi: string;
}

export interface BaziPhuUcDungThanIR {
  method: 'THONG_QUAN' | 'PHU_UC' | 'CAN_BANG_DIEU_TIET';
  dungThanElementVi: string;
  hyThanElementVi: string;
  kyThanElementsVi: string[];
  thieuHanhElementsVi: string[];
  summaryVi: string;
}

export interface BaziThanSatEntryIR {
  nameVi: string;
  pillarPositions: BaziPillarPosition[];
  branchesVi: string[];
  category: 'cat' | 'hung' | 'trung';
  meaningVi: string;
}

export interface BaziStemInteractionIR {
  kind: 'NGU_HOP' | 'THIEN_CAN_XUNG';
  positions: string[];
  stemsVi: [string, string];
  classicalNameVi: string;
  resultElementVi: string | null;
  hoaStatus: 'HOP_HOA' | 'HOP_BAN' | 'TRANH_HOP' | null;
  isAdjacent: boolean;
}

export interface BaziBranchInteractionIR {
  kind:
    | 'LUC_HOP'
    | 'LUC_XUNG'
    | 'TAM_HOP'
    | 'BAN_TAM_HOP'
    | 'TAM_HOI'
    | 'TAM_HINH'
    | 'LUC_HAI'
    | 'TUONG_PHA';
  positions: string[];
  branchesVi: string[];
  resultElementVi: string | null;
  altElementVi: string | null;
  hoaStatus: 'HOP_HOA' | 'HOP_BAN' | null;
  subtype: string | null;
  overriddenByLucHop: boolean;
}

export interface BaziInteractionsIR {
  stemInteractions: BaziStemInteractionIR[];
  branchInteractions: BaziBranchInteractionIR[];
  summaryTags: string[];
}

export interface BaziStrengthBreakdownIR {
  dacLenh: boolean;
  monthPhaseVi: string;
  dacDia: boolean;
  rootedPositions: string[];
  dacTro: boolean;
  supportScoreBps: number;
  tietHaoKhacScoreBps: number;
  interactionAdjustmentBps: number;
  effectiveDayMasterScoreBps: number;
  effectiveStrengthClass: BaziStrengthClass;
  specialPattern: BaziSpecialPattern;
  specialPatternLabelVi: string;
}

export interface BaziDungThanSynthesisIR {
  priorityMode: 'CONVERGENT' | 'DIEU_HAU_PRIMARY' | 'PHU_UC_PRIMARY' | 'TONG_CACH';
  dungThanElementVi: string;
  hyThanElementVi: string;
  nhanThanElementVi: string;
  kyThanElementsVi: string[];
  dieuHauPrimaryStemsVi: string[];
  thongQuanElementVi: string | null;
  specialPattern: BaziSpecialPattern;
  benhDuocSummaryVi: string;
}

export interface BaziLuuNguyetIR {
  index: number;
  solarTermStartVi: string;
  pillar: PillarPair;
  stemElementVi: string;
  branchElementVi: string;
  stemTenGod: string;
  truongSinhVi: string;
  interactions: BaziInteractionsIR;
}

export interface BaziLuuNienIR {
  targetYear: number;
  pillar: PillarPair;
  stemElementVi: string;
  branchElementVi: string;
  stemTenGod: string;
  hiddenStems: BaziHiddenStemIR[];
  napAmVi: string;
  truongSinhVi: string;
  nominalAge: number;
  activeDaiVanIndex: number | null;
  activeDaiVanPillar: PillarPair | null;
  interactions: BaziInteractionsIR;
}

export interface BaziChartIR {
  gender: Gender;
  direction: 1 | -1;
  dayMasterStemIndex: number;
  dayMasterStemVi: string;
  dayMasterElementVi: string;
  yearPillar: BaziPillarDetailIR;
  monthPillar: BaziPillarDetailIR;
  dayPillar: BaziPillarDetailIR;
  hourPillar: BaziPillarDetailIR;
  dayMasterScoreBps: number;
  strengthClass: BaziStrengthClass;
  elementScoresBps: Record<string, number>;
  secondsToTargetJie: number;
  daiVanStartAgeMonths: number;
  daiVanStartAgeYears: number;
  daiVanStartDetail: BaziDaiVanStartDetailIR;
  daiVan: BaziDaiVanIR[];
  dieuHau: BaziDieuHauIR;
  phuUcDungThan: BaziPhuUcDungThanIR;
  taiYuan: PillarPair;
  mingGong: PillarPair;
  thanSat: BaziThanSatEntryIR[];
  interactions: BaziInteractionsIR;
  strengthBreakdown: BaziStrengthBreakdownIR;
  dungThanSynthesis: BaziDungThanSynthesisIR;
  luuNien: BaziLuuNienIR | null;
  luuNguyet: BaziLuuNguyetIR[];
  climateAuditNote: string;
}

export interface LiuyaoHexagramSummaryIR {
  bitsIndex: number;
  code6bit: string;
  kingWenNumber: number;
  nameVi: string;
  upperTrigram: string;
  lowerTrigram: string;
  houseNameVi: string;
  houseElementVi: string;
  generationType: string;
  theLine: number;
  ungLine: number;
}

export type LiuyaoSeasonStrength = 'Vượng' | 'Tướng' | 'Hưu' | 'Tù' | 'Tử';
export type LiuyaoTuanKhongKind = 'NONE' | 'CHAN_KHONG' | 'GIA_KHONG';
export type LiuyaoNguyetPhaStatus = 'NONE' | 'NGUYET_PHA_BROKEN' | 'NGUYET_PHA_RESCUED';
export type LiuyaoDungThanSource = 'HEXAGRAM_LINE' | 'PHUC_THAN' | 'NHAT_NGUYET';
export type LiuyaoStructuralMode = 'LUC_HOP' | 'LUC_XUNG' | 'THUONG';

export interface LiuyaoLineIR {
  lineNumber: number;
  rawValue: LiuyaoLineValue;
  isYang: boolean;
  isMoving: boolean;
  isThe: boolean;
  isUng: boolean;
  stemIndex: number;
  stemVi: string;
  branchIndex: number;
  branchVi: string;
  elementVi: string;
  relativeVi: string;
  beastVi: string;
  isTuanKhong: boolean;
  isNguyetPha: boolean;
  transformedBranchIndex: number | null;
  transformedBranchVi: string | null;
  transformedElementVi: string | null;
  transformedRelativeVi: string | null;
  seasonStrength: LiuyaoSeasonStrength;
  monthStage4Vi: string | null;
  dayStage4Vi: string | null;
  tuanKhongKind: LiuyaoTuanKhongKind;
  nguyetPhaStatus: LiuyaoNguyetPhaStatus;
  isNhatXung: boolean;
  isAmDong: boolean;
  isNhatPha: boolean;
  isDongTan: boolean;
  transformationTags: string[];
}

export interface LiuyaoPhucThanIR {
  lineNumber: number;
  missingRelativeVi: string;
  stemIndex: number;
  branchIndex: number;
  branchVi: string;
  elementVi: string;
  phiThanBranchVi: string;
  phiThanElementVi: string;
  phiThanRelativeVi: string;
  phiSinhPhuc: boolean;
  phiKhacPhuc: boolean;
  phucKhacPhi: boolean;
  phiBlocksPhuc: boolean;
  status: 'HUU_DUNG' | 'VO_DUNG';
  reasonsVi: string[];
}

export interface LiuyaoDungThanAnalysisIR {
  focusRelative: LiuyaoFocusRelative | null;
  effectiveTargetVi: LiuyaoFocusRelative;
  dungThanSource: LiuyaoDungThanSource;
  primaryDungThanLine: number | null;
  dungThanLineNumbers: number[];
  isLuongHien: boolean;
  dungThanElementVi: string;
  nguyenThanElementVi: string;
  kyThanElementVi: string;
  cuuThanElementVi: string;
  dungThanRelativeVi: string;
  nguyenThanRelativeVi: string;
  kyThanRelativeVi: string;
  cuuThanRelativeVi: string;
}

export interface LiuyaoHexagramDiagnosticsIR {
  primaryStructuralMode: LiuyaoStructuralMode;
  transformedStructuralMode: LiuyaoStructuralMode | null;
  isPhanNgam: boolean;
  isPhucNgam: boolean;
  isDuHon: boolean;
  isQuyHon: boolean;
  summaryTags: string[];
}

export interface LiuyaoChartIR {
  method: LiuyaoCastMethod;
  lineValues: number[];
  primaryHexagram: LiuyaoHexagramSummaryIR;
  transformedHexagram: LiuyaoHexagramSummaryIR;
  hasMovingLines: boolean;
  movingLines: number[];
  monthBranchIndex: number;
  nguyetPhaBranch: number;
  nhatThanBranch: number;
  tuanKhongBranches: [number, number];
  lines: LiuyaoLineIR[];
  phucThan: LiuyaoPhucThanIR[];
  dungThanAnalysis: LiuyaoDungThanAnalysisIR;
  hexagramDiagnostics: LiuyaoHexagramDiagnosticsIR;
}

export interface CompileChartInput {
  temporal: NormalizedBirthTemporal;
  gender: Gender;
  targetYear?: number | undefined;
  liuyaoLines?: readonly LiuyaoLineValue[] | undefined;
  liuyaoFocusRelative?: LiuyaoFocusRelative | undefined;
  castMaiHoa?: boolean | undefined;
  includeBacPhaiPhiTinh?: boolean | undefined;
}

export interface ChartIR {
  schemaVersion: string;
  gender: Gender;
  temporal: NormalizedBirthTemporal;
  ziweiNamPhai: ZiweiChartIR;
  ziweiToanThu: ZiweiChartIR;
  ziweiBacPhaiPhiTinh?: ZiweiChartIR | undefined;
  empiricalForks: EmpiricalForkIR;
  bazi: BaziChartIR;
  liuyao: LiuyaoChartIR | null;
}

export interface CastDivinationInput {
  nowMs?: number | undefined;
  location?: LocationQuery | undefined;
  calendarMode?: CalendarMode | undefined;
  lines?: readonly LiuyaoLineValue[] | undefined;
  focusRelative?: LiuyaoFocusRelative | undefined;
}

export interface InquiryDivinationIR {
  nowMs: number;
  utc7IsoWallClock: string;
  inquiryTimeLabelVi: string;
  inquiryTemporal: NormalizedBirthTemporal;
  liuyao: LiuyaoChartIR;
}

export type GengSihuaVariant =
  | 'default'
  | 'duong-vu-am-dong'
  | 'duong-vu-dong-am'
  | 'duong-vu-phu-dong'
  | 'duong-vu-phu-tuong'
  | 'duong-vu-dong-tuong';

export type NhamSihuaVariant = 'default' | 'luong-tu-ta-vu' | 'luong-tu-phu-vu';

export interface ZiweiSihuaPlacementIR {
  transform: SihuaTransform;
  starName: string;
  branchIndex: number;
  branchVi: string;
  palaceName: string;
}

export interface ZiweiDongHanEntryIR {
  nominalAge: number;
  year: number;
  branchIndex: number;
  branchVi: string;
  palaceName: string;
  stemIndex: number;
  stemVi: string;
}

export interface ZiweiDongHanIR {
  hasDongHan: boolean;
  startAge: number;
  endAge: number;
  entries: ZiweiDongHanEntryIR[];
  isTargetYearInDongHan: boolean;
  activeEntry: ZiweiDongHanEntryIR | null;
}

export interface ZiweiTuHoaEntryIR {
  transform: SihuaTransform;
  starName: string;
  kind: 'TU_HOA_BAN_CUNG' | 'HOA_XUAT_DOI_CUNG' | 'TU_HOA_HUONG_TAM';
  tuHoaDirection: ZiweiTuHoaDirection;
  targetBranchIndex: number;
  targetBranchVi: string;
  targetPalaceName: string;
}

export interface ZiweiCentripetalTuHoaEntryIR extends ZiweiTuHoaEntryIR {
  kind: 'TU_HOA_HUONG_TAM';
  tuHoaDirection: 'HUONG_TAM';
  sourceBranchIndex: number;
  sourceBranchVi: string;
  sourcePalaceName: string;
}

export interface ZiweiPalaceTuHoaIR {
  branchIndex: number;
  branchVi: string;
  stemIndex: number;
  stemVi: string;
  palaceName: string;
  selfTransforms: ZiweiTuHoaEntryIR[];
  oppositeOutwardTransforms: ZiweiTuHoaEntryIR[];
  centripetalTransforms: ZiweiCentripetalTuHoaEntryIR[];
  tuHoaClass: ZiweiPalaceTuHoaClass;
  hasSongTuHoa: boolean;
  songTuHoaKind: ZiweiSongTuHoaKind;
}

export interface ZiweiPhiTinhFlightIR {
  fromBranchIndex: number;
  fromBranchVi: string;
  fromStemIndex: number;
  fromStemVi: string;
  fromPalaceName: string;
  transform: SihuaTransform;
  starName: string;
  targetBranchIndex: number;
  targetBranchVi: string;
  targetPalaceName: string;
  oppositeBranchIndex: number;
  oppositeBranchVi: string;
  oppositePalaceName: string;
  flowRelation: ZiweiFlowRelation;
  isSelfTransform: boolean;
  isXungMenh: boolean;
  isXungDoiCung: boolean;
  isNhapMenh: boolean;
  isNhapKho: boolean;
  nhapKhoKind: ZiweiNhapKhoKind;
  isKhoLeaking: boolean;
}

export interface ZiweiIncomingPhiTinhEntryIR {
  fromBranchIndex: number;
  fromBranchVi: string;
  fromStemIndex: number;
  fromStemVi: string;
  fromPalaceName: string;
  transform: SihuaTransform;
  starName: string;
  relation: 'NHAP_CUNG' | 'XUNG_CHIEU';
  landingBranchIndex: number;
  landingBranchVi: string;
  landingPalaceName: string;
  isXungMenh: boolean;
  isXungDoiCung: boolean;
  isNhapKho: boolean;
}

export interface ZiweiPhiCungMatrixIR {
  outboundByBranch: ZiweiPhiTinhFlightIR[][];
  inboundByBranch: ZiweiIncomingPhiTinhEntryIR[][];
  matrix12x12: ZiweiPhiTinhFlightIR[][][];
}

export interface ZiweiLaiNhanTheDungTargetIR {
  transform: SihuaTransform;
  starName: string;
  targetBranchIndex: number;
  targetBranchVi: string;
  targetPalaceName: string;
  targetPalaceGroup: ZiweiPalaceGroup;
  oppositeBranchIndex: number;
  oppositePalaceName: string;
  isSelfTransform: boolean;
  isXungMenh: boolean;
  isXungDoiCung: boolean;
  isNhapKho: boolean;
}

export interface ZiweiLaiNhanTheDungIR {
  thePalaceName: string;
  thePalaceGroup: ZiweiPalaceGroup;
  theRoleVi: string;
  dungTargets: ZiweiLaiNhanTheDungTargetIR[];
  noiCungFlightCount: number;
  ngoaiCungFlightCount: number;
  summaryVi: string;
}

export interface ZiweiLaiNhanCungIR {
  stemIndex: number;
  stemVi: string;
  primaryBranchIndex: number;
  primaryBranchVi: string;
  primaryPalaceName: string;
  allMatchingBranches: number[];
  palaceGroup: ZiweiPalaceGroup;
  flights: ZiweiPhiTinhFlightIR[];
  hasLyTamOnLaiNhan: boolean;
  hasHuongTamOnLaiNhan: boolean;
  isTuHoaOnLaiNhan: boolean;
  tuHoaClass: ZiweiPalaceTuHoaClass;
  theDung: ZiweiLaiNhanTheDungIR;
}

export interface ZiweiLuuNguyetSihuaIR {
  lunarMonth: number;
  stemIndex: number;
  stemVi: string;
  nguyetHanBranchIndex: number;
  nguyetHanBranchVi: string;
  nguyetHanPalaceName: string;
  transforms: ZiweiSihuaPlacementIR[];
}

export interface ZiweiMultiLayerSihuaIR {
  silo: ZiweiSilo;
  gengVariant: GengSihuaVariant;
  nhamVariant: NhamSihuaVariant;
  laiNhanCung: ZiweiLaiNhanCungIR;
  dongHan: ZiweiDongHanIR;
  banMenhSihua: ZiweiSihuaPlacementIR[];
  daiHanSihua: {
    sourceKind: 'DAI_HAN' | 'DONG_HAN';
    palaceBranchIndex: number;
    palaceBranchVi: string;
    palaceName: string;
    stemIndex: number;
    stemVi: string;
    startAge: number;
    endAge: number;
    transforms: ZiweiSihuaPlacementIR[];
  } | null;
  luuNienSihua: ZiweiSihuaPlacementIR[];
  luuNguyetSihua: ZiweiLuuNguyetSihuaIR[];
  luuNhatSihua: {
    stemIndex: number;
    stemVi: string;
    transforms: ZiweiSihuaPlacementIR[];
  } | null;
  luuThoiSihua: {
    stemIndex: number;
    stemVi: string;
    hourBranch: number;
    hourBranchVi: string;
    transforms: ZiweiSihuaPlacementIR[];
  } | null;
  tuHoaByBranch: ZiweiPalaceTuHoaIR[];
  incomingPhiTinhByBranch: ZiweiIncomingPhiTinhEntryIR[][];
  outboundPhiTinhByBranch: ZiweiPhiTinhFlightIR[][];
  phiCungMatrix: ZiweiPhiTinhFlightIR[][][];
}

export type ZiweiPatternLevel =
  | 'THUONG_CACH'
  | 'CAT_CACH'
  | 'TRUNG_CACH'
  | 'PHA_CACH'
  | 'CANH_BAO';

export interface ZiweiStructuredPatternIR {
  id: string;
  nameVi: string;
  hanziOriginal: string;
  baseLevel: Exclude<ZiweiPatternLevel, 'PHA_CACH'>;
  effectiveLevel: ZiweiPatternLevel;
  isBroken: boolean;
  palaces: string[];
  classicalSource: string;
  conditions: {
    required: string[];
    bonus: string[];
    breaking: string[];
  };
  descriptionVi: string;
  adviceVi: string;
}

export interface ZiweiDinhTapHitIR {
  id: string;
  no: number;
  nameVi: string;
  hanziOriginal: string;
  classicalNote: string;
  status: 'verified' | 'disputed';
  unit: 'DAI_HAN' | 'LUU_NIEN';
  polarity: 'CAT' | 'HUNG' | 'TRUNG';
  startAge: number;
  endAge: number;
  startYear: number;
  endYear: number;
  palaceBranch: number;
  palaceBranchVi: string;
  palaceName: string;
  detailVi: string;
  adviceVi: string;
}

export interface ZiweiDinhTapReportIR {
  targetYear: number | null;
  targetAge: number | null;
  allHits: ZiweiDinhTapHitIR[];
  activeHits: ZiweiDinhTapHitIR[];
}

export type ZiweiPatternCatalogTuple = readonly [
  nameVi: string,
  hanziOriginal: string,
  baseLevel: Exclude<ZiweiPatternLevel, 'PHA_CACH'>,
  classicalSource: string,
  descriptionVi: string,
  adviceVi: string,
];

export type ZiweiDinhTapCatalogTuple = readonly [
  no: number,
  nameVi: string,
  hanziOriginal: string,
  classicalNote: string,
  status: 'verified' | 'disputed',
  polarity: 'CAT' | 'HUNG' | 'TRUNG',
  detailTemplateVi: string,
  adviceVi: string,
];

export interface ZiweiPatternCatalogSpec {
  schemaVersion: string;
  patterns: Record<string, ZiweiPatternCatalogTuple>;
  dinhTap: Record<string, ZiweiDinhTapCatalogTuple>;
  clauses?: string[] | undefined;
  starRefs?: string[] | undefined;
  palRefs?: string[] | undefined;
  ruleBlocks?: unknown[][] | undefined;
}

