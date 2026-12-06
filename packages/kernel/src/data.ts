import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { normalizeBaziAxiom, normalizeLiuyaoAxiom, normalizeZiweiAxiom } from './normalize.js';
import { registerKernelLoaders } from './store.js';
import type {
  BaziAxiomSpec,
  LiuyaoAxiomSpec,
  ZiweiAxiomSpec,
  ZiweiPatternCatalogSpec,
  ZiweiSilo,
} from './types.js';

export interface KernelBrowserInit {
  namPhai?: Record<string, unknown> | ZiweiAxiomSpec | undefined;
  toanThu?: Record<string, unknown> | ZiweiAxiomSpec | undefined;
  bacPhaiPhiTinh?: Record<string, unknown> | ZiweiAxiomSpec | undefined;
  bazi?: Record<string, unknown> | BaziAxiomSpec | undefined;
  liuyao?: Record<string, unknown> | LiuyaoAxiomSpec | undefined;
  ziweiPatterns?: ZiweiPatternCatalogSpec | undefined;
}

export interface KernelAssetUrls {
  namPhaiUrl?: string | undefined;
  toanThuUrl?: string | undefined;
  bacPhaiPhiTinhUrl?: string | undefined;
  baziUrl?: string | undefined;
  liuyaoUrl?: string | undefined;
  ziweiPatternsUrl?: string | undefined;
}

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const pkgRoot = path.resolve(__dirname, '..');
const repoRoot = path.resolve(pkgRoot, '../..');

const cachedZiwei: Partial<Record<ZiweiSilo, ZiweiAxiomSpec>> = {};
let cachedBazi: BaziAxiomSpec | null = null;
let cachedLiuyao: LiuyaoAxiomSpec | null = null;
let cachedPatterns: ZiweiPatternCatalogSpec | null = null;

function resolveAxiomFile(fileName: string): string {
  const pkgPath = path.join(pkgRoot, 'data', fileName);
  if (fs.existsSync(pkgPath)) {
    return pkgPath;
  }
  const specPath = path.join(repoRoot, 'specs', 'axioms', fileName);
  if (fs.existsSync(specPath)) {
    return specPath;
  }
  throw new Error(`SOVANA axiom file not found at '${pkgPath}' or '${specPath}'`);
}

const AXIOM_FILE_BY_SILO: Record<ZiweiSilo, string> = {
  'nam-phai': 'nam-phai.json',
  'toan-thu': 'toan-thu.json',
  'bac-phai-phi-tinh': 'bac-phai-phi-tinh.json',
};

export function initKernelBrowser(init: KernelBrowserInit): void {
  if (init.namPhai) cachedZiwei['nam-phai'] = normalizeZiweiAxiom(init.namPhai as Record<string, unknown>, 'nam-phai');
  if (init.toanThu) cachedZiwei['toan-thu'] = normalizeZiweiAxiom(init.toanThu as Record<string, unknown>, 'toan-thu');
  if (init.bacPhaiPhiTinh) {
    cachedZiwei['bac-phai-phi-tinh'] = normalizeZiweiAxiom(init.bacPhaiPhiTinh as Record<string, unknown>, 'bac-phai-phi-tinh');
  }
  if (init.bazi) cachedBazi = normalizeBaziAxiom(init.bazi as Record<string, unknown>);
  if (init.liuyao) cachedLiuyao = normalizeLiuyaoAxiom(init.liuyao as Record<string, unknown>);
  if (init.ziweiPatterns) cachedPatterns = init.ziweiPatterns;
}

export async function preloadKernelData(_urls?: KernelAssetUrls): Promise<void> {
  loadZiweiAxiom('nam-phai');
  loadZiweiAxiom('toan-thu');
  loadZiweiAxiom('bac-phai-phi-tinh');
  loadBaziAxiom();
  loadLiuyaoAxiom();
  loadZiweiPatternCatalog();
}

export function loadZiweiAxiom(silo: ZiweiSilo): ZiweiAxiomSpec {
  const existing = cachedZiwei[silo];
  if (existing) return existing;
  const fileName = AXIOM_FILE_BY_SILO[silo];
  if (!fileName) {
    throw new RangeError(`Invalid Ziwei silo: ${String(silo)}`);
  }
  const raw = JSON.parse(fs.readFileSync(resolveAxiomFile(fileName), 'utf-8')) as Record<
    string,
    unknown
  >;
  const parsed = normalizeZiweiAxiom(raw, silo);
  cachedZiwei[silo] = parsed;
  return parsed;
}

export function loadBaziAxiom(): BaziAxiomSpec {
  if (!cachedBazi) {
    const raw = JSON.parse(fs.readFileSync(resolveAxiomFile('bazi.json'), 'utf-8')) as Record<
      string,
      unknown
    >;
    cachedBazi = normalizeBaziAxiom(raw);
  }
  return cachedBazi;
}

export function loadLiuyaoAxiom(): LiuyaoAxiomSpec {
  if (!cachedLiuyao) {
    const raw = JSON.parse(fs.readFileSync(resolveAxiomFile('liuyao.json'), 'utf-8')) as Record<
      string,
      unknown
    >;
    cachedLiuyao = normalizeLiuyaoAxiom(raw);
  }
  return cachedLiuyao;
}

export function loadZiweiPatternCatalog(): ZiweiPatternCatalogSpec {
  if (!cachedPatterns) {
    cachedPatterns = JSON.parse(
      fs.readFileSync(resolveAxiomFile('ziwei-patterns.json'), 'utf-8'),
    ) as ZiweiPatternCatalogSpec;
  }
  return cachedPatterns;
}

registerKernelLoaders({
  loadZiweiAxiom,
  loadBaziAxiom,
  loadLiuyaoAxiom,
  loadZiweiPatternCatalog,
});
