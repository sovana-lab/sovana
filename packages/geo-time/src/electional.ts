import { getSovanaWasmEngine, loadElectionalAxiom } from './store.js';
import type {
  ElectionalActivity,
  ElectionalAxiomSpec,
  ElectionalDayResult,
  EvaluateElectionalDayInput,
  FindAuspiciousDatesInput,
  FindAuspiciousDatesResult,
} from './types.js';

export const ELECTIONAL_MAX_RANGE_DAYS = 93;

const ISO_DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

function hasControlChar(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 32 || c === 127) return true;
  }
  return false;
}

function validateLocationInput(loc: unknown): void {
  if (loc === undefined) return;
  if (typeof loc === 'string') {
    if (hasControlChar(loc) || !loc.trim()) {
      throw new RangeError('Invalid location string');
    }
    return;
  }
  if (!loc || typeof loc !== 'object' || Array.isArray(loc)) {
    throw new RangeError('Invalid location input');
  }
  const obj = loc as Record<string, unknown>;
  if ('lat' in obj || 'lon' in obj) {
    const { lat, lon } = obj;
    if (
      typeof lat !== 'number' ||
      !Number.isFinite(lat) ||
      lat < -90 ||
      lat > 90 ||
      typeof lon !== 'number' ||
      !Number.isFinite(lon) ||
      lon < -180 ||
      lon > 180
    ) {
      throw new RangeError(
        'Location coordinates must be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])',
      );
    }
  }
  if ('name' in obj && (typeof obj.name !== 'string' || hasControlChar(obj.name))) {
    throw new RangeError('Invalid location name');
  }
  if ('code' in obj && (typeof obj.code !== 'string' || hasControlChar(obj.code))) {
    throw new RangeError('Invalid location code');
  }
}

function validateDateString(dateStr: unknown, field: string): void {
  if (typeof dateStr !== 'string' || !ISO_DATE_RE.test(dateStr)) {
    throw new RangeError(`Field '${field}' must match YYYY-MM-DD, got '${String(dateStr)}'`);
  }
}

function validatePersonalInput(personal: unknown): void {
  if (personal === undefined) return;
  if (!personal || typeof personal !== 'object' || Array.isArray(personal)) {
    throw new RangeError('Field personal must be a plain object');
  }
  const p = personal as Record<string, unknown>;
  for (const key of [
    'natalYearStemIndex',
    'natalYearBranchIndex',
    'natalDayStemIndex',
    'natalDayBranchIndex',
    'menhBranchIndex',
  ]) {
    if (p[key] !== undefined && (typeof p[key] !== 'number' || !Number.isSafeInteger(p[key]))) {
      throw new RangeError(`Field '${key}' must be an integer`);
    }
  }
  for (const key of ['dungThanElementVi', 'hyThanElementVi']) {
    if (p[key] !== undefined && (typeof p[key] !== 'string' || hasControlChar(p[key]))) {
      throw new RangeError(`Field '${key}' must be a clean string`);
    }
  }
  if (p.kyThanElementsVi !== undefined) {
    if (
      !Array.isArray(p.kyThanElementsVi) ||
      p.kyThanElementsVi.some((e) => typeof e !== 'string' || hasControlChar(e))
    ) {
      throw new RangeError('Field kyThanElementsVi must be an array of clean strings');
    }
  }
}

export function normalizeElectionalActivity(
  raw: string | undefined,
  spec: ElectionalAxiomSpec = loadElectionalAxiom(),
): ElectionalActivity {
  if (raw === undefined) return 'tong-quat';
  if (typeof raw !== 'string') {
    throw new Error('Electional activity must be a string');
  }
  if (hasControlChar(raw)) {
    throw new Error('Electional activity contains forbidden control characters');
  }
  const key = raw.trim().toLowerCase();
  if (!key) {
    throw new Error('Electional activity cannot be empty');
  }
  if (Object.prototype.hasOwnProperty.call(spec.activities, key)) {
    return key as ElectionalActivity;
  }
  if (Object.prototype.hasOwnProperty.call(spec.activityAliases, key)) {
    const aliased = spec.activityAliases[key];
    if (aliased && Object.prototype.hasOwnProperty.call(spec.activities, aliased)) {
      return aliased;
    }
  }
  throw new Error(`Unknown electional activity: '${raw}'`);
}

export function evaluateElectionalDay(input: EvaluateElectionalDayInput): ElectionalDayResult {
  validateDateString(input.date, 'date');
  validateLocationInput(input.location);
  validatePersonalInput(input.personal);
  return JSON.parse(
    getSovanaWasmEngine().evaluateElectionalDay(JSON.stringify(input)),
  ) as ElectionalDayResult;
}

export function findAuspiciousDates(input: FindAuspiciousDatesInput): FindAuspiciousDatesResult {
  validateDateString(input.startDate, 'startDate');
  if (input.endDate !== undefined) {
    validateDateString(input.endDate, 'endDate');
  }
  validateLocationInput(input.location);
  validatePersonalInput(input.personal);
  return JSON.parse(
    getSovanaWasmEngine().findAuspiciousDates(JSON.stringify(input)),
  ) as FindAuspiciousDatesResult;
}
