import { getSovanaWasmEngine } from './store.js';
import type { TrueSolarTimeInput, TrueSolarTimeResult } from './types.js';

export function deltaTSeconds(decimalYear: number): number {
  return getSovanaWasmEngine().deltaTSeconds(decimalYear);
}

/** Jean Meeus, Astronomical Algorithms (2nd ed., Ch. 28) Equation of Time in seconds via Rust WASM. */
export function meeusEquationOfTimeSeconds(unixMs: number): number {
  return getSovanaWasmEngine().meeusEquationOfTimeSeconds(unixMs);
}

export function equationOfTimeCentiseconds(unixMs: number): number {
  return Math.round(meeusEquationOfTimeSeconds(unixMs) * 100.0);
}

export function longitudeCorrectionMs(lonMicroDeg: number, utcOffsetSeconds: number): number {
  const num = BigInt(lonMicroDeg) * 240n - BigInt(utcOffsetSeconds) * 1_000_000n;
  const rounded = (num + (num >= 0n ? 500n : -500n)) / 1000n;
  return Number(rounded);
}

export function branchFromSolarMsOfDay(msOfDay: number): number {
  if (msOfDay >= 82_800_000 || msOfDay < 3_600_000) {
    return 0;
  }
  return Math.floor((msOfDay - 3_600_000) / 7_200_000) + 1;
}

export function computeTrueSolarTime(input: TrueSolarTimeInput): TrueSolarTimeResult {
  return JSON.parse(
    getSovanaWasmEngine().computeTrueSolarTime(JSON.stringify(input)),
  ) as TrueSolarTimeResult;
}
