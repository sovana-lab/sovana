//! Pure Rust deterministic **Huyền Không Phi Tinh (Xuan Kong Flying Stars) × Bát Trạch
//! (Eight Mansions)** Feng Shui engine (`sovana-east::fengshui`).
//!
//! Implements classical **Trầm Thị Huyền Không Học (沈氏玄空學)** and **Bát Trạch Minh Cảnh
//! (八宅明鏡)** with 100% bit-exact RFC 8785 JCS SHA-256 lockstep with
//! `packages/kernel/src/fengshui.ts`:
//! - **24 Mountains (24 Sơn Hướng)** degree mapper (`[0°, 360°)` -> 24 sectors × 15°, centered on
//!   `0° = Tý 352.5°..7.5°`), Lo Shu Trigram (`1..=9`), Tam Nguyên Long (`Địa / Thiên / Nhân`),
//!   Huyền Không Yin/Yang flight polarity, and **Đại Không Vong / Tiểu Không Vong** (`±1.5°`)
//!   boundary ambiguity flags (computed in exact integer `1/10,000°` ticks).
//! - **Tam Nguyên Cửu Vận (Periods 1–9)** year mapper (`1864 + 20k`, e.g. `1984–2003 = 7`,
//!   `2004–2023 = 8`, `2024–2043 = 9`), Vận Bàn (Period Base Plate), Sơn Tinh (Mountain Star),
//!   and Hướng Tinh (Facing/Water Star) flying forward (Yang) or backward (Yin), including the
//!   classical Star 5 (Ngũ Hoàng) center-entry polarity rule.
//! - **Classical Chart Structures (Cách Cục)**: `Vượng Sơn Vượng Hướng`, `Thượng Sơn Hạ Thủy`,
//!   `Song Tinh Đáo Hướng`, `Song Tinh Đáo Tọa`, plus special formations (`Toàn Bàn Hợp Thập`,
//!   `Phục Ngâm`, `Phản Ngâm`, `Phụ Mẫu Tam Ban Quái`, `Liên Châu Tam Ban Quái`) and
//!   **Lưu Niên Phi Tinh (Annual Flying Star)** for any `targetYear`.
//! - **Bát Trạch (Eight Mansions)**: Universal Quái Mệnh (Kua `1..=9`, mapping `5 -> 2` for male
//!   and `5 -> 8` for female), Đông Tứ Mệnh (`1,3,4,9`) vs Tây Tứ Mệnh (`2,6,7,8`), exact 3-bit
//!   Trigram XOR **Bát Du Niên** (`Sinh Khí, Thiên Y, Diên Niên, Phục Vị` / `Họa Hại, Lục Sát,
//!   Ngũ Quỷ, Tuyệt Mệnh`), and House-to-Person compatibility summary.
//! - Canonical RFC 8785 JCS SHA-256 `digest`.
//!
//! Zero filesystem I/O, zero `tokio`, `wasm32-unknown-unknown`-compatible.

use crate::types::Gender;
use serde::{Deserialize, Serialize};
use sovana_geo_time::{floor_div, floor_mod, sha256_canonical};

const FULL_CIRCLE_TICKS: i64 = 3_600_000; // 360.0000°
const HALF_CIRCLE_TICKS: i64 = 1_800_000; // 180.0000°
const MOUNTAIN_TICKS: i64 = 150_000; // 15.0000°
const HALF_MOUNTAIN_TICKS: i64 = 75_000; // 7.5000°
const VOID_THRESHOLD_TICKS: i64 = 15_000; // 1.5000°

/// Clockwise outer Lo Shu compass ring (N -> NE -> E -> SE -> S -> SW -> W -> NW).
pub const FENGSHUI_OUTER_RING: [u8; 8] = [1, 8, 3, 4, 9, 2, 7, 6];

/// Lo Shu palace metadata (`index = palace - 1` for `palace` in `1..=9`).
const PALACE_META: [(&str, &str, &str); 9] = [
    ("Khảm", "Bắc", "Thủy"),        // 1
    ("Khôn", "Tây Nam", "Thổ"),     // 2
    ("Chấn", "Đông", "Mộc"),        // 3
    ("Tốn", "Đông Nam", "Mộc"),     // 4
    ("Trung", "Trung Cung", "Thổ"), // 5
    ("Càn", "Tây Bắc", "Kim"),      // 6
    ("Đoài", "Tây", "Kim"),         // 7
    ("Cấn", "Đông Bắc", "Thổ"),     // 8
    ("Ly", "Nam", "Hỏa"),           // 9
];

/// Flying Star metadata (`index = star - 1` for `star` in `1..=9`):
/// `(short_vi, full_vi, element_vi)`.
const FLYING_STAR_META: [(&str, &str, &str); 9] = [
    ("Nhất Bạch", "Nhất Bạch Tham Lang", "Thủy"), // 1
    ("Nhị Hắc", "Nhị Hắc Cự Môn", "Thổ"),         // 2
    ("Tam Bích", "Tam Bích Lộc Tồn", "Mộc"),      // 3
    ("Tứ Lục", "Tứ Lục Văn Khúc", "Mộc"),         // 4
    ("Ngũ Hoàng", "Ngũ Hoàng Liêm Trinh", "Thổ"), // 5
    ("Lục Bạch", "Lục Bạch Vũ Khúc", "Kim"),      // 6
    ("Thất Xích", "Thất Xích Phá Quân", "Kim"),   // 7
    ("Bát Bạch", "Bát Bạch Tả Phụ", "Thổ"),       // 8
    ("Cửu Tử", "Cửu Tử Hữu Bật", "Hỏa"),          // 9
];

/// Trigram 3-bit line encoding (`bit0=bottom, bit1=middle, bit2=top; 1=Yang, 0=Yin`)
/// indexed by `palace - 1` for Lo Shu `1..=9` (index 4 / Trung Cung unused).
const PALACE_TRIGRAM_BITS: [u8; 9] = [
    0b010, // 1: Khảm
    0b000, // 2: Khôn
    0b001, // 3: Chấn
    0b110, // 4: Tốn
    0b000, // 5: Trung (unused)
    0b111, // 6: Càn
    0b011, // 7: Đoài
    0b100, // 8: Cấn
    0b101, // 9: Ly
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum YuanLong {
    Dia,
    Thien,
    Nhan,
}

impl YuanLong {
    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::Dia => "Địa Nguyên Long",
            Self::Thien => "Thiên Nguyên Long",
            Self::Nhan => "Nhân Nguyên Long",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Polarity {
    Yang,
    Yin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VoidBoundaryKind {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "tieu-khong-vong")]
    TieuKhongVong,
    #[serde(rename = "dai-khong-vong")]
    DaiKhongVong,
}

impl VoidBoundaryKind {
    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::None => "Chính Hướng (Hạ Quái)",
            Self::TieuKhongVong => "Tiểu Không Vong",
            Self::DaiKhongVong => "Đại Không Vong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum YuanCycle {
    Upper,
    Middle,
    Lower,
}

impl YuanCycle {
    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::Upper => "Thượng Nguyên",
            Self::Middle => "Trung Nguyên",
            Self::Lower => "Hạ Nguyên",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChartStructureKind {
    #[serde(rename = "vuong-son-vuong-huong")]
    VuongSonVuongHuong,
    #[serde(rename = "thuong-son-ha-thuy")]
    ThuongSonHaThuy,
    #[serde(rename = "song-tinh-dao-huong")]
    SongTinhDaoHuong,
    #[serde(rename = "song-tinh-dao-toa")]
    SongTinhDaoToa,
}

impl ChartStructureKind {
    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::VuongSonVuongHuong => "Vượng Sơn Vượng Hướng",
            Self::ThuongSonHaThuy => "Thượng Sơn Hạ Thủy",
            Self::SongTinhDaoHuong => "Song Tinh Đáo Hướng",
            Self::SongTinhDaoToa => "Song Tinh Đáo Tọa",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LifeGroup {
    East,
    West,
}

impl LifeGroup {
    pub const fn person_label_vi(self) -> &'static str {
        match self {
            Self::East => "Đông Tứ Mệnh",
            Self::West => "Tây Tứ Mệnh",
        }
    }

    pub const fn house_label_vi(self) -> &'static str {
        match self {
            Self::East => "Đông Tứ Trạch",
            Self::West => "Tây Tứ Trạch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BatDuNienId {
    #[serde(rename = "sinh-khi")]
    SinhKhi,
    #[serde(rename = "thien-y")]
    ThienY,
    #[serde(rename = "dien-nien")]
    DienNien,
    #[serde(rename = "phuc-vi")]
    PhucVi,
    #[serde(rename = "hoa-hai")]
    HoaHai,
    #[serde(rename = "luc-sat")]
    LucSat,
    #[serde(rename = "ngu-quy")]
    NguQuy,
    #[serde(rename = "tuyet-menh")]
    TuyetMenh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompatibilityVerdict {
    #[serde(rename = "full-match")]
    FullMatch,
    #[serde(rename = "facing-match-only")]
    FacingMatchOnly,
    #[serde(rename = "sitting-match-only")]
    SittingMatchOnly,
    #[serde(rename = "mismatch")]
    Mismatch,
}

impl CompatibilityVerdict {
    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::FullMatch => "Tọa Hướng Song Cát",
            Self::FacingMatchOnly => "Hợp Hướng Không Hợp Tọa",
            Self::SittingMatchOnly => "Hợp Tọa Không Hợp Hướng",
            Self::Mismatch => "Tọa Hướng Đều Không Hợp Mệnh",
        }
    }
}

/// Static definition of one of the 24 Mountains (Nhị Thập Tứ Sơn).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MountainSpec {
    pub index: usize,
    pub id: &'static str,
    pub name_vi: &'static str,
    pub han_zi: &'static str,
    pub palace: u8,
    pub yuan_long: YuanLong,
    pub is_yang: bool,
    pub element_vi: &'static str,
}

/// All 24 Mountains ordered clockwise starting at `0° = Tý` (`352.5°..7.5°`).
pub const TWENTY_FOUR_MOUNTAINS: [MountainSpec; 24] = [
    MountainSpec { index: 0,  id: "ty",     name_vi: "Tý",   han_zi: "子", palace: 1, yuan_long: YuanLong::Thien, is_yang: false, element_vi: "Thủy" },
    MountainSpec { index: 1,  id: "quy",    name_vi: "Quý",  han_zi: "癸", palace: 1, yuan_long: YuanLong::Nhan,  is_yang: false, element_vi: "Thủy" },
    MountainSpec { index: 2,  id: "suu",    name_vi: "Sửu",  han_zi: "丑", palace: 8, yuan_long: YuanLong::Dia,   is_yang: false, element_vi: "Thổ" },
    MountainSpec { index: 3,  id: "can-ne", name_vi: "Cấn",  han_zi: "艮", palace: 8, yuan_long: YuanLong::Thien, is_yang: true,  element_vi: "Thổ" },
    MountainSpec { index: 4,  id: "dan",    name_vi: "Dần",  han_zi: "寅", palace: 8, yuan_long: YuanLong::Nhan,  is_yang: true,  element_vi: "Mộc" },
    MountainSpec { index: 5,  id: "giap",   name_vi: "Giáp", han_zi: "甲", palace: 3, yuan_long: YuanLong::Dia,   is_yang: true,  element_vi: "Mộc" },
    MountainSpec { index: 6,  id: "mao",    name_vi: "Mão",  han_zi: "卯", palace: 3, yuan_long: YuanLong::Thien, is_yang: false, element_vi: "Mộc" },
    MountainSpec { index: 7,  id: "at",     name_vi: "Ất",   han_zi: "乙", palace: 3, yuan_long: YuanLong::Nhan,  is_yang: false, element_vi: "Mộc" },
    MountainSpec { index: 8,  id: "thin",   name_vi: "Thìn", han_zi: "辰", palace: 4, yuan_long: YuanLong::Dia,   is_yang: false, element_vi: "Thổ" },
    MountainSpec { index: 9,  id: "ton",    name_vi: "Tốn",  han_zi: "巽", palace: 4, yuan_long: YuanLong::Thien, is_yang: true,  element_vi: "Mộc" },
    MountainSpec { index: 10, id: "ty-se",  name_vi: "Tỵ",   han_zi: "巳", palace: 4, yuan_long: YuanLong::Nhan,  is_yang: true,  element_vi: "Hỏa" },
    MountainSpec { index: 11, id: "binh",   name_vi: "Bính", han_zi: "丙", palace: 9, yuan_long: YuanLong::Dia,   is_yang: true,  element_vi: "Hỏa" },
    MountainSpec { index: 12, id: "ngo",    name_vi: "Ngọ",  han_zi: "午", palace: 9, yuan_long: YuanLong::Thien, is_yang: false, element_vi: "Hỏa" },
    MountainSpec { index: 13, id: "dinh",   name_vi: "Đinh", han_zi: "丁", palace: 9, yuan_long: YuanLong::Nhan,  is_yang: false, element_vi: "Hỏa" },
    MountainSpec { index: 14, id: "mui",    name_vi: "Mùi",  han_zi: "未", palace: 2, yuan_long: YuanLong::Dia,   is_yang: false, element_vi: "Thổ" },
    MountainSpec { index: 15, id: "khon",   name_vi: "Khôn", han_zi: "坤", palace: 2, yuan_long: YuanLong::Thien, is_yang: true,  element_vi: "Thổ" },
    MountainSpec { index: 16, id: "than",   name_vi: "Thân", han_zi: "申", palace: 2, yuan_long: YuanLong::Nhan,  is_yang: true,  element_vi: "Kim" },
    MountainSpec { index: 17, id: "canh",   name_vi: "Canh", han_zi: "庚", palace: 7, yuan_long: YuanLong::Dia,   is_yang: true,  element_vi: "Kim" },
    MountainSpec { index: 18, id: "dau",    name_vi: "Dậu",  han_zi: "酉", palace: 7, yuan_long: YuanLong::Thien, is_yang: false, element_vi: "Kim" },
    MountainSpec { index: 19, id: "tan",    name_vi: "Tân",  han_zi: "辛", palace: 7, yuan_long: YuanLong::Nhan,  is_yang: false, element_vi: "Kim" },
    MountainSpec { index: 20, id: "tuat",   name_vi: "Tuất", han_zi: "戌", palace: 6, yuan_long: YuanLong::Dia,   is_yang: false, element_vi: "Thổ" },
    MountainSpec { index: 21, id: "can-nw", name_vi: "Càn",  han_zi: "乾", palace: 6, yuan_long: YuanLong::Thien, is_yang: true,  element_vi: "Kim" },
    MountainSpec { index: 22, id: "hoi",    name_vi: "Hợi",  han_zi: "亥", palace: 6, yuan_long: YuanLong::Nhan,  is_yang: true,  element_vi: "Thủy" },
    MountainSpec { index: 23, id: "nham",   name_vi: "Nhâm", han_zi: "壬", palace: 1, yuan_long: YuanLong::Dia,   is_yang: true,  element_vi: "Thủy" },
];

#[derive(Debug, Clone, Copy)]
struct BatDuNienMeta {
    id: BatDuNienId,
    name_vi: &'static str,
    classical_star_vi: &'static str,
    element_vi: &'static str,
    is_auspicious: bool,
    polarity_vi: &'static str,
    rank: u8,
}

/// Bát Du Niên lookup table indexed by `trigram_a_bits ^ trigram_b_bits` (`0..8`).
const BAT_DU_NIEN_BY_XOR: [BatDuNienMeta; 8] = [
    BatDuNienMeta { id: BatDuNienId::PhucVi,    name_vi: "Phục Vị",    classical_star_vi: "Tả Phụ",     element_vi: "Mộc",  is_auspicious: true,  polarity_vi: "Cát",  rank: 4 }, // 0b000
    BatDuNienMeta { id: BatDuNienId::HoaHai,    name_vi: "Họa Hại",    classical_star_vi: "Lộc Tồn",    element_vi: "Thổ",  is_auspicious: false, polarity_vi: "Hung", rank: 5 }, // 0b001
    BatDuNienMeta { id: BatDuNienId::TuyetMenh, name_vi: "Tuyệt Mệnh", classical_star_vi: "Phá Quân",   element_vi: "Kim",  is_auspicious: false, polarity_vi: "Hung", rank: 8 }, // 0b010
    BatDuNienMeta { id: BatDuNienId::ThienY,    name_vi: "Thiên Y",    classical_star_vi: "Cự Môn",     element_vi: "Thổ",  is_auspicious: true,  polarity_vi: "Cát",  rank: 2 }, // 0b011
    BatDuNienMeta { id: BatDuNienId::SinhKhi,   name_vi: "Sinh Khí",   classical_star_vi: "Tham Lang",  element_vi: "Mộc",  is_auspicious: true,  polarity_vi: "Cát",  rank: 1 }, // 0b100
    BatDuNienMeta { id: BatDuNienId::LucSat,    name_vi: "Lục Sát",    classical_star_vi: "Văn Khúc",   element_vi: "Thủy", is_auspicious: false, polarity_vi: "Hung", rank: 6 }, // 0b101
    BatDuNienMeta { id: BatDuNienId::NguQuy,    name_vi: "Ngũ Quỷ",    classical_star_vi: "Liêm Trinh", element_vi: "Hỏa",  is_auspicious: false, polarity_vi: "Hung", rank: 7 }, // 0b110
    BatDuNienMeta { id: BatDuNienId::DienNien,  name_vi: "Diên Niên",  classical_star_vi: "Vũ Khúc",    element_vi: "Kim",  is_auspicious: true,  polarity_vi: "Cát",  rank: 3 }, // 0b111
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FengshuiInput {
    pub facing_azimuth_deg: f64,
    pub construction_year: i32,
    #[serde(default)]
    pub target_year: Option<i32>,
    #[serde(default)]
    pub birth_year: Option<i32>,
    #[serde(default)]
    pub gender: Option<Gender>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MountainSectorIR {
    pub index: usize,
    pub id: String,
    pub name_vi: String,
    pub han_zi: String,
    pub palace: u8,
    pub trigram_vi: String,
    pub direction_vi: String,
    pub element_vi: String,
    pub yuan_long: YuanLong,
    pub yuan_long_vi: String,
    pub is_yang: bool,
    pub polarity: Polarity,
    pub center_deg: f64,
    pub start_deg: f64,
    pub end_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompassResolutionIR {
    pub facing_azimuth_deg: f64,
    pub sitting_azimuth_deg: f64,
    pub sitting: MountainSectorIR,
    pub facing: MountainSectorIR,
    pub axis_label_vi: String,
    pub void_kind: VoidBoundaryKind,
    pub void_kind_vi: String,
    pub is_boundary_ambiguous: bool,
    pub distance_to_mountain_boundary_deg: f64,
    pub distance_to_trigram_boundary_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlyingStarPeriodIR {
    pub construction_year: i32,
    pub period: u8,
    pub period_star_vi: String,
    pub period_element_vi: String,
    pub yuan: YuanCycle,
    pub yuan_vi: String,
    pub start_year: i32,
    pub end_year: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlyingStarPalaceIR {
    pub palace: u8,
    pub trigram_vi: String,
    pub direction_vi: String,
    pub element_vi: String,
    pub base_star: u8,
    pub base_star_vi: String,
    pub mountain_star: u8,
    pub mountain_star_vi: String,
    pub facing_star: u8,
    pub facing_star_vi: String,
    pub annual_star: u8,
    pub annual_star_vi: String,
    pub is_sitting_palace: bool,
    pub is_facing_palace: bool,
    pub is_mountain_period_star: bool,
    pub is_facing_period_star: bool,
    pub mountain_base_sum_ten: bool,
    pub facing_base_sum_ten: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialFormationsIR {
    pub toan_ban_hop_thap_son: bool,
    pub toan_ban_hop_thap_huong: bool,
    pub phuc_ngam_son: bool,
    pub phuc_ngam_huong: bool,
    pub phan_ngam_son: bool,
    pub phan_ngam_huong: bool,
    pub phu_mau_tam_ban_quai: bool,
    pub lien_chau_tam_ban_quai: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnualFlyingStarIR {
    pub target_year: i32,
    pub center_star: u8,
    pub center_star_vi: String,
    pub center_star_full_vi: String,
    pub center_star_element_vi: String,
    pub ngu_hoang_palace: u8,
    pub nhi_hac_palace: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlyingStarChartIR {
    pub period: FlyingStarPeriodIR,
    pub mountain_center_star: u8,
    pub mountain_flight_forward: bool,
    pub facing_center_star: u8,
    pub facing_flight_forward: bool,
    pub structure: ChartStructureKind,
    pub structure_vi: String,
    pub special_formations: SpecialFormationsIR,
    pub annual: AnnualFlyingStarIR,
    pub palaces: Vec<FlyingStarPalaceIR>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatTrachSectorIR {
    pub palace: u8,
    pub trigram_vi: String,
    pub direction_vi: String,
    pub star_id: BatDuNienId,
    pub star_vi: String,
    pub classical_star_vi: String,
    pub element_vi: String,
    pub is_auspicious: bool,
    pub polarity_vi: String,
    pub rank: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HouseCompatibilityIR {
    pub house_sitting_palace: u8,
    pub house_trigram_vi: String,
    pub house_group: LifeGroup,
    pub house_group_vi: String,
    pub same_group: bool,
    pub sitting_star_id: BatDuNienId,
    pub sitting_star_vi: String,
    pub sitting_is_auspicious: bool,
    pub facing_palace: u8,
    pub facing_direction_vi: String,
    pub facing_star_id: BatDuNienId,
    pub facing_star_vi: String,
    pub facing_is_auspicious: bool,
    pub verdict: CompatibilityVerdict,
    pub verdict_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatTrachIR {
    pub birth_year: i32,
    pub gender: Gender,
    pub raw_kua: u8,
    pub kua_number: u8,
    pub kua_five_mapped: bool,
    pub trigram_vi: String,
    pub element_vi: String,
    pub group: LifeGroup,
    pub group_vi: String,
    pub sectors: Vec<BatTrachSectorIR>,
    pub auspicious_directions_vi: Vec<String>,
    pub inauspicious_directions_vi: Vec<String>,
    pub house_compatibility: HouseCompatibilityIR,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FengshuiChartPayload {
    schema_version: String,
    method: String,
    compass: CompassResolutionIR,
    flying_stars: FlyingStarChartIR,
    bat_trach: Option<BatTrachIR>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FengshuiChartIR {
    pub schema_version: String,
    pub method: String,
    pub compass: CompassResolutionIR,
    pub flying_stars: FlyingStarChartIR,
    pub bat_trach: Option<BatTrachIR>,
    pub digest: String,
}

#[inline]
fn wrap_star(n: i32) -> u8 {
    (floor_mod(n as i64 - 1, 9) + 1) as u8
}

#[inline]
fn ticks_to_deg(ticks: i64) -> f64 {
    if ticks == 0 {
        0.0
    } else {
        ticks as f64 / 10_000.0
    }
}

/// Normalize an azimuth angle in degrees into integer `1/10,000°` ticks in `[0, 3_600_000)`.
fn azimuth_to_ticks(deg: f64) -> Result<i64, String> {
    if !deg.is_finite() {
        return Err(format!("Azimuth must be a finite number, got {deg}"));
    }
    let mut norm = deg.rem_euclid(360.0);
    if norm >= 360.0 || norm == 0.0 {
        norm = 0.0;
    }
    let mut ticks = ((norm * 10_000.0) + 0.5).floor() as i64;
    if ticks >= FULL_CIRCLE_TICKS || ticks <= 0 {
        ticks = 0;
    }
    Ok(ticks)
}

fn build_mountain_sector(spec: MountainSpec) -> MountainSectorIR {
    let (trigram_vi, direction_vi, _) = PALACE_META[(spec.palace - 1) as usize];
    let center_deg = (spec.index as f64) * 15.0;
    let start_deg = if spec.index == 0 {
        352.5
    } else {
        center_deg - 7.5
    };
    let end_deg = center_deg + 7.5;
    MountainSectorIR {
        index: spec.index,
        id: spec.id.to_string(),
        name_vi: spec.name_vi.to_string(),
        han_zi: spec.han_zi.to_string(),
        palace: spec.palace,
        trigram_vi: trigram_vi.to_string(),
        direction_vi: direction_vi.to_string(),
        element_vi: spec.element_vi.to_string(),
        yuan_long: spec.yuan_long,
        yuan_long_vi: spec.yuan_long.label_vi().to_string(),
        is_yang: spec.is_yang,
        polarity: if spec.is_yang {
            Polarity::Yang
        } else {
            Polarity::Yin
        },
        center_deg,
        start_deg,
        end_deg,
    }
}

/// Map a facing compass azimuth (degrees) into the 24 Mountains, opposite Sitting Mountain,
/// and Đại/Tiểu Không Vong boundary ambiguity (`±1.5°`).
pub fn resolve_mountain_from_azimuth(facing_azimuth_deg: f64) -> Result<CompassResolutionIR, String> {
    let facing_ticks = azimuth_to_ticks(facing_azimuth_deg)?;
    let sitting_ticks = (facing_ticks + HALF_CIRCLE_TICKS) % FULL_CIRCLE_TICKS;

    let shifted_ticks = (facing_ticks + HALF_MOUNTAIN_TICKS) % FULL_CIRCLE_TICKS;
    let facing_idx = (shifted_ticks / MOUNTAIN_TICKS) as usize;
    let sitting_idx = (facing_idx + 12) % 24;

    let facing_spec = TWENTY_FOUR_MOUNTAINS[facing_idx];
    let sitting_spec = TWENTY_FOUR_MOUNTAINS[sitting_idx];

    let offset_ticks = shifted_ticks % MOUNTAIN_TICKS;
    let dist_low_ticks = offset_ticks;
    let dist_high_ticks = MOUNTAIN_TICKS - offset_ticks;
    let dist_mountain_ticks = dist_low_ticks.min(dist_high_ticks);

    let dist_trigram_ticks = match facing_spec.yuan_long {
        YuanLong::Dia => dist_low_ticks,
        YuanLong::Nhan => dist_high_ticks,
        YuanLong::Thien => MOUNTAIN_TICKS + dist_mountain_ticks,
    };

    let void_kind = if dist_trigram_ticks <= VOID_THRESHOLD_TICKS {
        VoidBoundaryKind::DaiKhongVong
    } else if dist_mountain_ticks <= VOID_THRESHOLD_TICKS {
        VoidBoundaryKind::TieuKhongVong
    } else {
        VoidBoundaryKind::None
    };

    let sitting = build_mountain_sector(sitting_spec);
    let facing = build_mountain_sector(facing_spec);
    let axis_label_vi = format!("Tọa {} Hướng {}", sitting.name_vi, facing.name_vi);

    Ok(CompassResolutionIR {
        facing_azimuth_deg: ticks_to_deg(facing_ticks),
        sitting_azimuth_deg: ticks_to_deg(sitting_ticks),
        sitting,
        facing,
        axis_label_vi,
        void_kind,
        void_kind_vi: void_kind.label_vi().to_string(),
        is_boundary_ambiguous: void_kind != VoidBoundaryKind::None,
        distance_to_mountain_boundary_deg: ticks_to_deg(dist_mountain_ticks),
        distance_to_trigram_boundary_deg: ticks_to_deg(dist_trigram_ticks),
    })
}

/// Map construction/renovation year to Tam Nguyên Cửu Vận Period (`1..=9`).
/// Anchored on `1864` = Thượng Nguyên Vận 1 (`Giáp Tý`), 20 years per Period.
pub fn compute_period_from_year(construction_year: i32) -> FlyingStarPeriodIR {
    let offset = floor_div(construction_year as i64 - 1864, 20);
    let period = (floor_mod(offset, 9) + 1) as u8;
    let start_year = (1864 + offset * 20) as i32;
    let end_year = start_year + 19;
    let yuan = match period {
        1..=3 => YuanCycle::Upper,
        4..=6 => YuanCycle::Middle,
        _ => YuanCycle::Lower,
    };
    let (star_vi, _, element_vi) = FLYING_STAR_META[(period - 1) as usize];

    FlyingStarPeriodIR {
        construction_year,
        period,
        period_star_vi: star_vi.to_string(),
        period_element_vi: element_vi.to_string(),
        yuan,
        yuan_vi: yuan.label_vi().to_string(),
        start_year,
        end_year,
    }
}

/// Fly a star `center_star` (`1..=9`) from Center Palace 5 across all 9 Lo Shu palaces (`1..=9`)
/// along the classical path `5 -> 6 -> 7 -> 8 -> 9 -> 1 -> 2 -> 3 -> 4`.
/// Returns an array indexed by `palace - 1` (`0..9`).
#[inline]
pub fn fly_star_grid(center_star: u8, forward: bool) -> [u8; 9] {
    let mut grid = [0u8; 9];
    for p in 1..=9u8 {
        let step = ((p as i32) + 4) % 9;
        let star = if forward {
            wrap_star((center_star as i32) + step)
        } else {
            wrap_star((center_star as i32) - step)
        };
        grid[(p - 1) as usize] = star;
    }
    grid
}

/// Determine the Huyền Không Yang/Yin flight direction (`true = forward / Yang`,
/// `false = backward / Yin`) for a `star` entering Center 5 under a given `yuan_long`.
/// When `star == 5` (Ngũ Hoàng), follows the polarity of the `fallback_mountain_is_yang`
/// (which equals the Period Star's polarity in the same Yuan Long across all 9 Periods).
#[inline]
pub fn star_yuan_long_is_yang(star: u8, yuan_long: YuanLong, fallback_mountain_is_yang: bool) -> bool {
    if star == 5 {
        return fallback_mountain_is_yang;
    }
    let is_odd = star % 2 == 1;
    match yuan_long {
        YuanLong::Dia => is_odd,
        YuanLong::Thien | YuanLong::Nhan => !is_odd,
    }
}

/// Compute Lưu Niên Phi Tinh (Annual Flying Star) for `target_year`.
/// Classical rule: `2020=7, 2021=6, 2022=5, 2023=4, 2024=3, 2025=2, 2026=1, 2027=9`.
pub fn compute_annual_flying_star(target_year: i32) -> AnnualFlyingStarIR {
    let center_star = (floor_mod(2026 - target_year as i64, 9) + 1) as u8;
    let annual_grid = fly_star_grid(center_star, true);
    let mut ngu_hoang_palace = 5u8;
    let mut nhi_hac_palace = 5u8;
    for (idx, &s) in annual_grid.iter().enumerate() {
        if s == 5 {
            ngu_hoang_palace = (idx + 1) as u8;
        }
        if s == 2 {
            nhi_hac_palace = (idx + 1) as u8;
        }
    }
    let (short_vi, full_vi, element_vi) = FLYING_STAR_META[(center_star - 1) as usize];

    AnnualFlyingStarIR {
        target_year,
        center_star,
        center_star_vi: short_vi.to_string(),
        center_star_full_vi: full_vi.to_string(),
        center_star_element_vi: element_vi.to_string(),
        ngu_hoang_palace,
        nhi_hac_palace,
    }
}

fn is_phu_mau_trio(a: u8, b: u8, c: u8) -> bool {
    let mut s = [a, b, c];
    s.sort_unstable();
    matches!(s, [1, 4, 7] | [2, 5, 8] | [3, 6, 9])
}

fn is_lien_chau_trio(a: u8, b: u8, c: u8) -> bool {
    let mut s = [a, b, c];
    s.sort_unstable();
    matches!(
        s,
        [1, 2, 3]
            | [2, 3, 4]
            | [3, 4, 5]
            | [4, 5, 6]
            | [5, 6, 7]
            | [6, 7, 8]
            | [7, 8, 9]
            | [1, 8, 9]
            | [1, 2, 9]
    )
}

/// Compute universal Bát Trạch Quái Mệnh (Kua number `1..=9`) for any Gregorian birth year.
/// Returns `(raw_kua, mapped_kua)` where `raw_kua == 5` maps to `2` (Khôn) for male
/// and `8` (Cấn) for female.
#[inline]
pub fn compute_kua_number(birth_year: i32, gender: Gender) -> (u8, u8) {
    let raw = match gender {
        Gender::Male => (floor_mod(10 - birth_year as i64, 9) + 1) as u8,
        Gender::Female => (floor_mod(birth_year as i64 + 3, 9) + 1) as u8,
    };
    let mapped = if raw == 5 {
        match gender {
            Gender::Male => 2,
            Gender::Female => 8,
        }
    } else {
        raw
    };
    (raw, mapped)
}

/// Classify a Lo Shu outer trigram (`1,2,3,4,6,7,8,9`) into Đông Tứ (`1,3,4,9`) vs Tây Tứ (`2,6,7,8`).
#[inline]
pub fn palace_life_group(palace: u8) -> LifeGroup {
    match palace {
        1 | 3 | 4 | 9 => LifeGroup::East,
        _ => LifeGroup::West,
    }
}

/// Compute Bát Du Niên star between two outer Lo Shu palaces (`1..=9`, excluding `5`)
/// via exact 3-bit Trigram Yao XOR transformation.
pub fn compute_bat_du_nien(kua: u8, target_palace: u8) -> Result<BatDuNienId, String> {
    if !(1..=9).contains(&kua) || kua == 5 {
        return Err(format!("Invalid Kua number: {kua}"));
    }
    if !(1..=9).contains(&target_palace) || target_palace == 5 {
        return Err(format!("Invalid target palace: {target_palace}"));
    }
    let mask = (PALACE_TRIGRAM_BITS[(kua - 1) as usize]
        ^ PALACE_TRIGRAM_BITS[(target_palace - 1) as usize]) as usize;
    Ok(BAT_DU_NIEN_BY_XOR[mask].id)
}

fn lookup_bat_du_nien_meta(kua: u8, target_palace: u8) -> BatDuNienMeta {
    let mask = (PALACE_TRIGRAM_BITS[(kua - 1) as usize]
        ^ PALACE_TRIGRAM_BITS[(target_palace - 1) as usize]) as usize;
    BAT_DU_NIEN_BY_XOR[mask]
}

/// Compute full Bát Trạch (Eight Mansions) profile and house-to-person compatibility.
pub fn compute_bat_trach(
    birth_year: i32,
    gender: Gender,
    sitting_palace: u8,
    facing_palace: u8,
) -> Result<BatTrachIR, String> {
    if !(1..=9).contains(&sitting_palace) || sitting_palace == 5 {
        return Err(format!("Invalid sitting palace: {sitting_palace}"));
    }
    if !(1..=9).contains(&facing_palace) || facing_palace == 5 {
        return Err(format!("Invalid facing palace: {facing_palace}"));
    }

    let (raw_kua, kua_number) = compute_kua_number(birth_year, gender);
    let (kua_trigram_vi, _, kua_element_vi) = PALACE_META[(kua_number - 1) as usize];
    let group = palace_life_group(kua_number);

    let mut sectors = Vec::with_capacity(8);
    for &palace in &FENGSHUI_OUTER_RING {
        let (trigram_vi, direction_vi, _) = PALACE_META[(palace - 1) as usize];
        let meta = lookup_bat_du_nien_meta(kua_number, palace);
        sectors.push(BatTrachSectorIR {
            palace,
            trigram_vi: trigram_vi.to_string(),
            direction_vi: direction_vi.to_string(),
            star_id: meta.id,
            star_vi: meta.name_vi.to_string(),
            classical_star_vi: meta.classical_star_vi.to_string(),
            element_vi: meta.element_vi.to_string(),
            is_auspicious: meta.is_auspicious,
            polarity_vi: meta.polarity_vi.to_string(),
            rank: meta.rank,
        });
    }

    let mut auspicious: Vec<&BatTrachSectorIR> =
        sectors.iter().filter(|s| s.is_auspicious).collect();
    auspicious.sort_by_key(|s| s.rank);
    let auspicious_directions_vi: Vec<String> =
        auspicious.iter().map(|s| s.direction_vi.clone()).collect();

    let mut inauspicious: Vec<&BatTrachSectorIR> =
        sectors.iter().filter(|s| !s.is_auspicious).collect();
    inauspicious.sort_by_key(|s| s.rank);
    let inauspicious_directions_vi: Vec<String> =
        inauspicious.iter().map(|s| s.direction_vi.clone()).collect();

    let (sit_trigram, _, _) = PALACE_META[(sitting_palace - 1) as usize];
    let (_, face_dir, _) = PALACE_META[(facing_palace - 1) as usize];
    let house_group = palace_life_group(sitting_palace);
    let sitting_meta = lookup_bat_du_nien_meta(kua_number, sitting_palace);
    let facing_meta = lookup_bat_du_nien_meta(kua_number, facing_palace);

    let verdict = match (sitting_meta.is_auspicious, facing_meta.is_auspicious) {
        (true, true) => CompatibilityVerdict::FullMatch,
        (false, true) => CompatibilityVerdict::FacingMatchOnly,
        (true, false) => CompatibilityVerdict::SittingMatchOnly,
        (false, false) => CompatibilityVerdict::Mismatch,
    };

    let house_compatibility = HouseCompatibilityIR {
        house_sitting_palace: sitting_palace,
        house_trigram_vi: format!("{sit_trigram} Trạch"),
        house_group,
        house_group_vi: house_group.house_label_vi().to_string(),
        same_group: group == house_group,
        sitting_star_id: sitting_meta.id,
        sitting_star_vi: sitting_meta.name_vi.to_string(),
        sitting_is_auspicious: sitting_meta.is_auspicious,
        facing_palace,
        facing_direction_vi: face_dir.to_string(),
        facing_star_id: facing_meta.id,
        facing_star_vi: facing_meta.name_vi.to_string(),
        facing_is_auspicious: facing_meta.is_auspicious,
        verdict,
        verdict_vi: verdict.label_vi().to_string(),
    };

    Ok(BatTrachIR {
        birth_year,
        gender,
        raw_kua,
        kua_number,
        kua_five_mapped: raw_kua == 5,
        trigram_vi: kua_trigram_vi.to_string(),
        element_vi: kua_element_vi.to_string(),
        group,
        group_vi: group.person_label_vi().to_string(),
        sectors,
        auspicious_directions_vi,
        inauspicious_directions_vi,
        house_compatibility,
    })
}

/// Cast a complete deterministic Huyền Không Phi Tinh × Bát Trạch chart with RFC 8785 SHA-256 digest.
pub fn cast_fengshui_chart(input: &FengshuiInput) -> Result<FengshuiChartIR, String> {
    if input.birth_year.is_some() != input.gender.is_some() {
        return Err(
            "birthYear and gender must either both be provided or both be omitted".to_string(),
        );
    }

    let compass = resolve_mountain_from_azimuth(input.facing_azimuth_deg)?;
    let period_ir = compute_period_from_year(input.construction_year);
    let period = period_ir.period;
    let target_year = input.target_year.unwrap_or(input.construction_year);

    // Step 1: Vận Bàn (Period Base Plate — always flies forward from Center 5)
    let base_grid = fly_star_grid(period, true);

    // Step 2: Sơn Tinh (Mountain Star) & Hướng Tinh (Facing Star)
    let sitting_palace = compass.sitting.palace;
    let facing_palace = compass.facing.palace;

    let mountain_center_star = base_grid[(sitting_palace - 1) as usize];
    let facing_center_star = base_grid[(facing_palace - 1) as usize];

    let mountain_flight_forward = star_yuan_long_is_yang(
        mountain_center_star,
        compass.sitting.yuan_long,
        compass.sitting.is_yang,
    );
    let facing_flight_forward = star_yuan_long_is_yang(
        facing_center_star,
        compass.facing.yuan_long,
        compass.facing.is_yang,
    );

    let mountain_grid = fly_star_grid(mountain_center_star, mountain_flight_forward);
    let facing_grid = fly_star_grid(facing_center_star, facing_flight_forward);

    // Step 3: Annual Flying Star (Lưu Niên Phi Tinh — always flies forward)
    let annual = compute_annual_flying_star(target_year);
    let annual_grid = fly_star_grid(annual.center_star, true);

    // Step 4: Classical Structure Classification (Cách Cục)
    let m_at_sit = mountain_grid[(sitting_palace - 1) as usize];
    let m_at_face = mountain_grid[(facing_palace - 1) as usize];
    let f_at_sit = facing_grid[(sitting_palace - 1) as usize];
    let f_at_face = facing_grid[(facing_palace - 1) as usize];

    let structure = if m_at_sit == period && f_at_face == period {
        ChartStructureKind::VuongSonVuongHuong
    } else if m_at_face == period && f_at_sit == period {
        ChartStructureKind::ThuongSonHaThuy
    } else if m_at_face == period && f_at_face == period {
        ChartStructureKind::SongTinhDaoHuong
    } else {
        ChartStructureKind::SongTinhDaoToa
    };

    // Step 5: Assemble 9 Palaces & Special Formations
    let mut palaces = Vec::with_capacity(9);
    let mut all_m_sum_ten = true;
    let mut all_f_sum_ten = true;
    let mut all_phu_mau = true;
    let mut all_lien_chau = true;

    for idx in 0..9usize {
        let palace_num = (idx + 1) as u8;
        let (trigram_vi, direction_vi, element_vi) = PALACE_META[idx];
        let b = base_grid[idx];
        let m = mountain_grid[idx];
        let f = facing_grid[idx];
        let a = annual_grid[idx];
        let m_sum_ten = m + b == 10;
        let f_sum_ten = f + b == 10;

        if !m_sum_ten {
            all_m_sum_ten = false;
        }
        if !f_sum_ten {
            all_f_sum_ten = false;
        }
        if !is_phu_mau_trio(m, f, b) {
            all_phu_mau = false;
        }
        if !is_lien_chau_trio(m, f, b) {
            all_lien_chau = false;
        }

        palaces.push(FlyingStarPalaceIR {
            palace: palace_num,
            trigram_vi: trigram_vi.to_string(),
            direction_vi: direction_vi.to_string(),
            element_vi: element_vi.to_string(),
            base_star: b,
            base_star_vi: FLYING_STAR_META[(b - 1) as usize].0.to_string(),
            mountain_star: m,
            mountain_star_vi: FLYING_STAR_META[(m - 1) as usize].0.to_string(),
            facing_star: f,
            facing_star_vi: FLYING_STAR_META[(f - 1) as usize].0.to_string(),
            annual_star: a,
            annual_star_vi: FLYING_STAR_META[(a - 1) as usize].0.to_string(),
            is_sitting_palace: palace_num == sitting_palace,
            is_facing_palace: palace_num == facing_palace,
            is_mountain_period_star: m == period,
            is_facing_period_star: f == period,
            mountain_base_sum_ten: m_sum_ten,
            facing_base_sum_ten: f_sum_ten,
        });
    }

    let special_formations = SpecialFormationsIR {
        toan_ban_hop_thap_son: all_m_sum_ten,
        toan_ban_hop_thap_huong: all_f_sum_ten,
        phuc_ngam_son: mountain_center_star == 5 && mountain_flight_forward,
        phuc_ngam_huong: facing_center_star == 5 && facing_flight_forward,
        phan_ngam_son: mountain_center_star == 5 && !mountain_flight_forward,
        phan_ngam_huong: facing_center_star == 5 && !facing_flight_forward,
        phu_mau_tam_ban_quai: all_phu_mau,
        lien_chau_tam_ban_quai: all_lien_chau,
    };

    let flying_stars = FlyingStarChartIR {
        period: period_ir,
        mountain_center_star,
        mountain_flight_forward,
        facing_center_star,
        facing_flight_forward,
        structure,
        structure_vi: structure.label_vi().to_string(),
        special_formations,
        annual,
        palaces,
    };

    let bat_trach = match (input.birth_year, input.gender) {
        (Some(birth_year), Some(gender)) => Some(compute_bat_trach(
            birth_year,
            gender,
            sitting_palace,
            facing_palace,
        )?),
        _ => None,
    };

    let payload = FengshuiChartPayload {
        schema_version: "1.0.0".to_string(),
        method: "xuankong_battrach".to_string(),
        compass,
        flying_stars,
        bat_trach,
    };

    let digest = sha256_canonical(&payload)?;

    Ok(FengshuiChartIR {
        schema_version: payload.schema_version,
        method: payload.method,
        compass: payload.compass,
        flying_stars: payload.flying_stars,
        bat_trach: payload.bat_trach,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn twenty_four_mountains_boundaries_and_voids() {
        // Exact mountain centers
        let ty = resolve_mountain_from_azimuth(0.0).unwrap();
        assert_eq!(ty.facing.name_vi, "Tý");
        assert_eq!(ty.sitting.name_vi, "Ngọ");
        assert_eq!(ty.facing.palace, 1);
        assert_eq!(ty.sitting.palace, 9);
        assert_eq!(ty.void_kind, VoidBoundaryKind::None);
        assert!(!ty.is_boundary_ambiguous);
        assert_eq!(ty.distance_to_mountain_boundary_deg, 7.5);
        assert_eq!(ty.distance_to_trigram_boundary_deg, 22.5);

        // Wrap-around near 360° -> Tý
        let ty_wrap = resolve_mountain_from_azimuth(355.0).unwrap();
        assert_eq!(ty_wrap.facing.name_vi, "Tý");
        assert_eq!(ty_wrap.void_kind, VoidBoundaryKind::None);

        // Negative angle normalization (-15° = 345° = Nhâm)
        let nham = resolve_mountain_from_azimuth(-15.0).unwrap();
        assert_eq!(nham.facing.name_vi, "Nhâm");
        assert_eq!(nham.facing_azimuth_deg, 345.0);
        assert_eq!(nham.sitting.name_vi, "Bính");
        assert_eq!(nham.facing.yuan_long, YuanLong::Dia);
        assert!(nham.facing.is_yang);

        // Tiểu Không Vong (within ±1.5° of intra-trigram boundary 7.5°)
        let tieu = resolve_mountain_from_azimuth(6.5).unwrap();
        assert_eq!(tieu.facing.name_vi, "Tý");
        assert_eq!(tieu.void_kind, VoidBoundaryKind::TieuKhongVong);
        assert!(tieu.is_boundary_ambiguous);
        assert_eq!(tieu.distance_to_mountain_boundary_deg, 1.0);

        // Đại Không Vong (within ±1.5° of trigram boundary 22.5° between Khảm & Cấn)
        let dai_low = resolve_mountain_from_azimuth(21.0).unwrap();
        assert_eq!(dai_low.facing.name_vi, "Quý");
        assert_eq!(dai_low.void_kind, VoidBoundaryKind::DaiKhongVong);
        assert!(dai_low.is_boundary_ambiguous);
        assert_eq!(dai_low.distance_to_trigram_boundary_deg, 1.5);

        let dai_high = resolve_mountain_from_azimuth(23.25).unwrap();
        assert_eq!(dai_high.facing.name_vi, "Sửu");
        assert_eq!(dai_high.void_kind, VoidBoundaryKind::DaiKhongVong);
        assert_eq!(dai_high.distance_to_trigram_boundary_deg, 0.75);

        // Just outside ±1.5° -> safe
        let safe = resolve_mountain_from_azimuth(20.9).unwrap();
        assert_eq!(safe.void_kind, VoidBoundaryKind::None);
        assert!(!safe.is_boundary_ambiguous);
    }

    #[test]
    fn tam_nguyen_cuu_van_periods() {
        assert_eq!(compute_period_from_year(1864).period, 1);
        assert_eq!(compute_period_from_year(1883).period, 1);
        assert_eq!(compute_period_from_year(1983).period, 6);
        assert_eq!(compute_period_from_year(1984).period, 7);
        assert_eq!(compute_period_from_year(2003).period, 7);
        assert_eq!(compute_period_from_year(2004).period, 8);
        assert_eq!(compute_period_from_year(2023).period, 8);
        assert_eq!(compute_period_from_year(2024).period, 9);
        assert_eq!(compute_period_from_year(2043).period, 9);
        assert_eq!(compute_period_from_year(2044).period, 1);
    }

    #[test]
    fn annual_flying_stars_golden_years() {
        let expected = [
            (2020, 7u8),
            (2021, 6),
            (2022, 5),
            (2023, 4),
            (2024, 3),
            (2025, 2),
            (2026, 1),
            (2027, 9),
            (2028, 8),
        ];
        for (year, star) in expected {
            let a = compute_annual_flying_star(year);
            assert_eq!(a.center_star, star, "year {year}");
        }
        // 2026: Ngũ Hoàng at Ly 9 (South), Nhị Hắc at Càn 6 (NW)
        let a2026 = compute_annual_flying_star(2026);
        assert_eq!(a2026.ngu_hoang_palace, 9);
        assert_eq!(a2026.nhi_hac_palace, 6);
    }

    #[test]
    fn exhaustive_216_charts_invariants_and_period_9_theorem() {
        let period_years = [1870, 1890, 1910, 1930, 1950, 1970, 1990, 2010, 2025];
        let mut p9_vuong_count = 0;
        let mut p9_thuong_count = 0;
        let mut p8_vuong_names: Vec<String> = Vec::new();

        for (idx, &year) in period_years.iter().enumerate() {
            let expected_period = (idx + 1) as u8;
            for m in 0..24 {
                let deg = (m as f64) * 15.0;
                let chart = cast_fengshui_chart(&FengshuiInput {
                    facing_azimuth_deg: deg,
                    construction_year: year,
                    target_year: Some(2026),
                    birth_year: None,
                    gender: None,
                })
                .unwrap();
                assert_eq!(chart.flying_stars.period.period, expected_period);
                assert_eq!(chart.flying_stars.palaces.len(), 9);
                assert_eq!(chart.digest.len(), 64);

                // Every star plate must be a permutation of 1..=9
                let mut seen_b = [false; 9];
                let mut seen_m = [false; 9];
                let mut seen_f = [false; 9];
                let mut seen_a = [false; 9];
                for p in &chart.flying_stars.palaces {
                    seen_b[(p.base_star - 1) as usize] = true;
                    seen_m[(p.mountain_star - 1) as usize] = true;
                    seen_f[(p.facing_star - 1) as usize] = true;
                    seen_a[(p.annual_star - 1) as usize] = true;
                }
                assert!(seen_b.iter().all(|&x| x));
                assert!(seen_m.iter().all(|&x| x));
                assert!(seen_f.iter().all(|&x| x));
                assert!(seen_a.iter().all(|&x| x));

                // Structure theorem: mountain/facing flight directions map 1-to-1 to the 4 structures
                let expected_struct = match (
                    chart.flying_stars.mountain_flight_forward,
                    chart.flying_stars.facing_flight_forward,
                ) {
                    (false, false) => ChartStructureKind::VuongSonVuongHuong,
                    (true, true) => ChartStructureKind::ThuongSonHaThuy,
                    (true, false) => ChartStructureKind::SongTinhDaoHuong,
                    (false, true) => ChartStructureKind::SongTinhDaoToa,
                };
                assert_eq!(chart.flying_stars.structure, expected_struct);

                if expected_period == 9 {
                    if chart.flying_stars.structure == ChartStructureKind::VuongSonVuongHuong {
                        p9_vuong_count += 1;
                    }
                    if chart.flying_stars.structure == ChartStructureKind::ThuongSonHaThuy {
                        p9_thuong_count += 1;
                    }
                }
                if expected_period == 8
                    && chart.flying_stars.structure == ChartStructureKind::VuongSonVuongHuong
                {
                    p8_vuong_names.push(chart.compass.axis_label_vi.clone());
                }
            }
        }

        // Classical Period 9 theorem: ZERO Vượng Sơn Vượng Hướng & ZERO Thượng Sơn Hạ Thủy
        assert_eq!(p9_vuong_count, 0);
        assert_eq!(p9_thuong_count, 0);

        // Classical Period 8: exactly 6 Vượng Sơn Vượng Hướng charts
        assert_eq!(p8_vuong_names.len(), 6);
        for expected_axis in [
            "Tọa Mùi Hướng Sửu",
            "Tọa Sửu Hướng Mùi",
            "Tọa Càn Hướng Tốn",
            "Tọa Tốn Hướng Càn",
            "Tọa Hợi Hướng Tỵ",
            "Tọa Tỵ Hướng Hợi",
        ] {
            assert!(
                p8_vuong_names.contains(&expected_axis.to_string()),
                "missing Period 8 VSVH: {expected_axis}"
            );
        }
    }

    #[test]
    fn special_formations_period_8_khon_can_and_period_7_can_ton() {
        // Period 8 Tọa Khôn Hướng Cấn (facing 45° Cấn) -> Thượng Sơn Hạ Thủy + Phụ Mẫu Tam Ban Quái + Phục Ngâm Sơn
        let p8_khon = cast_fengshui_chart(&FengshuiInput {
            facing_azimuth_deg: 45.0,
            construction_year: 2010,
            target_year: Some(2026),
            birth_year: None,
            gender: None,
        })
        .unwrap();
        assert_eq!(p8_khon.compass.axis_label_vi, "Tọa Khôn Hướng Cấn");
        assert_eq!(p8_khon.flying_stars.structure, ChartStructureKind::ThuongSonHaThuy);
        assert!(p8_khon.flying_stars.special_formations.phu_mau_tam_ban_quai);
        assert!(p8_khon.flying_stars.special_formations.phuc_ngam_son);

        // Period 7 Tọa Càn Hướng Tốn (facing 135° Tốn) -> Liên Châu Tam Ban Quái
        let p7_can = cast_fengshui_chart(&FengshuiInput {
            facing_azimuth_deg: 135.0,
            construction_year: 1995,
            target_year: Some(2026),
            birth_year: None,
            gender: None,
        })
        .unwrap();
        assert_eq!(p7_can.compass.axis_label_vi, "Tọa Càn Hướng Tốn");
        assert!(p7_can.flying_stars.special_formations.lien_chau_tam_ban_quai);
    }

    #[test]
    fn bat_trach_kua_all_years_and_kua_five_exception() {
        // Male Kua 5 -> 2 (Khôn): 1986, 1995, 2004
        for y in [1986, 1995, 2004] {
            let (raw, kua) = compute_kua_number(y, Gender::Male);
            assert_eq!(raw, 5, "male {y}");
            assert_eq!(kua, 2, "male {y} mapped to 2");
        }
        // Female Kua 5 -> 8 (Cấn): 1990, 1999, 2008
        for y in [1990, 1999, 2008] {
            let (raw, kua) = compute_kua_number(y, Gender::Female);
            assert_eq!(raw, 5, "female {y}");
            assert_eq!(kua, 8, "female {y} mapped to 8");
        }
        // Specific classical checks
        assert_eq!(compute_kua_number(1984, Gender::Male), (7, 7));   // Đoài
        assert_eq!(compute_kua_number(1984, Gender::Female), (8, 8)); // Cấn
        assert_eq!(compute_kua_number(2000, Gender::Male), (9, 9));   // Ly
        assert_eq!(compute_kua_number(2000, Gender::Female), (6, 6)); // Càn
        assert_eq!(compute_kua_number(2006, Gender::Male), (3, 3));   // Chấn
        assert_eq!(compute_kua_number(1990, Gender::Male), (1, 1));   // Khảm

        // Verify all 8 Kua trigrams have exactly 4 Cát and 4 Hung, symmetric Bát Du Niên
        for &a in &FENGSHUI_OUTER_RING {
            let mut cat = 0;
            let mut hung = 0;
            for &b in &FENGSHUI_OUTER_RING {
                let s_ab = compute_bat_du_nien(a, b).unwrap();
                let s_ba = compute_bat_du_nien(b, a).unwrap();
                assert_eq!(s_ab, s_ba, "symmetry {a} <-> {b}");
                if matches!(
                    s_ab,
                    BatDuNienId::SinhKhi
                        | BatDuNienId::ThienY
                        | BatDuNienId::DienNien
                        | BatDuNienId::PhucVi
                ) {
                    cat += 1;
                } else {
                    hung += 1;
                }
            }
            assert_eq!(cat, 4);
            assert_eq!(hung, 4);
        }
    }

    #[test]
    fn fengshui_golden_vectors_match() {
        let path = repo_root().join("tests/golden/fengshui_golden_vectors.json");
        if !path.exists() {
            return;
        }
        let raw = std::fs::read_to_string(&path).expect("read fengshui_golden_vectors.json");
        let vectors: serde_json::Value = serde_json::from_str(&raw).expect("parse golden JSON");
        let list = vectors["vectors"].as_array().expect("vectors array");
        assert!(list.len() >= 10, "expected at least 10 golden vectors");

        for v in list {
            let id = v["id"].as_str().unwrap();
            let input: FengshuiInput =
                serde_json::from_value(v["input"].clone()).expect("parse input");
            let chart = cast_fengshui_chart(&input).expect("cast_fengshui_chart");
            let exp = &v["expected"];

            assert_eq!(
                chart.compass.axis_label_vi,
                exp["axisLabelVi"].as_str().unwrap(),
                "{id} axisLabelVi"
            );
            assert_eq!(
                serde_json::to_value(chart.compass.void_kind).unwrap().as_str().unwrap(),
                exp["voidKind"].as_str().unwrap(),
                "{id} voidKind"
            );
            assert_eq!(
                chart.flying_stars.period.period as u64,
                exp["period"].as_u64().unwrap(),
                "{id} period"
            );
            assert_eq!(
                serde_json::to_value(chart.flying_stars.structure).unwrap().as_str().unwrap(),
                exp["structure"].as_str().unwrap(),
                "{id} structure"
            );
            assert_eq!(
                chart.flying_stars.mountain_center_star as u64,
                exp["mountainCenterStar"].as_u64().unwrap(),
                "{id} mountainCenterStar"
            );
            assert_eq!(
                chart.flying_stars.mountain_flight_forward,
                exp["mountainFlightForward"].as_bool().unwrap(),
                "{id} mountainFlightForward"
            );
            assert_eq!(
                chart.flying_stars.facing_center_star as u64,
                exp["facingCenterStar"].as_u64().unwrap(),
                "{id} facingCenterStar"
            );
            assert_eq!(
                chart.flying_stars.facing_flight_forward,
                exp["facingFlightForward"].as_bool().unwrap(),
                "{id} facingFlightForward"
            );
            assert_eq!(
                chart.flying_stars.annual.center_star as u64,
                exp["annualCenterStar"].as_u64().unwrap(),
                "{id} annualCenterStar"
            );
            if let Some(exp_kua) = exp["kuaNumber"].as_u64() {
                let bt = chart.bat_trach.as_ref().expect("expected batTrach");
                assert_eq!(bt.kua_number as u64, exp_kua, "{id} kuaNumber");
                assert_eq!(
                    serde_json::to_value(bt.group).unwrap().as_str().unwrap(),
                    exp["lifeGroup"].as_str().unwrap(),
                    "{id} lifeGroup"
                );
                assert_eq!(
                    serde_json::to_value(bt.house_compatibility.verdict).unwrap().as_str().unwrap(),
                    exp["compatibilityVerdict"].as_str().unwrap(),
                    "{id} compatibilityVerdict"
                );
            } else {
                assert!(chart.bat_trach.is_none(), "{id} expected null batTrach");
            }
            assert_eq!(
                chart.digest,
                exp["digest"].as_str().unwrap(),
                "{id} digest"
            );
        }
    }
}
