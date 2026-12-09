import { floorMod, getSovanaWasmEngine, type NormalizedBirthTemporal } from 'sovana-geo-time';
import type { Gender, ZiweiChartIR, ZiweiSilo } from './types.js';

export const sexagenaryIndex = (stemIndex: number, branchIndex: number) =>
  floorMod(6 * stemIndex - 5 * branchIndex, 60);
export const compareCodePoint = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

export function castZiweiChart(
  temporal: NormalizedBirthTemporal,
  gender: Gender,
  silo: ZiweiSilo,
  targetYear?: number,
): ZiweiChartIR {
  if (gender !== 'male' && gender !== 'female') {
    throw new RangeError(`Invalid gender: ${String(gender)}`);
  }
  if (silo !== 'nam-phai' && silo !== 'toan-thu' && silo !== 'bac-phai-phi-tinh') {
    throw new RangeError(`Invalid Ziwei silo: ${String(silo)}`);
  }
  return JSON.parse(
    getSovanaWasmEngine().castZiweiChart(
      JSON.stringify({
        temporal,
        gender,
        silo,
        ...(targetYear !== undefined ? { targetYear } : {}),
      }),
    ),
  ) as ZiweiChartIR;
}
