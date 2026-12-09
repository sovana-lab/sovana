import { getSovanaWasmEngine } from 'sovana-geo-time';
import type {
  ZiweiChartIR,
  ZiweiDinhTapReportIR,
  ZiweiStructuredPatternIR,
} from './types.js';

export function detectStructuredPatterns(chart: ZiweiChartIR): ZiweiStructuredPatternIR[] {
  return JSON.parse(
    getSovanaWasmEngine().detectStructuredPatterns(JSON.stringify(chart)),
  ) as ZiweiStructuredPatternIR[];
}

export function detectDinhTapCuc(
  chart: ZiweiChartIR,
  lunarBirthYear: number,
  options?: { targetYear?: number },
): ZiweiDinhTapReportIR {
  return JSON.parse(
    getSovanaWasmEngine().detectDinhTapCuc(
      JSON.stringify({
        chart,
        lunarBirthYear,
        ...(options?.targetYear !== undefined ? { targetYear: options.targetYear } : {}),
      }),
    ),
  ) as ZiweiDinhTapReportIR;
}
