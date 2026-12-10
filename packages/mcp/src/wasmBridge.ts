// SPDX-License-Identifier: AGPL-3.0-only
// Thin Node 22 WASM backend selector for packages/mcp.

import { getSovanaWasmEngine, resetNodeSovanaWasmCache } from 'sovana-geo-time';

export type SovanaBackendMode = 'auto' | 'wasm' | 'ts';
export type ActiveBackend = 'wasm' | 'ts';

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
    getSovanaWasmEngine();
    return 'wasm';
  } catch (err) {
    if (mode === 'wasm') throw err;
    return 'ts';
  }
}
