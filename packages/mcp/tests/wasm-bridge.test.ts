import { afterEach, describe, expect, it } from 'vitest';
import { sha256Canonical } from 'sovana-geo-time';
import { callSovanaTool, getActiveBackend, resetBackendCache } from '../src/index.js';

function runWithBackend(
  backend: 'wasm' | 'ts',
  toolName: string,
  args: Record<string, unknown>,
): Record<string, unknown> {
  process.env.SOVANA_BACKEND = backend;
  resetBackendCache();
  expect(getActiveBackend()).toBe(backend);
  return callSovanaTool(toolName, args);
}

describe('packages/mcp WASM bridge <-> TypeScript parity across all 9 East tools', () => {
  afterEach(() => {
    delete process.env.SOVANA_BACKEND;
    resetBackendCache();
  });

  it('produces bit-identical RFC 8785 SHA-256 outputs across WASM and TS backends', () => {
    expect(getActiveBackend()).toBe('wasm');

    const cases: Array<[string, Record<string, unknown>]> = [
      ['resolve_vietnam_location', { query: 'Sài Gòn' }],
      ['resolve_vietnam_location', { lat: 16.0544, lon: 108.2022 }],
      [
        'convert_vietnam_calendar',
        {
          mode: 'solar_to_lunar',
          year: 1968,
          month: 5,
          day: 15,
          hour: 1,
          minute: 15,
          location: 'Sài Gòn',
          calendarMode: 'VN_HISTORICAL',
        },
      ],
      [
        'convert_vietnam_calendar',
        {
          mode: 'lunar_to_solar',
          year: 1985,
          month: 2,
          day: 15,
          isLeapMonth: true,
          location: 'Huế',
        },
      ],
      [
        'compile_ziwei_chart',
        {
          year: 1980,
          month: 8,
          day: 15,
          hour: 10,
          minute: 30,
          gender: 'male',
          location: 'Đà Nẵng',
          calendarMode: 'VN_UTC7',
          silo: 'all',
          targetYear: 2026,
          gengVariant: 'duong-vu-dong-am',
          inquiryDayStemIndex: 4,
          inquiryHourBranch: 6,
        },
      ],
      [
        'compile_bazi_chart',
        {
          year: 1995,
          month: 11,
          day: 20,
          hour: 18,
          minute: 45,
          gender: 'female',
          location: 'Hà Nội',
          targetYear: 2026,
        },
      ],
      [
        'cast_iching_hexagram',
        {
          nowMs: 1778862600000,
          location: 'Sài Gòn',
          lines: [6, 7, 8, 9, 7, 8],
          focusRelative: 'Tử Tôn',
        },
      ],
      [
        'compare_charts_hopban',
        {
          personA: {
            label: 'Minh',
            year: 1994,
            month: 6,
            day: 18,
            hour: 9,
            minute: 30,
            gender: 'male',
            location: 'Hà Nội',
          },
          personB: {
            label: 'Lan',
            year: 1997,
            month: 10,
            day: 12,
            hour: 14,
            minute: 15,
            gender: 'female',
            location: 'Đà Nẵng',
          },
          mode: 'HON_NHAN',
          silo: 'bac-phai-phi-tinh',
          targetYear: 2026,
        },
      ],
      [
        'find_auspicious_dates',
        {
          startDate: '2026-06-01',
          endDate: '2026-06-05',
          activity: 'khai-truong',
          location: 'Hà Nội',
          topN: 3,
          birth: {
            year: 1980,
            month: 8,
            day: 15,
            hour: 10,
            minute: 30,
            gender: 'male',
            location: 'Đà Nẵng',
          },
        },
      ],
      [
        'sweep_past_years',
        {
          year: 1990,
          month: 5,
          day: 10,
          hour: 8,
          minute: 0,
          gender: 'female',
          location: 'Hà Nội',
          fromYear: 2024,
          toYear: 2026,
        },
      ],
      [
        'rectify_birth_hour',
        {
          mode: 'init',
          year: 1992,
          month: 7,
          day: 14,
          gender: 'male',
          location: 'Hà Nội',
          certaintyMode: 'UNKNOWN',
          age: 34,
        },
      ],
    ];

    for (const [toolName, args] of cases) {
      const wasmOut = runWithBackend('wasm', toolName, args);
      const tsOut = runWithBackend('ts', toolName, args);
      expect(sha256Canonical(wasmOut), `${toolName} mismatch`).toBe(sha256Canonical(tsOut));
    }

    // Multi-turn step mode parity
    const initOut = runWithBackend('wasm', 'rectify_birth_hour', {
      mode: 'init',
      year: 1992,
      month: 7,
      day: 14,
      gender: 'male',
      location: 'Hà Nội',
      age: 34,
    }) as { nextQuestion: { id: string; options: Array<{ id: string }> } };
    const stepArgs = {
      mode: 'step',
      year: 1992,
      month: 7,
      day: 14,
      gender: 'male',
      location: 'Hà Nội',
      age: 34,
      answers: [
        {
          questionId: initOut.nextQuestion.id,
          answer: initOut.nextQuestion.options[0]!.id,
        },
      ],
    };
    const wasmStep = runWithBackend('wasm', 'rectify_birth_hour', stepArgs);
    const tsStep = runWithBackend('ts', 'rectify_birth_hour', stepArgs);
    expect(sha256Canonical(wasmStep)).toBe(sha256Canonical(tsStep));
  });
});
