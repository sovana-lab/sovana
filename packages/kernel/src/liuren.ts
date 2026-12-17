import {
  BRANCHES_VI,
  STEMS_VI,
  floorMod,
  sha256Canonical,
  type NormalizedBirthTemporal,
} from 'sovana-geo-time';
import { ELEMENTS_VI } from './bazi.js';
import { sexagenaryIndex } from './ziwei.js';

/**
 * Thập Can Ký Cung (Stem-to-Branch Palace Mapping), indexed by dayStem (0=Giáp..9=Quý).
 * Giáp->Dần(2), Ất->Thìn(4), Bính->Tỵ(5), Đinh->Mùi(7), Mậu->Tỵ(5),
 * Kỷ->Mùi(7), Canh->Thân(8), Tân->Tuất(10), Nhâm->Hợi(11), Quý->Sửu(1).
 */
export const LIUREN_KY_CUNG = [2, 4, 5, 7, 5, 7, 8, 10, 11, 1] as const;

/** Earthly branch Five Elements (0=Mộc, 1=Hỏa, 2=Thổ, 3=Kim, 4=Thủy), indexed 0..11. */
const BRANCH_ELEMENTS = [4, 2, 0, 0, 2, 1, 1, 2, 3, 3, 2, 4] as const;

/** 12 Nguyệt Tướng (Monthly Generals) indexed by Earthly Branch 0=Tý..11=Hợi. */
export const LIUREN_MONTH_GENERALS = [
  'Thần Hậu',    // 0: Tý (Đại Hàn 300°..Vũ Thủy 330°)
  'Đại Cát',     // 1: Sửu (Đông Chí 270°..Đại Hàn 300°)
  'Công Tào',    // 2: Dần (Tiểu Tuyết 240°..Đông Chí 270°)
  'Thái Xung',   // 3: Mão (Sương Giáng 210°..Tiểu Tuyết 240°)
  'Thiên Cương', // 4: Thìn (Thu Phân 180°..Sương Giáng 210°)
  'Thái Ất',     // 5: Tỵ (Xử Thử 150°..Thu Phân 180°)
  'Thắng Quang', // 6: Ngọ (Đại Thử 120°..Xử Thử 150°)
  'Tiểu Cát',    // 7: Mùi (Hạ Chí 90°..Đại Thử 120°)
  'Truyền Tống', // 8: Thân (Tiểu Mãn 60°..Hạ Chí 90°)
  'Tòng Khôi',   // 9: Dậu (Cốc Vũ 30°..Tiểu Mãn 60°)
  'Hà Khôi',     // 10: Tuất (Xuân Phân 0°..Cốc Vũ 30°)
  'Đăng Minh',   // 11: Hợi (Vũ Thủy 330°..Xuân Phân 0°)
] as const;

/** 12 Thiên Tướng (12 Celestial Generals) in canonical order: [id, viName, elementIndex]. */
export const LIUREN_TWELVE_GENERALS: ReadonlyArray<readonly [string, string, number]> = [
  ['quy-nhan', 'Quý Nhân', 2],       // 0: Thổ
  ['dang-xa', 'Đằng Xà', 1],         // 1: Hỏa
  ['chu-tuoc', 'Chu Tước', 1],       // 2: Hỏa
  ['luc-hop', 'Lục Hợp', 0],         // 3: Mộc
  ['cau-tran', 'Câu Trận', 2],       // 4: Thổ
  ['thanh-long', 'Thanh Long', 0],   // 5: Mộc
  ['thien-khong', 'Thiên Không', 2], // 6: Thổ
  ['bach-ho', 'Bạch Hổ', 3],         // 7: Kim
  ['thai-thuong', 'Thái Thường', 2], // 8: Thổ
  ['huyen-vu', 'Huyền Vũ', 4],       // 9: Thủy
  ['thai-am', 'Thái Âm', 3],         // 10: Kim
  ['thien-hau', 'Thiên Hậu', 4],     // 11: Thủy
];

/** Classical Quý Nhân lookup by dayStem: [daytimeBranch, nighttimeBranch]. */
const QUY_NHAN_TABLE: ReadonlyArray<readonly [number, number]> = [
  [1, 7],  // 0: Giáp -> Sửu / Mùi
  [0, 8],  // 1: Ất   -> Tý / Thân
  [11, 9], // 2: Bính -> Hợi / Dậu
  [11, 9], // 3: Đinh -> Hợi / Dậu
  [1, 7],  // 4: Mậu  -> Sửu / Mùi
  [0, 8],  // 5: Kỷ   -> Tý / Thân
  [1, 7],  // 6: Canh -> Sửu / Mùi
  [6, 2],  // 7: Tân  -> Ngọ / Dần
  [3, 5],  // 8: Nhâm -> Mão / Tỵ
  [3, 5],  // 9: Quý  -> Mão / Tỵ
];

/** Classical Six Xun (Lục Giáp): [xunNameVi, startBranch, [void0, void1]]. */
const SIX_XUN: ReadonlyArray<readonly [string, number, readonly [number, number]]> = [
  ['Giáp Tý', 0, [10, 11]],
  ['Giáp Tuất', 10, [8, 9]],
  ['Giáp Thân', 8, [6, 7]],
  ['Giáp Ngọ', 6, [4, 5]],
  ['Giáp Thìn', 4, [2, 3]],
  ['Giáp Dần', 2, [0, 1]],
];

/** Six Relatives (Lục Thân) indexed by (targetElement + 5 - dayStemElement) % 5. */
const SIX_RELATIVES: ReadonlyArray<readonly [string, string]> = [
  ['huynh-de', 'Huynh Đệ'],
  ['tu-ton', 'Tử Tôn'],
  ['the-tai', 'Thê Tài'],
  ['quan-quy', 'Quan Quỷ'],
  ['phu-mau', 'Phụ Mẫu'],
];

/** Classical Địa Chi Tương Hình (Three Punishments & Self-Punishments). */
const HINH_TABLE = [3, 10, 5, 0, 4, 8, 6, 1, 2, 9, 7, 11] as const;

export type LiurenTongMonId =
  | 'tac_khac'
  | 'ty_dung'
  | 'thiep_hai'
  | 'dao_khac'
  | 'mao_tinh'
  | 'biet_trach'
  | 'bat_chuyen'
  | 'phuc_ngam'
  | 'phan_ngam';

export type LiurenSubTypeId =
  | 'trung_tham'
  | 'nguyen_thu'
  | 'tri_nhat'
  | 'thiep_hai'
  | 'kien_co'
  | 'sat_vi'
  | 'phuc_quy'
  | 'hao_shi'
  | 'dan_xa'
  | 'ho_thi'
  | 'dong_xa'
  | 'biet_trach_duong'
  | 'biet_trach_am'
  | 'bat_chuyen_duong'
  | 'bat_chuyen_am'
  | 'bat_ngu'
  | 'tu_nham'
  | 'do_truyen'
  | 'vo_y'
  | 'tinh_lan';

export type LiurenLessonRelation =
  | 'ha_tac_thuong'
  | 'thuong_khac_ha'
  | 'sinh_xuat'
  | 'sinh_nhap'
  | 'ty_hoa';

export interface LiurenDirectInput {
  dayStem: number;
  dayBranch: number;
  monthGeneral: number;
  hourBranch: number;
  isDaytime: boolean;
}

export interface LiurenMonthGeneralIR {
  branchIndex: number;
  branchVi: string;
  nameVi: string;
  elementVi: string;
}

export interface LiurenPalaceIR {
  earthBranchIndex: number;
  earthBranchVi: string;
  earthElementVi: string;
  heavenBranchIndex: number;
  heavenBranchVi: string;
  heavenElementVi: string;
  generalId: string;
  generalVi: string;
  generalElementVi: string;
  isEarthTuanKhong: boolean;
  isHeavenTuanKhong: boolean;
}

export interface LiurenLessonIR {
  lessonIndex: number;
  roleId: string;
  roleVi: string;
  bottomKind: 'stem' | 'branch';
  bottomIndex: number;
  bottomVi: string;
  bottomElementVi: string;
  bottomPalaceBranchIndex: number;
  topBranchIndex: number;
  topBranchVi: string;
  topElementVi: string;
  topGeneralId: string;
  topGeneralVi: string;
  relation: LiurenLessonRelation;
}

export interface LiurenTransmissionStepIR {
  step: 1 | 2 | 3;
  roleId: 'so_truyen' | 'trung_truyen' | 'mat_truyen';
  roleVi: 'Sơ Truyền' | 'Trung Truyền' | 'Mạt Truyền';
  branchIndex: number;
  branchVi: string;
  elementVi: string;
  generalId: string;
  generalVi: string;
  relativeId: string;
  relativeVi: string;
  donCanIndex: number | null;
  donCanVi: string | null;
  isTuanKhong: boolean;
}

export interface LiurenTamTruyenIR {
  tongMon: LiurenTongMonId;
  tongMonVi: string;
  subType: LiurenSubTypeId;
  subTypeVi: string;
  steps: [LiurenTransmissionStepIR, LiurenTransmissionStepIR, LiurenTransmissionStepIR];
}

export interface LiurenQuyNhanIR {
  isDaytime: boolean;
  heavenBranchIndex: number;
  heavenBranchVi: string;
  earthBranchIndex: number;
  earthBranchVi: string;
  isForward: boolean;
  directionVi: 'Thuận' | 'Nghịch';
}

export interface LiurenTuanKhongIR {
  xunIndex: number;
  xunNameVi: string;
  branches: [number, number];
  branchesVi: [string, string];
}

export interface LiurenChartIR {
  schemaVersion: string;
  method: string;
  isoWallClock: string | null;
  solarTermIndex: number | null;
  solarTermVi: string | null;
  dayStemIndex: number;
  dayStemVi: string;
  dayBranchIndex: number;
  dayBranchVi: string;
  dayPillarVi: string;
  daySexagenaryIndex: number;
  dayKyCungBranchIndex: number;
  dayKyCungBranchVi: string;
  hourBranchIndex: number;
  hourBranchVi: string;
  isDaytime: boolean;
  monthGeneral: LiurenMonthGeneralIR;
  plateOffset: number;
  isPhucNgam: boolean;
  isPhanNgam: boolean;
  distinctLessonCount: number;
  quyNhan: LiurenQuyNhanIR;
  tuanKhong: LiurenTuanKhongIR;
  dichMaBranchIndex: number;
  dichMaBranchVi: string;
  tuKhoa: LiurenLessonIR[];
  tamTruyen: LiurenTamTruyenIR;
  palaces: LiurenPalaceIR[];
  digest: string;
}

/** Map solar ecliptic longitude in degrees (0° = Xuân Phân, 330° = Vũ Thủy) to Nguyệt Tướng branch (0..11). */
export function monthGeneralFromSolarLongitude(lonDeg: number): number {
  const norm = ((lonDeg % 360) + 360) % 360;
  const z = Math.floor(norm / 30) % 12;
  return (22 - z) % 12;
}

/** Map sovana-geo-time solar term index (0=Xuân Phân..23=Kinh Trập) to Nguyệt Tướng branch (0..11). */
export function monthGeneralFromSolarTerm(termIndex: number): number {
  const z = Math.floor(floorMod(termIndex, 24) / 2);
  return (22 - z) % 12;
}

/** Map Heavenly Stem (0=Giáp..9=Quý) to its Ký Cung Earthly Branch (0=Tý..11=Hợi). */
export function kyCung(stemIndex: number): number {
  return LIUREN_KY_CUNG[floorMod(stemIndex, 10)]!;
}

/** Classical Quý Nhân lookup by dayStem (0..9) and isDaytime. */
export function quyNhanBranch(dayStem: number, isDaytime: boolean): number {
  const pair = QUY_NHAN_TABLE[floorMod(dayStem, 10)]!;
  return isDaytime ? pair[0] : pair[1];
}

/** Classical Daytime (Trú: Mão..Thân) vs Nighttime (Dạ: Dậu..Dần) determination from hourBranch. */
export function isDaytimeHourBranch(hourBranch: number): boolean {
  const b = floorMod(hourBranch, 12);
  return b >= 3 && b <= 8;
}

/** Compute Dịch Mã (Post Horse) Earthly Branch from a branch (0..11). */
export function dichMaBranch(branch: number): number {
  switch (floorMod(branch, 12)) {
    case 8:
    case 0:
    case 4:
      return 2; // Thân Tý Thìn -> Dần
    case 2:
    case 6:
    case 10:
      return 8; // Dần Ngọ Tuất -> Thân
    case 5:
    case 9:
    case 1:
      return 11; // Tỵ Dậu Sửu -> Hợi
    default:
      return 5; // Hợi Mão Mùi -> Tỵ
  }
}

function stemElement(stem: number): number {
  return Math.floor((stem % 10) / 2);
}

function branchElement(branch: number): number {
  return BRANCH_ELEMENTS[branch % 12]!;
}

function controls(a: number, b: number): boolean {
  return (a + 2) % 5 === b % 5;
}

function relationCode(bottomEl: number, topEl: number): LiurenLessonRelation {
  if (controls(bottomEl, topEl)) return 'ha_tac_thuong';
  if (controls(topEl, bottomEl)) return 'thuong_khac_ha';
  if ((bottomEl + 1) % 5 === topEl) return 'sinh_xuat';
  if ((topEl + 1) % 5 === bottomEl) return 'sinh_nhap';
  return 'ty_hoa';
}

function heavenAt(earth: number, offset: number): number {
  return (earth + offset) % 12;
}

function earthUnder(heaven: number, offset: number): number {
  return (heaven + 12 - offset) % 12;
}

function xung(branch: number): number {
  return (branch + 6) % 12;
}

/**
 * Next step in Phục Ngâm Hình/Xung progression:
 * Takes classical Địa Chi Tương Hình (`HINH_TABLE[cur]`); falls back to `xung(cur) = (cur + 6) % 12`
 * when `cur` is self-punishing (`Thìn 4, Ngọ 6, Dậu 9, Hợi 11`) or when `HINH_TABLE[cur] === prev`
 * (`Tý <-> Mão` mutual punishment). Matches Rust `phuc_ngam_next` bit-for-bit.
 */
function phucNgamNext(cur: number, prev: number | null): number {
  const h = HINH_TABLE[cur % 12]!;
  if (h === cur % 12 || prev === h) {
    return xung(cur);
  }
  return h;
}

function earthManhTrongQuyRank(earth: number): number {
  const m = earth % 3;
  if (m === 2) return 0; // Mạnh (Dần 2, Tỵ 5, Thân 8, Hợi 11)
  if (m === 0) return 1; // Trọng (Tý 0, Mão 3, Ngọ 6, Dậu 9)
  return 2; // Quý (Sửu 1, Thìn 4, Mùi 7, Tuất 10)
}

function thiepHaiDepth(cand: number, offset: number, isHaTacThuong: boolean): number {
  const start = earthUnder(cand, offset);
  const candEl = branchElement(cand);
  const steps = offset === 0 ? 12 : offset;
  let count = 0;

  for (let step = 0; step < steps; step++) {
    const e = (start + step) % 12;
    const eEl = branchElement(e);
    if (isHaTacThuong ? controls(eEl, candEl) : controls(candEl, eEl)) {
      count += 1;
    }
    for (let s = 0; s < 10; s++) {
      if (LIUREN_KY_CUNG[s] === e) {
        const sEl = stemElement(s);
        if (isHaTacThuong ? controls(sEl, candEl) : controls(candEl, sEl)) {
          count += 1;
        }
      }
    }
  }
  return count;
}

interface ControlCandidate {
  branch: number;
  lessonRank: number;
}

function collectUniqueCandidates(
  raw: ReadonlyArray<readonly [number, number]>,
  isYangDay: boolean,
): ControlCandidate[] {
  const rankFor = (lessonIdx: number): number =>
    isYangDay ? lessonIdx : (lessonIdx + 2) % 4;

  const out: ControlCandidate[] = [];
  for (const [branch, lessonIdx] of raw) {
    const r = rankFor(lessonIdx);
    const existing = out.find((c) => c.branch === branch);
    if (existing) {
      if (r < existing.lessonRank) existing.lessonRank = r;
    } else {
      out.push({ branch, lessonRank: r });
    }
  }
  return out;
}

function resolveControlCandidates(
  candidates: readonly ControlCandidate[],
  dayStem: number,
  offset: number,
  isHaTacThuong: boolean,
): [number, LiurenTongMonId, string, LiurenSubTypeId, string] {
  if (candidates.length === 1) {
    return isHaTacThuong
      ? [candidates[0]!.branch, 'tac_khac', 'Tặc Khắc', 'trung_tham', 'Trùng Thẩm']
      : [candidates[0]!.branch, 'tac_khac', 'Tặc Khắc', 'nguyen_thu', 'Nguyên Thủ'];
  }

  // Rule 2: Tỷ Dụng (match dayStem Yin/Yang polarity)
  const dayParity = dayStem % 2;
  const matched = candidates.filter((c) => c.branch % 2 === dayParity);
  if (matched.length === 1) {
    return [matched[0]!.branch, 'ty_dung', 'Tỷ Dụng', 'tri_nhat', 'Tri Nhất'];
  }

  // Rule 3: Thiệp Hại (either >= 2 matched, or 0 matched — Cụ Bất Tỷ)
  const pool = matched.length === 0 ? candidates : matched;
  const scored = pool.map((c) => ({
    c,
    depth: thiepHaiDepth(c.branch, offset, isHaTacThuong),
    mtq: earthManhTrongQuyRank(earthUnder(c.branch, offset)),
  }));

  scored.sort(
    (a, b) =>
      b.depth - a.depth || a.mtq - b.mtq || a.c.lessonRank - b.c.lessonRank,
  );

  const winner = scored[0]!;
  const maxDepth = winner.depth;
  const tiedOnDepth = scored.filter((s) => s.depth === maxDepth).length > 1;
  let subType: LiurenSubTypeId;
  let subTypeVi: string;
  if (!tiedOnDepth) {
    subType = 'thiep_hai';
    subTypeVi = 'Thiệp Hại';
  } else if (winner.mtq === 0) {
    subType = 'kien_co';
    subTypeVi = 'Kiến Cơ';
  } else if (winner.mtq === 1) {
    subType = 'sat_vi';
    subTypeVi = 'Sát Vi';
  } else {
    subType = 'phuc_quy';
    subTypeVi = 'Phục Quỷ';
  }

  return [winner.c.branch, 'thiep_hai', 'Thiệp Hại', subType, subTypeVi];
}

function castLiurenInternal(
  input: LiurenDirectInput,
  isoWallClock: string | null,
  solarTermIndex: number | null,
  solarTermVi: string | null,
): LiurenChartIR {
  const { dayStem, dayBranch, monthGeneral, hourBranch, isDaytime } = input;
  if (!Number.isInteger(dayStem) || dayStem < 0 || dayStem >= 10) {
    throw new RangeError(`Invalid dayStem: ${dayStem} (expected 0..9)`);
  }
  if (!Number.isInteger(dayBranch) || dayBranch < 0 || dayBranch >= 12) {
    throw new RangeError(`Invalid dayBranch: ${dayBranch} (expected 0..11)`);
  }
  if (!Number.isInteger(monthGeneral) || monthGeneral < 0 || monthGeneral >= 12) {
    throw new RangeError(`Invalid monthGeneral: ${monthGeneral} (expected 0..11)`);
  }
  if (!Number.isInteger(hourBranch) || hourBranch < 0 || hourBranch >= 12) {
    throw new RangeError(`Invalid hourBranch: ${hourBranch} (expected 0..11)`);
  }
  if (dayStem % 2 !== dayBranch % 2) {
    throw new RangeError(
      `Invalid sexagenary day pillar: stem ${dayStem} (${STEMS_VI[dayStem]}) and branch ${dayBranch} (${BRANCHES_VI[dayBranch]}) have mismatched Yin/Yang parity`,
    );
  }

  const isYangDay = dayStem % 2 === 0;
  const daySex = sexagenaryIndex(dayStem, dayBranch);
  const dayKy = kyCung(dayStem);
  const offset = (monthGeneral + 12 - hourBranch) % 12;
  const isPhucNgam = offset === 0;
  const isPhanNgam = offset === 6;

  const xunIndex = Math.floor(daySex / 10);
  const [xunNameVi, xunStartBranch, voidBranches] = SIX_XUN[xunIndex]!;
  const isVoid = (b: number): boolean => b === voidBranches[0] || b === voidBranches[1];

  const dichMa = dichMaBranch(dayBranch);

  // 12 Thiên Tướng (12 Celestial Generals)
  const qnHeaven = quyNhanBranch(dayStem, isDaytime);
  const qnEarth = earthUnder(qnHeaven, offset);
  const qnForward = qnEarth === 11 || qnEarth <= 4;

  const generalByHeaven = new Array<number>(12).fill(0);
  for (let g = 0; g < 12; g++) {
    const h = qnForward ? (qnHeaven + g) % 12 : (qnHeaven + 12 - g) % 12;
    generalByHeaven[h] = g;
  }

  // 12 Palaces (Earth 0..11)
  const palaces: LiurenPalaceIR[] = [];
  for (let e = 0; e < 12; e++) {
    const h = heavenAt(e, offset);
    const g = generalByHeaven[h]!;
    const [gId, gVi, gElIdx] = LIUREN_TWELVE_GENERALS[g]!;
    palaces.push({
      earthBranchIndex: e,
      earthBranchVi: BRANCHES_VI[e]!,
      earthElementVi: ELEMENTS_VI[branchElement(e)]!,
      heavenBranchIndex: h,
      heavenBranchVi: BRANCHES_VI[h]!,
      heavenElementVi: ELEMENTS_VI[branchElement(h)]!,
      generalId: gId,
      generalVi: gVi,
      generalElementVi: ELEMENTS_VI[gElIdx]!,
      isEarthTuanKhong: isVoid(e),
      isHeavenTuanKhong: isVoid(h),
    });
  }

  // Tứ Khóa (Four Lessons)
  const k1 = heavenAt(dayKy, offset);
  const k2 = heavenAt(k1, offset);
  const k3 = heavenAt(dayBranch, offset);
  const k4 = heavenAt(k3, offset);

  const lessonTops = [k1, k2, k3, k4] as const;
  const distinctLessonCount = new Set(lessonTops).size;

  const k1Rel = relationCode(stemElement(dayStem), branchElement(k1));
  const k2Rel = relationCode(branchElement(k1), branchElement(k2));
  const k3Rel = relationCode(branchElement(dayBranch), branchElement(k3));
  const k4Rel = relationCode(branchElement(k3), branchElement(k4));
  const lessonRels = [k1Rel, k2Rel, k3Rel, k4Rel] as const;

  const buildLesson = (
    idx: number,
    roleId: string,
    roleVi: string,
    bottomKind: 'stem' | 'branch',
    bottomIndex: number,
    bottomVi: string,
    bottomEl: number,
    bottomPalace: number,
    top: number,
    relation: LiurenLessonRelation,
  ): LiurenLessonIR => {
    const g = generalByHeaven[top]!;
    const [gId, gVi] = LIUREN_TWELVE_GENERALS[g]!;
    return {
      lessonIndex: idx,
      roleId,
      roleVi,
      bottomKind,
      bottomIndex,
      bottomVi,
      bottomElementVi: ELEMENTS_VI[bottomEl]!,
      bottomPalaceBranchIndex: bottomPalace,
      topBranchIndex: top,
      topBranchVi: BRANCHES_VI[top]!,
      topElementVi: ELEMENTS_VI[branchElement(top)]!,
      topGeneralId: gId,
      topGeneralVi: gVi,
      relation,
    };
  };

  const tuKhoa: LiurenLessonIR[] = [
    buildLesson(
      1,
      'can-duong',
      'Nhật Thượng (Can Dương)',
      'stem',
      dayStem,
      STEMS_VI[dayStem]!,
      stemElement(dayStem),
      dayKy,
      k1,
      k1Rel,
    ),
    buildLesson(
      2,
      'can-am',
      'Can Âm',
      'branch',
      k1,
      BRANCHES_VI[k1]!,
      branchElement(k1),
      k1,
      k2,
      k2Rel,
    ),
    buildLesson(
      3,
      'chi-duong',
      'Chi Thượng (Chi Dương)',
      'branch',
      dayBranch,
      BRANCHES_VI[dayBranch]!,
      branchElement(dayBranch),
      dayBranch,
      k3,
      k3Rel,
    ),
    buildLesson(
      4,
      'chi-am',
      'Chi Âm',
      'branch',
      k3,
      BRANCHES_VI[k3]!,
      branchElement(k3),
      k3,
      k4,
      k4Rel,
    ),
  ];

  // Collect direct controls in Tứ Khóa
  const rawHaTac: Array<readonly [number, number]> = [];
  const rawThuongKhac: Array<readonly [number, number]> = [];
  for (let i = 0; i < 4; i++) {
    if (lessonRels[i] === 'ha_tac_thuong') {
      rawHaTac.push([lessonTops[i]!, i]);
    } else if (lessonRels[i] === 'thuong_khac_ha') {
      rawThuongKhac.push([lessonTops[i]!, i]);
    }
  }
  const haTacCands = collectUniqueCandidates(rawHaTac, isYangDay);
  const thuongKhacCands = collectUniqueCandidates(rawThuongKhac, isYangDay);
  const hasDirectControl = haTacCands.length > 0 || thuongKhacCands.length > 0;

  let so: number;
  let trung: number;
  let mat: number;
  let tongMon: LiurenTongMonId;
  let tongMonVi: string;
  let subType: LiurenSubTypeId;
  let subTypeVi: string;

  if (isPhucNgam) {
    // Rule 8: Phục Ngâm
    if (hasDirectControl) {
      so = haTacCands.length > 0 ? haTacCands[0]!.branch : thuongKhacCands[0]!.branch;
      trung = phucNgamNext(so, null);
      mat = phucNgamNext(trung, so);
      tongMon = 'phuc_ngam';
      tongMonVi = 'Phục Ngâm';
      subType = 'bat_ngu';
      subTypeVi = 'Bất Ngu';
    } else if (isYangDay) {
      so = dayKy;
      trung = phucNgamNext(so, null);
      mat = phucNgamNext(trung, so);
      tongMon = 'phuc_ngam';
      tongMonVi = 'Phục Ngâm';
      subType = 'tu_nham';
      subTypeVi = 'Tự Nhâm';
    } else {
      so = dayBranch;
      trung = phucNgamNext(so, null);
      mat = phucNgamNext(trung, so);
      tongMon = 'phuc_ngam';
      tongMonVi = 'Phục Ngâm';
      subType = 'do_truyen';
      subTypeVi = 'Đỗ Truyền';
    }
  } else if (isPhanNgam) {
    // Rule 9: Phản Ngâm
    if (hasDirectControl) {
      const cands = haTacCands.length > 0 ? haTacCands : thuongKhacCands;
      const isHt = haTacCands.length > 0;
      [so] = resolveControlCandidates(cands, dayStem, offset, isHt);
      trung = xung(so);
      mat = xung(trung);
      tongMon = 'phan_ngam';
      tongMonVi = 'Phản Ngâm';
      subType = 'vo_y';
      subTypeVi = 'Vô Y';
    } else {
      so = dichMa;
      trung = k3;
      mat = k1;
      tongMon = 'phan_ngam';
      tongMonVi = 'Phản Ngâm';
      subType = 'tinh_lan';
      subTypeVi = 'Tỉnh Lan';
    }
  } else if (hasDirectControl) {
    // Rules 1, 2, 3: Tặc Khắc -> Tỷ Dụng -> Thiệp Hại
    const cands = haTacCands.length > 0 ? haTacCands : thuongKhacCands;
    const isHt = haTacCands.length > 0;
    [so, tongMon, tongMonVi, subType, subTypeVi] = resolveControlCandidates(
      cands,
      dayStem,
      offset,
      isHt,
    );
    trung = heavenAt(so, offset);
    mat = heavenAt(trung, offset);
  } else if (dayKy === dayBranch) {
    // Rule 7: Bát Chuyên ("Bát Chuyên bất luận Dao Khắc")
    if (isYangDay) {
      so = (k1 + 2) % 12;
      trung = k1;
      mat = k1;
      tongMon = 'bat_chuyen';
      tongMonVi = 'Bát Chuyên';
      subType = 'bat_chuyen_duong';
      subTypeVi = 'Bát Chuyên Dương';
    } else {
      so = (k4 + 10) % 12;
      trung = k1;
      mat = k1;
      tongMon = 'bat_chuyen';
      tongMonVi = 'Bát Chuyên';
      subType = 'bat_chuyen_am';
      subTypeVi = 'Bát Chuyên Âm';
    }
  } else {
    // Rule 4: Dao Khắc
    const dsEl = stemElement(dayStem);
    const rawHaoShi: Array<readonly [number, number]> = [];
    const rawDanXa: Array<readonly [number, number]> = [];
    for (const [branch, lessonIdx] of [
      [k2, 1],
      [k3, 2],
      [k4, 3],
    ] as const) {
      const bEl = branchElement(branch);
      if (controls(bEl, dsEl)) {
        rawHaoShi.push([branch, lessonIdx]);
      } else if (controls(dsEl, bEl)) {
        rawDanXa.push([branch, lessonIdx]);
      }
    }
    const haoShiCands = collectUniqueCandidates(rawHaoShi, isYangDay);
    const danXaCands = collectUniqueCandidates(rawDanXa, isYangDay);

    if (haoShiCands.length > 0) {
      [so] = resolveControlCandidates(haoShiCands, dayStem, offset, false);
      trung = heavenAt(so, offset);
      mat = heavenAt(trung, offset);
      tongMon = 'dao_khac';
      tongMonVi = 'Dao Khắc';
      subType = 'hao_shi';
      subTypeVi = 'Hạo Thỉ';
    } else if (danXaCands.length > 0) {
      [so] = resolveControlCandidates(danXaCands, dayStem, offset, true);
      trung = heavenAt(so, offset);
      mat = heavenAt(trung, offset);
      tongMon = 'dao_khac';
      tongMonVi = 'Dao Khắc';
      subType = 'dan_xa';
      subTypeVi = 'Đạn Xạ';
    } else if (distinctLessonCount === 3) {
      // Rule 6: Biệt Trạch
      if (isYangDay) {
        const stemHe = (dayStem + 5) % 10;
        so = heavenAt(kyCung(stemHe), offset);
        trung = k1;
        mat = k1;
        tongMon = 'biet_trach';
        tongMonVi = 'Biệt Trạch';
        subType = 'biet_trach_duong';
        subTypeVi = 'Biệt Trạch Dương';
      } else {
        so = (dayBranch + 4) % 12;
        trung = k1;
        mat = k1;
        tongMon = 'biet_trach';
        tongMonVi = 'Biệt Trạch';
        subType = 'biet_trach_am';
        subTypeVi = 'Biệt Trạch Âm';
      }
    } else {
      // Rule 5: Mão Tinh
      if (isYangDay) {
        so = heavenAt(9, offset);
        trung = k3;
        mat = k1;
        tongMon = 'mao_tinh';
        tongMonVi = 'Mão Tinh';
        subType = 'ho_thi';
        subTypeVi = 'Hổ Thị';
      } else {
        so = earthUnder(9, offset);
        trung = k1;
        mat = k3;
        tongMon = 'mao_tinh';
        tongMonVi = 'Mão Tinh';
        subType = 'dong_xa';
        subTypeVi = 'Đông Xà';
      }
    }
  }

  // Assemble Tam Truyền steps
  const dmEl = stemElement(dayStem);
  const buildStep = (
    step: 1 | 2 | 3,
    roleId: 'so_truyen' | 'trung_truyen' | 'mat_truyen',
    roleVi: 'Sơ Truyền' | 'Trung Truyền' | 'Mạt Truyền',
    b: number,
  ): LiurenTransmissionStepIR => {
    const g = generalByHeaven[b]!;
    const [gId, gVi] = LIUREN_TWELVE_GENERALS[g]!;
    const bEl = branchElement(b);
    const relIdx = (bEl + 5 - dmEl) % 5;
    const [relId, relVi] = SIX_RELATIVES[relIdx]!;
    const voidFlag = isVoid(b);
    const donCanIndex = voidFlag ? null : (b + 12 - xunStartBranch) % 12;
    const donCanVi = donCanIndex === null ? null : STEMS_VI[donCanIndex]!;
    return {
      step,
      roleId,
      roleVi,
      branchIndex: b,
      branchVi: BRANCHES_VI[b]!,
      elementVi: ELEMENTS_VI[bEl]!,
      generalId: gId,
      generalVi: gVi,
      relativeId: relId,
      relativeVi: relVi,
      donCanIndex,
      donCanVi,
      isTuanKhong: voidFlag,
    };
  };

  const steps: [LiurenTransmissionStepIR, LiurenTransmissionStepIR, LiurenTransmissionStepIR] = [
    buildStep(1, 'so_truyen', 'Sơ Truyền', so),
    buildStep(2, 'trung_truyen', 'Trung Truyền', trung),
    buildStep(3, 'mat_truyen', 'Mạt Truyền', mat),
  ];

  const payload = {
    schemaVersion: '1.0.0',
    method: 'da_liu_ren_classical',
    isoWallClock,
    solarTermIndex,
    solarTermVi,
    dayStemIndex: dayStem,
    dayStemVi: STEMS_VI[dayStem]!,
    dayBranchIndex: dayBranch,
    dayBranchVi: BRANCHES_VI[dayBranch]!,
    dayPillarVi: `${STEMS_VI[dayStem]!} ${BRANCHES_VI[dayBranch]!}`,
    daySexagenaryIndex: daySex,
    dayKyCungBranchIndex: dayKy,
    dayKyCungBranchVi: BRANCHES_VI[dayKy]!,
    hourBranchIndex: hourBranch,
    hourBranchVi: BRANCHES_VI[hourBranch]!,
    isDaytime,
    monthGeneral: {
      branchIndex: monthGeneral,
      branchVi: BRANCHES_VI[monthGeneral]!,
      nameVi: LIUREN_MONTH_GENERALS[monthGeneral]!,
      elementVi: ELEMENTS_VI[branchElement(monthGeneral)]!,
    },
    plateOffset: offset,
    isPhucNgam,
    isPhanNgam,
    distinctLessonCount,
    quyNhan: {
      isDaytime,
      heavenBranchIndex: qnHeaven,
      heavenBranchVi: BRANCHES_VI[qnHeaven]!,
      earthBranchIndex: qnEarth,
      earthBranchVi: BRANCHES_VI[qnEarth]!,
      isForward: qnForward,
      directionVi: (qnForward ? 'Thuận' : 'Nghịch') as 'Thuận' | 'Nghịch',
    },
    tuanKhong: {
      xunIndex,
      xunNameVi,
      branches: [voidBranches[0], voidBranches[1]] as [number, number],
      branchesVi: [BRANCHES_VI[voidBranches[0]]!, BRANCHES_VI[voidBranches[1]]!] as [
        string,
        string,
      ],
    },
    dichMaBranchIndex: dichMa,
    dichMaBranchVi: BRANCHES_VI[dichMa]!,
    tuKhoa,
    tamTruyen: {
      tongMon,
      tongMonVi,
      subType,
      subTypeVi,
      steps,
    },
    palaces,
  };

  const digest = sha256Canonical(payload);

  return {
    ...payload,
    digest,
  };
}

/** Cast a deterministic Đại Lục Nhâm chart directly from (dayStem, dayBranch, monthGeneral, hourBranch, isDaytime). */
export function castLiurenDirect(input: LiurenDirectInput): LiurenChartIR {
  return castLiurenInternal(input, null, null, null);
}

/** Cast a deterministic Đại Lục Nhâm chart from a NormalizedBirthTemporal envelope. */
export function castLiurenChart(temporal: NormalizedBirthTemporal): LiurenChartIR {
  const termIndex = temporal.solarTerm.termIndex;
  if (!Number.isInteger(termIndex) || termIndex < 0 || termIndex >= 24) {
    throw new RangeError(`Invalid solar term index: ${termIndex}`);
  }
  const dayStem = floorMod(temporal.pillars.dayPillar.stemIndex, 10);
  const dayBranch = floorMod(temporal.pillars.dayPillar.branchIndex, 12);
  const hourBranch = floorMod(temporal.pillars.hourPillar.branchIndex, 12);
  const monthGeneral = monthGeneralFromSolarTerm(termIndex);
  const isDaytime = isDaytimeHourBranch(hourBranch);

  return castLiurenInternal(
    {
      dayStem,
      dayBranch,
      monthGeneral,
      hourBranch,
      isDaytime,
    },
    temporal.inputEcho.isoWallClock,
    termIndex,
    temporal.solarTerm.termNameVi,
  );
}
