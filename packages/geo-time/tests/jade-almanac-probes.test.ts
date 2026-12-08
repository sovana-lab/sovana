import { describe, expect, it } from 'vitest';
import { normalizeBirthTemporal, sha256Canonical } from '../src/index.js';

interface JadeProbe {
  id: string;
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  lat: number;
  lon: number;
  tzOffsetSec: number;
  termVi: string;
  pillarsVi: [string, string, string, string];
}

const BEIJING = { lat: 39.9042, lon: 116.4074 };
const KASHGAR = { lat: 39.4677, lon: 75.9898 };

const JADE_PROBES: JadeProbe[] = [
  { id: 'BASE', year: 1995, month: 6, day: 20, hour: 10, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Mang Chủng', pillarsVi: ['Ất Hợi', 'Nhâm Ngọ', 'Nhâm Ngọ', 'Ất Tỵ'] },
  { id: 'A1', year: 1985, month: 2, day: 10, hour: 12, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Lập Xuân', pillarsVi: ['Ất Sửu', 'Mậu Dần', 'Canh Thìn', 'Nhâm Ngọ'] },
  { id: 'A2', year: 1966, month: 1, day: 28, hour: 12, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Đại Hàn', pillarsVi: ['Ất Tỵ', 'Kỷ Sửu', 'Đinh Hợi', 'Bính Ngọ'] },
  { id: 'B1', year: 1990, month: 6, day: 15, hour: 23, minute: 30, ...BEIJING, tzOffsetSec: 32400, termVi: 'Mang Chủng', pillarsVi: ['Canh Ngọ', 'Nhâm Ngọ', 'Tân Hợi', 'Kỷ Hợi'] },
  { id: 'B2', year: 1990, month: 6, day: 15, hour: 22, minute: 30, ...BEIJING, tzOffsetSec: 32400, termVi: 'Mang Chủng', pillarsVi: ['Canh Ngọ', 'Nhâm Ngọ', 'Tân Hợi', 'Kỷ Hợi'] },
  { id: 'C1', year: 1988, month: 2, day: 4, hour: 22, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Đại Hàn', pillarsVi: ['Đinh Mão', 'Quý Sửu', 'Kỷ Sửu', 'Ất Hợi'] },
  { id: 'C2', year: 1988, month: 2, day: 4, hour: 23, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Lập Xuân', pillarsVi: ['Mậu Thìn', 'Giáp Dần', 'Kỷ Sửu', 'Ất Hợi'] },
  { id: 'D1', year: 1995, month: 6, day: 15, hour: 9, minute: 20, ...KASHGAR, tzOffsetSec: 28800, termVi: 'Mang Chủng', pillarsVi: ['Ất Hợi', 'Nhâm Ngọ', 'Đinh Sửu', 'Quý Mão'] },
  { id: 'D2', year: 1995, month: 6, day: 15, hour: 9, minute: 20, ...BEIJING, tzOffsetSec: 28800, termVi: 'Mang Chủng', pillarsVi: ['Ất Hợi', 'Nhâm Ngọ', 'Đinh Sửu', 'Ất Tỵ'] },
  { id: 'E1', year: 1988, month: 7, day: 15, hour: 15, minute: 30, ...BEIJING, tzOffsetSec: 32400, termVi: 'Tiểu Thử', pillarsVi: ['Mậu Thìn', 'Kỷ Mùi', 'Tân Mùi', 'Ất Mùi'] },
  { id: 'E2', year: 1988, month: 11, day: 15, hour: 15, minute: 30, ...BEIJING, tzOffsetSec: 28800, termVi: 'Lập Đông', pillarsVi: ['Mậu Thìn', 'Quý Hợi', 'Giáp Tuất', 'Nhâm Thân'] },
  { id: 'F1', year: 2024, month: 8, day: 7, hour: 8, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Đại Thử', pillarsVi: ['Giáp Thìn', 'Tân Mùi', 'Quý Mão', 'Bính Thìn'] },
  { id: 'F2', year: 2024, month: 8, day: 7, hour: 9, minute: 0, ...BEIJING, tzOffsetSec: 28800, termVi: 'Lập Thu', pillarsVi: ['Giáp Thìn', 'Nhâm Thân', 'Quý Mão', 'Bính Thìn'] },
];

describe('Jade Almanac CC0 13 Bazi convention probes', () => {
  for (const probe of JADE_PROBES) {
    it(`matches probe ${probe.id} (${probe.year}-${probe.month}-${probe.day} ${probe.hour}:${probe.minute})`, () => {
      const res = normalizeBirthTemporal({
        year: probe.year,
        month: probe.month,
        day: probe.day,
        hour: probe.hour,
        minute: probe.minute,
        location: { lat: probe.lat, lon: probe.lon },
        ianaTimeZone: 'Asia/Shanghai',
        calendarMode: 'CN_UTC8',
      });
      expect(res.timezone.utcOffsetSeconds).toBe(probe.tzOffsetSec);
      expect(res.solarTerm.termNameVi).toBe(probe.termVi);
      expect([
        res.pillars.baziYearPillar.labelVi,
        res.pillars.baziMonthPillar.labelVi,
        res.pillars.dayPillar.labelVi,
        res.pillars.hourPillar.labelVi,
      ]).toEqual(probe.pillarsVi);
      expect(sha256Canonical(res)).toMatch(/^[0-9a-f]{64}$/);
    });
  }

  it('distinguishes lateZiPolicy next-day vs current-day on late Zi non-DST control', () => {
    const nextDay = normalizeBirthTemporal({
      year: 1995,
      month: 6,
      day: 20,
      hour: 23,
      minute: 30,
      location: BEIJING,
      ianaTimeZone: 'Asia/Shanghai',
      calendarMode: 'CN_UTC8',
      lateZiPolicy: 'next-day',
    });
    const currentDay = normalizeBirthTemporal({
      year: 1995,
      month: 6,
      day: 20,
      hour: 23,
      minute: 30,
      location: BEIJING,
      ianaTimeZone: 'Asia/Shanghai',
      calendarMode: 'CN_UTC8',
      lateZiPolicy: 'current-day',
    });
    expect(nextDay.trueSolarTime.isLateZi).toBe(true);
    expect(nextDay.pillars.dayPillar.labelVi).toBe('Quý Mùi');
    expect(nextDay.pillars.hourPillar.labelVi).toBe('Nhâm Tý');
    expect(currentDay.pillars.dayPillar.labelVi).toBe('Nhâm Ngọ');
    expect(currentDay.pillars.hourPillar.labelVi).toBe('Canh Tý');
  });
});
