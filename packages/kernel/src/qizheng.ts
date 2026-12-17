import { sha256Canonical } from 'sovana-geo-time';

/** Julian Date of J2000.0 epoch (2000-01-01T12:00:00 TT). */
export const QIZHENG_JD_J2000 = 2_451_545.0;
/** Julian days per Julian year. */
export const QIZHENG_DAYS_PER_JULIAN_YEAR = 365.25;
/** Julian days per Julian century. */
export const QIZHENG_DAYS_PER_JULIAN_CENTURY = 36_525.0;
/**
 * Meeus *Astronomical Algorithms* (Ch. 47) mean lunar perigee at J2000.0 (`83.3532465°`).
 * Mean Lunar Apogee (**Nguyệt Bột** / Yue Bei / Black Moon Lilith) is `perigee + 180.0°`
 * (`263.3532465°` at J2000.0), advancing at `40.690137287°` per Julian year.
 */
export const YUE_BEI_PERIGEE_J2000_DEG = 83.3532465;
export const YUE_BEI_APOGEE_J2000_DEG = YUE_BEI_PERIGEE_J2000_DEG + 180.0;
export const YUE_BEI_DEG_PER_JULIAN_YEAR = 40.690137287;
/**
 * Classical 28-year uniform sidereal/tropical cycle for **Tử Khí** (紫氣 / Zi Qi):
 * `360° / 10227.1792 days ≈ 0.0352003219°/day`, anchored by default to `0.0°` at canonical
 * epoch J2000.0 (`JD 2451545.0`). Almanac-specific epoch longitudes (e.g. Moira `318.909°`)
 * can be passed explicitly via `ziQiEpochLonDeg`.
 */
export const ZI_QI_PERIOD_DAYS = 10_227.1792;
export const ZI_QI_DEG_PER_DAY = 360.0 / ZI_QI_PERIOD_DAYS;
export const ZI_QI_J2000_DEFAULT_LON_DEG = 0.0;

const DEG_TO_MICRO = 1_000_000;
const FULL_CIRCLE_MICRO = 360_000_000;
const PALACE_SPAN_MICRO = 30_000_000;

export type LunarMansionGroupVi =
  | 'Đông Thanh Long'
  | 'Bắc Huyền Vũ'
  | 'Tây Bạch Hổ'
  | 'Nam Chu Tước';

export type QizhengBodyId =
  | 'sun'
  | 'moon'
  | 'mercury'
  | 'venus'
  | 'mars'
  | 'jupiter'
  | 'saturn'
  | 'rahu'
  | 'ketu'
  | 'yue_bei'
  | 'zi_qi';

export type QizhengBodyCategory = 'luminary' | 'virtual';

export interface LunarMansionSpec {
  readonly index: number;
  readonly nameVi: string;
  readonly nameHan: string;
  readonly elementVi: string;
  readonly animalVi: string;
  readonly groupVi: LunarMansionGroupVi;
  readonly startDeg: number;
  readonly spanDeg: number;
}

export interface LunarMansionPlacement extends LunarMansionSpec {
  readonly degreeInMansion: number;
}

export interface ZodiacPalaceMeta {
  readonly branchIndex: number;
  readonly branchVi: string;
  readonly branchHan: string;
  readonly zodiacSignIndex: number;
  readonly zodiacSignEn: string;
  readonly zodiacSignVi: string;
  readonly classicalCiVi: string;
  readonly rulerId: QizhengBodyId;
  readonly rulerVi: string;
  readonly eclipticStartDeg: number;
  readonly eclipticEndDeg: number;
}

export interface ZodiacPalacePlacement extends ZodiacPalaceMeta {
  readonly degreeInPalace: number;
}

export interface QizhengLuminariesInput {
  sun: number;
  moon: number;
  mercury: number;
  venus: number;
  mars: number;
  jupiter: number;
  saturn: number;
}

export interface QizhengInput {
  jdTt: number;
  utcIso?: string | null;
  luminaries: QizhengLuminariesInput;
  /** Optional Ascending Lunar Node (La Hầu / Rahu) ecliptic longitude in degrees. */
  rahuDeg?: number;
  /** Optional Mean Lunar Apogee (Nguyệt Bột / Yue Bei / Black Moon Lilith) longitude in degrees. */
  yueBeiDeg?: number;
  /** Optional Tử Khí (Zi Qi) longitude override in degrees. */
  ziQiDeg?: number;
  /** Optional J2000.0 reference longitude for Tử Khí (degrees, default `0.0`). Ignored if `ziQiDeg` is set. */
  ziQiEpochLonDeg?: number;
}

export interface QizhengBodyIR {
  id: QizhengBodyId;
  category: QizhengBodyCategory;
  nameVi: string;
  nameHan: string;
  elementVi: string;
  longitudeDeg: number;
  mansion: LunarMansionPlacement;
  palaceBranchIndex: number;
  palaceBranchVi: string;
  palaceBranchHan: string;
  zodiacSignIndex: number;
  zodiacSignEn: string;
  zodiacSignVi: string;
  degreeInPalace: number;
}

export interface QizhengPalaceIR extends ZodiacPalaceMeta {
  occupants: QizhengBodyId[];
}

export interface QizhengChartIR {
  schemaVersion: string;
  engine: string;
  jdTt: number;
  utcIso: string | null;
  ziQiEpochJd: number;
  ziQiEpochLonDeg: number;
  ziQiPeriodDays: number;
  bodies: QizhengBodyIR[];
  palaces: QizhengPalaceIR[];
  digest: string;
}

interface InternalMansion extends LunarMansionSpec {
  readonly startMicroDeg: number;
  readonly spanMicroDeg: number;
}

/**
 * Full 28 Lunar Mansions (*Nhị Thập Bát Tú*) anchored to J2000.0 IAU/Hipparcos determinant stars
 * (*cự tinh* 距星), ordered canonically from Giác (`0`) through Chẩn (`27`) and summing to
 * **exactly `360.0°`** (`360_000_000` micro-degrees).
 */
const INTERNAL_MANSIONS_28: readonly InternalMansion[] = [
  { index: 0, nameVi: 'Giác', nameHan: '角', elementVi: 'Mộc', animalVi: 'Giao', groupVi: 'Đông Thanh Long', startDeg: 203.84, spanDeg: 10.65, startMicroDeg: 203_840_000, spanMicroDeg: 10_650_000 },
  { index: 1, nameVi: 'Cang', nameHan: '亢', elementVi: 'Kim', animalVi: 'Long', groupVi: 'Đông Thanh Long', startDeg: 214.49, spanDeg: 10.59, startMicroDeg: 214_490_000, spanMicroDeg: 10_590_000 },
  { index: 2, nameVi: 'Đê', nameHan: '氐', elementVi: 'Thổ', animalVi: 'Lạc', groupVi: 'Đông Thanh Long', startDeg: 225.08, spanDeg: 17.86, startMicroDeg: 225_080_000, spanMicroDeg: 17_860_000 },
  { index: 3, nameVi: 'Phòng', nameHan: '房', elementVi: 'Nhật', animalVi: 'Thố', groupVi: 'Đông Thanh Long', startDeg: 242.94, spanDeg: 4.86, startMicroDeg: 242_940_000, spanMicroDeg: 4_860_000 },
  { index: 4, nameVi: 'Tâm', nameHan: '心', elementVi: 'Nguyệt', animalVi: 'Hồ', groupVi: 'Đông Thanh Long', startDeg: 247.8, spanDeg: 8.36, startMicroDeg: 247_800_000, spanMicroDeg: 8_360_000 },
  { index: 5, nameVi: 'Vĩ', nameHan: '尾', elementVi: 'Hỏa', animalVi: 'Hổ', groupVi: 'Đông Thanh Long', startDeg: 256.16, spanDeg: 15.1, startMicroDeg: 256_160_000, spanMicroDeg: 15_100_000 },
  { index: 6, nameVi: 'Cơ', nameHan: '箕', elementVi: 'Thủy', animalVi: 'Báo', groupVi: 'Đông Thanh Long', startDeg: 271.26, spanDeg: 8.92, startMicroDeg: 271_260_000, spanMicroDeg: 8_920_000 },
  { index: 7, nameVi: 'Đẩu', nameHan: '斗', elementVi: 'Mộc', animalVi: 'Giải', groupVi: 'Bắc Huyền Vũ', startDeg: 280.18, spanDeg: 23.87, startMicroDeg: 280_180_000, spanMicroDeg: 23_870_000 },
  { index: 8, nameVi: 'Ngưu', nameHan: '牛', elementVi: 'Kim', animalVi: 'Ngưu', groupVi: 'Bắc Huyền Vũ', startDeg: 304.05, spanDeg: 7.67, startMicroDeg: 304_050_000, spanMicroDeg: 7_670_000 },
  { index: 9, nameVi: 'Nữ', nameHan: '女', elementVi: 'Thổ', animalVi: 'Bức', groupVi: 'Bắc Huyền Vũ', startDeg: 311.72, spanDeg: 11.68, startMicroDeg: 311_720_000, spanMicroDeg: 11_680_000 },
  { index: 10, nameVi: 'Hư', nameHan: '虛', elementVi: 'Nhật', animalVi: 'Thử', groupVi: 'Bắc Huyền Vũ', startDeg: 323.4, spanDeg: 9.95, startMicroDeg: 323_400_000, spanMicroDeg: 9_950_000 },
  { index: 11, nameVi: 'Nguy', nameHan: '危', elementVi: 'Nguyệt', animalVi: 'Yến', groupVi: 'Bắc Huyền Vũ', startDeg: 333.35, spanDeg: 20.14, startMicroDeg: 333_350_000, spanMicroDeg: 20_140_000 },
  { index: 12, nameVi: 'Thất', nameHan: '室', elementVi: 'Hỏa', animalVi: 'Trư', groupVi: 'Bắc Huyền Vũ', startDeg: 353.49, spanDeg: 15.67, startMicroDeg: 353_490_000, spanMicroDeg: 15_670_000 },
  { index: 13, nameVi: 'Bích', nameHan: '壁', elementVi: 'Thủy', animalVi: 'Du', groupVi: 'Bắc Huyền Vũ', startDeg: 9.16, spanDeg: 11.42, startMicroDeg: 9_160_000, spanMicroDeg: 11_420_000 },
  { index: 14, nameVi: 'Khuê', nameHan: '奎', elementVi: 'Mộc', animalVi: 'Lang', groupVi: 'Tây Bạch Hổ', startDeg: 20.58, spanDeg: 13.39, startMicroDeg: 20_580_000, spanMicroDeg: 13_390_000 },
  { index: 15, nameVi: 'Lâu', nameHan: '婁', elementVi: 'Kim', animalVi: 'Cẩu', groupVi: 'Tây Bạch Hổ', startDeg: 33.97, spanDeg: 12.97, startMicroDeg: 33_970_000, spanMicroDeg: 12_970_000 },
  { index: 16, nameVi: 'Vị', nameHan: '胃', elementVi: 'Thổ', animalVi: 'Trĩ', groupVi: 'Tây Bạch Hổ', startDeg: 46.94, spanDeg: 12.47, startMicroDeg: 46_940_000, spanMicroDeg: 12_470_000 },
  { index: 17, nameVi: 'Mão', nameHan: '昴', elementVi: 'Nhật', animalVi: 'Kê', groupVi: 'Tây Bạch Hổ', startDeg: 59.41, spanDeg: 9.05, startMicroDeg: 59_410_000, spanMicroDeg: 9_050_000 },
  { index: 18, nameVi: 'Tất', nameHan: '畢', elementVi: 'Nguyệt', animalVi: 'Ô', groupVi: 'Tây Bạch Hổ', startDeg: 68.46, spanDeg: 15.25, startMicroDeg: 68_460_000, spanMicroDeg: 15_250_000 },
  { index: 19, nameVi: 'Chủy', nameHan: '觜', elementVi: 'Hỏa', animalVi: 'Hầu', groupVi: 'Tây Bạch Hổ', startDeg: 83.71, spanDeg: 0.97, startMicroDeg: 83_710_000, spanMicroDeg: 970_000 },
  { index: 20, nameVi: 'Sâm', nameHan: '參', elementVi: 'Thủy', animalVi: 'Viên', groupVi: 'Tây Bạch Hổ', startDeg: 84.68, spanDeg: 10.62, startMicroDeg: 84_680_000, spanMicroDeg: 10_620_000 },
  { index: 21, nameVi: 'Tỉnh', nameHan: '井', elementVi: 'Mộc', animalVi: 'Hãn', groupVi: 'Nam Chu Tước', startDeg: 95.3, spanDeg: 30.43, startMicroDeg: 95_300_000, spanMicroDeg: 30_430_000 },
  { index: 22, nameVi: 'Quỷ', nameHan: '鬼', elementVi: 'Kim', animalVi: 'Dương', groupVi: 'Nam Chu Tước', startDeg: 125.73, spanDeg: 4.57, startMicroDeg: 125_730_000, spanMicroDeg: 4_570_000 },
  { index: 23, nameVi: 'Liễu', nameHan: '柳', elementVi: 'Thổ', animalVi: 'Chương', groupVi: 'Nam Chu Tước', startDeg: 130.3, spanDeg: 16.98, startMicroDeg: 130_300_000, spanMicroDeg: 16_980_000 },
  { index: 24, nameVi: 'Tinh', nameHan: '星', elementVi: 'Nhật', animalVi: 'Mã', groupVi: 'Nam Chu Tước', startDeg: 147.28, spanDeg: 8.41, startMicroDeg: 147_280_000, spanMicroDeg: 8_410_000 },
  { index: 25, nameVi: 'Trương', nameHan: '張', elementVi: 'Nguyệt', animalVi: 'Lộc', groupVi: 'Nam Chu Tước', startDeg: 155.69, spanDeg: 18.0, startMicroDeg: 155_690_000, spanMicroDeg: 18_000_000 },
  { index: 26, nameVi: 'Dực', nameHan: '翼', elementVi: 'Hỏa', animalVi: 'Xà', groupVi: 'Nam Chu Tước', startDeg: 173.69, spanDeg: 17.04, startMicroDeg: 173_690_000, spanMicroDeg: 17_040_000 },
  { index: 27, nameVi: 'Chẩn', nameHan: '軫', elementVi: 'Thủy', animalVi: 'Dẫn', groupVi: 'Nam Chu Tước', startDeg: 190.73, spanDeg: 13.11, startMicroDeg: 190_730_000, spanMicroDeg: 13_110_000 },
];

export const LUNAR_MANSIONS_28: readonly LunarMansionSpec[] = INTERNAL_MANSIONS_28.map(
  ({ index, nameVi, nameHan, elementVi, animalVi, groupVi, startDeg, spanDeg }) => ({
    index,
    nameVi,
    nameHan,
    elementVi,
    animalVi,
    groupVi,
    startDeg,
    spanDeg,
  }),
);

/**
 * Classical 12 Zodiacal Palaces (*Thập Nhị Cung* / *Thập Nhị Thứ*) indexed by Earthly Branch
 * `0=Tý .. 11=Hợi`, mapped to counter-clockwise tropical zodiac signs (`Tuất = 0°..30° Aries`,
 * `Sửu = 270°..300° Capricorn / Đông Chí`).
 */
export const QIZHENG_PALACES_12: readonly ZodiacPalaceMeta[] = [
  { branchIndex: 0, branchVi: 'Tý', branchHan: '子', zodiacSignIndex: 10, zodiacSignEn: 'Aquarius', zodiacSignVi: 'Bảo Bình', classicalCiVi: 'Huyền Hiêu', rulerId: 'saturn', rulerVi: 'Thổ Tinh', eclipticStartDeg: 300, eclipticEndDeg: 330 },
  { branchIndex: 1, branchVi: 'Sửu', branchHan: '丑', zodiacSignIndex: 9, zodiacSignEn: 'Capricorn', zodiacSignVi: 'Ma Kết', classicalCiVi: 'Tinh Kỷ', rulerId: 'saturn', rulerVi: 'Thổ Tinh', eclipticStartDeg: 270, eclipticEndDeg: 300 },
  { branchIndex: 2, branchVi: 'Dần', branchHan: '寅', zodiacSignIndex: 8, zodiacSignEn: 'Sagittarius', zodiacSignVi: 'Nhân Mã', classicalCiVi: 'Tích Mộc', rulerId: 'jupiter', rulerVi: 'Mộc Tinh', eclipticStartDeg: 240, eclipticEndDeg: 270 },
  { branchIndex: 3, branchVi: 'Mão', branchHan: '卯', zodiacSignIndex: 7, zodiacSignEn: 'Scorpio', zodiacSignVi: 'Thiên Yết', classicalCiVi: 'Đại Hỏa', rulerId: 'mars', rulerVi: 'Hỏa Tinh', eclipticStartDeg: 210, eclipticEndDeg: 240 },
  { branchIndex: 4, branchVi: 'Thìn', branchHan: '辰', zodiacSignIndex: 6, zodiacSignEn: 'Libra', zodiacSignVi: 'Thiên Bình', classicalCiVi: 'Thọ Tinh', rulerId: 'venus', rulerVi: 'Kim Tinh', eclipticStartDeg: 180, eclipticEndDeg: 210 },
  { branchIndex: 5, branchVi: 'Tỵ', branchHan: '巳', zodiacSignIndex: 5, zodiacSignEn: 'Virgo', zodiacSignVi: 'Xử Nữ', classicalCiVi: 'Thuần Vĩ', rulerId: 'mercury', rulerVi: 'Thủy Tinh', eclipticStartDeg: 150, eclipticEndDeg: 180 },
  { branchIndex: 6, branchVi: 'Ngọ', branchHan: '午', zodiacSignIndex: 4, zodiacSignEn: 'Leo', zodiacSignVi: 'Sư Tử', classicalCiVi: 'Thuần Hỏa', rulerId: 'sun', rulerVi: 'Thái Dương', eclipticStartDeg: 120, eclipticEndDeg: 150 },
  { branchIndex: 7, branchVi: 'Mùi', branchHan: '未', zodiacSignIndex: 3, zodiacSignEn: 'Cancer', zodiacSignVi: 'Cự Giải', classicalCiVi: 'Thuần Thủ', rulerId: 'moon', rulerVi: 'Thái Âm', eclipticStartDeg: 90, eclipticEndDeg: 120 },
  { branchIndex: 8, branchVi: 'Thân', branchHan: '申', zodiacSignIndex: 2, zodiacSignEn: 'Gemini', zodiacSignVi: 'Song Tử', classicalCiVi: 'Thực Thẩm', rulerId: 'mercury', rulerVi: 'Thủy Tinh', eclipticStartDeg: 60, eclipticEndDeg: 90 },
  { branchIndex: 9, branchVi: 'Dậu', branchHan: '酉', zodiacSignIndex: 1, zodiacSignEn: 'Taurus', zodiacSignVi: 'Kim Ngưu', classicalCiVi: 'Đại Lương', rulerId: 'venus', rulerVi: 'Kim Tinh', eclipticStartDeg: 30, eclipticEndDeg: 60 },
  { branchIndex: 10, branchVi: 'Tuất', branchHan: '戌', zodiacSignIndex: 0, zodiacSignEn: 'Aries', zodiacSignVi: 'Bạch Dương', classicalCiVi: 'Giáng Lâu', rulerId: 'mars', rulerVi: 'Hỏa Tinh', eclipticStartDeg: 0, eclipticEndDeg: 30 },
  { branchIndex: 11, branchVi: 'Hợi', branchHan: '亥', zodiacSignIndex: 11, zodiacSignEn: 'Pisces', zodiacSignVi: 'Song Ngư', classicalCiVi: 'Tư Tỉ', rulerId: 'jupiter', rulerVi: 'Mộc Tinh', eclipticStartDeg: 330, eclipticEndDeg: 360 },
];

interface BodyMeta {
  readonly id: QizhengBodyId;
  readonly category: QizhengBodyCategory;
  readonly nameVi: string;
  readonly nameHan: string;
  readonly elementVi: string;
}

const BODY_CATALOG: readonly BodyMeta[] = [
  { id: 'sun', category: 'luminary', nameVi: 'Thái Dương', nameHan: '太陽', elementVi: 'Nhật' },
  { id: 'moon', category: 'luminary', nameVi: 'Thái Âm', nameHan: '太陰', elementVi: 'Nguyệt' },
  { id: 'mercury', category: 'luminary', nameVi: 'Thủy Tinh', nameHan: '水星', elementVi: 'Thủy' },
  { id: 'venus', category: 'luminary', nameVi: 'Kim Tinh', nameHan: '金星', elementVi: 'Kim' },
  { id: 'mars', category: 'luminary', nameVi: 'Hỏa Tinh', nameHan: '火星', elementVi: 'Hỏa' },
  { id: 'jupiter', category: 'luminary', nameVi: 'Mộc Tinh', nameHan: '木星', elementVi: 'Mộc' },
  { id: 'saturn', category: 'luminary', nameVi: 'Thổ Tinh', nameHan: '土星', elementVi: 'Thổ' },
  { id: 'rahu', category: 'virtual', nameVi: 'La Hầu', nameHan: '羅睺', elementVi: 'Hỏa' },
  { id: 'ketu', category: 'virtual', nameVi: 'Kế Đô', nameHan: '計都', elementVi: 'Thổ' },
  { id: 'yue_bei', category: 'virtual', nameVi: 'Nguyệt Bột', nameHan: '月孛', elementVi: 'Thủy' },
  { id: 'zi_qi', category: 'virtual', nameVi: 'Tử Khí', nameHan: '紫氣', elementVi: 'Mộc' },
];

function assertFinite(value: number, fieldName: string): void {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    throw new RangeError(`Field '${fieldName}' must be a finite number, got ${String(value)}`);
  }
}

/** Normalize an angle in degrees into `[0, 360)`. */
export function normalizeEclipticDeg(deg: number): number {
  assertFinite(deg, 'deg');
  const r = ((deg % 360) + 360) % 360;
  return r >= 360 || r === 0 ? 0 : r;
}

/** Quantize an angle in degrees into integer micro-degrees `[0, 359_999_999]`. */
export function quantizeMicroDeg(deg: number): number {
  const norm = normalizeEclipticDeg(deg);
  const rounded = Math.round(norm * DEG_TO_MICRO);
  const wrapped = ((rounded % FULL_CIRCLE_MICRO) + FULL_CIRCLE_MICRO) % FULL_CIRCLE_MICRO;
  return wrapped === 0 ? 0 : wrapped;
}

/** Compute Mean Ascending Lunar Node (**La Hầu** / Rahu) longitude via Meeus Ch. 47. */
export function computeRahuLongitude(jdTt: number): number {
  assertFinite(jdTt, 'jdTt');
  const t = (jdTt - QIZHENG_JD_J2000) / QIZHENG_DAYS_PER_JULIAN_CENTURY;
  const t2 = t * t;
  const t3 = t2 * t;
  const t4 = t2 * t2;
  const meanNode =
    125.0445479 -
    1934.1362891 * t +
    0.0020754 * t2 +
    t3 / 467_441.0 -
    t4 / 60_616_000.0;
  return normalizeEclipticDeg(meanNode);
}

/** Compute Descending Lunar Node (**Kế Đô** / Ketu = `(Rahu + 180°) mod 360°`). */
export function computeKetuLongitude(rahuDeg: number): number {
  assertFinite(rahuDeg, 'rahuDeg');
  return normalizeEclipticDeg(rahuDeg + 180.0);
}

/**
 * Compute Mean Lunar Apogee (**Nguyệt Bột** / Yue Bei / Black Moon Lilith) longitude in degrees:
 * `normalize(83.3532465° + 180.0° + 40.690137287° * T_julian_years)` where
 * `T_julian_years = (jdTt - 2451545.0) / 365.25`.
 */
export function computeYueBeiLongitude(jdTt: number): number {
  assertFinite(jdTt, 'jdTt');
  const tJulianYears = (jdTt - QIZHENG_JD_J2000) / QIZHENG_DAYS_PER_JULIAN_YEAR;
  return normalizeEclipticDeg(
    YUE_BEI_APOGEE_J2000_DEG + YUE_BEI_DEG_PER_JULIAN_YEAR * tJulianYears,
  );
}

/**
 * Compute classical **Tử Khí** (紫氣 / Zi Qi) longitude from its uniform 28-year cycle
 * (`360° / 10227.1792 days`), anchored to canonical epoch J2000.0 (`JD 2451545.0`).
 */
export function computeZiQiLongitude(
  jdTt: number,
  epochLonDeg: number = ZI_QI_J2000_DEFAULT_LON_DEG,
): number {
  assertFinite(jdTt, 'jdTt');
  assertFinite(epochLonDeg, 'epochLonDeg');
  return normalizeEclipticDeg(epochLonDeg + (jdTt - QIZHENG_JD_J2000) * ZI_QI_DEG_PER_DAY);
}

function resolveMansionFromMicro(lonMicro: number): LunarMansionPlacement {
  for (const m of INTERNAL_MANSIONS_28) {
    const offsetMicro =
      (((lonMicro - m.startMicroDeg) % FULL_CIRCLE_MICRO) + FULL_CIRCLE_MICRO) % FULL_CIRCLE_MICRO;
    if (offsetMicro < m.spanMicroDeg) {
      return {
        index: m.index,
        nameVi: m.nameVi,
        nameHan: m.nameHan,
        elementVi: m.elementVi,
        animalVi: m.animalVi,
        groupVi: m.groupVi,
        startDeg: m.startDeg,
        spanDeg: m.spanDeg,
        degreeInMansion: offsetMicro / DEG_TO_MICRO,
      };
    }
  }
  throw new Error(`Unreachable: micro-degree ${lonMicro} fell outside 28 lunar mansions`);
}

/** Map an ecliptic longitude (degrees) onto its 28 Lunar Mansion and exact `degreeInMansion`. */
export function resolveLunarMansion(longitudeDeg: number): LunarMansionPlacement {
  return resolveMansionFromMicro(quantizeMicroDeg(longitudeDeg));
}

function resolvePalaceFromMicro(lonMicro: number): ZodiacPalacePlacement {
  const zodiacIndex = Math.floor(lonMicro / PALACE_SPAN_MICRO);
  const branchIndex = (22 - zodiacIndex) % 12;
  const meta = QIZHENG_PALACES_12[branchIndex]!;
  const degreeInPalace = (lonMicro % PALACE_SPAN_MICRO) / DEG_TO_MICRO;
  return {
    ...meta,
    degreeInPalace,
  };
}

/** Map an ecliptic longitude (degrees) onto its classical 12 Zodiacal Palace (`Tý..Hợi`). */
export function resolveZodiacPalace(longitudeDeg: number): ZodiacPalacePlacement {
  return resolvePalaceFromMicro(quantizeMicroDeg(longitudeDeg));
}

/**
 * Compile a deterministic **Thất Chính Tứ Dư** (七政四余) chart with 7 Luminaries, 4 Virtual Points,
 * 28 Lunar Mansions, 12 Zodiacal Palaces (`Tý..Hợi`), and RFC 8785 Canonical JSON SHA-256 `digest`.
 */
export function castQizhengChart(input: QizhengInput): QizhengChartIR {
  assertFinite(input.jdTt, 'jdTt');
  assertFinite(input.luminaries.sun, 'luminaries.sun');
  assertFinite(input.luminaries.moon, 'luminaries.moon');
  assertFinite(input.luminaries.mercury, 'luminaries.mercury');
  assertFinite(input.luminaries.venus, 'luminaries.venus');
  assertFinite(input.luminaries.mars, 'luminaries.mars');
  assertFinite(input.luminaries.jupiter, 'luminaries.jupiter');
  assertFinite(input.luminaries.saturn, 'luminaries.saturn');

  const ziQiEpochLonDeg =
    input.ziQiEpochLonDeg !== undefined
      ? normalizeEclipticDeg(input.ziQiEpochLonDeg)
      : ZI_QI_J2000_DEFAULT_LON_DEG;

  const rahuRaw =
    input.rahuDeg !== undefined
      ? normalizeEclipticDeg(input.rahuDeg)
      : computeRahuLongitude(input.jdTt);
  const rahuMicro = quantizeMicroDeg(rahuRaw);
  const ketuMicro = (rahuMicro + 180_000_000) % FULL_CIRCLE_MICRO;

  const yueBeiRaw =
    input.yueBeiDeg !== undefined
      ? normalizeEclipticDeg(input.yueBeiDeg)
      : computeYueBeiLongitude(input.jdTt);
  const ziQiRaw =
    input.ziQiDeg !== undefined
      ? normalizeEclipticDeg(input.ziQiDeg)
      : computeZiQiLongitude(input.jdTt, ziQiEpochLonDeg);

  const microById: Record<QizhengBodyId, number> = {
    sun: quantizeMicroDeg(input.luminaries.sun),
    moon: quantizeMicroDeg(input.luminaries.moon),
    mercury: quantizeMicroDeg(input.luminaries.mercury),
    venus: quantizeMicroDeg(input.luminaries.venus),
    mars: quantizeMicroDeg(input.luminaries.mars),
    jupiter: quantizeMicroDeg(input.luminaries.jupiter),
    saturn: quantizeMicroDeg(input.luminaries.saturn),
    rahu: rahuMicro,
    ketu: ketuMicro,
    yue_bei: quantizeMicroDeg(yueBeiRaw),
    zi_qi: quantizeMicroDeg(ziQiRaw),
  };

  const palaces: QizhengPalaceIR[] = QIZHENG_PALACES_12.map((meta) => ({
    ...meta,
    occupants: [],
  }));

  const bodies: QizhengBodyIR[] = BODY_CATALOG.map((meta) => {
    const lonMicro = microById[meta.id];
    const mansion = resolveMansionFromMicro(lonMicro);
    const palace = resolvePalaceFromMicro(lonMicro);
    palaces[palace.branchIndex]!.occupants.push(meta.id);
    return {
      id: meta.id,
      category: meta.category,
      nameVi: meta.nameVi,
      nameHan: meta.nameHan,
      elementVi: meta.elementVi,
      longitudeDeg: lonMicro / DEG_TO_MICRO,
      mansion,
      palaceBranchIndex: palace.branchIndex,
      palaceBranchVi: palace.branchVi,
      palaceBranchHan: palace.branchHan,
      zodiacSignIndex: palace.zodiacSignIndex,
      zodiacSignEn: palace.zodiacSignEn,
      zodiacSignVi: palace.zodiacSignVi,
      degreeInPalace: palace.degreeInPalace,
    };
  });

  const payload = {
    schemaVersion: '1.0.0',
    engine: 'sovana-qizheng-siyu',
    jdTt: input.jdTt,
    utcIso: input.utcIso ?? null,
    ziQiEpochJd: QIZHENG_JD_J2000,
    ziQiEpochLonDeg,
    ziQiPeriodDays: ZI_QI_PERIOD_DAYS,
    bodies,
    palaces,
  };

  const digest = sha256Canonical(payload);
  return {
    ...payload,
    digest,
  };
}
