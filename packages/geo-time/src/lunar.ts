import { getSovanaWasmEngine } from './store.js';
import type {
  CalendarMode,
  ConvertLunarToSolarInput,
  ConvertLunarToSolarResult,
  EphemerisTable,
  LateZiPolicy,
  LeapMonthPolicy,
  LunarDateResult,
  LunarYearLeapInfo,
  SexagenaryPillars,
  SolarDateResult,
} from './types.js';

export function computeEffectiveLunarMonth(
  lunarMonth: number,
  lunarDay: number,
  isLeapMonth: boolean,
  policy: LeapMonthPolicy,
): number {
  if (!isLeapMonth || policy === 'keep' || policy === 'prev-month') {
    return lunarMonth;
  }
  if (policy === 'next-month') {
    return (lunarMonth % 12) + 1;
  }
  return lunarDay >= 16 ? (lunarMonth % 12) + 1 : lunarMonth;
}

export function solarToLunar(
  _eph: EphemerisTable,
  epochDay: number,
  calendarMode: CalendarMode = 'VN_UTC7',
  leapMonthPolicy: LeapMonthPolicy = 'keep',
  offsetSecondsOverride?: number,
): LunarDateResult {
  return JSON.parse(
    getSovanaWasmEngine().solarToLunar(
      JSON.stringify({
        epochDay,
        calendarMode,
        leapMonthPolicy,
        ...(offsetSecondsOverride !== undefined ? { offsetSecondsOverride } : {}),
      }),
    ),
  ) as LunarDateResult;
}

export function lunarToSolar(
  _eph: EphemerisTable,
  lunarYear: number,
  lunarMonth: number,
  lunarDay: number,
  isLeapMonth = false,
  calendarMode: CalendarMode = 'VN_UTC7',
  offsetSecondsOverride?: number,
): SolarDateResult {
  return JSON.parse(
    getSovanaWasmEngine().lunarToSolar(
      JSON.stringify({
        lunarYear,
        lunarMonth,
        lunarDay,
        isLeapMonth,
        calendarMode,
        ...(offsetSecondsOverride !== undefined ? { offsetSecondsOverride } : {}),
      }),
    ),
  ) as SolarDateResult;
}

export function convertLunarToSolar(input: ConvertLunarToSolarInput): ConvertLunarToSolarResult {
  return JSON.parse(
    getSovanaWasmEngine().convertLunarToSolar(JSON.stringify(input)),
  ) as ConvertLunarToSolarResult;
}

export function getLunarYearLeapInfo(
  lunarYear: number,
  calendarMode: CalendarMode = 'VN_UTC7',
  offsetSecondsOverride?: number,
): LunarYearLeapInfo {
  return JSON.parse(
    getSovanaWasmEngine().getLunarYearLeapInfo(
      JSON.stringify({
        lunarYear,
        calendarMode,
        ...(offsetSecondsOverride !== undefined ? { offsetSecondsOverride } : {}),
      }),
    ),
  ) as LunarYearLeapInfo;
}

export function computeSexagenaryPillars(
  _eph: EphemerisTable,
  instantUnixMs: number,
  lunarYear: number,
  trueSolarEpochDay: number,
  shichenBranch: number,
  isLateZi: boolean,
  lateZiPolicy: LateZiPolicy = 'next-day',
): SexagenaryPillars {
  return JSON.parse(
    getSovanaWasmEngine().computeSexagenaryPillars(
      JSON.stringify({
        instantUnixMs,
        lunarYear,
        trueSolarEpochDay,
        shichenBranch,
        isLateZi,
        lateZiPolicy,
      }),
    ),
  ) as SexagenaryPillars;
}
