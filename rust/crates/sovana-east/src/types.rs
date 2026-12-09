//! Typed IR & axiom structures matching `packages/kernel/src/types.ts` bit-for-bit.

use serde::{Deserialize, Serialize};
use sovana_geo_time::{CalendarMode, LocationQuery, NormalizedBirthTemporal, PillarPair};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZiweiSilo {
    #[serde(rename = "nam-phai")]
    NamPhai,
    #[serde(rename = "toan-thu")]
    ToanThu,
    #[serde(rename = "bac-phai-phi-tinh")]
    BacPhaiPhiTinh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SihuaTransform {
    #[serde(rename = "Hóa Lộc")]
    HoaLoc,
    #[serde(rename = "Hóa Quyền")]
    HoaQuyen,
    #[serde(rename = "Hóa Khoa")]
    HoaKhoa,
    #[serde(rename = "Hóa Kỵ")]
    HoaKy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZiweiStarCategory {
    Major,
    Auxiliary,
    Sha,
    Ring,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziStrengthClass {
    #[serde(rename = "THAN_VUONG")]
    ThanVuong,
    #[serde(rename = "THAN_NHUOC")]
    ThanNhuoc,
    #[serde(rename = "CAN_BANG")]
    CanBang,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaziPillarPosition {
    Year,
    Month,
    Day,
    Hour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziSpecialPattern {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "TONG_TAI")]
    TongTai,
    #[serde(rename = "TONG_SAT")]
    TongSat,
    #[serde(rename = "TONG_NHI")]
    TongNhi,
    #[serde(rename = "TONG_VUONG")]
    TongVuong,
    #[serde(rename = "CHUYEN_VUONG")]
    ChuyenVuong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoCastMethod {
    #[serde(rename = "manual-lines")]
    ManualLines,
    #[serde(rename = "mai-hoa")]
    MaiHoa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoFocusRelative {
    #[serde(rename = "Phụ Mẫu")]
    PhuMau,
    #[serde(rename = "Huynh Đệ")]
    HuynhDe,
    #[serde(rename = "Tử Tôn")]
    TuTon,
    #[serde(rename = "Thê Tài")]
    TheTai,
    #[serde(rename = "Quan Quỷ")]
    QuanQuy,
    #[serde(rename = "Thế")]
    The,
    #[serde(rename = "Ứng")]
    Ung,
}

impl LiuyaoFocusRelative {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PhuMau => "Phụ Mẫu",
            Self::HuynhDe => "Huynh Đệ",
            Self::TuTon => "Tử Tôn",
            Self::TheTai => "Thê Tài",
            Self::QuanQuy => "Quan Quỷ",
            Self::The => "Thế",
            Self::Ung => "Ứng",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZiweiPalaceGroup {
    #[serde(rename = "LUC_NOI_CUNG")]
    LucNoiCung,
    #[serde(rename = "LUC_NGOAI_CUNG")]
    LucNgoaiCung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiTuHoaDirection {
    #[serde(rename = "LY_TAM")]
    LyTam,
    #[serde(rename = "HUONG_TAM")]
    HuongTam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiPalaceTuHoaClass {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "LY_TAM")]
    LyTam,
    #[serde(rename = "HUONG_TAM")]
    HuongTam,
    #[serde(rename = "SONG_TU_HOA")]
    SongTuHoa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiSongTuHoaKind {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "SONG_LY_TAM")]
    SongLyTam,
    #[serde(rename = "SONG_HUONG_TAM")]
    SongHuongTam,
    #[serde(rename = "LY_TAM_VA_HUONG_TAM")]
    LyTamVaHuongTam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiFlowRelation {
    #[serde(rename = "SELF_PALACE")]
    SelfPalace,
    #[serde(rename = "OPPOSITE_PALACE")]
    OppositePalace,
    #[serde(rename = "TAM_HOP")]
    TamHop,
    #[serde(rename = "OTHER")]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiNhapKhoKind {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "TU_MO_BRANCH")]
    TuMoBranch,
    #[serde(rename = "DIEN_TRACH_KHO")]
    DienTrachKho,
    #[serde(rename = "BOTH")]
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GengSihuaVariant {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "duong-vu-am-dong")]
    DuongVuAmDong,
    #[serde(rename = "duong-vu-dong-am")]
    DuongVuDongAm,
    #[serde(rename = "duong-vu-phu-dong")]
    DuongVuPhuDong,
    #[serde(rename = "duong-vu-phu-tuong")]
    DuongVuPhuTuong,
    #[serde(rename = "duong-vu-dong-tuong")]
    DuongVuDongTuong,
}

impl GengSihuaVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::DuongVuAmDong => "duong-vu-am-dong",
            Self::DuongVuDongAm => "duong-vu-dong-am",
            Self::DuongVuPhuDong => "duong-vu-phu-dong",
            Self::DuongVuPhuTuong => "duong-vu-phu-tuong",
            Self::DuongVuDongTuong => "duong-vu-dong-tuong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NhamSihuaVariant {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "luong-tu-ta-vu")]
    LuongTuTaVu,
    #[serde(rename = "luong-tu-phu-vu")]
    LuongTuPhuVu,
}

impl NhamSihuaVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::LuongTuTaVu => "luong-tu-ta-vu",
            Self::LuongTuPhuVu => "luong-tu-phu-vu",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiPatternLevel {
    #[serde(rename = "THUONG_CACH")]
    ThuongCach,
    #[serde(rename = "CAT_CACH")]
    CatCach,
    #[serde(rename = "TRUNG_CACH")]
    TrungCach,
    #[serde(rename = "PHA_CACH")]
    PhaCach,
    #[serde(rename = "CANH_BAO")]
    CanhBao,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PalaceDisplayAlias {
    pub phi_tinh_vi: String,
    pub han_zi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPhiTinhMetaSpec {
    pub luc_noi_cung: Vec<String>,
    pub luc_ngoai_cung: Vec<String>,
    pub the_role_vi: HashMap<ZiweiPalaceGroup, String>,
    pub palace_display_aliases: Option<HashMap<String, PalaceDisplayAlias>>,
    pub tu_mo_branches: Option<Vec<usize>>,
    pub kho_palace_names: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiAxiomSpec {
    pub silo_id: ZiweiSilo,
    pub name_vi: String,
    pub palace_order_counter_clockwise: Vec<String>,
    pub sihua_by_stem: HashMap<String, [String; 4]>,
    pub brightness_levels: Vec<String>,
    pub major_star_brightness_by_branch: HashMap<String, Vec<String>>,
    pub minor_star_brightness_by_branch: HashMap<String, Vec<Option<String>>>,
    pub thai_tue_ring: Vec<String>,
    pub trang_sinh_stages: Vec<String>,
    pub trang_sinh_start_by_cuc: HashMap<String, usize>,
    pub bac_sy_ring: Vec<String>,
    pub loc_ton_by_stem: Vec<usize>,
    pub thien_khoi_viet_by_stem: Vec<[usize; 2]>,
    pub menh_chu_by_branch: Vec<String>,
    pub than_chu_by_branch: Vec<String>,
    pub triet_by_stem_pair: HashMap<String, [usize; 2]>,
    pub phi_tinh_meta: Option<ZiweiPhiTinhMetaSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NapAmEntrySpec {
    pub index: usize,
    pub can_chi_vi: String,
    pub nap_am_vi: String,
    pub element_vi: String,
    pub cuc_number: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenStemSpec {
    pub stem_index: usize,
    pub weight_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DieuHauEntrySpec {
    pub primary_god_stem_indices: Vec<usize>,
    pub summary_vi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThanSatCategory {
    Cat,
    Hung,
    Trung,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziThanSatCatalogSpec {
    pub khoi_cuong_labels: Vec<String>,
    pub khoi_cuong_meaning_vi: String,
    pub thien_y_meaning_vi: String,
    pub by_stem: Vec<(String, ThanSatCategory, Vec<Vec<usize>>, String)>,
    pub by_tam_hop: Vec<(String, ThanSatCategory, Vec<usize>, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziInteractionsCatalogSpec {
    pub ngu_hop: Vec<(usize, usize, String, String, Vec<usize>)>,
    pub luc_hop: Vec<(usize, usize, String, Option<String>)>,
    pub tam_hop: Vec<(usize, usize, usize, String)>,
    pub tam_hoi: Vec<(usize, usize, usize, String, String)>,
    pub luc_hai: Vec<(usize, usize)>,
    pub tuong_pha: Vec<(usize, usize, bool)>,
    pub tam_hinh_rules: Option<Vec<(usize, usize, String)>>,
    pub luc_xung_subs: Option<Vec<String>>,
    pub ban_tam_hop_subs: Option<Vec<String>>,
    pub tong_spec: Option<HashMap<String, [usize; 4]>>,
    pub luu_nguyet_solar_terms_vi: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiSihuaMetaSpec {
    pub geng: HashMap<String, [String; 2]>,
    pub nham: HashMap<String, String>,
    pub role: HashMap<ZiweiPalaceGroup, String>,
    pub dh_off: HashMap<String, i64>,
    pub pal_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiMetaSpec {
    pub cuc_names: HashMap<String, String>,
    pub sihua: [SihuaTransform; 4],
    pub tu_vi: Vec<(String, i64)>,
    pub thien_phu: Vec<(String, i64)>,
    pub quans: Vec<usize>,
    pub phucs: Vec<usize>,
    pub toais: Vec<usize>,
    pub toais_nam_phai: Option<Vec<usize>>,
    pub has: Vec<usize>,
    pub trus: Vec<usize>,
    pub tu_linh: Vec<String>,
    pub minors: Vec<String>,
    pub min_cats: Option<String>,
    pub luu_stars: Vec<String>,
    pub sihua_meta: Option<ZiweiSihuaMetaSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziAxiomSpec {
    pub hidden_stems_by_branch: HashMap<String, Vec<HiddenStemSpec>>,
    pub ten_gods_names_vi: Vec<String>,
    #[serde(rename = "napAm60")]
    pub nap_am_60: Vec<NapAmEntrySpec>,
    pub seasonal_multiplier_bps: HashMap<String, Vec<i64>>,
    pub cung_thong_bao_giam_dieu_hau: HashMap<String, HashMap<String, DieuHauEntrySpec>>,
    pub branch_elements_vi: Option<Vec<String>>,
    pub climate_audit_notes: Option<HashMap<String, String>>,
    pub default_climate_audit_note: Option<String>,
    pub trang_sinh_start_by_stem: Option<Vec<usize>>,
    pub trang_sinh_stages_vi: Option<Vec<String>>,
    pub month_phase_by_diff: Option<Vec<String>>,
    pub than_sat_catalog: Option<BaziThanSatCatalogSpec>,
    pub phu_uc_templates_vi: Option<HashMap<String, String>>,
    pub interactions_catalog: Option<BaziInteractionsCatalogSpec>,
    pub special_pattern_labels_vi: Option<HashMap<String, String>>,
    pub synthesis_templates_vi: Option<HashMap<String, String>>,
    pub ziwei_meta: Option<ZiweiMetaSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoHexagramSpec {
    pub bits_index: usize,
    #[serde(rename = "code6bit")]
    pub code_6bit: String,
    pub king_wen_number: u32,
    pub name_vi: String,
    pub upper_trigram: String,
    pub lower_trigram: String,
    pub house_name_vi: String,
    pub house_element_vi: String,
    pub generation_type: String,
    pub the_line: usize,
    pub ung_line: usize,
    pub line_branches: Vec<usize>,
    pub line_stems: Vec<usize>,
    pub line_elements_vi: Vec<String>,
    pub line_relatives_vi: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoPhucThanReasonsSpec {
    pub phi_sinh_phuc: String,
    pub phi_khac_phuc: String,
    pub phuc_khac_phi: String,
    pub month_help: String,
    pub day_help: String,
    pub moving_help: String,
    pub phi_weak: String,
    pub phi_clashed: String,
    pub phuc_empty_weak: String,
    pub phuc_attacked: String,
}

impl LiuyaoPhucThanReasonsSpec {
    pub fn as_ordered_slice(&self) -> [&str; 10] {
        [
            &self.phi_sinh_phuc,
            &self.phi_khac_phuc,
            &self.phuc_khac_phi,
            &self.month_help,
            &self.day_help,
            &self.moving_help,
            &self.phi_weak,
            &self.phi_clashed,
            &self.phuc_empty_weak,
            &self.phuc_attacked,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoAxiomSpec {
    pub hexagrams_by_bits: Vec<LiuyaoHexagramSpec>,
    pub six_beasts_by_day_stem: HashMap<String, Vec<String>>,
    pub branch_elements_vi: Option<Vec<String>>,
    pub season_strength_labels: Option<Vec<String>>,
    pub trang_sinh_by_element: Option<HashMap<String, Vec<usize>>>,
    #[serde(rename = "stage4LabelsVi")]
    pub stage4_labels_vi: Option<Vec<String>>,
    pub tien_than_pairs: Option<Vec<String>>,
    pub thoai_than_pairs: Option<Vec<String>>,
    pub transformation_labels: Option<Vec<String>>,
    pub phuc_than_reasons_vi: Option<LiuyaoPhucThanReasonsSpec>,
    pub summary_tag_labels: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiStarIR {
    pub name: String,
    pub category: ZiweiStarCategory,
    pub brightness: Option<String>,
    pub sihua_transform: Option<SihuaTransform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPalaceIR {
    pub branch_index: usize,
    pub branch_vi: String,
    pub stem_index: usize,
    pub stem_vi: String,
    pub palace_name: String,
    pub is_menh: bool,
    pub is_than: bool,
    pub tuan_trung: bool,
    pub triet_lo: bool,
    pub dai_han_start_age: i64,
    pub dai_han_end_age: i64,
    pub tieu_han_branch_index: usize,
    pub tieu_han_branch_vi: String,
    pub thai_tue_star: String,
    pub trang_sinh_star: String,
    pub bac_sy_star: String,
    pub major_stars: Vec<ZiweiStarIR>,
    pub minor_stars: Vec<ZiweiStarIR>,
    pub vo_chinh_dieu: bool,
    pub borrowed_major_stars: Vec<ZiweiStarIR>,
    pub tam_khong_types: Vec<String>,
    pub tu_linh_present: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLuuNienSihuaIR {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub branch_index: usize,
    pub palace_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiNguyetHanEntryIR {
    pub lunar_month: usize,
    pub branch_index: usize,
    pub branch_vi: String,
    pub palace_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiThaiTueTuLinhIR {
    pub menh_in_thai_tue_tam_hop: bool,
    pub than_in_thai_tue_tam_hop: bool,
    pub menh_tam_hop_tu_linh_stars: Vec<String>,
    pub menh_tam_phuong_tu_linh_stars: Vec<String>,
    pub has_full_tu_linh_in_menh_tam_hop: bool,
    pub has_full_tu_linh_in_menh_tam_phuong: bool,
    pub is_thai_tue_tu_linh_way: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLuuNienIR {
    pub target_year: i32,
    pub year_stem_index: usize,
    pub year_branch_index: usize,
    pub year_can_chi_vi: String,
    pub nominal_age: i64,
    pub luu_nien_palace_branch: usize,
    pub tieu_han_palace_branch: usize,
    pub active_dai_han_palace_branch: Option<usize>,
    pub luu_dong_tinh_by_branch: Vec<Vec<String>>,
    pub luu_nien_sihua: Vec<ZiweiLuuNienSihuaIR>,
    pub nguyet_han: Vec<ZiweiNguyetHanEntryIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiChartIR {
    pub silo: ZiweiSilo,
    pub silo_name_vi: String,
    pub gender: Gender,
    pub yin_yang_label_vi: String,
    pub direction: i8,
    pub menh_branch: usize,
    pub than_branch: usize,
    pub menh_chu_star: String,
    pub than_chu_star: String,
    pub cuc_number: u8,
    pub cuc_name_vi: String,
    pub ban_menh_nap_am_vi: String,
    pub tu_vi_branch: usize,
    pub thien_phu_branch: usize,
    pub tuan_trung_branches: [usize; 2],
    pub triet_lo_branches: [usize; 2],
    pub palaces: Vec<ZiweiPalaceIR>,
    pub thai_tue_tam_hop_tu_linh: ZiweiThaiTueTuLinhIR,
    pub luu_nien: Option<ZiweiLuuNienIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkedStarDetailIR {
    pub star_name: String,
    pub branch_index: usize,
    pub palace_name: String,
    pub nam_phai_sihua: Option<SihuaTransform>,
    pub toan_thu_sihua: Option<SihuaTransform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmpiricalForkIR {
    pub has_sihua_fork: bool,
    pub forked_stars: Vec<ForkedStarDetailIR>,
    pub brightness_diff_count: usize,
    pub is_lunar_divergent_vn_cn: bool,
    pub is_boundary_ambiguous: bool,
    pub consensus_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziHiddenStemIR {
    pub stem_index: usize,
    pub stem_vi: String,
    pub element_vi: String,
    pub weight_bps: i64,
    pub ten_god: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziPillarDetailIR {
    pub position: BaziPillarPosition,
    pub pillar: PillarPair,
    pub stem_element_vi: String,
    pub branch_element_vi: String,
    pub stem_ten_god: String,
    pub hidden_stems: Vec<BaziHiddenStemIR>,
    pub nap_am_vi: String,
    pub nap_am_element_vi: String,
    pub trang_sinh_vi: String,
    pub tuan_khong_branches: [usize; 2],
    pub tuan_khong_vi: [String; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziDaiVanStartDetailIR {
    pub years: i64,
    pub months: i64,
    pub days: i64,
    pub hours: i64,
    pub start_solar_iso: String,
    pub start_solar_year: i32,
    pub nominal_start_age: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziDaiVanIR {
    pub index: usize,
    pub pillar: PillarPair,
    pub start_age: i64,
    pub end_age: i64,
    pub start_year: i32,
    pub end_year: i32,
    pub stem_ten_god: String,
    pub nap_am_vi: String,
    pub element_vi: String,
    pub truong_sinh_vi: String,
    pub tuan_khong_branches: [usize; 2],
    pub tuan_khong_vi: [String; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziDieuHauIR {
    pub primary_god_stem_indices: Vec<usize>,
    pub primary_god_stems_vi: Vec<String>,
    pub summary_vi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziPhuUcMethod {
    #[serde(rename = "THONG_QUAN")]
    ThongQuan,
    #[serde(rename = "PHU_UC")]
    PhuUc,
    #[serde(rename = "CAN_BANG_DIEU_TIET")]
    CanBangDieuTiet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziPhuUcDungThanIR {
    pub method: BaziPhuUcMethod,
    pub dung_than_element_vi: String,
    pub hy_than_element_vi: String,
    pub ky_than_elements_vi: Vec<String>,
    pub thieu_hanh_elements_vi: Vec<String>,
    pub summary_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziThanSatEntryIR {
    pub name_vi: String,
    pub pillar_positions: Vec<BaziPillarPosition>,
    pub branches_vi: Vec<String>,
    pub category: ThanSatCategory,
    pub meaning_vi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziStemInteractionKind {
    #[serde(rename = "NGU_HOP")]
    NguHop,
    #[serde(rename = "THIEN_CAN_XUNG")]
    ThienCanXung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziHoaStatus {
    #[serde(rename = "HOP_HOA")]
    HopHoa,
    #[serde(rename = "HOP_BAN")]
    HopBan,
    #[serde(rename = "TRANH_HOP")]
    TranhHop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziStemInteractionIR {
    pub kind: BaziStemInteractionKind,
    pub positions: Vec<String>,
    pub stems_vi: [String; 2],
    pub classical_name_vi: String,
    pub result_element_vi: Option<String>,
    pub hoa_status: Option<BaziHoaStatus>,
    pub is_adjacent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziBranchInteractionKind {
    #[serde(rename = "LUC_HOP")]
    LucHop,
    #[serde(rename = "LUC_XUNG")]
    LucXung,
    #[serde(rename = "TAM_HOP")]
    TamHop,
    #[serde(rename = "BAN_TAM_HOP")]
    BanTamHop,
    #[serde(rename = "TAM_HOI")]
    TamHoi,
    #[serde(rename = "TAM_HINH")]
    TamHinh,
    #[serde(rename = "LUC_HAI")]
    LucHai,
    #[serde(rename = "TUONG_PHA")]
    TuongPha,
}

impl BaziBranchInteractionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LucHop => "LUC_HOP",
            Self::LucXung => "LUC_XUNG",
            Self::TamHop => "TAM_HOP",
            Self::BanTamHop => "BAN_TAM_HOP",
            Self::TamHoi => "TAM_HOI",
            Self::TamHinh => "TAM_HINH",
            Self::LucHai => "LUC_HAI",
            Self::TuongPha => "TUONG_PHA",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziBranchInteractionIR {
    pub kind: BaziBranchInteractionKind,
    pub positions: Vec<String>,
    pub branches_vi: Vec<String>,
    pub result_element_vi: Option<String>,
    pub alt_element_vi: Option<String>,
    pub hoa_status: Option<BaziHoaStatus>,
    pub subtype: Option<String>,
    pub overridden_by_luc_hop: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziInteractionsIR {
    pub stem_interactions: Vec<BaziStemInteractionIR>,
    pub branch_interactions: Vec<BaziBranchInteractionIR>,
    pub summary_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziStrengthBreakdownIR {
    pub dac_lenh: bool,
    pub month_phase_vi: String,
    pub dac_dia: bool,
    pub rooted_positions: Vec<String>,
    pub dac_tro: bool,
    pub support_score_bps: i64,
    pub tiet_hao_khac_score_bps: i64,
    pub interaction_adjustment_bps: i64,
    pub effective_day_master_score_bps: i64,
    pub effective_strength_class: BaziStrengthClass,
    pub special_pattern: BaziSpecialPattern,
    pub special_pattern_label_vi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaziPriorityMode {
    #[serde(rename = "CONVERGENT")]
    Convergent,
    #[serde(rename = "DIEU_HAU_PRIMARY")]
    DieuHauPrimary,
    #[serde(rename = "PHU_UC_PRIMARY")]
    PhuUcPrimary,
    #[serde(rename = "TONG_CACH")]
    TongCach,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziDungThanSynthesisIR {
    pub priority_mode: BaziPriorityMode,
    pub dung_than_element_vi: String,
    pub hy_than_element_vi: String,
    pub nhan_than_element_vi: String,
    pub ky_than_elements_vi: Vec<String>,
    pub dieu_hau_primary_stems_vi: Vec<String>,
    pub thong_quan_element_vi: Option<String>,
    pub special_pattern: BaziSpecialPattern,
    pub benh_duoc_summary_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziLuuNguyetIR {
    pub index: usize,
    pub solar_term_start_vi: String,
    pub pillar: PillarPair,
    pub stem_element_vi: String,
    pub branch_element_vi: String,
    pub stem_ten_god: String,
    pub truong_sinh_vi: String,
    pub interactions: BaziInteractionsIR,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziLuuNienIR {
    pub target_year: i32,
    pub pillar: PillarPair,
    pub stem_element_vi: String,
    pub branch_element_vi: String,
    pub stem_ten_god: String,
    pub hidden_stems: Vec<BaziHiddenStemIR>,
    pub nap_am_vi: String,
    pub truong_sinh_vi: String,
    pub nominal_age: i64,
    pub active_dai_van_index: Option<usize>,
    pub active_dai_van_pillar: Option<PillarPair>,
    pub interactions: BaziInteractionsIR,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziChartIR {
    pub gender: Gender,
    pub direction: i8,
    pub day_master_stem_index: usize,
    pub day_master_stem_vi: String,
    pub day_master_element_vi: String,
    pub year_pillar: BaziPillarDetailIR,
    pub month_pillar: BaziPillarDetailIR,
    pub day_pillar: BaziPillarDetailIR,
    pub hour_pillar: BaziPillarDetailIR,
    pub day_master_score_bps: i64,
    pub strength_class: BaziStrengthClass,
    pub element_scores_bps: HashMap<String, i64>,
    pub seconds_to_target_jie: i64,
    pub dai_van_start_age_months: i64,
    pub dai_van_start_age_years: i64,
    pub dai_van_start_detail: BaziDaiVanStartDetailIR,
    pub dai_van: Vec<BaziDaiVanIR>,
    pub dieu_hau: BaziDieuHauIR,
    pub phu_uc_dung_than: BaziPhuUcDungThanIR,
    pub tai_yuan: PillarPair,
    pub ming_gong: PillarPair,
    pub than_sat: Vec<BaziThanSatEntryIR>,
    pub interactions: BaziInteractionsIR,
    pub strength_breakdown: BaziStrengthBreakdownIR,
    pub dung_than_synthesis: BaziDungThanSynthesisIR,
    pub luu_nien: Option<BaziLuuNienIR>,
    pub luu_nguyet: Vec<BaziLuuNguyetIR>,
    pub climate_audit_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoHexagramSummaryIR {
    pub bits_index: usize,
    #[serde(rename = "code6bit")]
    pub code_6bit: String,
    pub king_wen_number: u32,
    pub name_vi: String,
    pub upper_trigram: String,
    pub lower_trigram: String,
    pub house_name_vi: String,
    pub house_element_vi: String,
    pub generation_type: String,
    pub the_line: usize,
    pub ung_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoTuanKhongKind {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "CHAN_KHONG")]
    ChanKhong,
    #[serde(rename = "GIA_KHONG")]
    GiaKhong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoNguyetPhaStatus {
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "NGUYET_PHA_BROKEN")]
    NguyetPhaBroken,
    #[serde(rename = "NGUYET_PHA_RESCUED")]
    NguyetPhaRescued,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoDungThanSource {
    #[serde(rename = "HEXAGRAM_LINE")]
    HexagramLine,
    #[serde(rename = "PHUC_THAN")]
    PhucThan,
    #[serde(rename = "NHAT_NGUYET")]
    NhatNguyet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoStructuralMode {
    #[serde(rename = "LUC_HOP")]
    LucHop,
    #[serde(rename = "LUC_XUNG")]
    LucXung,
    #[serde(rename = "THUONG")]
    Thuong,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoLineIR {
    pub line_number: usize,
    pub raw_value: u8,
    pub is_yang: bool,
    pub is_moving: bool,
    pub is_the: bool,
    pub is_ung: bool,
    pub stem_index: usize,
    pub stem_vi: String,
    pub branch_index: usize,
    pub branch_vi: String,
    pub element_vi: String,
    pub relative_vi: String,
    pub beast_vi: String,
    pub is_tuan_khong: bool,
    pub is_nguyet_pha: bool,
    pub transformed_branch_index: Option<usize>,
    pub transformed_branch_vi: Option<String>,
    pub transformed_element_vi: Option<String>,
    pub transformed_relative_vi: Option<String>,
    pub season_strength: String,
    #[serde(rename = "monthStage4Vi")]
    pub month_stage4_vi: Option<String>,
    #[serde(rename = "dayStage4Vi")]
    pub day_stage4_vi: Option<String>,
    pub tuan_khong_kind: LiuyaoTuanKhongKind,
    pub nguyet_pha_status: LiuyaoNguyetPhaStatus,
    pub is_nhat_xung: bool,
    pub is_am_dong: bool,
    pub is_nhat_pha: bool,
    pub is_dong_tan: bool,
    pub transformation_tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoPhucThanStatus {
    #[serde(rename = "HUU_DUNG")]
    HuuDung,
    #[serde(rename = "VO_DUNG")]
    VoDung,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoPhucThanIR {
    pub line_number: usize,
    pub missing_relative_vi: String,
    pub stem_index: usize,
    pub branch_index: usize,
    pub branch_vi: String,
    pub element_vi: String,
    pub phi_than_branch_vi: String,
    pub phi_than_element_vi: String,
    pub phi_than_relative_vi: String,
    pub phi_sinh_phuc: bool,
    pub phi_khac_phuc: bool,
    pub phuc_khac_phi: bool,
    pub phi_blocks_phuc: bool,
    pub status: LiuyaoPhucThanStatus,
    pub reasons_vi: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoDungThanAnalysisIR {
    pub focus_relative: Option<LiuyaoFocusRelative>,
    pub effective_target_vi: LiuyaoFocusRelative,
    pub dung_than_source: LiuyaoDungThanSource,
    pub primary_dung_than_line: Option<usize>,
    pub dung_than_line_numbers: Vec<usize>,
    pub is_luong_hien: bool,
    pub dung_than_element_vi: String,
    pub nguyen_than_element_vi: String,
    pub ky_than_element_vi: String,
    pub cuu_than_element_vi: String,
    pub dung_than_relative_vi: String,
    pub nguyen_than_relative_vi: String,
    pub ky_than_relative_vi: String,
    pub cuu_than_relative_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoHexagramDiagnosticsIR {
    pub primary_structural_mode: LiuyaoStructuralMode,
    pub transformed_structural_mode: Option<LiuyaoStructuralMode>,
    pub is_phan_ngam: bool,
    pub is_phuc_ngam: bool,
    pub is_du_hon: bool,
    pub is_quy_hon: bool,
    pub summary_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiuyaoChartIR {
    pub method: LiuyaoCastMethod,
    pub line_values: Vec<u8>,
    pub primary_hexagram: LiuyaoHexagramSummaryIR,
    pub transformed_hexagram: LiuyaoHexagramSummaryIR,
    pub has_moving_lines: bool,
    pub moving_lines: Vec<usize>,
    pub month_branch_index: usize,
    pub nguyet_pha_branch: usize,
    pub nhat_than_branch: usize,
    pub tuan_khong_branches: [usize; 2],
    pub lines: Vec<LiuyaoLineIR>,
    pub phuc_than: Vec<LiuyaoPhucThanIR>,
    pub dung_than_analysis: LiuyaoDungThanAnalysisIR,
    pub hexagram_diagnostics: LiuyaoHexagramDiagnosticsIR,
}

#[derive(Debug, Clone)]
pub struct CompileChartInput<'a> {
    pub temporal: &'a NormalizedBirthTemporal,
    pub gender: Gender,
    pub target_year: Option<i32>,
    pub liuyao_lines: Option<&'a [u8]>,
    pub liuyao_focus_relative: Option<LiuyaoFocusRelative>,
    pub cast_mai_hoa: bool,
    pub include_bac_phai_phi_tinh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartIR {
    pub schema_version: String,
    pub gender: Gender,
    pub temporal: NormalizedBirthTemporal,
    pub ziwei_nam_phai: ZiweiChartIR,
    pub ziwei_toan_thu: ZiweiChartIR,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ziwei_bac_phai_phi_tinh: Option<ZiweiChartIR>,
    pub empirical_forks: EmpiricalForkIR,
    pub bazi: BaziChartIR,
    pub liuyao: Option<LiuyaoChartIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CastDivinationInput {
    pub now_ms: i64,
    pub location: Option<LocationQuery>,
    pub calendar_mode: Option<CalendarMode>,
    pub lines: Option<Vec<u8>>,
    pub focus_relative: Option<LiuyaoFocusRelative>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InquiryDivinationIR {
    pub now_ms: i64,
    #[serde(rename = "utc7IsoWallClock")]
    pub utc7_iso_wall_clock: String,
    pub inquiry_time_label_vi: String,
    pub inquiry_temporal: NormalizedBirthTemporal,
    pub liuyao: LiuyaoChartIR,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiSihuaPlacementIR {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub branch_index: usize,
    pub branch_vi: String,
    pub palace_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiDongHanEntryIR {
    pub nominal_age: i64,
    pub year: i32,
    pub branch_index: usize,
    pub branch_vi: String,
    pub palace_name: String,
    pub stem_index: usize,
    pub stem_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiDongHanIR {
    pub has_dong_han: bool,
    pub start_age: i64,
    pub end_age: i64,
    pub entries: Vec<ZiweiDongHanEntryIR>,
    pub is_target_year_in_dong_han: bool,
    pub active_entry: Option<ZiweiDongHanEntryIR>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiTuHoaEntryKind {
    #[serde(rename = "TU_HOA_BAN_CUNG")]
    TuHoaBanCung,
    #[serde(rename = "HOA_XUAT_DOI_CUNG")]
    HoaXuatDoiCung,
    #[serde(rename = "TU_HOA_HUONG_TAM")]
    TuHoaHuongTam,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiTuHoaEntryIR {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub kind: ZiweiTuHoaEntryKind,
    pub tu_hoa_direction: ZiweiTuHoaDirection,
    pub target_branch_index: usize,
    pub target_branch_vi: String,
    pub target_palace_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiCentripetalTuHoaEntryIR {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub kind: ZiweiTuHoaEntryKind,
    pub tu_hoa_direction: ZiweiTuHoaDirection,
    pub target_branch_index: usize,
    pub target_branch_vi: String,
    pub target_palace_name: String,
    pub source_branch_index: usize,
    pub source_branch_vi: String,
    pub source_palace_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPalaceTuHoaIR {
    pub branch_index: usize,
    pub branch_vi: String,
    pub stem_index: usize,
    pub stem_vi: String,
    pub palace_name: String,
    pub self_transforms: Vec<ZiweiTuHoaEntryIR>,
    pub opposite_outward_transforms: Vec<ZiweiTuHoaEntryIR>,
    pub centripetal_transforms: Vec<ZiweiCentripetalTuHoaEntryIR>,
    pub tu_hoa_class: ZiweiPalaceTuHoaClass,
    pub has_song_tu_hoa: bool,
    pub song_tu_hoa_kind: ZiweiSongTuHoaKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPhiTinhFlightIR {
    pub from_branch_index: usize,
    pub from_branch_vi: String,
    pub from_stem_index: usize,
    pub from_stem_vi: String,
    pub from_palace_name: String,
    pub transform: SihuaTransform,
    pub star_name: String,
    pub target_branch_index: usize,
    pub target_branch_vi: String,
    pub target_palace_name: String,
    pub opposite_branch_index: usize,
    pub opposite_branch_vi: String,
    pub opposite_palace_name: String,
    pub flow_relation: ZiweiFlowRelation,
    pub is_self_transform: bool,
    pub is_xung_menh: bool,
    pub is_xung_doi_cung: bool,
    pub is_nhap_menh: bool,
    pub is_nhap_kho: bool,
    pub nhap_kho_kind: ZiweiNhapKhoKind,
    pub is_kho_leaking: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZiweiIncomingRelation {
    #[serde(rename = "NHAP_CUNG")]
    NhapCung,
    #[serde(rename = "XUNG_CHIEU")]
    XungChieu,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiIncomingPhiTinhEntryIR {
    pub from_branch_index: usize,
    pub from_branch_vi: String,
    pub from_stem_index: usize,
    pub from_stem_vi: String,
    pub from_palace_name: String,
    pub transform: SihuaTransform,
    pub star_name: String,
    pub relation: ZiweiIncomingRelation,
    pub landing_branch_index: usize,
    pub landing_branch_vi: String,
    pub landing_palace_name: String,
    pub is_xung_menh: bool,
    pub is_xung_doi_cung: bool,
    pub is_nhap_kho: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPhiCungMatrixIR {
    pub outbound_by_branch: Vec<Vec<ZiweiPhiTinhFlightIR>>,
    pub inbound_by_branch: Vec<Vec<ZiweiIncomingPhiTinhEntryIR>>,
    #[serde(rename = "matrix12x12")]
    pub matrix_12x12: Vec<Vec<Vec<ZiweiPhiTinhFlightIR>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLaiNhanTheDungTargetIR {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub target_branch_index: usize,
    pub target_branch_vi: String,
    pub target_palace_name: String,
    pub target_palace_group: ZiweiPalaceGroup,
    pub opposite_branch_index: usize,
    pub opposite_palace_name: String,
    pub is_self_transform: bool,
    pub is_xung_menh: bool,
    pub is_xung_doi_cung: bool,
    pub is_nhap_kho: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLaiNhanTheDungIR {
    pub the_palace_name: String,
    pub the_palace_group: ZiweiPalaceGroup,
    pub the_role_vi: String,
    pub dung_targets: Vec<ZiweiLaiNhanTheDungTargetIR>,
    pub noi_cung_flight_count: usize,
    pub ngoai_cung_flight_count: usize,
    pub summary_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLaiNhanCungIR {
    pub stem_index: usize,
    pub stem_vi: String,
    pub primary_branch_index: usize,
    pub primary_branch_vi: String,
    pub primary_palace_name: String,
    pub all_matching_branches: Vec<usize>,
    pub palace_group: ZiweiPalaceGroup,
    pub flights: Vec<ZiweiPhiTinhFlightIR>,
    pub has_ly_tam_on_lai_nhan: bool,
    pub has_huong_tam_on_lai_nhan: bool,
    pub is_tu_hoa_on_lai_nhan: bool,
    pub tu_hoa_class: ZiweiPalaceTuHoaClass,
    pub the_dung: ZiweiLaiNhanTheDungIR,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLuuNguyetSihuaIR {
    pub lunar_month: usize,
    pub stem_index: usize,
    pub stem_vi: String,
    pub nguyet_han_branch_index: usize,
    pub nguyet_han_branch_vi: String,
    pub nguyet_han_palace_name: String,
    pub transforms: Vec<ZiweiSihuaPlacementIR>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DaiHanSourceKind {
    #[serde(rename = "DAI_HAN")]
    DaiHan,
    #[serde(rename = "DONG_HAN")]
    DongHan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiDaiHanSihuaIR {
    pub source_kind: DaiHanSourceKind,
    pub palace_branch_index: usize,
    pub palace_branch_vi: String,
    pub palace_name: String,
    pub stem_index: usize,
    pub stem_vi: String,
    pub start_age: i64,
    pub end_age: i64,
    pub transforms: Vec<ZiweiSihuaPlacementIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLuuNhatSihuaIR {
    pub stem_index: usize,
    pub stem_vi: String,
    pub transforms: Vec<ZiweiSihuaPlacementIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiLuuThoiSihuaIR {
    pub stem_index: usize,
    pub stem_vi: String,
    pub hour_branch: usize,
    pub hour_branch_vi: String,
    pub transforms: Vec<ZiweiSihuaPlacementIR>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiMultiLayerSihuaIR {
    pub silo: ZiweiSilo,
    pub geng_variant: GengSihuaVariant,
    pub nham_variant: NhamSihuaVariant,
    pub lai_nhan_cung: ZiweiLaiNhanCungIR,
    pub dong_han: ZiweiDongHanIR,
    pub ban_menh_sihua: Vec<ZiweiSihuaPlacementIR>,
    pub dai_han_sihua: Option<ZiweiDaiHanSihuaIR>,
    pub luu_nien_sihua: Vec<ZiweiSihuaPlacementIR>,
    pub luu_nguyet_sihua: Vec<ZiweiLuuNguyetSihuaIR>,
    pub luu_nhat_sihua: Option<ZiweiLuuNhatSihuaIR>,
    pub luu_thoi_sihua: Option<ZiweiLuuThoiSihuaIR>,
    pub tu_hoa_by_branch: Vec<ZiweiPalaceTuHoaIR>,
    pub incoming_phi_tinh_by_branch: Vec<Vec<ZiweiIncomingPhiTinhEntryIR>>,
    pub outbound_phi_tinh_by_branch: Vec<Vec<ZiweiPhiTinhFlightIR>>,
    #[serde(rename = "phiCungMatrix")]
    pub phi_cung_matrix: Vec<Vec<Vec<ZiweiPhiTinhFlightIR>>>,
}

#[derive(Debug, Clone, Default)]
pub struct MultiLayerSihuaOptions {
    pub geng_variant: Option<GengSihuaVariant>,
    pub nham_variant: Option<NhamSihuaVariant>,
    pub target_year: Option<i32>,
    pub inquiry_day_stem_index: Option<i64>,
    pub inquiry_hour_branch: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LuuNguyetOptions {
    #[serde(default)]
    pub is_leap_month: bool,
    #[serde(default)]
    pub lunar_day: Option<u32>,
    #[serde(default)]
    pub next_year_stem_index: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPatternConditionsIR {
    pub required: Vec<String>,
    pub bonus: Vec<String>,
    pub breaking: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiStructuredPatternIR {
    pub id: String,
    pub name_vi: String,
    pub hanzi_original: String,
    pub base_level: ZiweiPatternLevel,
    pub effective_level: ZiweiPatternLevel,
    pub is_broken: bool,
    pub palaces: Vec<String>,
    pub classical_source: String,
    pub conditions: ZiweiPatternConditionsIR,
    pub description_vi: String,
    pub advice_vi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DinhTapStatus {
    Verified,
    Disputed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DinhTapUnit {
    #[serde(rename = "DAI_HAN")]
    DaiHan,
    #[serde(rename = "LUU_NIEN")]
    LuuNien,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DinhTapPolarity {
    #[serde(rename = "CAT")]
    Cat,
    #[serde(rename = "HUNG")]
    Hung,
    #[serde(rename = "TRUNG")]
    Trung,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiDinhTapHitIR {
    pub id: String,
    pub no: u32,
    pub name_vi: String,
    pub hanzi_original: String,
    pub classical_note: String,
    pub status: DinhTapStatus,
    pub unit: DinhTapUnit,
    pub polarity: DinhTapPolarity,
    pub start_age: i64,
    pub end_age: i64,
    pub start_year: i32,
    pub end_year: i32,
    pub palace_branch: usize,
    pub palace_branch_vi: String,
    pub palace_name: String,
    pub detail_vi: String,
    pub advice_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiDinhTapReportIR {
    pub target_year: Option<i32>,
    pub target_age: Option<i64>,
    pub all_hits: Vec<ZiweiDinhTapHitIR>,
    pub active_hits: Vec<ZiweiDinhTapHitIR>,
}

pub type ZiweiPatternCatalogTuple = (String, String, ZiweiPatternLevel, String, String, String);
pub type ZiweiDinhTapCatalogTuple = (
    u32,
    String,
    String,
    String,
    DinhTapStatus,
    DinhTapPolarity,
    String,
    String,
);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZiweiPatternCatalogSpec {
    pub schema_version: String,
    pub patterns: HashMap<String, ZiweiPatternCatalogTuple>,
    pub dinh_tap: HashMap<String, ZiweiDinhTapCatalogTuple>,
    pub clauses: Option<Vec<String>>,
    pub star_refs: Option<Vec<String>>,
    pub pal_refs: Option<Vec<String>>,
    pub rule_blocks: Option<Vec<Vec<serde_json::Value>>>,
}
