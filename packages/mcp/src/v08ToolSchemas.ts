// SPDX-License-Identifier: AGPL-3.0-only
// Strict MCP 2025-06-18 tool schemas, input validators, and RFC 8785 JCS SHA-256
// digest contract checks for SOVANA v0.8.0 engines:
//   - #12 compile_fengshui_chart     (Xuan Kong Fei Xing & Bat Trach)
//   - #14 compile_jyotish_chart      (Expanded Vedic / Jyotish D1..D60, Ashtakavarga, Panchanga)
//   - #15 cast_liuren_chart          (Da Liu Ren — Four Lessons, Three Transmissions, 12 Generals)
//   - #13 compile_qizheng_siyu_chart (Seven Governors & Four Remainders, 28 Mansions)

import { canonicalJson, isValidCivilDate, sha256Canonical } from 'sovana-geo-time';
import type { McpToolAnnotations, McpToolDefinition } from './tools.js';

export const MCP_SPEC_VERSION_2025_06_18 = '2025-06-18' as const;
export const MCP_TOOL_NAME_REGEX = /^[a-z][a-z0-9_]{1,63}$/;
export const RFC8785_SHA256_REGEX = /^[0-9a-f]{64}$/;
export const ISO_8601_UTC_DATETIME_REGEX =
  /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?(Z|[+-]\d{2}:\d{2})$/;

export const V08_TOOL_NAMES = [
  'compile_fengshui_chart',
  'compile_jyotish_chart',
  'cast_liuren_chart',
  'compile_qizheng_siyu_chart',
] as const;

export type V08ToolName = (typeof V08_TOOL_NAMES)[number];
export type DigestFieldName = 'sha256' | 'digest';

export interface V08ToolMeta {
  readonly issue: string;
  readonly version: '0.8.0';
  readonly contractVersion: string;
  readonly digestField: DigestFieldName;
  readonly wasmOnly: true;
  readonly goldenVectorFile: string;
}

export interface Mcp2025WireToolDefinition extends McpToolDefinition {
  readonly title: string;
  readonly outputSchema: Record<string, unknown>;
  readonly annotations: Required<McpToolAnnotations>;
}

export interface V08McpToolDefinition extends Mcp2025WireToolDefinition {
  readonly name: V08ToolName;
  readonly meta: V08ToolMeta;
}

export const READ_ONLY_DETERMINISTIC_ANNOTATIONS: Required<McpToolAnnotations> = {
  readOnlyHint: true,
  destructiveHint: false,
  idempotentHint: true,
  openWorldHint: false,
};

export const CALENDAR_MODES = ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] as const;
export const TIME_MODES = ['civil', 'true-solar'] as const;
export const LATE_ZI_POLICIES = ['next-day', 'current-day'] as const;
export const GENDERS = ['male', 'female'] as const;

export const FENGSHUI_SCHOOLS = ['xuan_kong_fei_xing', 'bat_trach', 'combined'] as const;

export const JYOTISH_AYANAMSAS = [
  'sidereal_lahiri',
  'sidereal_raman',
  'sidereal_krishnamurti',
  'sidereal_fagan_bradley',
  'sidereal_true_citra',
  'lahiri',
  'raman',
  'krishnamurti',
  'fagan_bradley',
  'true_citra',
] as const;
export const JYOTISH_NODE_MODES = ['mean', 'true'] as const;
export const JYOTISH_VARGAS = [
  'D1',
  'D2',
  'D3',
  'D4',
  'D7',
  'D9',
  'D10',
  'D12',
  'D16',
  'D20',
  'D24',
  'D27',
  'D30',
  'D60',
] as const;

export const LIUREN_GUIREN_MODES = ['day_night_auto', 'day', 'night'] as const;
export const LIUREN_GUIREN_TABLES = ['classical_jia_wu_geng', 'niunian_variant'] as const;
export const LIUREN_MONTH_GENERAL_MODES = ['zhongqi_true', 'lunar_month'] as const;

export const QIZHENG_COORDINATE_FRAMES = [
  'tropical_ecliptic',
  'equatorial_j2000',
  'sidereal_mansion',
] as const;
export const QIZHENG_MANSION_SYSTEMS = [
  'gu_du_classical',
  'modern_true_j2000',
  'guozheng_ming',
] as const;
export const QIZHENG_ASCENDANT_MODES = [
  'mao_an_ming_solar',
  'true_ecliptic_ascendant',
] as const;
export const QIZHENG_ZIQI_EPOCHS = [
  'guo_lao_xing_zong',
  'qizheng_siyu_standard',
] as const;

export type CalendarMode = (typeof CALENDAR_MODES)[number];
export type TimeMode = (typeof TIME_MODES)[number];
export type LateZiPolicy = (typeof LATE_ZI_POLICIES)[number];
export type Gender = (typeof GENDERS)[number];
export type FengshuiSchool = (typeof FENGSHUI_SCHOOLS)[number];
export type JyotishAyanamsa = (typeof JYOTISH_AYANAMSAS)[number];
export type JyotishNodeMode = (typeof JYOTISH_NODE_MODES)[number];
export type JyotishVarga = (typeof JYOTISH_VARGAS)[number];
export type LiurenGuiRenMode = (typeof LIUREN_GUIREN_MODES)[number];
export type LiurenGuiRenTable = (typeof LIUREN_GUIREN_TABLES)[number];
export type LiurenMonthGeneralMode = (typeof LIUREN_MONTH_GENERAL_MODES)[number];
export type QizhengCoordinateFrame = (typeof QIZHENG_COORDINATE_FRAMES)[number];
export type QizhengMansionSystem = (typeof QIZHENG_MANSION_SYSTEMS)[number];
export type QizhengAscendantMode = (typeof QIZHENG_ASCENDANT_MODES)[number];
export type QizhengZiQiEpoch = (typeof QIZHENG_ZIQI_EPOCHS)[number];

export interface FengshuiChartInput {
  facingDeg: number;
  constructionYear: number;
  period?: number;
  targetYear?: number;
  targetMonth?: number;
  ownerBirthYear?: number;
  ownerGender?: Gender;
  useReplacementStars?: boolean;
  school?: FengshuiSchool;
  magneticDeclinationDeg?: number;
  location?: string;
}

export interface JyotishBirthMomentInput {
  name?: string;
  utcIso: string;
  latitudeDeg: number;
  longitudeDeg: number;
  elevationMeters?: number;
  timezoneId?: string;
}

export interface JyotishChartInput {
  birth: JyotishBirthMomentInput;
  targetUtcIso?: string;
  ayanamsa?: JyotishAyanamsa;
  nodeMode?: JyotishNodeMode;
  vargas?: JyotishVarga[];
  includeAshtakavarga?: boolean;
  includePanchanga?: boolean;
  includeYogas?: boolean;
  dashaDepth?: number;
}

export interface LiurenChartInput {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute?: number;
  second?: number;
  location?: string;
  calendarMode?: CalendarMode;
  timeMode?: TimeMode;
  lateZiPolicy?: LateZiPolicy;
  guiRenMode?: LiurenGuiRenMode;
  guiRenTable?: LiurenGuiRenTable;
  monthGeneralMode?: LiurenMonthGeneralMode;
  birthYearBranch?: number;
  querentGender?: Gender;
  querentAge?: number;
}

export interface QizhengSiyuChartInput {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute?: number;
  second?: number;
  gender: Gender;
  location?: string;
  latitudeDeg?: number;
  longitudeDeg?: number;
  calendarMode?: CalendarMode;
  timeMode?: TimeMode;
  lateZiPolicy?: LateZiPolicy;
  coordinateFrame?: QizhengCoordinateFrame;
  mansionSystem?: QizhengMansionSystem;
  ascendantMode?: QizhengAscendantMode;
  ziQiEpoch?: QizhengZiQiEpoch;
  targetYear?: number;
}

export const COMPILE_FENGSHUI_CHART_TOOL: V08McpToolDefinition = {
  name: 'compile_fengshui_chart',
  title: 'Compile Feng Shui Flying Star & Eight Mansions Chart',
  description:
    'Compile a deterministic Xuan Kong Fei Xing (Huyền Không Phi Tinh) and Bát Trạch (Eight Mansions) Feng Shui chart from exact compass facing bearing (24 Mountains / Nhị Thập Tứ Sơn) and construction period (San Yuan Periods 1..9): Base/Mountain/Facing star Lo Shu 9-palace grids, Replacement Star (Thế Quái / Kiêm Hướng) detection, annual & monthly flying star overlays, Ming Gua (Mệnh Quái) compatibility, and RFC 8785 JCS SHA-256 verification digest.',
  annotations: READ_ONLY_DETERMINISTIC_ANNOTATIONS,
  inputSchema: {
    type: 'object',
    required: ['facingDeg', 'constructionYear'],
    additionalProperties: false,
    properties: {
      facingDeg: {
        type: 'number',
        minimum: 0,
        exclusiveMaximum: 360,
        description:
          'Compass facing direction in degrees [0, 360) where 0=North (Tý), 90=East (Mão), 180=South (Ngọ), 270=West (Dậu).',
      },
      constructionYear: {
        type: 'integer',
        minimum: 1864,
        maximum: 2100,
        description:
          'Building completion or major renovation year (1864..2100) used to derive the San Yuan Xuan Kong Period (Vận 1..9).',
      },
      period: {
        type: 'integer',
        minimum: 1,
        maximum: 9,
        description:
          'Optional explicit Xuan Kong Period override (1..9); derived automatically from constructionYear when omitted.',
      },
      targetYear: {
        type: 'integer',
        minimum: 1900,
        maximum: 2100,
        description:
          'Optional transit year (1900..2100) for Annual Flying Star (Lưu Niên Phi Tinh) overlay.',
      },
      targetMonth: {
        type: 'integer',
        minimum: 1,
        maximum: 12,
        description:
          'Optional solar-term month (1=Dần/Lập Xuân..12=Sửu) for Monthly Flying Star overlay; requires targetYear.',
      },
      ownerBirthYear: {
        type: 'integer',
        minimum: 1900,
        maximum: 2100,
        description:
          'Optional resident birth year (1900..2100) for Bát Trạch Mệnh Quái (Ming Gua) compatibility; must be paired with ownerGender.',
      },
      ownerGender: {
        type: 'string',
        enum: [...GENDERS],
        description:
          'Resident biological gender ("male" or "female") for Bát Trạch Ming Gua; must be paired with ownerBirthYear.',
      },
      useReplacementStars: {
        type: 'boolean',
        default: false,
        description:
          'Apply Thế Quái (替卦 / Replacement Star) chart when facingDeg falls within +/-3 degrees of a 24-Mountain boundary (default false).',
      },
      school: {
        type: 'string',
        enum: [...FENGSHUI_SCHOOLS],
        default: 'combined',
        description:
          'Feng Shui analysis school: "xuan_kong_fei_xing", "bat_trach", or "combined" (default "combined").',
      },
      magneticDeclinationDeg: {
        type: 'number',
        minimum: -45,
        maximum: 45,
        default: 0,
        description:
          'Optional magnetic declination correction in degrees [-45, 45] added to convert magnetic bearing to true north (default 0).',
      },
      location: {
        type: 'string',
        maxLength: 120,
        description:
          'Optional Vietnam province, district, or city label for geographic metadata (default "Hà Nội").',
      },
    },
  },
  outputSchema: {
    type: 'object',
    required: ['contractVersion', 'period', 'facingMountain', 'sittingMountain', 'palaces', 'sha256'],
    properties: {
      contractVersion: {
        type: 'string',
        const: 'fengshui-v1',
        description: 'Versioned Feng Shui output contract identifier.',
      },
      period: {
        type: 'integer',
        minimum: 1,
        maximum: 9,
        description: 'Resolved San Yuan Xuan Kong Period (1..9).',
      },
      facingMountain: {
        type: 'string',
        description: 'Resolved 24-Mountain facing direction (Hướng Sơn).',
      },
      sittingMountain: {
        type: 'string',
        description: 'Resolved 24-Mountain sitting direction (Tọa Sơn).',
      },
      palaces: {
        type: 'array',
        minItems: 9,
        maxItems: 9,
        description: 'Nine Lo Shu palaces with Period, Mountain, and Facing flying stars.',
      },
      sha256: {
        type: 'string',
        pattern: '^[0-9a-f]{64}$',
        description: 'RFC 8785 JCS SHA-256 verification digest computed over payload excluding sha256.',
      },
    },
  },
  meta: {
    issue: '#12',
    version: '0.8.0',
    contractVersion: 'fengshui-v1',
    digestField: 'sha256',
    wasmOnly: true,
    goldenVectorFile: 'fengshui_golden_vectors.json',
  },
};

export const COMPILE_JYOTISH_CHART_TOOL: V08McpToolDefinition = {
  name: 'compile_jyotish_chart',
  title: 'Compile Jyotish (Vedic Astrology) Chart',
  description:
    'Compile a deterministic Jyotish (Vedic astrology) chart using NASA JPL DE440s (SVNEPH02) and Sidereal Ayanamsa: D1 Rashi (Whole Sign), 9 Navagrahas (Sun..Saturn + Mean/True Rahu & Ketu), Parashara dignities, 27 Nakshatras & Padas, Shodashvarga divisional charts (D1..D60), Bhinnashtakavarga & Sarvashtakavarga, Vedic Panchanga, classical Yogas, 120-year Vimshottari Dasha (Mahadasha/Antardasha/Pratyantardasha), and RFC 8785 JCS SHA-256 verification digest.',
  annotations: READ_ONLY_DETERMINISTIC_ANNOTATIONS,
  inputSchema: {
    type: 'object',
    required: ['birth'],
    additionalProperties: false,
    properties: {
      birth: {
        type: 'object',
        required: ['utcIso', 'latitudeDeg', 'longitudeDeg'],
        additionalProperties: false,
        description: 'Birth instant in UTC ISO-8601 format paired with WGS-84 coordinates.',
        properties: {
          name: {
            type: 'string',
            maxLength: 120,
            description: 'Optional display label for the native (max 120 chars).',
          },
          utcIso: {
            type: 'string',
            format: 'date-time',
            description:
              'Birth timestamp in ISO-8601 date-time with explicit UTC/offset suffix within 1900..2100.',
          },
          latitudeDeg: {
            type: 'number',
            minimum: -90,
            maximum: 90,
            description: 'Geographic latitude in decimal degrees [-90, 90] (North positive).',
          },
          longitudeDeg: {
            type: 'number',
            minimum: -180,
            maximum: 180,
            description: 'Geographic longitude in decimal degrees [-180, 180] (East positive).',
          },
          elevationMeters: {
            type: 'number',
            minimum: -500,
            maximum: 9000,
            default: 0,
            description: 'Optional observer elevation above mean sea level in meters (default 0).',
          },
          timezoneId: {
            type: 'string',
            maxLength: 64,
            description: 'Optional IANA timezone identifier for metadata annotation.',
          },
        },
      },
      targetUtcIso: {
        type: 'string',
        format: 'date-time',
        description:
          'Optional target UTC ISO-8601 timestamp for active Vimshottari Dasha lookup within 1900..2100.',
      },
      ayanamsa: {
        type: 'string',
        enum: [...JYOTISH_AYANAMSAS],
        default: 'sidereal_lahiri',
        description:
          'Sidereal ayanamsa model (default "sidereal_lahiri"; accepts both canonical and short aliases).',
      },
      nodeMode: {
        type: 'string',
        enum: [...JYOTISH_NODE_MODES],
        default: 'mean',
        description: 'Rahu/Ketu lunar node mode: "mean" (default) or "true".',
      },
      vargas: {
        type: 'array',
        minItems: 1,
        maxItems: 14,
        uniqueItems: true,
        items: {
          type: 'string',
          enum: [...JYOTISH_VARGAS],
        },
        description:
          'Optional subset of Parashara divisional charts to compute (default ["D1", "D9", "D10"]).',
      },
      includeAshtakavarga: {
        type: 'boolean',
        default: false,
        description: 'Include Bhinnashtakavarga (BAV) and Sarvashtakavarga (SAV) bindu matrices (default false).',
      },
      includePanchanga: {
        type: 'boolean',
        default: true,
        description: 'Include Vedic Panchanga (Tithi, Vara, Nakshatra, Yoga, Karana; default true).',
      },
      includeYogas: {
        type: 'boolean',
        default: true,
        description: 'Include deterministic Parashara planetary Yoga detections (default true).',
      },
      dashaDepth: {
        type: 'integer',
        minimum: 1,
        maximum: 3,
        default: 2,
        description:
          'Vimshottari Dasha nesting depth: 1=Mahadasha, 2=Antardasha (default), 3=Pratyantardasha.',
      },
    },
  },
  outputSchema: {
    type: 'object',
    required: ['contractVersion', 'ephemerisSource', 'ayanamsaMode', 'lagna', 'grahas', 'vimshottariDasha', 'sha256'],
    properties: {
      contractVersion: {
        type: 'string',
        enum: ['jyotish-v1', 'jyotish-v2'],
        description: 'Jyotish output contract identifier.',
      },
      ephemerisSource: {
        type: 'string',
        description: 'Astronomical ephemeris provenance (SVNEPH02_JPL_DE440S or analytical fallback).',
      },
      ayanamsaMode: {
        type: 'string',
        description: 'Resolved sidereal ayanamsa identifier.',
      },
      lagna: {
        type: 'object',
        description: 'Ascendant (Lagna) placement across D1 and requested Vargas.',
      },
      grahas: {
        type: 'array',
        minItems: 9,
        maxItems: 9,
        description: 'Nine Vedic Navagrahas (Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn, Rahu, Ketu).',
      },
      vimshottariDasha: {
        type: 'object',
        description: '120-year Vimshottari Dasha timeline and active period at targetUtcIso.',
      },
      sha256: {
        type: 'string',
        pattern: '^[0-9a-f]{64}$',
        description: 'RFC 8785 JCS SHA-256 verification digest computed over payload excluding sha256.',
      },
    },
  },
  meta: {
    issue: '#14',
    version: '0.8.0',
    contractVersion: 'jyotish-v2',
    digestField: 'sha256',
    wasmOnly: true,
    goldenVectorFile: 'jyotish_golden_vectors.json',
  },
};

export const CAST_LIUREN_CHART_TOOL: V08McpToolDefinition = {
  name: 'cast_liuren_chart',
  title: 'Cast Da Liu Ren (Đại Lục Nhâm) Divination Chart',
  description:
    'Cast a deterministic Da Liu Ren (Đại Lục Nhâm) chart using NASA JPL DE440s Mid-Solar-Terms (Trung Khí / Nguyệt Tướng), historical Vietnam timezones, and True Solar Time: Heaven & Earth Plates (Thiên/Địa Bàn), Four Lessons (Tứ Khóa), Three Transmissions (Tam Truyền via Cửu Tông Môn — Tặc Khắc, Tỷ Dụng, Thiệp Hại, Dao Khắc, Mão Tinh, Biệt Trách, Bát Chuyên, Phục Ngâm, Phản Ngâm), Twelve Heavenly Generals (Thập Nhị Thiên Tướng), Tuần Không, and RFC 8785 JCS SHA-256 digest.',
  annotations: READ_ONLY_DETERMINISTIC_ANNOTATIONS,
  inputSchema: {
    type: 'object',
    required: ['year', 'month', 'day', 'hour'],
    additionalProperties: false,
    properties: {
      year: {
        type: 'integer',
        minimum: 1900,
        maximum: 2100,
        description: 'Gregorian casting year within the NASA JPL DE440s window (1900..2100).',
      },
      month: {
        type: 'integer',
        minimum: 1,
        maximum: 12,
        description: 'Gregorian casting month (1..12).',
      },
      day: {
        type: 'integer',
        minimum: 1,
        maximum: 31,
        description: 'Gregorian day of month (validated against real civil calendar including leap years).',
      },
      hour: {
        type: 'integer',
        minimum: 0,
        maximum: 23,
        description: 'Local civil casting hour (0..23).',
      },
      minute: {
        type: 'integer',
        minimum: 0,
        maximum: 59,
        default: 0,
        description: 'Local civil casting minute (0..59, default 0).',
      },
      second: {
        type: 'integer',
        minimum: 0,
        maximum: 59,
        default: 0,
        description: 'Local civil casting second (0..59, default 0).',
      },
      location: {
        type: 'string',
        maxLength: 120,
        description: 'Casting location in Vietnam (province, district, or historical alias; default "Hà Nội").',
      },
      calendarMode: {
        type: 'string',
        enum: [...CALENDAR_MODES],
        default: 'VN_HISTORICAL',
        description: 'Calendar and historical timezone regime (default "VN_HISTORICAL").',
      },
      timeMode: {
        type: 'string',
        enum: [...TIME_MODES],
        default: 'true-solar',
        description: 'Clock basis for Hour Branch (Chi Giờ) determination: "true-solar" (default) or "civil".',
      },
      lateZiPolicy: {
        type: 'string',
        enum: [...LATE_ZI_POLICIES],
        default: 'next-day',
        description: 'Late Zi (23:00-24:00) day stem-branch rollover policy (default "next-day").',
      },
      guiRenMode: {
        type: 'string',
        enum: [...LIUREN_GUIREN_MODES],
        default: 'day_night_auto',
        description:
          'Thiên Ất Quý Nhân polarity selection: "day_night_auto" (default), "day" (Trú Quý), or "night" (Dạ Quý).',
      },
      guiRenTable: {
        type: 'string',
        enum: [...LIUREN_GUIREN_TABLES],
        default: 'classical_jia_wu_geng',
        description:
          'Classical Nobleman day-stem formula: "classical_jia_wu_geng" (Giáp Mậu Canh Ngưu Dương, default) or "niunian_variant".',
      },
      monthGeneralMode: {
        type: 'string',
        enum: [...LIUREN_MONTH_GENERAL_MODES],
        default: 'zhongqi_true',
        description:
          'Nguyệt Tướng (Monthly General) basis: "zhongqi_true" (JPL DE440s Mid-Solar-Term, default) or "lunar_month".',
      },
      birthYearBranch: {
        type: 'integer',
        minimum: 0,
        maximum: 11,
        description: 'Optional querent Bản Mệnh birth-year Earthly Branch index (0=Tý..11=Hợi).',
      },
      querentGender: {
        type: 'string',
        enum: [...GENDERS],
        description: 'Optional querent gender ("male" or "female") for Hành Niên palace; required if querentAge is set.',
      },
      querentAge: {
        type: 'integer',
        minimum: 1,
        maximum: 130,
        description: 'Optional nominal East Asian age (tuổi mụ, 1..130) for Hành Niên; requires querentGender.',
      },
    },
  },
  outputSchema: {
    type: 'object',
    required: ['monthGeneral', 'fourLessons', 'threeTransmissions', 'zongMenRule', 'heavenPlate', 'digest'],
    properties: {
      monthGeneral: {
        type: 'object',
        description: 'Resolved Nguyệt Tướng (Monthly General) branch and solar term provenance.',
      },
      fourLessons: {
        type: 'array',
        minItems: 4,
        maxItems: 4,
        description: 'Four Lessons (Tứ Khóa) derived from day stem-branch and Heaven Plate.',
      },
      threeTransmissions: {
        type: 'array',
        minItems: 3,
        maxItems: 3,
        description: 'Three Transmissions (Sơ, Trung, Mạt Truyền) with Six Relatives and Generals.',
      },
      zongMenRule: {
        type: 'string',
        description: 'Matched Cửu Tông Môn derivation rule identifier.',
      },
      heavenPlate: {
        type: 'array',
        minItems: 12,
        maxItems: 12,
        description: '12-palace Heaven Plate overlaid on the fixed Earth Plate with 12 Generals.',
      },
      digest: {
        type: 'string',
        pattern: '^[0-9a-f]{64}$',
        description: 'RFC 8785 JCS SHA-256 verification digest computed over payload excluding digest.',
      },
    },
  },
  meta: {
    issue: '#15',
    version: '0.8.0',
    contractVersion: 'liuren-v1',
    digestField: 'digest',
    wasmOnly: true,
    goldenVectorFile: 'liuren_golden_vectors.json',
  },
};

export const COMPILE_QIZHENG_SIYU_CHART_TOOL: V08McpToolDefinition = {
  name: 'compile_qizheng_siyu_chart',
  title: 'Compile Qi Zheng Si Yu (Thất Chính Tứ Dư) Chart',
  description:
    'Compile a deterministic Qi Zheng Si Yu (Thất Chính Tứ Dư — Seven Governors & Four Remainders) horoscopic chart backed by NASA JPL DE440s (SVNEPH02): 7 classical planets (Sun, Moon, Mercury, Venus, Mars, Jupiter, Saturn) + 4 Remainders (La Hầu/Rahu, Kế Đô/Ketu, Tử Khí/Zi Qi, Nguyệt Bột/Lunar Apogee), 28 Lunar Mansions (Nhị Thập Bát Tú), 12 Palaces (Thập Nhị Cung), Mệnh Độ/Thân Độ, Hóa Diệu & Thần Sát, Động Hạn/Đại Hạn planetary periods, and RFC 8785 JCS SHA-256 digest.',
  annotations: READ_ONLY_DETERMINISTIC_ANNOTATIONS,
  inputSchema: {
    type: 'object',
    required: ['year', 'month', 'day', 'hour', 'gender'],
    additionalProperties: false,
    properties: {
      year: {
        type: 'integer',
        minimum: 1900,
        maximum: 2100,
        description: 'Gregorian birth year within the NASA JPL DE440s window (1900..2100).',
      },
      month: {
        type: 'integer',
        minimum: 1,
        maximum: 12,
        description: 'Gregorian birth month (1..12).',
      },
      day: {
        type: 'integer',
        minimum: 1,
        maximum: 31,
        description: 'Gregorian birth day (validated against real civil calendar including leap years).',
      },
      hour: {
        type: 'integer',
        minimum: 0,
        maximum: 23,
        description: 'Local civil birth hour (0..23).',
      },
      minute: {
        type: 'integer',
        minimum: 0,
        maximum: 59,
        default: 0,
        description: 'Local civil birth minute (0..59, default 0).',
      },
      second: {
        type: 'integer',
        minimum: 0,
        maximum: 59,
        default: 0,
        description: 'Local civil birth second (0..59, default 0).',
      },
      gender: {
        type: 'string',
        enum: [...GENDERS],
        description: 'Biological gender ("male" or "female") for planetary period direction and Shen Sha.',
      },
      location: {
        type: 'string',
        maxLength: 120,
        description: 'Birthplace in Vietnam (province, district, or alias; default "Hà Nội" when lat/lon omitted).',
      },
      latitudeDeg: {
        type: 'number',
        minimum: -90,
        maximum: 90,
        description: 'Optional explicit WGS-84 latitude [-90, 90]; must be paired with longitudeDeg.',
      },
      longitudeDeg: {
        type: 'number',
        minimum: -180,
        maximum: 180,
        description: 'Optional explicit WGS-84 longitude [-180, 180]; must be paired with latitudeDeg.',
      },
      calendarMode: {
        type: 'string',
        enum: [...CALENDAR_MODES],
        default: 'VN_HISTORICAL',
        description: 'Calendar and historical timezone regime (default "VN_HISTORICAL").',
      },
      timeMode: {
        type: 'string',
        enum: [...TIME_MODES],
        default: 'true-solar',
        description: 'Clock basis for solar hour & Can-Chi pillars: "true-solar" (default) or "civil".',
      },
      lateZiPolicy: {
        type: 'string',
        enum: [...LATE_ZI_POLICIES],
        default: 'next-day',
        description: 'Late Zi (23:00-24:00) day rollover policy (default "next-day").',
      },
      coordinateFrame: {
        type: 'string',
        enum: [...QIZHENG_COORDINATE_FRAMES],
        default: 'tropical_ecliptic',
        description:
          'Coordinate frame for 12-Palace & 28-Mansion projection: "tropical_ecliptic" (default), "equatorial_j2000", or "sidereal_mansion".',
      },
      mansionSystem: {
        type: 'string',
        enum: [...QIZHENG_MANSION_SYSTEMS],
        default: 'modern_true_j2000',
        description:
          '28 Lunar Mansion boundary system: "modern_true_j2000" (default), "gu_du_classical", or "guozheng_ming".',
      },
      ascendantMode: {
        type: 'string',
        enum: [...QIZHENG_ASCENDANT_MODES],
        default: 'mao_an_ming_solar',
        description:
          'Mệnh Cung anchor rule: "mao_an_ming_solar" (classical Mão An Mệnh, default) or "true_ecliptic_ascendant".',
      },
      ziQiEpoch: {
        type: 'string',
        enum: [...QIZHENG_ZIQI_EPOCHS],
        default: 'guo_lao_xing_zong',
        description:
          'Reference epoch for the 28-year Tử Khí (Zi Qi) virtual body: "guo_lao_xing_zong" (default) or "qizheng_siyu_standard".',
      },
      targetYear: {
        type: 'integer',
        minimum: 1900,
        maximum: 2100,
        description: 'Optional transit / Hành Hạn target year (1900..2100).',
      },
    },
  },
  outputSchema: {
    type: 'object',
    required: ['contractVersion', 'ephemerisSource', 'bodies', 'palaces', 'mansions', 'sha256'],
    properties: {
      contractVersion: {
        type: 'string',
        const: 'qizheng-siyu-v1',
        description: 'Qi Zheng Si Yu output contract identifier.',
      },
      ephemerisSource: {
        type: 'string',
        description: 'Astronomical ephemeris provenance (SVNEPH02_JPL_DE440S or analytical fallback).',
      },
      bodies: {
        type: 'array',
        minItems: 11,
        maxItems: 11,
        description: 'Eleven celestial bodies: 7 Governors (Thất Chính) + 4 Remainders (Tứ Dư).',
      },
      palaces: {
        type: 'array',
        minItems: 12,
        maxItems: 12,
        description: 'Twelve Qi Zheng Si Yu palaces anchored at Mệnh Cung.',
      },
      mansions: {
        type: 'array',
        minItems: 28,
        maxItems: 28,
        description: 'Twenty-Eight Lunar Mansions (Nhị Thập Bát Tú) degree boundaries and occupants.',
      },
      sha256: {
        type: 'string',
        pattern: '^[0-9a-f]{64}$',
        description: 'RFC 8785 JCS SHA-256 verification digest computed over payload excluding sha256.',
      },
    },
  },
  meta: {
    issue: '#13',
    version: '0.8.0',
    contractVersion: 'qizheng-siyu-v1',
    digestField: 'sha256',
    wasmOnly: true,
    goldenVectorFile: 'qizheng_golden_vectors.json',
  },
};

export const V08_MCP_TOOLS: readonly V08McpToolDefinition[] = [
  COMPILE_FENGSHUI_CHART_TOOL,
  COMPILE_JYOTISH_CHART_TOOL,
  CAST_LIUREN_CHART_TOOL,
  COMPILE_QIZHENG_SIYU_CHART_TOOL,
];

export const V08_MCP_TOOL_MAP: Readonly<Record<V08ToolName, V08McpToolDefinition>> = {
  compile_fengshui_chart: COMPILE_FENGSHUI_CHART_TOOL,
  compile_jyotish_chart: COMPILE_JYOTISH_CHART_TOOL,
  cast_liuren_chart: CAST_LIUREN_CHART_TOOL,
  compile_qizheng_siyu_chart: COMPILE_QIZHENG_SIYU_CHART_TOOL,
};

export const V08_WASM_ONLY_TOOLS: ReadonlySet<V08ToolName> = new Set(V08_TOOL_NAMES);

/** String-enum field names introduced by v0.8.0 schemas for tools.ts pre-serialization guards. */
export const V08_STRING_ENUM_FIELDS: ReadonlySet<string> = new Set([
  'school',
  'ownerGender',
  'ayanamsa',
  'nodeMode',
  'guiRenMode',
  'guiRenTable',
  'monthGeneralMode',
  'querentGender',
  'coordinateFrame',
  'mansionSystem',
  'ascendantMode',
  'ziQiEpoch',
]);

/** Strip internal tracking metadata to produce a pure MCP 2025-06-18 `tools/list` wire entry. */
export function toMcpWireToolDefinition(def: V08McpToolDefinition): Mcp2025WireToolDefinition {
  return {
    name: def.name,
    title: def.title,
    description: def.description,
    inputSchema: def.inputSchema,
    outputSchema: def.outputSchema,
    annotations: def.annotations,
  };
}

// ---------------------------------------------------------------------------
// Strict Runtime Input Validators (zero dependencies, fail-closed)
// ---------------------------------------------------------------------------

function assertPlainObject(val: unknown, label: string): Record<string, unknown> {
  if (val === null || typeof val !== 'object' || Array.isArray(val)) {
    throw new RangeError(`Field '${label}' must be a non-null JSON object`);
  }
  return val as Record<string, unknown>;
}

function assertAllowedKeys(
  obj: Record<string, unknown>,
  allowed: ReadonlySet<string>,
  prefix = '',
): void {
  for (const [key, value] of Object.entries(obj)) {
    const field = prefix ? `${prefix}.${key}` : key;
    if (value === null) {
      throw new RangeError(`Field '${field}' must not be null`);
    }
    if (!allowed.has(key)) {
      throw new RangeError(`Unknown field '${field}' is not permitted (additionalProperties: false)`);
    }
  }
}

function readInteger(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: true,
  prefix?: string,
): number;
function readInteger(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: false,
  prefix?: string,
): number | undefined;
function readInteger(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: boolean,
  prefix = '',
): number | undefined {
  const field = prefix ? `${prefix}.${key}` : key;
  const val = obj[key];
  if (val === undefined) {
    if (required) throw new RangeError(`Missing required integer field '${field}'`);
    return undefined;
  }
  if (typeof val !== 'number' || !Number.isInteger(val) || val < min || val > max) {
    throw new RangeError(`Field '${field}' must be an integer in [${min}, ${max}], got ${String(val)}`);
  }
  return val;
}

function readNumber(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: true,
  opts?: { exclusiveMax?: boolean; prefix?: string },
): number;
function readNumber(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: false,
  opts?: { exclusiveMax?: boolean; prefix?: string },
): number | undefined;
function readNumber(
  obj: Record<string, unknown>,
  key: string,
  min: number,
  max: number,
  required: boolean,
  opts: { exclusiveMax?: boolean; prefix?: string } = {},
): number | undefined {
  const field = opts.prefix ? `${opts.prefix}.${key}` : key;
  const val = obj[key];
  if (val === undefined) {
    if (required) throw new RangeError(`Missing required number field '${field}'`);
    return undefined;
  }
  const upperBad = opts.exclusiveMax ? (val as number) >= max : (val as number) > max;
  if (typeof val !== 'number' || !Number.isFinite(val) || val < min || upperBad) {
    const bracket = opts.exclusiveMax ? `[${min}, ${max})` : `[${min}, ${max}]`;
    throw new RangeError(`Field '${field}' must be a finite number in ${bracket}, got ${String(val)}`);
  }
  return val;
}

function readCleanString(
  obj: Record<string, unknown>,
  key: string,
  maxLength: number,
  required: true,
  prefix?: string,
): string;
function readCleanString(
  obj: Record<string, unknown>,
  key: string,
  maxLength: number,
  required: false,
  prefix?: string,
): string | undefined;
function readCleanString(
  obj: Record<string, unknown>,
  key: string,
  maxLength: number,
  required: boolean,
  prefix = '',
): string | undefined {
  const field = prefix ? `${prefix}.${key}` : key;
  const val = obj[key];
  if (val === undefined) {
    if (required) throw new RangeError(`Missing required string field '${field}'`);
    return undefined;
  }
  if (typeof val !== 'string') {
    throw new RangeError(`Field '${field}' must be a string, got ${typeof val}`);
  }
  for (let i = 0; i < val.length; i++) {
    const code = val.charCodeAt(i);
    if (code < 32 || code === 127) {
      throw new RangeError(`Field '${field}' contains forbidden control characters`);
    }
  }
  const trimmed = val.trim();
  if (trimmed.length === 0) {
    throw new RangeError(`Field '${field}' must be a non-empty string`);
  }
  if (trimmed.length > maxLength) {
    throw new RangeError(`Field '${field}' exceeds maximum length ${maxLength}`);
  }
  return trimmed;
}

function readBoolean(
  obj: Record<string, unknown>,
  key: string,
  prefix = '',
): boolean | undefined {
  const field = prefix ? `${prefix}.${key}` : key;
  const val = obj[key];
  if (val === undefined) return undefined;
  if (typeof val !== 'boolean') {
    throw new RangeError(`Field '${field}' must be a boolean, got ${typeof val}`);
  }
  return val;
}

function readEnum<T extends string>(
  obj: Record<string, unknown>,
  key: string,
  allowed: readonly T[],
  required: true,
  prefix?: string,
): T;
function readEnum<T extends string>(
  obj: Record<string, unknown>,
  key: string,
  allowed: readonly T[],
  required: false,
  prefix?: string,
): T | undefined;
function readEnum<T extends string>(
  obj: Record<string, unknown>,
  key: string,
  allowed: readonly T[],
  required: boolean,
  prefix = '',
): T | undefined {
  const field = prefix ? `${prefix}.${key}` : key;
  const val = obj[key];
  if (val === undefined) {
    if (required) throw new RangeError(`Missing required enum field '${field}'`);
    return undefined;
  }
  if (typeof val !== 'string' || !(allowed as readonly string[]).includes(val)) {
    const shown = typeof val === 'string' ? (val.length > 64 ? `${val.slice(0, 61)}...` : val) : typeof val;
    throw new RangeError(`Invalid ${field}: ${shown} (expected one of ${allowed.join(', ')})`);
  }
  return val as T;
}

function validateIsoUtcDateTime(raw: string, field: string): string {
  const m = ISO_8601_UTC_DATETIME_REGEX.exec(raw);
  if (!m) {
    throw new RangeError(
      `Field '${field}' must be an ISO-8601 date-time with timezone (e.g. 1995-08-18T05:30:00Z)`,
    );
  }
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  const hour = Number(m[4]);
  const minute = Number(m[5]);
  const second = Number(m[6]);
  if (year < 1900 || year > 2100) {
    throw new RangeError(`Field '${field}' year ${year} is outside the NASA JPL DE440s range [1900, 2100]`);
  }
  if (!isValidCivilDate(year, month, day)) {
    throw new RangeError(`Field '${field}' has invalid civil calendar date ${m[1]}-${m[2]}-${m[3]}`);
  }
  if (hour > 23 || minute > 59 || second > 59) {
    throw new RangeError(`Field '${field}' has invalid clock time ${m[4]}:${m[5]}:${m[6]}`);
  }
  const tz = m[8]!;
  if (tz !== 'Z') {
    const tzH = Number(tz.slice(1, 3));
    const tzM = Number(tz.slice(4, 6));
    if (tzH > 14 || tzM > 59 || (tzH === 14 && tzM > 0)) {
      throw new RangeError(`Field '${field}' has invalid timezone offset ${tz}`);
    }
  }
  if (!Number.isFinite(Date.parse(raw))) {
    throw new RangeError(`Field '${field}' failed ISO-8601 timestamp parsing`);
  }
  return raw;
}

const FENGSHUI_ALLOWED_KEYS = new Set([
  'facingDeg',
  'constructionYear',
  'period',
  'targetYear',
  'targetMonth',
  'ownerBirthYear',
  'ownerGender',
  'useReplacementStars',
  'school',
  'magneticDeclinationDeg',
  'location',
]);

export function validateFengshuiInput(raw: unknown): FengshuiChartInput {
  const obj = assertPlainObject(raw, 'arguments');
  assertAllowedKeys(obj, FENGSHUI_ALLOWED_KEYS);

  const facingDeg = readNumber(obj, 'facingDeg', 0, 360, true, { exclusiveMax: true });
  const constructionYear = readInteger(obj, 'constructionYear', 1864, 2100, true);
  const period = readInteger(obj, 'period', 1, 9, false);
  const targetYear = readInteger(obj, 'targetYear', 1900, 2100, false);
  const targetMonth = readInteger(obj, 'targetMonth', 1, 12, false);
  const ownerBirthYear = readInteger(obj, 'ownerBirthYear', 1900, 2100, false);
  const ownerGender = readEnum(obj, 'ownerGender', GENDERS, false);
  const useReplacementStars = readBoolean(obj, 'useReplacementStars');
  const school = readEnum(obj, 'school', FENGSHUI_SCHOOLS, false);
  const magneticDeclinationDeg = readNumber(obj, 'magneticDeclinationDeg', -45, 45, false);
  const location = readCleanString(obj, 'location', 120, false);

  if (targetMonth !== undefined && targetYear === undefined) {
    throw new RangeError("Field 'targetMonth' requires 'targetYear' to be specified");
  }
  if ((ownerBirthYear === undefined) !== (ownerGender === undefined)) {
    throw new RangeError("Fields 'ownerBirthYear' and 'ownerGender' must be provided together");
  }

  const out: FengshuiChartInput = { facingDeg, constructionYear };
  if (period !== undefined) out.period = period;
  if (targetYear !== undefined) out.targetYear = targetYear;
  if (targetMonth !== undefined) out.targetMonth = targetMonth;
  if (ownerBirthYear !== undefined) out.ownerBirthYear = ownerBirthYear;
  if (ownerGender !== undefined) out.ownerGender = ownerGender;
  if (useReplacementStars !== undefined) out.useReplacementStars = useReplacementStars;
  if (school !== undefined) out.school = school;
  if (magneticDeclinationDeg !== undefined) out.magneticDeclinationDeg = magneticDeclinationDeg;
  if (location !== undefined) out.location = location;
  return out;
}

const JYOTISH_ALLOWED_KEYS = new Set([
  'birth',
  'targetUtcIso',
  'ayanamsa',
  'nodeMode',
  'vargas',
  'includeAshtakavarga',
  'includePanchanga',
  'includeYogas',
  'dashaDepth',
]);

const JYOTISH_BIRTH_ALLOWED_KEYS = new Set([
  'name',
  'utcIso',
  'latitudeDeg',
  'longitudeDeg',
  'elevationMeters',
  'timezoneId',
]);

export function validateJyotishInput(raw: unknown): JyotishChartInput {
  const obj = assertPlainObject(raw, 'arguments');
  assertAllowedKeys(obj, JYOTISH_ALLOWED_KEYS);

  const birthObj = assertPlainObject(obj.birth, 'birth');
  assertAllowedKeys(birthObj, JYOTISH_BIRTH_ALLOWED_KEYS, 'birth');

  const utcIsoRaw = readCleanString(birthObj, 'utcIso', 64, true, 'birth');
  const utcIso = validateIsoUtcDateTime(utcIsoRaw, 'birth.utcIso');
  const latitudeDeg = readNumber(birthObj, 'latitudeDeg', -90, 90, true, { prefix: 'birth' });
  const longitudeDeg = readNumber(birthObj, 'longitudeDeg', -180, 180, true, { prefix: 'birth' });
  const name = readCleanString(birthObj, 'name', 120, false, 'birth');
  const elevationMeters = readNumber(birthObj, 'elevationMeters', -500, 9000, false, {
    prefix: 'birth',
  });
  const timezoneId = readCleanString(birthObj, 'timezoneId', 64, false, 'birth');

  const birth: JyotishBirthMomentInput = { utcIso, latitudeDeg, longitudeDeg };
  if (name !== undefined) birth.name = name;
  if (elevationMeters !== undefined) birth.elevationMeters = elevationMeters;
  if (timezoneId !== undefined) birth.timezoneId = timezoneId;

  const targetUtcIsoRaw = readCleanString(obj, 'targetUtcIso', 64, false);
  const targetUtcIso =
    targetUtcIsoRaw !== undefined ? validateIsoUtcDateTime(targetUtcIsoRaw, 'targetUtcIso') : undefined;
  const ayanamsa = readEnum(obj, 'ayanamsa', JYOTISH_AYANAMSAS, false);
  const nodeMode = readEnum(obj, 'nodeMode', JYOTISH_NODE_MODES, false);
  const includeAshtakavarga = readBoolean(obj, 'includeAshtakavarga');
  const includePanchanga = readBoolean(obj, 'includePanchanga');
  const includeYogas = readBoolean(obj, 'includeYogas');
  const dashaDepth = readInteger(obj, 'dashaDepth', 1, 3, false);

  let vargas: JyotishVarga[] | undefined;
  if (obj.vargas !== undefined) {
    if (!Array.isArray(obj.vargas) || obj.vargas.length < 1 || obj.vargas.length > JYOTISH_VARGAS.length) {
      throw new RangeError(
        `Field 'vargas' must be a non-empty array of 1..${JYOTISH_VARGAS.length} divisional chart IDs`,
      );
    }
    const seen = new Set<string>();
    const parsed: JyotishVarga[] = [];
    for (let i = 0; i < obj.vargas.length; i++) {
      const item: unknown = obj.vargas[i];
      if (typeof item !== 'string' || !(JYOTISH_VARGAS as readonly string[]).includes(item)) {
        throw new RangeError(`Invalid vargas[${i}]: ${String(item)} (expected D1..D60)`);
      }
      if (seen.has(item)) {
        throw new RangeError(`Duplicate varga '${item}' in field 'vargas' (uniqueItems: true)`);
      }
      seen.add(item);
      parsed.push(item as JyotishVarga);
    }
    vargas = parsed;
  }

  const out: JyotishChartInput = { birth };
  if (targetUtcIso !== undefined) out.targetUtcIso = targetUtcIso;
  if (ayanamsa !== undefined) out.ayanamsa = ayanamsa;
  if (nodeMode !== undefined) out.nodeMode = nodeMode;
  if (vargas !== undefined) out.vargas = vargas;
  if (includeAshtakavarga !== undefined) out.includeAshtakavarga = includeAshtakavarga;
  if (includePanchanga !== undefined) out.includePanchanga = includePanchanga;
  if (includeYogas !== undefined) out.includeYogas = includeYogas;
  if (dashaDepth !== undefined) out.dashaDepth = dashaDepth;
  return out;
}

const LIUREN_ALLOWED_KEYS = new Set([
  'year',
  'month',
  'day',
  'hour',
  'minute',
  'second',
  'location',
  'calendarMode',
  'timeMode',
  'lateZiPolicy',
  'guiRenMode',
  'guiRenTable',
  'monthGeneralMode',
  'birthYearBranch',
  'querentGender',
  'querentAge',
]);

export function validateLiurenInput(raw: unknown): LiurenChartInput {
  const obj = assertPlainObject(raw, 'arguments');
  assertAllowedKeys(obj, LIUREN_ALLOWED_KEYS);

  const year = readInteger(obj, 'year', 1900, 2100, true);
  const month = readInteger(obj, 'month', 1, 12, true);
  const day = readInteger(obj, 'day', 1, 31, true);
  if (!isValidCivilDate(year, month, day)) {
    throw new RangeError(`Invalid civil calendar date: ${year}-${month}-${day}`);
  }
  const hour = readInteger(obj, 'hour', 0, 23, true);
  const minute = readInteger(obj, 'minute', 0, 59, false);
  const second = readInteger(obj, 'second', 0, 59, false);
  const location = readCleanString(obj, 'location', 120, false);
  const calendarMode = readEnum(obj, 'calendarMode', CALENDAR_MODES, false);
  const timeMode = readEnum(obj, 'timeMode', TIME_MODES, false);
  const lateZiPolicy = readEnum(obj, 'lateZiPolicy', LATE_ZI_POLICIES, false);
  const guiRenMode = readEnum(obj, 'guiRenMode', LIUREN_GUIREN_MODES, false);
  const guiRenTable = readEnum(obj, 'guiRenTable', LIUREN_GUIREN_TABLES, false);
  const monthGeneralMode = readEnum(obj, 'monthGeneralMode', LIUREN_MONTH_GENERAL_MODES, false);
  const birthYearBranch = readInteger(obj, 'birthYearBranch', 0, 11, false);
  const querentGender = readEnum(obj, 'querentGender', GENDERS, false);
  const querentAge = readInteger(obj, 'querentAge', 1, 130, false);

  if (querentAge !== undefined && querentGender === undefined) {
    throw new RangeError("Field 'querentAge' requires 'querentGender' to be specified");
  }

  const out: LiurenChartInput = { year, month, day, hour };
  if (minute !== undefined) out.minute = minute;
  if (second !== undefined) out.second = second;
  if (location !== undefined) out.location = location;
  if (calendarMode !== undefined) out.calendarMode = calendarMode;
  if (timeMode !== undefined) out.timeMode = timeMode;
  if (lateZiPolicy !== undefined) out.lateZiPolicy = lateZiPolicy;
  if (guiRenMode !== undefined) out.guiRenMode = guiRenMode;
  if (guiRenTable !== undefined) out.guiRenTable = guiRenTable;
  if (monthGeneralMode !== undefined) out.monthGeneralMode = monthGeneralMode;
  if (birthYearBranch !== undefined) out.birthYearBranch = birthYearBranch;
  if (querentGender !== undefined) out.querentGender = querentGender;
  if (querentAge !== undefined) out.querentAge = querentAge;
  return out;
}

const QIZHENG_ALLOWED_KEYS = new Set([
  'year',
  'month',
  'day',
  'hour',
  'minute',
  'second',
  'gender',
  'location',
  'latitudeDeg',
  'longitudeDeg',
  'calendarMode',
  'timeMode',
  'lateZiPolicy',
  'coordinateFrame',
  'mansionSystem',
  'ascendantMode',
  'ziQiEpoch',
  'targetYear',
]);

export function validateQizhengSiyuInput(raw: unknown): QizhengSiyuChartInput {
  const obj = assertPlainObject(raw, 'arguments');
  assertAllowedKeys(obj, QIZHENG_ALLOWED_KEYS);

  const year = readInteger(obj, 'year', 1900, 2100, true);
  const month = readInteger(obj, 'month', 1, 12, true);
  const day = readInteger(obj, 'day', 1, 31, true);
  if (!isValidCivilDate(year, month, day)) {
    throw new RangeError(`Invalid civil calendar date: ${year}-${month}-${day}`);
  }
  const hour = readInteger(obj, 'hour', 0, 23, true);
  const minute = readInteger(obj, 'minute', 0, 59, false);
  const second = readInteger(obj, 'second', 0, 59, false);
  const gender = readEnum(obj, 'gender', GENDERS, true);
  const location = readCleanString(obj, 'location', 120, false);
  const latitudeDeg = readNumber(obj, 'latitudeDeg', -90, 90, false);
  const longitudeDeg = readNumber(obj, 'longitudeDeg', -180, 180, false);
  const calendarMode = readEnum(obj, 'calendarMode', CALENDAR_MODES, false);
  const timeMode = readEnum(obj, 'timeMode', TIME_MODES, false);
  const lateZiPolicy = readEnum(obj, 'lateZiPolicy', LATE_ZI_POLICIES, false);
  const coordinateFrame = readEnum(obj, 'coordinateFrame', QIZHENG_COORDINATE_FRAMES, false);
  const mansionSystem = readEnum(obj, 'mansionSystem', QIZHENG_MANSION_SYSTEMS, false);
  const ascendantMode = readEnum(obj, 'ascendantMode', QIZHENG_ASCENDANT_MODES, false);
  const ziQiEpoch = readEnum(obj, 'ziQiEpoch', QIZHENG_ZIQI_EPOCHS, false);
  const targetYear = readInteger(obj, 'targetYear', 1900, 2100, false);

  if ((latitudeDeg === undefined) !== (longitudeDeg === undefined)) {
    throw new RangeError("Fields 'latitudeDeg' and 'longitudeDeg' must be provided together");
  }

  const out: QizhengSiyuChartInput = { year, month, day, hour, gender };
  if (minute !== undefined) out.minute = minute;
  if (second !== undefined) out.second = second;
  if (location !== undefined) out.location = location;
  if (latitudeDeg !== undefined) out.latitudeDeg = latitudeDeg;
  if (longitudeDeg !== undefined) out.longitudeDeg = longitudeDeg;
  if (calendarMode !== undefined) out.calendarMode = calendarMode;
  if (timeMode !== undefined) out.timeMode = timeMode;
  if (lateZiPolicy !== undefined) out.lateZiPolicy = lateZiPolicy;
  if (coordinateFrame !== undefined) out.coordinateFrame = coordinateFrame;
  if (mansionSystem !== undefined) out.mansionSystem = mansionSystem;
  if (ascendantMode !== undefined) out.ascendantMode = ascendantMode;
  if (ziQiEpoch !== undefined) out.ziQiEpoch = ziQiEpoch;
  if (targetYear !== undefined) out.targetYear = targetYear;
  return out;
}

export function isV08ToolName(name: string): name is V08ToolName {
  return (V08_TOOL_NAMES as readonly string[]).includes(name);
}

export function validateV08ToolInput(name: string, raw: unknown): Record<string, unknown> {
  switch (name) {
    case 'compile_fengshui_chart':
      return validateFengshuiInput(raw) as unknown as Record<string, unknown>;
    case 'compile_jyotish_chart':
      return validateJyotishInput(raw) as unknown as Record<string, unknown>;
    case 'cast_liuren_chart':
      return validateLiurenInput(raw) as unknown as Record<string, unknown>;
    case 'compile_qizheng_siyu_chart':
      return validateQizhengSiyuInput(raw) as unknown as Record<string, unknown>;
    default:
      throw new RangeError(`Unknown SOVANA v0.8.0 MCP tool: '${name}'`);
  }
}

// ---------------------------------------------------------------------------
// RFC 8785 JCS SHA-256 Digest Contract Verification
// ---------------------------------------------------------------------------

export interface DigestContractResult {
  readonly ok: boolean;
  readonly field: DigestFieldName;
  readonly expected: string;
  readonly actual: string | null;
  readonly canonicalByteLength: number;
  readonly error?: string;
}

/**
 * Compute RFC 8785 JCS SHA-256 over a chart payload excluding its own digest field.
 */
export function computeRfc8785Digest(
  payload: Record<string, unknown>,
  digestField: DigestFieldName = 'sha256',
): string {
  const stripped: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(payload)) {
    if (k !== digestField && v !== undefined) {
      stripped[k] = v;
    }
  }
  return sha256Canonical(stripped);
}

/**
 * Verify that a v0.8.0 tool output satisfies the SOVANA RFC 8785 JCS SHA-256 contract.
 */
export function verifyRfc8785DigestContract(
  toolName: V08ToolName,
  payload: unknown,
): DigestContractResult {
  const def = V08_MCP_TOOL_MAP[toolName];
  const field = def.meta.digestField;

  if (payload === null || typeof payload !== 'object' || Array.isArray(payload)) {
    return {
      ok: false,
      field,
      expected: '',
      actual: null,
      canonicalByteLength: 0,
      error: `Output of '${toolName}' must be a non-null JSON object`,
    };
  }

  const record = payload as Record<string, unknown>;
  const rawDigest = record[field];
  const actual = typeof rawDigest === 'string' ? rawDigest : null;

  const stripped: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(record)) {
    if (k !== field && v !== undefined) {
      stripped[k] = v;
    }
  }

  let canonical: string;
  try {
    canonical = canonicalJson(stripped);
  } catch (err) {
    return {
      ok: false,
      field,
      expected: '',
      actual,
      canonicalByteLength: 0,
      error: `RFC 8785 canonicalization failed: ${err instanceof Error ? err.message : String(err)}`,
    };
  }

  const expected = sha256Canonical(stripped);
  const canonicalByteLength = Buffer.byteLength(canonical, 'utf8');

  if (actual === null) {
    return {
      ok: false,
      field,
      expected,
      actual: null,
      canonicalByteLength,
      error: `Missing string digest field '${field}' on '${toolName}' output`,
    };
  }

  if (!RFC8785_SHA256_REGEX.test(actual)) {
    return {
      ok: false,
      field,
      expected,
      actual,
      canonicalByteLength,
      error: `Digest field '${field}' must be 64 lowercase hex characters, got '${actual.slice(0, 80)}'`,
    };
  }

  if (actual !== expected) {
    return {
      ok: false,
      field,
      expected,
      actual,
      canonicalByteLength,
      error: `RFC 8785 SHA-256 mismatch on '${toolName}.${field}': expected ${expected}, got ${actual}`,
    };
  }

  return { ok: true, field, expected, actual, canonicalByteLength };
}

export function assertRfc8785DigestContract(toolName: V08ToolName, payload: unknown): void {
  const result = verifyRfc8785DigestContract(toolName, payload);
  if (!result.ok) {
    throw new Error(result.error ?? `RFC 8785 digest contract failed for '${toolName}'`);
  }
}

// ---------------------------------------------------------------------------
// MCP 2025-06-18 Schema & Metadata Compliance Auditor
// ---------------------------------------------------------------------------

function auditObjectSchemaNode(
  node: Record<string, unknown>,
  pathLabel: string,
  issues: string[],
): void {
  if (node.type !== 'object') {
    issues.push(`${pathLabel}.type must be "object"`);
    return;
  }
  if (node.additionalProperties !== false) {
    issues.push(`${pathLabel}.additionalProperties must be false`);
  }
  const props = node.properties;
  if (!props || typeof props !== 'object' || Array.isArray(props)) {
    issues.push(`${pathLabel}.properties must be a non-empty object`);
    return;
  }
  const propEntries = Object.entries(props as Record<string, unknown>);
  if (propEntries.length === 0) {
    issues.push(`${pathLabel}.properties must declare at least one property`);
  }
  const propNames = new Set(propEntries.map(([k]) => k));
  if (Array.isArray(node.required)) {
    for (const req of node.required) {
      if (typeof req !== 'string' || !propNames.has(req)) {
        issues.push(`${pathLabel}.required contains unknown property '${String(req)}'`);
      }
    }
  }
  for (const [propName, propVal] of propEntries) {
    const propPath = `${pathLabel}.properties.${propName}`;
    if (!propVal || typeof propVal !== 'object' || Array.isArray(propVal)) {
      issues.push(`${propPath} must be an object schema`);
      continue;
    }
    const p = propVal as Record<string, unknown>;
    if (typeof p.type !== 'string' || p.type.length === 0) {
      issues.push(`${propPath} must declare a valid JSON Schema 'type'`);
    }
    if (typeof p.description !== 'string' || p.description.trim().length < 8) {
      issues.push(`${propPath} must include a clear description (>= 8 chars)`);
    }
    if (p.type === 'object') {
      auditObjectSchemaNode(p, propPath, issues);
    }
  }
}

/**
 * Audit a v0.8.0 tool definition against MCP 2025-06-18 specification conventions.
 * Returns an empty array when fully compliant.
 */
export function validateMcp2025ToolSpec(def: V08McpToolDefinition): readonly string[] {
  const issues: string[] = [];

  if (!MCP_TOOL_NAME_REGEX.test(def.name)) {
    issues.push(`Tool name '${def.name}' must match ${MCP_TOOL_NAME_REGEX.source}`);
  }
  if (typeof def.title !== 'string' || def.title.trim().length < 4 || def.title.length > 80) {
    issues.push(`Tool '${def.name}' title must be 4..80 characters (MCP 2025-06-18)`);
  }
  if (typeof def.description !== 'string' || def.description.trim().length < 40) {
    issues.push(`Tool '${def.name}' description must be >= 40 characters`);
  }

  const ann = def.annotations;
  if (
    ann.readOnlyHint !== true ||
    ann.destructiveHint !== false ||
    ann.idempotentHint !== true ||
    ann.openWorldHint !== false
  ) {
    issues.push(`Tool '${def.name}' annotations must mark deterministic read-only execution`);
  }

  auditObjectSchemaNode(def.inputSchema, `${def.name}.inputSchema`, issues);

  // MCP 2025-06-18 outputSchema checks
  const out = def.outputSchema;
  if (out.type !== 'object') {
    issues.push(`${def.name}.outputSchema.type must be "object"`);
  }
  const outProps = (out.properties ?? {}) as Record<string, Record<string, unknown>>;
  const digestField = def.meta.digestField;
  if (!Array.isArray(out.required) || !out.required.includes(digestField)) {
    issues.push(`${def.name}.outputSchema.required must include '${digestField}'`);
  }
  const digestProp = outProps[digestField];
  if (!digestProp || digestProp.type !== 'string' || digestProp.pattern !== RFC8785_SHA256_REGEX.source) {
    issues.push(
      `${def.name}.outputSchema.properties.${digestField} must declare string pattern '${RFC8785_SHA256_REGEX.source}'`,
    );
  }

  return issues;
}
