import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as zlib from 'node:zlib';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const crateDir = path.resolve(__dirname, '..');
const repoRoot = path.resolve(crateDir, '../../..');
const manifestPath = path.join(repoRoot, 'rust', 'Cargo.toml');
const wasmTargetPath = path.join(
  repoRoot,
  'rust',
  'target',
  'wasm32-unknown-unknown',
  'release',
  'sovana_wasm.wasm',
);
const distDir = path.join(crateDir, 'dist');

execFileSync(
  'cargo',
  [
    'build',
    '--manifest-path',
    manifestPath,
    '--target',
    'wasm32-unknown-unknown',
    '--release',
    '-p',
    'sovana-wasm',
  ],
  { cwd: repoRoot, stdio: 'inherit' },
);

fs.mkdirSync(distDir, { recursive: true });

execFileSync(
  'wasm-bindgen',
  ['--target', 'nodejs', '--out-dir', distDir, wasmTargetPath],
  { cwd: repoRoot, stdio: 'inherit' },
);

fs.writeFileSync(
  path.join(distDir, 'package.json'),
  JSON.stringify(
    {
      name: 'sovana-wasm-node',
      private: true,
      type: 'commonjs',
      main: 'sovana_wasm.js',
      types: 'sovana_wasm.d.ts',
    },
    null,
    2,
  ) + '\n',
  'utf-8',
);

const bgWasmPath = path.join(distDir, 'sovana_wasm_bg.wasm');
const wasmBuf = fs.readFileSync(bgWasmPath);
const gzipBuf = zlib.gzipSync(wasmBuf, { level: 9 });

console.log(
  JSON.stringify(
    {
      target: 'nodejs',
      distDir,
      wasmRawBytes: wasmBuf.byteLength,
      wasmGzipBytes: gzipBuf.byteLength,
    },
    null,
    2,
  ),
);
