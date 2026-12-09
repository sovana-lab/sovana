import { getSovanaWasmEngine } from './store.js';
import type {
  LocationQuery,
  ProvinceLegacy63,
  ProvincePost2025,
  ResolvedLocation,
} from './types.js';

export function stripAccents(text: string): string {
  return text
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .normalize('NFC');
}

export function normalizeSearchKey(text: string, stripAdminPrefix = true): string {
  let s = stripAccents(text).toLowerCase().trim();
  s = s.replace(/[-_/,.()]+/g, ' ').replace(/\s+/g, ' ').trim();
  if (stripAdminPrefix) {
    for (const pfx of ['thanh pho ', 'thi xa ', 'tinh ', 'quan ', 'huyen ', 'tp ', 'tx ']) {
      if (s.startsWith(pfx)) {
        s = s.slice(pfx.length).trim();
        break;
      }
    }
  }
  s = s.replace(/\bqui\b/g, 'quy').replace(/\s+/g, ' ').trim();
  return s;
}

export function listProvinces34(): ProvincePost2025[] {
  return JSON.parse(getSovanaWasmEngine().listProvinces34()) as ProvincePost2025[];
}

export function listProvinces63(): ProvinceLegacy63[] {
  return JSON.parse(getSovanaWasmEngine().listProvinces63()) as ProvinceLegacy63[];
}

export function map63To34(codeOrName: string): ProvincePost2025 {
  return JSON.parse(getSovanaWasmEngine().map63To34(codeOrName)) as ProvincePost2025;
}

export function map34To63(idOrName: string): ProvinceLegacy63[] {
  return JSON.parse(getSovanaWasmEngine().map34To63(idOrName)) as ProvinceLegacy63[];
}

export function resolveLocation(query: LocationQuery): ResolvedLocation {
  return JSON.parse(
    getSovanaWasmEngine().resolveLocation(JSON.stringify(query)),
  ) as ResolvedLocation;
}
