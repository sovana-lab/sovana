#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-only
// Zero-dependency golden vector structural & RFC 8785 digest verification harness
// for SOVANA v0.8.0 suites:
//   - tests/golden/fengshui_golden_vectors.json         (SV-1 / #12)
//   - tests/golden/jyotish_golden_vectors.json          (SV-2 / #14)
//   - tests/golden/liuren_golden_vectors.json           (SV-3 / #15)
//   - tests/golden/qizheng_golden_vectors.json          (SV-4 / #13)
//   - tests/golden/rvn_drv_boundary_golden_vectors.json (SV-4 / #3 & #4)
//
// Gracefully skips any suite file not yet merged unless --strict / --require-all is passed.

import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_GOLDEN_DIR = path.resolve(__dirname, '..', 'tests', 'golden');

export const SHA256_HEX_REGEX = /^[0-9a-f]{64}$/;
export const SEMVER_REGEX = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;

export const V08_GOLDEN_SUITES = [
  {
    id: 'fengshui',
    issue: '#12',
    track: 'SV-1',
    filename: 'fengshui_golden_vectors.json',
    minVectors: 8,
    requireVectorDigest: true,
  },
  {
    id: 'jyotish',
    issue: '#14',
    track: 'SV-2',
    filename: 'jyotish_golden_vectors.json',
    minVectors: 8,
    requireVectorDigest: true,
  },
  {
    id: 'liuren',
    issue: '#15',
    track: 'SV-3',
    filename: 'liuren_golden_vectors.json',
    minVectors: 8,
    requireVectorDigest: true,
  },
  {
    id: 'qizheng',
    issue: '#13',
    track: 'SV-4',
    filename: 'qizheng_golden_vectors.json',
    minVectors: 8,
    requireVectorDigest: true,
  },
  {
    id: 'rvn_drv_boundary',
    issue: '#3/#4',
    track: 'SV-4',
    filename: 'rvn_drv_boundary_golden_vectors.json',
    alternateFilenames: ['rvn_drv_boundary_vectors.json'],
    minVectors: 6,
    requireVectorDigest: false,
  },
];

function isPlainObject(val) {
  return val !== null && typeof val === 'object' && !Array.isArray(val);
}

function extractDigestCandidates(vector) {
  const found = [];
  const expected = isPlainObject(vector.expected) ? vector.expected : null;
  if (expected && 'digest' in expected) {
    found.push({ loc: 'expected.digest', value: expected.digest });
  }
  if (expected && 'sha256' in expected) {
    found.push({ loc: 'expected.sha256', value: expected.sha256 });
  }
  if (expected && isPlainObject(expected.location) && 'sha256' in expected.location) {
    found.push({ loc: 'expected.location.sha256', value: expected.location.sha256 });
  }
  if ('digest' in vector) {
    found.push({ loc: 'digest', value: vector.digest });
  }
  if ('sha256' in vector) {
    found.push({ loc: 'sha256', value: vector.sha256 });
  }
  return found;
}

/**
 * Validate a single golden vector JSON file against SOVANA v0.8.0 lockstep standards.
 */
export function verifyGoldenSuiteFile(suite, goldenDir = DEFAULT_GOLDEN_DIR) {
  const candidates = [suite.filename, ...(suite.alternateFilenames ?? [])];
  const matchedFilename = candidates.find((name) => fs.existsSync(path.join(goldenDir, name)));
  const fullPath = path.join(goldenDir, matchedFilename ?? suite.filename);
  if (!matchedFilename) {
    return {
      id: suite.id,
      issue: suite.issue,
      track: suite.track,
      filename: suite.filename,
      status: 'skipped',
      vectorCount: 0,
      minVectors: suite.minVectors,
      digestsVerified: 0,
      errors: [],
    };
  }

  const errors = [];
  let doc;
  try {
    doc = JSON.parse(fs.readFileSync(fullPath, 'utf8'));
  } catch (err) {
    return {
      id: suite.id,
      issue: suite.issue,
      track: suite.track,
      filename: suite.filename,
      status: 'failed',
      vectorCount: 0,
      minVectors: suite.minVectors,
      digestsVerified: 0,
      errors: [`Invalid JSON: ${err instanceof Error ? err.message : String(err)}`],
    };
  }

  if (!isPlainObject(doc)) {
    errors.push('Top-level JSON value must be an object');
    return {
      id: suite.id,
      issue: suite.issue,
      track: suite.track,
      filename: suite.filename,
      status: 'failed',
      vectorCount: 0,
      minVectors: suite.minVectors,
      digestsVerified: 0,
      errors,
    };
  }

  if (typeof doc.schemaVersion !== 'string' || !SEMVER_REGEX.test(doc.schemaVersion)) {
    errors.push(`Missing or invalid top-level schemaVersion (expected semver, got ${String(doc.schemaVersion)})`);
  }

  if (doc.aggregateSha256 !== undefined) {
    if (typeof doc.aggregateSha256 !== 'string' || !SHA256_HEX_REGEX.test(doc.aggregateSha256)) {
      errors.push('Top-level aggregateSha256 must be 64 lowercase hex characters');
    }
  }

  const list = Array.isArray(doc.vectors)
    ? doc.vectors
    : suite.id === 'rvn_drv_boundary' && Array.isArray(doc.cases)
      ? doc.cases
      : null;

  if (!list) {
    errors.push('Missing top-level "vectors" array');
    return {
      id: suite.id,
      issue: suite.issue,
      track: suite.track,
      filename: suite.filename,
      status: 'failed',
      vectorCount: 0,
      minVectors: suite.minVectors,
      digestsVerified: 0,
      errors,
    };
  }

  if (list.length < suite.minVectors) {
    errors.push(`Expected at least ${suite.minVectors} golden vectors, found ${list.length}`);
  }

  const seenIds = new Set();
  let digestsVerified = 0;

  for (let i = 0; i < list.length; i++) {
    const vec = list[i];
    const tag = `vectors[${i}]`;
    if (!isPlainObject(vec)) {
      errors.push(`${tag} must be a JSON object`);
      continue;
    }

    if (typeof vec.id !== 'string' || vec.id.trim().length === 0) {
      errors.push(`${tag}.id must be a non-empty string`);
    } else if (seenIds.has(vec.id)) {
      errors.push(`${tag}.id duplicates '${vec.id}'`);
    } else {
      seenIds.add(vec.id);
    }

    const desc = vec.description ?? vec.label ?? vec.name;
    if (typeof desc !== 'string' || desc.trim().length < 4) {
      errors.push(`${tag} (${String(vec.id ?? i)}) must include a description (>= 4 chars)`);
    }

    if (!isPlainObject(vec.input) || Object.keys(vec.input).length === 0) {
      errors.push(`${tag} (${String(vec.id ?? i)}) must include a non-empty "input" object`);
    }

    if (!isPlainObject(vec.expected) || Object.keys(vec.expected).length === 0) {
      errors.push(`${tag} (${String(vec.id ?? i)}) must include a non-empty "expected" object`);
    }

    const digestCandidates = extractDigestCandidates(vec);
    if (suite.requireVectorDigest && digestCandidates.length === 0) {
      errors.push(
        `${tag} (${String(vec.id ?? i)}) missing required RFC 8785 SHA-256 digest (expected.digest or expected.sha256)`,
      );
    } else if (digestCandidates.length > 0) {
      let validValue = null;
      for (const cand of digestCandidates) {
        if (typeof cand.value !== 'string' || !SHA256_HEX_REGEX.test(cand.value)) {
          errors.push(
            `${tag} (${String(vec.id ?? i)}).${cand.loc} must be 64 lowercase hex characters, got '${String(cand.value).slice(0, 64)}'`,
          );
        } else if (validValue !== null && validValue !== cand.value) {
          errors.push(
            `${tag} (${String(vec.id ?? i)}) has conflicting digest values across ${cand.loc}`,
          );
        } else {
          validValue = cand.value;
        }
      }
      if (validValue !== null) {
        digestsVerified++;
      }
    }
  }

  return {
    id: suite.id,
    issue: suite.issue,
    track: suite.track,
    filename: suite.filename,
    status: errors.length === 0 ? 'passed' : 'failed',
    vectorCount: list.length,
    minVectors: suite.minVectors,
    digestsVerified,
    errors,
  };
}

/**
 * Scan and verify all 5 SOVANA v0.8.0 golden vector files.
 */
export function runV08GoldenVerification(options = {}) {
  const goldenDir = options.goldenDir ?? DEFAULT_GOLDEN_DIR;
  const strict = Boolean(options.strict);

  const suites = V08_GOLDEN_SUITES.map((suite) => verifyGoldenSuiteFile(suite, goldenDir));
  const passedCount = suites.filter((s) => s.status === 'passed').length;
  const skippedCount = suites.filter((s) => s.status === 'skipped').length;
  const failedCount = suites.filter((s) => s.status === 'failed').length;
  const totalVectors = suites.reduce((sum, s) => sum + s.vectorCount, 0);
  const totalDigests = suites.reduce((sum, s) => sum + s.digestsVerified, 0);

  const ok = failedCount === 0 && (!strict || skippedCount === 0);

  return {
    ok,
    strict,
    goldenDir,
    summary: {
      totalSuites: suites.length,
      passedSuites: passedCount,
      skippedSuites: skippedCount,
      failedSuites: failedCount,
      totalVectors,
      totalDigests,
    },
    suites,
  };
}

function parseArgs(argv) {
  let goldenDir = DEFAULT_GOLDEN_DIR;
  let strict = false;
  let jsonOutput = false;

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--strict' || arg === '--require-all') {
      strict = true;
    } else if (arg === '--json') {
      jsonOutput = true;
    } else if (arg === '--dir' && i + 1 < argv.length) {
      goldenDir = path.resolve(argv[++i]);
    } else if (arg === '--help' || arg === '-h') {
      console.log(
        [
          'Usage: node scripts/verify-v08-golden-vectors.mjs [options]',
          '',
          'Options:',
          '  --dir <path>      Override golden directory (default: tests/golden)',
          '  --strict          Fail if any of the 5 v0.8.0 golden files is missing',
          '  --require-all     Alias for --strict',
          '  --json            Emit machine-readable JSON summary',
          '  -h, --help        Show this help message',
        ].join('\n'),
      );
      process.exit(0);
    } else {
      console.error(`Unknown argument: ${arg}`);
      process.exit(2);
    }
  }

  return { goldenDir, strict, jsonOutput };
}

function main() {
  const { goldenDir, strict, jsonOutput } = parseArgs(process.argv.slice(2));
  const report = runV08GoldenVerification({ goldenDir, strict });

  if (jsonOutput) {
    console.log(JSON.stringify(report, null, 2));
    process.exit(report.ok ? 0 : 1);
  }

  console.log(`SOVANA v0.8.0 Golden Vector Verification (${path.relative(process.cwd(), goldenDir) || '.'})`);
  for (const s of report.suites) {
    if (s.status === 'passed') {
      console.log(
        `  [PASS] ${s.filename} (${s.track} ${s.issue}) — ${s.vectorCount} vectors (>=${s.minVectors}), ${s.digestsVerified} SHA-256 digests`,
      );
    } else if (s.status === 'skipped') {
      const tag = strict ? 'FAIL' : 'SKIP';
      console.log(
        `  [${tag}] ${s.filename} (${s.track} ${s.issue}) — not yet merged (min ${s.minVectors} vectors)`,
      );
    } else {
      console.error(
        `  [FAIL] ${s.filename} (${s.track} ${s.issue}) — ${s.errors.length} error(s):`,
      );
      for (const err of s.errors) {
        console.error(`         - ${err}`);
      }
    }
  }

  const { passedSuites, skippedSuites, failedSuites, totalSuites, totalVectors } = report.summary;
  if (!report.ok) {
    console.error(
      `v0.8.0 golden verification FAILED (${passedSuites}/${totalSuites} passed, ${skippedSuites} skipped, ${failedSuites} failed${strict ? ', strict mode' : ''})`,
    );
    process.exit(1);
  }

  console.log(
    `v0.8.0 golden verification PASSED (${passedSuites}/${totalSuites} present & verified, ${skippedSuites} pending merge, ${totalVectors} vectors checked)`,
  );
}

const isDirectExecution =
  process.argv[1] !== undefined &&
  path.resolve(fileURLToPath(import.meta.url)) === path.resolve(process.argv[1]);

if (isDirectExecution) {
  main();
}
