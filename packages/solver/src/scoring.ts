// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 Nguyễn Thanh Thế — Sovana Lab

import { getSovanaWasmEngine } from 'sovana-geo-time';
import type { ZiweiChartIR, ZiweiPalaceIR, ZiweiStarIR } from 'sovana-kernel';

export type ExpertScoreTierVi = 'Đại Cát' | 'Thuận Lợi' | 'Trung Hòa' | 'Cần Lưu Tâm' | 'Báo Động';

export interface ExpertPalaceScore {
  branchIndex: number;
  branchVi: string;
  palaceName: string;
  score: number;
  tierVi: ExpertScoreTierVi;
  annualYear: number | null;
  annualDelta: number;
  annualScore: number;
  isVoChinhDieu: boolean;
  effectiveMajorStars: string[];
  catStars: string[];
  satStars: string[];
  externalSupports: string[];
  externalPressures: string[];
  tuanTrietFlags: string[];
  summaryVi: string;
}

const mkSet = (s: string): ReadonlySet<string> => new Set(s.split('|'));

export const CAT_AUX_STARS: ReadonlySet<string> = mkSet(
  'Lộc Tồn|Thiên Mã|Tả Phụ|Hữu Bật|Văn Xương|Văn Khúc|Thiên Khôi|Thiên Việt|Hồng Loan|Thiên Hỷ|Thiên Quan|Thiên Phúc|Long Trì|Phượng Các|Quốc Ấn|Đường Phù|Hóa Lộc|Hóa Quyền|Hóa Khoa|Ân Quang|Thiên Quý|Tam Thai|Bát Tọa|Thai Phụ|Phong Cáo|Thiên Tài|Thiên Thọ|Giải Thần|Thiên Giải|Địa Giải',
);

export const SAT_AUX_STARS: ReadonlySet<string> = mkSet(
  'Kình Dương|Đà La|Hỏa Tinh|Linh Tinh|Địa Không|Địa Kiếp|Thiên Hình|Thiên Riêu|Đại Hao|Tiểu Hao|Cô Thần|Quả Tú|Phục Binh|Kiếp Sát|Thiên Không|Bạch Hổ|Tang Môn|Thiên Khốc|Thiên Hư|Quan Phù|Điếu Khách|Phá Toái|Hóa Kỵ',
);

export const STRONG_SAT_STARS: ReadonlySet<string> = mkSet(
  'Kình Dương|Đà La|Hỏa Tinh|Linh Tinh|Địa Không|Địa Kiếp|Thiên Hình|Đại Hao',
);

export function getEffectiveMajorStars(palace: ZiweiPalaceIR): ZiweiStarIR[] {
  return palace.voChinhDieu ? palace.borrowedMajorStars : palace.majorStars;
}

export function scoreTierFromNumber(score: number): ExpertScoreTierVi {
  if (score >= 82) return 'Đại Cát';
  if (score >= 70) return 'Thuận Lợi';
  if (score >= 56) return 'Trung Hòa';
  if (score >= 45) return 'Cần Lưu Tâm';
  return 'Báo Động';
}

export function computeExpertPalaceScores(chart: ZiweiChartIR): ExpertPalaceScore[] {
  return JSON.parse(
    getSovanaWasmEngine().computeExpertPalaceScores(JSON.stringify(chart)),
  ) as ExpertPalaceScore[];
}
