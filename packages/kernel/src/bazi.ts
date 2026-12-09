import { floorMod, getSovanaWasmEngine, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadBaziAxiom } from './store.js';
import type { BaziChartIR, Gender } from './types.js';

export const ELEMENTS_VI = ['Mộc', 'Hỏa', 'Thổ', 'Kim', 'Thủy'] as const;

export const stemElementIndex = (s: number) => s >> 1;

export const computeTenGodIndex = (dm: number, target: number) =>
  floorMod((target >> 1) - (dm >> 1), 5) * 2 + (dm % 2 === target % 2 ? 0 : 1);

export const computeBaziTrangSinh = (dm: number, b: number): string => {
  const ax = loadBaziAxiom();
  return (
    ax.trangSinhStagesVi![
      floorMod(ax.trangSinhStartByStem![floorMod(dm, 10)]! + (dm % 2 === 0 ? b : -b), 12)
    ] ?? ''
  );
};

export function castBaziChart(
  temporal: NormalizedBirthTemporal,
  gender: Gender,
  targetYear?: number,
): BaziChartIR {
  return JSON.parse(
    getSovanaWasmEngine().castBaziChart(
      JSON.stringify({
        temporal,
        gender,
        ...(targetYear !== undefined ? { targetYear } : {}),
      }),
    ),
  ) as BaziChartIR;
}
