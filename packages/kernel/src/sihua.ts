import { BRANCHES_VI, STEMS_VI, floorMod, stripAccents, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadZiweiAxiom } from './store.js';
import type {
  GengSihuaVariant,
  NhamSihuaVariant,
  SihuaTransform,
  ZiweiCentripetalTuHoaEntryIR,
  ZiweiChartIR,
  ZiweiDongHanEntryIR,
  ZiweiDongHanIR,
  ZiweiFlowRelation,
  ZiweiIncomingPhiTinhEntryIR,
  ZiweiLaiNhanCungIR,
  ZiweiLuuNguyetSihuaIR,
  ZiweiMultiLayerSihuaIR,
  ZiweiNhapKhoKind,
  ZiweiPalaceGroup,
  ZiweiPalaceIR,
  ZiweiPalaceTuHoaClass,
  ZiweiPalaceTuHoaIR,
  ZiweiPhiCungMatrixIR,
  ZiweiPhiTinhFlightIR,
  ZiweiSihuaPlacementIR,
  ZiweiSilo,
  ZiweiSongTuHoaKind,
  ZiweiTuHoaDirection,
  ZiweiTuHoaEntryIR,
} from './types.js';

const SIHUA_TRANSFORMS: readonly [SihuaTransform, SihuaTransform, SihuaTransform, SihuaTransform] = [
  'Hóa Lộc',
  'Hóa Quyền',
  'Hóa Khoa',
  'Hóa Kỵ',
];

const GENG_VARIANTS: Readonly<Record<Exclude<GengSihuaVariant, 'default'>, readonly [string, string]>> = {
  'duong-vu-am-dong': ['Thái Âm', 'Thiên Đồng'],
  'duong-vu-dong-am': ['Thiên Đồng', 'Thái Âm'],
  'duong-vu-phu-dong': ['Thiên Phủ', 'Thiên Đồng'],
  'duong-vu-phu-tuong': ['Thiên Phủ', 'Thiên Tướng'],
  'duong-vu-dong-tuong': ['Thiên Đồng', 'Thiên Tướng'],
};

const NHAM_KHOA: Readonly<Record<Exclude<NhamSihuaVariant, 'default'>, string>> = {
  'luong-tu-ta-vu': 'Tả Phụ',
  'luong-tu-phu-vu': 'Thiên Phủ',
};

const LUC_NOI_PALACES = new Set(['Mệnh', 'Tài Bạch', 'Tật Ách', 'Quan Lộc', 'Điền Trạch', 'Phúc Đức']);

const THE_ROLE_VI: Record<ZiweiPalaceGroup, string> = {
  LUC_NOI_CUNG: 'Tự lập nội lực (Lục Nội / Ngã Cung)',
  LUC_NGOAI_CUNG: 'Nhân duyên ngoại cảnh (Lục Ngoại / Tha Cung)',
};

const DONG_HAN_MING_OFFSETS: Readonly<Record<number, number>> = { 1: 0, 2: -4, 3: -5, 4: -2, 5: 2 };

export interface LuuNguyetOptions {
  readonly isLeapMonth?: boolean | undefined;
  readonly lunarDay?: number | undefined;
  readonly nextYearStemIndex?: number | undefined;
}

export interface MultiLayerSihuaOptions {
  readonly gengVariant?: GengSihuaVariant | undefined;
  readonly nhamVariant?: NhamSihuaVariant | undefined;
  readonly targetYear?: number | undefined;
  readonly inquiryDayStemIndex?: number | undefined;
  readonly inquiryHourBranch?: number | undefined;
}

const PALACE_NAMES = [
  'Mệnh', 'Phụ Mẫu', 'Phúc Đức', 'Điền Trạch', 'Quan Lộc', 'Nô Bộc',
  'Thiên Di', 'Tật Ách', 'Tài Bạch', 'Tử Tức', 'Phu Thê', 'Huynh Đệ', 'Thân',
];
const PALACE_CANON = new Map<string, string>([['giao huu', 'Nô Bộc']]);
for (const p of PALACE_NAMES) {
  PALACE_CANON.set(p, p);
  PALACE_CANON.set(stripAccents(p).toLowerCase(), p);
}

export const normalizePalaceKey = (name: string): string => {
  const t = name.trim();
  return PALACE_CANON.get(t) ?? PALACE_CANON.get(stripAccents(t).toLowerCase().replace(/\s+/g, ' ')) ?? t;
};

export function findZiweiPalace(ziwei: ZiweiChartIR, palaceQuery: string): ZiweiPalaceIR | undefined {
  const target = normalizePalaceKey(palaceQuery);
  return target === 'Thân'
    ? ziwei.palaces.find((p) => p.isThan || p.branchIndex === ziwei.thanBranch)
    : ziwei.palaces.find((p) => normalizePalaceKey(p.palaceName) === target);
}

export const getPalaceGroup = (palaceName: string): ZiweiPalaceGroup =>
  LUC_NOI_PALACES.has(normalizePalaceKey(palaceName)) ? 'LUC_NOI_CUNG' : 'LUC_NGOAI_CUNG';

export function getSihuaTupleByStem(
  stemIndex: number,
  silo: ZiweiSilo,
  gengVariant: GengSihuaVariant = 'default',
  nhamVariant: NhamSihuaVariant = 'default',
): readonly [string, string, string, string] {
  const s = floorMod(Math.trunc(stemIndex), 10);
  if (s === 6 && gengVariant !== 'default') {
    const [k, ky] = GENG_VARIANTS[gengVariant];
    return ['Thái Dương', 'Vũ Khúc', k, ky];
  }
  if (s === 8 && nhamVariant !== 'default') {
    return ['Thiên Lương', 'Tử Vi', NHAM_KHOA[nhamVariant], 'Vũ Khúc'];
  }
  return loadZiweiAxiom(silo).sihuaByStem[String(s)]!;
}

export function getLuuNguyetStemIndex(
  yearStemIndex: number,
  lunarMonth: number,
  options?: LuuNguyetOptions,
): number {
  const clampedMonth = Math.max(1, Math.min(12, Math.trunc(lunarMonth)));
  let effectiveMonth = clampedMonth;
  let effectiveYearStem = floorMod(Math.trunc(yearStemIndex), 10);

  if (options?.isLeapMonth && (options.lunarDay ?? 1) > 15) {
    if (clampedMonth >= 12) {
      effectiveMonth = 1;
      effectiveYearStem =
        options.nextYearStemIndex !== undefined
          ? floorMod(Math.trunc(options.nextYearStemIndex), 10)
          : floorMod(effectiveYearStem + 1, 10);
    } else {
      effectiveMonth = clampedMonth + 1;
    }
  }

  return (((effectiveYearStem % 5) * 2 + 2) % 10 + (effectiveMonth - 1)) % 10;
}

export function getLuuThoiStemIndex(dayStemIndex: number, hourBranch: number): number {
  return ((floorMod(Math.trunc(dayStemIndex), 10) % 5) * 2 + floorMod(Math.trunc(hourBranch), 12)) % 10;
}

const hasStar = (pal: ZiweiPalaceIR, name: string): boolean =>
  pal.majorStars.some((s) => s.name === name) || pal.minorStars.some((s) => s.name === name);

export function resolveSihuaPlacements(
  chart: ZiweiChartIR,
  stemIndex: number,
  gengVariant: GengSihuaVariant = 'default',
  nhamVariant: NhamSihuaVariant = 'default',
): ZiweiSihuaPlacementIR[] {
  return getSihuaTupleByStem(stemIndex, chart.silo, gengVariant, nhamVariant).map((starName, i) => {
    const host = chart.palaces.find((p) => hasStar(p, starName)) ?? chart.palaces[chart.menhBranch]!;
    return {
      transform: SIHUA_TRANSFORMS[i]!,
      starName,
      branchIndex: host.branchIndex,
      branchVi: host.branchVi,
      palaceName: host.palaceName,
    };
  });
}

export function resolveDongHan(
  chart: ZiweiChartIR,
  lunarBirthYear: number,
  targetYear?: number,
): ZiweiDongHanIR {
  const endAge = Math.max(0, chart.cucNumber - 1);
  if (endAge < 1) {
    return { hasDongHan: false, startAge: 1, endAge: 0, entries: [], isTargetYearInDongHan: false, activeEntry: null };
  }

  const entries: ZiweiDongHanEntryIR[] = [];
  for (let age = 1; age <= endAge; age++) {
    const branch = floorMod(chart.menhBranch + (DONG_HAN_MING_OFFSETS[age] ?? 0), 12);
    const pal = chart.palaces[branch]!;
    entries.push({
      nominalAge: age,
      year: lunarBirthYear + age - 1,
      branchIndex: branch,
      branchVi: pal.branchVi,
      palaceName: pal.palaceName,
      stemIndex: pal.stemIndex,
      stemVi: pal.stemVi,
    });
  }

  const effectiveTargetYear = targetYear ?? chart.luuNien?.targetYear;
  const activeEntry =
    effectiveTargetYear !== undefined
      ? (entries.find((e) => e.nominalAge === Math.trunc(effectiveTargetYear) - lunarBirthYear + 1) ?? null)
      : null;

  return {
    hasDongHan: entries.length > 0,
    startAge: 1,
    endAge,
    entries,
    isTargetYearInDongHan: activeEntry !== null,
    activeEntry,
  };
}

const mkTuEntry = (
  transform: SihuaTransform,
  starName: string,
  kind: ZiweiTuHoaEntryIR['kind'],
  tuHoaDirection: ZiweiTuHoaDirection,
  tgt: ZiweiPalaceIR,
): ZiweiTuHoaEntryIR => ({
  transform,
  starName,
  kind,
  tuHoaDirection,
  targetBranchIndex: tgt.branchIndex,
  targetBranchVi: tgt.branchVi,
  targetPalaceName: tgt.palaceName,
});

export function detectPalaceTuHoa(
  chart: ZiweiChartIR,
  branchIndex: number,
  gengVariant: GengSihuaVariant = 'default',
  nhamVariant: NhamSihuaVariant = 'default',
): ZiweiPalaceTuHoaIR {
  const b = floorMod(Math.trunc(branchIndex), 12);
  const palace = chart.palaces[b]!;
  const oppPalace = chart.palaces[(b + 6) % 12]!;
  const tuple = getSihuaTupleByStem(palace.stemIndex, chart.silo, gengVariant, nhamVariant);
  const oppTuple = getSihuaTupleByStem(oppPalace.stemIndex, chart.silo, gengVariant, nhamVariant);

  const selfTransforms: ZiweiTuHoaEntryIR[] = [];
  const oppositeOutwardTransforms: ZiweiTuHoaEntryIR[] = [];
  const centripetalTransforms: ZiweiCentripetalTuHoaEntryIR[] = [];

  for (let i = 0; i < 4; i++) {
    const transform = SIHUA_TRANSFORMS[i]!;
    const starName = tuple[i]!;
    if (hasStar(palace, starName)) {
      selfTransforms.push(mkTuEntry(transform, starName, 'TU_HOA_BAN_CUNG', 'LY_TAM', palace));
    } else if (hasStar(oppPalace, starName)) {
      oppositeOutwardTransforms.push(mkTuEntry(transform, starName, 'HOA_XUAT_DOI_CUNG', 'HUONG_TAM', oppPalace));
    }

    const oppStar = oppTuple[i]!;
    if (hasStar(palace, oppStar)) {
      centripetalTransforms.push({
        ...(mkTuEntry(transform, oppStar, 'TU_HOA_HUONG_TAM', 'HUONG_TAM', palace) as ZiweiCentripetalTuHoaEntryIR),
        sourceBranchIndex: oppPalace.branchIndex,
        sourceBranchVi: oppPalace.branchVi,
        sourcePalaceName: oppPalace.palaceName,
      });
    }
  }

  const lyCnt = selfTransforms.length;
  const htCnt = centripetalTransforms.length;
  const songTuHoaKind: ZiweiSongTuHoaKind =
    lyCnt >= 1 && htCnt >= 1
      ? 'LY_TAM_VA_HUONG_TAM'
      : lyCnt >= 2
        ? 'SONG_LY_TAM'
        : htCnt >= 2
          ? 'SONG_HUONG_TAM'
          : 'NONE';
  const hasSongTuHoa = songTuHoaKind !== 'NONE';
  const tuHoaClass: ZiweiPalaceTuHoaClass = hasSongTuHoa
    ? 'SONG_TU_HOA'
    : lyCnt === 1
      ? 'LY_TAM'
      : htCnt === 1
        ? 'HUONG_TAM'
        : 'NONE';

  return {
    branchIndex: palace.branchIndex,
    branchVi: palace.branchVi,
    stemIndex: palace.stemIndex,
    stemVi: palace.stemVi,
    palaceName: palace.palaceName,
    selfTransforms,
    oppositeOutwardTransforms,
    centripetalTransforms,
    tuHoaClass,
    hasSongTuHoa,
    songTuHoaKind,
  };
}

function buildPalaceFlights(
  chart: ZiweiChartIR,
  srcBranch: number,
  gengVariant: GengSihuaVariant,
  nhamVariant: NhamSihuaVariant,
  tuHoaByBranch?: readonly ZiweiPalaceTuHoaIR[],
): ZiweiPhiTinhFlightIR[] {
  const srcPalace = chart.palaces[srcBranch]!;
  return resolveSihuaPlacements(chart, srcPalace.stemIndex, gengVariant, nhamVariant).map((pl) => {
    const tgt = pl.branchIndex;
    const tgtPalace = chart.palaces[tgt]!;
    const oppBranch = (tgt + 6) % 12;
    const oppPalace = chart.palaces[oppBranch]!;
    const delta = floorMod(tgt - srcBranch, 12);
    const flowRelation: ZiweiFlowRelation =
      delta === 0 ? 'SELF_PALACE' : delta === 6 ? 'OPPOSITE_PALACE' : delta === 4 || delta === 8 ? 'TAM_HOP' : 'OTHER';
    const isKy = pl.transform === 'Hóa Kỵ';
    const inTuMo = tgt % 3 === 1;
    const inDienTrach = tgtPalace.palaceName === 'Điền Trạch';
    const isNhapKho = inTuMo || inDienTrach;
    const nhapKhoKind: ZiweiNhapKhoKind =
      inTuMo && inDienTrach ? 'BOTH' : inTuMo ? 'TU_MO_BRANCH' : inDienTrach ? 'DIEN_TRACH_KHO' : 'NONE';
    const tgtTuHoa = isNhapKho
      ? (tuHoaByBranch ? tuHoaByBranch[tgt]! : detectPalaceTuHoa(chart, tgt, gengVariant, nhamVariant))
      : null;

    return {
      fromBranchIndex: srcBranch,
      fromBranchVi: srcPalace.branchVi,
      fromStemIndex: srcPalace.stemIndex,
      fromStemVi: srcPalace.stemVi,
      fromPalaceName: srcPalace.palaceName,
      transform: pl.transform,
      starName: pl.starName,
      targetBranchIndex: tgt,
      targetBranchVi: tgtPalace.branchVi,
      targetPalaceName: tgtPalace.palaceName,
      oppositeBranchIndex: oppBranch,
      oppositeBranchVi: oppPalace.branchVi,
      oppositePalaceName: oppPalace.palaceName,
      flowRelation,
      isSelfTransform: tgt === srcBranch,
      isXungMenh: isKy && oppBranch === chart.menhBranch,
      isXungDoiCung: isKy && tgt === (srcBranch + 6) % 12,
      isNhapMenh: isKy && tgt === chart.menhBranch,
      isNhapKho,
      nhapKhoKind,
      isKhoLeaking: Boolean(tgtTuHoa?.selfTransforms.some((t) => t.starName === pl.starName || t.transform === pl.transform)),
    };
  });
}

export function buildPhiCungMatrix(
  chart: ZiweiChartIR,
  gengVariant: GengSihuaVariant = 'default',
  nhamVariant: NhamSihuaVariant = 'default',
  tuHoaByBranch?: readonly ZiweiPalaceTuHoaIR[],
): ZiweiPhiCungMatrixIR {
  const resolvedTuHoa =
    tuHoaByBranch ?? Array.from({ length: 12 }, (_, b) => detectPalaceTuHoa(chart, b, gengVariant, nhamVariant));
  const outboundByBranch: ZiweiPhiTinhFlightIR[][] = [];
  const inboundByBranch: ZiweiIncomingPhiTinhEntryIR[][] = Array.from({ length: 12 }, () => []);
  const matrix12x12: ZiweiPhiTinhFlightIR[][][] = Array.from({ length: 12 }, () => Array.from({ length: 12 }, () => []));

  for (let srcBranch = 0; srcBranch < 12; srcBranch++) {
    const flights = buildPalaceFlights(chart, srcBranch, gengVariant, nhamVariant, resolvedTuHoa);
    outboundByBranch.push(flights);
    for (const fl of flights) {
      matrix12x12[srcBranch]![fl.targetBranchIndex]!.push(fl);
      const pushIn = (b: number, relation: 'NHAP_CUNG' | 'XUNG_CHIEU') =>
        inboundByBranch[b]!.push({
          fromBranchIndex: fl.fromBranchIndex,
          fromBranchVi: fl.fromBranchVi,
          fromStemIndex: fl.fromStemIndex,
          fromStemVi: fl.fromStemVi,
          fromPalaceName: fl.fromPalaceName,
          transform: fl.transform,
          starName: fl.starName,
          relation,
          landingBranchIndex: fl.targetBranchIndex,
          landingBranchVi: fl.targetBranchVi,
          landingPalaceName: fl.targetPalaceName,
          isXungMenh: fl.isXungMenh,
          isXungDoiCung: fl.isXungDoiCung,
          isNhapKho: fl.isNhapKho,
        });
      if (fl.targetBranchIndex !== srcBranch) pushIn(fl.targetBranchIndex, 'NHAP_CUNG');
      if (fl.oppositeBranchIndex !== srcBranch) pushIn(fl.oppositeBranchIndex, 'XUNG_CHIEU');
    }
  }

  return { outboundByBranch, inboundByBranch, matrix12x12 };
}

export function resolveLaiNhanCung(
  chart: ZiweiChartIR,
  yearStemIndex: number,
  gengVariant: GengSihuaVariant = 'default',
  nhamVariant: NhamSihuaVariant = 'default',
  tuHoaByBranch?: readonly ZiweiPalaceTuHoaIR[],
  outboundByBranch?: readonly ZiweiPhiTinhFlightIR[][],
): ZiweiLaiNhanCungIR {
  const yStem = floorMod(Math.trunc(yearStemIndex), 10);
  const matchingBranches = chart.palaces.filter((p) => p.stemIndex === yStem).map((p) => p.branchIndex);
  const primaryBranch = matchingBranches.find((b) => b >= 2) ?? matchingBranches[0] ?? chart.menhBranch;
  const pal = chart.palaces[primaryBranch]!;
  const palaceGroup = getPalaceGroup(pal.palaceName);
  const tuHoa = tuHoaByBranch
    ? tuHoaByBranch[primaryBranch]!
    : detectPalaceTuHoa(chart, primaryBranch, gengVariant, nhamVariant);
  const flights = outboundByBranch
    ? outboundByBranch[primaryBranch]!
    : buildPalaceFlights(chart, primaryBranch, gengVariant, nhamVariant, tuHoaByBranch);

  const hasLyTamOnLaiNhan = tuHoa.selfTransforms.length > 0;
  const hasHuongTamOnLaiNhan = tuHoa.centripetalTransforms.length > 0;
  const isTuHoaOnLaiNhan = hasLyTamOnLaiNhan || hasHuongTamOnLaiNhan;

  let noiCungFlightCount = 0;
  let ngoaiCungFlightCount = 0;
  const dungTargets = flights.map((fl) => {
    const targetPalaceGroup = getPalaceGroup(fl.targetPalaceName);
    if (targetPalaceGroup === 'LUC_NOI_CUNG') noiCungFlightCount++;
    else ngoaiCungFlightCount++;
    return {
      transform: fl.transform,
      starName: fl.starName,
      targetBranchIndex: fl.targetBranchIndex,
      targetBranchVi: fl.targetBranchVi,
      targetPalaceName: fl.targetPalaceName,
      targetPalaceGroup,
      oppositeBranchIndex: fl.oppositeBranchIndex,
      oppositePalaceName: fl.oppositePalaceName,
      isSelfTransform: fl.isSelfTransform,
      isXungMenh: fl.isXungMenh,
      isXungDoiCung: fl.isXungDoiCung,
      isNhapKho: fl.isNhapKho,
    };
  });

  const theRoleVi =
    (chart.silo === 'bac-phai-phi-tinh'
      ? loadZiweiAxiom('bac-phai-phi-tinh').phiTinhMeta?.theRoleVi?.[palaceGroup]
      : undefined) ?? THE_ROLE_VI[palaceGroup];

  return {
    stemIndex: yStem,
    stemVi: STEMS_VI[yStem]!,
    primaryBranchIndex: primaryBranch,
    primaryBranchVi: pal.branchVi,
    primaryPalaceName: pal.palaceName,
    allMatchingBranches: matchingBranches,
    palaceGroup,
    flights,
    hasLyTamOnLaiNhan,
    hasHuongTamOnLaiNhan,
    isTuHoaOnLaiNhan,
    tuHoaClass: tuHoa.tuHoaClass,
    theDung: {
      thePalaceName: pal.palaceName,
      thePalaceGroup: palaceGroup,
      theRoleVi,
      dungTargets,
      noiCungFlightCount,
      ngoaiCungFlightCount,
      summaryVi: `Lai Nhân Cung tại ${pal.palaceName} (${palaceGroup === 'LUC_NOI_CUNG' ? 'Lục Nội / Ngã Cung' : 'Lục Ngoại / Tha Cung'}): ${noiCungFlightCount} hóa nhập Lục Nội, ${ngoaiCungFlightCount} hóa nhập Lục Ngoại${isTuHoaOnLaiNhan ? ' (có Tự Hóa trên trục Thể)' : ''}.`,
    },
  };
}

export function analyzeZiweiMultiLayerSihua(
  chart: ZiweiChartIR,
  temporal: NormalizedBirthTemporal,
  options?: MultiLayerSihuaOptions,
): ZiweiMultiLayerSihuaIR {
  const gengVariant: GengSihuaVariant = options?.gengVariant ?? 'default';
  const nhamVariant: NhamSihuaVariant = options?.nhamVariant ?? 'default';
  const yStem = temporal.pillars.lunarYearPillar.stemIndex;
  const lunarBirthYear = temporal.lunarActive.lunarYear;
  const effectiveTargetYear = options?.targetYear ?? chart.luuNien?.targetYear;

  const dongHan = resolveDongHan(chart, lunarBirthYear, effectiveTargetYear);
  const banMenhSihua = resolveSihuaPlacements(chart, yStem, gengVariant, nhamVariant);
  const mkDai = (
    sourceKind: 'DAI_HAN' | 'DONG_HAN',
    p: { branchIndex: number; branchVi: string; palaceName: string; stemIndex: number; stemVi: string },
    startAge: number,
    endAge: number,
  ) => ({
    sourceKind,
    palaceBranchIndex: p.branchIndex,
    palaceBranchVi: p.branchVi,
    palaceName: p.palaceName,
    stemIndex: p.stemIndex,
    stemVi: p.stemVi,
    startAge,
    endAge,
    transforms: resolveSihuaPlacements(chart, p.stemIndex, gengVariant, nhamVariant),
  });

  let daiHanSihua: ZiweiMultiLayerSihuaIR['daiHanSihua'] = null;
  let luuNienSihua: ZiweiSihuaPlacementIR[] = [];
  const luuNguyetSihua: ZiweiLuuNguyetSihuaIR[] = [];

  if (effectiveTargetYear !== undefined) {
    const nominalAge = Math.trunc(effectiveTargetYear) - lunarBirthYear + 1;
    if (dongHan.activeEntry) {
      const dh = dongHan.activeEntry;
      daiHanSihua = mkDai('DONG_HAN', dh, dh.nominalAge, dh.nominalAge);
    } else {
      const dxPalace =
        chart.palaces.find((p) => nominalAge >= p.daiHanStartAge && nominalAge <= p.daiHanEndAge) ??
        (chart.luuNien?.activeDaiHanPalaceBranch != null
          ? chart.palaces[chart.luuNien.activeDaiHanPalaceBranch]
          : undefined);
      if (dxPalace) daiHanSihua = mkDai('DAI_HAN', dxPalace, dxPalace.daiHanStartAge, dxPalace.daiHanEndAge);
    }

    const tyStem = floorMod(Math.trunc(effectiveTargetYear) - 4, 10);
    luuNienSihua = resolveSihuaPlacements(chart, tyStem, gengVariant, nhamVariant);
    const nguyetEntries = chart.luuNien?.nguyetHan ?? [];
    for (let m = 1; m <= 12; m++) {
      const mStem = getLuuNguyetStemIndex(tyStem, m);
      const nh = nguyetEntries.find((e) => e.lunarMonth === m);
      const bIdx = nh ? nh.branchIndex : floorMod(chart.menhBranch + (m - 1), 12);
      const pal = chart.palaces[bIdx]!;
      luuNguyetSihua.push({
        lunarMonth: m,
        stemIndex: mStem,
        stemVi: STEMS_VI[mStem]!,
        nguyetHanBranchIndex: bIdx,
        nguyetHanBranchVi: pal.branchVi,
        nguyetHanPalaceName: pal.palaceName,
        transforms: resolveSihuaPlacements(chart, mStem, gengVariant, nhamVariant),
      });
    }
  }

  let luuNhatSihua: ZiweiMultiLayerSihuaIR['luuNhatSihua'] = null;
  let luuThoiSihua: ZiweiMultiLayerSihuaIR['luuThoiSihua'] = null;
  if (options?.inquiryDayStemIndex !== undefined) {
    const dStem = floorMod(Math.trunc(options.inquiryDayStemIndex), 10);
    luuNhatSihua = {
      stemIndex: dStem,
      stemVi: STEMS_VI[dStem]!,
      transforms: resolveSihuaPlacements(chart, dStem, gengVariant, nhamVariant),
    };
    if (options.inquiryHourBranch !== undefined) {
      const hBranch = floorMod(Math.trunc(options.inquiryHourBranch), 12);
      const hStem = getLuuThoiStemIndex(dStem, hBranch);
      luuThoiSihua = {
        stemIndex: hStem,
        stemVi: STEMS_VI[hStem]!,
        hourBranch: hBranch,
        hourBranchVi: BRANCHES_VI[hBranch]!,
        transforms: resolveSihuaPlacements(chart, hStem, gengVariant, nhamVariant),
      };
    }
  }

  const tuHoaByBranch = Array.from({ length: 12 }, (_, b) =>
    detectPalaceTuHoa(chart, b, gengVariant, nhamVariant),
  );
  const { outboundByBranch, inboundByBranch, matrix12x12 } = buildPhiCungMatrix(
    chart,
    gengVariant,
    nhamVariant,
    tuHoaByBranch,
  );
  const laiNhanCung = resolveLaiNhanCung(
    chart,
    yStem,
    gengVariant,
    nhamVariant,
    tuHoaByBranch,
    outboundByBranch,
  );

  return {
    silo: chart.silo,
    gengVariant,
    nhamVariant,
    laiNhanCung,
    dongHan,
    banMenhSihua,
    daiHanSihua,
    luuNienSihua,
    luuNguyetSihua,
    luuNhatSihua,
    luuThoiSihua,
    tuHoaByBranch,
    incomingPhiTinhByBranch: inboundByBranch,
    outboundPhiTinhByBranch: outboundByBranch,
    phiCungMatrix: matrix12x12,
  };
}
