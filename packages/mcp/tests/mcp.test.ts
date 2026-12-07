import { spawn } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  MCP_SERVER_NAME,
  SOVANA_MCP_TOOLS,
  callSovanaTool,
  handleJsonRpcRequest,
} from '../src/index.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const CLI_PATH = resolve(__dirname, '../dist/cli.js');

describe('sovana-mcp — Zero-Dependency Deterministic MCP Server', () => {
  it('exposes all 7 deterministic tools with valid JSON schemas via MCP JSON-RPC', () => {
    const init = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: { protocolVersion: '2025-03-26', clientInfo: { name: 'vitest', version: '1.0' } },
    });
    expect(init?.error).toBeUndefined();
    const initRes = init?.result as { serverInfo: { name: string }; protocolVersion: string };
    expect(initRes.serverInfo.name).toBe(MCP_SERVER_NAME);
    expect(initRes.protocolVersion).toBe('2025-03-26');

    // Notifications return null (no response emitted)
    expect(
      handleJsonRpcRequest({ jsonrpc: '2.0', method: 'notifications/initialized' }),
    ).toBeNull();

    const list = handleJsonRpcRequest({ jsonrpc: '2.0', id: 2, method: 'tools/list' });
    const tools = (list?.result as { tools: typeof SOVANA_MCP_TOOLS }).tools;
    expect(tools).toHaveLength(7);
    expect(tools.map((t) => t.name)).toEqual([
      'resolve_vietnam_location',
      'convert_vietnam_calendar',
      'compile_ziwei_chart',
      'compile_bazi_chart',
      'cast_iching_hexagram',
      'compare_charts_hopban',
      'find_auspicious_dates',
    ]);
    for (const tool of tools) {
      expect(tool.annotations).toEqual({
        readOnlyHint: true,
        destructiveHint: false,
        idempotentHint: true,
        openWorldHint: false,
      });
    }
  });

  it('resolves Vietnam 63<->34 locations and detects 1968 Saigon UTC+8 historical timezone & VN/CN lunar divergence', () => {
    const loc = callSovanaTool('resolve_vietnam_location', { query: 'Sài Gòn' }) as {
      resolved: { canonicalName: string; tzZone: string; post2025Id: string };
    };
    expect(loc.resolved.tzZone).toBe('VN_SOUTH_RVN');
    expect(loc.resolved.post2025Id).toBe('tp-ho-chi-minh');

    // Pre-1975 Saigon (1968-05-15 01:15) uses South Vietnam UTC+8 historical regime
    const cal = callSovanaTool('convert_vietnam_calendar', {
      mode: 'solar_to_lunar',
      year: 1968,
      month: 5,
      day: 15,
      hour: 1,
      minute: 15,
      location: 'Sài Gòn',
      calendarMode: 'VN_HISTORICAL',
    }) as {
      temporal: { timezone: { utcOffsetSeconds: number }; lunarVn: { lunarYear: number } };
      sha256: string;
    };
    expect(cal.temporal.timezone.utcOffsetSeconds).toBe(28800);
    expect(cal.temporal.lunarVn.lunarYear).toBe(1968);
    expect(cal.sha256).toMatch(/^[0-9a-f]{64}$/);

    // Known VN UTC+7 vs CN UTC+8 leap-month divergence: 1985-04-16
    const div1985 = callSovanaTool('convert_vietnam_calendar', {
      mode: 'solar_to_lunar',
      year: 1985,
      month: 4,
      day: 16,
      hour: 10,
      location: 'Huế',
      calendarMode: 'VN_UTC7',
    }) as {
      isLunarDivergentVnCn: boolean;
      temporal: {
        lunarVn: { lunarYear: number; lunarMonth: number; lunarDay: number; isLeapMonth: boolean };
      };
    };
    expect(div1985.isLunarDivergentVnCn).toBe(true);

    // Exact bidirectional round-trip lunar -> solar using the Vietnam leap month
    const lv = div1985.temporal.lunarVn;
    const rev = callSovanaTool('convert_vietnam_calendar', {
      mode: 'lunar_to_solar',
      year: lv.lunarYear,
      month: lv.lunarMonth,
      day: lv.lunarDay,
      isLeapMonth: lv.isLeapMonth,
      calendarMode: 'VN_UTC7',
    }) as { solar: { isoDate: string } };
    expect(rev.solar.isoDate).toBe('1985-04-16');
  });

  it('compiles deterministic Zi Wei, Bazi, I-Ching, and Hop Ban synastry cleanly', () => {
    const zw = callSovanaTool('compile_ziwei_chart', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
      silo: 'both',
      targetYear: 2026,
      includePatterns: true,
    }) as {
      chartSha256: string;
      ziwei: { namPhai: { palaces: unknown[] }; toanThu: { palaces: unknown[] } };
      palaceScores: Array<{
        branchIndex: number;
        palaceName: string;
        score: number;
        tierVi: string;
        summaryVi: string;
      }>;
      overallPalaceScore: number;
      structuredPatterns: unknown[];
    };
    expect(zw.chartSha256).toMatch(/^[0-9a-f]{64}$/);
    expect(zw.ziwei.namPhai.palaces).toHaveLength(12);
    expect(zw.ziwei.toanThu.palaces).toHaveLength(12);
    expect(zw.palaceScores).toHaveLength(12);
    const validTiers = new Set(['Đại Cát', 'Thuận Lợi', 'Trung Hòa', 'Cần Lưu Tâm', 'Báo Động']);
    for (const ps of zw.palaceScores) {
      expect(Number.isInteger(ps.score)).toBe(true);
      expect(ps.score).toBeGreaterThanOrEqual(25);
      expect(ps.score).toBeLessThanOrEqual(98);
      expect(validTiers.has(ps.tierVi)).toBe(true);
      expect(ps.summaryVi.length).toBeGreaterThan(0);
    }
    expect(zw.overallPalaceScore).toBe(
      Math.round(zw.palaceScores.reduce((acc, p) => acc + p.score, 0) / zw.palaceScores.length),
    );
    expect(Array.isArray(zw.structuredPatterns)).toBe(true);

    const bazi = callSovanaTool('compile_bazi_chart', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
    }) as { bazi: { dayMasterStemVi: string; dieuHau: { summaryVi: string } } };
    expect(bazi.bazi.dayMasterStemVi.length).toBeGreaterThan(0);
    expect(bazi.bazi.dieuHau.summaryVi.length).toBeGreaterThan(0);

    const iching = callSovanaTool('cast_iching_hexagram', {
      nowMs: Date.UTC(2026, 10, 26, 9, 0, 0),
      lines: [7, 8, 9, 7, 6, 8],
    }) as { divination: { liuyao: { primaryHexagram: { nameVi: string }; movingLines: number[] } } };
    expect(iching.divination.liuyao.primaryHexagram.nameVi.length).toBeGreaterThan(0);
    expect(iching.divination.liuyao.movingLines).toEqual([3, 5]);

    const hopban = callSovanaTool('compare_charts_hopban', {
      personA: { label: 'A', year: 1992, month: 3, day: 9, hour: 10, gender: 'male', location: 'Hà Nội' },
      personB: { label: 'B', year: 1994, month: 9, day: 21, hour: 16, gender: 'female', location: 'Đà Nẵng' },
      targetYear: 2026,
    }) as {
      sha256: string;
      mode?: string;
      activeEvaluation?: unknown;
      report: {
        honNhan: { totalScore: number; pillars: unknown[] };
        hopTac: { totalScore: number; pillars: unknown[] };
        chaMeConCai: { mode: string; totalScore: number; pillars: unknown[] };
      };
    };
    expect(hopban.sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(hopban.mode).toBeUndefined();
    expect(hopban.activeEvaluation).toBeUndefined();
    expect(hopban.report.honNhan.totalScore).toBeGreaterThanOrEqual(15);
    expect(hopban.report.hopTac.totalScore).toBeGreaterThanOrEqual(15);
    expect(hopban.report.chaMeConCai.mode).toBe('CHA_ME_CON_CAI');
    expect(hopban.report.chaMeConCai.totalScore).toBeGreaterThanOrEqual(15);
    expect(hopban.report.chaMeConCai.totalScore).toBeLessThanOrEqual(99);
    expect(hopban.report.chaMeConCai.pillars).toHaveLength(5);

    // Explicit mode: CHA_ME_CON_CAI & ALL
    const hopbanParentChild = callSovanaTool('compare_charts_hopban', {
      personA: { label: 'Phụ Huynh', year: 1978, month: 5, day: 12, hour: 8, gender: 'male', location: 'Hà Nội' },
      personB: { label: 'Con', year: 2006, month: 9, day: 19, hour: 15, gender: 'female', location: 'Hà Nội' },
      mode: 'CHA_ME_CON_CAI',
      targetYear: 2026,
    }) as {
      sha256: string;
      mode: string;
      activeEvaluation: { mode: string; totalScore: number; pillars: unknown[] };
      report: { chaMeConCai: { mode: string; totalScore: number; pillars: unknown[] } };
    };
    expect(hopbanParentChild.sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(hopbanParentChild.mode).toBe('CHA_ME_CON_CAI');
    expect(hopbanParentChild.activeEvaluation).toEqual(hopbanParentChild.report.chaMeConCai);
    expect(hopbanParentChild.activeEvaluation.pillars).toHaveLength(5);

    const hopbanAll = callSovanaTool('compare_charts_hopban', {
      personA: { label: 'Phụ Huynh', year: 1978, month: 5, day: 12, hour: 8, gender: 'male', location: 'Hà Nội' },
      personB: { label: 'Con', year: 2006, month: 9, day: 19, hour: 15, gender: 'female', location: 'Hà Nội' },
      mode: 'ALL',
      targetYear: 2026,
    }) as {
      sha256: string;
      mode: string;
      activeEvaluation?: unknown;
      report: { honNhan: unknown; hopTac: unknown; chaMeConCai: unknown };
    };
    expect(hopbanAll.sha256).toBe(hopbanParentChild.sha256);
    expect(hopbanAll.mode).toBe('ALL');
    expect(hopbanAll.activeEvaluation).toBeUndefined();

    const hopbanMarriage = callSovanaTool('compare_charts_hopban', {
      personA: { label: 'Phụ Huynh', year: 1978, month: 5, day: 12, hour: 8, gender: 'male', location: 'Hà Nội' },
      personB: { label: 'Con', year: 2006, month: 9, day: 19, hour: 15, gender: 'female', location: 'Hà Nội' },
      mode: 'HON_NHAN',
      targetYear: 2026,
    }) as {
      sha256: string;
      mode: string;
      activeEvaluation: unknown;
      report: { honNhan: unknown };
    };
    expect(hopbanMarriage.sha256).toBe(hopbanParentChild.sha256);
    expect(hopbanMarriage.mode).toBe('HON_NHAN');
    expect(hopbanMarriage.activeEvaluation).toEqual(hopbanMarriage.report.honNhan);

    const hopbanBusiness = callSovanaTool('compare_charts_hopban', {
      personA: { label: 'Phụ Huynh', year: 1978, month: 5, day: 12, hour: 8, gender: 'male', location: 'Hà Nội' },
      personB: { label: 'Con', year: 2006, month: 9, day: 19, hour: 15, gender: 'female', location: 'Hà Nội' },
      mode: 'HOP_TAC',
      targetYear: 2026,
    }) as {
      sha256: string;
      mode: string;
      activeEvaluation: unknown;
      report: { hopTac: unknown };
    };
    expect(hopbanBusiness.sha256).toBe(hopbanParentChild.sha256);
    expect(hopbanBusiness.mode).toBe('HOP_TAC');
    expect(hopbanBusiness.activeEvaluation).toEqual(hopbanBusiness.report.hopTac);

    expect(() =>
      callSovanaTool('compare_charts_hopban', {
        personA: { year: 1978, month: 4, day: 15, hour: 9, gender: 'male' },
        personB: { year: 1978, month: 4, day: 15, hour: 9, gender: 'male' },
        mode: Object.create(null),
      }),
    ).toThrow(/^Invalid mode: object \(expected HON_NHAN, HOP_TAC, CHA_ME_CON_CAI, or ALL\)$/);

    // Bắc Phái Phi Tinh & silo="all" + nhamVariant + inquiry day/hour layers
    const bpRes = callSovanaTool('compile_ziwei_chart', {
      year: 1992,
      month: 6,
      day: 15,
      hour: 10,
      gender: 'female',
      location: 'Hà Nội',
      silo: 'all',
      targetYear: 2026,
      nhamVariant: 'luong-tu-phu-vu',
      inquiryDayStemIndex: 2,
      inquiryHourBranch: 4,
    }) as {
      ziwei: { namPhai: unknown; toanThu: unknown; bacPhaiPhiTinh: { silo: string } };
      palaceScores: unknown[];
      overallPalaceScore: number;
      multiLayerSihua: {
        silo: string;
        nhamVariant: string;
        phiCungMatrix: unknown[][][];
        luuThoiSihua: { hourBranch: number };
      };
      phiTinhSummary: {
        silo: string;
        laiNhanCung: { primaryPalaceName: string; summaryVi: string };
        tuHoaPalaces: unknown[];
        xungMenhFlights: string[];
        nhapKhoFlights: unknown[];
      };
    };
    expect(bpRes.ziwei.bacPhaiPhiTinh.silo).toBe('bac-phai-phi-tinh');
    expect(bpRes.palaceScores).toHaveLength(12);
    expect(bpRes.overallPalaceScore).toBeGreaterThanOrEqual(25);
    expect(bpRes.overallPalaceScore).toBeLessThanOrEqual(98);
    expect(bpRes.multiLayerSihua.silo).toBe('bac-phai-phi-tinh');
    expect(bpRes.multiLayerSihua.nhamVariant).toBe('luong-tu-phu-vu');
    expect(bpRes.multiLayerSihua.phiCungMatrix.flat(2)).toHaveLength(48);
    expect(bpRes.multiLayerSihua.luuThoiSihua.hourBranch).toBe(4);
    expect(bpRes.phiTinhSummary.silo).toBe('bac-phai-phi-tinh');
    expect(bpRes.phiTinhSummary.laiNhanCung.summaryVi).toContain('Lai Nhân Cung');

    const bpHopban = callSovanaTool('compare_charts_hopban', {
      personA: { year: 1992, month: 3, day: 9, hour: 10, gender: 'male', location: 'Hà Nội' },
      personB: { year: 1994, month: 9, day: 21, hour: 16, gender: 'female', location: 'Đà Nẵng' },
      silo: 'bac-phai-phi-tinh',
      targetYear: 2026,
    }) as { report: { silo: string } };
    expect(bpHopban.report.silo).toBe('bac-phai-phi-tinh');

    // V2-M2 tool extensions: includeDinhTapCuc, Bazi targetYear, and I-Ching focusRelative
    const zwDinhTap = callSovanaTool('compile_ziwei_chart', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
      targetYear: 2026,
      includeDinhTapCuc: true,
    }) as {
      palaceScores: Array<{ score: number }>;
      overallPalaceScore: number;
      dinhTapCuc: { targetYear: number; allHits: unknown[] };
    };
    expect(zwDinhTap.palaceScores).toHaveLength(12);
    expect(zwDinhTap.overallPalaceScore).toBe(
      Math.round(
        zwDinhTap.palaceScores.reduce((acc, p) => acc + p.score, 0) / zwDinhTap.palaceScores.length,
      ),
    );
    expect(zwDinhTap.dinhTapCuc.targetYear).toBe(2026);
    expect(Array.isArray(zwDinhTap.dinhTapCuc.allHits)).toBe(true);

    const baziWithTransit = callSovanaTool('compile_bazi_chart', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
      targetYear: 2026,
    }) as {
      bazi: {
        luuNien: { targetYear: number };
        luuNguyet: unknown[];
        dungThanSynthesis: { priorityMode: string };
      };
    };
    expect(baziWithTransit.bazi.luuNien.targetYear).toBe(2026);
    expect(baziWithTransit.bazi.luuNguyet).toHaveLength(12);
    expect(baziWithTransit.bazi.dungThanSynthesis.priorityMode.length).toBeGreaterThan(0);

    const ichingFocused = callSovanaTool('cast_iching_hexagram', {
      nowMs: Date.UTC(2026, 10, 26, 9, 0, 0),
      lines: [7, 8, 9, 7, 6, 8],
      focusRelative: 'Thê Tài',
    }) as {
      divination: {
        liuyao: {
          dungThanAnalysis: { effectiveTargetVi: string; dungThanSource: string };
          hexagramDiagnostics: { primaryStructuralMode: string };
        };
      };
    };
    expect(ichingFocused.divination.liuyao.dungThanAnalysis.effectiveTargetVi).toBe('Thê Tài');
    expect(ichingFocused.divination.liuyao.hexagramDiagnostics.primaryStructuralMode.length).toBeGreaterThan(0);

    // V2-M3: find_auspicious_dates (general single-day golden date + personalized 14-day range)
    const generalDay = callSovanaTool('find_auspicious_dates', {
      startDate: '2026-02-17',
      activity: 'khai-truong',
    }) as {
      sha256: string;
      basis: string;
      personalized: boolean;
      totalDaysEvaluated: number;
      days: Array<{
        truc12: { index: number; nameVi: string };
        tu28: { index: number; nameVi: string };
        hoangDaoDay: boolean;
        hoangDaoGodVi: string;
        hoangDaoHours: Array<{ branchIndex: number }>;
      }>;
    };
    expect(generalDay.sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(generalDay.basis).toBe('SOLAR_TERM_MONTH');
    expect(generalDay.personalized).toBe(false);
    expect(generalDay.totalDaysEvaluated).toBe(1);
    expect(generalDay.days[0]?.truc12).toMatchObject({ index: 8, nameVi: 'Thành' });
    expect(generalDay.days[0]?.tu28).toMatchObject({ index: 12, nameVi: 'Thất' });
    expect(generalDay.days[0]?.hoangDaoDay).toBe(true);
    expect(generalDay.days[0]?.hoangDaoGodVi).toBe('Tư Mệnh');
    expect(generalDay.days[0]?.hoangDaoHours.map((h) => h.branchIndex)).toEqual([2, 4, 5, 8, 9, 11]);

    const personalizedRange = callSovanaTool('find_auspicious_dates', {
      startDate: '2026-06-01',
      endDate: '2026-06-14',
      activity: 'khai-truong',
      location: 'Hà Nội',
      topN: 3,
      birth: { year: 1990, month: 6, day: 15, hour: 14, minute: 30, gender: 'male', location: 'Hà Nội' },
    }) as {
      sha256: string;
      personalized: boolean;
      totalDaysEvaluated: number;
      days: Array<{ score: number; clashReasons: string[]; auspiciousReasons: string[]; hoangDaoHours: unknown[] }>;
      topDays: unknown[];
      personalProfile: { natalYearCanChi: string; dungThanElementVi: string };
    };
    expect(personalizedRange.sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(personalizedRange.personalized).toBe(true);
    expect(personalizedRange.totalDaysEvaluated).toBe(14);
    expect(personalizedRange.topDays).toHaveLength(3);
    expect(personalizedRange.personalProfile.natalYearCanChi).toBe('Canh Ngọ');
    expect(personalizedRange.personalProfile.dungThanElementVi.length).toBeGreaterThan(0);
    expect(personalizedRange.days.every((d) => d.hoangDaoHours.length === 6)).toBe(true);
    expect(personalizedRange.days.some((d) => d.clashReasons.length > 0)).toBe(true);
    expect(personalizedRange.days.some((d) => d.auspiciousReasons.length > 0)).toBe(true);
  });

  it('returns MCP isError=true on invalid tool inputs instead of crashing', () => {
    const res = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 99,
      method: 'tools/call',
      params: { name: 'compile_bazi_chart', arguments: { year: 1800, month: 1, day: 1, hour: 12, gender: 'male' } },
    });
    const payload = res?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(payload.isError).toBe(true);
    expect(payload.content[0]?.text).toContain('[1900, 2100]');

    const badHourRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 100,
      method: 'tools/call',
      params: {
        name: 'compile_ziwei_chart',
        arguments: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female', inquiryHourBranch: 4 },
      },
    });
    const badHourPayload = badHourRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(badHourPayload.isError).toBe(true);
    expect(badHourPayload.content[0]?.text).toContain('inquiryDayStemIndex');

    const badCases: Array<{ name: string; arguments: Record<string, unknown> }> = [
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 2, day: 31, hour: 12 } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 2, day: 29, hour: 10 } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 2, day: 31, hour: 12, gender: 'male' } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 2, day: 29, hour: 10, gender: 'female' } },
      { name: 'compile_bazi_chart', arguments: { year: 1990, month: 4, day: 31, hour: 12, gender: 'male' } },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 2, day: 31, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
        },
      },
      { name: 'compile_ziwei_chart', arguments: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female', inquiryDayStemIndex: 1.5 } },
      { name: 'compile_ziwei_chart', arguments: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female', inquiryDayStemIndex: '2abc' } },
      { name: 'compile_ziwei_chart', arguments: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female', inquiryDayStemIndex: '' } },
      { name: 'compile_ziwei_chart', arguments: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female', inquiryDayStemIndex: true } },
      // Explicit null on optional integer/array/enum/string/boolean fields must return isError: true
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, minute: null, gender: 'male' } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', targetYear: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', inquiryDayStemIndex: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', inquiryDayStemIndex: 2, inquiryHourBranch: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', silo: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', gengVariant: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', nhamVariant: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', calendarMode: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', location: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', includePatterns: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', includeMultiLayerSihua: null } },
      { name: 'compile_bazi_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, minute: null, gender: 'male' } },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, minute: null, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          targetYear: null,
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          silo: null,
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          mode: 'INVALID_MODE',
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          mode: null,
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          mode: '',
        },
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          mode: 123,
        },
      },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, hour: null, minute: null, second: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, hour: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, second: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: null, year: 1990, month: 6, day: 15 } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, leapMonthPolicy: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, lateZiPolicy: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: null } },
      { name: 'cast_iching_hexagram', arguments: { nowMs: null } },
      { name: 'cast_iching_hexagram', arguments: { nowMs: 1700000000000, lines: null } },
      // WGS-84 finite bounds validation in resolve_vietnam_location
      { name: 'resolve_vietnam_location', arguments: { lat: Number.POSITIVE_INFINITY, lon: 105.8 } },
      { name: 'resolve_vietnam_location', arguments: { lat: Number.NaN, lon: 105.8 } },
      { name: 'resolve_vietnam_location', arguments: { lat: 999, lon: 105.8 } },
      { name: 'resolve_vietnam_location', arguments: { lat: -91, lon: 105.8 } },
      { name: 'resolve_vietnam_location', arguments: { lat: 21, lon: 181 } },
      { name: 'resolve_vietnam_location', arguments: { lat: null, lon: 105.8 } },
      { name: 'resolve_vietnam_location', arguments: { lat: 21.0285 } },
      { name: 'resolve_vietnam_location', arguments: { query: 'Hà Nội', lat: null } },
      { name: 'resolve_vietnam_location', arguments: { query: '', lat: 21, lon: 105 } },
      { name: 'resolve_vietnam_location', arguments: { query: '   ', lat: 21, lon: 105 } },
      // Cross-mode optional fields on convert_vietnam_calendar must always be validated
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, isLeapMonth: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'solar_to_lunar', year: 1990, month: 6, day: 15, isLeapMonth: 'invalid' } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, hour: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, minute: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, second: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, leapMonthPolicy: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, lateZiPolicy: null } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, hour: '2abc' } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, leapMonthPolicy: 'bogus' } },
      { name: 'convert_vietnam_calendar', arguments: { mode: 'lunar_to_solar', year: 1985, month: 2, day: 1, isLeapMonth: true, lateZiPolicy: 'bogus' } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', includeDinhTapCuc: null } },
      { name: 'compile_ziwei_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', targetYear: '2026' } },
      { name: 'compile_bazi_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', targetYear: null } },
      { name: 'compile_bazi_chart', arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', targetYear: '2026' } },
      { name: 'compile_bazi_chart', arguments: { year: '1990', month: 6, day: 15, hour: 12, gender: 'male' } },
      { name: 'cast_iching_hexagram', arguments: { nowMs: '1700000000000' } },
      { name: 'cast_iching_hexagram', arguments: { nowMs: 1700000000000, focusRelative: null } },
      { name: 'cast_iching_hexagram', arguments: { nowMs: 1700000000000, focusRelative: 'bogus' } },
      // V2-M3 find_auspicious_dates negative validation cases
      { name: 'find_auspicious_dates', arguments: {} },
      { name: 'find_auspicious_dates', arguments: { startDate: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-02-30' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-14', endDate: '2026-06-01' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-01-01', endDate: '2026-04-04' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', endDate: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', activity: 'khai\u0000truong' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', activity: 'unknown-activity' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', activity: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', calendarMode: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', location: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', topN: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', topN: 0 } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', topN: 32 } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', birth: null } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', birth: [] } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', birth: { year: 1800, month: 1, day: 1, hour: 12, gender: 'male' } } },
      // V2-M3a control-character rejection across location, query, endDate, and birth.location
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', location: 'Hà Nội\n' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', location: 'Hà\rNội' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', location: 'Hà\tNội' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', location: 'Hà\u0000Nội' } },
      { name: 'find_auspicious_dates', arguments: { startDate: '2026-06-01', endDate: '2026-06-02\n' } },
      {
        name: 'find_auspicious_dates',
        arguments: {
          startDate: '2026-06-01',
          birth: { year: 1990, month: 6, day: 15, hour: 14, gender: 'male', location: 'Hà Nội\n' },
        },
      },
      { name: 'resolve_vietnam_location', arguments: { query: 'Hà Nội\n' } },
    ];
    badCases.forEach((tc, idx) => {
      const r = handleJsonRpcRequest({
        jsonrpc: '2.0',
        id: 200 + idx,
        method: 'tools/call',
        params: tc,
      });
      const p = r?.result as { isError: boolean; content: Array<{ text: string }> };
      expect(p.isError, `Expected isError=true for case #${idx} (${tc.name}): ${JSON.stringify(tc.arguments)}`).toBe(true);
    });

    // Non-object tools/call params.arguments (null, array, primitive) must return JSON-RPC -32602
    for (const [idx, badArgs] of ([null, [], 'bogus'] as const).entries()) {
      const r = handleJsonRpcRequest({
        jsonrpc: '2.0',
        id: 400 + idx,
        method: 'tools/call',
        params: { name: 'resolve_vietnam_location', arguments: badArgs as unknown as Record<string, unknown> },
      });
      expect(r?.result).toBeUndefined();
      expect(r?.error?.code).toBe(-32602);
      expect(r?.error?.message).toContain('arguments must be an object');
    }

    // Omitting params.arguments entirely on cast_iching_hexagram still succeeds
    const omittedArgsCall = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 450,
      method: 'tools/call',
      params: { name: 'cast_iching_hexagram' },
    });
    expect((omittedArgsCall?.result as { isError: boolean }).isError).toBe(false);

    // Valid WGS-84 coordinate lookups still succeed cleanly
    const validCoord = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 300,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: { lat: 21.0285, lon: 105.8542 } },
    });
    expect((validCoord?.result as { isError: boolean }).isError).toBe(false);
  });

  it('speaks valid newline-delimited JSON-RPC 2.0 over real stdio subprocess', async () => {
    const child = spawn(process.execPath, [CLI_PATH], { stdio: ['pipe', 'pipe', 'pipe'] });
    const lines: string[] = [];
    let stderrText = '';
    child.stderr.on('data', (c) => {
      stderrText += String(c);
    });

    const received = new Promise<void>((resolveDone, rejectDone) => {
      let buf = '';
      child.stdout.on('data', (chunk) => {
        buf += String(chunk);
        const parts = buf.split('\n');
        buf = parts.pop() ?? '';
        for (const p of parts) {
          if (p.trim()) lines.push(p.trim());
        }
        if (lines.length >= 2) {
          resolveDone();
        }
      });
      child.on('error', rejectDone);
      setTimeout(() => rejectDone(new Error(`Timed out waiting for stdio MCP replies (got ${lines.length})`)), 8000);
    });

    child.stdin.write(
      `${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-03-26' } })}\n`,
    );
    child.stdin.write(
      `${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`,
    );
    child.stdin.write(
      `${JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'resolve_vietnam_location', arguments: { query: 'Hà Nội' } } })}\n`,
    );
    child.stdin.end();

    await received;
    child.kill();

    expect(stderrText).toBe('');
    expect(lines).toHaveLength(2);
    const initReply = JSON.parse(lines[0]!) as { id: number; result: { serverInfo: { name: string } } };
    const callReply = JSON.parse(lines[1]!) as { id: number; result: { isError: boolean; structuredContent: { resolved: { province63Code: string } } } };
    expect(initReply.id).toBe(1);
    expect(initReply.result.serverInfo.name).toBe('sovana-mcp');
    expect(callReply.id).toBe(2);
    expect(callReply.result.isError).toBe(false);
    expect(callReply.result.structuredContent.resolved.province63Code).toBe('01');
  });
});
