import {
  convertLunarToSolar,
  isValidCivilDate,
  map34To63,
  map63To34,
  normalizeBirthTemporal,
  resolveLocation,
  sha256Canonical,
  type CalendarMode,
  type LateZiPolicy,
  type LeapMonthPolicy,
  type LocationQuery,
} from 'sovana-geo-time';
import {
  analyzeZiweiMultiLayerSihua,
  castDivinationAtInstant,
  compileChartIR,
  detectDinhTapCuc,
  detectStructuredPatterns,
  type Gender,
  type GengSihuaVariant,
  type LiuyaoFocusRelative,
  type LiuyaoLineValue,
  type NhamSihuaVariant,
  type ZiweiSilo,
} from 'sovana-kernel';
import { evaluateHopBan } from 'sovana-solver';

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
        lat: { type: 'number', description: 'Optional WGS-84 latitude when resolving by coordinates.' },
        lon: { type: 'number', description: 'Optional WGS-84 longitude when resolving by coordinates.' },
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
      },
      required: ['year', 'month', 'day'],
      additionalProperties: false,
    },
  },
  {
    name: 'compile_ziwei_chart',
    description:
      'Compile a deterministic 12-palace Zi Wei Dou Shu (Tử Vi Đẩu Số) chart across Vietnamese Nam Phái (105 natal + 9 Lưu Niên stars), Toàn Thư (104 natal stars), and Bắc Phái Phi Tinh Tứ Hóa schools, including Vô Chính Diệu, Tam Không, Tứ Linh, multi-layer Tứ Hóa, Phi Cung 12x12 matrix, structured classical patterns, Đại Hạn, Lưu Niên, and RFC 8785 SHA-256 verification digest.',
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
        nowMs: { type: 'integer', description: 'Optional Unix timestamp in milliseconds (defaults to current time).' },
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
      'Compare two birth charts deterministically (Hợp Bàn) across Marriage (HON_NHAN) and Business Partnership (HOP_TAC) modes: 5-pillar compatibility scoring, cross-chart Phi Hóa flights (A->B and B->A), Bazi element complementarity, strengths, friction points, and timing windows.',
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
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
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
          },
          required: ['year', 'month', 'day', 'hour', 'gender'],
        },
        silo: { type: 'string', enum: ['nam-phai', 'toan-thu', 'bac-phai-phi-tinh'] },
        targetYear: { type: 'integer', minimum: 1900, maximum: 2100 },
      },
      required: ['personA', 'personB'],
      additionalProperties: false,
    },
  },
] as const;

function asInt(val: unknown, name: string, min: number, max: number, fallback?: number): number {
  if (val === undefined) {
    if (fallback !== undefined) return fallback;
    throw new Error(`Missing required integer field '${name}'`);
  }
  let n: number;
  if (typeof val === 'number') {
    if (!Number.isInteger(val)) {
      throw new Error(`Field '${name}' must be an integer in [${min}, ${max}], got ${String(val)}`);
    }
    n = val === 0 ? 0 : val;
  } else if (typeof val === 'string') {
    const trimmed = val.trim();
    if (!/^-?\d+$/.test(trimmed)) {
      throw new Error(`Field '${name}' must be an integer in [${min}, ${max}], got ${JSON.stringify(val)}`);
    }
    n = Number(trimmed);
    if (n === 0) n = 0;
  } else {
    throw new Error(
      `Field '${name}' must be an integer in [${min}, ${max}], got ${val === null ? 'null' : typeof val}`,
    );
  }
  if (!Number.isSafeInteger(n) || n < min || n > max) {
    throw new Error(`Field '${name}' must be an integer in [${min}, ${max}], got ${String(val)}`);
  }
  return n;
}

function asGender(val: unknown): Gender {
  if (val === 'male' || val === 'female') return val;
  throw new Error(`Field 'gender' must be "male" or "female", got ${String(val)}`);
}

function asCalendarMode(val: unknown): CalendarMode {
  if (val === undefined) return 'VN_HISTORICAL';
  if (val === 'VN_HISTORICAL' || val === 'VN_UTC7' || val === 'CN_UTC8') return val;
  throw new Error(`Invalid calendarMode: ${String(val)}`);
}

function asLeapPolicy(val: unknown): LeapMonthPolicy {
  if (val === undefined) return 'keep';
  if (val === 'keep' || val === 'split-15' || val === 'next-month' || val === 'prev-month') {
    return val;
  }
  throw new Error(`Invalid leapMonthPolicy: ${String(val)}`);
}

function asLateZiPolicy(val: unknown): LateZiPolicy {
  if (val === undefined) return 'next-day';
  if (val === 'next-day' || val === 'current-day') return val;
  throw new Error(`Invalid lateZiPolicy: ${String(val)}`);
}

function asSilo(val: unknown): ZiweiSilo {
  if (val === undefined || val === 'nam-phai') return 'nam-phai';
  if (val === 'toan-thu' || val === 'bac-phai-phi-tinh') return val;
  throw new Error(`Invalid silo: ${String(val)}`);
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
  throw new Error(`Invalid gengVariant: ${String(val)}`);
}

function asNhamVariant(val: unknown): NhamSihuaVariant {
  if (val === undefined) return 'default';
  if (val === 'default' || val === 'luong-tu-ta-vu' || val === 'luong-tu-phu-vu') return val;
  throw new Error(`Invalid nhamVariant: ${String(val)}`);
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
  throw new Error(`Invalid focusRelative: ${String(val)}`);
}

function asOptionalString(val: unknown, name: string, fallback: string): string {
  if (val === undefined) return fallback;
  if (typeof val === 'string' && val.trim()) return val.trim();
  throw new Error(`Field '${name}' must be a non-empty string`);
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

  const temporal = normalizeBirthTemporal({
    year,
    month,
    day,
    hour,
    minute,
    second: 0,
    location,
    calendarMode,
  });
  const chart = compileChartIR({
    temporal,
    gender,
    ...(targetYear !== undefined ? { targetYear } : {}),
    ...(includeBacPhaiPhiTinh ? { includeBacPhaiPhiTinh: true } : {}),
  });
  return { temporal, chart };
}

export function callSovanaTool(name: string, args: Record<string, unknown>): Record<string, unknown> {
  switch (name) {
    case 'resolve_vietnam_location': {
      if (args.query !== undefined && (typeof args.query !== 'string' || !args.query.trim())) {
        throw new Error('Field "query" must be a non-empty string');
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
      const resolved = resolveLocation(query);
      const mapped34 = resolved.province63Code ? map63To34(resolved.province63Code) : null;
      const mapped63 = resolved.post2025Id ? map34To63(resolved.post2025Id) : [];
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
          throw new Error(`Invalid conversion mode: ${String(args.mode)}`);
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

      if (mode === 'lunar_to_solar') {
        const lunarYear = asInt(args.year, 'year', 1900, 2100);
        const lunarMonth = asInt(args.month, 'month', 1, 12);
        const lunarDay = asInt(args.day, 'day', 1, 30);
        const solar = convertLunarToSolar({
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
      const temporal = normalizeBirthTemporal({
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
      });
      const isLunarDivergentVnCn =
        temporal.lunarVn.lunarYear !== temporal.lunarCn.lunarYear ||
        temporal.lunarVn.lunarMonth !== temporal.lunarCn.lunarMonth ||
        temporal.lunarVn.lunarDay !== temporal.lunarCn.lunarDay ||
        temporal.lunarVn.isLeapMonth !== temporal.lunarCn.isLeapMonth;
      return {
        mode,
        isLunarDivergentVnCn,
        sha256: sha256Canonical(temporal),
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
        throw new Error(`Invalid silo: ${String(siloArg)}`);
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
        ? analyzeZiweiMultiLayerSihua(sihuaTarget, temporal, {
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

      return {
        schemaVersion: chart.schemaVersion,
        chartSha256: sha256Canonical(chart),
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
        ...(includePatterns ? { structuredPatterns: detectStructuredPatterns(primary) } : {}),
        ...(includeDinhTapCuc
          ? {
              dinhTapCuc: detectDinhTapCuc(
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
        baziSha256: sha256Canonical(chart.bazi),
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
        const parsed = args.lines.map((v) => {
          if (v === 6 || v === 7 || v === 8 || v === 9) return v as LiuyaoLineValue;
          throw new Error(`Invalid coin line value: ${String(v)} (expected 6, 7, 8, or 9)`);
        });
        lines = parsed as [
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
          LiuyaoLineValue,
        ];
      }
      const divination = castDivinationAtInstant({
        location,
        ...(nowMs !== undefined ? { nowMs } : {}),
        ...(lines !== undefined ? { lines } : {}),
        ...(focusRelative !== undefined ? { focusRelative } : {}),
      });
      return {
        sha256: sha256Canonical(divination),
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
      const report = evaluateHopBan(chartA, chartB, {
        silo,
        labelA,
        labelB,
        ...(targetYear !== undefined ? { targetYear } : {}),
      });
      return {
        sha256: sha256Canonical(report),
        report,
      };
    }

    default:
      throw new Error(`Unknown SOVANA MCP tool: ${name}`);
  }
}
