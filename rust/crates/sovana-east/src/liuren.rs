//! Pure Rust deterministic Da Liu Ren (*Đại Lục Nhâm* / 大六壬) engine.
//!
//! Implements classical *Lục Nhâm Đại Toàn* (六壬大全) deterministic calculation:
//! - Nguyệt Tướng (Monthly General) from astronomical solar longitude / 24 Solar Terms
//!   (Trung Khí / Zhongqi boundaries) OR direct `(dayStem, dayBranch, monthGeneral, hourBranch, isDaytime)`
//! - Thiên Địa Bàn (Heaven / Earth Plates: `heavenAt(b) = (b + monthGeneral - hourBranch) mod 12`)
//! - Thập Can Ký Cung (Stem-to-Branch Palace Mapping)
//! - Tứ Khóa (Four Lessons: Nhật Thượng, Can Âm, Chi Thượng, Chi Âm)
//! - Tam Truyền (Three Transmissions: Sơ / Trung / Mạt Truyền) covering ALL 9 classical
//!   Cửu Tông Môn (九宗門) extraction rules:
//!   1. Tặc Khắc (賊剋 — Nguyên Thủ / Trùng Thẩm)
//!   2. Tỷ Dụng (比用 — Tri Nhất)
//!   3. Thiệp Hại (涉害 — Thiệp Hại / Kiến Cơ / Sát Vi / Phục Quỷ)
//!   4. Dao Khắc (遙剋 — Hạo Thỉ / Đạn Xạ)
//!   5. Mão Tinh (昴星 — Hổ Thị / Đông Xà)
//!   6. Biệt Trạch (別責 — Dương / Âm)
//!   7. Bát Chuyên (八專 — Dương / Âm)
//!   8. Phục Ngâm (伏吟 — Bất Ngu / Tự Nhâm / Đỗ Truyền)
//!   9. Phản Ngâm (反吟 — Vô Y / Tỉnh Lan)
//! - 12 Thiên Tướng (12 Celestial Generals) via classical Quý Nhân lookup & Earth-palace direction
//! - Tuần Không (Xun Kong), Tuần Độn Can, Dịch Mã, and Lục Thân (Six Relatives)
//! - Canonical RFC 8785 JCS SHA-256 `digest`
//!
//! Zero filesystem I/O, zero `tokio`, `wasm32-unknown-unknown`-compatible.

use crate::bazi::ELEMENTS_VI;
use crate::ziwei::sexagenary_index;
use serde::{Deserialize, Serialize};
use sovana_geo_time::{BRANCHES_VI, NormalizedBirthTemporal, STEMS_VI, sha256_canonical};

/// Thập Can Ký Cung (Stem-to-Branch Palace Mapping), indexed by `day_stem` (`0=Giáp..9=Quý`).
/// Giáp->Dần(2), Ất->Thìn(4), Bính->Tỵ(5), Đinh->Mùi(7), Mậu->Tỵ(5),
/// Kỷ->Mùi(7), Canh->Thân(8), Tân->Tuất(10), Nhâm->Hợi(11), Quý->Sửu(1).
pub const LIUREN_KY_CUNG: [usize; 10] = [2, 4, 5, 7, 5, 7, 8, 10, 11, 1];

/// Earthly branch Five Elements (`0=Mộc, 1=Hỏa, 2=Thổ, 3=Kim, 4=Thủy`), indexed by branch `0..=11`.
const BRANCH_ELEMENTS: [usize; 12] = [4, 2, 0, 0, 2, 1, 1, 2, 3, 3, 2, 4];

/// 12 Nguyệt Tướng (Monthly Generals) indexed by Earthly Branch `0=Tý..11=Hợi`.
pub const LIUREN_MONTH_GENERALS: [&str; 12] = [
    "Thần Hậu",    // 0: Tý (Đại Hàn 300°..Vũ Thủy 330°)
    "Đại Cát",     // 1: Sửu (Đông Chí 270°..Đại Hàn 300°)
    "Công Tào",    // 2: Dần (Tiểu Tuyết 240°..Đông Chí 270°)
    "Thái Xung",   // 3: Mão (Sương Giáng 210°..Tiểu Tuyết 240°)
    "Thiên Cương", // 4: Thìn (Thu Phân 180°..Sương Giáng 210°)
    "Thái Ất",     // 5: Tỵ (Xử Thử 150°..Thu Phân 180°)
    "Thắng Quang", // 6: Ngọ (Đại Thử 120°..Xử Thử 150°)
    "Tiểu Cát",    // 7: Mùi (Hạ Chí 90°..Đại Thử 120°)
    "Truyền Tống", // 8: Thân (Tiểu Mãn 60°..Hạ Chí 90°)
    "Tòng Khôi",   // 9: Dậu (Cốc Vũ 30°..Tiểu Mãn 60°)
    "Hà Khôi",     // 10: Tuất (Xuân Phân 0°..Cốc Vũ 30°)
    "Đăng Minh",   // 11: Hợi (Vũ Thủy 330°..Xuân Phân 0°)
];

/// 12 Thiên Tướng (12 Celestial Generals) in canonical order: `(id, vi_name, element_index)`.
pub const LIUREN_TWELVE_GENERALS: [(&str, &str, usize); 12] = [
    ("quy-nhan", "Quý Nhân", 2),       // 0: Thổ
    ("dang-xa", "Đằng Xà", 1),         // 1: Hỏa
    ("chu-tuoc", "Chu Tước", 1),       // 2: Hỏa
    ("luc-hop", "Lục Hợp", 0),         // 3: Mộc
    ("cau-tran", "Câu Trận", 2),       // 4: Thổ
    ("thanh-long", "Thanh Long", 0),   // 5: Mộc
    ("thien-khong", "Thiên Không", 2), // 6: Thổ
    ("bach-ho", "Bạch Hổ", 3),         // 7: Kim
    ("thai-thuong", "Thái Thường", 2), // 8: Thổ
    ("huyen-vu", "Huyền Vũ", 4),       // 9: Thủy
    ("thai-am", "Thái Âm", 3),         // 10: Kim
    ("thien-hau", "Thiên Hậu", 4),     // 11: Thủy
];

/// Classical Quý Nhân (Nobleman) lookup by `day_stem`: `(daytime_branch, nighttime_branch)`.
/// Giáp Mậu Canh -> Sửu/Mùi, Ất Kỷ -> Tý/Thân, Bính Đinh -> Hợi/Dậu,
/// Nhâm Quý -> Mão/Tỵ, Tân -> Ngọ/Dần.
const QUY_NHAN_TABLE: [(usize, usize); 10] = [
    (1, 7),  // 0: Giáp -> Sửu / Mùi
    (0, 8),  // 1: Ất   -> Tý / Thân
    (11, 9), // 2: Bính -> Hợi / Dậu
    (11, 9), // 3: Đinh -> Hợi / Dậu
    (1, 7),  // 4: Mậu  -> Sửu / Mùi
    (0, 8),  // 5: Kỷ   -> Tý / Thân
    (1, 7),  // 6: Canh -> Sửu / Mùi
    (6, 2),  // 7: Tân  -> Ngọ / Dần
    (3, 5),  // 8: Nhâm -> Mão / Tỵ
    (3, 5),  // 9: Quý  -> Mão / Tỵ
];

/// Classical Six Xun (Lục Giáp): `(xun_name_vi, start_branch, [void_0, void_1])`.
const SIX_XUN: [(&str, usize, [usize; 2]); 6] = [
    ("Giáp Tý", 0, [10, 11]),
    ("Giáp Tuất", 10, [8, 9]),
    ("Giáp Thân", 8, [6, 7]),
    ("Giáp Ngọ", 6, [4, 5]),
    ("Giáp Thìn", 4, [2, 3]),
    ("Giáp Dần", 2, [0, 1]),
];

/// Six Relatives (Lục Thân) indexed by `(target_element + 5 - day_stem_element) % 5`.
const SIX_RELATIVES: [(&str, &str); 5] = [
    ("huynh-de", "Huynh Đệ"),
    ("tu-ton", "Tử Tôn"),
    ("the-tai", "Thê Tài"),
    ("quan-quy", "Quan Quỷ"),
    ("phu-mau", "Phụ Mẫu"),
];

/// Classical Địa Chi Tương Hình (Three Punishments & Self-Punishments).
/// - Dần(2) -> Tỵ(5) -> Thân(8) -> Dần(2)
/// - Sửu(1) -> Tuất(10) -> Mùi(7) -> Sửu(1)
/// - Tý(0) <-> Mão(3)
/// - Self-punishment: Thìn(4), Ngọ(6), Dậu(9), Hợi(11) map to themselves.
const HINH_TABLE: [usize; 12] = [3, 10, 5, 0, 4, 8, 6, 1, 2, 9, 7, 11];

/// Direct deterministic input for Đại Lục Nhâm casting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenDirectInput {
    pub day_stem: usize,
    pub day_branch: usize,
    pub month_general: usize,
    pub hour_branch: usize,
    pub is_daytime: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenMonthGeneralIR {
    pub branch_index: usize,
    pub branch_vi: String,
    pub name_vi: String,
    pub element_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenPalaceIR {
    pub earth_branch_index: usize,
    pub earth_branch_vi: String,
    pub earth_element_vi: String,
    pub heaven_branch_index: usize,
    pub heaven_branch_vi: String,
    pub heaven_element_vi: String,
    pub general_id: String,
    pub general_vi: String,
    pub general_element_vi: String,
    pub is_earth_tuan_khong: bool,
    pub is_heaven_tuan_khong: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenLessonIR {
    pub lesson_index: u8,
    pub role_id: String,
    pub role_vi: String,
    pub bottom_kind: String,
    pub bottom_index: usize,
    pub bottom_vi: String,
    pub bottom_element_vi: String,
    pub bottom_palace_branch_index: usize,
    pub top_branch_index: usize,
    pub top_branch_vi: String,
    pub top_element_vi: String,
    pub top_general_id: String,
    pub top_general_vi: String,
    pub relation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenTransmissionStepIR {
    pub step: u8,
    pub role_id: String,
    pub role_vi: String,
    pub branch_index: usize,
    pub branch_vi: String,
    pub element_vi: String,
    pub general_id: String,
    pub general_vi: String,
    pub relative_id: String,
    pub relative_vi: String,
    pub don_can_index: Option<usize>,
    pub don_can_vi: Option<String>,
    pub is_tuan_khong: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenTamTruyenIR {
    pub tong_mon: String,
    pub tong_mon_vi: String,
    pub sub_type: String,
    pub sub_type_vi: String,
    pub steps: Vec<LiurenTransmissionStepIR>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenQuyNhanIR {
    pub is_daytime: bool,
    pub heaven_branch_index: usize,
    pub heaven_branch_vi: String,
    pub earth_branch_index: usize,
    pub earth_branch_vi: String,
    pub is_forward: bool,
    pub direction_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenTuanKhongIR {
    pub xun_index: usize,
    pub xun_name_vi: String,
    pub branches: [usize; 2],
    pub branches_vi: [String; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiurenChartPayload {
    schema_version: String,
    method: String,
    iso_wall_clock: Option<String>,
    solar_term_index: Option<usize>,
    solar_term_vi: Option<String>,
    day_stem_index: usize,
    day_stem_vi: String,
    day_branch_index: usize,
    day_branch_vi: String,
    day_pillar_vi: String,
    day_sexagenary_index: usize,
    day_ky_cung_branch_index: usize,
    day_ky_cung_branch_vi: String,
    hour_branch_index: usize,
    hour_branch_vi: String,
    is_daytime: bool,
    month_general: LiurenMonthGeneralIR,
    plate_offset: usize,
    is_phuc_ngam: bool,
    is_phan_ngam: bool,
    distinct_lesson_count: u8,
    quy_nhan: LiurenQuyNhanIR,
    tuan_khong: LiurenTuanKhongIR,
    dich_ma_branch_index: usize,
    dich_ma_branch_vi: String,
    tu_khoa: Vec<LiurenLessonIR>,
    tam_truyen: LiurenTamTruyenIR,
    palaces: Vec<LiurenPalaceIR>,
}

/// Complete deterministic Đại Lục Nhâm chart with canonical RFC 8785 JCS SHA-256 `digest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiurenChartIR {
    pub schema_version: String,
    pub method: String,
    pub iso_wall_clock: Option<String>,
    pub solar_term_index: Option<usize>,
    pub solar_term_vi: Option<String>,
    pub day_stem_index: usize,
    pub day_stem_vi: String,
    pub day_branch_index: usize,
    pub day_branch_vi: String,
    pub day_pillar_vi: String,
    pub day_sexagenary_index: usize,
    pub day_ky_cung_branch_index: usize,
    pub day_ky_cung_branch_vi: String,
    pub hour_branch_index: usize,
    pub hour_branch_vi: String,
    pub is_daytime: bool,
    pub month_general: LiurenMonthGeneralIR,
    pub plate_offset: usize,
    pub is_phuc_ngam: bool,
    pub is_phan_ngam: bool,
    pub distinct_lesson_count: u8,
    pub quy_nhan: LiurenQuyNhanIR,
    pub tuan_khong: LiurenTuanKhongIR,
    pub dich_ma_branch_index: usize,
    pub dich_ma_branch_vi: String,
    pub tu_khoa: Vec<LiurenLessonIR>,
    pub tam_truyen: LiurenTamTruyenIR,
    pub palaces: Vec<LiurenPalaceIR>,
    pub digest: String,
}

/// Map solar ecliptic longitude in degrees (`0° = Xuân Phân`, `330° = Vũ Thủy`, etc.)
/// to Nguyệt Tướng (Monthly General) branch index (`0=Tý..11=Hợi`) at Trung Khí boundaries.
#[inline]
pub fn month_general_from_solar_longitude(lon_deg: f64) -> usize {
    let norm = lon_deg.rem_euclid(360.0);
    let z = ((norm / 30.0).floor() as usize) % 12;
    (22 - z) % 12
}

/// Map `sovana-geo-time` solar term index (`0=Xuân Phân..23=Kinh Trập`)
/// to Nguyệt Tướng (Monthly General) branch index (`0=Tý..11=Hợi`).
#[inline]
pub fn month_general_from_solar_term(term_index: usize) -> usize {
    let z = (term_index % 24) / 2;
    (22 - z) % 12
}

/// Map Heavenly Stem (`0=Giáp..9=Quý`) to its Ký Cung Earthly Branch (`0=Tý..11=Hợi`).
#[inline]
pub fn ky_cung(stem_index: usize) -> usize {
    LIUREN_KY_CUNG[stem_index % 10]
}

/// Classical Quý Nhân lookup by `day_stem` (`0..=9`) and `is_daytime`.
#[inline]
pub fn quy_nhan_branch(day_stem: usize, is_daytime: bool) -> usize {
    let (day_b, night_b) = QUY_NHAN_TABLE[day_stem % 10];
    if is_daytime { day_b } else { night_b }
}

/// Classical Daytime (Trú) vs Nighttime (Dạ) determination from hour branch:
/// Mão(3), Thìn(4), Tỵ(5), Ngọ(6), Mùi(7), Thân(8) are daytime; Dậu..Dần are nighttime.
#[inline]
pub fn is_daytime_hour_branch(hour_branch: usize) -> bool {
    (3..=8).contains(&(hour_branch % 12))
}

/// Compute Dịch Mã (Post Horse) Earthly Branch from a branch (`0..=11`).
#[inline]
pub fn dich_ma_branch(branch: usize) -> usize {
    match branch % 12 {
        8 | 0 | 4 => 2,  // Thân Tý Thìn -> Dần
        2 | 6 | 10 => 8, // Dần Ngọ Tuất -> Thân
        5 | 9 | 1 => 11, // Tỵ Dậu Sửu -> Hợi
        11 | 3 | 7 => 5, // Hợi Mão Mùi -> Tỵ
        _ => unreachable!(),
    }
}

#[inline]
fn stem_element(stem: usize) -> usize {
    (stem % 10) / 2
}

#[inline]
fn branch_element(branch: usize) -> usize {
    BRANCH_ELEMENTS[branch % 12]
}

/// Returns `true` iff Five Element `a` controls (`khắc`) Five Element `b`.
/// Elements: `0=Mộc, 1=Hỏa, 2=Thổ, 3=Kim, 4=Thủy`.
#[inline]
fn controls(a: usize, b: usize) -> bool {
    (a + 2) % 5 == b % 5
}

#[inline]
fn relation_code(bottom_el: usize, top_el: usize) -> &'static str {
    if controls(bottom_el, top_el) {
        "ha_tac_thuong"
    } else if controls(top_el, bottom_el) {
        "thuong_khac_ha"
    } else if (bottom_el + 1) % 5 == top_el {
        "sinh_xuat"
    } else if (top_el + 1) % 5 == bottom_el {
        "sinh_nhap"
    } else {
        "ty_hoa"
    }
}

#[inline]
fn heaven_at(earth: usize, offset: usize) -> usize {
    (earth + offset) % 12
}

#[inline]
fn earth_under(heaven: usize, offset: usize) -> usize {
    (heaven + 12 - offset) % 12
}

#[inline]
fn xung(branch: usize) -> usize {
    (branch + 6) % 12
}

/// Next step in Phục Ngâm Hình/Xung progression:
/// takes `HINH_TABLE[cur]`, falling back to `xung(cur)` if self-punishing (`Thìn, Ngọ, Dậu, Hợi`)
/// or bouncing back to `prev` (`Tý <-> Mão` mutual punishment).
#[inline]
fn phuc_ngam_next(cur: usize, prev: Option<usize>) -> usize {
    let h = HINH_TABLE[cur % 12];
    if h == cur % 12 || prev == Some(h) {
        xung(cur)
    } else {
        h
    }
}

/// Mạnh (0) < Trọng (1) < Quý (2) priority rank of an Earth palace.
/// - Tứ Mạnh (Dần 2, Tỵ 5, Thân 8, Hợi 11): `e % 3 == 2` -> rank 0 (Kiến Cơ)
/// - Tứ Trọng (Tý 0, Mão 3, Ngọ 6, Dậu 9): `e % 3 == 0` -> rank 1 (Sát Vi)
/// - Tứ Quý (Sửu 1, Thìn 4, Mùi 7, Tuất 10): `e % 3 == 1` -> rank 2 (Phục Quỷ)
#[inline]
fn earth_manh_trong_quy_rank(earth: usize) -> u8 {
    match earth % 3 {
        2 => 0, // Mạnh
        0 => 1, // Trọng
        _ => 2, // Quý
    }
}

/// Classical Thiệp Hại depth: count controls experienced by Heaven branch `cand` as it
/// traverses clockwise across the Earth Plate from `earth_under(cand)` back toward its native home `cand`,
/// checking both the Earth branch and all Heavenly Stems hosted (`ky_cung(s) == e`) at each palace `e`.
fn thiep_hai_depth(cand: usize, offset: usize, is_ha_tac_thuong: bool) -> usize {
    let start = earth_under(cand, offset);
    let cand_el = branch_element(cand);
    let steps = if offset == 0 { 12 } else { offset };
    let mut count = 0usize;

    for step in 0..steps {
        let e = (start + step) % 12;
        let e_el = branch_element(e);
        if is_ha_tac_thuong {
            if controls(e_el, cand_el) {
                count += 1;
            }
        } else if controls(cand_el, e_el) {
            count += 1;
        }
        // Check all stems hosted at Earth palace `e` (Thập Can Ký Cung)
        for s in 0..10 {
            if LIUREN_KY_CUNG[s] == e {
                let s_el = stem_element(s);
                if is_ha_tac_thuong {
                    if controls(s_el, cand_el) {
                        count += 1;
                    }
                } else if controls(cand_el, s_el) {
                    count += 1;
                }
            }
        }
    }
    count
}

#[derive(Debug, Clone, Copy)]
struct ControlCandidate {
    branch: usize,
    /// Best priority rank under Yang (`K1..K4`: `[0,1,2,3]`) or Yin (`K3,K4,K1,K2`: `[2,3,0,1]`).
    lesson_rank: usize,
}

fn collect_unique_candidates(
    raw: &[(usize, usize)],
    is_yang_day: bool,
) -> Vec<ControlCandidate> {
    let rank_for = |lesson_idx: usize| -> usize {
        if is_yang_day {
            lesson_idx // K1(0), K2(1), K3(2), K4(3)
        } else {
            (lesson_idx + 2) % 4 // K3(0), K4(1), K1(2), K2(3)
        }
    };
    let mut out: Vec<ControlCandidate> = Vec::with_capacity(4);
    for &(branch, lesson_idx) in raw {
        let r = rank_for(lesson_idx);
        if let Some(existing) = out.iter_mut().find(|c| c.branch == branch) {
            if r < existing.lesson_rank {
                existing.lesson_rank = r;
            }
        } else {
            out.push(ControlCandidate {
                branch,
                lesson_rank: r,
            });
        }
    }
    out
}

/// Resolve a non-empty list of control candidates via Tặc Khắc -> Tỷ Dụng -> Thiệp Hại.
/// Returns `(so_branch, tong_mon, tong_mon_vi, sub_type, sub_type_vi)`.
fn resolve_control_candidates(
    candidates: &[ControlCandidate],
    day_stem: usize,
    offset: usize,
    is_ha_tac_thuong: bool,
) -> (usize, &'static str, &'static str, &'static str, &'static str) {
    if candidates.len() == 1 {
        let (sub_type, sub_type_vi) = if is_ha_tac_thuong {
            ("trung_tham", "Trùng Thẩm")
        } else {
            ("nguyen_thu", "Nguyên Thủ")
        };
        return (
            candidates[0].branch,
            "tac_khac",
            "Tặc Khắc",
            sub_type,
            sub_type_vi,
        );
    }

    // Rule 2: Tỷ Dụng (match day_stem Yin/Yang polarity)
    let day_parity = day_stem % 2;
    let matched: Vec<ControlCandidate> = candidates
        .iter()
        .copied()
        .filter(|c| c.branch % 2 == day_parity)
        .collect();

    if matched.len() == 1 {
        return (
            matched[0].branch,
            "ty_dung",
            "Tỷ Dụng",
            "tri_nhat",
            "Tri Nhất",
        );
    }

    // Rule 3: Thiệp Hại (either >= 2 matched polarity, or 0 matched — Cụ Bất Tỷ)
    let pool: &[ControlCandidate] = if matched.is_empty() {
        candidates
    } else {
        &matched
    };

    let mut scored: Vec<(ControlCandidate, usize, u8)> = pool
        .iter()
        .map(|&c| {
            let depth = thiep_hai_depth(c.branch, offset, is_ha_tac_thuong);
            let mtq = earth_manh_trong_quy_rank(earth_under(c.branch, offset));
            (c, depth, mtq)
        })
        .collect();

    // Sort by: highest depth DESC, then Mạnh(0) < Trọng(1) < Quý(2) ASC, then lesson_rank ASC.
    scored.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.lesson_rank.cmp(&b.0.lesson_rank))
    });

    let winner = scored[0];
    let max_depth = winner.1;
    let tied_on_depth = scored.iter().filter(|s| s.1 == max_depth).count() > 1;
    let (sub_type, sub_type_vi) = if !tied_on_depth {
        ("thiep_hai", "Thiệp Hại")
    } else {
        match winner.2 {
            0 => ("kien_co", "Kiến Cơ"),
            1 => ("sat_vi", "Sát Vi"),
            _ => ("phuc_quy", "Phục Quỷ"),
        }
    };

    (
        winner.0.branch,
        "thiep_hai",
        "Thiệp Hại",
        sub_type,
        sub_type_vi,
    )
}

fn cast_liuren_internal(
    input: &LiurenDirectInput,
    iso_wall_clock: Option<String>,
    solar_term_index: Option<usize>,
    solar_term_vi: Option<String>,
) -> Result<LiurenChartIR, String> {
    if input.day_stem >= 10 {
        return Err(format!("Invalid day_stem: {} (expected 0..10)", input.day_stem));
    }
    if input.day_branch >= 12 {
        return Err(format!("Invalid day_branch: {} (expected 0..12)", input.day_branch));
    }
    if input.month_general >= 12 {
        return Err(format!(
            "Invalid month_general: {} (expected 0..12)",
            input.month_general
        ));
    }
    if input.hour_branch >= 12 {
        return Err(format!(
            "Invalid hour_branch: {} (expected 0..12)",
            input.hour_branch
        ));
    }
    if input.day_stem % 2 != input.day_branch % 2 {
        return Err(format!(
            "Invalid sexagenary day pillar: stem {} ({}) and branch {} ({}) have mismatched Yin/Yang parity",
            input.day_stem,
            STEMS_VI[input.day_stem],
            input.day_branch,
            BRANCHES_VI[input.day_branch]
        ));
    }

    let day_stem = input.day_stem;
    let day_branch = input.day_branch;
    let month_general = input.month_general;
    let hour_branch = input.hour_branch;
    let is_daytime = input.is_daytime;
    let is_yang_day = day_stem % 2 == 0;

    let day_sex = sexagenary_index(day_stem, day_branch);
    let day_ky = ky_cung(day_stem);
    let offset = (month_general + 12 - hour_branch) % 12;
    let is_phuc_ngam = offset == 0;
    let is_phan_ngam = offset == 6;

    // Tuần Không (Xun Kong) from Day Pillar
    let xun_index = day_sex / 10;
    let (xun_name_vi, xun_start_branch, void_branches) = SIX_XUN[xun_index];
    let is_void = |b: usize| b == void_branches[0] || b == void_branches[1];

    // Dịch Mã of Day Branch
    let dich_ma = dich_ma_branch(day_branch);

    // 12 Thiên Tướng (12 Generals)
    let qn_heaven = quy_nhan_branch(day_stem, is_daytime);
    let qn_earth = earth_under(qn_heaven, offset);
    // Forward if Quý Nhân's Earth seat is in Hợi..Thìn ([11, 0, 1, 2, 3, 4])
    let qn_forward = qn_earth == 11 || qn_earth <= 4;

    // Map each Heaven branch (0..12) to its Celestial General index (0..12)
    let mut general_by_heaven = [0usize; 12];
    for g in 0..12 {
        let h = if qn_forward {
            (qn_heaven + g) % 12
        } else {
            (qn_heaven + 12 - g) % 12
        };
        general_by_heaven[h] = g;
    }

    // Build 12 Palaces (Earth 0..12)
    let mut palaces = Vec::with_capacity(12);
    for e in 0..12 {
        let h = heaven_at(e, offset);
        let g = general_by_heaven[h];
        let (g_id, g_vi, g_el_idx) = LIUREN_TWELVE_GENERALS[g];
        palaces.push(LiurenPalaceIR {
            earth_branch_index: e,
            earth_branch_vi: BRANCHES_VI[e].to_string(),
            earth_element_vi: ELEMENTS_VI[branch_element(e)].to_string(),
            heaven_branch_index: h,
            heaven_branch_vi: BRANCHES_VI[h].to_string(),
            heaven_element_vi: ELEMENTS_VI[branch_element(h)].to_string(),
            general_id: g_id.to_string(),
            general_vi: g_vi.to_string(),
            general_element_vi: ELEMENTS_VI[g_el_idx].to_string(),
            is_earth_tuan_khong: is_void(e),
            is_heaven_tuan_khong: is_void(h),
        });
    }

    // Tứ Khóa (Four Lessons)
    let k1 = heaven_at(day_ky, offset);
    let k2 = heaven_at(k1, offset);
    let k3 = heaven_at(day_branch, offset);
    let k4 = heaven_at(k3, offset);

    let lesson_tops = [k1, k2, k3, k4];
    let mut unique_tops: Vec<usize> = Vec::with_capacity(4);
    for &t in &lesson_tops {
        if !unique_tops.contains(&t) {
            unique_tops.push(t);
        }
    }
    let distinct_lesson_count = unique_tops.len() as u8;

    let k1_rel = relation_code(stem_element(day_stem), branch_element(k1));
    let k2_rel = relation_code(branch_element(k1), branch_element(k2));
    let k3_rel = relation_code(branch_element(day_branch), branch_element(k3));
    let k4_rel = relation_code(branch_element(k3), branch_element(k4));
    let lesson_rels = [k1_rel, k2_rel, k3_rel, k4_rel];

    let build_lesson = |idx: u8,
                        role_id: &str,
                        role_vi: &str,
                        bottom_kind: &str,
                        bottom_index: usize,
                        bottom_vi: &str,
                        bottom_el: usize,
                        bottom_palace: usize,
                        top: usize,
                        rel: &str|
     -> LiurenLessonIR {
        let g = general_by_heaven[top];
        let (g_id, g_vi, _) = LIUREN_TWELVE_GENERALS[g];
        LiurenLessonIR {
            lesson_index: idx,
            role_id: role_id.to_string(),
            role_vi: role_vi.to_string(),
            bottom_kind: bottom_kind.to_string(),
            bottom_index,
            bottom_vi: bottom_vi.to_string(),
            bottom_element_vi: ELEMENTS_VI[bottom_el].to_string(),
            bottom_palace_branch_index: bottom_palace,
            top_branch_index: top,
            top_branch_vi: BRANCHES_VI[top].to_string(),
            top_element_vi: ELEMENTS_VI[branch_element(top)].to_string(),
            top_general_id: g_id.to_string(),
            top_general_vi: g_vi.to_string(),
            relation: rel.to_string(),
        }
    };

    let tu_khoa = vec![
        build_lesson(
            1,
            "can-duong",
            "Nhật Thượng (Can Dương)",
            "stem",
            day_stem,
            STEMS_VI[day_stem],
            stem_element(day_stem),
            day_ky,
            k1,
            k1_rel,
        ),
        build_lesson(
            2,
            "can-am",
            "Can Âm",
            "branch",
            k1,
            BRANCHES_VI[k1],
            branch_element(k1),
            k1,
            k2,
            k2_rel,
        ),
        build_lesson(
            3,
            "chi-duong",
            "Chi Thượng (Chi Dương)",
            "branch",
            day_branch,
            BRANCHES_VI[day_branch],
            branch_element(day_branch),
            day_branch,
            k3,
            k3_rel,
        ),
        build_lesson(
            4,
            "chi-am",
            "Chi Âm",
            "branch",
            k3,
            BRANCHES_VI[k3],
            branch_element(k3),
            k3,
            k4,
            k4_rel,
        ),
    ];

    // Collect direct controls in Tứ Khóa
    let mut raw_ha_tac: Vec<(usize, usize)> = Vec::with_capacity(4);
    let mut raw_thuong_khac: Vec<(usize, usize)> = Vec::with_capacity(4);
    for (i, &rel) in lesson_rels.iter().enumerate() {
        if rel == "ha_tac_thuong" {
            raw_ha_tac.push((lesson_tops[i], i));
        } else if rel == "thuong_khac_ha" {
            raw_thuong_khac.push((lesson_tops[i], i));
        }
    }
    let ha_tac_cands = collect_unique_candidates(&raw_ha_tac, is_yang_day);
    let thuong_khac_cands = collect_unique_candidates(&raw_thuong_khac, is_yang_day);
    let has_direct_control = !ha_tac_cands.is_empty() || !thuong_khac_cands.is_empty();

    // Tam Truyền extraction across ALL 9 classical Cửu Tông Môn rules
    let (so, trung, mat, tong_mon, tong_mon_vi, sub_type, sub_type_vi) = if is_phuc_ngam {
        // Rule 8: Phục Ngâm (month_general == hour_branch)
        if has_direct_control {
            let so_b = if !ha_tac_cands.is_empty() {
                ha_tac_cands[0].branch
            } else {
                thuong_khac_cands[0].branch
            };
            let tr_b = phuc_ngam_next(so_b, None);
            let ma_b = phuc_ngam_next(tr_b, Some(so_b));
            (so_b, tr_b, ma_b, "phuc_ngam", "Phục Ngâm", "bat_ngu", "Bất Ngu")
        } else if is_yang_day {
            let so_b = day_ky;
            let tr_b = phuc_ngam_next(so_b, None);
            let ma_b = phuc_ngam_next(tr_b, Some(so_b));
            (so_b, tr_b, ma_b, "phuc_ngam", "Phục Ngâm", "tu_nham", "Tự Nhâm")
        } else {
            let so_b = day_branch;
            let tr_b = phuc_ngam_next(so_b, None);
            let ma_b = phuc_ngam_next(tr_b, Some(so_b));
            (
                so_b,
                tr_b,
                ma_b,
                "phuc_ngam",
                "Phục Ngâm",
                "do_truyen",
                "Đỗ Truyền",
            )
        }
    } else if is_phan_ngam {
        // Rule 9: Phản Ngâm ((month_general - hour_branch + 12) % 12 == 6)
        if has_direct_control {
            let (cands, is_ht) = if !ha_tac_cands.is_empty() {
                (&ha_tac_cands, true)
            } else {
                (&thuong_khac_cands, false)
            };
            let (so_b, _, _, _, _) = resolve_control_candidates(cands, day_stem, offset, is_ht);
            let tr_b = xung(so_b);
            let ma_b = xung(tr_b);
            (so_b, tr_b, ma_b, "phan_ngam", "Phản Ngâm", "vo_y", "Vô Y")
        } else {
            // Tỉnh Lan: Sơ = Dịch Mã of dayBranch, Trung = K3.top, Mạt = K1.top
            (
                dich_ma,
                k3,
                k1,
                "phan_ngam",
                "Phản Ngâm",
                "tinh_lan",
                "Tỉnh Lan",
            )
        }
    } else if has_direct_control {
        // Rules 1, 2, 3: Tặc Khắc -> Tỷ Dụng -> Thiệp Hại
        let (cands, is_ht) = if !ha_tac_cands.is_empty() {
            (&ha_tac_cands, true)
        } else {
            (&thuong_khac_cands, false)
        };
        let (so_b, tm, tm_vi, st, st_vi) =
            resolve_control_candidates(cands, day_stem, offset, is_ht);
        let tr_b = heaven_at(so_b, offset);
        let ma_b = heaven_at(tr_b, offset);
        (so_b, tr_b, ma_b, tm, tm_vi, st, st_vi)
    } else if day_ky == day_branch {
        // Rule 7: Bát Chuyên (zero direct controls & kyCung(dayStem) == dayBranch;
        // classical canon: Bát Chuyên precedes Dao Khắc — "Bát Chuyên bất luận Dao Khắc")
        if is_yang_day {
            let so_b = (k1 + 2) % 12;
            (
                so_b,
                k1,
                k1,
                "bat_chuyen",
                "Bát Chuyên",
                "bat_chuyen_duong",
                "Bát Chuyên Dương",
            )
        } else {
            let so_b = (k4 + 10) % 12;
            (
                so_b,
                k1,
                k1,
                "bat_chuyen",
                "Bát Chuyên",
                "bat_chuyen_am",
                "Bát Chuyên Âm",
            )
        }
    } else {
        // Rule 4: Dao Khắc (remote control between K2/K3/K4 top branches and dayStem)
        let ds_el = stem_element(day_stem);
        let mut raw_hao_shi: Vec<(usize, usize)> = Vec::with_capacity(3);
        let mut raw_dan_xa: Vec<(usize, usize)> = Vec::with_capacity(3);
        for &(branch, lesson_idx) in &[(k2, 1usize), (k3, 2usize), (k4, 3usize)] {
            let b_el = branch_element(branch);
            if controls(b_el, ds_el) {
                raw_hao_shi.push((branch, lesson_idx));
            } else if controls(ds_el, b_el) {
                raw_dan_xa.push((branch, lesson_idx));
            }
        }
        let hao_shi_cands = collect_unique_candidates(&raw_hao_shi, is_yang_day);
        let dan_xa_cands = collect_unique_candidates(&raw_dan_xa, is_yang_day);

        if !hao_shi_cands.is_empty() {
            let (so_b, _, _, _, _) =
                resolve_control_candidates(&hao_shi_cands, day_stem, offset, false);
            let tr_b = heaven_at(so_b, offset);
            let ma_b = heaven_at(tr_b, offset);
            (
                so_b,
                tr_b,
                ma_b,
                "dao_khac",
                "Dao Khắc",
                "hao_shi",
                "Hạo Thỉ",
            )
        } else if !dan_xa_cands.is_empty() {
            let (so_b, _, _, _, _) =
                resolve_control_candidates(&dan_xa_cands, day_stem, offset, true);
            let tr_b = heaven_at(so_b, offset);
            let ma_b = heaven_at(tr_b, offset);
            (so_b, tr_b, ma_b, "dao_khac", "Dao Khắc", "dan_xa", "Đạn Xạ")
        } else if distinct_lesson_count == 3 {
            // Rule 6: Biệt Trạch (zero direct & remote controls, 3 distinct lessons)
            if is_yang_day {
                let stem_he = (day_stem + 5) % 10;
                let so_b = heaven_at(ky_cung(stem_he), offset);
                (
                    so_b,
                    k1,
                    k1,
                    "biet_trach",
                    "Biệt Trạch",
                    "biet_trach_duong",
                    "Biệt Trạch Dương",
                )
            } else {
                // Classical "Chi Tiền Tam Hợp" (Tam Hợp trước): +4 clockwise in triad
                // (e.g., Tân Sửu -> Tỵ, Tân Dậu -> Sửu, Tân Mùi -> Hợi)
                let so_b = (day_branch + 4) % 12;
                (
                    so_b,
                    k1,
                    k1,
                    "biet_trach",
                    "Biệt Trạch",
                    "biet_trach_am",
                    "Biệt Trạch Âm",
                )
            }
        } else {
            // Rule 5: Mão Tinh (zero direct & remote controls, 4 distinct lessons)
            if is_yang_day {
                let so_b = heaven_at(9, offset); // Heaven branch over Earth Dậu(9)
                (so_b, k3, k1, "mao_tinh", "Mão Tinh", "ho_thi", "Hổ Thị")
            } else {
                let so_b = earth_under(9, offset); // Earth branch under Heaven Dậu(9)
                (so_b, k1, k3, "mao_tinh", "Mão Tinh", "dong_xa", "Đông Xà")
            }
        }
    };

    // Assemble Tam Truyền steps with 12 Generals, Lục Thân, Tuần Độn Can & Tuần Không
    let dm_el = stem_element(day_stem);
    let step_meta = [
        (1u8, "so_truyen", "Sơ Truyền", so),
        (2u8, "trung_truyen", "Trung Truyền", trung),
        (3u8, "mat_truyen", "Mạt Truyền", mat),
    ];
    let mut steps = Vec::with_capacity(3);
    for (step_num, role_id, role_vi, b) in step_meta {
        let g = general_by_heaven[b];
        let (g_id, g_vi, _) = LIUREN_TWELVE_GENERALS[g];
        let b_el = branch_element(b);
        let rel_idx = (b_el + 5 - dm_el) % 5;
        let (rel_id, rel_vi) = SIX_RELATIVES[rel_idx];
        let void_flag = is_void(b);
        let (don_can_index, don_can_vi) = if void_flag {
            (None, None)
        } else {
            let dc = (b + 12 - xun_start_branch) % 12;
            (Some(dc), Some(STEMS_VI[dc].to_string()))
        };
        steps.push(LiurenTransmissionStepIR {
            step: step_num,
            role_id: role_id.to_string(),
            role_vi: role_vi.to_string(),
            branch_index: b,
            branch_vi: BRANCHES_VI[b].to_string(),
            element_vi: ELEMENTS_VI[b_el].to_string(),
            general_id: g_id.to_string(),
            general_vi: g_vi.to_string(),
            relative_id: rel_id.to_string(),
            relative_vi: rel_vi.to_string(),
            don_can_index,
            don_can_vi,
            is_tuan_khong: void_flag,
        });
    }

    let payload = LiurenChartPayload {
        schema_version: "1.0.0".to_string(),
        method: "da_liu_ren_classical".to_string(),
        iso_wall_clock,
        solar_term_index,
        solar_term_vi,
        day_stem_index: day_stem,
        day_stem_vi: STEMS_VI[day_stem].to_string(),
        day_branch_index: day_branch,
        day_branch_vi: BRANCHES_VI[day_branch].to_string(),
        day_pillar_vi: format!("{} {}", STEMS_VI[day_stem], BRANCHES_VI[day_branch]),
        day_sexagenary_index: day_sex,
        day_ky_cung_branch_index: day_ky,
        day_ky_cung_branch_vi: BRANCHES_VI[day_ky].to_string(),
        hour_branch_index: hour_branch,
        hour_branch_vi: BRANCHES_VI[hour_branch].to_string(),
        is_daytime,
        month_general: LiurenMonthGeneralIR {
            branch_index: month_general,
            branch_vi: BRANCHES_VI[month_general].to_string(),
            name_vi: LIUREN_MONTH_GENERALS[month_general].to_string(),
            element_vi: ELEMENTS_VI[branch_element(month_general)].to_string(),
        },
        plate_offset: offset,
        is_phuc_ngam,
        is_phan_ngam,
        distinct_lesson_count,
        quy_nhan: LiurenQuyNhanIR {
            is_daytime,
            heaven_branch_index: qn_heaven,
            heaven_branch_vi: BRANCHES_VI[qn_heaven].to_string(),
            earth_branch_index: qn_earth,
            earth_branch_vi: BRANCHES_VI[qn_earth].to_string(),
            is_forward: qn_forward,
            direction_vi: if qn_forward { "Thuận" } else { "Nghịch" }.to_string(),
        },
        tuan_khong: LiurenTuanKhongIR {
            xun_index,
            xun_name_vi: xun_name_vi.to_string(),
            branches: void_branches,
            branches_vi: [
                BRANCHES_VI[void_branches[0]].to_string(),
                BRANCHES_VI[void_branches[1]].to_string(),
            ],
        },
        dich_ma_branch_index: dich_ma,
        dich_ma_branch_vi: BRANCHES_VI[dich_ma].to_string(),
        tu_khoa,
        tam_truyen: LiurenTamTruyenIR {
            tong_mon: tong_mon.to_string(),
            tong_mon_vi: tong_mon_vi.to_string(),
            sub_type: sub_type.to_string(),
            sub_type_vi: sub_type_vi.to_string(),
            steps,
        },
        palaces,
    };

    let digest = sha256_canonical(&payload)?;

    Ok(LiurenChartIR {
        schema_version: payload.schema_version,
        method: payload.method,
        iso_wall_clock: payload.iso_wall_clock,
        solar_term_index: payload.solar_term_index,
        solar_term_vi: payload.solar_term_vi,
        day_stem_index: payload.day_stem_index,
        day_stem_vi: payload.day_stem_vi,
        day_branch_index: payload.day_branch_index,
        day_branch_vi: payload.day_branch_vi,
        day_pillar_vi: payload.day_pillar_vi,
        day_sexagenary_index: payload.day_sexagenary_index,
        day_ky_cung_branch_index: payload.day_ky_cung_branch_index,
        day_ky_cung_branch_vi: payload.day_ky_cung_branch_vi,
        hour_branch_index: payload.hour_branch_index,
        hour_branch_vi: payload.hour_branch_vi,
        is_daytime: payload.is_daytime,
        month_general: payload.month_general,
        plate_offset: payload.plate_offset,
        is_phuc_ngam: payload.is_phuc_ngam,
        is_phan_ngam: payload.is_phan_ngam,
        distinct_lesson_count: payload.distinct_lesson_count,
        quy_nhan: payload.quy_nhan,
        tuan_khong: payload.tuan_khong,
        dich_ma_branch_index: payload.dich_ma_branch_index,
        dich_ma_branch_vi: payload.dich_ma_branch_vi,
        tu_khoa: payload.tu_khoa,
        tam_truyen: payload.tam_truyen,
        palaces: payload.palaces,
        digest,
    })
}

/// Cast a deterministic Đại Lục Nhâm chart directly from `(dayStem, dayBranch, monthGeneral, hourBranch, isDaytime)`.
pub fn cast_liuren_direct(input: &LiurenDirectInput) -> Result<LiurenChartIR, String> {
    cast_liuren_internal(input, None, None, None)
}

/// Cast a deterministic Đại Lục Nhâm chart from a normalized temporal envelope (`NormalizedBirthTemporal`).
pub fn cast_liuren_chart(temporal: &NormalizedBirthTemporal) -> Result<LiurenChartIR, String> {
    let term_index = temporal.solar_term.term_index;
    if term_index >= 24 {
        return Err(format!("Invalid solar term index: {term_index}"));
    }
    let day_stem = temporal.pillars.day_pillar.stem_index % 10;
    let day_branch = temporal.pillars.day_pillar.branch_index % 12;
    let hour_branch = temporal.pillars.hour_pillar.branch_index % 12;
    let month_general = month_general_from_solar_term(term_index);
    let is_daytime = is_daytime_hour_branch(hour_branch);

    cast_liuren_internal(
        &LiurenDirectInput {
            day_stem,
            day_branch,
            month_general,
            hour_branch,
            is_daytime,
        },
        Some(temporal.input_echo.iso_wall_clock.clone()),
        Some(term_index),
        Some(temporal.solar_term.term_name_vi.clone()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sovana_geo_time::{CalendarMode, GeoTimeContext, LocationQuery, NormalizeBirthInput, TimeMode};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn load_geo() -> GeoTimeContext {
        let root = repo_root();
        let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin")).unwrap();
        let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json")).unwrap();
        let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json")).unwrap();
        let elec = std::fs::read(root.join("specs/axioms/electional.json")).unwrap();
        GeoTimeContext::from_bytes(&eph, &geo, &tz, &elec).unwrap()
    }

    #[test]
    fn liuren_month_general_zhongqi_boundaries() {
        let expected: [(f64, usize, &str); 12] = [
            (330.0, 11, "Đăng Minh"),   // Vũ Thủy -> Hợi
            (0.0, 10, "Hà Khôi"),       // Xuân Phân -> Tuất
            (30.0, 9, "Tòng Khôi"),     // Cốc Vũ -> Dậu
            (60.0, 8, "Truyền Tống"),   // Tiểu Mãn -> Thân
            (90.0, 7, "Tiểu Cát"),      // Hạ Chí -> Mùi
            (120.0, 6, "Thắng Quang"),  // Đại Thử -> Ngọ
            (150.0, 5, "Thái Ất"),      // Xử Thử -> Tỵ
            (180.0, 4, "Thiên Cương"),  // Thu Phân -> Thìn
            (210.0, 3, "Thái Xung"),    // Sương Giáng -> Mão
            (240.0, 2, "Công Tào"),     // Tiểu Tuyết -> Dần
            (270.0, 1, "Đại Cát"),      // Đông Chí -> Sửu
            (300.0, 0, "Thần Hậu"),     // Đại Hàn -> Tý
        ];
        for (lon, branch, name) in expected {
            assert_eq!(month_general_from_solar_longitude(lon), branch, "lon={lon}");
            assert_eq!(month_general_from_solar_longitude(lon + 29.99), branch, "lon+29.99");
            assert_eq!(LIUREN_MONTH_GENERALS[branch], name);
        }
        // Check alignment with 24 solar terms (`0=Xuân Phân..23=Kinh Trập`)
        assert_eq!(month_general_from_solar_term(22), 11); // Vũ Thủy -> Hợi
        assert_eq!(month_general_from_solar_term(23), 11); // Kinh Trập -> Hợi
        assert_eq!(month_general_from_solar_term(0), 10);  // Xuân Phân -> Tuất
        assert_eq!(month_general_from_solar_term(18), 1);  // Đông Chí -> Sửu
        assert_eq!(month_general_from_solar_term(6), 7);   // Hạ Chí -> Mùi
    }

    #[test]
    fn liuren_all_720_charts_valid_and_cover_all_9_tong_mon() {
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut sub_counts: HashMap<String, usize> = HashMap::new();

        for sex in 0..60 {
            let day_stem = sex % 10;
            let day_branch = sex % 12;
            for offset in 0..12 {
                let hour_branch = 6; // Ngọ (daytime)
                let month_general = (hour_branch + offset) % 12;
                let chart = cast_liuren_direct(&LiurenDirectInput {
                    day_stem,
                    day_branch,
                    month_general,
                    hour_branch,
                    is_daytime: true,
                })
                .expect("every valid 60x12 chart must succeed");

                assert_eq!(chart.palaces.len(), 12);
                assert_eq!(chart.tu_khoa.len(), 4);
                assert_eq!(chart.tam_truyen.steps.len(), 3);
                assert_eq!(chart.digest.len(), 64);

                // Every palace has distinct heaven branch and distinct general
                let mut heaven_seen = [false; 12];
                let mut gen_seen = [false; 12];
                for p in &chart.palaces {
                    assert!(!heaven_seen[p.heaven_branch_index]);
                    heaven_seen[p.heaven_branch_index] = true;
                    let g_idx = LIUREN_TWELVE_GENERALS
                        .iter()
                        .position(|(id, _, _)| *id == p.general_id)
                        .unwrap();
                    assert!(!gen_seen[g_idx]);
                    gen_seen[g_idx] = true;
                }

                *counts.entry(chart.tam_truyen.tong_mon.clone()).or_insert(0) += 1;
                *sub_counts
                    .entry(chart.tam_truyen.sub_type.clone())
                    .or_insert(0) += 1;
            }
        }

        // Verify ALL 9 classical Tông Môn are represented
        let all_nine = [
            "tac_khac",
            "ty_dung",
            "thiep_hai",
            "dao_khac",
            "mao_tinh",
            "biet_trach",
            "bat_chuyen",
            "phuc_ngam",
            "phan_ngam",
        ];
        for tm in all_nine {
            assert!(
                counts.get(tm).copied().unwrap_or(0) > 0,
                "Missing Tông Môn {tm} in 720-chart sweep! counts={counts:?}"
            );
        }
        assert_eq!(counts["phuc_ngam"], 60);
        assert_eq!(counts["phan_ngam"], 60);
        assert_eq!(sub_counts["tinh_lan"], 6); // Đinh/Kỷ/Tân x Sửu/Mùi
        assert_eq!(sub_counts["vo_y"], 54);
        assert_eq!(counts.values().sum::<usize>(), 720);
    }

    #[test]
    fn liuren_classical_nine_tong_mon_textbook_cases() {
        // 1a. Tặc Khắc — Nguyên Thủ (Thượng Khắc Hạ): Giáp Tý, offset=1 (Sửu gia Tý) -> K3: Sửu(E) controls Tý(Wa)
        // Wait: check Giáp Tý, offset=3 (Mão gia Tý): K1: Dần->Tỵ(F), K2: Tỵ->Thân(M) Hạ Tặc Thượng (Trùng Thẩm)
        let trung_tham = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 0,   // Tý
            month_general: 9, // Dậu
            hour_branch: 6,  // Ngọ (offset=3)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(trung_tham.tam_truyen.tong_mon, "tac_khac");
        assert_eq!(trung_tham.tam_truyen.sub_type, "trung_tham");
        assert_eq!(
            trung_tham.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![8, 11, 2] // Thân -> Hợi -> Dần
        );

        // 1b. Tặc Khắc — Nguyên Thủ (Thượng Khắc Hạ): Mậu Thìn, offset=9
        let nguyen_thu = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 4,     // Mậu
            day_branch: 4,   // Thìn
            month_general: 3, // Mão
            hour_branch: 6,  // Ngọ (offset=9)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(nguyen_thu.tam_truyen.tong_mon, "tac_khac");
        assert_eq!(nguyen_thu.tam_truyen.sub_type, "nguyen_thu");
        assert_eq!(
            nguyen_thu.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![2, 11, 8] // Dần -> Hợi -> Thân
        );

        // 2. Tỷ Dụng — Tri Nhất: Giáp Tý, offset=5 (Mùi gia Dần, Tý gia Mùi)
        // K1: Giáp(W) controls Mùi(E, Yin); K2: Mùi(E) controls Tý(Wa, Yang) -> picks Tý (Yang)
        let ty_dung = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 0,   // Tý
            month_general: 11, // Hợi
            hour_branch: 6,  // Ngọ (offset=5)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(ty_dung.tam_truyen.tong_mon, "ty_dung");
        assert_eq!(ty_dung.tam_truyen.sub_type, "tri_nhat");
        assert_eq!(
            ty_dung.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![0, 5, 10] // Tý -> Tỵ -> Tuất
        );

        // 3a. Thiệp Hại — Depth wins: Giáp Thân, offset=2 -> Thìn(depth 3) beats Tý(depth 1)
        let thiep_hai_depth = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 8,   // Thân
            month_general: 8, // Thân
            hour_branch: 6,  // Ngọ (offset=2)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(thiep_hai_depth.tam_truyen.tong_mon, "thiep_hai");
        assert_eq!(thiep_hai_depth.tam_truyen.sub_type, "thiep_hai");
        assert_eq!(
            thiep_hai_depth.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![4, 6, 8] // Thìn -> Ngọ -> Thân
        );

        // 3b. Thiệp Hại — Kiến Cơ (Mạnh tie-breaker): Bính Tý, offset=7 -> Tý@Tỵ(Mạnh) beats Dần@Mùi(Quý), both depth 4
        let kien_co = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 2,     // Bính
            day_branch: 0,   // Tý
            month_general: 1, // Sửu
            hour_branch: 6,  // Ngọ (offset=7)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(kien_co.tam_truyen.tong_mon, "thiep_hai");
        assert_eq!(kien_co.tam_truyen.sub_type, "kien_co");
        assert_eq!(
            kien_co.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![0, 7, 2] // Tý -> Mùi -> Dần
        );

        // 4a. Dao Khắc — Hạo Thỉ: Giáp Thìn, offset=4 -> Thân -> Tý -> Thìn
        let dao_hao_shi = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 4,   // Thìn
            month_general: 10, // Tuất
            hour_branch: 6,  // Ngọ (offset=4)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(dao_hao_shi.tam_truyen.tong_mon, "dao_khac");
        assert_eq!(dao_hao_shi.tam_truyen.sub_type, "hao_shi");
        assert_eq!(
            dao_hao_shi.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![8, 0, 4] // Thân -> Tý -> Thìn
        );

        // 4b. Dao Khắc — Đạn Xạ: Canh Thìn, offset=3 -> Dần -> Tỵ -> Thân
        let dao_dan_xa = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 6,     // Canh
            day_branch: 4,   // Thìn
            month_general: 9, // Dậu
            hour_branch: 6,  // Ngọ (offset=3)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(dao_dan_xa.tam_truyen.tong_mon, "dao_khac");
        assert_eq!(dao_dan_xa.tam_truyen.sub_type, "dan_xa");
        assert_eq!(
            dao_dan_xa.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![2, 5, 8] // Dần -> Tỵ -> Thân
        );

        // 5a. Mão Tinh — Hổ Thị (Yang): Mậu Thân, offset=1 -> Tuất -> Dậu -> Ngọ
        let mao_ho_thi = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 4,     // Mậu
            day_branch: 8,   // Thân
            month_general: 7, // Mùi
            hour_branch: 6,  // Ngọ (offset=1)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(mao_ho_thi.tam_truyen.tong_mon, "mao_tinh");
        assert_eq!(mao_ho_thi.tam_truyen.sub_type, "ho_thi");
        assert_eq!(
            mao_ho_thi.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![10, 9, 6] // Tuất -> Dậu -> Ngọ
        );

        // 5b. Mão Tinh — Đông Xà (Yin): Kỷ Dậu, offset=11 -> Tuất -> Ngọ -> Thân
        let mao_dong_xa = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 5,     // Kỷ
            day_branch: 9,   // Dậu
            month_general: 5, // Tỵ
            hour_branch: 6,  // Ngọ (offset=11)
            is_daytime: false,
        })
        .unwrap();
        assert_eq!(mao_dong_xa.tam_truyen.tong_mon, "mao_tinh");
        assert_eq!(mao_dong_xa.tam_truyen.sub_type, "dong_xa");
        assert_eq!(
            mao_dong_xa.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![10, 6, 8] // Tuất -> Ngọ -> Thân
        );

        // 6a. Biệt Trạch (Yang): Mậu Ngọ, offset=1 -> Sơ=Dần(2), Trung=Ngọ(6), Mạt=Ngọ(6)
        let biet_trach_duong = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 4,     // Mậu
            day_branch: 6,   // Ngọ
            month_general: 7, // Mùi
            hour_branch: 6,  // Ngọ (offset=1)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(biet_trach_duong.tam_truyen.tong_mon, "biet_trach");
        assert_eq!(biet_trach_duong.tam_truyen.sub_type, "biet_trach_duong");
        assert_eq!(
            biet_trach_duong.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![2, 6, 6] // Dần -> Ngọ -> Ngọ
        );

        // 6b. Biệt Trạch (Yin): Tân Sửu, offset=3 -> Sơ=Tỵ(5), Trung=Sửu(1), Mạt=Sửu(1)
        let biet_trach_am = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 7,     // Tân
            day_branch: 1,   // Sửu
            month_general: 9, // Dậu
            hour_branch: 6,  // Ngọ (offset=3)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(biet_trach_am.tam_truyen.tong_mon, "biet_trach");
        assert_eq!(biet_trach_am.tam_truyen.sub_type, "biet_trach_am");
        assert_eq!(
            biet_trach_am.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![5, 1, 1] // Tỵ -> Sửu -> Sửu
        );

        // 7a. Bát Chuyên (Yang): Giáp Dần, offset=4 -> Sơ=Thân(8), Trung=Ngọ(6), Mạt=Ngọ(6)
        let bat_chuyen_duong = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 2,   // Dần
            month_general: 10, // Tuất
            hour_branch: 6,  // Ngọ (offset=4)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(bat_chuyen_duong.tam_truyen.tong_mon, "bat_chuyen");
        assert_eq!(bat_chuyen_duong.tam_truyen.sub_type, "bat_chuyen_duong");
        assert_eq!(
            bat_chuyen_duong.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![8, 6, 6] // Thân -> Ngọ -> Ngọ
        );

        // 7b. Bát Chuyên (Yin): Kỷ Mùi, offset=1 -> k1=Thân(8), k4=Dậu(9) -> Sơ=Mùi(7), Trung=Thân(8), Mạt=Thân(8)
        let bat_chuyen_am = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 5,     // Kỷ
            day_branch: 7,   // Mùi
            month_general: 7, // Mùi
            hour_branch: 6,  // Ngọ (offset=1)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(bat_chuyen_am.tam_truyen.tong_mon, "bat_chuyen");
        assert_eq!(bat_chuyen_am.tam_truyen.sub_type, "bat_chuyen_am");
        assert_eq!(
            bat_chuyen_am.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![7, 8, 8] // Mùi -> Thân -> Thân
        );

        // 8a. Phục Ngâm — Tự Nhâm (Yang): Giáp Tý, offset=0 -> Dần -> Tỵ -> Thân
        let phuc_tu_nham = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,
            day_branch: 0,
            month_general: 6,
            hour_branch: 6,
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(phuc_tu_nham.tam_truyen.tong_mon, "phuc_ngam");
        assert_eq!(phuc_tu_nham.tam_truyen.sub_type, "tu_nham");
        assert_eq!(
            phuc_tu_nham.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![2, 5, 8] // Dần -> Tỵ -> Thân
        );

        // 8b. Phục Ngâm — Bất Ngu (Ất day control): Ất Sửu, offset=0 -> Thìn -> Tuất -> Mùi
        let phuc_bat_ngu = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 1,
            day_branch: 1,
            month_general: 6,
            hour_branch: 6,
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(phuc_bat_ngu.tam_truyen.tong_mon, "phuc_ngam");
        assert_eq!(phuc_bat_ngu.tam_truyen.sub_type, "bat_ngu");
        assert_eq!(
            phuc_bat_ngu.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![4, 10, 7] // Thìn -> Tuất -> Mùi
        );

        // 8c. Phục Ngâm — Đỗ Truyền (Yin, no control): Đinh Mão, offset=0 -> Mão -> Tý -> Ngọ
        let phuc_do_truyen = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 3,
            day_branch: 3,
            month_general: 6,
            hour_branch: 6,
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(phuc_do_truyen.tam_truyen.tong_mon, "phuc_ngam");
        assert_eq!(phuc_do_truyen.tam_truyen.sub_type, "do_truyen");
        assert_eq!(
            phuc_do_truyen.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![3, 0, 6] // Mão -> Tý -> Ngọ
        );

        // 9a. Phản Ngâm — Tỉnh Lan (no control): Tân Sửu, offset=6 -> Hợi -> Mùi -> Thìn
        let phan_tinh_lan = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 7,     // Tân
            day_branch: 1,   // Sửu
            month_general: 0, // Tý
            hour_branch: 6,  // Ngọ (offset=6)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(phan_tinh_lan.tam_truyen.tong_mon, "phan_ngam");
        assert_eq!(phan_tinh_lan.tam_truyen.sub_type, "tinh_lan");
        assert_eq!(
            phan_tinh_lan.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![11, 7, 4] // Hợi -> Mùi -> Thìn
        );

        // 9b. Phản Ngâm — Vô Y (with control): Giáp Tý, offset=6
        // K2(Dần) & K3(Ngọ) are Hạ Tặc Thượng (both Yang); Dần(depth 4) beats Ngọ(depth 2) -> Dần -> Thân -> Dần
        let phan_vo_y = cast_liuren_direct(&LiurenDirectInput {
            day_stem: 0,     // Giáp
            day_branch: 0,   // Tý
            month_general: 0, // Tý
            hour_branch: 6,  // Ngọ (offset=6)
            is_daytime: true,
        })
        .unwrap();
        assert_eq!(phan_vo_y.tam_truyen.tong_mon, "phan_ngam");
        assert_eq!(phan_vo_y.tam_truyen.sub_type, "vo_y");
        assert_eq!(
            phan_vo_y.tam_truyen.steps.iter().map(|s| s.branch_index).collect::<Vec<_>>(),
            vec![2, 8, 2] // Dần -> Thân -> Dần
        );
    }

    #[test]
    fn liuren_temporal_wrapper_and_golden_vectors() {
        let geo = load_geo();
        let temporal = geo
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: 2024,
                month: 12,
                day: 22,
                hour: 10,
                minute: 0,
                second: Some(0),
                location: LocationQuery::NameOrCode("Hà Nội".to_string()),
                iana_time_zone: None,
                calendar_mode: Some(CalendarMode::VnUtc7),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: Some(TimeMode::TrueSolar),
                migration_destination: None,
            })
            .unwrap();
        let chart = cast_liuren_chart(&temporal).unwrap();
        assert_eq!(chart.solar_term_vi.as_deref(), Some("Đông Chí"));
        assert_eq!(chart.month_general.branch_index, 1); // Sửu Đại Cát
        assert_eq!(chart.month_general.name_vi, "Đại Cát");
        assert_eq!(chart.digest.len(), 64);

        let path = repo_root().join("tests/golden/liuren_golden_vectors.json");
        if !path.exists() {
            return;
        }
        let raw = std::fs::read_to_string(&path).expect("read liuren_golden_vectors.json");
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse golden JSON");
        let list = parsed["vectors"].as_array().expect("vectors array");
        assert!(list.len() >= 10, "expected at least 10 golden vectors");

        let mut covered_tong_mon = std::collections::HashSet::new();
        for v in list {
            let id = v["id"].as_str().unwrap();
            let mode = v["mode"].as_str().unwrap();
            let chart = if mode == "direct" {
                let inp = &v["input"];
                cast_liuren_direct(&LiurenDirectInput {
                    day_stem: inp["dayStem"].as_u64().unwrap() as usize,
                    day_branch: inp["dayBranch"].as_u64().unwrap() as usize,
                    month_general: inp["monthGeneral"].as_u64().unwrap() as usize,
                    hour_branch: inp["hourBranch"].as_u64().unwrap() as usize,
                    is_daytime: inp["isDaytime"].as_bool().unwrap(),
                })
                .unwrap()
            } else {
                let inp = &v["input"];
                let t = geo
                    .normalize_birth_temporal(&NormalizeBirthInput {
                        year: inp["year"].as_i64().unwrap() as i32,
                        month: inp["month"].as_u64().unwrap() as u32,
                        day: inp["day"].as_u64().unwrap() as u32,
                        hour: inp["hour"].as_u64().unwrap() as u32,
                        minute: inp["minute"].as_u64().unwrap() as u32,
                        second: Some(0),
                        location: LocationQuery::NameOrCode(
                            inp["location"].as_str().unwrap().to_string(),
                        ),
                        iana_time_zone: None,
                        calendar_mode: Some(CalendarMode::VnUtc7),
                        leap_month_policy: None,
                        late_zi_policy: None,
                        time_mode: Some(TimeMode::TrueSolar),
                        migration_destination: None,
                    })
                    .unwrap();
                cast_liuren_chart(&t).unwrap()
            };
            let exp = &v["expected"];
            assert_eq!(chart.day_pillar_vi, exp["dayPillarVi"].as_str().unwrap(), "{id} dayPillarVi");
            assert_eq!(chart.month_general.branch_index as u64, exp["monthGeneralBranch"].as_u64().unwrap(), "{id} monthGeneralBranch");
            assert_eq!(chart.month_general.name_vi, exp["monthGeneralVi"].as_str().unwrap(), "{id} monthGeneralVi");
            assert_eq!(chart.plate_offset as u64, exp["plateOffset"].as_u64().unwrap(), "{id} plateOffset");
            assert_eq!(chart.tam_truyen.tong_mon, exp["tongMon"].as_str().unwrap(), "{id} tongMon");
            assert_eq!(chart.tam_truyen.sub_type, exp["subType"].as_str().unwrap(), "{id} subType");
            let exp_steps: Vec<usize> = exp["tamTruyenBranches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as usize)
                .collect();
            let got_steps: Vec<usize> = chart
                .tam_truyen
                .steps
                .iter()
                .map(|s| s.branch_index)
                .collect();
            assert_eq!(got_steps, exp_steps, "{id} tamTruyenBranches");
            let exp_rels: Vec<&str> = exp["tamTruyenRelativesVi"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect();
            let got_rels: Vec<&str> = chart
                .tam_truyen
                .steps
                .iter()
                .map(|s| s.relative_vi.as_str())
                .collect();
            assert_eq!(got_rels, exp_rels, "{id} tamTruyenRelativesVi");
            let exp_gens: Vec<&str> = exp["tamTruyenGeneralsVi"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect();
            let got_gens: Vec<&str> = chart
                .tam_truyen
                .steps
                .iter()
                .map(|s| s.general_vi.as_str())
                .collect();
            assert_eq!(got_gens, exp_gens, "{id} tamTruyenGeneralsVi");
            assert_eq!(chart.quy_nhan.heaven_branch_index as u64, exp["quyNhanHeavenBranch"].as_u64().unwrap(), "{id} quyNhanHeavenBranch");
            assert_eq!(chart.quy_nhan.earth_branch_index as u64, exp["quyNhanEarthBranch"].as_u64().unwrap(), "{id} quyNhanEarthBranch");
            assert_eq!(chart.quy_nhan.is_forward, exp["quyNhanIsForward"].as_bool().unwrap(), "{id} quyNhanIsForward");
            let exp_void: Vec<usize> = exp["tuanKhongBranches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap() as usize)
                .collect();
            assert_eq!(chart.tuan_khong.branches.to_vec(), exp_void, "{id} tuanKhongBranches");
            assert_eq!(chart.digest, exp["digest"].as_str().unwrap(), "{id} digest");
            covered_tong_mon.insert(chart.tam_truyen.tong_mon.clone());
        }
        assert_eq!(covered_tong_mon.len(), 9, "golden vectors must cover all 9 Tông Môn");
    }
}
