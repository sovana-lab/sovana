// SPDX-License-Identifier: AGPL-3.0-only
// Thin Node 22 WASM backend selector for packages/mcp.

import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { getSovanaWasmEngine, resetNodeSovanaWasmCache } from 'sovana-geo-time';

export type SovanaBackendMode = 'auto' | 'wasm' | 'ts';
export type ActiveBackend = 'wasm' | 'ts';

const __bridgeDir = path.dirname(fileURLToPath(import.meta.url));
function ensureBundledSvneph02Env(): void {
  if (process.env.SOVANA_SVNEPH02_PATH) return;
  const candidates = [
    path.resolve(__bridgeDir, 'runtime/specs/ephemeris/svneph02_1900_2100.bin'),
    path.resolve(__bridgeDir, '../dist/runtime/specs/ephemeris/svneph02_1900_2100.bin'),
  ];
  const found = candidates.find((p) => fs.existsSync(p));
  if (found) {
    process.env.SOVANA_SVNEPH02_PATH = found;
  }
}
ensureBundledSvneph02Env();

function requestedMode(): SovanaBackendMode {
  const raw = (process.env.SOVANA_BACKEND ?? 'auto').trim().toLowerCase();
  return raw === 'ts' || raw === 'wasm' ? raw : 'auto';
}

export function resetBackendCache(): void {
  resetNodeSovanaWasmCache();
}

export function getActiveBackend(): ActiveBackend {
  const mode = requestedMode();
  if (mode === 'ts') return 'ts';
  try {
    ensureBundledSvneph02Env();
    getSovanaWasmEngine();
    return 'wasm';
  } catch (err) {
    if (mode === 'wasm') throw err;
    return 'ts';
  }
}
