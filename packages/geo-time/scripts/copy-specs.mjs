import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkgRoot = path.resolve(__dirname, '..');
const repoRoot = path.resolve(pkgRoot, '../..');
const dataDir = path.join(pkgRoot, 'data');

fs.mkdirSync(dataDir, { recursive: true });

const filesToCopy = [
  ['specs/ephemeris/ephemeris_1900_2100.bin', 'ephemeris_1900_2100.bin'],
  ['specs/geo/vn_bi_temporal_geo.json', 'vn_bi_temporal_geo.json'],
  ['specs/geo/vn_tz_regimes.json', 'vn_tz_regimes.json'],
  ['specs/axioms/electional.json', 'electional.json'],
];

for (const [srcRel, dstName] of filesToCopy) {
  const src = path.join(repoRoot, srcRel);
  const dst = path.join(dataDir, dstName);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, dst);
  }
}

// Copy compiled Node WASM bundle + full runtime specs for offline packed tarball execution
const wasmSrcDir = path.join(repoRoot, 'rust', 'crates', 'sovana-wasm', 'dist');
const wasmFiles = ['package.json', 'sovana_wasm.js', 'sovana_wasm_bg.wasm'];
if (wasmFiles.every((f) => fs.existsSync(path.join(wasmSrcDir, f)))) {
  const wasmDstDir = path.join(dataDir, 'wasm');
  fs.mkdirSync(wasmDstDir, { recursive: true });
  for (const f of wasmFiles) {
    fs.copyFileSync(path.join(wasmSrcDir, f), path.join(wasmDstDir, f));
  }
}

const runtimeSpecs = [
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
];
const specsDstDir = path.join(dataDir, 'specs');
for (const rel of runtimeSpecs) {
  const src = path.join(repoRoot, 'specs', rel);
  if (fs.existsSync(src)) {
    const dst = path.join(specsDstDir, rel);
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    fs.copyFileSync(src, dst);
  }
}
