import * as fs from 'node:fs';
import { createRequire } from 'node:module';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

if (typeof process === 'undefined' || !process.versions?.node) {
  throw new Error(
    'sovana-wasm/loader.mjs is strictly server-only (Node 22 / Vercel serverless) and must never be bundled for client browsers.',
  );
}

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const defaultSpecRoot = path.resolve(__dirname, '../../../specs');

function loadWasmBindings() {
  const entry = path.join(__dirname, 'dist', 'sovana_wasm.js');
  if (!fs.existsSync(entry)) {
    throw new Error(
      `Compiled WASM artifact not found at '${entry}'. Run 'node rust/crates/sovana-wasm/scripts/build-node-wasm.mjs' first.`,
    );
  }
  return require(entry);
}

export function loadDefaultEastBuffers(specRoot = defaultSpecRoot) {
  const read = (relPath) => new Uint8Array(fs.readFileSync(path.join(specRoot, relPath)));
  const svneph02Path = path.join(specRoot, 'ephemeris/svneph02_1900_2100.bin');
  return {
    ephemerisBin: read('ephemeris/ephemeris_1900_2100.bin'),
    svneph02Bin: fs.existsSync(svneph02Path)
      ? new Uint8Array(fs.readFileSync(svneph02Path))
      : undefined,
    geoJson: read('geo/vn_bi_temporal_geo.json'),
    tzRegimesJson: read('geo/vn_tz_regimes.json'),
    electionalJson: read('axioms/electional.json'),
    namPhaiJson: read('axioms/nam-phai.json'),
    toanThuJson: read('axioms/toan-thu.json'),
    bacPhaiJson: read('axioms/bac-phai-phi-tinh.json'),
    baziJson: read('axioms/bazi.json'),
    liuyaoJson: read('axioms/liuyao.json'),
    patternsJson: read('axioms/ziwei-patterns.json'),
    sampleRulesJson: read('sample_rules/public_rules_50.json'),
    terminologyJson: read('sample_rules/terminology_vi.json'),
    rectificationQuestionsJson: read('sample_rules/rectification_questions.json'),
  };
}

export function createSovanaWasmEngine(specRootOrBuffers) {
  const wasm = loadWasmBindings();
  const bufs =
    typeof specRootOrBuffers === 'string' || specRootOrBuffers === undefined
      ? loadDefaultEastBuffers(specRootOrBuffers)
      : specRootOrBuffers;

  const engine = new wasm.SovanaWasmEngine(
    bufs.ephemerisBin,
    bufs.geoJson,
    bufs.tzRegimesJson,
    bufs.electionalJson,
    bufs.namPhaiJson,
    bufs.toanThuJson,
    bufs.bacPhaiJson,
    bufs.baziJson,
    bufs.liuyaoJson,
    bufs.patternsJson,
    bufs.sampleRulesJson,
    bufs.terminologyJson,
    bufs.rectificationQuestionsJson,
  );
  if (bufs.svneph02Bin) {
    engine.loadWesternEphemeris(bufs.svneph02Bin);
  }
  return engine;
}

export function canonicalJson(inputJson) {
  return loadWasmBindings().canonicalJson(
    typeof inputJson === 'string' ? inputJson : JSON.stringify(inputJson),
  );
}

export function sha256Canonical(inputJson) {
  return loadWasmBindings().sha256Canonical(
    typeof inputJson === 'string' ? inputJson : JSON.stringify(inputJson),
  );
}
