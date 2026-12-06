import { sha256Canonical } from './canonical.js';
import {
  BRANCHES_VI,
  MS_PER_DAY,
  STEMS_VI,
  civilFromEpochDay,
  epochDayFromCivil,
  findSolarTermAt,
  floorMod,
  formatIsoDate,
  isValidCivilDate,
} from './ephemeris.js';
import { resolveLocation } from './geo.js';
import { computeSexagenaryPillars, solarToLunar } from './lunar.js';
import { loadElectionalAxiom, loadEphemeris } from './store.js';
import { resolveHistoricalTimezone } from './tz.js';
import type {
  CalendarMode,
  ElectionalActivity,
  ElectionalAxiomSpec,
  ElectionalDayResult,
  ElectionalHourSlot,
  ElectionalPersonalProfile,
  ElectionalTierVi,
  EphemerisTable,
  EvaluateElectionalDayInput,
  FindAuspiciousDatesInput,
  FindAuspiciousDatesResult,
  LocationQuery,
  ResolvedLocation,
} from './types.js';

export const ELECTIONAL_MAX_RANGE_DAYS = 93;

const ISO_DATE_RE = /^(\d{4})-(\d{2})-(\d{2})$/;

function hasControlChar(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 32 || c === 127) return true;
  }
  return false;
}

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function parseCivilDate(dateStr: string, fieldName: string): {
  year: number;
  month: number;
  day: number;
  epochDay: number;
  isoDate: string;
} {
  if (typeof dateStr !== 'string') {
    throw new RangeError(`Field '${fieldName}' must be a YYYY-MM-DD date string`);
  }
  const m = ISO_DATE_RE.exec(dateStr);
  if (!m) {
    throw new RangeError(`Field '${fieldName}' must match YYYY-MM-DD, got '${dateStr}'`);
  }
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (!isValidCivilDate(year, month, day)) {
    throw new RangeError(`Invalid Gregorian civil date for '${fieldName}': '${dateStr}'`);
  }
  if (year < 1900 || year > 2100) {
    throw new RangeError(`Date '${dateStr}' outside ephemeris range [1900-01-01..2100-12-31]`);
  }
  return {
    year,
    month,
    day,
    epochDay: epochDayFromCivil(year, month, day),
    isoDate: formatIsoDate(year, month, day),
  };
}

export function normalizeElectionalActivity(
  raw: string | undefined,
  spec: ElectionalAxiomSpec = loadElectionalAxiom(),
): ElectionalActivity {
  if (raw === undefined) return 'tong-quat';
  if (typeof raw !== 'string') {
    throw new Error('Electional activity must be a string');
  }
  if (hasControlChar(raw)) {
    throw new Error('Electional activity contains forbidden control characters');
  }
  const key = raw.trim().toLowerCase();
  if (!key) {
    throw new Error('Electional activity cannot be empty');
  }
  if (Object.prototype.hasOwnProperty.call(spec.activities, key)) {
    return key as ElectionalActivity;
  }
  if (Object.prototype.hasOwnProperty.call(spec.activityAliases, key)) {
    const aliased = spec.activityAliases[key];
    if (aliased && Object.prototype.hasOwnProperty.call(spec.activities, aliased)) {
      return aliased;
    }
  }
  throw new Error(`Unknown electional activity: '${raw}'`);
}

function validateCalendarMode(mode: CalendarMode | undefined): CalendarMode {
  const m = mode ?? 'VN_HISTORICAL';
  if (m !== 'VN_HISTORICAL' && m !== 'VN_UTC7' && m !== 'CN_UTC8') {
    throw new Error(`Invalid calendarMode: '${String(m)}'`);
  }
  return m;
}

function checkIntRange(val: unknown, name: string, min: number, max: number): void {
  if (typeof val !== 'number' || !Number.isSafeInteger(val) || val < min || val > max) {
    throw new RangeError(`Field '${name}' must be an integer in [${min}, ${max}], got ${String(val)}`);
  }
}

function validateLocationQuery(loc: unknown): LocationQuery {
  if (typeof loc === 'string') {
    if (hasControlChar(loc)) {
      throw new RangeError("Field 'location' contains forbidden control characters");
    }
    if (!loc.trim()) {
      throw new RangeError("Field 'location' cannot be empty");
    }
    return loc;
  }
  if (typeof loc !== 'object' || loc === null || Array.isArray(loc)) {
    throw new RangeError("Field 'location' must be a string or LocationQuery object");
  }
  const obj = loc as Record<string, unknown>;
  if (obj.code !== undefined) {
    if (typeof obj.code !== 'string') {
      throw new RangeError("Field 'location.code' must be a string");
    }
    if (hasControlChar(obj.code)) {
      throw new RangeError("Field 'location.code' contains forbidden control characters");
    }
  }
  if (obj.name !== undefined) {
    if (typeof obj.name !== 'string') {
      throw new RangeError("Field 'location.name' must be a string");
    }
    if (hasControlChar(obj.name)) {
      throw new RangeError("Field 'location.name' contains forbidden control characters");
    }
  }
  if (obj.lat !== undefined || obj.lon !== undefined) {
    if (
      typeof obj.lat !== 'number' ||
      !Number.isFinite(obj.lat) ||
      obj.lat < -90 ||
      obj.lat > 90 ||
      typeof obj.lon !== 'number' ||
      !Number.isFinite(obj.lon) ||
      obj.lon < -180 ||
      obj.lon > 180
    ) {
      throw new RangeError(
        "Field 'location' coordinates must be finite WGS-84 numbers (lat in [-90, 90], lon in [-180, 180])",
      );
    }
  }
  return loc as LocationQuery;
}

function validatePersonal(raw: unknown): void {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
    throw new RangeError("Field 'personal' must be an ElectionalPersonalProfile object");
  }
  const p = raw as Record<string, unknown>;
  checkIntRange(p.natalYearStemIndex, 'personal.natalYearStemIndex', 0, 9);
  checkIntRange(p.natalYearBranchIndex, 'personal.natalYearBranchIndex', 0, 11);
  if (p.natalDayStemIndex !== undefined) {
    checkIntRange(p.natalDayStemIndex, 'personal.natalDayStemIndex', 0, 9);
  }
  if (p.natalDayBranchIndex !== undefined) {
    checkIntRange(p.natalDayBranchIndex, 'personal.natalDayBranchIndex', 0, 11);
  }
  if (p.menhBranchIndex !== undefined) {
    checkIntRange(p.menhBranchIndex, 'personal.menhBranchIndex', 0, 11);
  }
  if (p.dungThanElementVi !== undefined) {
    if (typeof p.dungThanElementVi !== 'string' || hasControlChar(p.dungThanElementVi)) {
      throw new RangeError(
        "Field 'personal.dungThanElementVi' must be a string without control characters",
      );
    }
  }
  if (p.hyThanElementVi !== undefined) {
    if (typeof p.hyThanElementVi !== 'string' || hasControlChar(p.hyThanElementVi)) {
      throw new RangeError(
        "Field 'personal.hyThanElementVi' must be a string without control characters",
      );
    }
  }
  if (p.kyThanElementsVi !== undefined) {
    if (!Array.isArray(p.kyThanElementsVi)) {
      throw new RangeError("Field 'personal.kyThanElementsVi' must be an array of strings");
    }
    for (const el of p.kyThanElementsVi) {
      if (typeof el !== 'string' || hasControlChar(el)) {
        throw new RangeError(
          "Field 'personal.kyThanElementsVi' entries must be strings without control characters",
        );
      }
    }
  }
}

function tierFromScore(score: number): ElectionalTierVi {
  if (score >= 80) return 'Đại Cát';
  if (score >= 65) return 'Thuận Lợi';
  if (score >= 48) return 'Trung Hòa';
  if (score >= 32) return 'Cần Lưu Tâm';
  return 'Đại Kỵ';
}

function evalDayInternal(
  eph: EphemerisTable,
  spec: ElectionalAxiomSpec,
  loc: ResolvedLocation,
  year: number,
  month: number,
  day: number,
  epochDay: number,
  activity: ElectionalActivity,
  calendarMode: CalendarMode,
  personal: ElectionalPersonalProfile | undefined,
): ElectionalDayResult {
  let offsetSeconds: number;
  let effectiveCal: 'VN_UTC7' | 'CN_UTC8';
  if (calendarMode === 'VN_UTC7') {
    offsetSeconds = 25_200;
    effectiveCal = 'VN_UTC7';
  } else if (calendarMode === 'CN_UTC8') {
    offsetSeconds = 28_800;
    effectiveCal = 'CN_UTC8';
  } else {
    const tz = resolveHistoricalTimezone({
      year,
      month,
      day,
      hour: 12,
      minute: 0,
      second: 0,
      lat: loc.lat,
      lon: loc.lon,
      tzZone: loc.tzZone,
    });
    offsetSeconds = tz.utcOffsetSeconds;
    effectiveCal = tz.decision121CpLunar
      ? 'VN_UTC7'
      : offsetSeconds === 28_800
        ? 'CN_UTC8'
        : 'VN_UTC7';
  }

  const instantUnixMs = epochDay * MS_PER_DAY + 43_200_000 - offsetSeconds * 1000;
  const lunar = solarToLunar(eph, epochDay, effectiveCal, 'keep');
  const solarTerm = findSolarTermAt(eph, instantUnixMs);
  const pillars = computeSexagenaryPillars(
    eph,
    instantUnixMs,
    lunar.lunarYear,
    epochDay,
    6,
    false,
    'next-day',
  );

  const jdn = epochDay + 2_440_588;
  const dayStem = pillars.dayPillar.stemIndex;
  const dayBranch = pillars.dayPillar.branchIndex;
  const dayBranchVi = BRANCHES_VI[dayBranch]!;
  const canChiDay = pillars.dayPillar.labelVi;
  const baziMonthBranch = pillars.baziMonthPillar.branchIndex;

  const trucIndex = floorMod(dayBranch - baziMonthBranch, 12);
  const truc = spec.truc12[trucIndex]!;
  const tu28Index = floorMod(jdn + 11, 28);
  const tu = spec.tu28[tu28Index]!;

  const thanhLongDayStart = floorMod((baziMonthBranch % 6) * 2 + 8, 12);
  const godIndex = floorMod(dayBranch - thanhLongDayStart, 12);
  const spirit = spec.hoangDaoSpirits12[godIndex]!;
  const hoangDaoDay = spirit.isHoangDao;

  const thanhLongHourStart = floorMod((dayBranch % 6) * 2 + 8, 12);
  const firstHourStem = (dayStem % 5) * 2;
  const hoangDaoHours: ElectionalHourSlot[] = [];
  for (let h = 0; h < 12; h++) {
    const hGodIdx = floorMod(h - thanhLongHourStart, 12);
    const hSpirit = spec.hoangDaoSpirits12[hGodIdx]!;
    if (!hSpirit.isHoangDao) continue;
    const hStem = (firstHourStem + h) % 10;
    const isPersonalClash =
      personal !== undefined &&
      (floorMod(h - personal.natalYearBranchIndex, 12) === 6 ||
        (personal.natalDayBranchIndex !== undefined &&
          floorMod(h - personal.natalDayBranchIndex, 12) === 6));
    hoangDaoHours.push({
      branchIndex: h,
      branchVi: BRANCHES_VI[h]!,
      canChiVi: `${STEMS_VI[hStem]} ${BRANCHES_VI[h]}`,
      timeRange: spec.shichenTimeRanges[h]!,
      godVi: hSpirit.nameVi,
      isPersonalClash,
    });
  }

  const actSpec = spec.activities[activity];
  const actLabel = actSpec.labelVi;
  let score = spec.baseScore;
  const taboos: string[] = [];
  const clashReasons: string[] = [];
  const auspiciousReasons: string[] = [];

  score += truc.baseScoreDelta;
  if (truc.suitableActivities.includes(activity)) {
    score += 5;
    auspiciousReasons.push(`Trực ${truc.nameVi} hợp ${actLabel}`);
  } else if (truc.avoidActivities.includes(activity)) {
    score -= 6;
    clashReasons.push(`Trực ${truc.nameVi} bất lợi cho ${actLabel}`);
  } else if (truc.rating === 'CAT') {
    auspiciousReasons.push(`Trực ${truc.nameVi} thuộc cát trực`);
  }
  if (trucIndex === 6) {
    taboos.push('Nguyệt Phá');
    clashReasons.push('Nguyệt Phá (Trực Phá): Nhật chi xung Nguyệt lệnh');
  }

  score += tu.baseScoreDelta;
  if (tu.suitableActivities.includes(activity)) {
    score += 3;
    auspiciousReasons.push(`Sao ${tu.fullNameVi} cát lợi cho ${actLabel}`);
  } else if (tu.avoidActivities.includes(activity)) {
    score -= 4;
    clashReasons.push(`Sao ${tu.fullNameVi} kỵ ${actLabel}`);
  } else if (tu.rating === 'CAT') {
    auspiciousReasons.push(`Sao ${tu.fullNameVi} thuộc cát tú`);
  } else if (tu.rating === 'HUNG') {
    clashReasons.push(`Sao ${tu.fullNameVi} thuộc hung tú`);
  }

  score += spirit.baseScoreDelta;
  if (hoangDaoDay) {
    auspiciousReasons.push(`Ngày Hoàng Đạo (${spirit.nameVi})`);
  } else {
    clashReasons.push(`Ngày Hắc Đạo (${spirit.nameVi})`);
  }

  const scale = actSpec.tabooPenaltyScale;
  const tr = spec.tabooRules;
  if (tr.nguyetKyDays.includes(lunar.lunarDay)) {
    score -= 10 * scale;
    taboos.push('Nguyệt Kỵ');
    clashReasons.push(`Phạm ngày Nguyệt Kỵ (ngày ${lunar.lunarDay} âm lịch)`);
  }
  if (tr.tamNuongDays.includes(lunar.lunarDay)) {
    score -= 10 * scale;
    taboos.push('Tam Nương');
    clashReasons.push(`Phạm ngày Tam Nương (ngày ${lunar.lunarDay} âm lịch)`);
  }
  if (tr.satChuByLunarMonth[lunar.lunarMonth - 1] === dayBranch) {
    score -= 14 * scale;
    taboos.push('Sát Chủ');
    clashReasons.push(`Phạm ngày Sát Chủ (tháng ${lunar.lunarMonth} âm lịch, chi ${dayBranchVi})`);
  }
  if (tr.thoTuByLunarMonth[lunar.lunarMonth - 1] === dayBranch) {
    score -= 12 * scale;
    taboos.push('Thọ Tử');
    clashReasons.push(`Phạm ngày Thọ Tử (tháng ${lunar.lunarMonth} âm lịch, chi ${dayBranchVi})`);
  }
  if (tr.duongCongKyPairs.some(([m, d]) => m === lunar.lunarMonth && d === lunar.lunarDay)) {
    score -= 12 * scale;
    taboos.push('Dương Công Kỵ Nhật');
    clashReasons.push(`Phạm Dương Công Kỵ Nhật (${lunar.lunarDay}/${lunar.lunarMonth} âm lịch)`);
  }

  if (personal !== undefined) {
    const dayStemEl = spec.stemElementsVi[dayStem]!;
    const dayBranchEl = spec.branchElementsVi[dayBranch]!;
    const nYearBranch = personal.natalYearBranchIndex;
    const nYearBranchVi = BRANCHES_VI[nYearBranch]!;

    if (floorMod(dayBranch - nYearBranch, 12) === 6) {
      score -= 26;
      clashReasons.push(
        `Xung Thái Tuế bản mệnh (ngày ${dayBranchVi} lục xung tuổi ${nYearBranchVi})`,
      );
    }

    if (personal.natalDayBranchIndex !== undefined) {
      const nDayBranch = personal.natalDayBranchIndex;
      const nDayBranchVi = BRANCHES_VI[nDayBranch]!;
      if (floorMod(dayBranch - nDayBranch, 12) === 6) {
        const hasStemClash =
          personal.natalDayStemIndex !== undefined &&
          spec.elementControls[dayStemEl] === spec.stemElementsVi[personal.natalDayStemIndex] &&
          dayStem % 2 === personal.natalDayStemIndex % 2;
        if (hasStemClash && personal.natalDayStemIndex !== undefined) {
          score -= 28;
          clashReasons.push(
            `Thiên Khắc Địa Xung Nhật Trụ (${canChiDay} khắc xung ${STEMS_VI[personal.natalDayStemIndex]} ${nDayBranchVi})`,
          );
        } else {
          score -= 20;
          clashReasons.push(
            `Xung Nhật Chi bản mệnh (ngày ${dayBranchVi} lục xung chi ngày ${nDayBranchVi})`,
          );
        }
      }
    }

    if (
      personal.menhBranchIndex !== undefined &&
      personal.menhBranchIndex !== nYearBranch &&
      personal.menhBranchIndex !== personal.natalDayBranchIndex &&
      floorMod(dayBranch - personal.menhBranchIndex, 12) === 6
    ) {
      score -= 10;
      clashReasons.push(
        `Xung cung Mệnh Tử Vi (ngày ${dayBranchVi} xung cung Mệnh ${BRANCHES_VI[personal.menhBranchIndex]})`,
      );
    }

    if (
      personal.kyThanElementsVi &&
      personal.kyThanElementsVi.length > 0 &&
      (personal.kyThanElementsVi.includes(dayStemEl) ||
        personal.kyThanElementsVi.includes(dayBranchEl))
    ) {
      score -= 10;
      clashReasons.push(`Ngũ hành ngày (${dayStemEl}/${dayBranchEl}) chạm Kỵ Thần bản mệnh`);
    }

    if (
      personal.dungThanElementVi &&
      (dayStemEl === personal.dungThanElementVi || dayBranchEl === personal.dungThanElementVi)
    ) {
      score += 12;
      auspiciousReasons.push(`Đắc Dụng Thần Bát Tự (ngũ hành ${personal.dungThanElementVi})`);
    } else if (
      personal.hyThanElementVi &&
      (dayStemEl === personal.hyThanElementVi || dayBranchEl === personal.hyThanElementVi)
    ) {
      score += 7;
      auspiciousReasons.push(`Hợp Hỷ Thần Bát Tự (ngũ hành ${personal.hyThanElementVi})`);
    }

    const refBranch = personal.natalDayBranchIndex ?? nYearBranch;
    const refLabel = personal.natalDayBranchIndex !== undefined ? 'Nhật Chi' : 'Thái Tuế';
    const refBranchVi = BRANCHES_VI[refBranch]!;
    if (spec.lucHopPartner[dayBranch] === refBranch) {
      score += 8;
      auspiciousReasons.push(`Lục Hợp ${refLabel} (${dayBranchVi} – ${refBranchVi})`);
    } else if (
      dayBranch !== refBranch &&
      spec.tamHopGroup[dayBranch] === spec.tamHopGroup[refBranch]
    ) {
      score += 6;
      auspiciousReasons.push(`Tam Hợp ${refLabel} (${dayBranchVi} – ${refBranchVi})`);
    }
    if (
      personal.natalDayBranchIndex !== undefined &&
      personal.natalDayBranchIndex !== nYearBranch &&
      spec.lucHopPartner[dayBranch] === nYearBranch
    ) {
      score += 5;
      auspiciousReasons.push(`Lục Hợp Thái Tuế (${dayBranchVi} – ${nYearBranchVi})`);
    }

    const refStem = personal.natalDayStemIndex ?? personal.natalYearStemIndex;
    if (spec.thienAtQuyNhanByStem[refStem]!.includes(dayBranch)) {
      score += 6;
      auspiciousReasons.push(`Đắc Thiên Ất Quý Nhân (${dayBranchVi})`);
    }
    if (spec.locThanByStem[refStem] === dayBranch) {
      score += 5;
      auspiciousReasons.push(`Đắc Lộc Thần (${dayBranchVi})`);
    }
  }

  const finalScore = Math.max(0, Math.min(100, Math.round(score)));
  const lunarLabel = `${pad2(lunar.lunarDay)}/${pad2(lunar.lunarMonth)}${lunar.isLeapMonth ? ' (Nhuận)' : ''}/${lunar.lunarYear} ÂL`;

  return {
    date: formatIsoDate(year, month, day),
    epochDay,
    jdn,
    lunarDate: {
      year: lunar.lunarYear,
      month: lunar.lunarMonth,
      day: lunar.lunarDay,
      isLeapMonth: lunar.isLeapMonth,
      labelVi: lunarLabel,
    },
    solarTermVi: solarTerm.termNameVi,
    canChiYear: pillars.baziYearPillar.labelVi,
    canChiMonth: pillars.baziMonthPillar.labelVi,
    canChiDay,
    dayStemIndex: dayStem,
    dayBranchIndex: dayBranch,
    baziMonthBranchIndex: baziMonthBranch,
    truc12: {
      index: truc.index,
      id: truc.id,
      nameVi: truc.nameVi,
      hanZi: truc.hanZi,
      rating: truc.rating,
      isNguyetPha: trucIndex === 6,
      summaryVi: truc.summaryVi,
    },
    tu28: {
      index: tu.index,
      nameVi: tu.nameVi,
      hanZi: tu.hanZi,
      fullNameVi: tu.fullNameVi,
      elementVi: tu.elementVi,
      quadrantVi: tu.quadrantVi,
      rating: tu.rating,
      summaryVi: tu.summaryVi,
    },
    hoangDaoDay,
    hoangDaoGodIndex: godIndex,
    hoangDaoGodVi: spirit.nameVi,
    hoangDaoHours,
    taboos: Array.from(new Set(taboos)),
    score: finalScore,
    tierVi: tierFromScore(finalScore),
    clashReasons: Array.from(new Set(clashReasons)),
    auspiciousReasons: Array.from(new Set(auspiciousReasons)),
  };
}

export function evaluateElectionalDay(input: EvaluateElectionalDayInput): ElectionalDayResult {
  if (typeof input !== 'object' || input === null || Array.isArray(input)) {
    throw new RangeError('Input must be an EvaluateElectionalDayInput object');
  }
  const eph = loadEphemeris();
  const spec = loadElectionalAxiom();
  const parsed = parseCivilDate(input.date, 'date');
  const activity = normalizeElectionalActivity(input.activity, spec);
  const calendarMode = validateCalendarMode(input.calendarMode);
  if (input.personal !== undefined) validatePersonal(input.personal);
  const locQuery =
    input.location === undefined ? 'Hà Nội' : validateLocationQuery(input.location);
  const loc = resolveLocation(locQuery);
  return evalDayInternal(
    eph,
    spec,
    loc,
    parsed.year,
    parsed.month,
    parsed.day,
    parsed.epochDay,
    activity,
    calendarMode,
    input.personal,
  );
}

export function findAuspiciousDates(input: FindAuspiciousDatesInput): FindAuspiciousDatesResult {
  if (typeof input !== 'object' || input === null || Array.isArray(input)) {
    throw new RangeError('Input must be a FindAuspiciousDatesInput object');
  }
  const eph = loadEphemeris();
  const spec = loadElectionalAxiom();
  const start = parseCivilDate(input.startDate, 'startDate');
  const end =
    input.endDate !== undefined
      ? parseCivilDate(input.endDate, 'endDate')
      : start;

  if (end.epochDay < start.epochDay) {
    throw new RangeError(
      `endDate ('${end.isoDate}') must be on or after startDate ('${start.isoDate}')`,
    );
  }
  const maxSpan = spec.maxRangeDays || ELECTIONAL_MAX_RANGE_DAYS;
  const totalDays = end.epochDay - start.epochDay + 1;
  if (totalDays > maxSpan) {
    throw new RangeError(
      `Date range spans ${totalDays} days, exceeding maximum allowed ${maxSpan} days`,
    );
  }

  const activity = normalizeElectionalActivity(input.activity, spec);
  const calendarMode = validateCalendarMode(input.calendarMode);
  const topN = input.topN ?? 5;
  checkIntRange(topN, 'topN', 1, maxSpan);
  if (input.personal !== undefined) validatePersonal(input.personal);

  const locQuery =
    input.location === undefined ? 'Hà Nội' : validateLocationQuery(input.location);
  const loc = resolveLocation(locQuery);
  const days: ElectionalDayResult[] = [];
  for (let ep = start.epochDay; ep <= end.epochDay; ep++) {
    const c = civilFromEpochDay(ep);
    days.push(
      evalDayInternal(
        eph,
        spec,
        loc,
        c.year,
        c.month,
        c.day,
        ep,
        activity,
        calendarMode,
        input.personal,
      ),
    );
  }

  const topDays = [...days]
    .sort((a, b) => b.score - a.score || (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
    .slice(0, topN);

  const payload = {
    basis: spec.basis,
    calendarMode,
    location: loc.canonicalName,
    startDate: start.isoDate,
    endDate: end.isoDate,
    activity,
    personalized: input.personal !== undefined,
    totalDaysEvaluated: days.length,
    days,
    topDays,
  };

  return {
    sha256: sha256Canonical(payload),
    ...payload,
  };
}
