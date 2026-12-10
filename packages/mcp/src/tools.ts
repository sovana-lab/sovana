import {
  BRANCHES_VI,
  isValidCivilDate,
  type CalendarMode,
  type ElectionalPersonalProfile,
  type LateZiPolicy,
  type LeapMonthPolicy,
  type LocationQuery,
  type TimeMode,
} from 'sovana-geo-time';
import {
  type Gender,
  type GengSihuaVariant,
  type LiuyaoFocusRelative,
  type LiuyaoLineValue,
  type NhamSihuaVariant,
  type ZiweiSilo,
} from 'sovana-kernel';
import {
  PUBLIC_RECTIFICATION_QUESTIONS,
  type BirthTimeCertaintyMode,
  type BirthTimeWindow,
  type HopBanMode,
} from 'sovana-solver';
import { handleManageDossier } from './dossier.js';
import {
  bridgeAnalyzeZiweiMultiLayerSihua,
  bridgeAnswerQuestion,
  bridgeCastDivinationAtInstant,
  bridgeCastQimenChart,
  bridgeCastWesternNatal,
  bridgeCompileChartIR,
  bridgeCompileJyotishChart,
  bridgeComputeExpertPalaceScores,
  bridgeComputeProfections,
  bridgeComputeSynastry,
  bridgeComputeTransits,
  bridgeConvertLunarToSolar,
  bridgeCreateRectificationSessionFromCharts,
  bridgeDetectDinhTapCuc,
  bridgeDetectStructuredPatterns,
  bridgeEvaluateHopBan,
  bridgeFindAuspiciousDates,
  bridgeMap34To63,
  bridgeMap63To34,
  bridgeNormalizeBirthTemporal,
  bridgeResolveLocation,
  bridgeSelectNextQuestion,
  bridgeSha256Canonical,
} from './wasmBridge.js';

const WEST_BIRTH_MOMENT_SCHEMA = {
  type: 'object',
  required: ['utcIso', 'latitudeDeg', 'longitudeDeg'],
  additionalProperties: false,
  properties: {
    name: { type: 'string', maxLength: 120 },
    utcIso: { type: 'string', format: 'date-time' },
    latitudeDeg: { type: 'number', minimum: -90, maximum: 90 },
    longitudeDeg: { type: 'number', minimum: -180, maximum: 180 },
    elevationMeters: { type: 'number', default: 0 },
    timezoneId: { type: 'string' },
  },
} as const;

const WEST_CHART_OPTIONS_SCHEMA = {
  type: 'object',
  additionalProperties: false,
  properties: {
    zodiac: { type: 'string', enum: ['tropical', 'sidereal'], default: 'tropical' },
    ayanamsa: {
      type: 'string',
      enum: ['none', 'lahiri', 'fagan_bradley', 'raman', 'krishnamurti', 'true_citra'],
      default: 'none',
    },
    houseSystem: {
      type: 'string',
      enum: [
        'whole_sign',
        'placidus',
        'koch',
        'porphyry',
        'equal',
        'regiomontanus',
        'campanus',
        'alcabitius',
        'topocentric',
      ],
      default: 'placidus',
    },
    polarFallback: {
      type: 'string',
      enum: ['porphyry', 'whole_sign', 'equal'],
      default: 'whole_sign',
    },
    includeAsteroids: { type: 'boolean', default: true },
    includeMinorAspects: { type: 'boolean', default: false },
    includeHellenistic: { type: 'boolean', default: true },
    profectionTargetAge: { type: 'integer', minimum: 0, maximum: 130 },
  },
} as const;

export interface McpToolAnnotations {
  readOnlyHint: boolean;
  destructiveHint: boolean;
  idempotentHint: boolean;
  openWorldHint: boolean;
}

export interface McpToolDefinition {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
  annotations: McpToolAnnotations;
}

const READ_ONLY_TOOL_ANNOTATIONS: McpToolAnnotations = {
  readOnlyHint: true,
  destructiveHint: false,
  idempotentHint: true,
  openWorldHint: false,
};

const DOSSIER_TOOL_ANNOTATIONS: McpToolAnnotations = {
  readOnlyHint: false,
  destructiveHint: true,
  idempotentHint: false,
  openWorldHint: false,
};

export const SOVANA_MCP_TOOLS: readonly McpToolDefinition[] = [
  {
    name: 'resolve_vietnam_location',
    description:
      'Resolve any Vietnamese province, district, historical alias (e.g. Sài Gòn, Gia Định, Hà Tây), or WGS-84 coordinate with bidirectional 63 legacy <-> 34 post-2025 province mapping (Nghị quyết 202/2025/QH15), Köppen climate zone, and historical timezone zone.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        query: {
          type: 'string',
          description: 'Province/district/city name, GSO code, or historical alias (e.g. "Sài Gòn", "Huế", "Hà Nội", "Thái Bình").',
        },
        lat: {
          type: 'number',
          minimum: -90,
          maximum: 90,
          description: 'Optional WGS-84 latitude when resolving by coordinates.',
        },
        lon: {
          type: 'number',
          minimum: -180,
          maximum: 180,
          description: 'Optional WGS-84 longitude when resolving by coordinates.',
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: 'convert_vietnam_calendar',
    description:
      'Deterministic NASA JPL DE440s (1900-2100) solar <-> lunar calendar conversion, Meeus True Solar Time, 24 Solar Terms, historical Vietnam timezones (1960-1975 South UTC+8 vs North UTC+7), and Vietnam UTC+7 (121-CP) vs Beijing UTC+8 divergence check.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        mode: {
          type: 'string',
          enum: ['solar_to_lunar', 'lunar_to_solar'],
          description: 'Conversion direction. Defaults to "solar_to_lunar".',
        },
        year: { type: 'integer', minimum: 1900, maximum: 2100, description: 'Gregorian year (solar_to_lunar) or lunar year (lunar_to_solar).' },
        month: { type: 'integer', minimum: 1, maximum: 12, description: 'Month (1-12).' },
        day: { type: 'integer', minimum: 1, maximum: 31, description: 'Day of month.' },
        hour: { type: 'integer', minimum: 0, maximum: 23, description: 'Local clock hour (0-23, default 12).' },
        minute: { type: 'integer', minimum: 0, maximum: 59, description: 'Local clock minute (0-59, default 0).' },
        second: { type: 'integer', minimum: 0, maximum: 59, description: 'Local clock second (0-59, default 0).' },
        isLeapMonth: { type: 'boolean', description: 'For lunar_to_solar: whether the lunar month is a leap month.' },
        location: { type: 'string', description: 'Vietnam location name/alias (default "Hà Nội").' },
        calendarMode: {
          type: 'string',
          enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'],
          description: 'Calendar regime (default "VN_HISTORICAL").',
        },
        leapMonthPolicy: {
          type: 'string',
          enum: ['keep', 'split-15', 'next-month', 'prev-month'],
          description: 'Leap month handling policy (default "keep").',
        },
        lateZiPolicy: {
          type: 'string',
          enum: ['next-day', 'current-day'],
          description: 'Late Zi (23:00-24:00) day rollover policy (default "next-day").',
        },
        timeMode: {
          type: 'string',
          enum: ['civil', 'true-solar'],
          description: 'Clock basis: "true-solar" (default Meeus True Solar Time) or "civil" (local wall-clock time).',
        },
      },
      required: ['year', 'month', 'day'],
      additionalProperties: false,
    },
  },
  {
    name: 'compile_ziwei_chart',
    description:
      'Compile a deterministic 12-palace Zi Wei Dou Shu (Tử Vi Đẩu Số) chart across Vietnamese Nam Phái (105 natal + 9 Lưu Niên stars), Toàn Thư (105 natal stars), and Bắc Phái Phi Tinh Tứ Hóa (104 natal stars) schools, including deterministic 12-palace scoring (palaceScores, overallPalaceScore), Vô Chính Diệu, Tam Không, Tứ Linh, multi-layer Tứ Hóa, Phi Cung 12x12 matrix, structured classical patterns, Đại Hạn, Lưu Niên, and RFC 8785 SHA-256 verification digest.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        year: { type: 'integer', minimum: 1900, maximum: 2100 },
        month: { type: 'integer', minimum: 1, maximum: 12 },
        day: { type: 'integer', minimum: 1, maximum: 31 },
        hour: { type: 'integer', minimum: 0, maximum: 23 },
        minute: { type: 'integer', minimum: 0, maximum: 59, description: 'Default 0.' },
        gender: { type: 'string', enum: ['male', 'female'] },
        location: { type: 'string', description: 'Birthplace in Vietnam (default "Hà Nội").' },
        calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
        silo: {
          type: 'string',
          enum: ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh', 'both', 'all'],
          description: 'School to return (default "nam-phai"; "both" returns Nam Phái + Toàn Thư; "all" includes Bắc Phái Phi Tinh).',
        },
        targetYear: { type: 'integer', minimum: 1900, maximum: 2100, description: 'Optional transit year for Lưu Niên & Nguyệt Hạn.' },
        includePatterns: { type: 'boolean', description: 'Include structured classical patterns (default true).' },
        includeMultiLayerSihua: { type: 'boolean', description: 'Include multi-layer Tứ Hóa & Phi Cung analysis (default true for bac-phai-phi-tinh/all, else false).' },
        includeDinhTapCuc: { type: 'boolean', description: 'Include 8 classical Định Tạp Cục Đại Hạn / Lưu Niên diagnostics (default true for bac-phai-phi-tinh/all, else false).' },
        gengVariant: {
          type: 'string',
          enum: ['default', 'duong-vu-am-dong', 'duong-vu-dong-am', 'duong-vu-phu-dong', 'duong-vu-phu-tuong', 'duong-vu-dong-tuong'],
          description: 'Optional Canh (6) Tứ Hóa variant for multiLayerSihua.',
        },
        nhamVariant: {
          type: 'string',
          enum: ['default', 'luong-tu-ta-vu', 'luong-tu-phu-vu'],
          description: 'Optional Nhâm (8) Tứ Hóa variant for multiLayerSihua.',
        },
        inquiryDayStemIndex: { type: 'integer', minimum: 0, maximum: 9, description: 'Optional inquiry day stem index (0=Giáp..9=Quý) for Lưu Nhật Tứ Hóa.' },
        inquiryHourBranch: { type: 'integer', minimum: 0, maximum: 11, description: 'Optional inquiry hour branch (0=Tý..11=Hợi; requires inquiryDayStemIndex) for Lưu Thời Tứ Hóa.' },
      },
      required: ['year', 'month', 'day', 'hour', 'gender'],
      additionalProperties: false,
    },
  },
  {
    name: 'compile_bazi_chart',
    description:
      'Compile a deterministic Four Pillars (Tứ Trụ Bát Tự) chart with hidden stems, Ten Gods (Thập Thần), quantitative Day Master strength (bps), 5-element weights, 10-year Đại Vận cycles, Thần Sát, Chi/Can interactions, Dụng Thần synthesis, optional Lưu Niên/Lưu Nguyệt, and Cùng Thông Bảo Giám Điều Hậu adjusted for birthplace Köppen climate.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        year: { type: 'integer', minimum: 1900, maximum: 2100 },
        month: { type: 'integer', minimum: 1, maximum: 12 },
        day: { type: 'integer', minimum: 1, maximum: 31 },
        hour: { type: 'integer', minimum: 0, maximum: 23 },
        minute: { type: 'integer', minimum: 0, maximum: 59 },
        gender: { type: 'string', enum: ['male', 'female'] },
        location: { type: 'string', description: 'Birthplace in Vietnam (default "Hà Nội").' },
        calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
        targetYear: { type: 'integer', minimum: 1900, maximum: 2100, description: 'Optional transit year for Bazi Lưu Niên & 12 Lưu Nguyệt interactions.' },
      },
      required: ['year', 'month', 'day', 'hour', 'gender'],
      additionalProperties: false,
    },
  },
  {
    name: 'cast_iching_hexagram',
    description:
      'Cast a deterministic 64-hexagram Chu Dịch (I-Ching) reading via Mai Hoa Dịch Số (timestamp-based) or 6-line Lục Hào (coin values 6, 7, 8, 9 from bottom to top), returning primary & transformed hexagrams, Nạp Giáp, Lục Thân, Lục Thú, Thế/Ứng, moving lines, Tăng San Bốc Dịch line diagnostics, Phục Thần status, and Dụng Thần / Nguyên-Kỵ-Cừu Thần analysis.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        nowMs: {
          type: 'integer',
          minimum: -2208988800000,
          maximum: 4133980800000,
          description: 'Optional Unix timestamp in milliseconds (defaults to current time).',
        },
        location: { type: 'string', description: 'Location for Vietnam UTC+7 inquiry time (default "Hà Nội").' },
        lines: {
          type: 'array',
          items: { type: 'integer', enum: [6, 7, 8, 9] },
          minItems: 6,
          maxItems: 6,
          description: 'Optional 6 coin-toss values bottom-to-top (6=Old Yin, 7=Young Yang, 8=Young Yin, 9=Old Yang). Omit for Mai Hoa.',
        },
        focusRelative: {
          type: 'string',
          enum: ['Phụ Mẫu', 'Huynh Đệ', 'Tử Tôn', 'Thê Tài', 'Quan Quỷ', 'Thế', 'Ứng'],
          description: 'Optional focus relative (Dụng Thần target) for Tăng San Bốc Dịch analysis.',
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: 'compare_charts_hopban',
    description:
      'Compare two birth charts deterministically (Hợp Bàn) across Marriage (HON_NHAN), Business Partnership (HOP_TAC), and Parent-Child (CHA_ME_CON_CAI) modes: 5-pillar compatibility scoring, cross-chart Phi Hóa flights (A->B and B->A), Bazi element complementarity, strengths, friction points, and timing windows.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        personA: {
          type: 'object',
          properties: {
            label: { type: 'string' },
            year: { type: 'integer', minimum: 1900, maximum: 2100 },
            month: { type: 'integer', minimum: 1, maximum: 12 },
            day: { type: 'integer', minimum: 1, maximum: 31 },
            hour: { type: 'integer', minimum: 0, maximum: 23 },
            minute: { type: 'integer', minimum: 0, maximum: 59 },
            gender: { type: 'string', enum: ['male', 'female'] },
            location: { type: 'string' },
            calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
          additionalProperties: false,
        },
        personB: {
          type: 'object',
          properties: {
            label: { type: 'string' },
            year: { type: 'integer', minimum: 1900, maximum: 2100 },
            month: { type: 'integer', minimum: 1, maximum: 12 },
            day: { type: 'integer', minimum: 1, maximum: 31 },
            hour: { type: 'integer', minimum: 0, maximum: 23 },
            minute: { type: 'integer', minimum: 0, maximum: 59 },
            gender: { type: 'string', enum: ['male', 'female'] },
            location: { type: 'string' },
            calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
          additionalProperties: false,
        },
        mode: {
          type: 'string',
          enum: ['HON_NHAN', 'HOP_TAC', 'CHA_ME_CON_CAI', 'ALL'],
          description:
            'Optional focus mode: HON_NHAN (Marriage), HOP_TAC (Business Partnership), CHA_ME_CON_CAI (Parent-Child), or ALL (default, returns full 3-mode report).',
        },
        silo: { type: 'string', enum: ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'] },
        targetYear: { type: 'integer', minimum: 1900, maximum: 2100 },
      },
      required: ['personA', 'personB'],
      additionalProperties: false,
    },
  },
  {
    name: 'find_auspicious_dates',
    description:
      'Deterministic personalized electional astrology (Trạch Nhật) over NASA JPL DE440s (1900-2100): scores each date in a bounded range (<= 93 days) across 12 Trực (Kiến-Trừ), 28 Lunar Mansions (Nhị Thập Bát Tú), 12 Hoàng/Hắc Đạo days & 6 Hoàng Đạo hours, classical taboos (Nguyệt Kỵ, Tam Nương, Nguyệt Phá, Sát Chủ, Thọ Tử, Dương Công Kỵ Nhật), and optional personal birth-chart Thái Tuế / Nhật Trụ / Bát Tự Dụng Thần resonance with RFC 8785 SHA-256 digest.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        startDate: {
          type: 'string',
          description: 'Start civil date in YYYY-MM-DD format (1900-01-01..2100-12-31).',
        },
        endDate: {
          type: 'string',
          description: 'Optional end civil date in YYYY-MM-DD format (defaults to startDate; max 93 days inclusive).',
        },
        activity: {
          type: 'string',
          enum: [
            'tong-quat',
            'khai-truong',
            'ky-hop-dong',
            'cuoi-hoi',
            'dong-tho',
            'nhap-trach',
            'xuat-hanh',
            'giao-dich',
          ],
          description: 'Electional activity profile (default "tong-quat").',
        },
        location: { type: 'string', description: 'Vietnam location name/alias (default "Hà Nội").' },
        calendarMode: {
          type: 'string',
          enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'],
          description: 'Calendar regime (default "VN_HISTORICAL").',
        },
        topN: {
          type: 'integer',
          minimum: 1,
          maximum: 31,
          description: 'Number of top-ranked dates to return in topDays (default 5).',
        },
        birth: {
          type: 'object',
          description: 'Optional birth data for personalized Thái Tuế / Nhật Trụ / Bát Tự Dụng Thần filtering.',
          properties: {
            year: { type: 'integer', minimum: 1900, maximum: 2100 },
            month: { type: 'integer', minimum: 1, maximum: 12 },
            day: { type: 'integer', minimum: 1, maximum: 31 },
            hour: { type: 'integer', minimum: 0, maximum: 23 },
            minute: { type: 'integer', minimum: 0, maximum: 59 },
            gender: { type: 'string', enum: ['male', 'female'] },
            location: { type: 'string' },
            calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
          additionalProperties: false,
        },
      },
      required: ['startDate'],
      additionalProperties: false,
    },
  },
  {
    name: 'sweep_past_years',
    description:
      'Deterministic multi-year historical/forward sweep across 1..15 years for retrodictive life-milestone calibration (Nghiệm Lý) before making forward forecasts: returns active Đại Hạn palace, Lưu Niên palace, Tiểu Hạn palace, Lưu Niên Tứ Hóa, top annual palace score shifts (|annualDelta| >= 2), active Định Tạp Cục hits, and canonical sweepSha256.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        year: { type: 'integer', minimum: 1900, maximum: 2100 },
        month: { type: 'integer', minimum: 1, maximum: 12 },
        day: { type: 'integer', minimum: 1, maximum: 31 },
        hour: { type: 'integer', minimum: 0, maximum: 23 },
        minute: { type: 'integer', minimum: 0, maximum: 59, description: 'Default 0.' },
        gender: { type: 'string', enum: ['male', 'female'] },
        location: { type: 'string', description: 'Birthplace in Vietnam (default "Hà Nội").' },
        calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
        silo: {
          type: 'string',
          enum: ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'],
          description: 'Zi Wei school (default "nam-phai").',
        },
        years: {
          type: 'array',
          items: { type: 'integer', minimum: 1900, maximum: 2100 },
          minItems: 1,
          maxItems: 15,
          description: 'Explicit list of 1..15 target years to sweep (mutually exclusive with fromYear/toYear).',
        },
        fromYear: {
          type: 'integer',
          minimum: 1900,
          maximum: 2100,
          description: 'Inclusive start year for contiguous range sweep (requires toYear; span <= 15 years).',
        },
        toYear: {
          type: 'integer',
          minimum: 1900,
          maximum: 2100,
          description: 'Inclusive end year for contiguous range sweep (requires fromYear; span <= 15 years).',
        },
      },
      required: ['year', 'month', 'day', 'hour', 'gender'],
      additionalProperties: false,
    },
  },
  {
    name: 'rectify_birth_hour',
    description:
      'Deterministic 12-candidate Bayesian birth-hour rectification (Định Bàn / Tìm Giờ Sinh) via Shannon entropy maximization over PUBLIC_RECTIFICATION_QUESTIONS: supports mode="init" to initialize priors across 12 shichen branches and select the first question, and mode="step" to replay user answers and return ranked posterior probabilities, status (COLLECTING | LOCKED | INVARIANT_INTERSECTION), lockedShichenBranch, and nextQuestion.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        mode: {
          type: 'string',
          enum: ['init', 'step'],
          description: 'Session step mode: "init" (default) or "step" (with answers).',
        },
        year: { type: 'integer', minimum: 1900, maximum: 2100 },
        month: { type: 'integer', minimum: 1, maximum: 12 },
        day: { type: 'integer', minimum: 1, maximum: 31 },
        gender: { type: 'string', enum: ['male', 'female'] },
        location: { type: 'string', description: 'Birthplace in Vietnam (default "Hà Nội").' },
        calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
        certaintyMode: {
          type: 'string',
          enum: ['UNKNOWN', 'TIME_WINDOW', 'EXACT_TIME'],
          description: 'Prior certainty mode (default "UNKNOWN").',
        },
        birthTimeWindow: {
          type: 'string',
          enum: ['SANG', 'TRUA', 'CHIEU', 'TOI', 'DEM'],
          description: 'Coarse time-of-day hint when certaintyMode="TIME_WINDOW".',
        },
        centerBranch: {
          type: 'integer',
          minimum: 0,
          maximum: 11,
          description: 'Optional nominal shichen branch (0=Tý..11=Hợi) when certaintyMode="EXACT_TIME".',
        },
        ambiguousBranches: {
          type: 'array',
          items: { type: 'integer', minimum: 0, maximum: 11 },
          maxItems: 12,
          description: 'Optional list of ambiguous shichen branches (0..11) for EXACT_TIME boundary priors.',
        },
        age: {
          type: 'integer',
          minimum: 0,
          maximum: 120,
          description: 'Optional nominal/current age (clamped [0, 120]) to filter age-eligible rectification questions.',
        },
        maxQuestions: {
          type: 'integer',
          minimum: 1,
          maximum: 12,
          description: 'Maximum questions before stopping (default 6 for UNKNOWN, 5 otherwise).',
        },
        answers: {
          type: 'array',
          description: 'Accumulated user answers when mode="step".',
          items: {
            type: 'object',
            properties: {
              questionId: { type: 'string' },
              answer: { type: 'string' },
            },
            required: ['questionId', 'answer'],
            additionalProperties: false,
          },
        },
      },
      required: ['year', 'month', 'day', 'gender'],
      additionalProperties: false,
    },
  },
  {
    name: 'manage_dossier',
    description:
      'Opt-in local Destiny Memory (Hồ Sơ Nghiệm Lý) JSON store for user profiles, chartSha256 anchors, verified past milestones (verifiedEvents), and time-stamped predictions with outcome calibration. Disabled by default unless SOVANA_DOSSIER_DIR is explicitly configured.',
    annotations: DOSSIER_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      properties: {
        action: {
          type: 'string',
          enum: [
            'list',
            'get',
            'save_profile',
            'log_verified_event',
            'log_prediction',
            'score_prediction',
            'delete',
          ],
          description: 'Dossier operation to execute.',
        },
        slug: {
          type: 'string',
          pattern: '^[a-z0-9][a-z0-9_-]{0,47}$',
          description: 'Strict ASCII profile identifier matching /^[a-z0-9][a-z0-9_-]{0,47}$/.',
        },
        displayName: { type: 'string' },
        relation: { type: 'string', description: 'Relationship label (e.g. "self", "spouse", "child", "cofounder").' },
        birth: {
          type: 'object',
          properties: {
            year: { type: 'integer', minimum: 1900, maximum: 2100 },
            month: { type: 'integer', minimum: 1, maximum: 12 },
            day: { type: 'integer', minimum: 1, maximum: 31 },
            hour: { type: 'integer', minimum: 0, maximum: 23 },
            minute: { type: 'integer', minimum: 0, maximum: 59 },
            gender: { type: 'string', enum: ['male', 'female'] },
            location: { type: 'string' },
            calendarMode: { type: 'string', enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'] },
            timeMode: { type: 'string', enum: ['civil', 'true-solar'] },
            silo: { type: 'string', enum: ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'] },
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
          additionalProperties: false,
        },
        chartSha256: {
          type: 'string',
          pattern: '^[0-9a-f]{64}$',
          description: 'Optional precomputed 64-hex chartSha256.',
        },
        careerContext: { type: 'string', description: 'Brief career/life stage note.' },
        event: {
          type: 'object',
          properties: {
            year: { type: 'integer', minimum: 1900, maximum: 2100 },
            palace: { type: 'string' },
            summary: { type: 'string' },
            matchedStars: { type: 'array', items: { type: 'string' }, maxItems: 32 },
            verified: { type: 'boolean' },
          },
          required: ['year', 'palace', 'summary'],
          additionalProperties: false,
        },
        prediction: {
          type: 'object',
          properties: {
            id: { type: 'string' },
            targetPeriod: { type: 'string' },
            claim: { type: 'string' },
          },
          required: ['targetPeriod', 'claim'],
          additionalProperties: false,
        },
        predictionId: { type: 'string' },
        outcome: { type: 'string' },
        accuracy: { type: 'string', enum: ['hit', 'partial', 'miss'] },
      },
      required: ['action'],
      additionalProperties: false,
    },
  },
  {
    name: 'cast_western_natal',
    description:
      'Compute a deterministic Western natal chart (SVNEPH02 NASA JPL DE440s + Small-Body SPK, 9 house systems with >=66.55 deg Polar Fallback, Tropical & 5 Sidereal ayanamsas, Aspects, Hellenistic Dignities & Lots) with RFC 8785 SHA-256.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['birth'],
      additionalProperties: false,
      properties: {
        birth: WEST_BIRTH_MOMENT_SCHEMA,
        options: WEST_CHART_OPTIONS_SCHEMA,
      },
    },
  },
  {
    name: 'compute_transits',
    description:
      'Compute planetary transits at transitUtcIso over a Western natal chart with house placements and applying/separating natal-to-transit aspects.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['natal', 'transitUtcIso'],
      additionalProperties: false,
      properties: {
        natal: WEST_BIRTH_MOMENT_SCHEMA,
        transitUtcIso: { type: 'string', format: 'date-time' },
        options: WEST_CHART_OPTIONS_SCHEMA,
      },
    },
  },
  {
    name: 'compute_synastry',
    description:
      'Compute dual-chart Western synastry returning both natal charts, inter-chart aspects, and shortest-arc composite midpoints with RFC 8785 SHA-256.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['personA', 'personB'],
      additionalProperties: false,
      properties: {
        personA: WEST_BIRTH_MOMENT_SCHEMA,
        personB: WEST_BIRTH_MOMENT_SCHEMA,
        options: WEST_CHART_OPTIONS_SCHEMA,
      },
    },
  },
  {
    name: 'compute_profections',
    description:
      'Compute Whole-Sign Annual Profection (profected house, sign, Lord of the Year, and activated natal placements) for targetAge.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['birth', 'targetAge'],
      additionalProperties: false,
      properties: {
        birth: WEST_BIRTH_MOMENT_SCHEMA,
        targetAge: { type: 'integer', minimum: 0, maximum: 130 },
        options: WEST_CHART_OPTIONS_SCHEMA,
      },
    },
  },
  {
    name: 'compile_jyotish_chart',
    description:
      'Compile a deterministic Jyotish (Vedic astrology) chart using NASA JPL DE440s (SVNEPH02) and Sidereal Lahiri Ayanamsa: D1 Rashi (Whole Sign), 9 Navagrahas (Sun..Saturn + Rahu/Ketu), Parashara dignities, 27 Nakshatras & Padas, D9 Navamsa, D10 Dasamsa, and 120-year Vimshottari Dasha with RFC 8785 SHA-256.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['birth'],
      additionalProperties: false,
      properties: {
        birth: WEST_BIRTH_MOMENT_SCHEMA,
        targetUtcIso: { type: 'string', format: 'date-time' },
        ayanamsa: {
          type: 'string',
          enum: [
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
          ],
          default: 'sidereal_lahiri',
        },
      },
    },
  },
  {
    name: 'cast_qimen_chart',
    description:
      'Cast a deterministic Chai Bu (拆補) Thời Gia Chuyển Bàn QiMen Dun Jia (Kỳ Môn Độn Giáp) chart using NASA JPL DE440s 24 Solar Terms: Yang/Yin Dun, Thượng/Trung/Hạ Nguyên (Yuan), Ju (1..9), Earth & Heaven Plates, 9 Stars (Cửu Tinh), 8 Gates (Bát Môn), 8 Deities (Bát Thần), Tuần Thủ, Trực Phù, Trực Sử, Tuần Không, Mã Tinh, and RFC 8785 SHA-256 digest.',
    annotations: READ_ONLY_TOOL_ANNOTATIONS,
    inputSchema: {
      type: 'object',
      required: ['year', 'month', 'day', 'hour'],
      additionalProperties: false,
      properties: {
        year: { type: 'integer', minimum: 1900, maximum: 2100 },
        month: { type: 'integer', minimum: 1, maximum: 12 },
        day: { type: 'integer', minimum: 1, maximum: 31 },
        hour: { type: 'integer', minimum: 0, maximum: 23 },
        minute: { type: 'integer', minimum: 0, maximum: 59, description: 'Default 0.' },
        second: { type: 'integer', minimum: 0, maximum: 59, description: 'Default 0.' },
        location: { type: 'string', description: 'Location in Vietnam (default "Hà Nội").' },
        calendarMode: {
          type: 'string',
          enum: ['VN_HISTORICAL', 'VN_UTC7', 'CN_UTC8'],
          description: 'Calendar regime (default "VN_HISTORICAL").',
        },
        timeMode: {
          type: 'string',
          enum: ['civil', 'true-solar'],
          description: 'Clock basis: "true-solar" (default) or "civil".',
        },
        lateZiPolicy: {
          type: 'string',
          enum: ['next-day', 'current-day'],
          description: 'Late Zi (23:00-24:00) day rollover policy (default "next-day").',
        },
      },
    },
  },
] as const;

function asInt(val: unknown, name: string, min: number, max: number, fallback?: number): number {
  if (val === undefined) {
    if (fallback !== undefined) return fallback;
    throw new Error(`Missing required integer field '${name}'`);
  }
  if (typeof val !== 'number' || !Number.isSafeInteger(val) || val < min || val > max) {
    throw new Error(
      `Field '${name}' must be an integer in [${min}, ${max}], got ${val === null ? 'null' : typeof val === 'number' ? String(val) : typeof val}`,
    );
  }
  return val === 0 ? 0 : val;
}

function fmtVal(val: unknown): string {
  if (val === null) return 'null';
  if (typeof val === 'string') {
    return val.length > 128 ? `${val.slice(0, 125)}...` : val;
  }
  if (typeof val === 'number' || typeof val === 'boolean') {
    return String(val);
  }
  return typeof val;
}

function asGender(val: unknown): Gender {
  if (val === 'male' || val === 'female') return val;
  throw new Error(`Field 'gender' must be "male" or "female", got ${fmtVal(val)}`);
}

function asCalendarMode(val: unknown): CalendarMode {
  if (val === undefined) return 'VN_HISTORICAL';
  if (val === 'VN_HISTORICAL' || val === 'VN_UTC7' || val === 'CN_UTC8') return val;
  throw new Error(`Invalid calendarMode: ${fmtVal(val)}`);
}

function asLeapPolicy(val: unknown): LeapMonthPolicy {
  if (val === undefined) return 'keep';
  if (val === 'keep' || val === 'split-15' || val === 'next-month' || val === 'prev-month') {
    return val;
  }
  throw new Error(`Invalid leapMonthPolicy: ${fmtVal(val)}`);
}

function asLateZiPolicy(val: unknown): LateZiPolicy {
  if (val === undefined) return 'next-day';
  if (val === 'next-day' || val === 'current-day') return val;
  throw new Error(`Invalid lateZiPolicy: ${fmtVal(val)}`);
}

function asTimeMode(val: unknown): TimeMode | undefined {
  if (val === undefined) return undefined;
  if (val === 'civil' || val === 'true-solar') return val;
  throw new Error(`Invalid timeMode: ${fmtVal(val)}`);
}

function asSilo(val: unknown): ZiweiSilo {
  if (val === undefined || val === 'nam-phai') return 'nam-phai';
  if (val === 'toan-thu' || val === 'bac-phai-phi-tinh') return val;
  throw new Error(`Invalid silo: ${fmtVal(val)}`);
}

type HopBanRequestMode = HopBanMode | 'ALL';

function asHopBanMode(val: unknown): HopBanRequestMode {
  if (val === undefined) return 'ALL';
  if (val === 'ALL' || val === 'HON_NHAN' || val === 'HOP_TAC' || val === 'CHA_ME_CON_CAI') {
    return val;
  }
  throw new Error(
    `Invalid mode: ${fmtVal(val)} (expected HON_NHAN, HOP_TAC, CHA_ME_CON_CAI, or ALL)`,
  );
}

const VALID_GENG_VARIANTS = new Set<string>([
  'default',
  'duong-vu-am-dong',
  'duong-vu-dong-am',
  'duong-vu-phu-dong',
  'duong-vu-phu-tuong',
  'duong-vu-dong-tuong',
]);

function asGengVariant(val: unknown): GengSihuaVariant {
  if (val === undefined) return 'default';
  if (typeof val === 'string' && VALID_GENG_VARIANTS.has(val)) return val as GengSihuaVariant;
  throw new Error(`Invalid gengVariant: ${fmtVal(val)}`);
}

function asNhamVariant(val: unknown): NhamSihuaVariant {
  if (val === undefined) return 'default';
  if (val === 'default' || val === 'luong-tu-ta-vu' || val === 'luong-tu-phu-vu') return val;
  throw new Error(`Invalid nhamVariant: ${fmtVal(val)}`);
}

function asBool(val: unknown, name: string, fallback: boolean): boolean {
  if (val === undefined) return fallback;
  if (typeof val === 'boolean') return val;
  throw new Error(`Field '${name}' must be a boolean, got ${val === null ? 'null' : typeof val}`);
}

const VALID_FOCUS_RELATIVES = new Set<string>([
  'Phụ Mẫu',
  'Huynh Đệ',
  'Tử Tôn',
  'Thê Tài',
  'Quan Quỷ',
  'Thế',
  'Ứng',
]);

function asFocusRelative(val: unknown): LiuyaoFocusRelative | undefined {
  if (val === undefined) return undefined;
  if (typeof val === 'string' && VALID_FOCUS_RELATIVES.has(val)) return val as LiuyaoFocusRelative;
  throw new Error(`Invalid focusRelative: ${fmtVal(val)}`);
}

function hasControlChar(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 32 || c === 127) return true;
  }
  return false;
}

function asOptionalString(val: unknown, name: string, fallback: string): string {
  if (val === undefined) return fallback;
  if (typeof val !== 'string') {
    throw new Error(`Field '${name}' must be a non-empty string`);
  }
  if (hasControlChar(val)) {
    throw new Error(`Field '${name}' contains forbidden control characters`);
  }
  const trimmed = val.trim();
  if (!trimmed) {
    throw new Error(`Field '${name}' must be a non-empty string`);
  }
  return trimmed;
}

function compilePerson(
  obj: Record<string, unknown>,
  targetYear?: number,
  includeBacPhaiPhiTinh?: boolean,
) {
  const year = asInt(obj.year, 'year', 1900, 2100);
  const month = asInt(obj.month, 'month', 1, 12);
  const day = asInt(obj.day, 'day', 1, 31);
  if (!isValidCivilDate(year, month, day)) {
    throw new Error(
      `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
    );
  }
  const hour = asInt(obj.hour, 'hour', 0, 23);
  const minute = asInt(obj.minute, 'minute', 0, 59, 0);
  const gender = asGender(obj.gender);
  const location = asOptionalString(obj.location, 'location', 'Hà Nội');
  const calendarMode = asCalendarMode(obj.calendarMode);
  const timeMode = asTimeMode(obj.timeMode);

  const temporal = bridgeNormalizeBirthTemporal({
    year,
    month,
    day,
    hour,
    minute,
    second: 0,
    location,
    calendarMode,
    ...(timeMode !== undefined ? { timeMode } : {}),
  });
  const chart = bridgeCompileChartIR({
    temporal,
    gender,
    ...(targetYear !== undefined ? { targetYear } : {}),
    ...(includeBacPhaiPhiTinh ? { includeBacPhaiPhiTinh: true } : {}),
  });
  return { temporal, chart };
}

function parseSweepYears(args: Record<string, unknown>): number[] {
  const hasYears = args.years !== undefined;
  const hasFrom = args.fromYear !== undefined;
  const hasTo = args.toYear !== undefined;

  if (hasYears && (hasFrom || hasTo)) {
    throw new Error('Provide either "years" OR "fromYear"/"toYear", not both');
  }
  if (!hasYears && !hasFrom && !hasTo) {
    throw new Error('Provide either "years" (1..15 years) or both "fromYear" and "toYear"');
  }

  if (hasYears) {
    if (!Array.isArray(args.years) || args.years.length < 1 || args.years.length > 15) {
      throw new Error('Field "years" must be a non-empty array of 1..15 integer years');
    }
    const unique = new Set<number>();
    for (let i = 0; i < args.years.length; i++) {
      if (!Object.prototype.hasOwnProperty.call(args.years, i)) {
        throw new Error('Field "years" must not contain sparse holes');
      }
      const y = asInt(args.years[i], `years[${i}]`, 1900, 2100);
      unique.add(y);
    }
    return Array.from(unique).sort((a, b) => a - b);
  }

  if (!hasFrom || !hasTo) {
    throw new Error('Fields "fromYear" and "toYear" must both be provided together');
  }
  const fromYear = asInt(args.fromYear, 'fromYear', 1900, 2100);
  const toYear = asInt(args.toYear, 'toYear', 1900, 2100);
  if (fromYear > toYear) {
    throw new Error(`Field "fromYear" (${fromYear}) must be <= "toYear" (${toYear})`);
  }
  if (toYear - fromYear + 1 > 15) {
    throw new Error(`Year range ${fromYear}..${toYear} exceeds maximum span of 15 years`);
  }
  const list: number[] = [];
  for (let y = fromYear; y <= toYear; y++) {
    list.push(y);
  }
  return list;
}

function asCertaintyMode(val: unknown): BirthTimeCertaintyMode {
  if (val === undefined) return 'UNKNOWN';
  if (val === 'UNKNOWN' || val === 'TIME_WINDOW' || val === 'EXACT_TIME') return val;
  throw new Error(`Invalid certaintyMode: ${fmtVal(val)}`);
}

const VALID_TIME_WINDOWS = new Set<string>(['SANG', 'TRUA', 'CHIEU', 'TOI', 'DEM']);

function asBirthTimeWindow(val: unknown): BirthTimeWindow | undefined {
  if (val === undefined) return undefined;
  if (typeof val === 'string' && VALID_TIME_WINDOWS.has(val)) return val as BirthTimeWindow;
  throw new Error(`Invalid birthTimeWindow: ${fmtVal(val)}`);
}

function parseBranchArray(val: unknown, name: string): number[] | undefined {
  if (val === undefined) return undefined;
  if (!Array.isArray(val) || val.length > 12) {
    throw new Error(`Field '${name}' must be an array of at most 12 shichen branches (0..11)`);
  }
  const out: number[] = [];
  for (let i = 0; i < val.length; i++) {
    if (!Object.prototype.hasOwnProperty.call(val, i)) {
      throw new Error(`Field '${name}' must not contain sparse holes`);
    }
    out.push(asInt(val[i], `${name}[${i}]`, 0, 11));
  }
  return out;
}

function build12ShichenCandidateCharts(
  year: number,
  month: number,
  day: number,
  gender: Gender,
  location: string,
  calendarMode: CalendarMode,
  timeMode?: TimeMode,
) {
  const ref = bridgeNormalizeBirthTemporal({
    year,
    month,
    day,
    hour: 12,
    minute: 0,
    second: 0,
    location,
    calendarMode,
    ...(timeMode !== undefined ? { timeMode } : {}),
  });
  const corrMin =
    timeMode === 'civil' ? 0 : Math.round(ref.trueSolarTime.totalCorrectionMs / 60_000);
  const charts = [];

  for (let b = 0; b < 12; b++) {
    const targetTstMin = b === 0 ? 30 : b * 120;
    const localMin = Math.max(0, Math.min(1439, targetTstMin - corrMin));
    const hour = Math.floor(localMin / 60);
    const minute = localMin % 60;
    let temporal = bridgeNormalizeBirthTemporal({
      year,
      month,
      day,
      hour,
      minute,
      second: 0,
      location,
      calendarMode,
      ...(timeMode !== undefined ? { timeMode } : {}),
    });

    const activeBranch = temporal.effectiveShichenBranch ?? temporal.trueSolarTime.shichenBranch;
    if (activeBranch !== b) {
      let matched = false;
      for (let mOfDay = 0; mOfDay < 1440; mOfDay += 15) {
        const candTemporal = bridgeNormalizeBirthTemporal({
          year,
          month,
          day,
          hour: Math.floor(mOfDay / 60),
          minute: mOfDay % 60,
          second: 0,
          location,
          calendarMode,
          ...(timeMode !== undefined ? { timeMode } : {}),
        });
        const candBranch =
          candTemporal.effectiveShichenBranch ?? candTemporal.trueSolarTime.shichenBranch;
        if (candBranch === b) {
          temporal = candTemporal;
          matched = true;
          break;
        }
      }
      if (!matched) {
        throw new Error(
          `Unable to locate shichenBranch=${b} on ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')} (${location}, ${calendarMode})`,
        );
      }
    }

    charts.push(bridgeCompileChartIR({ temporal, gender }));
  }

  return charts;
}

export function callSovanaTool(name: string, args: Record<string, unknown>): Record<string, unknown> {
  switch (name) {
    case 'resolve_vietnam_location': {
      if (args.query !== undefined) {
        if (typeof args.query !== 'string') {
          throw new Error('Field "query" must be a non-empty string');
        }
        if (hasControlChar(args.query)) {
          throw new Error('Field "query" contains forbidden control characters');
        }
        if (!args.query.trim()) {
          throw new Error('Field "query" must be a non-empty string');
        }
      }
      let query: LocationQuery;
      if (args.lat !== undefined || args.lon !== undefined) {
        if (
          typeof args.lat !== 'number' ||
          !Number.isFinite(args.lat) ||
          typeof args.lon !== 'number' ||
          !Number.isFinite(args.lon) ||
          args.lat < -90 ||
          args.lat > 90 ||
          args.lon < -180 ||
          args.lon > 180
        ) {
          throw new Error(
            'Fields "lat" and "lon" must both be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])',
          );
        }
        query = { lat: args.lat, lon: args.lon };
      } else if (typeof args.query === 'string' && args.query.trim()) {
        query = args.query.trim();
      } else {
        throw new Error('Provide either non-empty string "query" or finite numeric "lat" & "lon"');
      }
      const resolved = bridgeResolveLocation(query);
      const mapped34 = resolved.province63Code ? bridgeMap63To34(resolved.province63Code) : null;
      const mapped63 = resolved.post2025Id ? bridgeMap34To63(resolved.post2025Id) : [];
      return {
        resolved,
        post2025Province: mapped34,
        mergedFromLegacy63: mapped63.map((p) => ({ code: p.code, name: p.name })),
      };
    }

    case 'convert_vietnam_calendar': {
      let mode: 'solar_to_lunar' | 'lunar_to_solar' = 'solar_to_lunar';
      if (args.mode !== undefined) {
        if (args.mode === 'solar_to_lunar' || args.mode === 'lunar_to_solar') {
          mode = args.mode;
        } else {
          throw new Error(`Invalid conversion mode: ${fmtVal(args.mode)}`);
        }
      }
      const calendarMode = asCalendarMode(args.calendarMode);
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const hour = asInt(args.hour, 'hour', 0, 23, 12);
      const minute = asInt(args.minute, 'minute', 0, 59, 0);
      const second = asInt(args.second, 'second', 0, 59, 0);
      const isLeapMonth = asBool(args.isLeapMonth, 'isLeapMonth', false);
      const leapMonthPolicy = asLeapPolicy(args.leapMonthPolicy);
      const lateZiPolicy = asLateZiPolicy(args.lateZiPolicy);
      const timeMode = asTimeMode(args.timeMode);

      if (mode === 'lunar_to_solar') {
        const lunarYear = asInt(args.year, 'year', 1900, 2100);
        const lunarMonth = asInt(args.month, 'month', 1, 12);
        const lunarDay = asInt(args.day, 'day', 1, 30);
        const solar = bridgeConvertLunarToSolar({
          lunarYear,
          lunarMonth,
          lunarDay,
          isLeapMonth,
          calendarMode,
          location,
        });
        return { mode, solar };
      }

      const year = asInt(args.year, 'year', 1900, 2100);
      const month = asInt(args.month, 'month', 1, 12);
      const day = asInt(args.day, 'day', 1, 31);
      if (!isValidCivilDate(year, month, day)) {
        throw new Error(
          `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
        );
      }
      const temporal = bridgeNormalizeBirthTemporal({
        year,
        month,
        day,
        hour,
        minute,
        second,
        location,
        calendarMode,
        leapMonthPolicy,
        lateZiPolicy,
        ...(timeMode !== undefined ? { timeMode } : {}),
      });
      const isLunarDivergentVnCn =
        temporal.lunarVn.lunarYear !== temporal.lunarCn.lunarYear ||
        temporal.lunarVn.lunarMonth !== temporal.lunarCn.lunarMonth ||
        temporal.lunarVn.lunarDay !== temporal.lunarCn.lunarDay ||
        temporal.lunarVn.isLeapMonth !== temporal.lunarCn.isLeapMonth;
      return {
        mode,
        isLunarDivergentVnCn,
        sha256: bridgeSha256Canonical(temporal),
        temporal,
      };
    }

    case 'compile_ziwei_chart': {
      const targetYear =
        args.targetYear !== undefined
          ? asInt(args.targetYear, 'targetYear', 1900, 2100)
          : undefined;
      const siloArg = args.silo !== undefined ? args.silo : 'nam-phai';
      if (
        siloArg !== 'nam-phai' &&
        siloArg !== 'toan-thu' &&
        siloArg !== 'bac-phai-phi-tinh' &&
        siloArg !== 'both' &&
        siloArg !== 'all'
      ) {
        throw new Error(`Invalid silo: ${fmtVal(siloArg)}`);
      }
      const needBacPhai = siloArg === 'bac-phai-phi-tinh' || siloArg === 'all';
      const { temporal, chart } = compilePerson(args, targetYear, needBacPhai);
      const gengVariant = asGengVariant(args.gengVariant);
      const nhamVariant = asNhamVariant(args.nhamVariant);
      const inquiryDayStemIndex =
        args.inquiryDayStemIndex !== undefined
          ? asInt(args.inquiryDayStemIndex, 'inquiryDayStemIndex', 0, 9)
          : undefined;
      const inquiryHourBranch =
        args.inquiryHourBranch !== undefined
          ? asInt(args.inquiryHourBranch, 'inquiryHourBranch', 0, 11)
          : undefined;
      if (inquiryHourBranch !== undefined && inquiryDayStemIndex === undefined) {
        throw new Error('Field "inquiryHourBranch" requires "inquiryDayStemIndex"');
      }

      const includePatterns = asBool(args.includePatterns, 'includePatterns', true);
      const includeMultiLayerSihua = asBool(args.includeMultiLayerSihua, 'includeMultiLayerSihua', needBacPhai);
      const includeDinhTapCuc = asBool(args.includeDinhTapCuc, 'includeDinhTapCuc', needBacPhai);
      const primary =
        siloArg === 'toan-thu'
          ? chart.ziweiToanThu
          : siloArg === 'bac-phai-phi-tinh'
            ? chart.ziweiBacPhaiPhiTinh!
            : chart.ziweiNamPhai;
      const sihuaTarget = needBacPhai ? chart.ziweiBacPhaiPhiTinh! : primary;
      const multiLayerSihua = includeMultiLayerSihua
        ? bridgeAnalyzeZiweiMultiLayerSihua(sihuaTarget, temporal, {
            gengVariant,
            nhamVariant,
            ...(targetYear !== undefined ? { targetYear } : {}),
            ...(inquiryDayStemIndex !== undefined ? { inquiryDayStemIndex } : {}),
            ...(inquiryHourBranch !== undefined ? { inquiryHourBranch } : {}),
          })
        : undefined;
      const phiTinhSummary = multiLayerSihua
        ? {
            silo: multiLayerSihua.silo,
            laiNhanCung: {
              primaryPalaceName: multiLayerSihua.laiNhanCung.primaryPalaceName,
              primaryBranchVi: multiLayerSihua.laiNhanCung.primaryBranchVi,
              stemVi: multiLayerSihua.laiNhanCung.stemVi,
              palaceGroup: multiLayerSihua.laiNhanCung.palaceGroup,
              isTuHoaOnLaiNhan: multiLayerSihua.laiNhanCung.isTuHoaOnLaiNhan,
              tuHoaClass: multiLayerSihua.laiNhanCung.tuHoaClass,
              summaryVi: multiLayerSihua.laiNhanCung.theDung.summaryVi,
            },
            tuHoaPalaces: multiLayerSihua.tuHoaByBranch
              .filter((p) => p.tuHoaClass !== 'NONE')
              .map((p) => ({
                palaceName: p.palaceName,
                branchVi: p.branchVi,
                tuHoaClass: p.tuHoaClass,
                hasSongTuHoa: p.hasSongTuHoa,
                songTuHoaKind: p.songTuHoaKind,
                lyTamCount: p.selfTransforms.length,
                huongTamCount: p.centripetalTransforms.length,
              })),
            xungMenhFlights: multiLayerSihua.outboundPhiTinhByBranch
              .flat()
              .filter((f) => f.isXungMenh)
              .map(
                (f) =>
                  `${f.fromPalaceName} (${f.fromStemVi}) phi ${f.transform} (${f.starName}) → ${f.targetPalaceName}`,
              ),
            nhapKhoFlights: multiLayerSihua.outboundPhiTinhByBranch
              .flat()
              .filter((f) => f.isNhapKho)
              .map((f) => ({
                fromPalaceName: f.fromPalaceName,
                transform: f.transform,
                starName: f.starName,
                targetPalaceName: f.targetPalaceName,
                nhapKhoKind: f.nhapKhoKind,
                isKhoLeaking: f.isKhoLeaking,
              })),
          }
        : undefined;

      const palaceScores = bridgeComputeExpertPalaceScores(primary);
      const overallPalaceScore = Math.round(
        palaceScores.reduce((acc, p) => acc + p.score, 0) / palaceScores.length,
      );

      return {
        schemaVersion: chart.schemaVersion,
        chartSha256: bridgeSha256Canonical(chart),
        gender: chart.gender,
        temporal,
        empiricalForks: chart.empiricalForks,
        ziwei:
          siloArg === 'both'
            ? { namPhai: chart.ziweiNamPhai, toanThu: chart.ziweiToanThu }
            : siloArg === 'all'
              ? {
                  namPhai: chart.ziweiNamPhai,
                  toanThu: chart.ziweiToanThu,
                  bacPhaiPhiTinh: chart.ziweiBacPhaiPhiTinh!,
                }
              : primary,
        palaceScores,
        overallPalaceScore,
        ...(includePatterns ? { structuredPatterns: bridgeDetectStructuredPatterns(primary) } : {}),
        ...(includeDinhTapCuc
          ? {
              dinhTapCuc: bridgeDetectDinhTapCuc(
                sihuaTarget,
                temporal.lunarActive.lunarYear,
                targetYear !== undefined ? { targetYear } : undefined,
              ),
            }
          : {}),
        ...(multiLayerSihua ? { multiLayerSihua, phiTinhSummary } : {}),
      };
    }

    case 'compile_bazi_chart': {
      const targetYear =
        args.targetYear !== undefined
          ? asInt(args.targetYear, 'targetYear', 1900, 2100)
          : undefined;
      const { temporal, chart } = compilePerson(args, targetYear);
      return {
        schemaVersion: chart.schemaVersion,
        baziSha256: bridgeSha256Canonical(chart.bazi),
        gender: chart.gender,
        temporal,
        bazi: chart.bazi,
      };
    }

    case 'cast_iching_hexagram': {
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const nowMs =
        args.nowMs !== undefined
          ? asInt(args.nowMs, 'nowMs', -2208988800000, 4133980800000)
          : undefined;
      const focusRelative = asFocusRelative(args.focusRelative);
      let lines: [
        LiuyaoLineValue,
        LiuyaoLineValue,
        LiuyaoLineValue,
        LiuyaoLineValue,
        LiuyaoLineValue,
        LiuyaoLineValue,
      ] | undefined;
      if (args.lines !== undefined) {
        if (!Array.isArray(args.lines) || args.lines.length !== 6) {
          throw new Error('Field "lines" must be an array of exactly 6 integers from {6, 7, 8, 9}');
        }
        const parsed: LiuyaoLineValue[] = [];
        for (let i = 0; i < 6; i++) {
          if (!Object.prototype.hasOwnProperty.call(args.lines, i)) {
            throw new Error('Invalid coin line value: undefined (expected 6, 7, 8, or 9)');
          }
          const v: unknown = args.lines[i];
          if (v === 6 || v === 7 || v === 8 || v === 9) {
            parsed.push(v);
          } else {
            throw new Error(`Invalid coin line value: ${fmtVal(v)} (expected 6, 7, 8, or 9)`);
          }
        }
        lines = parsed as [
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
        ];
      }
      const divination = bridgeCastDivinationAtInstant({
        location,
        ...(nowMs !== undefined ? { nowMs } : {}),
        ...(lines !== undefined ? { lines } : {}),
        ...(focusRelative !== undefined ? { focusRelative } : {}),
      });
      return {
        sha256: bridgeSha256Canonical(divination),
        divination,
      };
    }

    case 'compare_charts_hopban': {
      if (!args.personA || typeof args.personA !== 'object' || Array.isArray(args.personA)) {
        throw new Error('Missing required object field "personA"');
      }
      if (!args.personB || typeof args.personB !== 'object' || Array.isArray(args.personB)) {
        throw new Error('Missing required object field "personB"');
      }
      const pAObj = args.personA as Record<string, unknown>;
      const pBObj = args.personB as Record<string, unknown>;
      const requestedMode = asHopBanMode(args.mode);
      const targetYear =
        args.targetYear !== undefined
          ? asInt(args.targetYear, 'targetYear', 1900, 2100)
          : undefined;
      const silo = asSilo(args.silo);
      const needBacPhai = silo === 'bac-phai-phi-tinh';
      const { chart: chartA } = compilePerson(pAObj, targetYear, needBacPhai);
      const { chart: chartB } = compilePerson(pBObj, targetYear, needBacPhai);
      const labelA = asOptionalString(pAObj.label, 'personA.label', 'Person A');
      const labelB = asOptionalString(pBObj.label, 'personB.label', 'Person B');
      const report = bridgeEvaluateHopBan(chartA, chartB, {
        silo,
        labelA,
        labelB,
        ...(targetYear !== undefined ? { targetYear } : {}),
      });
      const sha256 = bridgeSha256Canonical(report);
      if (args.mode === undefined) {
        return { sha256, report };
      }
      if (requestedMode === 'ALL') {
        return { sha256, mode: 'ALL', report };
      }
      const activeEvaluation =
        requestedMode === 'HON_NHAN'
          ? report.honNhan
          : requestedMode === 'HOP_TAC'
            ? report.hopTac
            : report.chaMeConCai;
      return {
        sha256,
        mode: requestedMode,
        activeEvaluation,
        report,
      };
    }

    case 'find_auspicious_dates': {
      if (typeof args.startDate !== 'string' || !args.startDate.trim()) {
        throw new Error('Missing required YYYY-MM-DD string field "startDate"');
      }
      if (hasControlChar(args.startDate)) {
        throw new Error('Field "startDate" contains forbidden control characters');
      }
      if (args.endDate !== undefined) {
        if (typeof args.endDate !== 'string') {
          throw new Error('Field "endDate" must be a YYYY-MM-DD string');
        }
        if (hasControlChar(args.endDate)) {
          throw new Error('Field "endDate" contains forbidden control characters');
        }
      }
      if (args.activity !== undefined) {
        if (typeof args.activity !== 'string') {
          throw new Error('Field "activity" must be a string');
        }
        if (hasControlChar(args.activity)) {
          throw new Error('Field "activity" contains forbidden control characters');
        }
      }
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const calendarMode = asCalendarMode(args.calendarMode);
      const topN = args.topN !== undefined ? asInt(args.topN, 'topN', 1, 31) : 5;

      let personal: ElectionalPersonalProfile | undefined;
      let personalProfile: Record<string, unknown> | undefined;
      if (args.birth !== undefined) {
        if (!args.birth || typeof args.birth !== 'object' || Array.isArray(args.birth)) {
          throw new Error('Field "birth" must be an object with year, month, day, hour, gender');
        }
        const { temporal, chart } = compilePerson(args.birth as Record<string, unknown>);
        const syn = chart.bazi.dungThanSynthesis;
        personal = {
          natalYearStemIndex: temporal.pillars.baziYearPillar.stemIndex,
          natalYearBranchIndex: temporal.pillars.baziYearPillar.branchIndex,
          natalDayStemIndex: temporal.pillars.dayPillar.stemIndex,
          natalDayBranchIndex: temporal.pillars.dayPillar.branchIndex,
          dungThanElementVi: syn.dungThanElementVi,
          hyThanElementVi: syn.hyThanElementVi,
          kyThanElementsVi: syn.kyThanElementsVi,
          menhBranchIndex: chart.ziweiNamPhai.menhBranch,
        };
        personalProfile = {
          natalYearCanChi: temporal.pillars.baziYearPillar.labelVi,
          natalDayCanChi: temporal.pillars.dayPillar.labelVi,
          dayMasterVi: `${chart.bazi.dayMasterStemVi} (${chart.bazi.dayMasterElementVi})`,
          dungThanElementVi: syn.dungThanElementVi,
          hyThanElementVi: syn.hyThanElementVi,
          kyThanElementsVi: syn.kyThanElementsVi,
          menhBranchVi: chart.ziweiNamPhai.palaces[chart.ziweiNamPhai.menhBranch]?.branchVi ?? '',
        };
      }

      const result = bridgeFindAuspiciousDates({
        startDate: args.startDate,
        ...(args.endDate !== undefined ? { endDate: args.endDate } : {}),
        ...(args.activity !== undefined ? { activity: args.activity } : {}),
        location,
        calendarMode,
        topN,
        ...(personal !== undefined ? { personal } : {}),
      });

      return {
        ...result,
        ...(personalProfile !== undefined ? { personalProfile } : {}),
      };
    }

    case 'sweep_past_years': {
      const year = asInt(args.year, 'year', 1900, 2100);
      const month = asInt(args.month, 'month', 1, 12);
      const day = asInt(args.day, 'day', 1, 31);
      if (!isValidCivilDate(year, month, day)) {
        throw new Error(
          `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
        );
      }
      const hour = asInt(args.hour, 'hour', 0, 23);
      const minute = asInt(args.minute, 'minute', 0, 59, 0);
      const gender = asGender(args.gender);
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const calendarMode = asCalendarMode(args.calendarMode);
      const timeMode = asTimeMode(args.timeMode);
      const silo = asSilo(args.silo);
      const targetYears = parseSweepYears(args);
      const needBacPhai = silo === 'bac-phai-phi-tinh';

      const temporal = bridgeNormalizeBirthTemporal({
        year,
        month,
        day,
        hour,
        minute,
        second: 0,
        location,
        calendarMode,
        ...(timeMode !== undefined ? { timeMode } : {}),
      });
      const baseChart = bridgeCompileChartIR({
        temporal,
        gender,
        ...(needBacPhai ? { includeBacPhaiPhiTinh: true } : {}),
      });
      const chartSha256 = bridgeSha256Canonical(baseChart);
      const natalSheet =
        silo === 'toan-thu'
          ? baseChart.ziweiToanThu
          : silo === 'bac-phai-phi-tinh'
            ? baseChart.ziweiBacPhaiPhiTinh!
            : baseChart.ziweiNamPhai;

      const yearRows = targetYears.map((targetYear) => {
        const yearChart = bridgeCompileChartIR({
          temporal,
          gender,
          targetYear,
          ...(needBacPhai ? { includeBacPhaiPhiTinh: true } : {}),
        });
        const sheet =
          silo === 'toan-thu'
            ? yearChart.ziweiToanThu
            : silo === 'bac-phai-phi-tinh'
              ? yearChart.ziweiBacPhaiPhiTinh!
              : yearChart.ziweiNamPhai;
        const ln = sheet.luuNien!;
        const dhPal =
          ln.activeDaiHanPalaceBranch !== null
            ? sheet.palaces[ln.activeDaiHanPalaceBranch] ?? null
            : null;
        const lnPal = sheet.palaces[ln.luuNienPalaceBranch]!;
        const thPal = sheet.palaces[ln.tieuHanPalaceBranch]!;
        const scores = bridgeComputeExpertPalaceScores(sheet);
        const topAnnualShifts = scores
          .filter((p) => Math.abs(p.annualDelta) >= 2)
          .sort(
            (a, b) =>
              Math.abs(b.annualDelta) - Math.abs(a.annualDelta) || a.branchIndex - b.branchIndex,
          )
          .map((p) => ({
            palaceName: p.palaceName,
            branchIndex: p.branchIndex,
            branchVi: p.branchVi,
            natalScore: p.score,
            annualDelta: p.annualDelta,
            annualScore: p.annualScore,
          }));
        const activeDinhTapHits = bridgeDetectDinhTapCuc(sheet, temporal.lunarActive.lunarYear, {
          targetYear,
        }).activeHits.map((h) => ({
          id: h.id,
          nameVi: h.nameVi,
          unit: h.unit,
          polarity: h.polarity,
          startAge: h.startAge,
          endAge: h.endAge,
          palaceName: h.palaceName,
          palaceBranchVi: h.palaceBranchVi,
        }));

        return {
          year: targetYear,
          nominalAge: ln.nominalAge,
          yearCanChiVi: ln.yearCanChiVi,
          activeDaiHanPalace: dhPal
            ? {
                branchIndex: dhPal.branchIndex,
                branchVi: dhPal.branchVi,
                palaceName: dhPal.palaceName,
                startAge: dhPal.daiHanStartAge,
                endAge: dhPal.daiHanEndAge,
              }
            : null,
          luuNienPalace: {
            branchIndex: lnPal.branchIndex,
            branchVi: lnPal.branchVi,
            palaceName: lnPal.palaceName,
          },
          tieuHanPalace: {
            branchIndex: thPal.branchIndex,
            branchVi: thPal.branchVi,
            palaceName: thPal.palaceName,
          },
          luuNienSihua: ln.luuNienSihua,
          topAnnualShifts,
          activeDinhTapHits,
        };
      });

      const payload = {
        chartSha256,
        silo,
        natalMenhBranch: natalSheet.menhBranch,
        natalMenhBranchVi: natalSheet.palaces[natalSheet.menhBranch]!.branchVi,
        years: yearRows,
      };
      return {
        ...payload,
        sweepSha256: bridgeSha256Canonical(payload),
      };
    }

    case 'rectify_birth_hour': {
      const modeRaw = args.mode ?? 'init';
      if (modeRaw !== 'init' && modeRaw !== 'step') {
        throw new Error(`Invalid rectify mode: ${fmtVal(modeRaw)} (expected "init" or "step")`);
      }
      const mode = modeRaw;

      const year = asInt(args.year, 'year', 1900, 2100);
      const month = asInt(args.month, 'month', 1, 12);
      const day = asInt(args.day, 'day', 1, 31);
      if (!isValidCivilDate(year, month, day)) {
        throw new Error(
          `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
        );
      }
      const gender = asGender(args.gender);
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const calendarMode = asCalendarMode(args.calendarMode);
      const timeMode = asTimeMode(args.timeMode);
      const certaintyMode = asCertaintyMode(args.certaintyMode);
      const birthTimeWindow = asBirthTimeWindow(args.birthTimeWindow);
      const centerBranch =
        args.centerBranch !== undefined
          ? asInt(args.centerBranch, 'centerBranch', 0, 11)
          : undefined;
      const ambiguousBranches = parseBranchArray(args.ambiguousBranches, 'ambiguousBranches');
      const age = args.age !== undefined ? asInt(args.age, 'age', 0, 120) : undefined;
      const maxQuestions =
        args.maxQuestions !== undefined
          ? asInt(args.maxQuestions, 'maxQuestions', 1, 12)
          : undefined;

      if (mode === 'init' && args.answers !== undefined) {
        if (!Array.isArray(args.answers) || args.answers.length > 0) {
          throw new Error('Field "answers" must not be non-empty with mode="init"; use mode="step"');
        }
      }

      const candidateCharts = build12ShichenCandidateCharts(
        year,
        month,
        day,
        gender,
        location,
        calendarMode,
        timeMode,
      );
      const session = bridgeCreateRectificationSessionFromCharts(candidateCharts, {
        mode: certaintyMode,
        ...(birthTimeWindow !== undefined ? { birthTimeWindow } : {}),
        ...(centerBranch !== undefined ? { centerBranch } : {}),
        ...(ambiguousBranches !== undefined ? { ambiguousBranches } : {}),
        ...(maxQuestions !== undefined ? { maxQuestions } : {}),
        userAge: age ?? null,
      });

      let state = session.state;
      if (mode === 'step') {
        if (!Array.isArray(args.answers)) {
          throw new Error('Field "answers" must be an array of { questionId, answer } when mode="step"');
        }
        const seenQuestionIds = new Set<string>();
        for (let i = 0; i < args.answers.length; i++) {
          if (!Object.prototype.hasOwnProperty.call(args.answers, i)) {
            throw new Error('Field "answers" must not contain sparse holes');
          }
          const rawAns = args.answers[i];
          if (!rawAns || typeof rawAns !== 'object' || Array.isArray(rawAns)) {
            throw new Error(`Field "answers[${i}]" must be an object with questionId and answer`);
          }
          const ansObj = rawAns as Record<string, unknown>;
          const questionId = asOptionalString(ansObj.questionId, `answers[${i}].questionId`, '');
          if (!questionId) {
            throw new Error(`Missing required string field 'answers[${i}].questionId'`);
          }
          if (seenQuestionIds.has(questionId)) {
            throw new Error(`Duplicate rectification answer for questionId '${questionId}'`);
          }
          seenQuestionIds.add(questionId);
          const answer = asOptionalString(ansObj.answer, `answers[${i}].answer`, '');
          if (!answer) {
            throw new Error(`Missing required string field 'answers[${i}].answer'`);
          }
          state = bridgeAnswerQuestion(state, questionId, answer, session.compiledBank);
        }
      }

      const status = state.status === 'ACTIVE' ? 'COLLECTING' : state.status;
      const nextSel =
        state.status === 'ACTIVE' ? bridgeSelectNextQuestion(state, session.compiledBank) : null;
      const featuresByBranch = new Map(
        session.chartFeatures.map((f) => [f.shichenBranch, f] as const),
      );
      const candidates = [...state.candidates]
        .sort((a, b) =>
          b.probMicro !== a.probMicro
            ? b.probMicro - a.probMicro
            : a.shichenBranch - b.shichenBranch,
        )
        .map((c) => {
          const feat = featuresByBranch.get(c.shichenBranch);
          return {
            shichenBranch: c.shichenBranch,
            shichenBranchVi: c.shichenBranchVi,
            probMicro: c.probMicro,
            probPct: Number((c.probMicro / 10_000).toFixed(2)),
            ...(feat
              ? {
                  menhBranch: feat.menhBranch,
                  menhBranchVi: BRANCHES_VI[feat.menhBranch]!,
                  thanPalaceName: feat.thanPalaceName,
                  cucNumber: feat.cucNumber,
                  menhVoChinhDieu: feat.menhVoChinhDieu,
                  menhMajorStars: feat.menhMajorStars,
                }
              : {}),
          };
        });

      const payload = {
        mode,
        certaintyMode,
        status,
        lockedShichenBranch: state.lockedShichenBranch,
        lockedShichenBranchVi:
          state.lockedShichenBranch !== null ? BRANCHES_VI[state.lockedShichenBranch]! : null,
        entropyMillibits: state.entropyMillibits,
        top1ProbMicro: state.top1ProbMicro,
        top2ProbMicro: state.top2ProbMicro,
        answeredCount: state.answers.length,
        maxQuestions: state.maxQuestions,
        askedQuestionIds: state.askedQuestionIds,
        questionBankSize: PUBLIC_RECTIFICATION_QUESTIONS.length,
        candidates,
        nextQuestion: nextSel
          ? {
              id: nextSel.question.id,
              category: nextSel.question.category,
              promptVi: nextSel.question.promptVi,
              options: nextSel.question.options,
              expectedInfoGainMillibits: nextSel.expectedInfoGainMillibits,
            }
          : null,
      };
      return {
        ...payload,
        sha256: bridgeSha256Canonical(payload),
      };
    }

    case 'manage_dossier': {
      return handleManageDossier(args);
    }

    case 'cast_western_natal': {
      return bridgeCastWesternNatal(args);
    }

    case 'compute_transits': {
      return bridgeComputeTransits(args);
    }

    case 'compute_synastry': {
      return bridgeComputeSynastry(args);
    }

    case 'compute_profections': {
      return bridgeComputeProfections(args);
    }

    case 'compile_jyotish_chart': {
      return bridgeCompileJyotishChart(args);
    }

    case 'cast_qimen_chart': {
      const year = asInt(args.year, 'year', 1900, 2100);
      const month = asInt(args.month, 'month', 1, 12);
      const day = asInt(args.day, 'day', 1, 31);
      if (!isValidCivilDate(year, month, day)) {
        throw new Error(
          `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
        );
      }
      const hour = asInt(args.hour, 'hour', 0, 23);
      const minute = asInt(args.minute, 'minute', 0, 59, 0);
      const second = asInt(args.second, 'second', 0, 59, 0);
      const location = asOptionalString(args.location, 'location', 'Hà Nội');
      const calendarMode = asCalendarMode(args.calendarMode);
      const timeMode = asTimeMode(args.timeMode);
      const lateZiPolicy = asLateZiPolicy(args.lateZiPolicy);
      return bridgeCastQimenChart({
        year,
        month,
        day,
        hour,
        minute,
        second,
        location,
        calendarMode,
        ...(timeMode !== undefined ? { timeMode } : {}),
        lateZiPolicy,
      });
    }

    default:
      throw new Error(`Unknown SOVANA MCP tool: ${name}`);
  }
}
