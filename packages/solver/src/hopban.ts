import { getSovanaWasmEngine } from 'sovana-geo-time';
import type { ChartIR } from 'sovana-kernel';
import type { HopBanOptions, HopBanReportIR } from './types.js';

const VALID_SILOS = new Set(['nam-phai', 'toan-thu', 'bac-phai-phi-tinh']);

export function evaluateHopBan(
  chartA: ChartIR,
  chartB: ChartIR,
  options?: HopBanOptions,
): HopBanReportIR {
  if (options) {
    if (
      options.targetYear !== undefined &&
      (typeof options.targetYear !== 'number' || !Number.isSafeInteger(options.targetYear))
    ) {
      throw new RangeError('Invalid targetYear: must be a safe integer');
    }
    if (
      options.silo !== undefined &&
      (typeof options.silo !== 'string' || !VALID_SILOS.has(options.silo))
    ) {
      throw new RangeError('Invalid Ziwei silo');
    }
  }
  const trimmedA = options?.labelA !== undefined ? options.labelA.trim() : undefined;
  const trimmedB = options?.labelB !== undefined ? options.labelB.trim() : undefined;
  const normalizedOptions: HopBanOptions | undefined = options
    ? {
        ...options,
        ...(trimmedA !== undefined ? { labelA: trimmedA } : {}),
        ...(trimmedB !== undefined ? { labelB: trimmedB } : {}),
      }
    : undefined;
  const rep = JSON.parse(
    getSovanaWasmEngine().evaluateHopBan(
      JSON.stringify({
        chartA,
        chartB,
        ...(normalizedOptions !== undefined ? { options: normalizedOptions } : {}),
      }),
    ),
  ) as HopBanReportIR;
  if (trimmedA !== undefined) rep.personA.label = trimmedA || 'Người thứ nhất (A)';
  if (trimmedB !== undefined) rep.personB.label = trimmedB || 'Người thứ hai (B)';
  return rep;
}
