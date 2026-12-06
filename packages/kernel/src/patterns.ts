import { floorMod } from 'sovana-geo-time';
import { loadZiweiPatternCatalog } from './store.js';
import type { SihuaTransform, ZiweiChartIR, ZiweiDinhTapHitIR, ZiweiDinhTapReportIR, ZiweiPalaceIR, ZiweiPatternLevel, ZiweiStarIR, ZiweiStructuredPatternIR } from './types.js';

const TU_MO = new Set([1, 4, 7, 10]);
const TC: Exclude<ZiweiPatternLevel, 'PHA_CACH'> = 'THUONG_CACH', CC: Exclude<ZiweiPatternLevel, 'PHA_CACH'> = 'CAT_CACH', TR: Exclude<ZiweiPatternLevel, 'PHA_CACH'> = 'TRUNG_CACH';
const findStar = (p: ZiweiPalaceIR, n: string): ZiweiStarIR | undefined => p.majorStars.find((s) => s.name === n) ?? p.minorStars.find((s) => s.name === n);
const hasStar = (p: ZiweiPalaceIR, n: string) => findStar(p, n) !== undefined;
const findPal = (c: ZiweiChartIR, n: string) => c.palaces.find((p) => hasStar(p, n));
const sfBrs = (b: number): [number, number, number, number] => { const x = floorMod(b, 12); return [x, (x + 4) % 12, (x + 8) % 12, (x + 6) % 12]; };
const clamp = (prev: ZiweiPalaceIR, nxt: ZiweiPalaceIR, a: string, b: string) => (hasStar(prev, a) && hasStar(nxt, b)) || (hasStar(prev, b) && hasStar(nxt, a));
const palSh = (p: ZiweiPalaceIR, t: SihuaTransform) => p.majorStars.some((s) => s.sihuaTransform === t) || p.minorStars.some((s) => s.sihuaTransform === t);
const sfSh = (c: ZiweiChartIR, t: SihuaTransform, b = c.menhBranch) => sfBrs(b).some((idx) => palSh(c.palaces[idx]!, t));
const cntP = (p: ZiweiPalaceIR, l: readonly string[]) => l.reduce((n, st) => n + (hasStar(p, st) ? 1 : 0), 0);
const cntSf = (c: ZiweiChartIR, l: readonly string[], b = c.menhBranch) => sfBrs(b).reduce((n, idx) => n + cntP(c.palaces[idx]!, l), 0);
const tier = (base: Exclude<ZiweiPatternLevel, 'PHA_CACH'>, bn: string[], br: string[]): ZiweiPatternLevel =>
  base === 'CANH_BAO' ? (bn.length >= 2 && !br.length ? TR : 'CANH_BAO')
    : br.length ? 'PHA_CACH' : base === CC && bn.length >= 2 ? TC : base === TR && bn.length >= 1 ? CC : base;
const mkC = (cls: readonly string[]) => (i: number, ...a: (string | number)[]) => {
  const s = cls[i] ?? ''; return a.length ? s.replace(/\{(\d+)\}/g, (_, k) => String(a[+k])) : s;
};

export function detectStructuredPatterns(chart: ZiweiChartIR): ZiweiStructuredPatternIR[] {
  const cat = loadZiweiPatternCatalog(), c = mkC(cat.clauses ?? []), S = cat.starRefs ?? [], P = cat.palRefs ?? [];
  const GRPS = [S.slice(0, 4), S.slice(4, 6), S.slice(0, 2), [...S.slice(0, 2), ...S.slice(4, 6)]];
  const [HL, HQ, HK, HKy] = S.slice(29, 33) as [SihuaTransform, SihuaTransform, SihuaTransform, SihuaTransform];
  const isBrt = (p: ZiweiPalaceIR, n: string) => { const b = findStar(p, n)?.brightness; return b === S[33] || b === S[34] || b === S[35]; };
  const isHam = (p: ZiweiPalaceIR, n: string) => findStar(p, n)?.brightness === S[36];
  const out: ZiweiStructuredPatternIR[] = [], ming = chart.palaces[chart.menhBranch]!, opp = chart.palaces[(chart.menhBranch + 6) % 12]!;
  const prev = chart.palaces[floorMod(chart.menhBranch - 1, 12)]!, nxt = chart.palaces[floorMod(chart.menhBranch + 1, 12)]!;
  const sf = new Set<string>(), mSf = sfBrs(chart.menhBranch);
  for (const idx of mSf) { for (const st of chart.palaces[idx]!.majorStars) sf.add(st.name); for (const st of chart.palaces[idx]!.minorStars) sf.add(st.name); }
  const pM = [P[0]!], pMQT = [P[0]!, P[1]!, P[2]!], pMTQ = [P[0]!, P[2]!, P[1]!], pClamp = [P[0]!, prev.palaceName, nxt.palaceName];
  const fp = (i: number) => findPal(chart, S[i]!), inSf = (i: number) => sf.has(S[i]!);
  const resPal = (r: unknown): ZiweiPalaceIR | undefined => r === 'M' ? ming : r === 'O' ? opp : Array.isArray(r) ? fp(Number(r[1])) : undefined;
  const evalCond = (e: unknown[]): boolean => {
    const op = e[0];
    switch (op) {
      case 'and': return (e.slice(1) as unknown[][]).every(evalCond);
      case 'or': return (e.slice(1) as unknown[][]).some(evalCond);
      case 'not': return !evalCond(e[1] as unknown[]);
      case 'inSf': return inSf(e[1] as number);
      case 'allSf': return (e[1] as number[]).every(inSf);
      case 'inMSf': { const p = fp(e[1] as number); return Boolean(p && mSf.includes(p.branchIndex)); }
      case 'sfSh': return sfSh(chart, S[e[1] as number] as SihuaTransform);
      case 'clamp': return clamp(prev, nxt, S[e[1] as number]!, S[e[2] as number]!);
      case 'cntSfG': return cntSf(chart, GRPS[e[1] as number]!) >= (e[2] as number);
      case 'samePal': case 'diffPal': case 'oppOrSame': {
        const a = fp(e[1] as number), b = fp(e[2] as number);
        if (!a || !b) return false;
        return op === 'samePal' ? a.branchIndex === b.branchIndex : op === 'diffPal' ? a.branchIndex !== b.branchIndex && mSf.includes(a.branchIndex) && mSf.includes(b.branchIndex) : a.branchIndex === b.branchIndex || (a.branchIndex + 6) % 12 === b.branchIndex;
      }
      case 'brt': case 'ham': { const p = fp(e[1] as number); return Boolean(p && (op === 'brt' ? isBrt : isHam)(p, S[e[1] as number]!)); }
      default: {
        const pal = typeof e[1] === 'number' ? fp(e[1]) : resPal(e[1]);
        if (!pal) return false;
        switch (op) {
          case 'hs': return hasStar(pal, S[e[2] as number]!);
          case 'hasLoc': return hasStar(pal, S[12]!) || palSh(pal, HL);
          case 'hasK': return cntP(pal, GRPS[e[2] as number]!) > 0;
          case 'cntPG': return cntP(pal, GRPS[e[2] as number]!) >= (e[3] as number);
          case 'shIn': { const t = findStar(pal, S[e[2] as number]!)?.sihuaTransform; return t != null && (e[3] as number[]).some((k) => S[k] === t); }
          case 'palSh': return palSh(pal, S[e[2] as number] as SihuaTransform);
          case 'flag': return e[2] === 'triet' ? pal.trietLo : pal.tuanTrung;
          case 'brEq': return pal.branchIndex === (e[2] as number);
          case 'vcd': return pal.voChinhDieu;
          case 'majCnt': return pal.majorStars.length === (e[2] as number);
          default: return false;
        }
      }
    }
  };
  const emit = (id: string, palaces: string[], required: string[], bonus: string[] = [], breaking: string[] = [], overrideName?: string, overrideBase?: Exclude<ZiweiPatternLevel, 'PHA_CACH'>) => {
    const m = cat.patterns[id]; if (!m) return;
    const baseLevel = overrideBase ?? m[2], eff = tier(baseLevel, bonus, breaking);
    out.push({ id, nameVi: overrideName ?? m[0], hanziOriginal: m[1], baseLevel, effectiveLevel: eff, isBroken: eff === 'PHA_CACH', palaces, classicalSource: m[3], conditions: { required, bonus, breaking }, descriptionVi: m[4], adviceVi: m[5] });
  };
  const runBlock = (blkIdx: number) => {
    for (const rule of (cat.ruleBlocks?.[blkIdx] ?? []) as unknown[][]) {
      if (!evalCond(rule[1] as unknown[])) continue;
      const ps = rule[2];
      const pals = ps === 'M' ? pM : ps === 'MQT' ? pMQT : ps === 'MTQ' ? pMTQ : ps === 'MD' ? [P[0]!, P[3]!] : ps === 'CLAMP' ? pClamp
        : (ps as unknown[])[0] === 'P' ? [fp((ps as number[])[1]!)!.palaceName] : [fp((ps as number[])[1]!)!.palaceName, fp((ps as number[])[2]!)!.palaceName];
      const req = (rule[3] as unknown[]).map((r) => {
        if (typeof r === 'number') return c(r);
        const [ci, arg] = r as [number, unknown[]]; const p = resPal(arg[1]);
        return c(ci, arg[0] === 'pName' ? (fp(arg[1] as number)?.palaceName ?? '') : (p?.branchVi ?? fp(arg[1] as number)?.branchVi ?? ''));
      });
      const chk = (arr?: unknown[][]) => (arr ?? []).filter(([cd]) => evalCond(cd as unknown[])).map(([, ci]) => c(ci as number));
      const ov = rule[6] as unknown[] | undefined;
      const ovB = ov ? ((ov[0] === 'ifMenh' ? fp(ov[1] as number)!.branchIndex === chart.menhBranch : fp(ov[1] as number)!.branchIndex === (ov[2] as number)) ? (ov[ov.length - 2] as Exclude<ZiweiPatternLevel, 'PHA_CACH'>) : (ov[ov.length - 1] as Exclude<ZiweiPatternLevel, 'PHA_CACH'>)) : undefined;
      emit(rule[0] as string, pals, req, chk(rule[4] as unknown[][]), chk(rule[5] as unknown[][]), undefined, ovB);
    }
  };

  runBlock(0);
  const tham = fp(19);
  if (tham && mSf.includes(tham.branchIndex)) for (const [si, patId] of [[2, 'PAT-05'], [3, 'PAT-06']] as const) {
    const shaP = fp(si), shaN = S[si]!;
    if (shaP && sfBrs(tham.branchIndex).includes(shaP.branchIndex)) {
      const same = tham.branchIndex === shaP.branchIndex, bn: string[] = [], br: string[] = [], tSh = findStar(tham, S[19]!)?.sihuaTransform;
      if (same) bn.push(c(23, shaN)); if (isBrt(tham, S[19]!)) bn.push(c(24)); if (tSh === HL || tSh === HQ) bn.push(c(25));
      if (cntP(tham, GRPS[2]!) > 0) br.push(c(26)); if (cntP(tham, GRPS[1]!) > 0 || tSh === HKy) br.push(c(27));
      emit(patId, same ? [tham.palaceName] : [tham.palaceName, shaP.palaceName], [c(same ? 28 : 29, shaN)], bn, br, undefined, same ? TC : CC);
    }
  }
  runBlock(1);
  const cmdl = [23, 24, 25, 18].map((i) => S[i]!).filter((s) => sf.has(s));
  if (cmdl.length === 3) emit('PAT-34', pM, [c(43, cmdl.join(', '))]);
  runBlock(2);
  if (clamp(prev, nxt, S[17]!, S[24]!)) {
    const sP = hasStar(prev, S[17]!) ? prev : nxt, mP = hasStar(prev, S[24]!) ? prev : nxt;
    emit('PAT-14', pClamp, [c(59)], isBrt(sP, S[17]!) && isBrt(mP, S[24]!) ? [c(60)] : [], isHam(sP, S[17]!) || isHam(mP, S[24]!) ? [c(61)] : []);
  }
  runBlock(3);
  const taiP = chart.palaces.find((p) => p.palaceName === P[2]), quanP = chart.palaces.find((p) => p.palaceName === P[1]);
  for (const [pal, tr, id, c1, c2, pN] of [[ming, HL, 'PAT-25', 84, 85, pM], [taiP, HL, 'PAT-26', 86, 0, [P[2]!]], [quanP, HQ, 'PAT-27', 87, 0, [P[1]!]]] as const) {
    const st = pal?.majorStars.find((s) => s.sihuaTransform === tr);
    if (st) emit(id, [...pN], [c(c1, st.name)], [], [], c2 ? c(c2, st.name) : undefined);
  }
  const findSh = (p: ZiweiPalaceIR, t: SihuaTransform) => p.majorStars.find((s) => s.sihuaTransform === t) ?? p.minorStars.find((s) => s.sihuaTransform === t);
  for (const tp2 of [ming, chart.palaces[chart.thanBranch]!]) {
    const ks = findSh(tp2, HK);
    if (ks) { emit('PAT-28', [tp2.palaceName], [c(88, ks.name, tp2.palaceName)], [], [], c(tp2.isMenh ? 89 : 90)); break; }
  }
  const ltP = fp(12);
  if (ltP && (ltP.branchIndex === chart.menhBranch || ltP.branchIndex === chart.thanBranch)) emit('PAT-29', [ltP.palaceName], [c(91, ltP.palaceName)], [], [], c(ltP.isMenh ? 92 : 93));
  const maP = fp(13), hLoc = sfSh(chart, HL);
  if (maP && (maP.branchIndex === chart.menhBranch || maP.branchIndex === opp.branchIndex)) {
    const wl = inSf(12) || hLoc;
    emit('PAT-30', [maP.palaceName], [c(94, maP.palaceName), ...(wl ? [c(95)] : [])], [], maP.trietLo || maP.tuanTrung ? [c(96)] : [], c(wl ? 97 : maP.isMenh ? 98 : 99), wl ? TC : TR);
  }
  runBlock(4);
  for (const p of [ming, opp]) {
    const ky = findSh(p, HKy);
    if (ky) emit('PAT-35', [p.palaceName], [c(104, ky.name, p.palaceName)], p.tuanTrung || p.trietLo ? [c(105)] : [], [], c(p.branchIndex === chart.menhBranch ? 106 : 107, ky.name));
  }
  runBlock(5);
  return out;
}

export function detectDinhTapCuc(chart: ZiweiChartIR, lYear: number, o?: { readonly targetYear?: number | undefined }): ZiweiDinhTapReportIR {
  const cat = loadZiweiPatternCatalog(), c = mkC(cat.clauses ?? []), S = cat.starRefs ?? [];
  const LS = S.slice(0, 6), BAT = S.slice(6, 14), HKy = S[32] as SihuaTransform, HL = S[29] as SihuaTransform;
  const pAt = (b: number) => chart.palaces[((b % 12) + 12) % 12]!;
  const isWk = (b: number) => { const m = pAt(b).majorStars; return !m.length || m.every((s) => s.brightness === S[36]); };
  const isSt = (b: number) => pAt(b).majorStars.some((s) => s.brightness === S[33] || s.brightness === S[34]);
  const cCat = (brs: readonly number[]) => brs.reduce((n, b) => n + cntP(pAt(b), BAT) + pAt(b).majorStars.filter((s) => s.sihuaTransform && s.sihuaTransform !== HKy).length, 0);
  const isHH = (b: number) => isSt(b) && cCat(sfBrs(b)) >= 2 && sfBrs(b).reduce((n, x) => n + cntP(pAt(x), LS), 0) <= 1;
  const sitsK = (idx: number) => { const p = findPal(chart, S[idx]!); return Boolean(p && (p.tuanTrung || p.trietLo || cntP(p, [S[4]!, S[5]!, S[28]!]) > 0)); };
  const sDx = [...chart.palaces].sort((a, b) => a.daiHanStartAge - b.daiHanStartAge), hits: ZiweiDinhTapHitIR[] = [];
  const pushDt = (id: string, unit: 'DAI_HAN' | 'LUU_NIEN', pol: 'CAT' | 'HUNG' | 'TRUNG' | null, sa: number, ea: number, pal: ZiweiPalaceIR, det: string) => {
    const m = cat.dinhTap[id]; if (!m) return;
    hits.push({ id, no: m[0], nameVi: m[1], hanziOriginal: m[2], classicalNote: m[3], status: m[4], unit, polarity: pol ?? m[5], startAge: sa, endAge: ea, startYear: lYear + sa - 1, endYear: lYear + ea - 1, palaceBranch: pal.branchIndex, palaceBranchVi: pal.branchVi, palaceName: pal.palaceName, detailVi: det, adviceVi: m[7] });
  };
  const pDx = (id: string, dx: ZiweiPalaceIR, pfx?: string) => {
    const m = cat.dinhTap[id]; if (m) pushDt(id, 'DAI_HAN', null, dx.daiHanStartAge, dx.daiHanEndAge, dx, pfx ? c(122, pfx, m[6]) : c(119, dx.daiHanStartAge, dx.daiHanEndAge, dx.palaceName, dx.branchVi, m[6]));
  };
  const sfHas = (sf: readonly number[], i: number) => sf.some((b) => hasStar(chart.palaces[b]!, S[i]!));
  const mWk = isWk(chart.menhBranch), tWk = isWk(chart.thanBranch), mMj = pAt(chart.menhBranch).majorStars.length > 0, kSit = sitsK(12) && sitsK(13);
  for (let i = 0; i < sDx.length; i++) {
    const dx = sDx[i]!, sf = sfBrs(dx.branchIndex), hh = isHH(dx.branchIndex);
    if (mWk && tWk && (sfHas(sf, 12) || sf.some((b) => palSh(chart.palaces[b]!, HL))) && sfHas(sf, 13)) pDx('DT-01', dx);
    if (cntP(dx, LS) >= 1 && hh) pDx('DT-02', dx);
    if (kSit && sfHas(sf, 21)) pDx('DT-03', dx);
    if (dx.daiHanStartAge >= 40 && TU_MO.has(dx.branchIndex) && isSt(dx.branchIndex)) pDx('DT-04', dx);
    if (i > 0 && isWk(sDx[i - 1]!.branchIndex) && isWk(dx.branchIndex)) pDx('DT-05', dx, c(120, sDx[i - 1]!.daiHanStartAge, sDx[i - 1]!.daiHanEndAge, dx.daiHanStartAge, dx.daiHanEndAge, dx.palaceName));
    if (hh) { if (mWk) pDx('DT-08', dx); else if (mMj) pDx('DT-07', dx); }
  }
  const dt06 = cat.dinhTap['DT-06'], maxA = Math.min(95, sDx[sDx.length - 1]?.daiHanEndAge ?? 90);
  const lnG = (age: number) => {
    const b = floorMod(lYear + age - 5, 12), p = chart.palaces[b]!;
    if (palSh(p, HKy) || cntP(p, LS) >= 2) return 'HUNG';
    const sf = sfBrs(b);
    return sfHas(sf, 12) || sf.some((x) => palSh(chart.palaces[x]!, HL)) || cCat(sf) >= 2 ? 'CAT' : 'BINH';
  };
  if (dt06) for (let age = 1; age < maxA; age++) {
    const g1 = lnG(age), g2 = lnG(age + 1);
    if ((g1 === 'CAT' && g2 === 'HUNG') || (g1 === 'HUNG' && g2 === 'CAT')) {
      const y1 = lYear + age - 1, p2 = chart.palaces[floorMod(y1 - 3, 12)]!;
      pushDt('DT-06', 'LUU_NIEN', g2 === 'CAT' ? 'CAT' : 'TRUNG', age, age + 1, p2, c(121, y1, y1 + 1, age, age + 1, p2.palaceName, dt06[6]));
    }
  }
  hits.sort((a, b) => a.no - b.no || a.startAge - b.startAge);
  const ty = o?.targetYear ?? chart.luuNien?.targetYear ?? null, ta = ty !== null ? ty - lYear + 1 : null;
  return { targetYear: ty, targetAge: ta, allHits: hits, activeHits: ta !== null ? hits.filter((h) => (h.unit === 'DAI_HAN' ? ta >= h.startAge && ta <= h.endAge : ta === h.startAge || ta === h.endAge)) : [] };
}
