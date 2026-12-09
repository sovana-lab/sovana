import { getSovanaWasmEngine } from './store.js';
import type { TimezoneQuery, TimezoneResolution } from './types.js';

export function resolveHistoricalTimezone(query: TimezoneQuery): TimezoneResolution {
  return JSON.parse(
    getSovanaWasmEngine().resolveHistoricalTimezone(JSON.stringify(query)),
  ) as TimezoneResolution;
}
