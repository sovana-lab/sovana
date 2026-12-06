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

const cachedZiwei: Partial<Record<ZiweiSilo, ZiweiAxiomSpec>> = {};
let cachedBazi: BaziAxiomSpec | null = null;
let cachedLiuyao: LiuyaoAxiomSpec | null = null;
let cachedPatterns: ZiweiPatternCatalogSpec | null = null;
let inflightPreload: Promise<void> | null = null;

async function fetchJson(url: string, label: string): Promise<Record<string, unknown>> {
  const res = await fetch(url);
  if (!res.ok) {
    throw new Error(
      `Failed to fetch sovana-kernel ${label} (${res.status} ${res.statusText}) from ${url}`,
    );
  }
  return (await res.json()) as Record<string, unknown>;
}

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

export async function preloadKernelData(urls?: KernelAssetUrls): Promise<void> {
  if (
    !urls &&
    cachedZiwei['nam-phai'] &&
    cachedZiwei['toan-thu'] &&
    cachedZiwei['bac-phai-phi-tinh'] &&
    cachedBazi &&
    cachedLiuyao &&
    cachedPatterns
  ) {
    return;
  }
  if (!urls && inflightPreload) {
    return inflightPreload;
  }

  const run = async (): Promise<void> => {
    const get = async (u: string | undefined, file: string, skip: boolean) =>
      skip && !u ? null : fetchJson(u ?? new URL(`../data/${file}.json`, import.meta.url).href, file);
    const [npRaw, ttRaw, bpRaw, bzRaw, lyRaw, patRaw] = await Promise.all([
      get(urls?.namPhaiUrl, 'nam-phai', Boolean(cachedZiwei['nam-phai'])),
      get(urls?.toanThuUrl, 'toan-thu', Boolean(cachedZiwei['toan-thu'])),
      get(urls?.bacPhaiPhiTinhUrl, 'bac-phai-phi-tinh', Boolean(cachedZiwei['bac-phai-phi-tinh'])),
      get(urls?.baziUrl, 'bazi', Boolean(cachedBazi)),
      get(urls?.liuyaoUrl, 'liuyao', Boolean(cachedLiuyao)),
      get(urls?.ziweiPatternsUrl, 'ziwei-patterns', Boolean(cachedPatterns)),
    ]);

    if (npRaw) cachedZiwei['nam-phai'] = normalizeZiweiAxiom(npRaw, 'nam-phai');
    if (ttRaw) cachedZiwei['toan-thu'] = normalizeZiweiAxiom(ttRaw, 'toan-thu');
    if (bpRaw) cachedZiwei['bac-phai-phi-tinh'] = normalizeZiweiAxiom(bpRaw, 'bac-phai-phi-tinh');
    if (bzRaw) cachedBazi = normalizeBaziAxiom(bzRaw);
    if (lyRaw) cachedLiuyao = normalizeLiuyaoAxiom(lyRaw);
    if (patRaw) cachedPatterns = patRaw as unknown as ZiweiPatternCatalogSpec;
  };

  if (!urls) {
    inflightPreload = run().catch((err) => {
      inflightPreload = null;
      throw err;
    });
    return inflightPreload;
  }
  return run();
}

export function loadZiweiAxiom(silo: ZiweiSilo): ZiweiAxiomSpec {
  const existing = cachedZiwei[silo];
  if (!existing) {
    throw new Error(
      `sovana-kernel browser data not loaded for '${silo}'. Call await preloadKernelData() or initKernelBrowser(...) first.`,
    );
  }
  return existing;
}

export function loadBaziAxiom(): BaziAxiomSpec {
  if (!cachedBazi) {
    throw new Error(
      'sovana-kernel browser data not loaded. Call await preloadKernelData() or initKernelBrowser(...) first.',
    );
  }
  return cachedBazi;
}

export function loadLiuyaoAxiom(): LiuyaoAxiomSpec {
  if (!cachedLiuyao) {
    throw new Error(
      'sovana-kernel browser data not loaded. Call await preloadKernelData() or initKernelBrowser(...) first.',
    );
  }
  return cachedLiuyao;
}

export function loadZiweiPatternCatalog(): ZiweiPatternCatalogSpec {
  if (!cachedPatterns) {
    throw new Error(
      'sovana-kernel pattern catalog not loaded. Call await preloadKernelData() first.',
    );
  }
  return cachedPatterns;
}

registerKernelLoaders({
  loadZiweiAxiom,
  loadBaziAxiom,
  loadLiuyaoAxiom,
  loadZiweiPatternCatalog,
});
