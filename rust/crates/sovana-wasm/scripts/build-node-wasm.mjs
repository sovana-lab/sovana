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

function resolveCargoToolchainArgs() {
  const explicit = process.env.SOVANA_CARGO_TOOLCHAIN?.trim();
  if (explicit) {
    return [explicit.startsWith('+') ? explicit : `+${explicit}`];
  }
  if (process.platform === 'win32') {
    let hasMsvcLink = false;
    try {
      execFileSync('where', ['link.exe'], { stdio: 'ignore' });
      hasMsvcLink = true;
    } catch {
      hasMsvcLink = false;
    }
    if (!hasMsvcLink) {
      try {
        const list = execFileSync('rustup', ['toolchain', 'list'], { encoding: 'utf-8' });
        if (list.includes('stable-x86_64-pc-windows-gnullvm')) {
          return ['+stable-x86_64-pc-windows-gnullvm'];
        }
      } catch {
        // Fall back to default cargo if rustup is unavailable
      }
    }
  }
  return [];
}

const toolchainArgs = resolveCargoToolchainArgs();

execFileSync(
  'cargo',
  [
    ...toolchainArgs,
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
