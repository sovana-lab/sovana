import { getSovanaWasmEngine } from './store.js';
import type { MigrationAzimuthResult } from './types.js';

export function computeMigrationAzimuth(
  originLatDeg: number,
  originLonDeg: number,
  destLatDeg: number,
  destLonDeg: number,
): MigrationAzimuthResult {
  return JSON.parse(
    getSovanaWasmEngine().computeMigrationAzimuth(
      JSON.stringify({ originLatDeg, originLonDeg, destLatDeg, destLonDeg }),
    ),
  ) as MigrationAzimuthResult;
}
