import type { BaziAxiomSpec, LiuyaoAxiomSpec, LiuyaoHexagramSpec, ZiweiAxiomSpec, ZiweiSilo } from './types.js';

export function normalizeZiweiAxiom(raw: Record<string, unknown>, expectedSilo: ZiweiSilo): ZiweiAxiomSpec {
  if ('trangSinhStages' in raw && Array.isArray(raw['trangSinhStages'])) return raw as unknown as ZiweiAxiomSpec;
  const ts = raw['trangSinhRing'] as Record<string, unknown>;
  const triet: Record<string, [number, number]> = {};
  for (const [k, v] of Object.entries(raw['trietByStemPair'] as Record<string, [number, number]>)) {
    triet[String(Number(k.split(/[\/,]/)[0]!.trim()) % 5)] = [Number(v[0]), Number(v[1])];
  }
  const minorBr: Record<string, (string | null)[]> = {};
  for (const [st, row] of Object.entries((raw['minorStarBrightnessByBranch'] as Record<string, (string | null)[]>) ?? {})) {
    minorBr[st] = row.map((e) => (e ? String(e) : null));
  }
  return {
    ...(raw as unknown as ZiweiAxiomSpec),
    siloId: (raw['siloId'] as ZiweiSilo) ?? expectedSilo,
    minorStarBrightnessByBranch: minorBr,
    trangSinhStages: (Array.isArray(ts) ? ts : (ts['stages'] ?? ts['names'])) as string[],
    trangSinhStartByCuc: (Array.isArray(ts) ? raw['trangSinhStartByCuc'] : (ts['startBranchByCuc'] ?? ts['startByCuc'])) as Record<string, number>,
    trietByStemPair: triet,
  };
}

export const normalizeBaziAxiom = (raw: Record<string, unknown>): BaziAxiomSpec => raw as unknown as BaziAxiomSpec;

export function normalizeLiuyaoAxiom(raw: Record<string, unknown>): LiuyaoAxiomSpec {
  if ('hexagramsByBits' in raw && Array.isArray(raw['hexagramsByBits'])) return raw as unknown as LiuyaoAxiomSpec;
  const hs = (raw['hexagrams'] ?? raw['hexagramsByCode']) as Record<string, LiuyaoHexagramSpec> | LiuyaoHexagramSpec[];
  const byBits: LiuyaoHexagramSpec[] = new Array(64);
  for (const it of Array.isArray(hs) ? hs : Object.values(hs)) byBits[it.bitsIndex] = it;
  return { ...(raw as unknown as LiuyaoAxiomSpec), hexagramsByBits: byBits };
}
