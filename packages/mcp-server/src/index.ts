import {
  type CalendarMode,
  type LateZiPolicy,
  type LeapMonthPolicy,
  type LocationQuery,
  type NormalizeBirthInput,
  type NormalizedBirthTemporal,
  map34To63,
  map63To34,
  normalizeBirthTemporal,
  resolveLocation,
  sha256Canonical,
} from '@sovana/geo-time';
import {
  type ChartIR,
  type CompileChartInput,
  type Gender,
  type LiuyaoLineValue,
  compileChartIR,
} from '@sovana/kernel';
import {
  type InitRectificationOptions,
  type IsomorphicContextFilter,
  type RectificationQuestion,
  type RectificationState,
  type RuleIR,
  type WeightedCandidateReport,
  answerQuestion,
  computeInvariantIntersection,
  createInitialRectificationState,
  evaluateRulesDAG,
  selectNextQuestion,
} from '@sovana/solver';
import { McpProtocolDispatcher, type McpToolDefinition } from './protocol.js';
import { StdioFrameCodec, attachStdioServer } from './transport.js';

export { McpProtocolDispatcher, type McpToolDefinition } from './protocol.js';
export { StdioFrameCodec, attachStdioServer, type FramingMode, type ParsedFrame } from './transport.js';

const SHORTHAND_LOCATIONS: Record<string, string> = {
  'tp.hcm': 'TP. Hồ Chí Minh',
  'tp hcm': 'TP. Hồ Chí Minh',
  tphcm: 'TP. Hồ Chí Minh',
  hcm: 'TP. Hồ Chí Minh',
  hn: 'Hà Nội',
  dn: 'Đà Nẵng',
  'đn': 'Đà Nẵng',
};

function sanitizeLocationQuery(raw: unknown): LocationQuery {
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    const mapped = SHORTHAND_LOCATIONS[trimmed.toLowerCase()];
    return mapped ?? trimmed;
  }
  if (typeof raw === 'object' && raw !== null && !Array.isArray(raw)) {
    const obj = raw as Record<string, unknown>;
    const out: { code?: string; name?: string; lat?: number; lon?: number } = {};
    if (typeof obj['code'] === 'string') out.code = obj['code'];
    if (typeof obj['name'] === 'string') {
      const t = obj['name'].trim();
      out.name = SHORTHAND_LOCATIONS[t.toLowerCase()] ?? t;
    }
    if (typeof obj['lat'] === 'number') out.lat = obj['lat'];
    if (typeof obj['lon'] === 'number') out.lon = obj['lon'];
    return out;
  }
  throw new Error('location must be a non-empty string or { code, name, lat, lon } object');
}

function parseBirthInput(args: Record<string, unknown>): NormalizeBirthInput {
  const year = Number(args['year']);
  const month = Number(args['month']);
  const day = Number(args['day']);
  const hour = args['hour'] !== undefined ? Number(args['hour']) : 12;
  const minute = args['minute'] !== undefined ? Number(args['minute']) : 0;
  if (!Number.isInteger(year) || !Number.isInteger(month) || !Number.isInteger(day)) {
    throw new Error('year, month, and day must be integers');
  }
  const input: NormalizeBirthInput = {
    year,
    month,
    day,
    hour,
    minute,
    location: sanitizeLocationQuery(args['location']),
  };
  if (typeof args['second'] === 'number') input.second = args['second'];
  if (typeof args['ianaTimeZone'] === 'string') input.ianaTimeZone = args['ianaTimeZone'];
  if (typeof args['calendarMode'] === 'string') input.calendarMode = args['calendarMode'] as CalendarMode;
  if (typeof args['leapMonthPolicy'] === 'string') input.leapMonthPolicy = args['leapMonthPolicy'] as LeapMonthPolicy;
  if (typeof args['lateZiPolicy'] === 'string') input.lateZiPolicy = args['lateZiPolicy'] as LateZiPolicy;
  if (args['migrationDestination'] !== undefined && args['migrationDestination'] !== null && args['migrationDestination'] !== '') {
    input.migrationDestination = sanitizeLocationQuery(args['migrationDestination']);
  }
  return input;
}

function buildChartFromArgs(args: Record<string, unknown>): ChartIR {
  if (typeof args['chart'] === 'object' && args['chart'] !== null && !Array.isArray(args['chart'])) {
    return args['chart'] as ChartIR;
  }
  const temporal: NormalizedBirthTemporal =
    typeof args['temporal'] === 'object' && args['temporal'] !== null
      ? (args['temporal'] as NormalizedBirthTemporal)
      : normalizeBirthTemporal(parseBirthInput(args));

  const gender: Gender = args['gender'] === 'female' ? 'female' : 'male';
  const compileInput: CompileChartInput = {
    temporal,
    gender,
  };
  if (typeof args['targetYear'] === 'number') {
    compileInput.targetYear = args['targetYear'];
  }
  if (Array.isArray(args['liuyaoLines'])) {
    compileInput.liuyaoLines = (args['liuyaoLines'] as unknown[]).map((v) => Number(v) as LiuyaoLineValue);
  }
  if (typeof args['castMaiHoa'] === 'boolean') {
    compileInput.castMaiHoa = args['castMaiHoa'];
  }
  return compileChartIR(compileInput);
}

const BIRTH_SCHEMA_PROPERTIES: Record<string, unknown> = {
  year: { type: 'integer', minimum: 1900, maximum: 2100, description: 'Gregorian civil year (1900..2100)' },
  month: { type: 'integer', minimum: 1, maximum: 12, description: 'Gregorian civil month (1..12)' },
  day: { type: 'integer', minimum: 1, maximum: 31, description: 'Gregorian civil day (1..31)' },
  hour: { type: 'integer', minimum: 0, maximum: 23, description: 'Wall-clock hour (0..23)' },
  minute: { type: 'integer', minimum: 0, maximum: 59, description: 'Wall-clock minute (0..59)' },
  second: { type: 'integer', minimum: 0, maximum: 59, description: 'Wall-clock second (0..59)' },
  location: {
    description: 'Vietnam province (63 legacy or 34 post-2025), ~705 district, historical alias, island, or {lat, lon}',
    oneOf: [{ type: 'string' }, { type: 'object' }],
  },
  ianaTimeZone: { type: 'string', description: 'Optional IANA timezone for international coordinates' },
  calendarMode: {
    type: 'string',
    enum: ['VN_UTC7', 'CN_UTC8', 'VN_HISTORICAL'],
    description: 'Lunar calendar meridian policy (default VN_HISTORICAL)',
  },
  leapMonthPolicy: {
    type: 'string',
    enum: ['keep', 'split-15', 'next-month', 'prev-month'],
    description: 'Intercalary leap-month folding policy (default keep)',
  },
  lateZiPolicy: {
    type: 'string',
    enum: ['next-day', 'current-day'],
    description: '23:00-00:00 Late Zi day-pillar boundary policy',
  },
  migrationDestination: {
    description: 'Optional current residence for WGS-84 Vincenty geodesic migration vector',
    oneOf: [{ type: 'string' }, { type: 'object' }],
  },
};

export const SOVANA_MCP_TOOLS: readonly McpToolDefinition[] = [
  {
    name: 'sovana_resolve_location',
    description:
      'Bidirectional Vietnam Bi-Temporal GIS resolver: maps 63 legacy provinces + ~705 districts <-> 34 post-2025 provinces, pre-1997 historical aliases (Sài Gòn, Hà Tây...), and islands (Hoàng Sa, Trường Sa, Phú Quốc, Côn Đảo).',
    inputSchema: {
      type: 'object',
      properties: {
        query: {
          description: 'Location name, administrative code, historical alias, island, or {lat, lon}',
          oneOf: [{ type: 'string' }, { type: 'object' }],
        },
      },
      required: ['query'],
    },
    handler: (args) => {
      const q = sanitizeLocationQuery(args['query']);
      const location = resolveLocation(q);
      const post2025Province = location.province63Code ? map63To34(location.province63Code) : null;
      const mergedLegacy63Provinces = location.post2025Id ? map34To63(location.post2025Id) : [];
      return {
        location,
        post2025Province,
        mergedLegacy63Provinces,
        sha256: sha256Canonical(location),
      };
    },
  },
  {
    name: 'sovana_normalize_birth',
    description:
      'Normalizes civil birth wall-clock time via historical North/South Vietnam TZ regimes (1945 UTC+9, 1960-1975 DRV UTC+7 vs RVN UTC+8), Meeus Equation of Time + longitude True Solar Time, NASA JPL DE440s VN/CN Lunar, and Vincenty migration azimuth.',
    inputSchema: {
      type: 'object',
      properties: BIRTH_SCHEMA_PROPERTIES,
      required: ['year', 'month', 'day', 'hour', 'minute', 'location'],
    },
    handler: (args) => {
      const temporal = normalizeBirthTemporal(parseBirthInput(args));
      return {
        temporal,
        sha256: sha256Canonical(temporal),
      };
    },
  },
  {
    name: 'sovana_cast_chart',
    description:
      'Compiles deterministic ChartIR across isolated axiomatic silos (nam-phai + toan-thu), quantitative 4-Pillar Bát Tự (Cùng Thông Bảo Giám Điều Hậu + basis-point strength), optional 64-hexagram Lục Hào / Mai Hoa, empiricalForks, and canonical SHA-256.',
    inputSchema: {
      type: 'object',
      properties: {
        ...BIRTH_SCHEMA_PROPERTIES,
        gender: { type: 'string', enum: ['male', 'female'], description: 'Biological/chart gender' },
        targetYear: { type: 'integer', description: 'Optional target year for Lưu Niên / Tiểu Hạn' },
        liuyaoLines: {
          type: 'array',
          items: { type: 'integer', enum: [6, 7, 8, 9] },
          minItems: 6,
          maxItems: 6,
          description: 'Optional 6 Lục Hào coin/yarrow line values [line1..line6] in {6,7,8,9}',
        },
        castMaiHoa: { type: 'boolean', description: 'Derive Mai Hoa Dịch Số hexagram automatically from birth timestamp' },
      },
      required: ['year', 'month', 'day', 'hour', 'minute', 'location', 'gender'],
    },
    handler: (args) => {
      const chart = buildChartFromArgs(args);
      return {
        chart,
        sha256: sha256Canonical(chart),
      };
    },
  },
  {
    name: 'sovana_solve_dag',
    description:
      'Executes the Stratified Forward-Chaining Datalog/DAG Solver over ChartIR, returning Church-Rosser canonical ProvenanceAST nodes and ParaconsistentConflict records (lưỡng thuyết).',
    inputSchema: {
      type: 'object',
      properties: {
        ...BIRTH_SCHEMA_PROPERTIES,
        gender: { type: 'string', enum: ['male', 'female'] },
        castMaiHoa: { type: 'boolean' },
        chart: { type: 'object', description: 'Optional pre-compiled ChartIR (if omitted, compiled from birth args)' },
        rules: { type: 'array', description: 'Optional custom RuleIR[] array (defaults to public_rules_50.json)' },
        contextFilter: {
          type: 'object',
          properties: {
            careerCategory: { type: 'string' },
            setting: { type: 'string' },
          },
        },
      },
    },
    handler: (args) => {
      const chart = buildChartFromArgs(args);
      const rules = Array.isArray(args['rules']) ? (args['rules'] as RuleIR[]) : undefined;
      const ctx =
        typeof args['contextFilter'] === 'object' && args['contextFilter'] !== null
          ? (args['contextFilter'] as IsomorphicContextFilter)
          : undefined;
      const report = evaluateRulesDAG(chart, rules, ctx);
      return {
        report,
        chartSha256: sha256Canonical(chart),
        sha256: sha256Canonical(report),
      };
    },
  },
  {
    name: 'sovana_rectify_birth_hour',
    description:
      'Runs Maximum-Information-Gain (Shannon Entropy) Anti-Barnum Bayesian Birth-Hour Disambiguation: selects highest-ΔH objective question, updates posteriors with Safety Brake (P >= 0.80 & ratio >= 3.0 -> LOCKED), or falls back to Invariant Intersection.',
    inputSchema: {
      type: 'object',
      properties: {
        state: { type: 'object', description: 'Optional existing RectificationState to continue session' },
        candidateBranches: {
          type: 'array',
          items: { type: 'integer', minimum: 0, maximum: 11 },
          description: 'Optional subset of Earthly Branches (0=Tý .. 11=Hợi) to initialize priors over',
        },
        userAge: { type: 'integer', minimum: 0, maximum: 120, description: 'Optional age filter for question cohorts' },
        maxQuestions: { type: 'integer', minimum: 1, maximum: 12, description: 'Maximum questions before fallback (default 5)' },
        answers: {
          type: 'array',
          description: 'Sequence of objective answers [{ questionId, answerValue }] to apply via Bayes update',
          items: {
            type: 'object',
            properties: {
              questionId: { type: 'string' },
              answerValue: { type: 'string' },
            },
            required: ['questionId', 'answerValue'],
          },
        },
        questionBank: { type: 'array', description: 'Optional custom Anti-Barnum RectificationQuestion[] bank' },
        year: { type: 'integer' },
        month: { type: 'integer' },
        day: { type: 'integer' },
        location: { oneOf: [{ type: 'string' }, { type: 'object' }] },
        gender: { type: 'string', enum: ['male', 'female'] },
        computeIntersection: {
          type: 'boolean',
          description: 'If true (or when status === INVARIANT_INTERSECTION) and birth date/location provided, compute InvariantIntersection across surviving hours',
        },
      },
    },
    handler: (args) => {
      const bank = Array.isArray(args['questionBank'])
        ? (args['questionBank'] as RectificationQuestion[])
        : undefined;
      let state: RectificationState;
      if (typeof args['state'] === 'object' && args['state'] !== null && !Array.isArray(args['state'])) {
        state = args['state'] as RectificationState;
      } else {
        const initOpts: InitRectificationOptions = {
          ...(Array.isArray(args['candidateBranches'])
            ? { candidateBranches: (args['candidateBranches'] as unknown[]).map(Number) }
            : {}),
          ...(typeof args['maxQuestions'] === 'number' ? { maxQuestions: args['maxQuestions'] } : {}),
          ...(typeof args['userAge'] === 'number' ? { userAge: args['userAge'] } : {}),
        };
        state = createInitialRectificationState(initOpts);
      }

      if (Array.isArray(args['answers'])) {
        for (const item of args['answers'] as Record<string, unknown>[]) {
          const qId = String(item['questionId'] ?? '');
          const ansVal = String(item['answerValue'] ?? item['optionId'] ?? '');
          state = answerQuestion(state, qId, ansVal, bank);
        }
      }

      const nextQuestion = state.status === 'ACTIVE' ? selectNextQuestion(state, bank) : null;

      let invariantIntersection: unknown = null;
      const shouldIntersect =
        (args['computeIntersection'] === true || state.status === 'INVARIANT_INTERSECTION') &&
        args['year'] !== undefined &&
        args['month'] !== undefined &&
        args['day'] !== undefined &&
        args['location'] !== undefined;

      if (shouldIntersect) {
        const surviving = state.candidates.filter((c) => c.probMicro >= 50_000);
        const chosen = surviving.length > 0 ? surviving : state.candidates.slice(0, 1);
        const gender: Gender = args['gender'] === 'female' ? 'female' : 'male';
        const loc = sanitizeLocationQuery(args['location']);
        const weightedReports: WeightedCandidateReport[] = [];
        let refBazi: ChartIR['bazi'] | null = null;
        for (const cand of chosen) {
          const representativeHour = cand.shichenBranch === 0 ? 0 : cand.shichenBranch * 2;
          const temp = normalizeBirthTemporal({
            year: Number(args['year']),
            month: Number(args['month']),
            day: Number(args['day']),
            hour: representativeHour,
            minute: 0,
            location: loc,
          });
          const cIr = compileChartIR({ temporal: temp, gender });
          if (refBazi === null) refBazi = cIr.bazi;
          weightedReports.push({
            report: evaluateRulesDAG(cIr),
            probMicro: cand.probMicro,
            shichenBranch: cand.shichenBranch,
          });
        }
        if (refBazi !== null && weightedReports.length > 0) {
          invariantIntersection = computeInvariantIntersection(weightedReports, refBazi);
        }
      }

      const payload = {
        state,
        nextQuestion,
        invariantIntersection,
      };
      return {
        ...payload,
        sha256: sha256Canonical(payload),
      };
    },
  },
];

export function createSovanaMcpDispatcher(): McpProtocolDispatcher {
  return new McpProtocolDispatcher(SOVANA_MCP_TOOLS);
}

export function startStdioMcpServer(
  input: NodeJS.ReadableStream = process.stdin,
  output: NodeJS.WritableStream = process.stdout,
): { close: () => void } {
  const dispatcher = createSovanaMcpDispatcher();
  return attachStdioServer(
    input as unknown as import('node:stream').Readable,
    output as unknown as import('node:stream').Writable,
    (rawText) => dispatcher.handleRawFrame(rawText),
  );
}
