import type { NormalizedBirthTemporal } from '@sovana/geo-time';
import { castBaziChart } from './bazi.js';
import { castLiuyaoChart, deriveMaiHoaLines } from './liuyao.js';
import type {
  ChartIR,
  CompileChartInput,
  EmpiricalForkIR,
  ForkedStarDetailIR,
  ZiweiChartIR,
} from './types.js';
import { castZiweiChart, compareCodePoint } from './ziwei.js';

export * from './types.js';
export { loadBaziAxiom, loadLiuyaoAxiom, loadZiweiAxiom } from './data.js';
export { castZiweiChart, compareCodePoint, sexagenaryIndex } from './ziwei.js';
export { ELEMENTS_VI, castBaziChart, computeTenGodIndex, stemElementIndex } from './bazi.js';
export { castLiuyaoChart, computeLiuyaoRelativeVi, deriveMaiHoaLines } from './liuyao.js';

export function computeEmpiricalForks(
  temporal: NormalizedBirthTemporal,
  namPhai: ZiweiChartIR,
  toanThu: ZiweiChartIR,
): EmpiricalForkIR {
  const forkedStars: ForkedStarDetailIR[] = [];
  let brightnessDiffCount = 0;

  for (let b = 0; b < 12; b++) {
    const pNam = namPhai.palaces[b]!;
    const pToan = toanThu.palaces[b]!;

    for (let i = 0; i < pNam.majorStars.length; i++) {
      const sNam = pNam.majorStars[i]!;
      const sToan = pToan.majorStars[i]!;
      if (sNam.brightness !== sToan.brightness) {
        brightnessDiffCount++;
      }
      if (sNam.sihuaTransform !== sToan.sihuaTransform) {
        forkedStars.push({
          starName: sNam.name,
          branchIndex: b,
          palaceName: pNam.palaceName,
          namPhaiSihua: sNam.sihuaTransform,
          toanThuSihua: sToan.sihuaTransform,
        });
      }
    }

    const toanMinorByName = new Map(pToan.minorStars.map((s) => [s.name, s]));
    for (const sNam of pNam.minorStars) {
      const sToan = toanMinorByName.get(sNam.name);
      const toanSihua = sToan ? sToan.sihuaTransform : null;
      if (sNam.sihuaTransform !== toanSihua) {
        forkedStars.push({
          starName: sNam.name,
          branchIndex: b,
          palaceName: pNam.palaceName,
          namPhaiSihua: sNam.sihuaTransform,
          toanThuSihua: toanSihua,
        });
      }
    }
  }

  forkedStars.sort((a, b) => compareCodePoint(a.starName, b.starName));
  const hasSihuaFork = forkedStars.length > 0;
  const isLunarDivergentVnCn =
    temporal.lunarVn.lunarYear !== temporal.lunarCn.lunarYear ||
    temporal.lunarVn.lunarMonth !== temporal.lunarCn.lunarMonth ||
    temporal.lunarVn.lunarDay !== temporal.lunarCn.lunarDay ||
    temporal.lunarVn.isLeapMonth !== temporal.lunarCn.isLeapMonth;
  const isBoundaryAmbiguous = temporal.uncertainty.isBoundaryAmbiguous;

  return {
    hasSihuaFork,
    forkedStars,
    brightnessDiffCount,
    isLunarDivergentVnCn,
    isBoundaryAmbiguous,
    consensusMode: !hasSihuaFork && !isBoundaryAmbiguous,
  };
}

export function compileChartIR(input: CompileChartInput): ChartIR {
  const { temporal, gender, targetYear, liuyaoLines, castMaiHoa } = input;
  const ziweiNamPhai = castZiweiChart(temporal, gender, 'nam-phai', targetYear);
  const ziweiToanThu = castZiweiChart(temporal, gender, 'toan-thu', targetYear);
  const empiricalForks = computeEmpiricalForks(temporal, ziweiNamPhai, ziweiToanThu);
  const bazi = castBaziChart(temporal, gender);

  let liuyao = null;
  if (liuyaoLines !== undefined) {
    liuyao = castLiuyaoChart(temporal, liuyaoLines, 'manual-lines');
  } else if (castMaiHoa === true) {
    liuyao = castLiuyaoChart(temporal, deriveMaiHoaLines(temporal), 'mai-hoa');
  }

  return {
    schemaVersion: '1.0.0',
    gender,
    temporal,
    ziweiNamPhai,
    ziweiToanThu,
    empiricalForks,
    bazi,
    liuyao,
  };
}
