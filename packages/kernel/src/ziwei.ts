import { BRANCHES_VI, STEMS_VI, floorMod, type NormalizedBirthTemporal } from 'sovana-geo-time';
import { loadBaziAxiom, loadZiweiAxiom } from './store.js';
import type {
  Gender, SihuaTransform, ZiweiChartIR, ZiweiLuuNienIR, ZiweiPalaceIR,
  ZiweiSilo, ZiweiStarCategory, ZiweiStarIR, ZiweiThaiTueTuLinhIR,
} from './types.js';

export const sexagenaryIndex = (stemIndex: number, branchIndex: number) => floorMod(6 * stemIndex - 5 * branchIndex, 60);
export const compareCodePoint = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
const cmpStar = (a: ZiweiStarIR, b: ZiweiStarIR) => compareCodePoint(a.name, b.name);
const a12 = (x: number) => ((x % 12) + 12) % 12;
const hlStarts = (y: number, np: boolean): readonly [number, number] => ([[2, 10], np ? [10, 3] : [3, 10], [1, 3], [9, 10]] as [number, number][])[y % 4]!;
const tmBr = (y: number) => [2, 11, 8, 5][y % 4]!;

function addZw(bk: ZiweiStarIR[][], tbl: Record<string, (string | null)[]>, name: string, br: number, cat: ZiweiStarCategory, sh: readonly string[], SH: readonly SihuaTransform[]): void {
  const row = tbl[name], si = sh.indexOf(name);
  bk[br]!.push({ name, category: cat, brightness: row ? (row[br] ?? null) : null, sihuaTransform: si >= 0 ? SH[si]! : null });
}

export function castZiweiChart(temporal: NormalizedBirthTemporal, gender: Gender, silo: ZiweiSilo, targetYear?: number): ZiweiChartIR {
  if (gender !== 'male' && gender !== 'female') throw new RangeError(`Invalid gender: ${String(gender)}`);
  if (silo !== 'nam-phai' && silo !== 'toan-thu' && silo !== 'bac-phai-phi-tinh') throw new RangeError(`Invalid Ziwei silo: ${String(silo)}`);

  const ax = loadZiweiAxiom(silo), bz = loadBaziAxiom(), zm = bz.ziweiMeta!, M = zm.minors, SH = zm.sihua;
  const m = temporal.lunarActive.effectiveLunarMonth, d = temporal.lunarActive.lunarDay, m1 = m - 1, d1 = d - 1;
  const yS = temporal.pillars.lunarYearPillar.stemIndex, yB = temporal.pillars.lunarYearPillar.branchIndex, hB = temporal.effectiveShichenBranch ?? temporal.trueSolarTime.shichenBranch;
  const isYang = yS % 2 === 0, direction: 1 | -1 = isYang === (gender === 'male') ? 1 : -1;
  const yinYangLabelVi = `${isYang ? 'Dương' : 'Âm'} ${gender === 'male' ? 'Nam' : 'Nữ'}`;
  const menhB = a12(2 + m1 - hB), thanB = a12(2 + m1 + hB), tigerS = ((yS % 5) * 2 + 2) % 10;
  const cucNumber = bz.napAm60[sexagenaryIndex((tigerS + a12(menhB - 2)) % 10, menhB)]!.cucNumber, cucNameVi = zm.cucNames[String(cucNumber)]!, banMenhNapAmVi = bz.napAm60[sexagenaryIndex(yS, yB)]!.napAmVi;
  const rem = d % cucNumber, x = rem === 0 ? 0 : cucNumber - rem, q = Math.trunc((d + x) / cucNumber);
  const tuViB = a12(2 + q - 1 + (x % 2 === 0 ? x : -x)), thienPhuB = a12(4 - tuViB), shTup = ax.sihuaByStem[String(yS)]!;
  const maj: ZiweiStarIR[][] = [[], [], [], [], [], [], [], [], [], [], [], []], min: ZiweiStarIR[][] = [[], [], [], [], [], [], [], [], [], [], [], []];

  for (const [st, off] of zm.tuVi) addZw(maj, ax.majorStarBrightnessByBranch, st, a12(tuViB + off), 'major', shTup, SH);
  for (const [st, off] of zm.thienPhu) addZw(maj, ax.majorStarBrightnessByBranch, st, a12(thienPhuB + off), 'major', shTup, SH);

  const isNp = silo === 'nam-phai', isTt = silo === 'toan-thu';
  const tp = a12(4 + m1), hb = a12(10 - m1), vk = a12(4 + hB), vx = a12(10 - hB), lt = ax.locTonByStem[yS]!;
  const [khoi, viet] = ax.thienKhoiVietByStem[yS]!, [hs, ls] = hlStarts(yB, isNp), tm = tmBr(yB), hl = a12(3 - yB), aq = a12(vx + d - 2), ct = a12(Math.trunc(((yB + 1) % 12) / 3) * 3 + 2);
  const brs = [
    tp, hb, vk, vx, lt, a12(lt + 1), a12(lt - 1), khoi, viet, a12(11 + hB), a12(11 - hB), a12(hs + (isTt ? hB : direction * hB)), a12(ls + (isTt ? hB : -direction * hB)),
    tm, hl, a12(hl + 6), a12(9 + m1), a12(1 + m1), a12(yB + 1), isNp ? a12(5 + yB) : yB, a12(9 + yB), a12(4 + yB), a12(10 - yB), a12(10 - yB),
    a12(tp + d1), a12(hb - d1), aq, a12(2 - aq), a12(6 + yB), a12(6 - yB), a12(menhB + yB), a12(thanB + yB), zm.quans[yS]!, zm.phucs[yS]!, a12(1 + m1),
    ct, a12(ct - 4), a12(lt + 3), a12(lt + 5), a12(lt + 8), a12(6 + hB), a12(2 + hB), a12(8 + m1), a12(7 + m1), 4, 10, a12(menhB + 5), a12(menhB + 7),
    a12(tm + 2), a12(tm + 3), a12(tm + 7), (isNp ? (zm.toaisNamPhai ?? [9, 1, 5]) : zm.toais)[yB % 3]!, a12(yB - m1 + hB), zm.has[yS]!, zm.trus[yS]!,
  ];
  const mc = zm.minCats!;
  for (let i = 0; i < brs.length; i++) if (i !== 18 || silo !== 'bac-phai-phi-tinh') addZw(min, ax.minorStarBrightnessByBranch, M[i]!, brs[i]!, mc[i] === 's' ? 'sha' : 'auxiliary', shTup, SH);

  const endB = a12(yB + 9 - yS), tuanTrungBranches: [number, number] = [a12(endB + 1), a12(endB + 2)], trietLoBranches = ax.trietByStemPair[String(yS % 5)]!;
  const khoiTH = a12(10 - 3 * yB), gSign = gender === 'male' ? 1 : -1, tsStart = ax.trangSinhStartByCuc[String(cucNumber)]!;

  const palaces: ZiweiPalaceIR[] = [];
  for (let b = 0; b < 12; b++) {
    const sIdx = (tigerS + a12(b - 2)) % 10, daiHanStartAge = cucNumber + a12(direction * (b - menhB)) * 10, tieuHanBranchIndex = a12(yB + gSign * a12(b - khoiTH));
    const thaiTueStar = ax.thaiTueRing[a12(b - yB)]!, trangSinhStar = ax.trangSinhStages[a12(direction * (b - tsStart))]!, bacSyStar = ax.bacSyRing[a12(direction * (b - lt))]!;
    addZw(min, ax.minorStarBrightnessByBranch, thaiTueStar, b, 'ring', shTup, SH);
    addZw(min, ax.minorStarBrightnessByBranch, trangSinhStar, b, 'ring', shTup, SH);
    addZw(min, ax.minorStarBrightnessByBranch, bacSyStar, b, 'ring', shTup, SH);
    const majorStars = maj[b]!, minorStars = min[b]!;
    if (majorStars.length > 1) majorStars.sort(cmpStar);
    if (minorStars.length > 1) minorStars.sort(cmpStar);
    const tuanTrung = b === tuanTrungBranches[0] || b === tuanTrungBranches[1], trietLo = b === trietLoBranches[0] || b === trietLoBranches[1];
    const tamKhongTypes: string[] = [], tuLinhPresent: string[] = [];
    if (tuanTrung) tamKhongTypes.push('Tuần'); if (trietLo) tamKhongTypes.push('Triệt');
    for (let si = 0; si < minorStars.length; si++) {
      const s = minorStars[si]!;
      if (s.name === M[18] || s.name === M[10]) tamKhongTypes.push(s.name);
      if (zm.tuLinh.includes(s.name)) tuLinhPresent.push(s.name);
    }
    if (tamKhongTypes.length > 1) tamKhongTypes.sort(compareCodePoint);
    palaces.push({
      branchIndex: b, branchVi: BRANCHES_VI[b]!, stemIndex: sIdx, stemVi: STEMS_VI[sIdx]!, palaceName: ax.palaceOrderCounterClockwise[a12(menhB - b)]!,
      isMenh: b === menhB, isThan: b === thanB, tuanTrung, trietLo, daiHanStartAge, daiHanEndAge: daiHanStartAge + 9,
      tieuHanBranchIndex, tieuHanBranchVi: BRANCHES_VI[tieuHanBranchIndex]!, thaiTueStar, trangSinhStar, bacSyStar,
      majorStars, minorStars, voChinhDieu: !majorStars.length, borrowedMajorStars: [], tamKhongTypes, tuLinhPresent,
    });
  }
  for (const p of palaces) if (p.voChinhDieu) p.borrowedMajorStars = palaces[(p.branchIndex + 6) % 12]!.majorStars.map((s) => ({ ...s }));

  const thS = new Set<string>();
  for (const br of [menhB, (menhB + 4) % 12, (menhB + 8) % 12]) for (const st of palaces[br]!.tuLinhPresent) thS.add(st);
  const tpS = new Set<string>(thS);
  for (const st of palaces[(menhB + 6) % 12]!.tuLinhPresent) tpS.add(st);
  const mTH = Array.from(thS).sort(compareCodePoint), mTP = Array.from(tpS).sort(compareCodePoint), mInTT = a12(menhB - yB) % 4 === 0, fullTH = mTH.length === 4;
  const thaiTueTamHopTuLinh: ZiweiThaiTueTuLinhIR = {
    menhInThaiTueTamHop: mInTT, thanInThaiTueTamHop: a12(thanB - yB) % 4 === 0, menhTamHopTuLinhStars: mTH,
    menhTamPhuongTuLinhStars: mTP, hasFullTuLinhInMenhTamHop: fullTH, hasFullTuLinhInMenhTamPhuong: mTP.length === 4, isThaiTueTuLinhWay: mInTT && fullTH,
  };

  let luuNien: ZiweiLuuNienIR | null = null;
  if (targetYear !== undefined) {
    if (!Number.isInteger(targetYear)) throw new RangeError(`targetYear must be integer; got ${targetYear}`);
    const tyS = floorMod(targetYear - 4, 10), tyB = floorMod(targetYear - 4, 12), nom = targetYear - temporal.lunarActive.lunarYear + 1;
    const thPal = a12(khoiTH + gSign * a12(tyB - yB)), actDx = palaces.find((p) => nom >= p.daiHanStartAge && nom <= p.daiHanEndAge), lLoc = ax.locTonByStem[tyS]!;
    const luuDongTinhByBranch: string[][] = [[], [], [], [], [], [], [], [], [], [], [], []], L = zm.luuStars;
    [tyB, a12(tyB + 2), a12(tyB + 8), a12(6 - tyB), a12(6 + tyB), lLoc, a12(lLoc + 1), a12(lLoc - 1), tmBr(tyB)].forEach((br, idx) => luuDongTinhByBranch[br]!.push(L[idx]!));
    for (const bk of luuDongTinhByBranch) if (bk.length > 1) bk.sort(compareCodePoint);
    const luuNienSihua = ax.sihuaByStem[String(tyS)]!.map((starName, i) => {
      const h = palaces.find((p) => p.majorStars.some((s) => s.name === starName) || p.minorStars.some((s) => s.name === starName))!;
      return { transform: SH[i]!, starName, branchIndex: h.branchIndex, palaceName: h.palaceName };
    });
    const m1B = a12(thPal - m1 + hB), nguyetHan = [];
    for (let idx = 0; idx < 12; idx++) { const bIdx = a12(m1B + idx), pal = palaces[bIdx]!; nguyetHan.push({ lunarMonth: idx + 1, branchIndex: bIdx, branchVi: pal.branchVi, palaceName: pal.palaceName }); }
    luuNien = {
      targetYear, yearStemIndex: tyS, yearBranchIndex: tyB, yearCanChiVi: `${STEMS_VI[tyS]} ${BRANCHES_VI[tyB]}`, nominalAge: nom,
      luuNienPalaceBranch: tyB, tieuHanPalaceBranch: thPal, activeDaiHanPalaceBranch: actDx ? actDx.branchIndex : null,
      luuDongTinhByBranch, luuNienSihua, nguyetHan,
    };
  }
  return {
    silo, siloNameVi: ax.nameVi, gender, yinYangLabelVi, direction, menhBranch: menhB, thanBranch: thanB,
    menhChuStar: ax.menhChuByBranch[menhB]!, thanChuStar: ax.thanChuByBranch[yB]!, cucNumber, cucNameVi,
    banMenhNapAmVi, tuViBranch: tuViB, thienPhuBranch: thienPhuB, tuanTrungBranches, trietLoBranches, palaces, thaiTueTamHopTuLinh, luuNien,
  };
}
