//! Pure Rust deterministic **Thất Chính Tứ Dư** (七政四余 / Seven Luminaries & Four Virtual Points)
//! astronomical mapping engine (`AGPL-3.0-only`).
//!
//! Maps:
//! - **7 Luminaries (*Thất Chính*):** Sun (*Thái Dương*), Moon (*Thái Âm*), Mercury (*Thủy Tinh*),
//!   Venus (*Kim Tinh*), Mars (*Hỏa Tinh*), Jupiter (*Mộc Tinh*), Saturn (*Thổ Tinh*) — backed either
//!   by `sovana-ephemeris` (NASA JPL DE440s `SVNEPH02` or analytical fallback) or explicit ecliptic
//!   longitudes for 100% bit-exact RFC 8785 JCS SHA-256 lockstep with `packages/kernel/src/qizheng.ts`.
//! - **4 Virtual Points (*Tứ Dư*):**
//!   - **La Hầu (*Rahu* / Ascending Lunar Node)** & **Kế Đô (*Ketu* = `(Rahu + 180°) mod 360°`)**
//!   - **Nguyệt Bột (*Yue Bei* / Mean Lunar Apogee / Black Moon Lilith):** Meeus Ch. 47 mean lunar
//!     perigee (`83.3532465°`) + `180.0°` = `263.3532465° + 40.690137287° * T_julian_years`,
//!     normalized to `[0, 360)` (consistent with `sovana-ephemeris::BodyId::MeanLilith`).
//!   - **Tử Khí (*Zi Qi*):** Classical 28-year uniform sidereal/tropical cycle
//!     (`360° / 10227.1792 days ≈ 0.0352003219°/day`), anchored by default to `0.0°` at canonical
//!     epoch J2000.0 (`JD 2451545.0`), overridable via `zi_qi_epoch_lon_deg`.
//! - **28 Lunar Mansions (*Nhị Thập Bát Tú*):** Full Giác..Chẩn classical J2000.0 determinant-star
//!   degree-width table summing to **exactly `360.0°`** (`360_000_000` micro-degrees) with exact
//!   `degree_in_mansion`.
//! - **12 Zodiacal Palaces (*Thập Nhị Cung*):** Tý..Hợi counter-clockwise mapping
//!   (`Tuất = 0°..30° Aries`, `Sửu = 270°..300° Capricorn`) + canonical RFC 8785 SHA-256 `digest`.
//!
//! Zero filesystem I/O, zero `tokio`, `wasm32-unknown-unknown`-compatible.

use serde::{Deserialize, Serialize};
use sovana_ephemeris::{BodyId, EphemerisEngine};
use sovana_geo_time::sha256_canonical;

/// Julian Date of J2000.0 epoch (`2000-01-01T12:00:00 TT`).
pub const QIZHENG_JD_J2000: f64 = 2_451_545.0;
/// Julian days per Julian year.
pub const QIZHENG_DAYS_PER_JULIAN_YEAR: f64 = 365.25;
/// Julian days per Julian century.
pub const QIZHENG_DAYS_PER_JULIAN_CENTURY: f64 = 36_525.0;
/// Meeus Ch. 47 mean lunar perigee longitude at J2000.0 (`83.3532465°`).
pub const YUE_BEI_PERIGEE_J2000_DEG: f64 = 83.353_246_5;
/// Mean Lunar Apogee (**Nguyệt Bột** / Black Moon Lilith) at J2000.0 (`perigee + 180.0°`).
pub const YUE_BEI_APOGEE_J2000_DEG: f64 = YUE_BEI_PERIGEE_J2000_DEG + 180.0;
/// Mean Lunar Apogee advance rate per Julian year (`40.690137287°/Julian year`).
pub const YUE_BEI_DEG_PER_JULIAN_YEAR: f64 = 40.690_137_287;
/// Classical 28-year uniform cycle length for **Tử Khí** (紫氣 / Zi Qi) in days (`28 * 365.2564`).
pub const ZI_QI_PERIOD_DAYS: f64 = 10_227.1792;
/// Uniform daily motion of **Tử Khí** (`360.0 / 10227.1792 ≈ 0.0352003219°/day`).
pub const ZI_QI_DEG_PER_DAY: f64 = 360.0 / ZI_QI_PERIOD_DAYS;
/// Canonical J2000.0 reference anchor longitude for **Tử Khí** (`0.0°` at `JD 2451545.0`).
pub const ZI_QI_J2000_DEFAULT_LON_DEG: f64 = 0.0;

const DEG_TO_MICRO: f64 = 1_000_000.0;
const FULL_CIRCLE_MICRO: i64 = 360_000_000;
const PALACE_SPAN_MICRO: i64 = 30_000_000;

/// Static specification of one of the 28 Lunar Mansions (*Nhị Thập Bát Tú*).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LunarMansionSpec {
    pub index: usize,
    pub name_vi: &'static str,
    pub name_han: &'static str,
    pub element_vi: &'static str,
    pub animal_vi: &'static str,
    pub group_vi: &'static str,
    pub start_deg: f64,
    pub span_deg: f64,
    start_micro_deg: i64,
    span_micro_deg: i64,
}

/// Full 28 Lunar Mansions (*Nhị Thập Bát Tú*) anchored to J2000.0 determinant stars (*cự tinh*),
/// ordered Giác (`0`) through Chẩn (`27`) and summing to **exactly `360.0°`** (`360_000_000` micro-deg).
pub const LUNAR_MANSIONS_28: [LunarMansionSpec; 28] = [
    LunarMansionSpec { index: 0, name_vi: "Giác", name_han: "角", element_vi: "Mộc", animal_vi: "Giao", group_vi: "Đông Thanh Long", start_deg: 203.84, span_deg: 10.65, start_micro_deg: 203_840_000, span_micro_deg: 10_650_000 },
    LunarMansionSpec { index: 1, name_vi: "Cang", name_han: "亢", element_vi: "Kim", animal_vi: "Long", group_vi: "Đông Thanh Long", start_deg: 214.49, span_deg: 10.59, start_micro_deg: 214_490_000, span_micro_deg: 10_590_000 },
    LunarMansionSpec { index: 2, name_vi: "Đê", name_han: "氐", element_vi: "Thổ", animal_vi: "Lạc", group_vi: "Đông Thanh Long", start_deg: 225.08, span_deg: 17.86, start_micro_deg: 225_080_000, span_micro_deg: 17_860_000 },
    LunarMansionSpec { index: 3, name_vi: "Phòng", name_han: "房", element_vi: "Nhật", animal_vi: "Thố", group_vi: "Đông Thanh Long", start_deg: 242.94, span_deg: 4.86, start_micro_deg: 242_940_000, span_micro_deg: 4_860_000 },
    LunarMansionSpec { index: 4, name_vi: "Tâm", name_han: "心", element_vi: "Nguyệt", animal_vi: "Hồ", group_vi: "Đông Thanh Long", start_deg: 247.80, span_deg: 8.36, start_micro_deg: 247_800_000, span_micro_deg: 8_360_000 },
    LunarMansionSpec { index: 5, name_vi: "Vĩ", name_han: "尾", element_vi: "Hỏa", animal_vi: "Hổ", group_vi: "Đông Thanh Long", start_deg: 256.16, span_deg: 15.10, start_micro_deg: 256_160_000, span_micro_deg: 15_100_000 },
    LunarMansionSpec { index: 6, name_vi: "Cơ", name_han: "箕", element_vi: "Thủy", animal_vi: "Báo", group_vi: "Đông Thanh Long", start_deg: 271.26, span_deg: 8.92, start_micro_deg: 271_260_000, span_micro_deg: 8_920_000 },
    LunarMansionSpec { index: 7, name_vi: "Đẩu", name_han: "斗", element_vi: "Mộc", animal_vi: "Giải", group_vi: "Bắc Huyền Vũ", start_deg: 280.18, span_deg: 23.87, start_micro_deg: 280_180_000, span_micro_deg: 23_870_000 },
    LunarMansionSpec { index: 8, name_vi: "Ngưu", name_han: "牛", element_vi: "Kim", animal_vi: "Ngưu", group_vi: "Bắc Huyền Vũ", start_deg: 304.05, span_deg: 7.67, start_micro_deg: 304_050_000, span_micro_deg: 7_670_000 },
    LunarMansionSpec { index: 9, name_vi: "Nữ", name_han: "女", element_vi: "Thổ", animal_vi: "Bức", group_vi: "Bắc Huyền Vũ", start_deg: 311.72, span_deg: 11.68, start_micro_deg: 311_720_000, span_micro_deg: 11_680_000 },
    LunarMansionSpec { index: 10, name_vi: "Hư", name_han: "虛", element_vi: "Nhật", animal_vi: "Thử", group_vi: "Bắc Huyền Vũ", start_deg: 323.40, span_deg: 9.95, start_micro_deg: 323_400_000, span_micro_deg: 9_950_000 },
    LunarMansionSpec { index: 11, name_vi: "Nguy", name_han: "危", element_vi: "Nguyệt", animal_vi: "Yến", group_vi: "Bắc Huyền Vũ", start_deg: 333.35, span_deg: 20.14, start_micro_deg: 333_350_000, span_micro_deg: 20_140_000 },
    LunarMansionSpec { index: 12, name_vi: "Thất", name_han: "室", element_vi: "Hỏa", animal_vi: "Trư", group_vi: "Bắc Huyền Vũ", start_deg: 353.49, span_deg: 15.67, start_micro_deg: 353_490_000, span_micro_deg: 15_670_000 },
    LunarMansionSpec { index: 13, name_vi: "Bích", name_han: "壁", element_vi: "Thủy", animal_vi: "Du", group_vi: "Bắc Huyền Vũ", start_deg: 9.16, span_deg: 11.42, start_micro_deg: 9_160_000, span_micro_deg: 11_420_000 },
    LunarMansionSpec { index: 14, name_vi: "Khuê", name_han: "奎", element_vi: "Mộc", animal_vi: "Lang", group_vi: "Tây Bạch Hổ", start_deg: 20.58, span_deg: 13.39, start_micro_deg: 20_580_000, span_micro_deg: 13_390_000 },
    LunarMansionSpec { index: 15, name_vi: "Lâu", name_han: "婁", element_vi: "Kim", animal_vi: "Cẩu", group_vi: "Tây Bạch Hổ", start_deg: 33.97, span_deg: 12.97, start_micro_deg: 33_970_000, span_micro_deg: 12_970_000 },
    LunarMansionSpec { index: 16, name_vi: "Vị", name_han: "胃", element_vi: "Thổ", animal_vi: "Trĩ", group_vi: "Tây Bạch Hổ", start_deg: 46.94, span_deg: 12.47, start_micro_deg: 46_940_000, span_micro_deg: 12_470_000 },
    LunarMansionSpec { index: 17, name_vi: "Mão", name_han: "昴", element_vi: "Nhật", animal_vi: "Kê", group_vi: "Tây Bạch Hổ", start_deg: 59.41, span_deg: 9.05, start_micro_deg: 59_410_000, span_micro_deg: 9_050_000 },
    LunarMansionSpec { index: 18, name_vi: "Tất", name_han: "畢", element_vi: "Nguyệt", animal_vi: "Ô", group_vi: "Tây Bạch Hổ", start_deg: 68.46, span_deg: 15.25, start_micro_deg: 68_460_000, span_micro_deg: 15_250_000 },
    LunarMansionSpec { index: 19, name_vi: "Chủy", name_han: "觜", element_vi: "Hỏa", animal_vi: "Hầu", group_vi: "Tây Bạch Hổ", start_deg: 83.71, span_deg: 0.97, start_micro_deg: 83_710_000, span_micro_deg: 970_000 },
    LunarMansionSpec { index: 20, name_vi: "Sâm", name_han: "參", element_vi: "Thủy", animal_vi: "Viên", group_vi: "Tây Bạch Hổ", start_deg: 84.68, span_deg: 10.62, start_micro_deg: 84_680_000, span_micro_deg: 10_620_000 },
    LunarMansionSpec { index: 21, name_vi: "Tỉnh", name_han: "井", element_vi: "Mộc", animal_vi: "Hãn", group_vi: "Nam Chu Tước", start_deg: 95.30, span_deg: 30.43, start_micro_deg: 95_300_000, span_micro_deg: 30_430_000 },
    LunarMansionSpec { index: 22, name_vi: "Quỷ", name_han: "鬼", element_vi: "Kim", animal_vi: "Dương", group_vi: "Nam Chu Tước", start_deg: 125.73, span_deg: 4.57, start_micro_deg: 125_730_000, span_micro_deg: 4_570_000 },
    LunarMansionSpec { index: 23, name_vi: "Liễu", name_han: "柳", element_vi: "Thổ", animal_vi: "Chương", group_vi: "Nam Chu Tước", start_deg: 130.30, span_deg: 16.98, start_micro_deg: 130_300_000, span_micro_deg: 16_980_000 },
    LunarMansionSpec { index: 24, name_vi: "Tinh", name_han: "星", element_vi: "Nhật", animal_vi: "Mã", group_vi: "Nam Chu Tước", start_deg: 147.28, span_deg: 8.41, start_micro_deg: 147_280_000, span_micro_deg: 8_410_000 },
    LunarMansionSpec { index: 25, name_vi: "Trương", name_han: "張", element_vi: "Nguyệt", animal_vi: "Lộc", group_vi: "Nam Chu Tước", start_deg: 155.69, span_deg: 18.00, start_micro_deg: 155_690_000, span_micro_deg: 18_000_000 },
    LunarMansionSpec { index: 26, name_vi: "Dực", name_han: "翼", element_vi: "Hỏa", animal_vi: "Xà", group_vi: "Nam Chu Tước", start_deg: 173.69, span_deg: 17.04, start_micro_deg: 173_690_000, span_micro_deg: 17_040_000 },
    LunarMansionSpec { index: 27, name_vi: "Chẩn", name_han: "軫", element_vi: "Thủy", animal_vi: "Dẫn", group_vi: "Nam Chu Tước", start_deg: 190.73, span_deg: 13.11, start_micro_deg: 190_730_000, span_micro_deg: 13_110_000 },
];

/// Static metadata for one of the 12 Zodiacal Palaces (*Thập Nhị Cung*), indexed `0=Tý .. 11=Hợi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZodiacPalaceMeta {
    pub branch_index: usize,
    pub branch_vi: &'static str,
    pub branch_han: &'static str,
    pub zodiac_sign_index: usize,
    pub zodiac_sign_en: &'static str,
    pub zodiac_sign_vi: &'static str,
    pub classical_ci_vi: &'static str,
    pub ruler_id: &'static str,
    pub ruler_vi: &'static str,
    pub ecliptic_start_deg: f64,
    pub ecliptic_end_deg: f64,
}

/// Classical 12 Zodiacal Palaces (`0=Tý .. 11=Hợi`) mapped to tropical ecliptic zodiac signs.
pub const QIZHENG_PALACES_12: [ZodiacPalaceMeta; 12] = [
    ZodiacPalaceMeta { branch_index: 0, branch_vi: "Tý", branch_han: "子", zodiac_sign_index: 10, zodiac_sign_en: "Aquarius", zodiac_sign_vi: "Bảo Bình", classical_ci_vi: "Huyền Hiêu", ruler_id: "saturn", ruler_vi: "Thổ Tinh", ecliptic_start_deg: 300.0, ecliptic_end_deg: 330.0 },
    ZodiacPalaceMeta { branch_index: 1, branch_vi: "Sửu", branch_han: "丑", zodiac_sign_index: 9, zodiac_sign_en: "Capricorn", zodiac_sign_vi: "Ma Kết", classical_ci_vi: "Tinh Kỷ", ruler_id: "saturn", ruler_vi: "Thổ Tinh", ecliptic_start_deg: 270.0, ecliptic_end_deg: 300.0 },
    ZodiacPalaceMeta { branch_index: 2, branch_vi: "Dần", branch_han: "寅", zodiac_sign_index: 8, zodiac_sign_en: "Sagittarius", zodiac_sign_vi: "Nhân Mã", classical_ci_vi: "Tích Mộc", ruler_id: "jupiter", ruler_vi: "Mộc Tinh", ecliptic_start_deg: 240.0, ecliptic_end_deg: 270.0 },
    ZodiacPalaceMeta { branch_index: 3, branch_vi: "Mão", branch_han: "卯", zodiac_sign_index: 7, zodiac_sign_en: "Scorpio", zodiac_sign_vi: "Thiên Yết", classical_ci_vi: "Đại Hỏa", ruler_id: "mars", ruler_vi: "Hỏa Tinh", ecliptic_start_deg: 210.0, ecliptic_end_deg: 240.0 },
    ZodiacPalaceMeta { branch_index: 4, branch_vi: "Thìn", branch_han: "辰", zodiac_sign_index: 6, zodiac_sign_en: "Libra", zodiac_sign_vi: "Thiên Bình", classical_ci_vi: "Thọ Tinh", ruler_id: "venus", ruler_vi: "Kim Tinh", ecliptic_start_deg: 180.0, ecliptic_end_deg: 210.0 },
    ZodiacPalaceMeta { branch_index: 5, branch_vi: "Tỵ", branch_han: "巳", zodiac_sign_index: 5, zodiac_sign_en: "Virgo", zodiac_sign_vi: "Xử Nữ", classical_ci_vi: "Thuần Vĩ", ruler_id: "mercury", ruler_vi: "Thủy Tinh", ecliptic_start_deg: 150.0, ecliptic_end_deg: 180.0 },
    ZodiacPalaceMeta { branch_index: 6, branch_vi: "Ngọ", branch_han: "午", zodiac_sign_index: 4, zodiac_sign_en: "Leo", zodiac_sign_vi: "Sư Tử", classical_ci_vi: "Thuần Hỏa", ruler_id: "sun", ruler_vi: "Thái Dương", ecliptic_start_deg: 120.0, ecliptic_end_deg: 150.0 },
    ZodiacPalaceMeta { branch_index: 7, branch_vi: "Mùi", branch_han: "未", zodiac_sign_index: 3, zodiac_sign_en: "Cancer", zodiac_sign_vi: "Cự Giải", classical_ci_vi: "Thuần Thủ", ruler_id: "moon", ruler_vi: "Thái Âm", ecliptic_start_deg: 90.0, ecliptic_end_deg: 120.0 },
    ZodiacPalaceMeta { branch_index: 8, branch_vi: "Thân", branch_han: "申", zodiac_sign_index: 2, zodiac_sign_en: "Gemini", zodiac_sign_vi: "Song Tử", classical_ci_vi: "Thực Thẩm", ruler_id: "mercury", ruler_vi: "Thủy Tinh", ecliptic_start_deg: 60.0, ecliptic_end_deg: 90.0 },
    ZodiacPalaceMeta { branch_index: 9, branch_vi: "Dậu", branch_han: "酉", zodiac_sign_index: 1, zodiac_sign_en: "Taurus", zodiac_sign_vi: "Kim Ngưu", classical_ci_vi: "Đại Lương", ruler_id: "venus", ruler_vi: "Kim Tinh", ecliptic_start_deg: 30.0, ecliptic_end_deg: 60.0 },
    ZodiacPalaceMeta { branch_index: 10, branch_vi: "Tuất", branch_han: "戌", zodiac_sign_index: 0, zodiac_sign_en: "Aries", zodiac_sign_vi: "Bạch Dương", classical_ci_vi: "Giáng Lâu", ruler_id: "mars", ruler_vi: "Hỏa Tinh", ecliptic_start_deg: 0.0, ecliptic_end_deg: 30.0 },
    ZodiacPalaceMeta { branch_index: 11, branch_vi: "Hợi", branch_han: "亥", zodiac_sign_index: 11, zodiac_sign_en: "Pisces", zodiac_sign_vi: "Song Ngư", classical_ci_vi: "Tư Tỉ", ruler_id: "jupiter", ruler_vi: "Mộc Tinh", ecliptic_start_deg: 330.0, ecliptic_end_deg: 360.0 },
];

struct BodyMeta {
    id: &'static str,
    category: &'static str,
    name_vi: &'static str,
    name_han: &'static str,
    element_vi: &'static str,
}

const BODY_CATALOG: [BodyMeta; 11] = [
    BodyMeta { id: "sun", category: "luminary", name_vi: "Thái Dương", name_han: "太陽", element_vi: "Nhật" },
    BodyMeta { id: "moon", category: "luminary", name_vi: "Thái Âm", name_han: "太陰", element_vi: "Nguyệt" },
    BodyMeta { id: "mercury", category: "luminary", name_vi: "Thủy Tinh", name_han: "水星", element_vi: "Thủy" },
    BodyMeta { id: "venus", category: "luminary", name_vi: "Kim Tinh", name_han: "金星", element_vi: "Kim" },
    BodyMeta { id: "mars", category: "luminary", name_vi: "Hỏa Tinh", name_han: "火星", element_vi: "Hỏa" },
    BodyMeta { id: "jupiter", category: "luminary", name_vi: "Mộc Tinh", name_han: "木星", element_vi: "Mộc" },
    BodyMeta { id: "saturn", category: "luminary", name_vi: "Thổ Tinh", name_han: "土星", element_vi: "Thổ" },
    BodyMeta { id: "rahu", category: "virtual", name_vi: "La Hầu", name_han: "羅睺", element_vi: "Hỏa" },
    BodyMeta { id: "ketu", category: "virtual", name_vi: "Kế Đô", name_han: "計都", element_vi: "Thổ" },
    BodyMeta { id: "yue_bei", category: "virtual", name_vi: "Nguyệt Bột", name_han: "月孛", element_vi: "Thủy" },
    BodyMeta { id: "zi_qi", category: "virtual", name_vi: "Tử Khí", name_han: "紫氣", element_vi: "Mộc" },
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunarMansionPlacement {
    pub index: usize,
    pub name_vi: String,
    pub name_han: String,
    pub element_vi: String,
    pub animal_vi: String,
    pub group_vi: String,
    pub start_deg: f64,
    pub span_deg: f64,
    pub degree_in_mansion: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZodiacPalacePlacement {
    pub branch_index: usize,
    pub branch_vi: String,
    pub branch_han: String,
    pub zodiac_sign_index: usize,
    pub zodiac_sign_en: String,
    pub zodiac_sign_vi: String,
    pub classical_ci_vi: String,
    pub ruler_id: String,
    pub ruler_vi: String,
    pub ecliptic_start_deg: f64,
    pub ecliptic_end_deg: f64,
    pub degree_in_palace: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QizhengLuminariesInput {
    pub sun: f64,
    pub moon: f64,
    pub mercury: f64,
    pub venus: f64,
    pub mars: f64,
    pub jupiter: f64,
    pub saturn: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QizhengInput {
    pub jd_tt: f64,
    pub utc_iso: Option<String>,
    pub luminaries: QizhengLuminariesInput,
    pub rahu_deg: Option<f64>,
    pub yue_bei_deg: Option<f64>,
    pub zi_qi_deg: Option<f64>,
    pub zi_qi_epoch_lon_deg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QizhengBodyIR {
    pub id: String,
    pub category: String,
    pub name_vi: String,
    pub name_han: String,
    pub element_vi: String,
    pub longitude_deg: f64,
    pub mansion: LunarMansionPlacement,
    pub palace_branch_index: usize,
    pub palace_branch_vi: String,
    pub palace_branch_han: String,
    pub zodiac_sign_index: usize,
    pub zodiac_sign_en: String,
    pub zodiac_sign_vi: String,
    pub degree_in_palace: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QizhengPalaceIR {
    pub branch_index: usize,
    pub branch_vi: String,
    pub branch_han: String,
    pub zodiac_sign_index: usize,
    pub zodiac_sign_en: String,
    pub zodiac_sign_vi: String,
    pub classical_ci_vi: String,
    pub ruler_id: String,
    pub ruler_vi: String,
    pub ecliptic_start_deg: f64,
    pub ecliptic_end_deg: f64,
    pub occupants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QizhengChartIR {
    pub schema_version: String,
    pub engine: String,
    pub jd_tt: f64,
    pub utc_iso: Option<String>,
    pub zi_qi_epoch_jd: f64,
    pub zi_qi_epoch_lon_deg: f64,
    pub zi_qi_period_days: f64,
    pub bodies: Vec<QizhengBodyIR>,
    pub palaces: Vec<QizhengPalaceIR>,
    pub digest: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QizhengDigestPayload<'a> {
    schema_version: &'a str,
    engine: &'a str,
    jd_tt: f64,
    utc_iso: &'a Option<String>,
    zi_qi_epoch_jd: f64,
    zi_qi_epoch_lon_deg: f64,
    zi_qi_period_days: f64,
    bodies: &'a [QizhengBodyIR],
    palaces: &'a [QizhengPalaceIR],
}

fn check_finite(value: f64, field: &str) -> Result<f64, String> {
    if !value.is_finite() {
        return Err(format!("Field '{field}' must be a finite number, got {value}"));
    }
    Ok(value)
}

/// Normalize a finite angle in degrees into `[0.0, 360.0)`.
#[inline]
pub fn normalize_ecliptic_deg(deg: f64) -> f64 {
    let r = deg.rem_euclid(360.0);
    if r >= 360.0 || r == 0.0 { 0.0 } else { r }
}

/// Quantize a finite angle in degrees into integer micro-degrees `[0, 359_999_999]`,
/// matching JavaScript `Math.round(normalize(deg) * 1e6) mod 360e6` bit-for-bit.
#[inline]
pub fn quantize_micro_deg(deg: f64) -> i64 {
    let norm = normalize_ecliptic_deg(deg);
    let rounded = (norm * DEG_TO_MICRO + 0.5).floor() as i64;
    rounded.rem_euclid(FULL_CIRCLE_MICRO)
}

/// Compute Mean Ascending Lunar Node (**La Hầu** / Rahu) longitude via Meeus Ch. 47.
pub fn compute_rahu_longitude(jd_tt: f64) -> f64 {
    let t = (jd_tt - QIZHENG_JD_J2000) / QIZHENG_DAYS_PER_JULIAN_CENTURY;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t2 * t2;
    let mean_node = 125.044_547_9
        - 1_934.136_289_1 * t
        + 0.002_075_4 * t2
        + t3 / 467_441.0
        - t4 / 60_616_000.0;
    normalize_ecliptic_deg(mean_node)
}

/// Compute Descending Lunar Node (**Kế Đô** / Ketu = `(Rahu + 180°) mod 360°`).
#[inline]
pub fn compute_ketu_longitude(rahu_deg: f64) -> f64 {
    normalize_ecliptic_deg(rahu_deg + 180.0)
}

/// Compute Mean Lunar Apogee (**Nguyệt Bột** / Yue Bei / Black Moon Lilith) longitude:
/// `normalize(83.3532465° + 180.0° + 40.690137287° * T_julian_years)`.
pub fn compute_yue_bei_longitude(jd_tt: f64) -> f64 {
    let t_julian_years = (jd_tt - QIZHENG_JD_J2000) / QIZHENG_DAYS_PER_JULIAN_YEAR;
    normalize_ecliptic_deg(
        YUE_BEI_APOGEE_J2000_DEG + YUE_BEI_DEG_PER_JULIAN_YEAR * t_julian_years,
    )
}

/// Compute classical **Tử Khí** (紫氣 / Zi Qi) longitude from its uniform 28-year cycle
/// (`360° / 10227.1792 days`), anchored to canonical epoch J2000.0 (`JD 2451545.0`).
pub fn compute_zi_qi_longitude(jd_tt: f64, epoch_lon_deg: f64) -> f64 {
    normalize_ecliptic_deg(epoch_lon_deg + (jd_tt - QIZHENG_JD_J2000) * ZI_QI_DEG_PER_DAY)
}

fn resolve_mansion_from_micro(lon_micro: i64) -> LunarMansionPlacement {
    for m in LUNAR_MANSIONS_28 {
        let offset_micro = (lon_micro - m.start_micro_deg).rem_euclid(FULL_CIRCLE_MICRO);
        if offset_micro < m.span_micro_deg {
            return LunarMansionPlacement {
                index: m.index,
                name_vi: m.name_vi.to_string(),
                name_han: m.name_han.to_string(),
                element_vi: m.element_vi.to_string(),
                animal_vi: m.animal_vi.to_string(),
                group_vi: m.group_vi.to_string(),
                start_deg: m.start_deg,
                span_deg: m.span_deg,
                degree_in_mansion: (offset_micro as f64) / DEG_TO_MICRO,
            };
        }
    }
    unreachable!("28 lunar mansions cover [0, 360_000_000) completely")
}

/// Map an ecliptic longitude (degrees) onto its 28 Lunar Mansion and exact `degree_in_mansion`.
pub fn resolve_lunar_mansion(longitude_deg: f64) -> Result<LunarMansionPlacement, String> {
    check_finite(longitude_deg, "longitudeDeg")?;
    Ok(resolve_mansion_from_micro(quantize_micro_deg(longitude_deg)))
}

fn resolve_palace_from_micro(lon_micro: i64) -> ZodiacPalacePlacement {
    let zodiac_index = (lon_micro / PALACE_SPAN_MICRO) as usize;
    let branch_index = (22 - zodiac_index) % 12;
    let meta = QIZHENG_PALACES_12[branch_index];
    let degree_in_palace = ((lon_micro % PALACE_SPAN_MICRO) as f64) / DEG_TO_MICRO;
    ZodiacPalacePlacement {
        branch_index: meta.branch_index,
        branch_vi: meta.branch_vi.to_string(),
        branch_han: meta.branch_han.to_string(),
        zodiac_sign_index: meta.zodiac_sign_index,
        zodiac_sign_en: meta.zodiac_sign_en.to_string(),
        zodiac_sign_vi: meta.zodiac_sign_vi.to_string(),
        classical_ci_vi: meta.classical_ci_vi.to_string(),
        ruler_id: meta.ruler_id.to_string(),
        ruler_vi: meta.ruler_vi.to_string(),
        ecliptic_start_deg: meta.ecliptic_start_deg,
        ecliptic_end_deg: meta.ecliptic_end_deg,
        degree_in_palace,
    }
}

/// Map an ecliptic longitude (degrees) onto its classical 12 Zodiacal Palace (`Tý..Hợi`).
pub fn resolve_zodiac_palace(longitude_deg: f64) -> Result<ZodiacPalacePlacement, String> {
    check_finite(longitude_deg, "longitudeDeg")?;
    Ok(resolve_palace_from_micro(quantize_micro_deg(longitude_deg)))
}

/// Compile a deterministic **Thất Chính Tứ Dư** (七政四余) chart with RFC 8785 JCS SHA-256 `digest`.
pub fn cast_qizheng_chart(input: &QizhengInput) -> Result<QizhengChartIR, String> {
    let jd_tt = check_finite(input.jd_tt, "jdTt")?;
    let sun = check_finite(input.luminaries.sun, "luminaries.sun")?;
    let moon = check_finite(input.luminaries.moon, "luminaries.moon")?;
    let mercury = check_finite(input.luminaries.mercury, "luminaries.mercury")?;
    let venus = check_finite(input.luminaries.venus, "luminaries.venus")?;
    let mars = check_finite(input.luminaries.mars, "luminaries.mars")?;
    let jupiter = check_finite(input.luminaries.jupiter, "luminaries.jupiter")?;
    let saturn = check_finite(input.luminaries.saturn, "luminaries.saturn")?;

    let zi_qi_epoch_lon_deg = match input.zi_qi_epoch_lon_deg {
        Some(v) => normalize_ecliptic_deg(check_finite(v, "ziQiEpochLonDeg")?),
        None => ZI_QI_J2000_DEFAULT_LON_DEG,
    };

    let rahu_raw = match input.rahu_deg {
        Some(v) => normalize_ecliptic_deg(check_finite(v, "rahuDeg")?),
        None => compute_rahu_longitude(jd_tt),
    };
    let rahu_micro = quantize_micro_deg(rahu_raw);
    let ketu_micro = (rahu_micro + 180_000_000).rem_euclid(FULL_CIRCLE_MICRO);

    let yue_bei_raw = match input.yue_bei_deg {
        Some(v) => normalize_ecliptic_deg(check_finite(v, "yueBeiDeg")?),
        None => compute_yue_bei_longitude(jd_tt),
    };
    let zi_qi_raw = match input.zi_qi_deg {
        Some(v) => normalize_ecliptic_deg(check_finite(v, "ziQiDeg")?),
        None => compute_zi_qi_longitude(jd_tt, zi_qi_epoch_lon_deg),
    };

    let micros: [i64; 11] = [
        quantize_micro_deg(sun),
        quantize_micro_deg(moon),
        quantize_micro_deg(mercury),
        quantize_micro_deg(venus),
        quantize_micro_deg(mars),
        quantize_micro_deg(jupiter),
        quantize_micro_deg(saturn),
        rahu_micro,
        ketu_micro,
        quantize_micro_deg(yue_bei_raw),
        quantize_micro_deg(zi_qi_raw),
    ];

    let mut palaces: Vec<QizhengPalaceIR> = QIZHENG_PALACES_12
        .iter()
        .map(|meta| QizhengPalaceIR {
            branch_index: meta.branch_index,
            branch_vi: meta.branch_vi.to_string(),
            branch_han: meta.branch_han.to_string(),
            zodiac_sign_index: meta.zodiac_sign_index,
            zodiac_sign_en: meta.zodiac_sign_en.to_string(),
            zodiac_sign_vi: meta.zodiac_sign_vi.to_string(),
            classical_ci_vi: meta.classical_ci_vi.to_string(),
            ruler_id: meta.ruler_id.to_string(),
            ruler_vi: meta.ruler_vi.to_string(),
            ecliptic_start_deg: meta.ecliptic_start_deg,
            ecliptic_end_deg: meta.ecliptic_end_deg,
            occupants: Vec::new(),
        })
        .collect();

    let mut bodies = Vec::with_capacity(11);
    for (idx, meta) in BODY_CATALOG.iter().enumerate() {
        let lon_micro = micros[idx];
        let mansion = resolve_mansion_from_micro(lon_micro);
        let palace = resolve_palace_from_micro(lon_micro);
        palaces[palace.branch_index].occupants.push(meta.id.to_string());
        bodies.push(QizhengBodyIR {
            id: meta.id.to_string(),
            category: meta.category.to_string(),
            name_vi: meta.name_vi.to_string(),
            name_han: meta.name_han.to_string(),
            element_vi: meta.element_vi.to_string(),
            longitude_deg: (lon_micro as f64) / DEG_TO_MICRO,
            mansion,
            palace_branch_index: palace.branch_index,
            palace_branch_vi: palace.branch_vi,
            palace_branch_han: palace.branch_han,
            zodiac_sign_index: palace.zodiac_sign_index,
            zodiac_sign_en: palace.zodiac_sign_en,
            zodiac_sign_vi: palace.zodiac_sign_vi,
            degree_in_palace: palace.degree_in_palace,
        });
    }

    let schema_version = "1.0.0".to_string();
    let engine = "sovana-qizheng-siyu".to_string();
    let payload = QizhengDigestPayload {
        schema_version: &schema_version,
        engine: &engine,
        jd_tt,
        utc_iso: &input.utc_iso,
        zi_qi_epoch_jd: QIZHENG_JD_J2000,
        zi_qi_epoch_lon_deg,
        zi_qi_period_days: ZI_QI_PERIOD_DAYS,
        bodies: &bodies,
        palaces: &palaces,
    };
    let digest = sha256_canonical(&payload)?;

    Ok(QizhengChartIR {
        schema_version,
        engine,
        jd_tt,
        utc_iso: input.utc_iso.clone(),
        zi_qi_epoch_jd: QIZHENG_JD_J2000,
        zi_qi_epoch_lon_deg,
        zi_qi_period_days: ZI_QI_PERIOD_DAYS,
        bodies,
        palaces,
        digest,
    })
}

/// Evaluate the 7 Luminaries & Mean North Node directly from `sovana_ephemeris::EphemerisEngine`
/// (JPL DE440s `SVNEPH02` or analytical fallback) and compile the **Thất Chính Tứ Dư** chart.
pub fn cast_qizheng_from_ephemeris(
    ephemeris: &EphemerisEngine<'_>,
    jd_tt: f64,
    utc_iso: Option<String>,
    zi_qi_epoch_lon_deg: Option<f64>,
) -> Result<QizhengChartIR, String> {
    check_finite(jd_tt, "jdTt")?;
    let input = QizhengInput {
        jd_tt,
        utc_iso,
        luminaries: QizhengLuminariesInput {
            sun: ephemeris.compute_body(BodyId::Sun, jd_tt).longitude_deg,
            moon: ephemeris.compute_body(BodyId::Moon, jd_tt).longitude_deg,
            mercury: ephemeris.compute_body(BodyId::Mercury, jd_tt).longitude_deg,
            venus: ephemeris.compute_body(BodyId::Venus, jd_tt).longitude_deg,
            mars: ephemeris.compute_body(BodyId::Mars, jd_tt).longitude_deg,
            jupiter: ephemeris.compute_body(BodyId::Jupiter, jd_tt).longitude_deg,
            saturn: ephemeris.compute_body(BodyId::Saturn, jd_tt).longitude_deg,
        },
        rahu_deg: Some(ephemeris.compute_body(BodyId::MeanNorthNode, jd_tt).longitude_deg),
        yue_bei_deg: None,
        zi_qi_deg: None,
        zi_qi_epoch_lon_deg,
    };
    cast_qizheng_chart(&input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn qizheng_28_mansions_exact_360_coverage() {
        let total_micro: i64 = LUNAR_MANSIONS_28.iter().map(|m| m.span_micro_deg).sum();
        assert_eq!(total_micro, FULL_CIRCLE_MICRO);

        let total_deg: f64 = LUNAR_MANSIONS_28.iter().map(|m| m.span_deg).sum();
        assert!((total_deg - 360.0).abs() < 1e-12);

        // Verify contiguity: every mansion's end == next mansion's start (mod 360)
        for i in 0..28 {
            let cur = LUNAR_MANSIONS_28[i];
            let next = LUNAR_MANSIONS_28[(i + 1) % 28];
            assert_eq!(cur.index, i);
            assert!(cur.span_micro_deg > 0);
            assert_eq!(
                (cur.start_micro_deg + cur.span_micro_deg).rem_euclid(FULL_CIRCLE_MICRO),
                next.start_micro_deg,
                "mansion {} ({}) end != next start",
                i,
                cur.name_vi
            );
            // At exact start_deg, degree_in_mansion must be 0.0
            let placed = resolve_lunar_mansion(cur.start_deg).unwrap();
            assert_eq!(placed.index, i);
            assert_eq!(placed.degree_in_mansion, 0.0);
        }

        // Verify 4 directional groups of 7 mansions each & repeating 7-day planetary elements
        let seven_elements = ["Mộc", "Kim", "Thổ", "Nhật", "Nguyệt", "Hỏa", "Thủy"];
        for (i, m) in LUNAR_MANSIONS_28.iter().enumerate() {
            let expected_group = match i / 7 {
                0 => "Đông Thanh Long",
                1 => "Bắc Huyền Vũ",
                2 => "Tây Bạch Hổ",
                3 => "Nam Chu Tước",
                _ => unreachable!(),
            };
            assert_eq!(m.group_vi, expected_group);
            assert_eq!(m.element_vi, seven_elements[i % 7]);
        }

        // Dense sweep across all 3600 tenths of a degree
        for step in 0..3600 {
            let deg = (step as f64) * 0.1;
            let p = resolve_lunar_mansion(deg).unwrap();
            assert!(p.degree_in_mansion >= 0.0 && p.degree_in_mansion < p.span_deg);
        }
    }

    #[test]
    fn qizheng_12_palaces_and_virtual_points_invariants() {
        // Cardinal ecliptic points -> classical palaces
        assert_eq!(resolve_zodiac_palace(0.0).unwrap().branch_vi, "Tuất"); // 0° Aries
        assert_eq!(resolve_zodiac_palace(90.0).unwrap().branch_vi, "Mùi"); // 0° Cancer (Hạ Chí)
        assert_eq!(resolve_zodiac_palace(120.0).unwrap().branch_vi, "Ngọ"); // 0° Leo (Sun ruler)
        assert_eq!(resolve_zodiac_palace(180.0).unwrap().branch_vi, "Thìn"); // 0° Libra (Thu Phân)
        assert_eq!(resolve_zodiac_palace(270.0).unwrap().branch_vi, "Sửu"); // 0° Capricorn (Đông Chí)
        assert_eq!(resolve_zodiac_palace(300.0).unwrap().branch_vi, "Tý"); // 0° Aquarius
        assert_eq!(resolve_zodiac_palace(330.0).unwrap().branch_vi, "Hợi"); // 0° Pisces

        // Tử Khí 28-year uniform cycle exact periodicity
        assert_eq!(compute_zi_qi_longitude(QIZHENG_JD_J2000, 0.0), 0.0);
        assert!(
            (compute_zi_qi_longitude(QIZHENG_JD_J2000 + ZI_QI_PERIOD_DAYS * 0.5, 0.0) - 180.0)
                .abs()
                < 1e-9
        );
        let full_cycle = compute_zi_qi_longitude(QIZHENG_JD_J2000 + ZI_QI_PERIOD_DAYS, 0.0);
        assert!(full_cycle < 1e-9 || (360.0 - full_cycle) < 1e-9);

        // Nguyệt Bột (Mean Lunar Apogee) matches sovana-ephemeris MeanLilith within < 0.02° at J2000
        let engine = EphemerisEngine::fallback_only();
        let lilith = engine.compute_body(BodyId::MeanLilith, QIZHENG_JD_J2000);
        let yue_bei = compute_yue_bei_longitude(QIZHENG_JD_J2000);
        let diff = (lilith.longitude_deg - yue_bei + 180.0).rem_euclid(360.0) - 180.0;
        assert!(
            diff.abs() < 0.02,
            "yue_bei ({yue_bei}) vs MeanLilith ({}) diff={diff}",
            lilith.longitude_deg
        );

        // Rahu <-> Ketu exact 180° opposition
        let chart = cast_qizheng_from_ephemeris(
            &engine,
            QIZHENG_JD_J2000,
            Some("2000-01-01T12:00:00Z".to_string()),
            None,
        )
        .unwrap();
        assert_eq!(chart.bodies.len(), 11);
        assert_eq!(chart.palaces.len(), 12);
        assert_eq!(chart.digest.len(), 64);
        let rahu = chart.bodies.iter().find(|b| b.id == "rahu").unwrap();
        let ketu = chart.bodies.iter().find(|b| b.id == "ketu").unwrap();
        let sep = (ketu.longitude_deg - rahu.longitude_deg).rem_euclid(360.0);
        assert!((sep - 180.0).abs() < 1e-6);

        // Total occupants across 12 palaces == 11 bodies
        let total_occupants: usize = chart.palaces.iter().map(|p| p.occupants.len()).sum();
        assert_eq!(total_occupants, 11);
    }

    #[test]
    fn qizheng_de440s_ephemeris_and_golden_vectors_match() {
        // Verify SVNEPH02 JPL DE440s integration directly
        let svneph_path = repo_root().join("specs/ephemeris/svneph02_1900_2100.bin");
        if svneph_path.exists() {
            let bytes = std::fs::read(&svneph_path).expect("read svneph02_1900_2100.bin");
            let engine = EphemerisEngine::from_svneph02_bytes(&bytes).expect("parse SVNEPH02");
            let chart = cast_qizheng_from_ephemeris(
                &engine,
                2_451_545.000_739_120_4,
                Some("2000-01-01T12:00:00Z".to_string()),
                None,
            )
            .unwrap();
            let sun = chart.bodies.iter().find(|b| b.id == "sun").unwrap();
            assert_eq!(sun.palace_branch_vi, "Sửu"); // ~280.37° Capricorn -> Sửu
            assert_eq!(sun.mansion.name_vi, "Đẩu"); // 280.18°..304.05° -> Đẩu
        }

        // Verify golden vectors lockstep
        let golden_path = repo_root().join("tests/golden/qizheng_golden_vectors.json");
        if !golden_path.exists() {
            return;
        }
        let raw = std::fs::read_to_string(&golden_path).expect("read qizheng_golden_vectors.json");
        let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse qizheng golden JSON");
        let vectors = doc["vectors"].as_array().expect("vectors array");
        assert!(vectors.len() >= 8, "expected at least 8 golden vectors");

        for v in vectors {
            let id = v["id"].as_str().unwrap();
            let input: QizhengInput = serde_json::from_value(v["input"].clone())
                .unwrap_or_else(|e| panic!("deserialize input for {id}: {e}"));
            let chart = cast_qizheng_chart(&input)
                .unwrap_or_else(|e| panic!("cast_qizheng_chart failed for {id}: {e}"));
            let exp = &v["expected"];

            assert_eq!(chart.digest, exp["digest"].as_str().unwrap(), "{id} digest");
            let exp_bodies = exp["bodies"].as_object().expect("expected.bodies object");
            assert_eq!(exp_bodies.len(), 11, "{id} expected 11 bodies");
            for body in &chart.bodies {
                let eb = &exp_bodies[&body.id];
                assert_eq!(
                    body.longitude_deg,
                    eb["longitudeDeg"].as_f64().unwrap(),
                    "{id} {} longitudeDeg",
                    body.id
                );
                assert_eq!(
                    body.mansion.name_vi,
                    eb["mansionVi"].as_str().unwrap(),
                    "{id} {} mansionVi",
                    body.id
                );
                assert_eq!(
                    body.mansion.degree_in_mansion,
                    eb["degreeInMansion"].as_f64().unwrap(),
                    "{id} {} degreeInMansion",
                    body.id
                );
                assert_eq!(
                    body.palace_branch_vi,
                    eb["palaceBranchVi"].as_str().unwrap(),
                    "{id} {} palaceBranchVi",
                    body.id
                );
            }
        }
    }
}
