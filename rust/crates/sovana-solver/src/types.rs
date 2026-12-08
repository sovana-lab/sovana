//! Typed IR, AST, and terminology specs matching `packages/solver/src/types.ts` and
//! `packages/solver/src/scoring.ts` bit-for-bit.

use serde::{Deserialize, Serialize};
use sovana_east::{BaziSpecialPattern, BaziStrengthClass, Gender, SihuaTransform, ZiweiSilo};
use sovana_geo_time::PillarPair;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuleSilo {
    #[serde(rename = "nam-phai")]
    NamPhai,
    #[serde(rename = "toan-thu")]
    ToanThu,
    #[serde(rename = "bac-phai-phi-tinh")]
    BacPhaiPhiTinh,
    #[serde(rename = "bazi")]
    Bazi,
    #[serde(rename = "liuyao")]
    Liuyao,
    #[serde(rename = "cross")]
    Cross,
}

impl RuleSilo {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NamPhai => "nam-phai",
            Self::ToanThu => "toan-thu",
            Self::BacPhaiPhiTinh => "bac-phai-phi-tinh",
            Self::Bazi => "bazi",
            Self::Liuyao => "liuyao",
            Self::Cross => "cross",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RulePolarity {
    #[serde(rename = "CAT")]
    Cat,
    #[serde(rename = "HUNG")]
    Hung,
    #[serde(rename = "TRUNG")]
    Trung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictKind {
    #[serde(rename = "CROSS_SILO")]
    CrossSilo,
    #[serde(rename = "INTRA_SILO_PARACONSISTENT")]
    IntraSiloParaconsistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoTheUngRelation {
    #[serde(rename = "UNG_SINH_THE")]
    UngSinhThe,
    #[serde(rename = "THE_SINH_UNG")]
    TheSinhUng,
    #[serde(rename = "UNG_KHAC_THE")]
    UngKhacThe,
    #[serde(rename = "THE_KHAC_UNG")]
    TheKhacUng,
    #[serde(rename = "TY_HOA")]
    TyHoa,
}

impl LiuyaoTheUngRelation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UngSinhThe => "UNG_SINH_THE",
            Self::TheSinhUng => "THE_SINH_UNG",
            Self::UngKhacThe => "UNG_KHAC_THE",
            Self::TheKhacUng => "THE_KHAC_UNG",
            Self::TyHoa => "TY_HOA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiuyaoStateFlag {
    #[serde(rename = "theTuanKhong")]
    TheTuanKhong,
    #[serde(rename = "theNguyetPha")]
    TheNguyetPha,
    #[serde(rename = "ungTuanKhong")]
    UngTuanKhong,
    #[serde(rename = "ungNguyetPha")]
    UngNguyetPha,
    #[serde(rename = "theDong")]
    TheDong,
    #[serde(rename = "ungDong")]
    UngDong,
    #[serde(rename = "hoaTienThan")]
    HoaTienThan,
    #[serde(rename = "hoaThoaiThan")]
    HoaThoaiThan,
    #[serde(rename = "hoaHoiDauSinh")]
    HoaHoiDauSinh,
    #[serde(rename = "hoaHoiDauKhac")]
    HoaHoiDauKhac,
    #[serde(rename = "theVuongTuong")]
    TheVuongTuong,
    #[serde(rename = "theHuuTu")]
    TheHuuTu,
    #[serde(rename = "hasPhucThan")]
    HasPhucThan,
    #[serde(rename = "phiSinhPhuc")]
    PhiSinhPhuc,
    #[serde(rename = "phiKhacPhuc")]
    PhiKhacPhuc,
    #[serde(rename = "phiLamKhongPha")]
    PhiLamKhongPha,
    #[serde(rename = "theAmDong")]
    TheAmDong,
}

impl LiuyaoStateFlag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TheTuanKhong => "theTuanKhong",
            Self::TheNguyetPha => "theNguyetPha",
            Self::UngTuanKhong => "ungTuanKhong",
            Self::UngNguyetPha => "ungNguyetPha",
            Self::TheDong => "theDong",
            Self::UngDong => "ungDong",
            Self::HoaTienThan => "hoaTienThan",
            Self::HoaThoaiThan => "hoaThoaiThan",
            Self::HoaHoiDauSinh => "hoaHoiDauSinh",
            Self::HoaHoiDauKhac => "hoaHoiDauKhac",
            Self::TheVuongTuong => "theVuongTuong",
            Self::TheHuuTu => "theHuuTu",
            Self::HasPhucThan => "hasPhucThan",
            Self::PhiSinhPhuc => "phiSinhPhuc",
            Self::PhiKhacPhuc => "phiKhacPhuc",
            Self::PhiLamKhongPha => "phiLamKhongPha",
            Self::TheAmDong => "theAmDong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PalaceFlag {
    #[serde(rename = "tuanTrung")]
    TuanTrung,
    #[serde(rename = "trietLo")]
    TrietLo,
}

impl PalaceFlag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TuanTrung => "tuanTrung",
            Self::TrietLo => "trietLo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThaiTueTuLinhScope {
    #[serde(rename = "tam_hop")]
    TamHop,
    #[serde(rename = "tam_phuong")]
    TamPhuong,
}

impl ThaiTueTuLinhScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TamHop => "tam_hop",
            Self::TamPhuong => "tam_phuong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FlySihuaMode {
    #[default]
    #[serde(rename = "NHAP_CUNG")]
    NhapCung,
    #[serde(rename = "XUNG_CHIEU")]
    XungChieu,
    #[serde(rename = "ANY")]
    Any,
}

impl FlySihuaMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NhapCung => "NHAP_CUNG",
            Self::XungChieu => "XUNG_CHIEU",
            Self::Any => "ANY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TuHoaDirectionFilter {
    #[serde(rename = "LY_TAM")]
    LyTam,
    #[serde(rename = "HUONG_TAM")]
    HuongTam,
    #[serde(rename = "SONG_TU_HOA")]
    SongTuHoa,
    #[default]
    #[serde(rename = "ANY")]
    Any,
}

impl TuHoaDirectionFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LyTam => "LY_TAM",
            Self::HuongTam => "HUONG_TAM",
            Self::SongTuHoa => "SONG_TU_HOA",
            Self::Any => "ANY",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ConditionAST {
    #[serde(rename = "star_in_palace", rename_all = "camelCase")]
    StarInPalace {
        star: String,
        palace: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "star_in_tam_phuong", rename_all = "camelCase")]
    StarInTamPhuong {
        star: String,
        palace: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "star_brightness_in", rename_all = "camelCase")]
    StarBrightnessIn {
        star: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        palace: Option<String>,
        levels: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "sihua_in_palace", rename_all = "camelCase")]
    SihuaInPalace {
        transform: String,
        palace: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_has_flag", rename_all = "camelCase")]
    PalaceHasFlag {
        palace: String,
        flag: PalaceFlag,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_branch_in", rename_all = "camelCase")]
    PalaceBranchIn {
        palace: String,
        branches: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "star_in_relative_palace", rename_all = "camelCase")]
    StarInRelativePalace {
        star: String,
        palace: String,
        relation: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_major_count", rename_all = "camelCase")]
    PalaceMajorCount {
        palace: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exact: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_star_count_in", rename_all = "camelCase")]
    PalaceStarCountIn {
        palace: String,
        stars: Vec<String>,
        min: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "star_co_located", rename_all = "camelCase")]
    StarCoLocated {
        stars: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        palace: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "vo_chinh_dieu", rename_all = "camelCase")]
    VoChinhDieu {
        palace: String,
        value: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "tam_khong_in_tam_phuong", rename_all = "camelCase")]
    TamKhongInTamPhuong {
        palace: String,
        min_count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "thai_tue_tu_linh", rename_all = "camelCase")]
    ThaiTueTuLinh {
        scope: ThaiTueTuLinhScope,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_flies_sihua_to", rename_all = "camelCase")]
    PalaceFliesSihuaTo {
        from_palace: String,
        to_palace: String,
        transform: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<FlySihuaMode>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "palace_has_tu_hoa", rename_all = "camelCase")]
    PalaceHasTuHoa {
        palace: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direction: Option<TuHoaDirectionFilter>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transform: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "lai_nhan_cung_in", rename_all = "camelCase")]
    LaiNhanCungIn {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        palaces: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        palace_group: Option<sovana_east::ZiweiPalaceGroup>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo: Option<ZiweiSilo>,
    },
    #[serde(rename = "year_stem_in", rename_all = "camelCase")]
    YearStemIn { stems: Vec<usize> },
    #[serde(rename = "bazi_strength_is", rename_all = "camelCase")]
    BaziStrengthIs { value: BaziStrengthClass },
    #[serde(rename = "day_stem_in", rename_all = "camelCase")]
    DayStemIn { stems: Vec<usize> },
    #[serde(rename = "month_branch_in", rename_all = "camelCase")]
    MonthBranchIn { branches: Vec<usize> },
    #[serde(rename = "bazi_has_ten_god", rename_all = "camelCase")]
    BaziHasTenGod { ten_god: String },
    #[serde(rename = "liuyao_has_moving", rename_all = "camelCase")]
    LiuyaoHasMoving { value: bool },
    #[serde(rename = "liuyao_the_ung_relation", rename_all = "camelCase")]
    LiuyaoTheUngRelation { relation: LiuyaoTheUngRelation },
    #[serde(rename = "liuyao_state_flag", rename_all = "camelCase")]
    LiuyaoStateFlag { flag: LiuyaoStateFlag },
    #[serde(rename = "bazi_has_interaction", rename_all = "camelCase")]
    BaziHasInteraction {
        #[serde(default)]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hoa_status: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result_element_vi: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtype: Option<String>,
    },
    #[serde(rename = "bazi_dung_than_is", rename_all = "camelCase")]
    BaziDungThanIs {
        element_vi: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<String>,
    },
    #[serde(rename = "bazi_special_pattern_is", rename_all = "camelCase")]
    BaziSpecialPatternIs {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pattern: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
    },
    #[serde(rename = "bazi_luu_nien_interaction", rename_all = "camelCase")]
    BaziLuuNienInteraction {
        #[serde(default)]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hoa_status: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        result_element_vi: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtype: Option<String>,
    },
    #[serde(rename = "liuyao_line_diagnostic", rename_all = "camelCase")]
    LiuyaoLineDiagnostic { target: String, diagnostic: String },
    #[serde(rename = "liuyao_dung_than_status", rename_all = "camelCase")]
    LiuyaoDungThanStatus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        is_luong_hien: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phuc_status: Option<String>,
    },
    #[serde(rename = "liuyao_hexagram_flag", rename_all = "camelCase")]
    LiuyaoHexagramFlag { flag: String },
    #[serde(rename = "derived_node", rename_all = "camelCase")]
    DerivedNode { node_id: String },
    #[serde(rename = "and", rename_all = "camelCase")]
    And { args: Vec<ConditionAST> },
    #[serde(rename = "or", rename_all = "camelCase")]
    Or { args: Vec<ConditionAST> },
    #[serde(rename = "not", rename_all = "camelCase")]
    Not { arg: Box<ConditionAST> },
}

impl ConditionAST {
    pub fn op_name(&self) -> &'static str {
        match self {
            Self::StarInPalace { .. } => "star_in_palace",
            Self::StarInTamPhuong { .. } => "star_in_tam_phuong",
            Self::StarBrightnessIn { .. } => "star_brightness_in",
            Self::SihuaInPalace { .. } => "sihua_in_palace",
            Self::PalaceHasFlag { .. } => "palace_has_flag",
            Self::PalaceBranchIn { .. } => "palace_branch_in",
            Self::StarInRelativePalace { .. } => "star_in_relative_palace",
            Self::PalaceMajorCount { .. } => "palace_major_count",
            Self::PalaceStarCountIn { .. } => "palace_star_count_in",
            Self::StarCoLocated { .. } => "star_co_located",
            Self::VoChinhDieu { .. } => "vo_chinh_dieu",
            Self::TamKhongInTamPhuong { .. } => "tam_khong_in_tam_phuong",
            Self::ThaiTueTuLinh { .. } => "thai_tue_tu_linh",
            Self::PalaceFliesSihuaTo { .. } => "palace_flies_sihua_to",
            Self::PalaceHasTuHoa { .. } => "palace_has_tu_hoa",
            Self::LaiNhanCungIn { .. } => "lai_nhan_cung_in",
            Self::YearStemIn { .. } => "year_stem_in",
            Self::BaziStrengthIs { .. } => "bazi_strength_is",
            Self::DayStemIn { .. } => "day_stem_in",
            Self::MonthBranchIn { .. } => "month_branch_in",
            Self::BaziHasTenGod { .. } => "bazi_has_ten_god",
            Self::LiuyaoHasMoving { .. } => "liuyao_has_moving",
            Self::LiuyaoTheUngRelation { .. } => "liuyao_the_ung_relation",
            Self::LiuyaoStateFlag { .. } => "liuyao_state_flag",
            Self::BaziHasInteraction { .. } => "bazi_has_interaction",
            Self::BaziDungThanIs { .. } => "bazi_dung_than_is",
            Self::BaziSpecialPatternIs { .. } => "bazi_special_pattern_is",
            Self::BaziLuuNienInteraction { .. } => "bazi_luu_nien_interaction",
            Self::LiuyaoLineDiagnostic { .. } => "liuyao_line_diagnostic",
            Self::LiuyaoDungThanStatus { .. } => "liuyao_dung_than_status",
            Self::LiuyaoHexagramFlag { .. } => "liuyao_hexagram_flag",
            Self::DerivedNode { .. } => "derived_node",
            Self::And { .. } => "and",
            Self::Or { .. } => "or",
            Self::Not { .. } => "not",
        }
    }

    pub fn explicit_silo(&self) -> Option<ZiweiSilo> {
        match self {
            Self::StarInPalace { silo, .. }
            | Self::StarInTamPhuong { silo, .. }
            | Self::StarBrightnessIn { silo, .. }
            | Self::SihuaInPalace { silo, .. }
            | Self::PalaceHasFlag { silo, .. }
            | Self::PalaceBranchIn { silo, .. }
            | Self::StarInRelativePalace { silo, .. }
            | Self::PalaceMajorCount { silo, .. }
            | Self::PalaceStarCountIn { silo, .. }
            | Self::StarCoLocated { silo, .. }
            | Self::VoChinhDieu { silo, .. }
            | Self::TamKhongInTamPhuong { silo, .. }
            | Self::ThaiTueTuLinh { silo, .. }
            | Self::PalaceFliesSihuaTo { silo, .. }
            | Self::PalaceHasTuHoa { silo, .. }
            | Self::LaiNhanCungIn { silo, .. } => *silo,
            _ => None,
        }
    }
}

pub fn special_pattern_as_str(p: BaziSpecialPattern) -> &'static str {
    match p {
        BaziSpecialPattern::None => "NONE",
        BaziSpecialPattern::TongTai => "TONG_TAI",
        BaziSpecialPattern::TongSat => "TONG_SAT",
        BaziSpecialPattern::TongNhi => "TONG_NHI",
        BaziSpecialPattern::TongVuong => "TONG_VUONG",
        BaziSpecialPattern::ChuyenVuong => "CHUYEN_VUONG",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleIR {
    pub id: String,
    pub silo: RuleSilo,
    pub stratum: i64,
    pub domain: String,
    pub polarity: RulePolarity,
    pub when: ConditionAST,
    pub claim_vi: String,
    pub classical_source: String,
    #[serde(default)]
    pub actionable_advice_vi: Option<String>,
    #[serde(default)]
    pub career_category: Option<String>,
    #[serde(default)]
    pub career_categories: Option<Vec<String>>,
    #[serde(default)]
    pub setting: Option<String>,
    #[serde(default)]
    pub settings: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsomorphicContextFilter {
    #[serde(default)]
    pub career_category: Option<String>,
    #[serde(default)]
    pub setting: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextFilterEcho {
    pub career_category: Option<String>,
    pub setting: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceNode {
    pub node_id: String,
    pub silo: RuleSilo,
    pub stratum: i64,
    pub proof_depth: i64,
    pub domain: String,
    pub polarity: RulePolarity,
    pub claim_vi: String,
    pub actionable_advice_vi: Option<String>,
    pub classical_source: String,
    pub parent_node_ids: Vec<String>,
    pub matched_facts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParaconsistentConflict {
    pub conflict_id: String,
    pub domain: String,
    pub kind: ConflictKind,
    pub positive_node_ids: Vec<String>,
    pub negative_node_ids: Vec<String>,
    pub resolution_hint_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolverReportIR {
    pub schema_version: String,
    pub total_rules_evaluated: usize,
    pub strata_evaluated: Vec<i64>,
    pub context_filter: Option<ContextFilterEcho>,
    pub nodes: Vec<ProvenanceNode>,
    pub conflicts: Vec<ParaconsistentConflict>,
}

// ---------- Rectification ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RectificationCategory {
    #[serde(rename = "RETRODICTIVE_TIMELINE")]
    RetrodictiveTimeline,
    #[serde(rename = "SOMATIC_MEDICAL")]
    SomaticMedical,
    #[serde(rename = "KINSHIP_TOPOLOGY")]
    KinshipTopology,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RectificationStatus {
    #[serde(rename = "ACTIVE")]
    Active,
    #[serde(rename = "LOCKED")]
    Locked,
    #[serde(rename = "INVARIANT_INTERSECTION")]
    InvariantIntersection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BirthTimeCertaintyMode {
    #[serde(rename = "EXACT_TIME")]
    ExactTime,
    #[serde(rename = "TIME_WINDOW")]
    TimeWindow,
    #[default]
    #[serde(rename = "UNKNOWN")]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BirthTimeWindow {
    #[serde(rename = "SANG")]
    Sang,
    #[serde(rename = "TRUA")]
    Trua,
    #[serde(rename = "CHIEU")]
    Chieu,
    #[serde(rename = "TOI")]
    Toi,
    #[serde(rename = "DEM")]
    Dem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenhBranchGroup {
    #[serde(rename = "TU_CHINH")]
    TuChinh,
    #[serde(rename = "TU_MO")]
    TuMo,
    #[serde(rename = "TU_SINH")]
    TuSinh,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ChartPredicate {
    #[serde(rename = "always")]
    Always,
    #[serde(rename = "otherwise")]
    Otherwise,
    #[serde(rename = "shichen_in", rename_all = "camelCase")]
    ShichenIn { branches: Vec<usize> },
    #[serde(rename = "menh_vo_chinh_dieu", rename_all = "camelCase")]
    MenhVoChinhDieu { expected: bool },
    #[serde(rename = "menh_branch_parity", rename_all = "camelCase")]
    MenhBranchParity { parity: u8 },
    #[serde(rename = "menh_branch_group", rename_all = "camelCase")]
    MenhBranchGroup { group: MenhBranchGroup },
    #[serde(rename = "cuc_in", rename_all = "camelCase")]
    CucIn { cuc_numbers: Vec<u8> },
    #[serde(rename = "than_palace_in", rename_all = "camelCase")]
    ThanPalaceIn { palaces: Vec<String> },
    #[serde(rename = "palace_has_any_star", rename_all = "camelCase")]
    PalaceHasAnyStar { palace: String, stars: Vec<String> },
    #[serde(rename = "palace_has_sihua", rename_all = "camelCase")]
    PalaceHasSihua {
        palace: String,
        transforms: Vec<SihuaTransform>,
    },
    #[serde(rename = "palace_has_tuan_triet", rename_all = "camelCase")]
    PalaceHasTuanTriet { palace: String },
    #[serde(rename = "and", rename_all = "camelCase")]
    And { args: Vec<ChartPredicate> },
    #[serde(rename = "or", rename_all = "camelCase")]
    Or { args: Vec<ChartPredicate> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationOption {
    pub id: String,
    pub label_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LikelihoodRow {
    Array(Vec<f64>),
    Map(BTreeMap<String, f64>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LikelihoodMatrixInput {
    Rows(Vec<Vec<f64>>),
    ByOption(BTreeMap<String, LikelihoodRow>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationQuestion {
    pub id: String,
    pub category: RectificationCategory,
    #[serde(default)]
    pub age_cohort: Option<String>,
    #[serde(default)]
    pub min_age: Option<f64>,
    #[serde(default)]
    pub max_age: Option<f64>,
    pub prompt_vi: String,
    pub options: Vec<RectificationOption>,
    pub likelihood_matrix_micro: LikelihoodMatrixInput,
    #[serde(default)]
    pub chart_predicates: Option<BTreeMap<String, ChartPredicate>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartRectificationFeatures {
    pub shichen_branch: usize,
    pub shichen_branch_vi: String,
    pub menh_branch: usize,
    pub than_branch: usize,
    pub than_palace_name: String,
    pub cuc_number: u8,
    pub menh_vo_chinh_dieu: bool,
    pub menh_parity: u8,
    pub menh_major_stars: Vec<String>,
    pub palace_signature_tags: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationCandidate {
    pub shichen_branch: usize,
    pub shichen_branch_vi: String,
    pub prob_micro: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationAnswerRecord {
    pub question_id: String,
    pub option_id: String,
    pub entropy_before_millibits: i64,
    pub entropy_after_millibits: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationState {
    pub schema_version: String,
    pub status: RectificationStatus,
    pub candidates: Vec<RectificationCandidate>,
    pub entropy_millibits: i64,
    pub asked_question_ids: Vec<String>,
    pub answers: Vec<RectificationAnswerRecord>,
    pub max_questions: usize,
    pub user_age: Option<f64>,
    pub locked_shichen_branch: Option<usize>,
    pub top1_prob_micro: i64,
    pub top2_prob_micro: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectificationSession {
    pub state: RectificationState,
    pub compiled_bank: Vec<RectificationQuestion>,
    pub chart_features: Vec<ChartRectificationFeatures>,
}

#[derive(Debug, Clone, Default)]
pub struct CreateRectificationSessionOptions<'a> {
    pub mode: Option<BirthTimeCertaintyMode>,
    pub birth_time_window: Option<BirthTimeWindow>,
    pub ambiguous_branches: Option<&'a [i64]>,
    pub center_branch: Option<i64>,
    pub max_questions: Option<usize>,
    pub user_age: Option<f64>,
    pub question_bank: Option<&'a [RectificationQuestion]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PriorWeightsInput {
    Array(Vec<f64>),
    Map(HashMap<usize, f64>),
}

#[derive(Debug, Clone, Default)]
pub struct InitRectificationOptions {
    pub candidate_branches: Option<Vec<i64>>,
    pub prior_weights: Option<PriorWeightsInput>,
    pub max_questions: Option<usize>,
    pub user_age: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionSelectionResult {
    pub question: RectificationQuestion,
    pub question_id: String,
    pub current_entropy_millibits: i64,
    pub expected_posterior_entropy_millibits: i64,
    pub expected_info_gain_millibits: i64,
}

#[derive(Debug, Clone)]
pub struct WeightedCandidateReport {
    pub report: SolverReportIR,
    pub prob_micro: i64,
    pub shichen_branch: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvariantBaziPillars {
    pub year_pillar: PillarPair,
    pub month_pillar: PillarPair,
    pub day_pillar: PillarPair,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvariantIntersectionReport {
    pub schema_version: String,
    pub mode: String,
    pub surviving_candidate_count: usize,
    pub surviving_branches: Vec<usize>,
    pub invariant_nodes: Vec<ProvenanceNode>,
    pub invariant_claims_vi: Vec<String>,
    pub invariant_bazi_pillars: InvariantBaziPillars,
}

// ---------- Hợp Bàn ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanMode {
    #[serde(rename = "HON_NHAN")]
    HonNhan,
    #[serde(rename = "HOP_TAC")]
    HopTac,
    #[serde(rename = "CHA_ME_CON_CAI")]
    ChaMeConCai,
}

impl HopBanMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HonNhan => "HON_NHAN",
            Self::HopTac => "HOP_TAC",
            Self::ChaMeConCai => "CHA_ME_CON_CAI",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanBondType {
    #[serde(rename = "SONG_LOC_GIAO_DUYEN")]
    SongLocGiaoDuyen,
    #[serde(rename = "KHOA_LOC_TUONG_TRO")]
    KhoaLocTuongTro,
    #[serde(rename = "QUYEN_LOC_BO_KHUYET")]
    QuyenLocBoKhuyet,
    #[serde(rename = "NGHICH_DUYEN_CAN_TU")]
    NghichDuyenCanTu,
    #[serde(rename = "BINH_HOA_DONG_HANH")]
    BinhHoaDongHanh,
}

impl HopBanBondType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SongLocGiaoDuyen => "SONG_LOC_GIAO_DUYEN",
            Self::KhoaLocTuongTro => "KHOA_LOC_TUONG_TRO",
            Self::QuyenLocBoKhuyet => "QUYEN_LOC_BO_KHUYET",
            Self::NghichDuyenCanTu => "NGHICH_DUYEN_CAN_TU",
            Self::BinhHoaDongHanh => "BINH_HOA_DONG_HANH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanDirection {
    #[serde(rename = "A_TO_B")]
    AToB,
    #[serde(rename = "B_TO_A")]
    BToA,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanImpact {
    #[serde(rename = "CAT")]
    Cat,
    #[serde(rename = "TRUNG")]
    Trung,
    #[serde(rename = "CANH_BAO")]
    CanhBao,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanPillarId {
    #[serde(rename = "cot_cach_menh_phuc")]
    CotCachMenhPhuc,
    #[serde(rename = "doi_chieu_cung_chuyen_trach")]
    DoiChieuCungChuyenTrach,
    #[serde(rename = "phi_hoa_tuong_tac_cheo")]
    PhiHoaTuongTacCheo,
    #[serde(rename = "bo_khuyet_bat_tu_ngu_hanh")]
    BoKhuyetBatTuNguHanh,
    #[serde(rename = "dong_pha_dai_han_luu_nien")]
    DongPhaDaiHanLuuNien,
}

impl HopBanPillarId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CotCachMenhPhuc => "cot_cach_menh_phuc",
            Self::DoiChieuCungChuyenTrach => "doi_chieu_cung_chuyen_trach",
            Self::PhiHoaTuongTacCheo => "phi_hoa_tuong_tac_cheo",
            Self::BoKhuyetBatTuNguHanh => "bo_khuyet_bat_tu_ngu_hanh",
            Self::DongPhaDaiHanLuuNien => "dong_pha_dai_han_luu_nien",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HopBanArchetypeId {
    #[serde(rename = "TU_PHU_VU_TUONG")]
    TuPhuVuTuong,
    #[serde(rename = "CO_NGUYET_DONG_LUONG")]
    CoNguyetDongLuong,
    #[serde(rename = "SAT_PHA_THAM")]
    SatPhaTham,
    #[serde(rename = "CU_NHAT")]
    CuNhat,
    #[serde(rename = "HON_HOP")]
    HonHop,
}

impl HopBanArchetypeId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TuPhuVuTuong => "TU_PHU_VU_TUONG",
            Self::CoNguyetDongLuong => "CO_NGUYET_DONG_LUONG",
            Self::SatPhaTham => "SAT_PHA_THAM",
            Self::CuNhat => "CU_NHAT",
            Self::HonHop => "HON_HOP",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanCrossPhiHoaFlightIR {
    pub direction: HopBanDirection,
    pub from_person_label: String,
    pub to_person_label: String,
    pub stem_index: usize,
    pub stem_vi: String,
    pub transform: SihuaTransform,
    pub star_name: String,
    pub target_branch_index: usize,
    pub target_branch_vi: String,
    pub target_palace_name: String,
    pub impact: HopBanImpact,
    pub note_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanPillarScoreIR {
    pub id: HopBanPillarId,
    pub title_vi: String,
    pub score: i64,
    pub max_score: i64,
    pub verdict_vi: String,
    pub highlights_vi: Vec<String>,
    pub cautions_vi: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanModeEvaluationIR {
    pub mode: HopBanMode,
    pub mode_label_vi: String,
    pub total_score: i64,
    pub star_rating: u8,
    pub rating_label_vi: String,
    pub bond_type: HopBanBondType,
    pub bond_type_label_vi: String,
    pub headline_vi: String,
    pub pillars: Vec<HopBanPillarScoreIR>,
    pub strengths_vi: Vec<String>,
    pub friction_points_vi: Vec<String>,
    pub actionable_advice_vi: Vec<String>,
    pub best_timing_hint_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanPersonSummaryIR {
    pub label: String,
    pub gender: Gender,
    pub lunar_year_can_chi_vi: String,
    pub cuc_name_vi: String,
    pub nap_am_vi: String,
    pub archetype_id: HopBanArchetypeId,
    pub archetype_label_vi: String,
    pub menh_branch_vi: String,
    pub menh_major_stars: Vec<String>,
    pub phu_the_major_stars: Vec<String>,
    pub phuc_duc_major_stars: Vec<String>,
    pub quan_loc_major_stars: Vec<String>,
    pub tai_bach_major_stars: Vec<String>,
    pub phu_mau_major_stars: Vec<String>,
    pub tu_tuc_major_stars: Vec<String>,
    pub day_master_vi: String,
    pub day_master_element_vi: String,
    pub dung_than_element_vi: String,
    pub hy_than_element_vi: String,
    pub active_dai_han_range: String,
    pub active_dai_han_palace_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct HopBanOptions<'a> {
    pub silo: Option<ZiweiSilo>,
    pub target_year: Option<i32>,
    pub label_a: Option<&'a str>,
    pub label_b: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanReportIR {
    pub schema_version: String,
    pub silo: ZiweiSilo,
    pub target_year: i32,
    #[serde(rename = "personA")]
    pub person_a: HopBanPersonSummaryIR,
    #[serde(rename = "personB")]
    pub person_b: HopBanPersonSummaryIR,
    pub cross_phi_hoa_flights: Vec<HopBanCrossPhiHoaFlightIR>,
    pub hon_nhan: HopBanModeEvaluationIR,
    pub hop_tac: HopBanModeEvaluationIR,
    pub cha_me_con_cai: HopBanModeEvaluationIR,
}

// ---------- Expert Palace Scoring ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpertScoreTierVi {
    #[serde(rename = "Đại Cát")]
    DaiCat,
    #[serde(rename = "Thuận Lợi")]
    ThuanLoi,
    #[serde(rename = "Trung Hòa")]
    TrungHoa,
    #[serde(rename = "Cần Lưu Tâm")]
    CanLuuTam,
    #[serde(rename = "Báo Động")]
    BaoDong,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertPalaceScore {
    pub branch_index: usize,
    pub branch_vi: String,
    pub palace_name: String,
    pub score: i64,
    pub tier_vi: ExpertScoreTierVi,
    pub annual_year: Option<i32>,
    pub annual_delta: i64,
    pub annual_score: i64,
    pub is_vo_chinh_dieu: bool,
    pub effective_major_stars: Vec<String>,
    pub cat_stars: Vec<String>,
    pub sat_stars: Vec<String>,
    pub external_supports: Vec<String>,
    pub external_pressures: Vec<String>,
    pub tuan_triet_flags: Vec<String>,
    pub summary_vi: String,
}

// ---------- Terminology Specs ----------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DagMessagesSpec {
    #[serde(default)]
    pub cross_nam_phai_toan_thu: Option<String>,
    #[serde(default)]
    pub cross_generic: Option<String>,
    #[serde(default)]
    pub intra_silo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HopBanCatalogSpec {
    pub ratings: Vec<(i64, u8, String)>,
    pub archetypes: HashMap<String, String>,
    pub bond_types: HashMap<String, String>,
    pub mode_labels: HashMap<String, String>,
    pub pillar_meta: HashMap<String, Vec<String>>,
    pub templates: Vec<String>,
}

impl Default for HopBanCatalogSpec {
    fn default() -> Self {
        Self {
            ratings: vec![
                (82, 5, "5/5".to_string()),
                (70, 4, "4/5".to_string()),
                (56, 3, "3/5".to_string()),
                (42, 2, "2/5".to_string()),
                (0, 1, "1/5".to_string()),
            ],
            archetypes: HashMap::from([
                ("SAT_PHA_THAM".to_string(), "Sát Phá Tham".to_string()),
                ("TU_PHU_VU_TUONG".to_string(), "Tử Phủ Vũ Tướng".to_string()),
                (
                    "CO_NGUYET_DONG_LUONG".to_string(),
                    "Cơ Nguyệt Đồng Lương".to_string(),
                ),
                ("CU_NHAT".to_string(), "Cự Nhật".to_string()),
                ("HON_HOP".to_string(), "Hỗn Hợp".to_string()),
            ]),
            bond_types: HashMap::from([
                (
                    "BINH_HOA_DONG_HANH".to_string(),
                    "BINH_HOA_DONG_HANH".to_string(),
                ),
                (
                    "NGHICH_DUYEN_CAN_TU".to_string(),
                    "NGHICH_DUYEN_CAN_TU".to_string(),
                ),
                (
                    "SONG_LOC_GIAO_DUYEN".to_string(),
                    "SONG_LOC_GIAO_DUYEN".to_string(),
                ),
                (
                    "KHOA_LOC_TUONG_TRO".to_string(),
                    "KHOA_LOC_TUONG_TRO".to_string(),
                ),
                (
                    "QUYEN_LOC_BO_KHUYET".to_string(),
                    "QUYEN_LOC_BO_KHUYET".to_string(),
                ),
            ]),
            mode_labels: HashMap::from([
                ("HON_NHAN".to_string(), "HON_NHAN".to_string()),
                ("HOP_TAC".to_string(), "HOP_TAC".to_string()),
                ("CHA_ME_CON_CAI".to_string(), "CHA_ME_CON_CAI".to_string()),
            ]),
            pillar_meta: HashMap::new(),
            templates: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolverTerminologySpec {
    #[serde(default)]
    pub dag_messages: Option<DagMessagesSpec>,
    #[serde(default)]
    pub hop_ban_catalog: Option<HopBanCatalogSpec>,
}
