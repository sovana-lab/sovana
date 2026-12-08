import { randomBytes } from 'node:crypto';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import {
  isValidCivilDate,
  normalizeBirthTemporal,
  sha256Canonical,
  type CalendarMode,
  type TimeMode,
} from 'sovana-geo-time';
import { compileChartIR, type Gender, type ZiweiSilo } from 'sovana-kernel';

export const DOSSIER_SLUG_REGEX = /^[a-z0-9][a-z0-9_-]{0,47}$/;
export const MAX_DOSSIER_BYTES = 256 * 1024;

export type DossierAction =
  | 'list'
  | 'get'
  | 'save_profile'
  | 'log_verified_event'
  | 'log_prediction'
  | 'score_prediction'
  | 'delete';

export type PredictionAccuracy = 'hit' | 'partial' | 'miss' | 'pending';

export interface DossierBirthInput {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  gender: Gender;
  location: string;
  calendarMode: CalendarMode;
  timeMode?: TimeMode | undefined;
  silo?: ZiweiSilo | undefined;
}

export interface DossierVerifiedEvent {
  id: string;
  year: number;
  palace: string;
  summary: string;
  matchedStars: string[];
  verified: boolean;
  loggedAt: string;
}

export interface DossierPrediction {
  id: string;
  createdAt: string;
  targetPeriod: string;
  claim: string;
  outcome: string | null;
  accuracy: PredictionAccuracy;
  scoredAt?: string | null;
}

export interface DossierRecord {
  schemaVersion: '1.0.0';
  slug: string;
  displayName?: string | undefined;
  relation: string;
  birth: DossierBirthInput | null;
  chartSha256: string;
  careerContext: string;
  lifeContextSummary?: Record<string, unknown> | undefined;
  verifiedEvents: DossierVerifiedEvent[];
  predictions: DossierPrediction[];
  createdAt: string;
  updatedAt: string;
}

const VALID_ACTIONS = new Set<string>([
  'list',
  'get',
  'save_profile',
  'log_verified_event',
  'log_prediction',
  'score_prediction',
  'delete',
]);

function hasControlChar(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 32 || c === 127) return true;
  }
  return false;
}

function asNonEmptyString(val: unknown, name: string, maxLen = 4096): string {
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
  if (trimmed.length > maxLen) {
    throw new Error(`Field '${name}' exceeds maximum length (${maxLen})`);
  }
  return trimmed;
}

function asOptionalSafeString(
  val: unknown,
  name: string,
  fallback: string,
  maxLen = 4096,
): string {
  if (val === undefined) return fallback;
  if (typeof val !== 'string') {
    throw new Error(`Field '${name}' must be a string`);
  }
  if (hasControlChar(val)) {
    throw new Error(`Field '${name}' contains forbidden control characters`);
  }
  const trimmed = val.trim();
  if (trimmed.length > maxLen) {
    throw new Error(`Field '${name}' exceeds maximum length (${maxLen})`);
  }
  return trimmed;
}

function asSafeInt(val: unknown, name: string, min: number, max: number, fallback?: number): number {
  if (val === undefined) {
    if (fallback !== undefined) return fallback;
    throw new Error(`Missing required integer field '${name}'`);
  }
  if (typeof val !== 'number' || !Number.isSafeInteger(val) || val < min || val > max) {
    throw new Error(`Field '${name}' must be an integer in [${min}, ${max}]`);
  }
  return val === 0 ? 0 : val;
}

export function validateSlug(val: unknown): string {
  if (typeof val !== 'string' || hasControlChar(val) || !DOSSIER_SLUG_REGEX.test(val)) {
    throw new Error(
      'Invalid dossier slug: must match /^[a-z0-9][a-z0-9_-]{0,47}$/ (lowercase ASCII alphanumeric, "_" or "-")',
    );
  }
  return val;
}

export function resolveDossierDir(env: NodeJS.ProcessEnv = process.env): string | null {
  const raw = env.SOVANA_DOSSIER_DIR;
  if (raw === undefined) return null;
  if (hasControlChar(raw)) {
    throw new Error('Environment variable SOVANA_DOSSIER_DIR contains forbidden control characters');
  }
  const trimmed = raw.trim();
  if (!trimmed) return null;
  let expanded = trimmed;
  if (trimmed === '~') {
    expanded = os.homedir();
  } else if (trimmed.startsWith('~/') || trimmed.startsWith('~\\')) {
    expanded = path.join(os.homedir(), trimmed.slice(2));
  }
  return path.resolve(expanded);
}

export function ensureSafeBaseDir(absDir: string, createIfMissing: boolean): string | null {
  let exists = false;
  try {
    fs.lstatSync(absDir);
    exists = true;
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code !== 'ENOENT') {
      throw err;
    }
  }

  if (!exists) {
    if (!createIfMissing) return null;
    fs.mkdirSync(absDir, { recursive: true, mode: 0o700 });
  }

  const st = fs.lstatSync(absDir);
  if (st.isSymbolicLink() || !st.isDirectory()) {
    throw new Error('SOVANA_DOSSIER_DIR must be a real directory (symlinks are forbidden)');
  }
  return fs.realpathSync(absDir);
}

export function resolveSafeDossierPath(realBase: string, slug: string): string {
  const cleanSlug = validateSlug(slug);
  const candidate = path.join(realBase, `${cleanSlug}.json`);
  const resolvedCandidate = path.resolve(candidate);
  if (
    path.dirname(resolvedCandidate) !== realBase ||
    path.basename(resolvedCandidate) !== `${cleanSlug}.json`
  ) {
    throw new Error(`Refusing unsafe dossier path for slug '${cleanSlug}'`);
  }

  try {
    const st = fs.lstatSync(resolvedCandidate);
    if (st.isSymbolicLink() || !st.isFile()) {
      throw new Error(`Refusing to access symlink or non-regular dossier file for '${cleanSlug}'`);
    }
    if (fs.realpathSync(resolvedCandidate) !== resolvedCandidate) {
      throw new Error(`Refusing path escape for dossier '${cleanSlug}'`);
    }
    if (st.size > MAX_DOSSIER_BYTES) {
      throw new Error(
        `Dossier file '${cleanSlug}.json' (${st.size} B) exceeds max allowed size (${MAX_DOSSIER_BYTES} B)`,
      );
    }
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code !== 'ENOENT') {
      throw err;
    }
  }

  return resolvedCandidate;
}

function readExistingDossier(realBase: string, slug: string): DossierRecord | null {
  const targetPath = resolveSafeDossierPath(realBase, slug);
  let raw: string;
  try {
    raw = fs.readFileSync(targetPath, 'utf8');
  } catch (err) {
    if ((err as NodeJS.ErrnoException).code === 'ENOENT') {
      return null;
    }
    throw err;
  }
  if (Buffer.byteLength(raw, 'utf8') > MAX_DOSSIER_BYTES) {
    throw new Error(`Dossier '${slug}.json' exceeds maximum allowed size (${MAX_DOSSIER_BYTES} B)`);
  }
  const parsed = JSON.parse(raw) as unknown;
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error(`Corrupted dossier JSON for '${slug}'`);
  }
  const rec = parsed as Partial<DossierRecord>;
  if (rec.slug !== slug) {
    throw new Error(`Dossier slug mismatch in '${slug}.json'`);
  }
  return {
    schemaVersion: '1.0.0',
    slug,
    ...(typeof rec.displayName === 'string' ? { displayName: rec.displayName } : {}),
    relation: typeof rec.relation === 'string' ? rec.relation : 'self',
    birth: rec.birth ?? null,
    chartSha256: typeof rec.chartSha256 === 'string' ? rec.chartSha256 : '',
    careerContext: typeof rec.careerContext === 'string' ? rec.careerContext : '',
    ...(rec.lifeContextSummary &&
    typeof rec.lifeContextSummary === 'object' &&
    !Array.isArray(rec.lifeContextSummary)
      ? { lifeContextSummary: rec.lifeContextSummary }
      : {}),
    verifiedEvents: Array.isArray(rec.verifiedEvents) ? rec.verifiedEvents : [],
    predictions: Array.isArray(rec.predictions) ? rec.predictions : [],
    createdAt: typeof rec.createdAt === 'string' ? rec.createdAt : new Date().toISOString(),
    updatedAt: typeof rec.updatedAt === 'string' ? rec.updatedAt : new Date().toISOString(),
  };
}

function atomicWriteDossier(realBase: string, slug: string, record: DossierRecord): string {
  const serialized = `${JSON.stringify(record, null, 2)}\n`;
  const bytes = Buffer.byteLength(serialized, 'utf8');
  if (bytes > MAX_DOSSIER_BYTES) {
    throw new Error(
      `Dossier payload (${bytes} B) exceeds maximum allowed size (${MAX_DOSSIER_BYTES} B)`,
    );
  }
  const targetPath = resolveSafeDossierPath(realBase, slug);
  const tmpPath = path.join(realBase, `.${slug}.${process.pid}.${randomBytes(6).toString('hex')}.tmp`);
  try {
    fs.writeFileSync(tmpPath, serialized, { encoding: 'utf8', flag: 'wx', mode: 0o600 });
    resolveSafeDossierPath(realBase, slug);
    fs.renameSync(tmpPath, targetPath);
  } catch (err) {
    fs.rmSync(tmpPath, { force: true });
    throw err;
  }
  return targetPath;
}

function parseBirthInput(raw: unknown): DossierBirthInput {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    throw new Error('Field "birth" must be an object with year, month, day, hour, gender');
  }
  const obj = raw as Record<string, unknown>;
  const year = asSafeInt(obj.year, 'birth.year', 1900, 2100);
  const month = asSafeInt(obj.month, 'birth.month', 1, 12);
  const day = asSafeInt(obj.day, 'birth.day', 1, 31);
  if (!isValidCivilDate(year, month, day)) {
    throw new Error(
      `Invalid Gregorian civil date: ${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`,
    );
  }
  const hour = asSafeInt(obj.hour, 'birth.hour', 0, 23);
  const minute = asSafeInt(obj.minute, 'birth.minute', 0, 59, 0);
  if (obj.gender !== 'male' && obj.gender !== 'female') {
    throw new Error('Field "birth.gender" must be "male" or "female"');
  }
  const location = asOptionalSafeString(obj.location, 'birth.location', 'Hà Nội', 128) || 'Hà Nội';
  const calRaw = obj.calendarMode ?? 'VN_HISTORICAL';
  if (calRaw !== 'VN_HISTORICAL' && calRaw !== 'VN_UTC7' && calRaw !== 'CN_UTC8') {
    throw new Error('Field "birth.calendarMode" must be VN_HISTORICAL, VN_UTC7, or CN_UTC8');
  }
  let timeMode: TimeMode | undefined;
  if (obj.timeMode !== undefined) {
    if (obj.timeMode !== 'civil' && obj.timeMode !== 'true-solar') {
      throw new Error('Field "birth.timeMode" must be "civil" or "true-solar"');
    }
    timeMode = obj.timeMode;
  }
  let silo: ZiweiSilo | undefined;
  if (obj.silo !== undefined) {
    if (obj.silo !== 'nam-phai' && obj.silo !== 'toan-thu' && obj.silo !== 'bac-phai-phi-tinh') {
      throw new Error('Field "birth.silo" must be nam-phai, toan-thu, or bac-phai-phi-tinh');
    }
    silo = obj.silo;
  }
  return {
    year,
    month,
    day,
    hour,
    minute,
    gender: obj.gender,
    location,
    calendarMode: calRaw,
    ...(timeMode !== undefined ? { timeMode } : {}),
    ...(silo !== undefined ? { silo } : {}),
  };
}

function computeChartShaForBirth(birth: DossierBirthInput): string {
  const temporal = normalizeBirthTemporal({
    year: birth.year,
    month: birth.month,
    day: birth.day,
    hour: birth.hour,
    minute: birth.minute,
    second: 0,
    location: birth.location,
    calendarMode: birth.calendarMode,
    ...(birth.timeMode !== undefined ? { timeMode: birth.timeMode } : {}),
  });
  const chart = compileChartIR({
    temporal,
    gender: birth.gender,
    ...(birth.silo === 'bac-phai-phi-tinh' ? { includeBacPhaiPhiTinh: true } : {}),
  });
  return sha256Canonical(chart);
}

function computePredictionStats(predictions: readonly DossierPrediction[]) {
  let hit = 0;
  let partial = 0;
  let miss = 0;
  let pending = 0;
  for (const p of predictions) {
    if (p.accuracy === 'hit') hit++;
    else if (p.accuracy === 'partial') partial++;
    else if (p.accuracy === 'miss') miss++;
    else pending++;
  }
  return {
    total: predictions.length,
    scored: hit + partial + miss,
    hit,
    partial,
    miss,
    pending,
  };
}

export function attachLifeContextSummary(
  slug: unknown,
  summary: Record<string, unknown>,
  env: NodeJS.ProcessEnv = process.env,
): { slug: string; filePath: string; updatedAt: string } {
  const cleanSlug = validateSlug(slug);
  const absDir = resolveDossierDir(env);
  if (!absDir) {
    throw new Error(
      'Cannot write life context summary because SOVANA_DOSSIER_DIR is not set (use --dry-run to preview).',
    );
  }
  const realBase = ensureSafeBaseDir(absDir, true)!;
  const nowIso = new Date().toISOString();
  const existing = readExistingDossier(realBase, cleanSlug);
  const record: DossierRecord = existing
    ? {
        ...existing,
        lifeContextSummary: summary,
        updatedAt: nowIso,
      }
    : {
        schemaVersion: '1.0.0',
        slug: cleanSlug,
        relation: 'self',
        birth: null,
        chartSha256: '',
        careerContext:
          typeof summary.primaryWorkDomain === 'string' ? summary.primaryWorkDomain : '',
        lifeContextSummary: summary,
        verifiedEvents: [],
        predictions: [],
        createdAt: nowIso,
        updatedAt: nowIso,
      };
  const filePath = atomicWriteDossier(realBase, cleanSlug, record);
  return { slug: cleanSlug, filePath, updatedAt: nowIso };
}

export function handleManageDossier(
  args: Record<string, unknown>,
  env: NodeJS.ProcessEnv = process.env,
): Record<string, unknown> {
  if (typeof args.action !== 'string' || !VALID_ACTIONS.has(args.action)) {
    throw new Error(
      'Field "action" must be one of list, get, save_profile, log_verified_event, log_prediction, score_prediction, delete',
    );
  }
  const action = args.action as DossierAction;
  const absDir = resolveDossierDir(env);
  if (!absDir) {
    return {
      enabled: false,
      action,
      message:
        'Destiny Memory (manage_dossier) is disabled by default for privacy. Set SOVANA_DOSSIER_DIR in your MCP server env to enable local dossier storage.',
      optInConfigExample: {
        mcpServers: {
          sovana: {
            command: 'npx',
            args: ['-y', 'sovana-mcp'],
            env: {
              SOVANA_DOSSIER_DIR: '~/.sovana/dossiers',
            },
          },
        },
      },
    };
  }

  switch (action) {
    case 'list': {
      const realBase = ensureSafeBaseDir(absDir, false);
      if (!realBase) {
        return { enabled: true, action, count: 0, dossiers: [] };
      }
      const entries = fs.readdirSync(realBase, { withFileTypes: true });
      const dossiers: Array<Record<string, unknown>> = [];
      for (const entry of entries) {
        if (entry.isSymbolicLink() || !entry.isFile()) continue;
        if (!entry.name.endsWith('.json')) continue;
        const stem = entry.name.slice(0, -5);
        if (!DOSSIER_SLUG_REGEX.test(stem)) continue;
        const rec = readExistingDossier(realBase, stem);
        if (!rec) continue;
        dossiers.push({
          slug: rec.slug,
          ...(rec.displayName ? { displayName: rec.displayName } : {}),
          relation: rec.relation,
          chartSha256: rec.chartSha256,
          careerContext: rec.careerContext,
          verifiedEventsCount: rec.verifiedEvents.length,
          predictionsCount: rec.predictions.length,
          hasLifeContextSummary: Boolean(rec.lifeContextSummary),
          updatedAt: rec.updatedAt,
        });
      }
      dossiers.sort((a, b) => String(a.slug).localeCompare(String(b.slug)));
      return { enabled: true, action, count: dossiers.length, dossiers };
    }

    case 'get': {
      const slug = validateSlug(args.slug);
      const realBase = ensureSafeBaseDir(absDir, false);
      if (!realBase) {
        return { enabled: true, action, found: false, slug };
      }
      const dossier = readExistingDossier(realBase, slug);
      if (!dossier) {
        return { enabled: true, action, found: false, slug };
      }
      return {
        enabled: true,
        action,
        found: true,
        dossier,
        accuracyStats: computePredictionStats(dossier.predictions),
      };
    }

    case 'save_profile': {
      const slug = validateSlug(args.slug);
      const birth = parseBirthInput(args.birth);
      const explicitRelation =
        args.relation !== undefined
          ? asOptionalSafeString(args.relation, 'relation', 'self', 64) || 'self'
          : undefined;
      const careerContext = asOptionalSafeString(args.careerContext, 'careerContext', '', 512);
      const displayNameRaw =
        args.displayName !== undefined
          ? asNonEmptyString(args.displayName, 'displayName', 128)
          : undefined;
      let chartSha256: string;
      if (args.chartSha256 !== undefined) {
        if (typeof args.chartSha256 !== 'string' || !/^[0-9a-f]{64}$/.test(args.chartSha256)) {
          throw new Error('Field "chartSha256" must be a 64-character lowercase hex SHA-256 digest');
        }
        chartSha256 = args.chartSha256;
      } else {
        chartSha256 = computeChartShaForBirth(birth);
      }

      const realBase = ensureSafeBaseDir(absDir, true)!;
      const existing = readExistingDossier(realBase, slug);
      const relation = explicitRelation ?? existing?.relation ?? 'self';
      const nowIso = new Date().toISOString();
      const record: DossierRecord = {
        schemaVersion: '1.0.0',
        slug,
        ...(displayNameRaw !== undefined
          ? { displayName: displayNameRaw }
          : existing?.displayName !== undefined
            ? { displayName: existing.displayName }
            : {}),
        relation,
        birth,
        chartSha256,
        careerContext: careerContext || existing?.careerContext || '',
        ...(existing?.lifeContextSummary ? { lifeContextSummary: existing.lifeContextSummary } : {}),
        verifiedEvents: existing?.verifiedEvents ?? [],
        predictions: existing?.predictions ?? [],
        createdAt: existing?.createdAt ?? nowIso,
        updatedAt: nowIso,
      };
      atomicWriteDossier(realBase, slug, record);
      return {
        enabled: true,
        action,
        created: !existing,
        dossier: record,
      };
    }

    case 'log_verified_event': {
      const slug = validateSlug(args.slug);
      if (!args.event || typeof args.event !== 'object' || Array.isArray(args.event)) {
        throw new Error('Field "event" must be an object with year, palace, summary');
      }
      const evObj = args.event as Record<string, unknown>;
      const year = asSafeInt(evObj.year, 'event.year', 1900, 2100);
      const palace = asNonEmptyString(evObj.palace, 'event.palace', 64);
      const summary = asNonEmptyString(evObj.summary, 'event.summary', 1024);
      const matchedStars: string[] = [];
      if (evObj.matchedStars !== undefined) {
        if (!Array.isArray(evObj.matchedStars) || evObj.matchedStars.length > 32) {
          throw new Error('Field "event.matchedStars" must be an array of up to 32 strings');
        }
        for (let i = 0; i < evObj.matchedStars.length; i++) {
          if (!Object.prototype.hasOwnProperty.call(evObj.matchedStars, i)) {
            throw new Error('Field "event.matchedStars" must not contain sparse holes');
          }
          matchedStars.push(asNonEmptyString(evObj.matchedStars[i], `event.matchedStars[${i}]`, 64));
        }
      }
      const verified = evObj.verified === undefined ? true : Boolean(evObj.verified);
      if (evObj.verified !== undefined && typeof evObj.verified !== 'boolean') {
        throw new Error('Field "event.verified" must be a boolean');
      }

      const realBase = ensureSafeBaseDir(absDir, false);
      const existing = realBase ? readExistingDossier(realBase, slug) : null;
      if (!realBase || !existing) {
        throw new Error(`Dossier '${slug}' not found; call save_profile first`);
      }

      const nowIso = new Date().toISOString();
      const entry: DossierVerifiedEvent = {
        id: `evt-${year}-${randomBytes(4).toString('hex')}`,
        year,
        palace,
        summary,
        matchedStars,
        verified,
        loggedAt: nowIso,
      };
      const updated: DossierRecord = {
        ...existing,
        verifiedEvents: [...existing.verifiedEvents, entry],
        updatedAt: nowIso,
      };
      atomicWriteDossier(realBase, slug, updated);
      return {
        enabled: true,
        action,
        slug,
        event: entry,
        verifiedEventsCount: updated.verifiedEvents.length,
      };
    }

    case 'log_prediction': {
      const slug = validateSlug(args.slug);
      if (
        !args.prediction ||
        typeof args.prediction !== 'object' ||
        Array.isArray(args.prediction)
      ) {
        throw new Error('Field "prediction" must be an object with targetPeriod and claim');
      }
      const predObj = args.prediction as Record<string, unknown>;
      const targetPeriod = asNonEmptyString(predObj.targetPeriod, 'prediction.targetPeriod', 64);
      const claim = asNonEmptyString(predObj.claim, 'prediction.claim', 1024);
      const customId =
        predObj.id !== undefined ? asNonEmptyString(predObj.id, 'prediction.id', 64) : undefined;

      const realBase = ensureSafeBaseDir(absDir, false);
      const existing = realBase ? readExistingDossier(realBase, slug) : null;
      if (!realBase || !existing) {
        throw new Error(`Dossier '${slug}' not found; call save_profile first`);
      }

      const predId = customId ?? `pred-${randomBytes(4).toString('hex')}`;
      if (existing.predictions.some((p) => p.id === predId)) {
        throw new Error(`Prediction id '${predId}' already exists in dossier '${slug}'`);
      }

      const nowIso = new Date().toISOString();
      const entry: DossierPrediction = {
        id: predId,
        createdAt: nowIso,
        targetPeriod,
        claim,
        outcome: null,
        accuracy: 'pending',
        scoredAt: null,
      };
      const updated: DossierRecord = {
        ...existing,
        predictions: [...existing.predictions, entry],
        updatedAt: nowIso,
      };
      atomicWriteDossier(realBase, slug, updated);
      return {
        enabled: true,
        action,
        slug,
        prediction: entry,
        predictionsCount: updated.predictions.length,
      };
    }

    case 'score_prediction': {
      const slug = validateSlug(args.slug);
      const predictionId = asNonEmptyString(args.predictionId, 'predictionId', 64);
      const outcome = asNonEmptyString(args.outcome, 'outcome', 1024);
      if (args.accuracy !== 'hit' && args.accuracy !== 'partial' && args.accuracy !== 'miss') {
        throw new Error('Field "accuracy" must be "hit", "partial", or "miss"');
      }
      const accuracy = args.accuracy;

      const realBase = ensureSafeBaseDir(absDir, false);
      const existing = realBase ? readExistingDossier(realBase, slug) : null;
      if (!realBase || !existing) {
        throw new Error(`Dossier '${slug}' not found; call save_profile first`);
      }

      const idx = existing.predictions.findIndex((p) => p.id === predictionId);
      if (idx < 0) {
        throw new Error(`Prediction '${predictionId}' not found in dossier '${slug}'`);
      }

      const nowIso = new Date().toISOString();
      const updatedPred: DossierPrediction = {
        ...existing.predictions[idx]!,
        outcome,
        accuracy,
        scoredAt: nowIso,
      };
      const nextPredictions = [...existing.predictions];
      nextPredictions[idx] = updatedPred;

      const updated: DossierRecord = {
        ...existing,
        predictions: nextPredictions,
        updatedAt: nowIso,
      };
      atomicWriteDossier(realBase, slug, updated);
      return {
        enabled: true,
        action,
        slug,
        prediction: updatedPred,
        accuracyStats: computePredictionStats(nextPredictions),
      };
    }

    case 'delete': {
      const slug = validateSlug(args.slug);
      const realBase = ensureSafeBaseDir(absDir, false);
      if (!realBase) {
        return { enabled: true, action, slug, deleted: false };
      }
      const targetPath = resolveSafeDossierPath(realBase, slug);
      let existed = false;
      try {
        const st = fs.lstatSync(targetPath);
        if (st.isSymbolicLink() || !st.isFile()) {
          throw new Error(`Refusing to delete symlink or non-regular file '${slug}.json'`);
        }
        fs.unlinkSync(targetPath);
        existed = true;
      } catch (err) {
        if ((err as NodeJS.ErrnoException).code !== 'ENOENT') {
          throw err;
        }
      }
      return { enabled: true, action, slug, deleted: existed };
    }
  }
}
