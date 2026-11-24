import { EMBEDDED_SAMPLE_RULES, EMBEDDED_TERMINOLOGY_VI } from './embeddedSpecs.js';
import type { RuleIR } from './types.js';

interface NodeFsSubset {
  existsSync(p: string): boolean;
  readFileSync(p: string, enc: BufferEncoding): string;
}

interface NodePathSubset {
  dirname(p: string): string;
  resolve(...parts: string[]): string;
  join(...parts: string[]): string;
}

interface NodeUrlSubset {
  fileURLToPath(u: string): string;
}

function getNodeBuiltin<T>(id: string): T | null {
  const proc = (globalThis as { process?: { getBuiltinModule?: (name: string) => unknown } }).process;
  if (proc && typeof proc.getBuiltinModule === 'function') {
    return (proc.getBuiltinModule(id) as T | undefined) ?? null;
  }
  return null;
}

let cachedRules: RuleIR[] | null = null;
let cachedTerminology: Record<string, unknown> | null = null;

function readSpecJsonFromNode(pkgFileName: string, repoSubPath: string): unknown {
  const fsMod = getNodeBuiltin<NodeFsSubset>('node:fs');
  const pathMod = getNodeBuiltin<NodePathSubset>('node:path');
  const urlMod = getNodeBuiltin<NodeUrlSubset>('node:url');
  if (!fsMod || !pathMod || !urlMod) {
    return null;
  }
  const dir = pathMod.dirname(urlMod.fileURLToPath(import.meta.url));
  const pkgRoot = pathMod.resolve(dir, '..');
  const repoRoot = pathMod.resolve(pkgRoot, '../..');
  const pkgPath = pathMod.join(pkgRoot, 'data', pkgFileName);
  if (fsMod.existsSync(pkgPath)) {
    return JSON.parse(fsMod.readFileSync(pkgPath, 'utf-8'));
  }
  const specPath = pathMod.join(repoRoot, 'specs', 'sample_rules', repoSubPath);
  if (fsMod.existsSync(specPath)) {
    return JSON.parse(fsMod.readFileSync(specPath, 'utf-8'));
  }
  return null;
}

function extractRulesArray(raw: unknown): RuleIR[] {
  if (Array.isArray(raw)) {
    return raw as RuleIR[];
  }
  if (raw && typeof raw === 'object' && Array.isArray((raw as { rules?: unknown }).rules)) {
    return (raw as { rules: RuleIR[] }).rules;
  }
  throw new Error('Invalid sample rules JSON format: expected RuleIR[] or { rules: RuleIR[] }');
}

export function loadSampleRules(): RuleIR[] {
  if (cachedRules) {
    return cachedRules;
  }
  if (EMBEDDED_SAMPLE_RULES.length > 0) {
    cachedRules = [...EMBEDDED_SAMPLE_RULES];
    return cachedRules;
  }
  const raw = readSpecJsonFromNode('public_rules_50.json', 'public_rules_50.json');
  if (raw !== null) {
    cachedRules = extractRulesArray(raw);
    return cachedRules;
  }
  throw new Error("SOVANA sample rules 'public_rules_50.json' not found in embedded specs or specs/sample_rules/");
}

export function loadTerminologyVi(): Record<string, unknown> {
  if (cachedTerminology) {
    return cachedTerminology;
  }
  if (Object.keys(EMBEDDED_TERMINOLOGY_VI).length > 0) {
    cachedTerminology = { ...EMBEDDED_TERMINOLOGY_VI };
    return cachedTerminology;
  }
  const raw = readSpecJsonFromNode('terminology_vi.json', 'terminology_vi.json');
  if (raw && typeof raw === 'object') {
    cachedTerminology = raw as Record<string, unknown>;
    return cachedTerminology;
  }
  return {};
}
