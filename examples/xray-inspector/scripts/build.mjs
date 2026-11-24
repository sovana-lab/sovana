import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkgRoot = path.resolve(__dirname, '..');
const repoRoot = path.resolve(pkgRoot, '../..');

function findModulePath(modName) {
  // Strictly resolve ONLY inside sovana/node_modules (never walk up to parent e:\tuvi-master\node_modules!)
  const localChecks = [
    path.join(pkgRoot, 'node_modules', modName, 'package.json'),
    path.join(repoRoot, 'node_modules', modName, 'package.json'),
  ];
  for (const pj of localChecks) {
    if (fs.existsSync(pj)) {
      const req = createRequire(pj);
      return req.resolve(modName);
    }
  }
  const pnpmDir = path.join(repoRoot, 'node_modules/.pnpm');
  if (fs.existsSync(pnpmDir)) {
    const entries = fs.readdirSync(pnpmDir);
    const match = entries.find((e) => e.startsWith(`${modName}@`));
    if (match) {
      const targetDir = path.join(pnpmDir, match, 'node_modules', modName);
      const req = createRequire(path.join(targetDir, 'package.json'));
      return req.resolve(targetDir);
    }
  }
  throw new Error(`Cannot resolve build dependency '${modName}' inside ${repoRoot}`);
}

// 1. Run strict TypeScript typecheck first
const tscPath = (() => {
  const tsMain = findModulePath('typescript');
  return path.join(path.dirname(tsMain), 'tsc.js');
})();

execFileSync(process.execPath, [tscPath, '-p', path.join(pkgRoot, 'tsconfig.json'), '--noEmit'], {
  cwd: pkgRoot,
  stdio: 'inherit',
});

// 2. Collect embedded specs for browser VFS
const specsRoot = path.join(repoRoot, 'specs');
const vfsTextFiles = {};
const vfsBinaryBase64 = {};

function ingestDir(dirPath) {
  if (!fs.existsSync(dirPath)) return;
  for (const entry of fs.readdirSync(dirPath, { withFileTypes: true })) {
    const full = path.join(dirPath, entry.name);
    if (entry.isDirectory()) {
      ingestDir(full);
    } else if (entry.name.endsWith('.json')) {
      vfsTextFiles[entry.name] = fs.readFileSync(full, 'utf8');
    } else if (entry.name.endsWith('.bin')) {
      vfsBinaryBase64[entry.name] = fs.readFileSync(full).toString('base64');
    }
  }
}
ingestDir(specsRoot);

const logoSvgPath = path.join(repoRoot, 'brand/sovana-logo.svg');
const markSvgPath = path.join(repoRoot, 'brand/sovana-mark.svg');
const logoSvg = fs.existsSync(logoSvgPath) ? fs.readFileSync(logoSvgPath, 'utf8') : '';
const markSvg = fs.existsSync(markSvgPath) ? fs.readFileSync(markSvgPath, 'utf8') : '';
const rawSampleRules = vfsTextFiles['public_rules_50.json'] ? JSON.parse(vfsTextFiles['public_rules_50.json']) : [];
const sampleRulesArr = Array.isArray(rawSampleRules) ? rawSampleRules : (rawSampleRules.rules ?? []);

// 3. Bundle with esbuild + zero-dep browser shims for node:fs, node:path, node:url, node:crypto
const esbuild = await import(
  path.toNamespacedPath ? `file:///${findModulePath('esbuild').replace(/\\/g, '/')}` : findModulePath('esbuild')
);

const virtualShims = {
  'virtual:node-url': `
    export function fileURLToPath(u) {
      if (typeof u === 'string') return u.replace(/^file:\\/\\/\\/?/, '/');
      return '/virtual/sovana/src/data.js';
    }
    export default { fileURLToPath };
  `,
  'virtual:node-path': `
    function norm(p) {
      const parts = String(p).replace(/\\\\/g, '/').split('/');
      const out = [];
      for (const seg of parts) {
        if (!seg || seg === '.') continue;
        if (seg === '..') out.pop();
        else out.push(seg);
      }
      return '/' + out.join('/');
    }
    export function dirname(p) {
      const n = norm(p);
      const idx = n.lastIndexOf('/');
      return idx <= 0 ? '/' : n.slice(0, idx);
    }
    export function basename(p) {
      const n = String(p).replace(/\\\\/g, '/');
      const idx = n.lastIndexOf('/');
      return idx === -1 ? n : n.slice(idx + 1);
    }
    export function join(...segs) {
      return norm(segs.join('/'));
    }
    export function resolve(...segs) {
      return norm(segs.join('/'));
    }
    export default { dirname, basename, join, resolve };
  `,
  'virtual:node-fs': `
    const TEXT_FILES = ${JSON.stringify(vfsTextFiles)};
    const BIN_B64 = ${JSON.stringify(vfsBinaryBase64)};
    const BIN_CACHE = {};
    function base(p) {
      const s = String(p).replace(/\\\\/g, '/');
      const i = s.lastIndexOf('/');
      return i === -1 ? s : s.slice(i + 1);
    }
    function decodeB64(b64) {
      const binStr = atob(b64);
      const out = new Uint8Array(binStr.length);
      for (let i = 0; i < binStr.length; i++) out[i] = binStr.charCodeAt(i);
      return out;
    }
    export function existsSync(p) {
      const b = base(p);
      return Object.prototype.hasOwnProperty.call(TEXT_FILES, b) || Object.prototype.hasOwnProperty.call(BIN_B64, b);
    }
    export function readFileSync(p, encoding) {
      const b = base(p);
      if (encoding) {
        if (Object.prototype.hasOwnProperty.call(TEXT_FILES, b)) return TEXT_FILES[b];
        throw new Error('Virtual FS text file not found: ' + b);
      }
      if (Object.prototype.hasOwnProperty.call(BIN_B64, b)) {
        if (!BIN_CACHE[b]) BIN_CACHE[b] = decodeB64(BIN_B64[b]);
        return BIN_CACHE[b];
      }
      if (Object.prototype.hasOwnProperty.call(TEXT_FILES, b)) {
        return new TextEncoder().encode(TEXT_FILES[b]);
      }
      throw new Error('Virtual FS binary file not found: ' + b);
    }
    export default { existsSync, readFileSync };
  `,
  'virtual:node-crypto': `
    // Pure FIPS 180-4 SHA-256 synchronous implementation for browser parity with node:crypto
    const K = new Uint32Array([
      0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
      0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
      0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
      0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
      0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
      0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
      0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
      0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
    ]);
    function rotr(x, n) { return (x >>> n) | (x << (32 - n)); }
    function sha256Hex(bytes) {
      let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
      let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
      const bitLenHi = Math.floor((bytes.length * 8) / 4294967296);
      const bitLenLo = (bytes.length * 8) >>> 0;
      const padLen = ((bytes.length + 9 + 63) & ~63);
      const buf = new Uint8Array(padLen);
      buf.set(bytes);
      buf[bytes.length] = 0x80;
      const dv = new DataView(buf.buffer);
      dv.setUint32(padLen - 8, bitLenHi, false);
      dv.setUint32(padLen - 4, bitLenLo, false);
      const w = new Uint32Array(64);
      for (let off = 0; off < padLen; off += 64) {
        for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + i * 4, false);
        for (let i = 16; i < 64; i++) {
          const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
          const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
          w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
        }
        let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
        for (let i = 0; i < 64; i++) {
          const S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
          const ch = (e & f) ^ (~e & g);
          const temp1 = (h + S1 + ch + K[i] + w[i]) >>> 0;
          const S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
          const maj = (a & b) ^ (a & c) ^ (b & c);
          const temp2 = (S0 + maj) >>> 0;
          h = g; g = f; f = e; e = (d + temp1) >>> 0;
          d = c; c = b; b = a; a = (temp1 + temp2) >>> 0;
        }
        h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
        h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
      }
      return [h0, h1, h2, h3, h4, h5, h6, h7].map((v) => v.toString(16).padStart(8, '0')).join('');
    }
    export function createHash(alg) {
      if (alg !== 'sha256') throw new Error('Unsupported hash algorithm: ' + alg);
      const chunks = [];
      return {
        update(data) {
          chunks.push(typeof data === 'string' ? new TextEncoder().encode(data) : new Uint8Array(data));
          return this;
        },
        digest() {
          const total = chunks.reduce((acc, c) => acc + c.length, 0);
          const merged = new Uint8Array(total);
          let pos = 0;
          for (const c of chunks) { merged.set(c, pos); pos += c.length; }
          return sha256Hex(merged);
        }
      };
    }
    export default { createHash };
  `,
  'virtual:sovana-brand': `
    export const SOVANA_LOGO_SVG = ${JSON.stringify(logoSvg)};
    export const SOVANA_MARK_SVG = ${JSON.stringify(markSvg)};
    export const PUBLIC_RULES_50 = ${JSON.stringify(sampleRulesArr)};
  `,
};

const sovanaBrowserPlugin = {
  name: 'sovana-browser-vfs',
  setup(build) {
    const aliasMap = {
      'node:fs': 'virtual:node-fs',
      fs: 'virtual:node-fs',
      'node:path': 'virtual:node-path',
      path: 'virtual:node-path',
      'node:url': 'virtual:node-url',
      url: 'virtual:node-url',
      'node:crypto': 'virtual:node-crypto',
      crypto: 'virtual:node-crypto',
      'virtual:sovana-brand': 'virtual:sovana-brand',
    };

    build.onResolve({ filter: /^(node:|fs$|path$|url$|crypto$|virtual:sovana-brand$)/ }, (args) => {
      const target = aliasMap[args.path];
      if (target) return { path: target, namespace: 'sovana-virtual' };
      return null;
    });

    build.onResolve({ filter: /^@sovana\/(geo-time|kernel|solver)$/ }, (args) => {
      const sub = args.path.split('/')[1];
      return { path: path.join(repoRoot, 'packages', sub, 'src', 'index.ts') };
    });

    build.onLoad({ filter: /.*/, namespace: 'sovana-virtual' }, (args) => ({
      contents: virtualShims[args.path],
      loader: 'js',
    }));
  },
};

const bundleResult = await esbuild.build({
  entryPoints: [path.join(pkgRoot, 'src/main.ts')],
  bundle: true,
  format: 'esm',
  target: ['es2022'],
  minify: true,
  write: false,
  plugins: [sovanaBrowserPlugin],
});

const jsCode = bundleResult.outputFiles[0].text;
const cssCode = fs.readFileSync(path.join(pkgRoot, 'src/styles.css'), 'utf8');
const htmlTemplate = fs.readFileSync(path.join(pkgRoot, 'index.html'), 'utf8');

const distDir = path.join(pkgRoot, 'dist');
const assetsDir = path.join(distDir, 'assets');
fs.mkdirSync(assetsDir, { recursive: true });

fs.writeFileSync(path.join(assetsDir, 'app.js'), jsCode, 'utf8');
fs.writeFileSync(path.join(assetsDir, 'styles.css'), cssCode, 'utf8');

const safeInlineJs = jsCode.replace(/<\/script/gi, '<\\/script');
const faviconB64 = Buffer.from(markSvg || logoSvg, 'utf8').toString('base64');

const finalHtml = htmlTemplate
  .replace('<!-- __SOVANA_FAVICON__ -->', faviconB64 ? `<link rel="icon" type="image/svg+xml" href="data:image/svg+xml;base64,${faviconB64}" />` : '')
  .replace('/* __SOVANA_INLINE_CSS__ */', () => cssCode)
  .replace('// __SOVANA_INLINE_JS__', () => safeInlineJs);

fs.writeFileSync(path.join(distDir, 'index.html'), finalHtml, 'utf8');
console.log(
  `[xray-inspector] Built dist/index.html (${(Buffer.byteLength(finalHtml, 'utf8') / 1024).toFixed(1)} KB self-contained, JS ${(Buffer.byteLength(jsCode, 'utf8') / 1024).toFixed(1)} KB)`,
);
