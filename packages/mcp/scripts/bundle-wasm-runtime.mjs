// SPDX-License-Identifier: AGPL-3.0-only
// Copies compiled Node WASM bindings and compact runtime specs into packages/mcp/dist/runtime
// so standalone `npx -y sovana-mcp` works offline across all 14 East + Western JPL DE440s tools.

import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkgDir = path.resolve(__dirname, '..');
const repoRoot = path.resolve(pkgDir, '../..');
const wasmSrcDir = path.join(repoRoot, 'rust', 'crates', 'sovana-wasm', 'dist');
const specSrcDir = path.join(repoRoot, 'specs');
const runtimeDir = path.join(pkgDir, 'dist', 'runtime');

const WASM_FILES = ['package.json', 'sovana_wasm.js', 'sovana_wasm_bg.wasm'];
const SPEC_FILES = [
  'ephemeris/ephemeris_1900_2100.bin',
  'ephemeris/svneph02_1900_2100.bin',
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
];

const mcpToolsSrc = path.join(repoRoot, 'rust', 'crates', 'sovana-wasm', 'src', 'mcp_tools.json');
fs.mkdirSync(runtimeDir, { recursive: true });
if (fs.existsSync(mcpToolsSrc)) {
  fs.copyFileSync(mcpToolsSrc, path.join(runtimeDir, 'mcp_tools.json'));
}

const hasWasm = WASM_FILES.every((f) => fs.existsSync(path.join(wasmSrcDir, f)));
if (!hasWasm) {
  console.warn(
    `[sovana-mcp] Warning: ${wasmSrcDir} missing compiled WASM artifacts; skipping runtime bundle (static tools catalog copied).`,
  );
  process.exit(0);
}

const wasmDestDir = path.join(runtimeDir, 'wasm');
fs.mkdirSync(wasmDestDir, { recursive: true });
for (const file of WASM_FILES) {
  fs.copyFileSync(path.join(wasmSrcDir, file), path.join(wasmDestDir, file));
}

const specDestDir = path.join(runtimeDir, 'specs');
for (const rel of SPEC_FILES) {
  const src = path.join(specSrcDir, rel);
  if (!fs.existsSync(src)) {
    throw new Error(`[sovana-mcp] Missing required runtime spec file: ${src}`);
  }
  const dest = path.join(specDestDir, rel);
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.copyFileSync(src, dest);
}

console.log(
  `[sovana-mcp] Bundled standalone WASM + ${SPEC_FILES.length} runtime specs into ${path.relative(repoRoot, runtimeDir)}`,
);
