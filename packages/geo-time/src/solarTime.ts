import { getSovanaWasmEngine } from './store.js';
import type { TrueSolarTimeInput, TrueSolarTimeResult } from './types.js';

function fallbackDeltaTSeconds(y: number): number {
  if (y >= 1900 && y < 1920) {
    const t = y - 1900;
    return -2.79 + 1.494119 * t - 0.0598939 * t ** 2 + 0.0061966 * t ** 3 - 0.000197 * t ** 4;
  }
  if (y >= 1920 && y < 1941) {
    const t = y - 1920;
    return 21.2 + 0.84493 * t - 0.0761 * t ** 2 + 0.0020936 * t ** 3;
  }
  if (y >= 1941 && y < 1961) {
    const t = y - 1950;
    return 29.07 + 0.407 * t - t ** 2 / 233 + t ** 3 / 2547;
  }
  if (y >= 1961 && y < 1986) {
    const t = y - 1975;
    return 45.45 + 1.067 * t - t ** 2 / 260 - t ** 3 / 718;
  }
  if (y >= 1986 && y < 2005) {
    const t = y - 2000;
    return (
      63.86 +
      0.3345 * t -
      0.060374 * t ** 2 +
      0.0017275 * t ** 3 +
      0.000651814 * t ** 4 +
      0.00002373599 * t ** 5
    );
  }
  if (y >= 2005 && y < 2050) {
    const t = y - 2000;
    return 62.92 + 0.32217 * t + 0.005589 * t ** 2;
  }
  const u = (y - 1820) / 100;
  return -20 + 32 * u * u - 0.5628 * (2150 - y);
}

function fallbackMeeusEquationOfTimeSeconds(unixMs: number): number {
  const jdUtc = 2_440_587.5 + unixMs / 86_400_000;
  const decimalYear = 2000 + (jdUtc - 2_451_545) / 365.25;
  const jdTdb = jdUtc + fallbackDeltaTSeconds(decimalYear) / 86_400;
  const tau = (jdTdb - 2_451_545) / 365_250;
  const t = tau * 10;
  const deg = Math.PI / 180;
  let l0 =
    (280.4664567 +
      360007.6982779 * tau +
      0.03032028 * tau ** 2 +
      tau ** 3 / 49_931 -
      tau ** 4 / 15_300 -
      tau ** 5 / 2_000_000) %
    360;
  if (l0 < 0) l0 += 360;
  const m =
    (357.5291092 + 35999.0502909 * t - 0.0001536 * t ** 2 + t ** 3 / 24_490_000) * deg;
  const e = 0.016708634 - 0.000042037 * t - 0.0000001267 * t ** 2;
  const eps0 = (23 + 26 / 60 + 21.448 / 3600 - (46.815 * t + 0.00059 * t ** 2 - 0.001813 * t ** 3) / 3600) * deg;
  const y = Math.tan(eps0 / 2) ** 2;
  const l0Rad = l0 * deg;
  const eRad =
    y * Math.sin(2 * l0Rad) -
    2 * e * Math.sin(m) +
    4 * e * y * Math.sin(m) * Math.cos(2 * l0Rad) -
    0.5 * y * y * Math.sin(4 * l0Rad) -
    1.25 * e * e * Math.sin(2 * m);
  return (eRad * 180 / Math.PI) * 240;
}

export function deltaTSeconds(decimalYear: number): number {
  try {
    return getSovanaWasmEngine().deltaTSeconds(decimalYear);
  } catch {
    return fallbackDeltaTSeconds(decimalYear);
  }
}

/** Jean Meeus, Astronomical Algorithms (2nd ed., Ch. 28) Equation of Time in seconds via Rust WASM (with browser fallback). */
export function meeusEquationOfTimeSeconds(unixMs: number): number {
  try {
    return getSovanaWasmEngine().meeusEquationOfTimeSeconds(unixMs);
  } catch {
    return fallbackMeeusEquationOfTimeSeconds(unixMs);
  }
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
