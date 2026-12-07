// ponytail: prose & label catalogs loaded from terminology_vi.json#hopBanCatalog to keep sovana-solver < 25 KB gzipped
import { BRANCHES_VI, STEMS_VI, floorMod } from 'sovana-geo-time';
import {
  castZiweiChart,
  getSihuaTupleByStem,
  type BaziChartIR,
  type ChartIR,
  type SihuaTransform,
  type ZiweiChartIR,
  type ZiweiPalaceIR,
  type ZiweiSilo,
} from 'sovana-kernel';
import { loadTerminologyVi } from './store.js';
import type {
  HopBanBondType,
  HopBanCrossPhiHoaFlightIR,
  HopBanMode,
  HopBanModeEvaluationIR,
  HopBanOptions,
  HopBanPersonSummaryIR,
  HopBanPillarScoreIR,
  HopBanReportIR,
} from './types.js';

interface HopBanCatalog {
  ratings: readonly [number, 1 | 2 | 3 | 4 | 5, string][];
  archetypes: Readonly<Record<HopBanPersonSummaryIR['archetypeId'], string>>;
  bondTypes: Readonly<Record<HopBanBondType, string>>;
  modeLabels: Readonly<Record<HopBanMode, string>>;
  pillarMeta: Readonly<Record<string, readonly string[]>>;
  templates: readonly string[];
}

const SIHUA: readonly SihuaTransform[] = ['Hóa Lộc', 'Hóa Quyền', 'Hóa Khoa', 'Hóa Kỵ'];
const SAT = new Set(['Kình Dương', 'Đà La', 'Hỏa Tinh', 'Linh Tinh', 'Địa Không', 'Địa Kiếp']);
const CAT = new Set(['Tả Phụ', 'Hữu Bật', 'Văn Xương', 'Văn Khúc', 'Thiên Khôi', 'Thiên Việt', 'Lộc Tồn']);
const DAO = new Set(['Hồng Loan', 'Thiên Hỷ', 'Đào Hoa']);
const GEN: Readonly<Record<string, string>> = { Mộc: 'Hỏa', Hỏa: 'Thổ', Thổ: 'Kim', Kim: 'Thủy', Thủy: 'Mộc' };
const GBY: Readonly<Record<string, string>> = { Hỏa: 'Mộc', Thổ: 'Hỏa', Kim: 'Thổ', Thủy: 'Kim', Mộc: 'Thủy' };
const EL_ORD = Object.keys(GEN);

function getCatalog(): HopBanCatalog {
  try {
    const raw = loadTerminologyVi().hopBanCatalog as HopBanCatalog | undefined;
    if (raw && Array.isArray(raw.templates) && Array.isArray(raw.ratings)) return raw;
  } catch {
    // Fallback if browser initialized without terminologyVi
  }
  return {
    ratings: [[82, 5, '5/5'], [70, 4, '4/5'], [56, 3, '3/5'], [42, 2, '2/5'], [0, 1, '1/5']],
    archetypes: {
      SAT_PHA_THAM: 'Sát Phá Tham',
      TU_PHU_VU_TUONG: 'Tử Phủ Vũ Tướng',
      CO_NGUYET_DONG_LUONG: 'Cơ Nguyệt Đồng Lương',
      CU_NHAT: 'Cự Nhật',
      HON_HOP: 'Hỗn Hợp',
    },
    bondTypes: {
      BINH_HOA_DONG_HANH: 'BINH_HOA_DONG_HANH',
      NGHICH_DUYEN_CAN_TU: 'NGHICH_DUYEN_CAN_TU',
      SONG_LOC_GIAO_DUYEN: 'SONG_LOC_GIAO_DUYEN',
      KHOA_LOC_TUONG_TRO: 'KHOA_LOC_TUONG_TRO',
      QUYEN_LOC_BO_KHUYET: 'QUYEN_LOC_BO_KHUYET',
    },
    modeLabels: { HON_NHAN: 'HON_NHAN', HOP_TAC: 'HOP_TAC', CHA_ME_CON_CAI: 'CHA_ME_CON_CAI' },
    pillarMeta: {},
    templates: [],
  };
}

const fmt = (cat: HopBanCatalog, idx: number, ...args: (string | number)[]): string => {
  const s = cat.templates[idx] ?? `#${idx}`;
  return args.length ? s.replace(/\{(\d+)\}/g, (_, k) => String(args[+k] ?? '')) : s;
};

const clamp = (n: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, Math.round(n)));
const palOf = (z: ZiweiChartIR, name: string): ZiweiPalaceIR =>
  z.palaces.find((p) => p.palaceName === (name === 'Giao Hữu' ? 'Nô Bộc' : name)) ?? z.palaces[z.menhBranch]!;
const majors = (p: ZiweiPalaceIR): string[] => (p.voChinhDieu ? p.borrowedMajorStars : p.majorStars).map((s) => s.name);
const allSt = (p: ZiweiPalaceIR) => [...p.majorStars, ...p.minorStars];
const cnt = (p: ZiweiPalaceIR, s: ReadonlySet<string>): number => allSt(p).filter((x) => s.has(x.name)).length;
const hasSh = (p: ZiweiPalaceIR, t: SihuaTransform): boolean => allSt(p).some((x) => x.sihuaTransform === t);
const hostOf = (z: ZiweiChartIR, star: string): ZiweiPalaceIR =>
  z.palaces.find((p) => allSt(p).some((x) => x.name === star)) ?? z.palaces[z.menhBranch]!;

function triad(z: ZiweiChartIR, b: number, opp = true): Set<string> {
  const s = new Set<string>();
  for (const d of opp ? [0, 4, 8, 6] : [0, 4, 8]) for (const n of majors(z.palaces[floorMod(b + d, 12)]!)) s.add(n);
  return s;
}

function inferDungHy(b: BaziChartIR): [string, string] {
  const ext = (b as BaziChartIR & { phuUcDungThan?: { dungThanElementVi: string; hyThanElementVi: string } }).phuUcDungThan;
  if (ext) return [ext.dungThanElementVi, ext.hyThanElementVi];
  const dm = b.dayMasterElementVi;
  if (b.strengthClass === 'THAN_NHUOC') return [GBY[dm] ?? 'Thủy', dm];
  const o = GEN[dm] ?? 'Mộc';
  return [o, GEN[o] ?? 'Hỏa'];
}

function archOf(z: ZiweiChartIR, cat: HopBanCatalog): Pick<HopBanPersonSummaryIR, 'archetypeId' | 'archetypeLabelVi'> {
  const s = triad(z, z.menhBranch, false);
  const id: HopBanPersonSummaryIR['archetypeId'] =
    s.has('Thất Sát') || s.has('Phá Quân') || s.has('Tham Lang')
      ? 'SAT_PHA_THAM'
      : ['Tử Vi', 'Thiên Phủ', 'Vũ Khúc', 'Thiên Tướng'].filter((x) => s.has(x)).length >= 2
        ? 'TU_PHU_VU_TUONG'
        : ['Thiên Cơ', 'Thái Âm', 'Thiên Đồng', 'Thiên Lương'].filter((x) => s.has(x)).length >= 3
          ? 'CO_NGUYET_DONG_LUONG'
          : s.has('Cự Môn') || s.has('Thái Dương')
            ? 'CU_NHAT'
            : 'HON_HOP';
  return { archetypeId: id, archetypeLabelVi: cat.archetypes[id] ?? id };
}

function summarize(c: ChartIR, z: ZiweiChartIR, label: string, yr: number, cat: HopBanCatalog): HopBanPersonSummaryIR {
  const age = yr - c.temporal.lunarActive.lunarYear + 1;
  const dx = z.palaces.find((p) => age >= p.daiHanStartAge && age <= p.daiHanEndAge) ?? z.palaces[z.menhBranch]!;
  const [dungThanElementVi, hyThanElementVi] = inferDungHy(c.bazi);
  return {
    label,
    gender: c.gender,
    lunarYearCanChiVi: c.temporal.pillars.lunarYearPillar.labelVi,
    cucNameVi: z.cucNameVi,
    napAmVi: z.banMenhNapAmVi,
    ...archOf(z, cat),
    menhBranchVi: z.palaces[z.menhBranch]!.branchVi,
    menhMajorStars: majors(z.palaces[z.menhBranch]!),
    phuTheMajorStars: majors(palOf(z, 'Phu Thê')),
    phucDucMajorStars: majors(palOf(z, 'Phúc Đức')),
    quanLocMajorStars: majors(palOf(z, 'Quan Lộc')),
    taiBachMajorStars: majors(palOf(z, 'Tài Bạch')),
    phuMauMajorStars: majors(palOf(z, 'Phụ Mẫu')),
    tuTucMajorStars: majors(palOf(z, 'Tử Tức')),
    dayMasterVi: c.bazi.dayMasterStemVi,
    dayMasterElementVi: c.bazi.dayMasterElementVi,
    dungThanElementVi,
    hyThanElementVi,
    activeDaiHanRange: age < z.cucNumber ? fmt(cat, 2, Math.max(1, age)) : `${dx.daiHanStartAge}–${dx.daiHanEndAge}t`,
    activeDaiHanPalaceName: dx.palaceName,
  };
}

function buildFlights(
  cA: ChartIR,
  zA: ZiweiChartIR,
  lA: string,
  cB: ChartIR,
  zB: ZiweiChartIR,
  lB: string,
  cat: HopBanCatalog,
): HopBanCrossPhiHoaFlightIR[] {
  const out: HopBanCrossPhiHoaFlightIR[] = [];
  const keyAll = new Set(['Mệnh', 'Phu Thê', 'Phúc Đức', 'Quan Lộc', 'Tài Bạch', 'Điền Trạch', 'Phụ Mẫu', 'Tử Tức']);
  const emit = (dir: 'A_TO_B' | 'B_TO_A', from: string, to: string, stem: number, dst: ZiweiChartIR) => {
    const tup = getSihuaTupleByStem(stem, dst.silo);
    const stemVi = STEMS_VI[stem]!;
    for (let i = 0; i < 4; i++) {
      const tr = SIHUA[i]!;
      const star = tup[i]!;
      const h = hostOf(dst, star);
      const opp = dst.palaces[(h.branchIndex + 6) % 12]!.palaceName;
      const isKey = keyAll.has(h.palaceName);
      let impact: 'CAT' | 'TRUNG' | 'CANH_BAO' = 'TRUNG';
      let noteVi = fmt(cat, 3, from, stemVi, tr, star, h.palaceName, to);
      if ((tr === 'Hóa Lộc' || tr === 'Hóa Khoa') && isKey) {
        impact = 'CAT';
        noteVi = fmt(cat, 4, from, tr, star, h.palaceName, to);
      } else if (
        tr === 'Hóa Kỵ' &&
        (['Mệnh', 'Phu Thê', 'Quan Lộc', 'Tài Bạch', 'Phụ Mẫu', 'Tử Tức'].includes(h.palaceName) ||
          ['Mệnh', 'Phu Thê', 'Phụ Mẫu', 'Tử Tức'].includes(opp))
      ) {
        impact = 'CANH_BAO';
        noteVi = fmt(cat, 5, from, star, h.palaceName, opp, to);
      }
      out.push({
        direction: dir,
        fromPersonLabel: from,
        toPersonLabel: to,
        stemIndex: stem,
        stemVi,
        transform: tr,
        starName: star,
        targetBranchIndex: h.branchIndex,
        targetBranchVi: h.branchVi,
        targetPalaceName: h.palaceName,
        impact,
        noteVi,
      });
    }
  };
  emit('A_TO_B', lA, lB, cA.temporal.pillars.lunarYearPillar.stemIndex, zB);
  emit('B_TO_A', lB, lA, cB.temporal.pillars.lunarYearPillar.stemIndex, zA);
  return out;
}

function dxGrade(z: ZiweiChartIR, birthYr: number, yr: number): 0 | 1 | 2 {
  const age = Math.max(1, yr - birthYr + 1);
  const dx = z.palaces.find((p) => age >= p.daiHanStartAge && age <= p.daiHanEndAge) ?? z.palaces[z.menhBranch]!;
  const m = dx.voChinhDieu ? dx.borrowedMajorStars : dx.majorStars;
  const bright = m.some((s) => s.brightness === 'Miếu' || s.brightness === 'Vượng' || s.brightness === 'Đắc');
  const sat = cnt(dx, SAT);
  const ky = hasSh(dx, 'Hóa Kỵ');
  const cat = cnt(dx, CAT) >= 1 || hasSh(dx, 'Hóa Lộc') || hasSh(dx, 'Hóa Quyền') || hasSh(dx, 'Hóa Khoa');
  return (bright || cat) && sat <= 1 && !ky ? 2 : ky || sat >= 2 ? 0 : 1;
}

function strongEls(b: BaziChartIR): Set<string> {
  const e = Object.entries(b.elementScoresBps).sort((a, c) => c[1] - a[1] || EL_ORD.indexOf(a[0]) - EL_ORD.indexOf(c[0]));
  const s = new Set([b.dayMasterElementVi]);
  for (const x of e.slice(0, 2)) if (x[1] >= 2200) s.add(x[0]);
  return s;
}

function evalMode(
  mode: HopBanMode,
  cA: ChartIR,
  zA: ZiweiChartIR,
  sA: HopBanPersonSummaryIR,
  cB: ChartIR,
  zB: ZiweiChartIR,
  sB: HopBanPersonSummaryIR,
  flights: readonly HopBanCrossPhiHoaFlightIR[],
  yr: number,
  cat: HopBanCatalog,
): HopBanModeEvaluationIR {
  const mar = mode === 'HON_NHAN';
  const fam = mode === 'CHA_ME_CON_CAI';
  const tA = triad(zA, zA.menhBranch);
  const tB = triad(zB, zB.menhBranch);
  const [aA, aB] = [sA.archetypeId, sB.archetypeId];
  const t = (idx: number, ...args: (string | number)[]) => fmt(cat, idx, ...args);
  const mk = (
    id: HopBanPillarScoreIR['id'],
    metaKey: string,
    score: number,
    maxScore: number,
    th: [number, number],
    h: string[],
    c: string[],
    fixedTitle?: string,
    fixedVerdict?: string,
  ): HopBanPillarScoreIR => {
    const m = cat.pillarMeta[metaKey] ?? [id, id, id, id];
    const titleVi = fixedTitle ?? m[0] ?? id;
    const verdictVi = fixedVerdict ?? (score >= th[0] ? (m[1] ?? '') : score >= th[1] ? (m[2] ?? '') : (m[3] ?? ''));
    return { id, titleVi, score, maxScore, verdictVi, highlightsVi: h, cautionsVi: c };
  };

  let p1 = 15;
  const p1H: string[] = [];
  const p1C: string[] = [];
  if (aA === aB) {
    if (aA === 'SAT_PHA_THAM') {
      p1 = mar ? 11 : fam ? 13 : 15;
      (mar || fam ? p1C : p1H).push(t(mar ? 6 : fam ? 50 : 7));
    } else {
      p1 = 17;
      p1H.push(t(8, sA.archetypeLabelVi.split(' (')[0]!));
    }
  } else if ((aA === 'TU_PHU_VU_TUONG' && aB === 'CO_NGUYET_DONG_LUONG') || (aB === 'TU_PHU_VU_TUONG' && aA === 'CO_NGUYET_DONG_LUONG')) {
    p1 = 18;
    p1H.push(t(9));
  } else if (aA === 'SAT_PHA_THAM' || aB === 'SAT_PHA_THAM') {
    p1 = 16;
    p1H.push(t(10));
  } else {
    p1H.push(t(11, sA.label, sB.label));
  }
  const ph = (z: ZiweiChartIR) => cnt(palOf(z, 'Phúc Đức'), SAT) + (hasSh(palOf(z, 'Phúc Đức'), 'Hóa Kỵ') ? 1 : 0);
  const [plA, plB] = [ph(zA), ph(zB)];
  if (plA <= 1 && plB <= 1) { p1 += 2; p1H.push(t(12)); }
  else if (plA >= 2 && plB >= 2) { p1 -= 2; p1C.push(t(13)); }
  p1 = clamp(p1, 4, 20);

  let p2 = 14;
  const p2H: string[] = [];
  const p2C: string[] = [];
  if (mar) {
    const mA = new Set(sA.menhMajorStars);
    const mB = new Set(sB.menhMajorStars);
    const abM = sA.phuTheMajorStars.some((s) => mB.has(s));
    const baM = sB.phuTheMajorStars.some((s) => mA.has(s));
    const abT = sA.phuTheMajorStars.some((s) => tB.has(s));
    const baT = sB.phuTheMajorStars.some((s) => tA.has(s));
    if (abM && baM) { p2 += 9; p2H.push(t(14)); }
    else if (abM || baM) { p2 += 6; p2H.push(t(15)); }
    else if (abT && baT) { p2 += 5; p2H.push(t(16)); }
    else if (abT || baT) { p2 += 2; p2H.push(t(17)); }
    for (const [c, z, lb] of [[cA, zA, sA.label], [cB, zB, sB.label]] as const) {
      const tg = c.gender === 'female' ? 'Thái Dương' : 'Thái Âm';
      const st = allSt(hostOf(z, tg)).find((x) => x.name === tg);
      if (st && (st.brightness === 'Miếu' || st.brightness === 'Vượng')) { p2 += 1; p2H.push(t(18, tg, lb, st.brightness)); }
      else if (st?.sihuaTransform === 'Hóa Kỵ' && st.brightness === 'Hãm') { p2 -= 2; p2C.push(t(19, tg, lb)); }
      const pt = palOf(z, 'Phu Thê');
      if (hasSh(pt, 'Hóa Kỵ') || cnt(pt, SAT) >= 2) { p2 -= 2; p2C.push(t(20, lb)); }
    }
  } else if (fam) {
    const mA = new Set(sA.menhMajorStars);
    const mB = new Set(sB.menhMajorStars);
    const aTuM = sA.tuTucMajorStars.some((s) => mB.has(s));
    const bPhM = sB.phuMauMajorStars.some((s) => mA.has(s));
    const bTuM = sB.tuTucMajorStars.some((s) => mA.has(s));
    const aPhM = sA.phuMauMajorStars.some((s) => mB.has(s));
    const aTuT = sA.tuTucMajorStars.some((s) => tB.has(s));
    const bPhT = sB.phuMauMajorStars.some((s) => tA.has(s));
    const bTuT = sB.tuTucMajorStars.some((s) => tA.has(s));
    const aPhT = sA.phuMauMajorStars.some((s) => tB.has(s));
    if ((aTuM && bPhM) || (bTuM && aPhM)) { p2 += 9; p2H.push(t(51)); }
    else if (aTuM || bPhM || bTuM || aPhM) { p2 += 6; p2H.push(t(52)); }
    else if ((aTuT && bPhT) || (bTuT && aPhT)) { p2 += 5; p2H.push(t(53)); }
    else if (aTuT || bPhT || bTuT || aPhT) { p2 += 2; p2H.push(t(54)); }
    for (const [z, lb] of [[zA, sA.label], [zB, sB.label]] as const) {
      const pm = palOf(z, 'Phụ Mẫu');
      const tt = palOf(z, 'Tử Tức');
      const ky = hasSh(pm, 'Hóa Kỵ') || hasSh(tt, 'Hóa Kỵ');
      const warm = [...majors(pm), ...majors(tt)].some((x) => x === 'Thiên Đồng' || x === 'Thiên Lương');
      if ((cnt(pm, CAT) + cnt(tt, CAT) >= 2 || warm) && !ky) { p2 += 2; p2H.push(t(55, lb)); }
      if (ky || cnt(pm, SAT) >= 2 || cnt(tt, SAT) >= 2) { p2 -= 2; p2C.push(t(56, lb)); }
    }
  } else {
    const ab = [...sA.quanLocMajorStars, ...sA.taiBachMajorStars].some((s) => tB.has(s));
    const ba = [...sB.quanLocMajorStars, ...sB.taiBachMajorStars].some((s) => tA.has(s));
    if (ab && ba) { p2 += 7; p2H.push(t(21)); }
    else if (ab || ba) { p2 += 4; p2H.push(t(22)); }
    for (const [z, lb] of [[zA, sA.label], [zB, sB.label]] as const) {
      const nb = palOf(z, 'Nô Bộc');
      const hd = palOf(z, 'Huynh Đệ');
      const ky = hasSh(nb, 'Hóa Kỵ') || hasSh(hd, 'Hóa Kỵ');
      if (cnt(nb, CAT) + cnt(hd, CAT) >= 2 && !ky) { p2 += 2; p2H.push(t(23, lb)); }
      if (ky || (majors(nb).includes('Cự Môn') && cnt(nb, SAT) >= 1)) { p2 -= 2; p2C.push(t(24, lb)); }
    }
  }
  p2 = clamp(p2, 5, 25);

  let p3 = 15;
  const p3H: string[] = [];
  const p3C: string[] = [];
  const kPal = new Set(
    mar
      ? ['Mệnh', 'Phu Thê', 'Phúc Đức', 'Điền Trạch', 'Tài Bạch']
      : fam
        ? ['Mệnh', 'Phụ Mẫu', 'Tử Tức', 'Phúc Đức', 'Điền Trạch']
        : ['Mệnh', 'Quan Lộc', 'Tài Bạch', 'Thiên Di', 'Nô Bộc'],
  );
  let [lkAB, lkBA, qn] = [0, 0, 0];
  let [kyAB, kyBA] = [false, false];
  for (const fl of flights) {
    const opp = (fl.direction === 'A_TO_B' ? zB : zA).palaces[(fl.targetBranchIndex + 6) % 12]!.palaceName;
    if ((fl.transform === 'Hóa Lộc' || fl.transform === 'Hóa Khoa') && kPal.has(fl.targetPalaceName)) {
      p3 += fl.transform === 'Hóa Lộc' ? 4 : 3;
      if (fl.direction === 'A_TO_B') lkAB++; else lkBA++;
      p3H.push(fl.noteVi);
    } else if (fl.transform === 'Hóa Quyền' && kPal.has(fl.targetPalaceName)) {
      p3 += 2; qn++; p3H.push(fl.noteVi);
    } else if (
      fl.transform === 'Hóa Kỵ' &&
      (kPal.has(fl.targetPalaceName) ||
        opp === 'Mệnh' ||
        (mar ? opp === 'Phu Thê' : fam ? opp === 'Phụ Mẫu' || opp === 'Tử Tức' : opp === 'Quan Lộc' || opp === 'Tài Bạch'))
    ) {
      p3 -= 4;
      if (fl.direction === 'A_TO_B') kyAB = true; else kyBA = true;
      p3C.push(fl.noteVi);
    }
  }
  p3 = clamp(p3, 4, 25);

  let bondType: HopBanBondType = 'BINH_HOA_DONG_HANH';
  if (kyAB && kyBA && lkAB + lkBA === 0) bondType = 'NGHICH_DUYEN_CAN_TU';
  else if (lkAB >= 1 && lkBA >= 1) bondType = 'SONG_LOC_GIAO_DUYEN';
  else if (lkAB + lkBA >= 2) bondType = 'KHOA_LOC_TUONG_TRO';
  else if (qn >= 1 && lkAB + lkBA >= 1) bondType = 'QUYEN_LOC_BO_KHUYET';
  const bondTypeLabelVi = cat.bondTypes[bondType] ?? bondType;

  let p4 = 8;
  const p4H: string[] = [];
  const p4C: string[] = [];
  const [elA, elB] = [cA.bazi.dayMasterElementVi, cB.bazi.dayMasterElementVi];
  if (Math.abs(cA.bazi.dayMasterStemIndex - cB.bazi.dayMasterStemIndex) === 5) {
    p4 += 4; p4H.push(t(25, sA.dayMasterVi, sB.dayMasterVi));
  } else if (GEN[elA] === elB || GEN[elB] === elA) {
    p4 += 2; p4H.push(t(26, elA, elB));
  }
  const [dA, dB] = [cA.bazi.dayPillar.pillar.branchIndex, cB.bazi.dayPillar.pillar.branchIndex];
  const diff = floorMod(dA - dB, 12);
  if (floorMod(dA + dB, 12) === 1 || diff === 4 || diff === 8) {
    p4 += 2; p4H.push(t(27, BRANCHES_VI[dA]!, BRANCHES_VI[dB]!));
  } else if (diff === 6) {
    p4 -= 2; p4C.push(t(28, BRANCHES_VI[dA]!, BRANCHES_VI[dB]!));
  }
  const [stA, stB] = [strongEls(cA.bazi), strongEls(cB.bazi)];
  const abH = stA.has(sB.dungThanElementVi) || stA.has(sB.hyThanElementVi);
  const baH = stB.has(sA.dungThanElementVi) || stB.has(sA.hyThanElementVi);
  if (abH && baH) { p4 += 3; p4H.push(t(29, sA.dungThanElementVi, sB.dungThanElementVi)); }
  else if (abH || baH) { p4 += 2; p4H.push(t(30, abH ? sA.label : sB.label, abH ? sB.dungThanElementVi : sA.dungThanElementVi)); }
  p4 = clamp(p4, 3, 15);

  let p5 = 11;
  const p5H: string[] = [];
  const p5C: string[] = [];
  const [gA, gB] = [dxGrade(zA, cA.temporal.lunarActive.lunarYear, yr), dxGrade(zB, cB.temporal.lunarActive.lunarYear, yr)];
  if (gA === 2 && gB === 2) { p5 = 14; p5H.push(t(31, yr)); }
  else if (gA === 0 && gB === 0) { p5 = 7; p5C.push(t(32, yr)); }
  else if (gA === 2 || gB === 2) { p5 = 12; p5H.push(t(33, gA === 2 ? sA.label : sB.label)); }
  else { p5H.push(t(34)); }
  const tyB = floorMod(yr - 4, 12);
  const [lnA, lnB] = [zA.palaces[tyB]!.palaceName, zB.palaces[tyB]!.palaceName];
  if (mar && (lnA === 'Phu Thê' || lnB === 'Phu Thê' || cnt(zA.palaces[tyB]!, DAO) > 0 || cnt(zB.palaces[tyB]!, DAO) > 0)) {
    p5 = clamp(p5 + 1, 4, 15); p5H.push(t(35, yr));
  } else if (fam && ['Phụ Mẫu', 'Tử Tức', 'Điền Trạch', 'Phúc Đức'].some((n) => lnA === n || lnB === n)) {
    p5 = clamp(p5 + 1, 4, 15); p5H.push(t(57, yr));
  } else if (!mar && !fam && ['Quan Lộc', 'Tài Bạch'].some((n) => lnA === n || lnB === n)) {
    p5 = clamp(p5 + 1, 4, 15); p5H.push(t(36, yr));
  }

  const p5Title = (cat.pillarMeta.dong_pha_dai_han_luu_nien?.[0] ?? '{0}').replace('{0}', String(yr));
  const p2Key = mar
    ? 'doi_chieu_cung_chuyen_trach_hon_nhan'
    : fam
      ? 'doi_chieu_cung_chuyen_trach_cha_me_con_cai'
      : 'doi_chieu_cung_chuyen_trach_hop_tac';
  const pillars: HopBanPillarScoreIR[] = [
    mk('cot_cach_menh_phuc', 'cot_cach_menh_phuc', p1, 20, [16, 13], p1H, p1C),
    mk('doi_chieu_cung_chuyen_trach', p2Key, p2, 25, [20, 15], p2H, p2C),
    mk('phi_hoa_tuong_tac_cheo', 'phi_hoa_tuong_tac_cheo', p3, 25, [20, 15], p3H, p3C, undefined, bondTypeLabelVi),
    mk('bo_khuyet_bat_tu_ngu_hanh', 'bo_khuyet_bat_tu_ngu_hanh', p4, 15, [12, 9], p4H, p4C),
    mk('dong_pha_dai_han_luu_nien', 'dong_pha_dai_han_luu_nien', p5, 15, [13, 10], p5H, p5C, p5Title),
  ];

  const totalScore = clamp(p1 + p2 + p3 + p4 + p5, 15, 99);
  const [, starRating, ratingLabelVi] = cat.ratings.find(([min]) => totalScore >= min) ?? cat.ratings[cat.ratings.length - 1]!;
  const strengthsVi = pillars.flatMap((p) => p.highlightsVi).slice(0, 5);
  const frictionPointsVi = pillars.flatMap((p) => p.cautionsVi).slice(0, 4);

  return {
    mode,
    modeLabelVi: cat.modeLabels[mode] ?? mode,
    totalScore,
    starRating,
    ratingLabelVi,
    bondType,
    bondTypeLabelVi,
    headlineVi: t(37, t(mar ? 38 : fam ? 58 : 39), sA.label, sB.label, totalScore, ratingLabelVi, bondTypeLabelVi),
    pillars,
    strengthsVi,
    frictionPointsVi,
    actionableAdviceVi: mar
      ? [t(40), t(kyAB || kyBA ? 41 : 42), t(43, sA.label, sA.archetypeLabelVi.split(' (')[0]!, sB.label, sB.archetypeLabelVi.split(' (')[0]!)]
      : fam
        ? [t(59), t(kyAB || kyBA ? 60 : 61), t(63, sA.label, sA.archetypeLabelVi.split(' (')[0]!, sB.label, sB.archetypeLabelVi.split(' (')[0]!)]
        : [t(44), t(frictionPointsVi.length > 0 ? 45 : 46), t(47, yr)],
    bestTimingHintVi: t(mar ? 48 : fam ? 62 : 49, yr, yr + 2),
  };
}

export function evaluateHopBan(chartA: ChartIR, chartB: ChartIR, options?: HopBanOptions): HopBanReportIR {
  const cat = getCatalog();
  const rawSilo: unknown = options?.silo;
  if (rawSilo !== undefined && rawSilo !== 'nam-phai' && rawSilo !== 'toan-thu' && rawSilo !== 'bac-phai-phi-tinh') {
    throw new RangeError(
      `Invalid silo: ${rawSilo === null ? 'null' : typeof rawSilo === 'string' || typeof rawSilo === 'number' || typeof rawSilo === 'boolean' ? String(rawSilo) : typeof rawSilo}`,
    );
  }
  const silo: ZiweiSilo = rawSilo ?? 'nam-phai';
  const pickZw = (c: ChartIR): ZiweiChartIR =>
    silo === 'nam-phai'
      ? c.ziweiNamPhai
      : silo === 'toan-thu'
        ? c.ziweiToanThu
        : (c.ziweiBacPhaiPhiTinh ??
          castZiweiChart(c.temporal, c.gender, 'bac-phai-phi-tinh', c.ziweiNamPhai.luuNien?.targetYear));
  const zA = pickZw(chartA);
  const zB = pickZw(chartB);
  const rawYr: unknown = options?.targetYear;
  if (rawYr !== undefined && (typeof rawYr !== 'number' || !Number.isInteger(rawYr))) {
    throw new RangeError(`Invalid targetYear: ${rawYr === null ? 'null' : typeof rawYr === 'number' ? rawYr : typeof rawYr}`);
  }
  const targetYear = rawYr ?? zA.luuNien?.targetYear ?? zB.luuNien?.targetYear ?? new Date(Date.now() + 7 * 3600_000).getUTCFullYear();
  const labelA = (typeof options?.labelA === 'string' ? options.labelA.trim() : '') || fmt(cat, 0);
  const labelB = (typeof options?.labelB === 'string' ? options.labelB.trim() : '') || fmt(cat, 1);
  const personA = summarize(chartA, zA, labelA, targetYear, cat);
  const personB = summarize(chartB, zB, labelB, targetYear, cat);
  const crossPhiHoaFlights = buildFlights(chartA, zA, labelA, chartB, zB, labelB, cat);
  return {
    schemaVersion: '1.0.0',
    silo,
    targetYear,
    personA,
    personB,
    crossPhiHoaFlights,
    honNhan: evalMode('HON_NHAN', chartA, zA, personA, chartB, zB, personB, crossPhiHoaFlights, targetYear, cat),
    hopTac: evalMode('HOP_TAC', chartA, zA, personA, chartB, zB, personB, crossPhiHoaFlights, targetYear, cat),
    chaMeConCai: evalMode('CHA_ME_CON_CAI', chartA, zA, personA, chartB, zB, personB, crossPhiHoaFlights, targetYear, cat),
  };
}
