import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { callSovanaTool, handleJsonRpcRequest } from '../src/index.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const GOLDEN_PATH = resolve(__dirname, '../../../tests/golden/qimen_golden_vectors.json');

interface GoldenVector {
  id: string;
  description: string;
  input: {
    year: number;
    month: number;
    day: number;
    hour: number;
    minute: number;
    location: string;
    calendarMode: string;
    timeMode: string;
  };
  expected: {
    dunType: 'yang' | 'yin';
    solarTermVi: string;
    yuan: 'upper' | 'middle' | 'lower';
    juNumber: number;
    xunHeadVi: string;
    trucPhuStarVi: string;
    trucPhuTargetPalace: number;
    trucSuGateVi: string;
    trucSuTargetPalace: number;
    digest: string;
  };
}

describe('cast_qimen_chart — Deterministic Chai Bu QiMen Dun Jia (WASM + MCP)', () => {
  it('matches all 10 golden vectors bit-for-bit with identical RFC 8785 SHA-256 digests', () => {
    const raw = JSON.parse(readFileSync(GOLDEN_PATH, 'utf8')) as {
      schemaVersion: string;
      method: string;
      vectors: GoldenVector[];
    };
    expect(raw.vectors.length).toBeGreaterThanOrEqual(10);

    const seenDun = new Set<string>();
    const seenYuan = new Set<string>();

    for (const vec of raw.vectors) {
      const res = callSovanaTool('cast_qimen_chart', vec.input) as Record<string, unknown>;
      expect(res.method, vec.id).toBe('chai_bu');
      expect(res.dunType, vec.id).toBe(vec.expected.dunType);
      expect(res.solarTermVi, vec.id).toBe(vec.expected.solarTermVi);
      expect(res.yuan, vec.id).toBe(vec.expected.yuan);
      expect(res.juNumber, vec.id).toBe(vec.expected.juNumber);

      const xunHead = res.xunHead as { xunNameVi: string };
      const trucPhu = res.trucPhu as { starVi: string; targetPalace: number };
      const trucSu = res.trucSu as { gateVi: string; targetPalace: number };
      const palaces = res.palaces as Array<Record<string, unknown>>;

      expect(xunHead.xunNameVi, vec.id).toBe(vec.expected.xunHeadVi);
      expect(trucPhu.starVi, vec.id).toBe(vec.expected.trucPhuStarVi);
      expect(trucPhu.targetPalace, vec.id).toBe(vec.expected.trucPhuTargetPalace);
      expect(trucSu.gateVi, vec.id).toBe(vec.expected.trucSuGateVi);
      expect(trucSu.targetPalace, vec.id).toBe(vec.expected.trucSuTargetPalace);
      expect(palaces).toHaveLength(9);
      expect(res.digest, vec.id).toBe(vec.expected.digest);

      seenDun.add(vec.expected.dunType);
      seenYuan.add(vec.expected.yuan);
    }

    expect(seenDun.has('yang')).toBe(true);
    expect(seenDun.has('yin')).toBe(true);
    expect(seenYuan.has('upper')).toBe(true);
    expect(seenYuan.has('middle')).toBe(true);
    expect(seenYuan.has('lower')).toBe(true);
  });

  it('executes cleanly over MCP JSON-RPC tools/call', () => {
    const rpc = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 42,
      method: 'tools/call',
      params: {
        name: 'cast_qimen_chart',
        arguments: {
          year: 2024,
          month: 12,
          day: 22,
          hour: 10,
          minute: 0,
          location: 'Hà Nội',
          calendarMode: 'VN_UTC7',
          timeMode: 'true-solar',
        },
      },
    });
    expect(rpc?.error).toBeUndefined();
    const result = rpc?.result as {
      isError: boolean;
      structuredContent: { dunType: string; solarTermVi: string; digest: string };
    };
    expect(result.isError).toBe(false);
    expect(result.structuredContent.dunType).toBe('yang');
    expect(result.structuredContent.solarTermVi).toBe('Đông Chí');
    expect(result.structuredContent.digest).toMatch(/^[0-9a-f]{64}$/);
  });
});
