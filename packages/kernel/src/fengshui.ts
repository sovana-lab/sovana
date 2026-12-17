import { floorDiv, floorMod, sha256Canonical } from 'sovana-geo-time';
import type { Gender } from './types.js';

const FULL_CIRCLE_TICKS = 3_600_000; // 360.0000°
const HALF_CIRCLE_TICKS = 1_800_000; // 180.0000°
const MOUNTAIN_TICKS = 150_000; // 15.0000°
const HALF_MOUNTAIN_TICKS = 75_000; // 7.5000°
const VOID_THRESHOLD_TICKS = 15_000; // 1.5000°

/** Clockwise outer Lo Shu compass ring (N -> NE -> E -> SE -> S -> SW -> W -> NW). */
export const FENGSHUI_OUTER_RING = [1, 8, 3, 4, 9, 2, 7, 6] as const;

const PALACE_META: readonly (readonly [string, string, string])[] = [
  ['Khảm', 'Bắc', 'Thủy'], // 1
  ['Khôn', 'Tây Nam', 'Thổ'], // 2
  ['Chấn', 'Đông', 'Mộc'], // 3
  ['Tốn', 'Đông Nam', 'Mộc'], // 4
  ['Trung', 'Trung Cung', 'Thổ'], // 5
  ['Càn', 'Tây Bắc', 'Kim'], // 6
  ['Đoài', 'Tây', 'Kim'], // 7
  ['Cấn', 'Đông Bắc', 'Thổ'], // 8
  ['Ly', 'Nam', 'Hỏa'], // 9
];

const FLYING_STAR_META: readonly (readonly [string, string, string])[] = [
  ['Nhất Bạch', 'Nhất Bạch Tham Lang', 'Thủy'], // 1
  ['Nhị Hắc', 'Nhị Hắc Cự Môn', 'Thổ'], // 2
  ['Tam Bích', 'Tam Bích Lộc Tồn', 'Mộc'], // 3
  ['Tứ Lục', 'Tứ Lục Văn Khúc', 'Mộc'], // 4
  ['Ngũ Hoàng', 'Ngũ Hoàng Liêm Trinh', 'Thổ'], // 5
  ['Lục Bạch', 'Lục Bạch Vũ Khúc', 'Kim'], // 6
  ['Thất Xích', 'Thất Xích Phá Quân', 'Kim'], // 7
  ['Bát Bạch', 'Bát Bạch Tả Phụ', 'Thổ'], // 8
  ['Cửu Tử', 'Cửu Tử Hữu Bật', 'Hỏa'], // 9
];

/** Trigram 3-bit encoding (bit0=bottom, bit1=middle, bit2=top; 1=Yang, 0=Yin), indexed by palace - 1. */
const PALACE_TRIGRAM_BITS: readonly number[] = [
  0b010, // 1: Khảm
  0b000, // 2: Khôn
  0b001, // 3: Chấn
  0b110, // 4: Tốn
  0b000, // 5: Trung (unused)
  0b111, // 6: Càn
  0b011, // 7: Đoài
  0b100, // 8: Cấn
  0b101, // 9: Ly
];

export type YuanLong = 'dia' | 'thien' | 'nhan';
export type Polarity = 'yang' | 'yin';
export type VoidBoundaryKind = 'none' | 'tieu-khong-vong' | 'dai-khong-vong';
export type YuanCycle = 'upper' | 'middle' | 'lower';
export type ChartStructureKind =
  | 'vuong-son-vuong-huong'
  | 'thuong-son-ha-thuy'
  | 'song-tinh-dao-huong'
  | 'song-tinh-dao-toa';
export type LifeGroup = 'east' | 'west';
export type BatDuNienId =
  | 'sinh-khi'
  | 'thien-y'
  | 'dien-nien'
  | 'phuc-vi'
  | 'hoa-hai'
  | 'luc-sat'
  | 'ngu-quy'
  | 'tuyet-menh';
export type CompatibilityVerdict =
  | 'full-match'
  | 'facing-match-only'
  | 'sitting-match-only'
  | 'mismatch';

export interface MountainSpec {
  readonly index: number;
  readonly id: string;
  readonly nameVi: string;
  readonly hanZi: string;
  readonly palace: number;
  readonly yuanLong: YuanLong;
  readonly isYang: boolean;
  readonly elementVi: string;
}

/** All 24 Mountains ordered clockwise starting at 0° = Tý (352.5°..7.5°). */
export const TWENTY_FOUR_MOUNTAINS: readonly MountainSpec[] = [
  { index: 0,  id: 'ty',     nameVi: 'Tý',   hanZi: '子', palace: 1, yuanLong: 'thien', isYang: false, elementVi: 'Thủy' },
  { index: 1,  id: 'quy',    nameVi: 'Quý',  hanZi: '癸', palace: 1, yuanLong: 'nhan',  isYang: false, elementVi: 'Thủy' },
  { index: 2,  id: 'suu',    nameVi: 'Sửu',  hanZi: '丑', palace: 8, yuanLong: 'dia',   isYang: false, elementVi: 'Thổ' },
  { index: 3,  id: 'can-ne', nameVi: 'Cấn',  hanZi: '艮', palace: 8, yuanLong: 'thien', isYang: true,  elementVi: 'Thổ' },
  { index: 4,  id: 'dan',    nameVi: 'Dần',  hanZi: '寅', palace: 8, yuanLong: 'nhan',  isYang: true,  elementVi: 'Mộc' },
  { index: 5,  id: 'giap',   nameVi: 'Giáp', hanZi: '甲', palace: 3, yuanLong: 'dia',   isYang: true,  elementVi: 'Mộc' },
  { index: 6,  id: 'mao',    nameVi: 'Mão',  hanZi: '卯', palace: 3, yuanLong: 'thien', isYang: false, elementVi: 'Mộc' },
  { index: 7,  id: 'at',     nameVi: 'Ất',   hanZi: '乙', palace: 3, yuanLong: 'nhan',  isYang: false, elementVi: 'Mộc' },
  { index: 8,  id: 'thin',   nameVi: 'Thìn', hanZi: '辰', palace: 4, yuanLong: 'dia',   isYang: false, elementVi: 'Thổ' },
  { index: 9,  id: 'ton',    nameVi: 'Tốn',  hanZi: '巽', palace: 4, yuanLong: 'thien', isYang: true,  elementVi: 'Mộc' },
  { index: 10, id: 'ty-se',  nameVi: 'Tỵ',   hanZi: '巳', palace: 4, yuanLong: 'nhan',  isYang: true,  elementVi: 'Hỏa' },
  { index: 11, id: 'binh',   nameVi: 'Bính', hanZi: '丙', palace: 9, yuanLong: 'dia',   isYang: true,  elementVi: 'Hỏa' },
  { index: 12, id: 'ngo',    nameVi: 'Ngọ',  hanZi: '午', palace: 9, yuanLong: 'thien', isYang: false, elementVi: 'Hỏa' },
  { index: 13, id: 'dinh',   nameVi: 'Đinh', hanZi: '丁', palace: 9, yuanLong: 'nhan',  isYang: false, elementVi: 'Hỏa' },
  { index: 14, id: 'mui',    nameVi: 'Mùi',  hanZi: '未', palace: 2, yuanLong: 'dia',   isYang: false, elementVi: 'Thổ' },
  { index: 15, id: 'khon',   nameVi: 'Khôn', hanZi: '坤', palace: 2, yuanLong: 'thien', isYang: true,  elementVi: 'Thổ' },
  { index: 16, id: 'than',   nameVi: 'Thân', hanZi: '申', palace: 2, yuanLong: 'nhan',  isYang: true,  elementVi: 'Kim' },
  { index: 17, id: 'canh',   nameVi: 'Canh', hanZi: '庚', palace: 7, yuanLong: 'dia',   isYang: true,  elementVi: 'Kim' },
  { index: 18, id: 'dau',    nameVi: 'Dậu',  hanZi: '酉', palace: 7, yuanLong: 'thien', isYang: false, elementVi: 'Kim' },
  { index: 19, id: 'tan',    nameVi: 'Tân',  hanZi: '辛', palace: 7, yuanLong: 'nhan',  isYang: false, elementVi: 'Kim' },
  { index: 20, id: 'tuat',   nameVi: 'Tuất', hanZi: '戌', palace: 6, yuanLong: 'dia',   isYang: false, elementVi: 'Thổ' },
  { index: 21, id: 'can-nw', nameVi: 'Càn',  hanZi: '乾', palace: 6, yuanLong: 'thien', isYang: true,  elementVi: 'Kim' },
  { index: 22, id: 'hoi',    nameVi: 'Hợi',  hanZi: '亥', palace: 6, yuanLong: 'nhan',  isYang: true,  elementVi: 'Thủy' },
  { index: 23, id: 'nham',   nameVi: 'Nhâm', hanZi: '壬', palace: 1, yuanLong: 'dia',   isYang: true,  elementVi: 'Thủy' },
];

interface BatDuNienMeta {
  readonly id: BatDuNienId;
  readonly nameVi: string;
  readonly classicalStarVi: string;
  readonly elementVi: string;
  readonly isAuspicious: boolean;
  readonly polarityVi: string;
  readonly rank: number;
}

const BAT_DU_NIEN_BY_XOR: readonly BatDuNienMeta[] = [
  { id: 'phuc-vi',    nameVi: 'Phục Vị',    classicalStarVi: 'Tả Phụ',     elementVi: 'Mộc',  isAuspicious: true,  polarityVi: 'Cát',  rank: 4 }, // 0b000
  { id: 'hoa-hai',    nameVi: 'Họa Hại',    classicalStarVi: 'Lộc Tồn',    elementVi: 'Thổ',  isAuspicious: false, polarityVi: 'Hung', rank: 5 }, // 0b001
  { id: 'tuyet-menh', nameVi: 'Tuyệt Mệnh', classicalStarVi: 'Phá Quân',   elementVi: 'Kim',  isAuspicious: false, polarityVi: 'Hung', rank: 8 }, // 0b010
  { id: 'thien-y',    nameVi: 'Thiên Y',    classicalStarVi: 'Cự Môn',     elementVi: 'Thổ',  isAuspicious: true,  polarityVi: 'Cát',  rank: 2 }, // 0b011
  { id: 'sinh-khi',   nameVi: 'Sinh Khí',   classicalStarVi: 'Tham Lang',  elementVi: 'Mộc',  isAuspicious: true,  polarityVi: 'Cát',  rank: 1 }, // 0b100
  { id: 'luc-sat',    nameVi: 'Lục Sát',    classicalStarVi: 'Văn Khúc',   elementVi: 'Thủy', isAuspicious: false, polarityVi: 'Hung', rank: 6 }, // 0b101
  { id: 'ngu-quy',    nameVi: 'Ngũ Quỷ',    classicalStarVi: 'Liêm Trinh', elementVi: 'Hỏa',  isAuspicious: false, polarityVi: 'Hung', rank: 7 }, // 0b110
  { id: 'dien-nien',  nameVi: 'Diên Niên',  classicalStarVi: 'Vũ Khúc',    elementVi: 'Kim',  isAuspicious: true,  polarityVi: 'Cát',  rank: 3 }, // 0b111
];

const YUAN_LONG_VI: Record<YuanLong, string> = {
  dia: 'Địa Nguyên Long',
  thien: 'Thiên Nguyên Long',
  nhan: 'Nhân Nguyên Long',
};

const VOID_KIND_VI: Record<VoidBoundaryKind, string> = {
  none: 'Chính Hướng (Hạ Quái)',
  'tieu-khong-vong': 'Tiểu Không Vong',
  'dai-khong-vong': 'Đại Không Vong',
};

const YUAN_CYCLE_VI: Record<YuanCycle, string> = {
  upper: 'Thượng Nguyên',
  middle: 'Trung Nguyên',
  lower: 'Hạ Nguyên',
};

const STRUCTURE_VI: Record<ChartStructureKind, string> = {
  'vuong-son-vuong-huong': 'Vượng Sơn Vượng Hướng',
  'thuong-son-ha-thuy': 'Thượng Sơn Hạ Thủy',
  'song-tinh-dao-huong': 'Song Tinh Đáo Hướng',
  'song-tinh-dao-toa': 'Song Tinh Đáo Tọa',
};

const VERDICT_VI: Record<CompatibilityVerdict, string> = {
  'full-match': 'Tọa Hướng Song Cát',
  'facing-match-only': 'Hợp Hướng Không Hợp Tọa',
  'sitting-match-only': 'Hợp Tọa Không Hợp Hướng',
  mismatch: 'Tọa Hướng Đều Không Hợp Mệnh',
};

export interface FengshuiInput {
  facingAzimuthDeg: number;
  constructionYear: number;
  targetYear?: number;
  birthYear?: number;
  gender?: Gender;
}

export interface MountainSectorIR {
  index: number;
  id: string;
  nameVi: string;
  hanZi: string;
  palace: number;
  trigramVi: string;
  directionVi: string;
  elementVi: string;
  yuanLong: YuanLong;
  yuanLongVi: string;
  isYang: boolean;
  polarity: Polarity;
  centerDeg: number;
  startDeg: number;
  endDeg: number;
}

export interface CompassResolutionIR {
  facingAzimuthDeg: number;
  sittingAzimuthDeg: number;
  sitting: MountainSectorIR;
  facing: MountainSectorIR;
  axisLabelVi: string;
  voidKind: VoidBoundaryKind;
  voidKindVi: string;
  isBoundaryAmbiguous: boolean;
  distanceToMountainBoundaryDeg: number;
  distanceToTrigramBoundaryDeg: number;
}

export interface FlyingStarPeriodIR {
  constructionYear: number;
  period: number;
  periodStarVi: string;
  periodElementVi: string;
  yuan: YuanCycle;
  yuanVi: string;
  startYear: number;
  endYear: number;
}

export interface FlyingStarPalaceIR {
  palace: number;
  trigramVi: string;
  directionVi: string;
  elementVi: string;
  baseStar: number;
  baseStarVi: string;
  mountainStar: number;
  mountainStarVi: string;
  facingStar: number;
  facingStarVi: string;
  annualStar: number;
  annualStarVi: string;
  isSittingPalace: boolean;
  isFacingPalace: boolean;
  isMountainPeriodStar: boolean;
  isFacingPeriodStar: boolean;
  mountainBaseSumTen: boolean;
  facingBaseSumTen: boolean;
}

export interface SpecialFormationsIR {
  toanBanHopThapSon: boolean;
  toanBanHopThapHuong: boolean;
  phucNgamSon: boolean;
  phucNgamHuong: boolean;
  phanNgamSon: boolean;
  phanNgamHuong: boolean;
  phuMauTamBanQuai: boolean;
  lienChauTamBanQuai: boolean;
}

export interface AnnualFlyingStarIR {
  targetYear: number;
  centerStar: number;
  centerStarVi: string;
  centerStarFullVi: string;
  centerStarElementVi: string;
  nguHoangPalace: number;
  nhiHacPalace: number;
}

export interface FlyingStarChartIR {
  period: FlyingStarPeriodIR;
  mountainCenterStar: number;
  mountainFlightForward: boolean;
  facingCenterStar: number;
  facingFlightForward: boolean;
  structure: ChartStructureKind;
  structureVi: string;
  specialFormations: SpecialFormationsIR;
  annual: AnnualFlyingStarIR;
  palaces: FlyingStarPalaceIR[];
}

export interface BatTrachSectorIR {
  palace: number;
  trigramVi: string;
  directionVi: string;
  starId: BatDuNienId;
  starVi: string;
  classicalStarVi: string;
  elementVi: string;
  isAuspicious: boolean;
  polarityVi: string;
  rank: number;
}

export interface HouseCompatibilityIR {
  houseSittingPalace: number;
  houseTrigramVi: string;
  houseGroup: LifeGroup;
  houseGroupVi: string;
  sameGroup: boolean;
  sittingStarId: BatDuNienId;
  sittingStarVi: string;
  sittingIsAuspicious: boolean;
  facingPalace: number;
  facingDirectionVi: string;
  facingStarId: BatDuNienId;
  facingStarVi: string;
  facingIsAuspicious: boolean;
  verdict: CompatibilityVerdict;
  verdictVi: string;
}

export interface BatTrachIR {
  birthYear: number;
  gender: Gender;
  rawKua: number;
  kuaNumber: number;
  kuaFiveMapped: boolean;
  trigramVi: string;
  elementVi: string;
  group: LifeGroup;
  groupVi: string;
  sectors: BatTrachSectorIR[];
  auspiciousDirectionsVi: string[];
  inauspiciousDirectionsVi: string[];
  houseCompatibility: HouseCompatibilityIR;
}

export interface FengshuiChartIR {
  schemaVersion: string;
  method: string;
  compass: CompassResolutionIR;
  flyingStars: FlyingStarChartIR;
  batTrach: BatTrachIR | null;
  digest: string;
}

function wrapStar(n: number): number {
  return floorMod(n - 1, 9) + 1;
}

function ticksToDeg(ticks: number): number {
  return ticks === 0 ? 0 : ticks / 10_000;
}

function azimuthToTicks(deg: number): number {
  if (!Number.isFinite(deg)) {
    throw new RangeError(`Azimuth must be a finite number, got ${deg}`);
  }
  let norm = ((deg % 360) + 360) % 360;
  if (norm >= 360 || norm === 0) {
    norm = 0;
  }
  let ticks = Math.floor(norm * 10_000 + 0.5);
  if (ticks >= FULL_CIRCLE_TICKS || ticks <= 0) {
    ticks = 0;
  }
  return ticks;
}

function buildMountainSector(spec: MountainSpec): MountainSectorIR {
  const [trigramVi, directionVi] = PALACE_META[spec.palace - 1]!;
  const centerDeg = spec.index * 15;
  const startDeg = spec.index === 0 ? 352.5 : centerDeg - 7.5;
  const endDeg = centerDeg + 7.5;
  return {
    index: spec.index,
    id: spec.id,
    nameVi: spec.nameVi,
    hanZi: spec.hanZi,
    palace: spec.palace,
    trigramVi,
    directionVi,
    elementVi: spec.elementVi,
    yuanLong: spec.yuanLong,
    yuanLongVi: YUAN_LONG_VI[spec.yuanLong],
    isYang: spec.isYang,
    polarity: spec.isYang ? 'yang' : 'yin',
    centerDeg,
    startDeg,
    endDeg,
  };
}

/**
 * Map a facing compass azimuth (degrees) into the 24 Mountains, opposite Sitting Mountain,
 * and Đại/Tiểu Không Vong boundary ambiguity (±1.5°).
 */
export function resolveMountainFromAzimuth(facingAzimuthDeg: number): CompassResolutionIR {
  const facingTicks = azimuthToTicks(facingAzimuthDeg);
  const sittingTicks = (facingTicks + HALF_CIRCLE_TICKS) % FULL_CIRCLE_TICKS;

  const shiftedTicks = (facingTicks + HALF_MOUNTAIN_TICKS) % FULL_CIRCLE_TICKS;
  const facingIdx = Math.floor(shiftedTicks / MOUNTAIN_TICKS);
  const sittingIdx = (facingIdx + 12) % 24;

  const facingSpec = TWENTY_FOUR_MOUNTAINS[facingIdx]!;
  const sittingSpec = TWENTY_FOUR_MOUNTAINS[sittingIdx]!;

  const offsetTicks = shiftedTicks % MOUNTAIN_TICKS;
  const distLowTicks = offsetTicks;
  const distHighTicks = MOUNTAIN_TICKS - offsetTicks;
  const distMountainTicks = Math.min(distLowTicks, distHighTicks);

  let distTrigramTicks: number;
  if (facingSpec.yuanLong === 'dia') {
    distTrigramTicks = distLowTicks;
  } else if (facingSpec.yuanLong === 'nhan') {
    distTrigramTicks = distHighTicks;
  } else {
    distTrigramTicks = MOUNTAIN_TICKS + distMountainTicks;
  }

  let voidKind: VoidBoundaryKind;
  if (distTrigramTicks <= VOID_THRESHOLD_TICKS) {
    voidKind = 'dai-khong-vong';
  } else if (distMountainTicks <= VOID_THRESHOLD_TICKS) {
    voidKind = 'tieu-khong-vong';
  } else {
    voidKind = 'none';
  }

  const sitting = buildMountainSector(sittingSpec);
  const facing = buildMountainSector(facingSpec);

  return {
    facingAzimuthDeg: ticksToDeg(facingTicks),
    sittingAzimuthDeg: ticksToDeg(sittingTicks),
    sitting,
    facing,
    axisLabelVi: `Tọa ${sitting.nameVi} Hướng ${facing.nameVi}`,
    voidKind,
    voidKindVi: VOID_KIND_VI[voidKind],
    isBoundaryAmbiguous: voidKind !== 'none',
    distanceToMountainBoundaryDeg: ticksToDeg(distMountainTicks),
    distanceToTrigramBoundaryDeg: ticksToDeg(distTrigramTicks),
  };
}

/**
 * Map construction/renovation year to Tam Nguyên Cửu Vận Period (1..9).
 * Anchored on 1864 = Thượng Nguyên Vận 1 (Giáp Tý), 20 years per Period.
 */
export function computePeriodFromYear(constructionYear: number): FlyingStarPeriodIR {
  const offset = floorDiv(constructionYear - 1864, 20);
  const period = floorMod(offset, 9) + 1;
  const startYear = 1864 + offset * 20;
  const endYear = startYear + 19;
  const yuan: YuanCycle = period <= 3 ? 'upper' : period <= 6 ? 'middle' : 'lower';
  const [periodStarVi, , periodElementVi] = FLYING_STAR_META[period - 1]!;

  return {
    constructionYear,
    period,
    periodStarVi,
    periodElementVi,
    yuan,
    yuanVi: YUAN_CYCLE_VI[yuan],
    startYear,
    endYear,
  };
}

/**
 * Fly a star `centerStar` (1..9) from Center Palace 5 across all 9 Lo Shu palaces (1..9)
 * along the classical path 5 -> 6 -> 7 -> 8 -> 9 -> 1 -> 2 -> 3 -> 4.
 * Returns a 9-element array indexed by `palace - 1`.
 */
export function flyStarGrid(centerStar: number, forward: boolean): number[] {
  const grid = new Array<number>(9);
  for (let p = 1; p <= 9; p++) {
    const step = (p + 4) % 9;
    grid[p - 1] = forward ? wrapStar(centerStar + step) : wrapStar(centerStar - step);
  }
  return grid;
}

/**
 * Determine Huyền Không Yang/Yin flight direction (`true` = forward / Yang, `false` = backward / Yin)
 * for a star entering Center 5 under a given Yuan Long.
 */
export function starYuanLongIsYang(
  star: number,
  yuanLong: YuanLong,
  fallbackMountainIsYang: boolean,
): boolean {
  if (star === 5) {
    return fallbackMountainIsYang;
  }
  const isOdd = star % 2 === 1;
  return yuanLong === 'dia' ? isOdd : !isOdd;
}

/**
 * Compute Lưu Niên Phi Tinh (Annual Flying Star) for `targetYear`.
 * Classical table: 2020=7, 2021=6, 2022=5, 2023=4, 2024=3, 2025=2, 2026=1, 2027=9.
 */
export function computeAnnualFlyingStar(targetYear: number): AnnualFlyingStarIR {
  const centerStar = floorMod(2026 - targetYear, 9) + 1;
  const annualGrid = flyStarGrid(centerStar, true);
  let nguHoangPalace = 5;
  let nhiHacPalace = 5;
  for (let idx = 0; idx < 9; idx++) {
    if (annualGrid[idx] === 5) nguHoangPalace = idx + 1;
    if (annualGrid[idx] === 2) nhiHacPalace = idx + 1;
  }
  const [centerStarVi, centerStarFullVi, centerStarElementVi] = FLYING_STAR_META[centerStar - 1]!;
  return {
    targetYear,
    centerStar,
    centerStarVi,
    centerStarFullVi,
    centerStarElementVi,
    nguHoangPalace,
    nhiHacPalace,
  };
}

function isPhuMauTrio(a: number, b: number, c: number): boolean {
  const s = [a, b, c].sort((x, y) => x - y);
  return (
    (s[0] === 1 && s[1] === 4 && s[2] === 7) ||
    (s[0] === 2 && s[1] === 5 && s[2] === 8) ||
    (s[0] === 3 && s[1] === 6 && s[2] === 9)
  );
}

function isLienChauTrio(a: number, b: number, c: number): boolean {
  const s = [a, b, c].sort((x, y) => x - y);
  if (s[1]! - s[0]! === 1 && s[2]! - s[1]! === 1) return true;
  return (
    (s[0] === 1 && s[1] === 8 && s[2] === 9) ||
    (s[0] === 1 && s[1] === 2 && s[2] === 9)
  );
}

/**
 * Compute universal Bát Trạch Quái Mệnh (Kua number 1..9) for any Gregorian birth year.
 * Maps raw Kua 5 -> 2 (Khôn) for male and 5 -> 8 (Cấn) for female.
 */
export function computeKuaNumber(
  birthYear: number,
  gender: Gender,
): { rawKua: number; kuaNumber: number; kuaFiveMapped: boolean } {
  const rawKua =
    gender === 'male' ? floorMod(10 - birthYear, 9) + 1 : floorMod(birthYear + 3, 9) + 1;
  const kuaFiveMapped = rawKua === 5;
  const kuaNumber = kuaFiveMapped ? (gender === 'male' ? 2 : 8) : rawKua;
  return { rawKua, kuaNumber, kuaFiveMapped };
}

/** Classify a Lo Shu outer trigram (1,2,3,4,6,7,8,9) into East (1,3,4,9) vs West (2,6,7,8). */
export function palaceLifeGroup(palace: number): LifeGroup {
  return palace === 1 || palace === 3 || palace === 4 || palace === 9 ? 'east' : 'west';
}

/** Compute Bát Du Niên star between two outer Lo Shu palaces (1..9, excluding 5). */
export function computeBatDuNien(kua: number, targetPalace: number): BatDuNienId {
  if (kua < 1 || kua > 9 || kua === 5) {
    throw new RangeError(`Invalid Kua number: ${kua}`);
  }
  if (targetPalace < 1 || targetPalace > 9 || targetPalace === 5) {
    throw new RangeError(`Invalid target palace: ${targetPalace}`);
  }
  const mask = PALACE_TRIGRAM_BITS[kua - 1]! ^ PALACE_TRIGRAM_BITS[targetPalace - 1]!;
  return BAT_DU_NIEN_BY_XOR[mask]!.id;
}

function lookupBatDuNienMeta(kua: number, targetPalace: number): BatDuNienMeta {
  const mask = PALACE_TRIGRAM_BITS[kua - 1]! ^ PALACE_TRIGRAM_BITS[targetPalace - 1]!;
  return BAT_DU_NIEN_BY_XOR[mask]!;
}

/** Compute full Bát Trạch (Eight Mansions) profile and house-to-person compatibility. */
export function computeBatTrach(
  birthYear: number,
  gender: Gender,
  sittingPalace: number,
  facingPalace: number,
): BatTrachIR {
  if (sittingPalace < 1 || sittingPalace > 9 || sittingPalace === 5) {
    throw new RangeError(`Invalid sitting palace: ${sittingPalace}`);
  }
  if (facingPalace < 1 || facingPalace > 9 || facingPalace === 5) {
    throw new RangeError(`Invalid facing palace: ${facingPalace}`);
  }

  const { rawKua, kuaNumber, kuaFiveMapped } = computeKuaNumber(birthYear, gender);
  const [trigramVi, , elementVi] = PALACE_META[kuaNumber - 1]!;
  const group = palaceLifeGroup(kuaNumber);

  const sectors: BatTrachSectorIR[] = FENGSHUI_OUTER_RING.map((palace) => {
    const [pTrigramVi, pDirectionVi] = PALACE_META[palace - 1]!;
    const meta = lookupBatDuNienMeta(kuaNumber, palace);
    return {
      palace,
      trigramVi: pTrigramVi,
      directionVi: pDirectionVi,
      starId: meta.id,
      starVi: meta.nameVi,
      classicalStarVi: meta.classicalStarVi,
      elementVi: meta.elementVi,
      isAuspicious: meta.isAuspicious,
      polarityVi: meta.polarityVi,
      rank: meta.rank,
    };
  });

  const auspiciousDirectionsVi = sectors
    .filter((s) => s.isAuspicious)
    .sort((a, b) => a.rank - b.rank)
    .map((s) => s.directionVi);

  const inauspiciousDirectionsVi = sectors
    .filter((s) => !s.isAuspicious)
    .sort((a, b) => a.rank - b.rank)
    .map((s) => s.directionVi);

  const [sitTrigram] = PALACE_META[sittingPalace - 1]!;
  const [, faceDir] = PALACE_META[facingPalace - 1]!;
  const houseGroup = palaceLifeGroup(sittingPalace);
  const sittingMeta = lookupBatDuNienMeta(kuaNumber, sittingPalace);
  const facingMeta = lookupBatDuNienMeta(kuaNumber, facingPalace);

  let verdict: CompatibilityVerdict;
  if (sittingMeta.isAuspicious && facingMeta.isAuspicious) {
    verdict = 'full-match';
  } else if (!sittingMeta.isAuspicious && facingMeta.isAuspicious) {
    verdict = 'facing-match-only';
  } else if (sittingMeta.isAuspicious && !facingMeta.isAuspicious) {
    verdict = 'sitting-match-only';
  } else {
    verdict = 'mismatch';
  }

  return {
    birthYear,
    gender,
    rawKua,
    kuaNumber,
    kuaFiveMapped,
    trigramVi,
    elementVi,
    group,
    groupVi: group === 'east' ? 'Đông Tứ Mệnh' : 'Tây Tứ Mệnh',
    sectors,
    auspiciousDirectionsVi,
    inauspiciousDirectionsVi,
    houseCompatibility: {
      houseSittingPalace: sittingPalace,
      houseTrigramVi: `${sitTrigram} Trạch`,
      houseGroup,
      houseGroupVi: houseGroup === 'east' ? 'Đông Tứ Trạch' : 'Tây Tứ Trạch',
      sameGroup: group === houseGroup,
      sittingStarId: sittingMeta.id,
      sittingStarVi: sittingMeta.nameVi,
      sittingIsAuspicious: sittingMeta.isAuspicious,
      facingPalace,
      facingDirectionVi: faceDir,
      facingStarId: facingMeta.id,
      facingStarVi: facingMeta.nameVi,
      facingIsAuspicious: facingMeta.isAuspicious,
      verdict,
      verdictVi: VERDICT_VI[verdict],
    },
  };
}

/**
 * Cast a complete deterministic Huyền Không Phi Tinh × Bát Trạch chart with RFC 8785 SHA-256 digest.
 */
export function castFengshuiChart(input: FengshuiInput): FengshuiChartIR {
  const hasBirthYear = input.birthYear !== undefined;
  const hasGender = input.gender !== undefined;
  if (hasBirthYear !== hasGender) {
    throw new RangeError('birthYear and gender must either both be provided or both be omitted');
  }

  const compass = resolveMountainFromAzimuth(input.facingAzimuthDeg);
  const periodIr = computePeriodFromYear(input.constructionYear);
  const period = periodIr.period;
  const targetYear = input.targetYear ?? input.constructionYear;

  const baseGrid = flyStarGrid(period, true);
  const sittingPalace = compass.sitting.palace;
  const facingPalace = compass.facing.palace;

  const mountainCenterStar = baseGrid[sittingPalace - 1]!;
  const facingCenterStar = baseGrid[facingPalace - 1]!;

  const mountainFlightForward = starYuanLongIsYang(
    mountainCenterStar,
    compass.sitting.yuanLong,
    compass.sitting.isYang,
  );
  const facingFlightForward = starYuanLongIsYang(
    facingCenterStar,
    compass.facing.yuanLong,
    compass.facing.isYang,
  );

  const mountainGrid = flyStarGrid(mountainCenterStar, mountainFlightForward);
  const facingGrid = flyStarGrid(facingCenterStar, facingFlightForward);

  const annual = computeAnnualFlyingStar(targetYear);
  const annualGrid = flyStarGrid(annual.centerStar, true);

  const mAtSit = mountainGrid[sittingPalace - 1]!;
  const mAtFace = mountainGrid[facingPalace - 1]!;
  const fAtSit = facingGrid[sittingPalace - 1]!;
  const fAtFace = facingGrid[facingPalace - 1]!;

  let structure: ChartStructureKind;
  if (mAtSit === period && fAtFace === period) {
    structure = 'vuong-son-vuong-huong';
  } else if (mAtFace === period && fAtSit === period) {
    structure = 'thuong-son-ha-thuy';
  } else if (mAtFace === period && fAtFace === period) {
    structure = 'song-tinh-dao-huong';
  } else {
    structure = 'song-tinh-dao-toa';
  }

  const palaces: FlyingStarPalaceIR[] = [];
  let allMSumTen = true;
  let allFSumTen = true;
  let allPhuMau = true;
  let allLienChau = true;

  for (let idx = 0; idx < 9; idx++) {
    const palaceNum = idx + 1;
    const [trigramVi, directionVi, elementVi] = PALACE_META[idx]!;
    const b = baseGrid[idx]!;
    const m = mountainGrid[idx]!;
    const f = facingGrid[idx]!;
    const a = annualGrid[idx]!;
    const mSumTen = m + b === 10;
    const fSumTen = f + b === 10;

    if (!mSumTen) allMSumTen = false;
    if (!fSumTen) allFSumTen = false;
    if (!isPhuMauTrio(m, f, b)) allPhuMau = false;
    if (!isLienChauTrio(m, f, b)) allLienChau = false;

    palaces.push({
      palace: palaceNum,
      trigramVi,
      directionVi,
      elementVi,
      baseStar: b,
      baseStarVi: FLYING_STAR_META[b - 1]![0],
      mountainStar: m,
      mountainStarVi: FLYING_STAR_META[m - 1]![0],
      facingStar: f,
      facingStarVi: FLYING_STAR_META[f - 1]![0],
      annualStar: a,
      annualStarVi: FLYING_STAR_META[a - 1]![0],
      isSittingPalace: palaceNum === sittingPalace,
      isFacingPalace: palaceNum === facingPalace,
      isMountainPeriodStar: m === period,
      isFacingPeriodStar: f === period,
      mountainBaseSumTen: mSumTen,
      facingBaseSumTen: fSumTen,
    });
  }

  const flyingStars: FlyingStarChartIR = {
    period: periodIr,
    mountainCenterStar,
    mountainFlightForward,
    facingCenterStar,
    facingFlightForward,
    structure,
    structureVi: STRUCTURE_VI[structure],
    specialFormations: {
      toanBanHopThapSon: allMSumTen,
      toanBanHopThapHuong: allFSumTen,
      phucNgamSon: mountainCenterStar === 5 && mountainFlightForward,
      phucNgamHuong: facingCenterStar === 5 && facingFlightForward,
      phanNgamSon: mountainCenterStar === 5 && !mountainFlightForward,
      phanNgamHuong: facingCenterStar === 5 && !facingFlightForward,
      phuMauTamBanQuai: allPhuMau,
      lienChauTamBanQuai: allLienChau,
    },
    annual,
    palaces,
  };

  const batTrach =
    input.birthYear !== undefined && input.gender !== undefined
      ? computeBatTrach(input.birthYear, input.gender, sittingPalace, facingPalace)
      : null;

  const payload = {
    schemaVersion: '1.0.0',
    method: 'xuankong_battrach',
    compass,
    flyingStars,
    batTrach,
  };

  const digest = sha256Canonical(payload);

  return {
    ...payload,
    digest,
  };
}
