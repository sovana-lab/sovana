// SPDX-License-Identifier: AGPL-3.0-only
// Shared Node 22 lazy WASM runtime singleton for sovana-geo-time, sovana-kernel, sovana-solver, and sovana-mcp.

import * as fs from 'node:fs';
import { createRequire } from 'node:module';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { SovanaWasmEngineBindings } from './store.js';

interface WasmModuleExports {
  SovanaWasmEngine: new (...buffers: Uint8Array[]) => SovanaWasmEngineBindings;
  canonicalJson(inputJson: string): string;
  sha256Canonical(inputJson: string): string;
}

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkgRoot = path.resolve(__dirname, '..');

const REQUIRED_SPECS = [
  'ephemeris/ephemeris_1900_2100.bin',
  'geo/vn_bi_temporal_geo.json',
  'geo/vn_tz_regimes.json',
  'axioms/electional.json',
  'axioms/nam-phai.json',
  'axioms/toan-thu.json',
  'axioms/bac-phai-phi-tinh.json',
  'axioms/bazi.json',
  'axioms/liuyao.json',
  'axioms/ziwei-patterns.json',
  'sample_rules/public_rules_50.json',
  'sample_rules/terminology_vi.json',
  'sample_rules/rectification_questions.json',
] as const;

let cachedKey: string | null = null;
let cachedEngine: SovanaWasmEngineBindings | null = null;

function resolveWasmEntry(): string | null {
  const envWasmDir = process.env.SOVANA_WASM_DIR?.trim();
  if (envWasmDir) {
    const p = path.join(envWasmDir, 'sovana_wasm.js');
    return fs.existsSync(p) ? p : null;
  }

  const candidates = [
    path.resolve(pkgRoot, '../../rust/crates/sovana-wasm/dist/sovana_wasm.js'),
    path.resolve(pkgRoot, '../../../rust/crates/sovana-wasm/dist/sovana_wasm.js'),
    path.resolve(process.cwd(), 'rust/crates/sovana-wasm/dist/sovana_wasm.js'),
    path.join(pkgRoot, 'data/wasm/sovana_wasm.js'),
    path.resolve(pkgRoot, '../sovana-mcp/dist/runtime/wasm/sovana_wasm.js'),
    path.resolve(pkgRoot, '../mcp/dist/runtime/wasm/sovana_wasm.js'),
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  return null;
}

function hasAllRequiredSpecs(dir: string): boolean {
  return REQUIRED_SPECS.every((rel) => fs.existsSync(path.join(dir, rel)));
}

function resolveSpecDir(): string | null {
  const envSpecDir = process.env.SOVANA_SPEC_DIR?.trim();
  if (envSpecDir) {
    return hasAllRequiredSpecs(envSpecDir) ? envSpecDir : null;
  }

  const candidates = [
    path.resolve(pkgRoot, '../../specs'),
    path.resolve(pkgRoot, '../../../specs'),
    path.resolve(process.cwd(), 'specs'),
    path.join(pkgRoot, 'data/specs'),
    path.resolve(pkgRoot, '../sovana-mcp/dist/runtime/specs'),
    path.resolve(pkgRoot, '../mcp/dist/runtime/specs'),
  ];
  for (const dir of candidates) {
    if (hasAllRequiredSpecs(dir)) {
      return dir;
    }
  }
  return null;
}

export function resetNodeSovanaWasmCache(): void {
  cachedKey = null;
  cachedEngine = null;
}

export function getNodeSovanaWasmEngine(): SovanaWasmEngineBindings {
  const wasmEntry = resolveWasmEntry();
  const specDir = resolveSpecDir();
  const key = `${wasmEntry ?? ''}|${specDir ?? ''}`;
  if (cachedEngine && cachedKey === key) {
    return cachedEngine;
  }

  if (!wasmEntry || !specDir) {
    throw new Error(
      `SOVANA WASM runtime unavailable: missing artifact (${wasmEntry ?? 'sovana_wasm.js'}) or specs (${specDir ?? 'specs'}). Run 'node rust/crates/sovana-wasm/scripts/build-node-wasm.mjs' or set SOVANA_WASM_DIR / SOVANA_SPEC_DIR.`,
    );
  }

  const mod = require(wasmEntry) as WasmModuleExports;
  const buffers = REQUIRED_SPECS.map(
    (rel) => new Uint8Array(fs.readFileSync(path.join(specDir, rel))),
  );
  const engine = new mod.SovanaWasmEngine(...buffers);
  const svnephCandidates = [
    ...(process.env.SOVANA_SVNEPH02_PATH ? [process.env.SOVANA_SVNEPH02_PATH] : []),
    path.join(specDir, 'ephemeris/svneph02_1900_2100.bin'),
    path.resolve(pkgRoot, '../sovana-mcp/dist/runtime/specs/ephemeris/svneph02_1900_2100.bin'),
    path.resolve(pkgRoot, '../mcp/dist/runtime/specs/ephemeris/svneph02_1900_2100.bin'),
  ];
  const svneph02Path = svnephCandidates.find((p) => fs.existsSync(p));
  if (svneph02Path) {
    engine.loadWesternEphemeris(new Uint8Array(fs.readFileSync(svneph02Path)));
  }

  cachedKey = key;
  cachedEngine = engine;
  return engine;
}
