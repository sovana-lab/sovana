import { sha256Hex } from './sha256.js';
import { getSovanaWasmEngine } from './store.js';
import type { NormalizeBirthInput, NormalizedBirthTemporal } from './types.js';

function serializeCanonical(value: unknown): string {
  if (value === null) return 'null';
  const t = typeof value;
  if (t === 'boolean') return value ? 'true' : 'false';
  if (t === 'number') {
    const n = value as number;
    if (!Number.isFinite(n)) {
      throw new Error(`Non-finite number not allowed in canonical JSON: ${n}`);
    }
    return n === 0 ? '0' : String(n);
  }
  if (t === 'string') return JSON.stringify(value);
  if (Array.isArray(value)) {
    const len = value.length;
    if (len === 0) return '[]';
    let out = '[' + serializeCanonical(value[0]);
    for (let i = 1; i < len; i++) {
      out += ',' + serializeCanonical(value[i]);
    }
    return out + ']';
  }
  if (t === 'object') {
    const obj = value as Record<string, unknown>;
    const keys = Object.keys(obj);
    keys.sort();
    let out = '{';
    let first = true;
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i]!;
      const v = obj[k];
      if (v === undefined) continue;
      if (!first) out += ',';
      first = false;
      out += JSON.stringify(k) + ':' + serializeCanonical(v);
    }
    return out + '}';
  }
  throw new Error(`Unsupported canonical JSON value type: ${t}`);
}

export function canonicalJson(value: unknown): string {
  return serializeCanonical(value);
}

export function sha256Canonical(value: unknown): string {
  return sha256Hex(canonicalJson(value));
}

export function normalizeBirthTemporal(input: NormalizeBirthInput): NormalizedBirthTemporal {
  return JSON.parse(
    getSovanaWasmEngine().normalizeBirthTemporal(JSON.stringify(input)),
  ) as NormalizedBirthTemporal;
}
