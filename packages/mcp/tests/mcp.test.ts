import { spawn } from 'node:child_process';
import {
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { normalizeBirthTemporal } from 'sovana-geo-time';
import { compileChartIR } from 'sovana-kernel';
import { PUBLIC_RECTIFICATION_QUESTIONS, evalChartPredicate } from 'sovana-solver';
import {
  MAX_DOSSIER_BYTES,
  MCP_SERVER_NAME,
  MCP_SERVER_VERSION,
  SOVANA_MCP_TOOLS,
  callSovanaTool,
  handleJsonRpcRequest,
  runContextSync,
  runContextSyncCli,
  scrubSensitiveText,
} from '../src/index.js';

const __dirname = dirname(fileURLToPath(import.meta.url));
const CLI_PATH = resolve(__dirname, '../dist/cli.js');

describe('sovana-mcp — Zero-Dependency Deterministic MCP Server', () => {
  it('exposes all 10 tools with valid JSON schemas and annotations via MCP JSON-RPC', () => {
    const init = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: { protocolVersion: '2025-03-26', clientInfo: { name: 'vitest', version: '1.0' } },
    });
    expect(init?.error).toBeUndefined();
    const initRes = init?.result as {
      serverInfo: { name: string; version: string };
      protocolVersion: string;
    };
    expect(initRes.serverInfo.name).toBe(MCP_SERVER_NAME);
    expect(initRes.serverInfo.version).toBe(MCP_SERVER_VERSION);
    expect(initRes.serverInfo.version).toBe('0.6.0');
    expect(initRes.protocolVersion).toBe('2025-03-26');

    // Notifications return null (no response emitted)
    expect(
      handleJsonRpcRequest({ jsonrpc: '2.0', method: 'notifications/initialized' }),
    ).toBeNull();

    const list = handleJsonRpcRequest({ jsonrpc: '2.0', id: 2, method: 'tools/list' });
    const tools = (list?.result as { tools: typeof SOVANA_MCP_TOOLS }).tools;
    expect(tools).toHaveLength(16);
    expect(tools.map((t) => t.name)).toEqual([
      'resolve_vietnam_location',
      'convert_vietnam_calendar',
      'compile_ziwei_chart',
      'compile_bazi_chart',
      'cast_iching_hexagram',
      'compare_charts_hopban',
      'find_auspicious_dates',
      'sweep_past_years',
      'rectify_birth_hour',
      'manage_dossier',
      'cast_western_natal',
      'compute_transits',
      'compute_synastry',
      'compute_profections',
      'compile_jyotish_chart',
      'cast_qimen_chart',
    ]);
    for (const tool of tools) {
      if (tool.name === 'manage_dossier') {
        expect(tool.annotations).toEqual({
          readOnlyHint: false,
          destructiveHint: true,
          idempotentHint: false,
          openWorldHint: false,
        });
      } else {
        expect(tool.annotations).toEqual({
          readOnlyHint: true,
          destructiveHint: false,
          idempotentHint: true,
          openWorldHint: false,
        });
      }
    }
    const ziweiTool = tools.find((t) => t.name === 'compile_ziwei_chart');
    expect(ziweiTool?.description).toContain('Toàn Thư (105 natal stars)');
    expect(ziweiTool?.description).toContain('Bắc Phái Phi Tinh Tứ Hóa (104 natal stars)');
    expect(ziweiTool?.description).not.toContain('Toàn Thư (104 natal stars)');

    // Schema completeness & strictness checks across tools
    for (const tool of tools) {
      expect(tool.inputSchema.type).toBe('object');
      expect(tool.inputSchema.additionalProperties).toBe(false);
    }
    const locProps = tools.find((t) => t.name === 'resolve_vietnam_location')?.inputSchema
      .properties as Record<string, Record<string, unknown>>;
    expect(locProps.lat).toMatchObject({ minimum: -90, maximum: 90 });
    expect(locProps.lon).toMatchObject({ minimum: -180, maximum: 180 });
    const hopbanProps = tools.find((t) => t.name === 'compare_charts_hopban')?.inputSchema
      .properties as Record<string, Record<string, unknown>>;
    expect(hopbanProps.personA?.additionalProperties).toBe(false);
    expect(hopbanProps.personB?.additionalProperties).toBe(false);
    const dossierProps = tools.find((t) => t.name === 'manage_dossier')?.inputSchema
      .properties as Record<string, Record<string, unknown>>;
    expect(dossierProps.slug?.pattern).toBe('^[a-z0-9][a-z0-9_-]{0,47}$');
    expect(dossierProps.chartSha256?.pattern).toBe('^[0-9a-f]{64}$');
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

    // Null-prototype objects (Object.create(null)) must never throw TypeError: Cannot convert object to primitive value
    const nullProto = Object.create(null) as Record<string, unknown>;
    const nullProtoCases: Array<{ name: string; arguments: Record<string, unknown>; expectedSubstr: string }> = [
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          silo: nullProto,
        },
        expectedSubstr: 'Invalid silo: object',
      },
      {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male' },
          personB: { year: 1992, month: 6, day: 15, hour: 10, gender: 'female' },
          mode: nullProto,
        },
        expectedSubstr: 'Invalid mode: object',
      },
      {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', silo: nullProto },
        expectedSubstr: 'Invalid silo: object',
      },
      {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: nullProto },
        expectedSubstr: 'Field \'gender\' must be "male" or "female", got object',
      },
      {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', gengVariant: nullProto },
        expectedSubstr: 'Invalid gengVariant: object',
      },
      {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', nhamVariant: nullProto },
        expectedSubstr: 'Invalid nhamVariant: object',
      },
      {
        name: 'convert_vietnam_calendar',
        arguments: { mode: nullProto, year: 1990, month: 6, day: 15 },
        expectedSubstr: 'Invalid conversion mode: object',
      },
      {
        name: 'cast_iching_hexagram',
        arguments: { nowMs: 1700000000000, focusRelative: nullProto },
        expectedSubstr: 'Invalid focusRelative: object',
      },
      {
        name: 'cast_iching_hexagram',
        arguments: { nowMs: 1700000000000, lines: [nullProto, 7, 8, 7, 8, 7] },
        expectedSubstr: 'Invalid coin line value: object',
      },
    ];
    nullProtoCases.forEach((tc, idx) => {
      const r = handleJsonRpcRequest({
        jsonrpc: '2.0',
        id: 350 + idx,
        method: 'tools/call',
        params: { name: tc.name, arguments: tc.arguments },
      });
      const p = r?.result as { isError: boolean; content: Array<{ text: string }> };
      expect(p.isError).toBe(true);
      expect(p.content[0]?.text).toContain(tc.expectedSubstr);
      expect(p.content[0]?.text).not.toContain('Cannot convert object to primitive value');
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

  it('safely handles throwing Proxy traps, hostile Error subclasses, sparse lines arrays, and oversized invalid enum strings', () => {
    const proxyNullProto = new Proxy(
      {},
      {
        get() {
          throw Object.create(null);
        },
      },
    );

    // 1. All 4 exact throwing-Proxy tool-call repros return clean MCP isError: true without uncaught TypeError
    const getterThrowLines = [6, 7, 8, 9, 6, 7];
    Object.defineProperty(getterThrowLines, 2, {
      get() {
        throw Object.create(null);
      },
    });
    const proxyToolCases: Array<{ id: number; name: string; arguments: Record<string, unknown> }> = [
      {
        id: 501,
        name: 'compare_charts_hopban',
        arguments: {
          personA: proxyNullProto,
          personB: { year: 1990, month: 5, day: 15, hour: 10, gender: 'male' },
        },
      },
      {
        id: 502,
        name: 'find_auspicious_dates',
        arguments: { startDate: '2026-05-01', birth: proxyNullProto },
      },
      {
        id: 503,
        name: 'resolve_vietnam_location',
        arguments: proxyNullProto as Record<string, unknown>,
      },
      {
        id: 504,
        name: 'cast_iching_hexagram',
        arguments: { nowMs: 1700000000000, lines: getterThrowLines },
      },
    ];
    for (const tc of proxyToolCases) {
      const r = handleJsonRpcRequest({
        jsonrpc: '2.0',
        id: tc.id,
        method: 'tools/call',
        params: { name: tc.name, arguments: tc.arguments },
      });
      expect(r?.id).toBe(tc.id);
      const p = r?.result as { isError: boolean; content: Array<{ text: string }> };
      expect(p.isError).toBe(true);
      expect(p.content[0]?.text).toContain(`Error executing ${tc.name}: Non-Error exception (object)`);
      expect(p.content[0]?.text).not.toContain('Cannot convert object to primitive value');
    }

    // 2. Hostile Error whose .message getter throws + throwing getPrototypeOf Proxy + Proxy throwing Symbol / huge string
    const hostileErr = new Error('ignored');
    Object.defineProperty(hostileErr, 'message', {
      get() {
        throw Object.create(null);
      },
    });
    const proxyHostileError = new Proxy(
      {},
      {
        get() {
          throw hostileErr;
        },
      },
    );
    const hostileErrRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 505,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: proxyHostileError as Record<string, unknown> },
    });
    const hostileErrPayload = hostileErrRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(hostileErrPayload.isError).toBe(true);
    expect(hostileErrPayload.content[0]?.text).toContain('Error (unreadable message)');

    const hostileProtoObj = new Proxy(
      {},
      {
        getPrototypeOf() {
          throw Object.create(null);
        },
      },
    );
    const proxyHostileProto = new Proxy(
      {},
      {
        get() {
          throw hostileProtoObj;
        },
      },
    );
    const hostileProtoRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 509,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: proxyHostileProto as Record<string, unknown> },
    });
    const hostileProtoPayload = hostileProtoRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(hostileProtoPayload.isError).toBe(true);
    expect(hostileProtoPayload.content[0]?.text).toContain('Non-Error exception (object)');

    const proxySymbol = new Proxy(
      {},
      {
        get() {
          throw Symbol('hostile');
        },
      },
    );
    const symRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 506,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: proxySymbol as Record<string, unknown> },
    });
    const symPayload = symRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(symPayload.isError).toBe(true);
    expect(symPayload.content[0]?.text).toContain('Non-Error exception (symbol)');

    const proxyHugeString = new Proxy(
      {},
      {
        get() {
          throw 'Z'.repeat(50_000);
        },
      },
    );
    const hugeStrThrowRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 507,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: proxyHugeString as Record<string, unknown> },
    });
    const hugeStrThrowPayload = hugeStrThrowRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(hugeStrThrowPayload.isError).toBe(true);
    expect(hugeStrThrowPayload.content[0]?.text.length).toBeLessThanOrEqual(320);

    // 3. Top-level raw throwing Proxy (getOwnPropertyDescriptor / get) & params: proxyNullProto -> clean JSON-RPC -32600
    const rawDescProxy = new Proxy(
      {},
      {
        getOwnPropertyDescriptor() {
          throw new Error('boom-proxy-desc');
        },
      },
    );
    const rawDescRes = handleJsonRpcRequest(rawDescProxy);
    expect(rawDescRes?.error?.code).toBe(-32600);
    expect(rawDescRes?.error?.message).toContain('boom-proxy-desc');

    const rawNullProtoRes = handleJsonRpcRequest(proxyNullProto);
    expect(rawNullProtoRes?.error?.code).toBe(-32600);
    expect(rawNullProtoRes?.error?.message).toContain('Non-Error exception (object)');

    const paramsProxyRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 508,
      method: 'tools/call',
      params: proxyNullProto as Record<string, unknown>,
    });
    expect(paramsProxyRes?.id).toBe(508);
    expect(paramsProxyRes?.error?.code).toBe(-32600);
    expect(paramsProxyRes?.error?.message).toContain('Non-Error exception (object)');

    // 4. Sparse arrays for cast_iching_hexagram lines must be rejected directly at the MCP boundary
    const sparseAll = new Array(6);
    // eslint-disable-next-line no-sparse-arrays
    const sparseHole = [6, , 7, 8, 9, 6];
    for (const [idx, sparseLines] of [sparseAll, sparseHole].entries()) {
      const r = handleJsonRpcRequest({
        jsonrpc: '2.0',
        id: 520 + idx,
        method: 'tools/call',
        params: {
          name: 'cast_iching_hexagram',
          arguments: { nowMs: 1700000000000, lines: sparseLines },
        },
      });
      const p = r?.result as { isError: boolean; content: Array<{ text: string }> };
      expect(p.isError).toBe(true);
      expect(p.content[0]?.text).toContain('Invalid coin line value: undefined (expected 6, 7, 8, or 9)');
    }

    // 5. Oversized invalid enum string (200,000 chars) must be capped in reflected error message (<= 256 chars)
    const oversizedSilo = 'A'.repeat(200_000);
    const siloRes = handleJsonRpcRequest({
      jsonrpc: '2.0',
      id: 530,
      method: 'tools/call',
      params: {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 12, gender: 'male', silo: oversizedSilo },
      },
    });
    const siloPayload = siloRes?.result as { isError: boolean; content: Array<{ text: string }> };
    expect(siloPayload.isError).toBe(true);
    const siloErrText = siloPayload.content[0]?.text ?? '';
    expect(siloErrText.length).toBeLessThanOrEqual(256);
    expect(siloErrText).toContain(`Invalid silo: ${'A'.repeat(125)}...`);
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

  it('sweeps 1..15 years deterministically via sweep_past_years across silos and rejects invalid ranges', () => {
    const swRange = callSovanaTool('sweep_past_years', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
      silo: 'nam-phai',
      fromYear: 2022,
      toYear: 2026,
    }) as {
      chartSha256: string;
      sweepSha256: string;
      silo: string;
      natalMenhBranch: number;
      natalMenhBranchVi: string;
      years: Array<{
        year: number;
        nominalAge: number;
        yearCanChiVi: string;
        activeDaiHanPalace: {
          branchIndex: number;
          branchVi: string;
          palaceName: string;
          startAge: number;
          endAge: number;
        } | null;
        luuNienPalace: { branchIndex: number; palaceName: string };
        tieuHanPalace: { branchIndex: number; palaceName: string };
        luuNienSihua: Array<{ transform: string; starName: string; palaceName: string }>;
        topAnnualShifts: Array<{ palaceName: string; annualDelta: number; natalScore: number; annualScore: number }>;
        activeDinhTapHits: unknown[];
      }>;
    };

    expect(swRange.chartSha256).toMatch(/^[0-9a-f]{64}$/);
    expect(swRange.sweepSha256).toMatch(/^[0-9a-f]{64}$/);
    expect(swRange.silo).toBe('nam-phai');
    expect(swRange.natalMenhBranch).toBeGreaterThanOrEqual(0);
    expect(swRange.natalMenhBranch).toBeLessThanOrEqual(11);
    expect(swRange.years).toHaveLength(5);
    expect(swRange.years.map((y) => y.year)).toEqual([2022, 2023, 2024, 2025, 2026]);
    for (const row of swRange.years) {
      expect(row.nominalAge).toBeGreaterThan(30);
      expect(row.yearCanChiVi.length).toBeGreaterThan(2);
      expect(row.activeDaiHanPalace).not.toBeNull();
      expect(row.luuNienPalace.palaceName.length).toBeGreaterThan(0);
      expect(row.tieuHanPalace.palaceName.length).toBeGreaterThan(0);
      expect(row.luuNienSihua).toHaveLength(4);
      for (const sh of row.topAnnualShifts) {
        expect(Math.abs(sh.annualDelta)).toBeGreaterThanOrEqual(2);
      }
    }

    // Explicit years[] (deduped & sorted) produces identical sweepSha256 for matching years
    const swExplicit = callSovanaTool('sweep_past_years', {
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 30,
      gender: 'male',
      location: 'Hà Nội',
      silo: 'bac-phai-phi-tinh',
      years: [2025, 2023, 2025],
    }) as { chartSha256: string; sweepSha256: string; silo: string; years: Array<{ year: number }> };
    expect(swExplicit.silo).toBe('bac-phai-phi-tinh');
    expect(swExplicit.years.map((y) => y.year)).toEqual([2023, 2025]);
    expect(swExplicit.sweepSha256).toMatch(/^[0-9a-f]{64}$/);

    // Invalid range checks
    expect(() =>
      callSovanaTool('sweep_past_years', {
        year: 1990,
        month: 6,
        day: 15,
        hour: 14,
        gender: 'male',
        fromYear: 2010,
        toYear: 2026,
      }),
    ).toThrow(/maximum span of 15/i);
    expect(() =>
      callSovanaTool('sweep_past_years', {
        year: 1990,
        month: 6,
        day: 15,
        hour: 14,
        gender: 'male',
        years: [2024],
        fromYear: 2024,
        toYear: 2025,
      }),
    ).toThrow(/not both/i);
    expect(() =>
      callSovanaTool('sweep_past_years', {
        year: 1990,
        month: 6,
        day: 15,
        hour: 14,
        gender: 'male',
      }),
    ).toThrow(/Provide either/i);
  });

  it('converges 12-candidate Bayesian rectification via rectify_birth_hour across VN_HISTORICAL timezones', () => {
    // 1. Pre-1975 Saigon UTC+8 initialization check across all 12 branches
    const initSg = callSovanaTool('rectify_birth_hour', {
      mode: 'init',
      year: 1968,
      month: 5,
      day: 15,
      gender: 'female',
      location: 'Sài Gòn',
      calendarMode: 'VN_HISTORICAL',
      certaintyMode: 'UNKNOWN',
      age: 40,
    }) as {
      status: string;
      lockedShichenBranch: number | null;
      entropyMillibits: number;
      candidates: Array<{ shichenBranch: number; probMicro: number }>;
      nextQuestion: { id: string; options: Array<{ id: string }> } | null;
      sha256: string;
    };
    expect(initSg.status).toBe('COLLECTING');
    expect(initSg.lockedShichenBranch).toBeNull();
    expect(initSg.candidates).toHaveLength(12);
    expect(new Set(initSg.candidates.map((c) => c.shichenBranch)).size).toBe(12);
    expect(initSg.candidates.reduce((acc, c) => acc + c.probMicro, 0)).toBe(1_000_000);
    expect(initSg.nextQuestion?.id).toBeTruthy();
    expect(initSg.sha256).toMatch(/^[0-9a-f]{64}$/);

    // 2. Full convergence simulation for ground-truth hour 14:00 (Mùi, shichenBranch = 7) in Hà Nội
    const trueTemporal = normalizeBirthTemporal({
      year: 1990,
      month: 6,
      day: 15,
      hour: 14,
      minute: 0,
      second: 0,
      location: 'Hà Nội',
      calendarMode: 'VN_HISTORICAL',
    });
    const trueBranch = trueTemporal.trueSolarTime.shichenBranch;
    const trueChart = compileChartIR({ temporal: trueTemporal, gender: 'male' });

    const accumulated: Array<{ questionId: string; answer: string }> = [];
    let current = callSovanaTool('rectify_birth_hour', {
      mode: 'init',
      year: 1990,
      month: 6,
      day: 15,
      gender: 'male',
      location: 'Hà Nội',
      certaintyMode: 'UNKNOWN',
      age: 35,
    }) as {
      status: string;
      lockedShichenBranch: number | null;
      nextQuestion: { id: string; options: Array<{ id: string }> } | null;
      candidates: Array<{ shichenBranch: number; probMicro: number }>;
    };

    for (let stepIdx = 0; stepIdx < 6 && current.status === 'COLLECTING'; stepIdx++) {
      const qMeta = PUBLIC_RECTIFICATION_QUESTIONS.find((q) => q.id === current.nextQuestion!.id)!;
      let chosenOptId: string | null = null;
      const preds = qMeta.chartPredicates ?? null;
      if (preds) {
        for (const opt of qMeta.options) {
          const pred = preds[opt.id];
          if (pred && pred.op !== 'otherwise' && evalChartPredicate(pred, trueChart)) {
            chosenOptId = opt.id;
            break;
          }
        }
        if (!chosenOptId) {
          for (const opt of qMeta.options) {
            if (preds[opt.id]?.op === 'otherwise') {
              chosenOptId = opt.id;
              break;
            }
          }
        }
      }
      if (!chosenOptId) {
        const mat = qMeta.likelihoodMatrixMicro as Record<string, readonly number[]>;
        let bestVal = -1;
        for (const opt of qMeta.options) {
          const val = mat[opt.id]?.[trueBranch] ?? 0;
          if (val > bestVal) {
            bestVal = val;
            chosenOptId = opt.id;
          }
        }
      }
      accumulated.push({ questionId: qMeta.id, answer: chosenOptId! });
      current = callSovanaTool('rectify_birth_hour', {
        mode: 'step',
        year: 1990,
        month: 6,
        day: 15,
        gender: 'male',
        location: 'Hà Nội',
        certaintyMode: 'UNKNOWN',
        age: 35,
        answers: accumulated,
      }) as typeof current;
    }

    expect(current.status).toBe('LOCKED');
    expect(current.lockedShichenBranch).toBe(trueBranch);
    expect(current.nextQuestion).toBeNull();

    // 3. Neutral/capped session stops cleanly in INVARIANT_INTERSECTION
    const fallback = callSovanaTool('rectify_birth_hour', {
      mode: 'step',
      year: 1990,
      month: 6,
      day: 15,
      gender: 'male',
      location: 'Hà Nội',
      maxQuestions: 1,
      answers: [{ questionId: initSg.nextQuestion!.id, answer: 'OPT_NA' }],
    }) as { status: string; lockedShichenBranch: number | null; nextQuestion: unknown };
    expect(fallback.status).toBe('INVARIANT_INTERSECTION');
    expect(fallback.lockedShichenBranch).toBeNull();
    expect(fallback.nextQuestion).toBeNull();

    // 4. Rejects invalid answer arguments
    expect(() =>
      callSovanaTool('rectify_birth_hour', {
        mode: 'init',
        year: 1990,
        month: 6,
        day: 15,
        gender: 'male',
        answers: [{ questionId: 'Q-01', answer: 'OPT_NA' }],
      }),
    ).toThrow(/mode="init"/i);
  });

  it('guards manage_dossier behind SOVANA_DOSSIER_DIR, supports full CRUD/calibration, and rejects traversal/symlinks/oversize', () => {
    const prevEnv = process.env.SOVANA_DOSSIER_DIR;
    const tempBase = mkdtempSync(join(tmpdir(), 'sovana-dossier-test-'));
    try {
      // 1. Disabled by default when SOVANA_DOSSIER_DIR is unset
      delete process.env.SOVANA_DOSSIER_DIR;
      const disabledRes = callSovanaTool('manage_dossier', { action: 'list' }) as {
        enabled: boolean;
        message: string;
        optInConfigExample: { mcpServers: { sovana: { env: { SOVANA_DOSSIER_DIR: string } } } };
      };
      expect(disabledRes.enabled).toBe(false);
      expect(disabledRes.message).toContain('SOVANA_DOSSIER_DIR');
      expect(disabledRes.optInConfigExample.mcpServers.sovana.env.SOVANA_DOSSIER_DIR).toBe(
        '~/.sovana/dossiers',
      );
      expect(readdirSync(tempBase)).toHaveLength(0);

      // 2. Enable via explicit temp directory and test full lifecycle
      const dossierDir = join(tempBase, 'dossiers');
      process.env.SOVANA_DOSSIER_DIR = dossierDir;

      const emptyList = callSovanaTool('manage_dossier', { action: 'list' }) as {
        enabled: boolean;
        dossiers: unknown[];
      };
      expect(emptyList.enabled).toBe(true);
      expect(emptyList.dossiers).toEqual([]);

      const saved = callSovanaTool('manage_dossier', {
        action: 'save_profile',
        slug: 'alice_1990',
        displayName: 'Alice',
        relation: 'self',
        careerContext: 'software_engineering',
        birth: {
          year: 1990,
          month: 6,
          day: 15,
          hour: 14,
          minute: 30,
          gender: 'male',
          location: 'Hà Nội',
          calendarMode: 'VN_HISTORICAL',
          silo: 'nam-phai',
        },
      }) as {
        enabled: boolean;
        created: boolean;
        dossier: { chartSha256: string; verifiedEvents: unknown[]; predictions: unknown[] };
      };
      expect(saved.enabled).toBe(true);
      expect(saved.created).toBe(true);
      expect(saved.dossier.chartSha256).toMatch(/^[0-9a-f]{64}$/);

      const evRes = callSovanaTool('manage_dossier', {
        action: 'log_verified_event',
        slug: 'alice_1990',
        event: {
          year: 2024,
          palace: 'Quan Lộc',
          summary: 'Promoted to Staff Engineer',
          matchedStars: ['Hóa Quyền', 'Thiên Khôi'],
          verified: true,
        },
      }) as { verifiedEventsCount: number; event: { id: string } };
      expect(evRes.verifiedEventsCount).toBe(1);

      const predRes = callSovanaTool('manage_dossier', {
        action: 'log_prediction',
        slug: 'alice_1990',
        prediction: {
          id: 'pred-2026-q3',
          targetPeriod: '2026-Q3',
          claim: 'Leadership expansion with travel window',
        },
      }) as { predictionsCount: number; prediction: { id: string; accuracy: string } };
      expect(predRes.predictionsCount).toBe(1);
      expect(predRes.prediction.accuracy).toBe('pending');

      const scoreRes = callSovanaTool('manage_dossier', {
        action: 'score_prediction',
        slug: 'alice_1990',
        predictionId: 'pred-2026-q3',
        outcome: 'Led regional architecture launch in T8',
        accuracy: 'hit',
      }) as {
        prediction: { accuracy: string; outcome: string };
        accuracyStats: { total: number; scored: number; hit: number; partial: number; miss: number; pending: number };
      };
      expect(scoreRes.prediction.accuracy).toBe('hit');
      expect(scoreRes.accuracyStats).toEqual({
        total: 1,
        scored: 1,
        hit: 1,
        partial: 0,
        miss: 0,
        pending: 0,
      });

      const fetched = callSovanaTool('manage_dossier', {
        action: 'get',
        slug: 'alice_1990',
      }) as { found: boolean; dossier: { verifiedEvents: unknown[]; predictions: unknown[] } };
      expect(fetched.found).toBe(true);
      expect(fetched.dossier.verifiedEvents).toHaveLength(1);
      expect(fetched.dossier.predictions).toHaveLength(1);

      // Preserve existing relation when updating profile without explicit relation
      callSovanaTool('manage_dossier', {
        action: 'save_profile',
        slug: 'spouse_1992',
        relation: 'spouse',
        birth: {
          year: 1992,
          month: 3,
          day: 9,
          hour: 10,
          minute: 0,
          gender: 'female',
          location: 'Hà Nội',
        },
      });
      const updatedSpouse = callSovanaTool('manage_dossier', {
        action: 'save_profile',
        slug: 'spouse_1992',
        birth: {
          year: 1992,
          month: 3,
          day: 9,
          hour: 10,
          minute: 30,
          gender: 'female',
          location: 'Hà Nội',
        },
      }) as { created: boolean; dossier: { relation: string } };
      expect(updatedSpouse.created).toBe(false);
      expect(updatedSpouse.dossier.relation).toBe('spouse');
      callSovanaTool('manage_dossier', { action: 'delete', slug: 'spouse_1992' });

      // Ensure zero leftover .tmp files after atomic writes
      expect(readdirSync(dossierDir)).toEqual(['alice_1990.json']);
      expect(lstatSync(join(dossierDir, 'alice_1990.json')).isFile()).toBe(true);

      // 3. Slug validation & traversal rejection
      for (const badSlug of ['../escape', '.hidden', 'Alice', 'a/b', 'x'.repeat(49), '-start']) {
        expect(() => callSovanaTool('manage_dossier', { action: 'get', slug: badSlug })).toThrow(
          /Invalid dossier slug/i,
        );
      }

      // 4. Symlink file escape rejection
      const outsideTarget = join(tempBase, 'outside.json');
      writeFileSync(outsideTarget, '{"slug":"sym_evil"}\n', 'utf8');
      symlinkSync(outsideTarget, join(dossierDir, 'sym_evil.json'));
      expect(() => callSovanaTool('manage_dossier', { action: 'get', slug: 'sym_evil' })).toThrow(
        /symlink/i,
      );

      // 5. Symlink base directory rejection
      const symlinkDir = join(tempBase, 'symlink-base');
      symlinkSync(dossierDir, symlinkDir);
      process.env.SOVANA_DOSSIER_DIR = symlinkDir;
      expect(() => callSovanaTool('manage_dossier', { action: 'list' })).toThrow(/symlink/i);

      // 6. Payload > 256 KB rejection
      process.env.SOVANA_DOSSIER_DIR = dossierDir;
      const hugeFile = join(dossierDir, 'oversize.json');
      writeFileSync(hugeFile, 'x'.repeat(MAX_DOSSIER_BYTES + 16), 'utf8');
      expect(() => callSovanaTool('manage_dossier', { action: 'get', slug: 'oversize' })).toThrow(
        /max allowed size/i,
      );

      // 7. Clean delete
      const delRes = callSovanaTool('manage_dossier', { action: 'delete', slug: 'alice_1990' }) as {
        deleted: boolean;
      };
      expect(delRes.deleted).toBe(true);
      const afterDel = callSovanaTool('manage_dossier', { action: 'get', slug: 'alice_1990' }) as {
        found: boolean;
      };
      expect(afterDel.found).toBe(false);
    } finally {
      if (prevEnv === undefined) delete process.env.SOVANA_DOSSIER_DIR;
      else process.env.SOVANA_DOSSIER_DIR = prevEnv;
      rmSync(tempBase, { recursive: true, force: true });
    }
  });

  it('scrubs secrets/code/emails/paths and enforces opt-in --dry-run in contextSync and CLI --sync-context', async () => {
    const tempRoot = mkdtempSync(join(tmpdir(), 'sovana-ctx-sync-'));
    try {
      const secretSample = [
        'Help plan my career transition in software engineering and financial cashflow.',
        'Here is sensitive context:',
        '```ts\nconst apiKey = "sk-proj-abc1234567890123456789";\n```',
        'Inline `const token = "secret12345"`',
        'Keys: sk-ant-secretToken1234567890 ghp_abcdefghijklmnopqrstuvwxyz123456 AKIAIOSFODNN7EXAMPLE',
        'Token: npm_superSecretTokenValue123456 AIzaSyDummyKeyValue12345678901234567',
        'JWT: eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c',
        'Contact: alice.dev@example.com or /Users/alice/projects/private.env and C:\\Users\\alice\\secrets.txt',
      ].join('\n');

      const scrubbed = scrubSensitiveText(secretSample);
      expect(scrubbed.counts.codeBlocks).toBeGreaterThanOrEqual(2);
      expect(scrubbed.counts.secrets).toBeGreaterThanOrEqual(4);
      expect(scrubbed.counts.emails).toBeGreaterThanOrEqual(1);
      expect(scrubbed.counts.filePaths).toBeGreaterThanOrEqual(2);
      expect(scrubbed.cleaned).not.toContain('sk-proj-');
      expect(scrubbed.cleaned).not.toContain('sk-ant-');
      expect(scrubbed.cleaned).not.toContain('ghp_');
      expect(scrubbed.cleaned).not.toContain('AKIAIOSFODNN7EXAMPLE');
      expect(scrubbed.cleaned).not.toContain('npm_superSecret');
      expect(scrubbed.cleaned).not.toContain('AIzaSy');
      expect(scrubbed.cleaned).not.toContain('eyJhbGci');
      expect(scrubbed.cleaned).not.toContain('alice.dev@example.com');
      expect(scrubbed.cleaned).not.toContain('/Users/alice');
      expect(scrubbed.cleaned).not.toContain('C:\\Users\\alice');
      expect(scrubbed.cleaned).toContain('software engineering');

      // Setup synthetic Claude + Antigravity prompt logs
      const claudeProj = join(tempRoot, 'claude', 'projects', 'demo');
      mkdirSync(claudeProj, { recursive: true });
      const nowIso = new Date().toISOString();
      writeFileSync(
        join(claudeProj, 'sess1.jsonl'),
        [
          JSON.stringify({
            type: 'user',
            timestamp: nowIso,
            message: { role: 'user', content: secretSample },
          }),
          JSON.stringify({
            type: 'assistant',
            timestamp: nowIso,
            message: { role: 'assistant', content: 'Assistant secret ghp_shouldNotBeScanned123456789' },
          }),
        ].join('\n'),
        'utf8',
      );

      const agLogs = join(tempRoot, 'ag', 'jetski', 'brain', 'conv-1', '.system_generated', 'logs');
      mkdirSync(agLogs, { recursive: true });
      writeFileSync(
        join(agLogs, 'transcript.jsonl'),
        JSON.stringify({
          role: 'user',
          timestamp: nowIso,
          content: 'Xem lá số Tử Vi và Bát Tự để chuẩn bị thăng tiến và mua nhà năm 2026.',
        }),
        'utf8',
      );

      const dryRes = runContextSync({
        source: 'all',
        days: 30,
        dryRun: true,
        claudeDir: join(tempRoot, 'claude'),
        antigravityDir: join(tempRoot, 'ag'),
        env: {},
      });
      expect(dryRes.dryRun).toBe(true);
      expect(dryRes.applied).toBe(false);
      expect(dryRes.writtenPath).toBeNull();
      expect(dryRes.summary.filesScanned).toBe(2);
      expect(dryRes.summary.promptsAnalyzed).toBe(2);
      expect(dryRes.summary.primaryWorkDomain).toBe('software_engineering');
      expect(dryRes.summary.recurringThemes.map((t) => t.theme)).toContain('metaphysics_astrology');
      const serializedSummary = JSON.stringify(dryRes.summary);
      expect(serializedSummary).not.toContain('sk-proj-');
      expect(serializedSummary).not.toContain('alice.dev@example.com');
      expect(serializedSummary).not.toContain('/Users/alice');

      // Refuses --apply without SOVANA_DOSSIER_DIR
      expect(() =>
        runContextSync({
          source: 'all',
          days: 30,
          dryRun: false,
          apply: true,
          claudeDir: join(tempRoot, 'claude'),
          antigravityDir: join(tempRoot, 'ag'),
          env: {},
        }),
      ).toThrow(/SOVANA_DOSSIER_DIR/);

      // --apply with explicit SOVANA_DOSSIER_DIR writes context dossier cleanly
      const dossierDir = join(tempRoot, 'dossiers');
      const applyRes = runContextSync({
        source: 'all',
        days: 30,
        dryRun: false,
        apply: true,
        slug: 'bob_dev',
        claudeDir: join(tempRoot, 'claude'),
        antigravityDir: join(tempRoot, 'ag'),
        env: { SOVANA_DOSSIER_DIR: dossierDir },
      });
      expect(applyRes.dryRun).toBe(false);
      expect(applyRes.applied).toBe(true);
      expect(applyRes.writtenPath).toBe(join(dossierDir, 'bob_dev.json'));
      const writtenJson = JSON.parse(readFileSync(applyRes.writtenPath!, 'utf8')) as {
        slug: string;
        lifeContextSummary: { primaryWorkDomain: string };
      };
      expect(writtenJson.slug).toBe('bob_dev');
      expect(writtenJson.lifeContextSummary.primaryWorkDomain).toBe('software_engineering');

      // Direct CLI runner test (--format markdown + --dry-run)
      const cliMd = runContextSyncCli([
        '--sync-context',
        '--source',
        'all',
        '--days',
        '30',
        '--dry-run',
        '--format',
        'markdown',
        '--claude-dir',
        join(tempRoot, 'claude'),
        '--antigravity-dir',
        join(tempRoot, 'ag'),
      ]);
      expect(cliMd.exitCode).toBe(0);
      expect(cliMd.stdout).toContain('SOVANA Life & Work Context Summary');

      const cliConflict = runContextSyncCli(['--sync-context', '--dry-run', '--apply']);
      expect(cliConflict.exitCode).toBe(1);
      expect(cliConflict.stderr).toContain('Cannot combine --dry-run and --apply');

      const cliBadDir = runContextSyncCli(['--sync-context', '--claude-dir', 'bad\ndir']);
      expect(cliBadDir.exitCode).toBe(1);
      expect(cliBadDir.stderr).toContain('Invalid or missing path after --claude-dir');

      // Direct Vietnamese diacritic boundary check
      const vnTemp = mkdtempSync(join(tmpdir(), 'sovana-vn-ctx-'));
      try {
        const vnAg = join(vnTemp, 'ag', 'conv', '.system_generated', 'logs');
        mkdirSync(vnAg, { recursive: true });
        writeFileSync(
          join(vnAg, 'transcript.jsonl'),
          JSON.stringify({
            role: 'user',
            timestamp: nowIso,
            content: 'Phân tích đại hạn, định bàn và lập trình hệ thống.',
          }),
          'utf8',
        );
        const vnSync = runContextSync({
          source: 'antigravity',
          days: 30,
          dryRun: true,
          claudeDir: join(vnTemp, 'empty'),
          antigravityDir: join(vnTemp, 'ag'),
        });
        expect(vnSync.summary.primaryWorkDomain).toBe('software_engineering');
        expect(vnSync.summary.recurringThemes.map((t) => t.theme)).toContain('metaphysics_astrology');
        expect(vnSync.summary.recurringThemes.map((t) => t.theme)).toContain('software_engineering');
      } finally {
        rmSync(vnTemp, { recursive: true, force: true });
      }

      // Real subprocess smoke check for dist/cli.js --sync-context --dry-run
      const procOut = await new Promise<string>((resolveOut, rejectOut) => {
        const child = spawn(
          process.execPath,
          [
            CLI_PATH,
            '--sync-context',
            '--source',
            'all',
            '--days',
            '30',
            '--dry-run',
            '--claude-dir',
            join(tempRoot, 'claude'),
            '--antigravity-dir',
            join(tempRoot, 'ag'),
          ],
          { env: {}, stdio: ['ignore', 'pipe', 'pipe'] },
        );
        let out = '';
        let err = '';
        child.stdout.on('data', (c) => {
          out += String(c);
        });
        child.stderr.on('data', (c) => {
          err += String(c);
        });
        child.on('close', (code) => {
          if (code !== 0) rejectOut(new Error(`CLI exited with ${code}: ${err}`));
          else resolveOut(out);
        });
        child.on('error', rejectOut);
      });
      const parsedProc = JSON.parse(procOut) as { dryRun: boolean; summary: { promptsAnalyzed: number } };
      expect(parsedProc.dryRun).toBe(true);
      expect(parsedProc.summary.promptsAnalyzed).toBe(2);
    } finally {
      rmSync(tempRoot, { recursive: true, force: true });
    }
  });
});
