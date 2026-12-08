import { describe, expect, it } from 'vitest';
import { normalizeBirthTemporal } from '../src/index.js';

describe('timeMode: civil vs true-solar', () => {
  it('preserves civil Shichen (Thìn) when timeMode=civil while still reporting True Solar Time (Tỵ)', () => {
    const res = normalizeBirthTemporal({
      year: 1995,
      month: 11,
      day: 3,
      hour: 8,
      minute: 50,
      location: 'TP. Hồ Chí Minh',
      timeMode: 'civil',
    });

    expect(res.inputEcho.timeMode).toBe('civil');
    expect(res.trueSolarTime.shichenBranch).toBe(5); // Tỵ (~09:13)
    expect(res.effectiveShichenBranch).toBe(4); // Thìn (08:50)
    expect(res.effectiveShichenBranchVi).toBe('Thìn');
  });

  it('remains backward-compatible when timeMode is omitted', () => {
    const res = normalizeBirthTemporal({
      year: 1995,
      month: 11,
      day: 3,
      hour: 8,
      minute: 50,
      location: 'TP. Hồ Chí Minh',
    });

    expect(res.inputEcho.timeMode).toBeUndefined();
    expect(res.effectiveShichenBranch).toBeUndefined();
    expect(res.trueSolarTime.shichenBranch).toBe(5);
  });
});
