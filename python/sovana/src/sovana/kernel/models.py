"""Pydantic v2 IR models and axiom spec structures matching sovana-kernel."""

from __future__ import annotations

from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field

from sovana.geo_time.models import NormalizedBirthTemporal, PillarPair, SovanaModel

Gender = Literal["male", "female"]
ZiweiSilo = Literal["nam-phai", "toan-thu", "bac-phai-phi-tinh"]
SihuaTransform = Literal["Hóa Lộc", "Hóa Quyền", "Hóa Khoa", "Hóa Kỵ"]
ZiweiStarCategory = Literal["major", "auxiliary", "sha", "ring"]
BaziStrengthClass = Literal["THAN_VUONG", "THAN_NHUOC", "CAN_BANG"]
LiuyaoLineValue = Literal[6, 7, 8, 9]
LiuyaoCastMethod = Literal["manual-lines", "mai-hoa"]
CucNumber = Literal[2, 3, 4, 5, 6]
Direction = Literal[1, -1]
BaziPillarPosition = Literal["year", "month", "day", "hour"]
BaziSpecialPattern = Literal[
    "NONE", "TONG_TAI", "TONG_SAT", "TONG_NHI", "TONG_VUONG", "CHUYEN_VUONG"
]
LiuyaoFocusRelative = Literal["Phụ Mẫu", "Huynh Đệ", "Tử Tôn", "Thê Tài", "Quan Quỷ", "Thế", "Ứng"]
LiuyaoSeasonStrength = Literal["Vượng", "Tướng", "Hưu", "Tù", "Tử"]
LiuyaoTuanKhongKind = Literal["NONE", "CHAN_KHONG", "GIA_KHONG"]
LiuyaoNguyetPhaStatus = Literal["NONE", "NGUYET_PHA_BROKEN", "NGUYET_PHA_RESCUED"]
LiuyaoDungThanSource = Literal["HEXAGRAM_LINE", "PHUC_THAN", "NHAT_NGUYET"]
LiuyaoStructuralMode = Literal["LUC_HOP", "LUC_XUNG", "THUONG"]

GengSihuaVariant = Literal[
    "default",
    "duong-vu-am-dong",
    "duong-vu-dong-am",
    "duong-vu-phu-dong",
    "duong-vu-phu-tuong",
    "duong-vu-dong-tuong",
]
NhamSihuaVariant = Literal["default", "luong-tu-ta-vu", "luong-tu-phu-vu"]
ZiweiPalaceGroup = Literal["LUC_NOI_CUNG", "LUC_NGOAI_CUNG"]
ZiweiTuHoaDirection = Literal["LY_TAM", "HUONG_TAM"]
ZiweiPalaceTuHoaClass = Literal["NONE", "LY_TAM", "HUONG_TAM", "SONG_TU_HOA"]
ZiweiSongTuHoaKind = Literal["NONE", "SONG_LY_TAM", "SONG_HUONG_TAM", "LY_TAM_VA_HUONG_TAM"]
ZiweiFlowRelation = Literal["SELF_PALACE", "OPPOSITE_PALACE", "TAM_HOP", "OTHER"]
ZiweiNhapKhoKind = Literal["NONE", "TU_MO_BRANCH", "DIEN_TRACH_KHO", "BOTH"]
ZiweiTuHoaEntryKind = Literal["TU_HOA_BAN_CUNG", "HOA_XUAT_DOI_CUNG", "TU_HOA_HUONG_TAM"]
ZiweiPhiTinhRelation = Literal["NHAP_CUNG", "XUNG_CHIEU"]
ZiweiSihuaSourceKind = Literal["DAI_HAN", "DONG_HAN"]

ZiweiPatternLevel = Literal["THUONG_CACH", "CAT_CACH", "TRUNG_CACH", "PHA_CACH", "CANH_BAO"]
ZiweiPatternBaseLevel = Literal["THUONG_CACH", "CAT_CACH", "TRUNG_CACH", "CANH_BAO"]
ZiweiDinhTapStatus = Literal["verified", "disputed"]
ZiweiDinhTapUnit = Literal["DAI_HAN", "LUU_NIEN"]
ZiweiDinhTapPolarity = Literal["CAT", "HUNG", "TRUNG"]


# --- Axiom Spec Models (internal normalized structures) ---


class ZiweiPhiTinhAliasSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    phi_tinh_vi: str
    han_zi: str


class ZiweiPhiTinhMetaSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    luc_noi_cung: tuple[str, ...]
    luc_ngoai_cung: tuple[str, ...]
    the_role_vi: dict[str, str]
    palace_display_aliases: dict[str, ZiweiPhiTinhAliasSpec] = Field(default_factory=dict)
    tu_mo_branches: tuple[int, ...] = ()
    kho_palace_names: tuple[str, ...] = ()


class ZiweiAxiomSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    silo_id: ZiweiSilo
    name_vi: str
    palace_order_counter_clockwise: tuple[str, ...]
    sihua_by_stem: dict[str, tuple[str, str, str, str]]
    brightness_levels: tuple[str, ...]
    major_star_brightness_by_branch: dict[str, tuple[str, ...]]
    minor_star_brightness_by_branch: dict[str, tuple[str | None, ...]] = Field(default_factory=dict)
    thai_tue_ring: tuple[str, ...]
    trang_sinh_stages: tuple[str, ...]
    trang_sinh_start_by_cuc: dict[str, int]
    bac_sy_ring: tuple[str, ...]
    loc_ton_by_stem: tuple[int, ...]
    thien_khoi_viet_by_stem: tuple[tuple[int, int], ...]
    menh_chu_by_branch: tuple[str, ...]
    than_chu_by_branch: tuple[str, ...]
    triet_by_stem_pair: dict[str, tuple[int, int]]
    phi_tinh_meta: ZiweiPhiTinhMetaSpec | None = None


class ZiweiPatternCatalogSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    schema_version: str
    patterns: dict[str, tuple[str, str, ZiweiPatternBaseLevel, str, str, str]]
    dinh_tap: dict[
        str,
        tuple[
            int,
            str,
            str,
            str,
            ZiweiDinhTapStatus,
            ZiweiDinhTapPolarity,
            str,
            str,
        ],
    ]
    clauses: tuple[str, ...] = ()


class NapAmEntrySpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    index: int
    can_chi_vi: str
    nap_am_vi: str
    element_vi: str
    cuc_number: CucNumber


class HiddenStemSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    stem_index: int
    weight_bps: int


class DieuHauEntrySpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    primary_god_stem_indices: tuple[int, ...]
    summary_vi: str


class BaziThanSatCatalogSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    khoi_cuong_labels: tuple[str, ...]
    khoi_cuong_meaning_vi: str
    thien_y_meaning_vi: str
    by_stem: tuple[
        tuple[str, Literal["cat", "hung", "trung"], tuple[tuple[int, ...], ...], str], ...
    ]
    by_tam_hop: tuple[tuple[str, Literal["cat", "hung", "trung"], tuple[int, ...], str], ...]


class BaziInteractionsCatalogSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    ngu_hop: tuple[tuple[int, int, str, str, tuple[int, ...]], ...]
    luc_hop: tuple[tuple[int, int, str, str | None], ...]
    tam_hop: tuple[tuple[int, int, int, str], ...]
    tam_hoi: tuple[tuple[int, int, int, str, str], ...]
    luc_hai: tuple[tuple[int, int], ...]
    tuong_pha: tuple[tuple[int, int, bool], ...]
    luu_nguyet_solar_terms_vi: tuple[str, ...]


class BaziAxiomSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    hidden_stems_by_branch: dict[str, tuple[HiddenStemSpec, ...]]
    ten_gods_names_vi: tuple[str, ...]
    nap_am60: tuple[NapAmEntrySpec, ...]
    seasonal_multiplier_bps: dict[str, tuple[int, ...]]
    cung_thong_bao_giam_dieu_hau: dict[str, dict[str, DieuHauEntrySpec]]
    branch_elements_vi: tuple[str, ...] = ()
    climate_audit_notes: dict[str, str] = Field(default_factory=dict)
    default_climate_audit_note: str = ""
    trang_sinh_start_by_stem: tuple[int, ...] = ()
    trang_sinh_stages_vi: tuple[str, ...] = ()
    month_phase_by_diff: tuple[str, ...] = ()
    than_sat_catalog: BaziThanSatCatalogSpec | None = None
    phu_uc_templates_vi: dict[str, str] = Field(default_factory=dict)
    interactions_catalog: BaziInteractionsCatalogSpec | None = None
    special_pattern_labels_vi: dict[str, str] = Field(default_factory=dict)
    synthesis_templates_vi: dict[str, str] = Field(default_factory=dict)


class LiuyaoHexagramSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    bits_index: int
    code6bit: str
    king_wen_number: int
    name_vi: str
    upper_trigram: str
    lower_trigram: str
    house_name_vi: str
    house_element_vi: str
    generation_type: str
    the_line: int
    ung_line: int
    line_branches: tuple[int, ...]
    line_stems: tuple[int, ...]
    line_elements_vi: tuple[str, ...]
    line_relatives_vi: tuple[str, ...]


class LiuyaoAxiomSpec(BaseModel):
    model_config = ConfigDict(frozen=True)

    hexagrams_by_bits: tuple[LiuyaoHexagramSpec, ...]
    six_beasts_by_day_stem: dict[str, tuple[str, ...]]
    branch_elements_vi: tuple[str, ...] = ()
    season_strength_labels: tuple[str, ...] = ()
    trang_sinh_by_element: dict[str, tuple[int, int, int, int]] = Field(default_factory=dict)
    stage4_labels_vi: tuple[str, ...] = ()
    tien_than_pairs: tuple[str, ...] = ()
    thoai_than_pairs: tuple[str, ...] = ()
    transformation_labels: tuple[str, ...] = ()
    phuc_than_reasons_vi: dict[str, str] = Field(default_factory=dict)


# --- Public Canonical ChartIR Models (1:1 camelCase via SovanaModel) ---


class ZiweiStarIR(SovanaModel):
    name: str
    category: ZiweiStarCategory
    brightness: str | None = None
    sihua_transform: SihuaTransform | None = None


class ZiweiPalaceIR(SovanaModel):
    branch_index: int
    branch_vi: str
    stem_index: int
    stem_vi: str
    palace_name: str
    is_menh: bool
    is_than: bool
    tuan_trung: bool
    triet_lo: bool
    dai_han_start_age: int
    dai_han_end_age: int
    tieu_han_branch_index: int
    tieu_han_branch_vi: str
    thai_tue_star: str
    trang_sinh_star: str
    bac_sy_star: str
    major_stars: list[ZiweiStarIR]
    minor_stars: list[ZiweiStarIR]
    vo_chinh_dieu: bool
    borrowed_major_stars: list[ZiweiStarIR]
    tam_khong_types: list[str]
    tu_linh_present: list[str]


class ZiweiLuuNienSihuaIR(SovanaModel):
    transform: SihuaTransform
    star_name: str
    branch_index: int
    palace_name: str


class ZiweiNguyetHanEntryIR(SovanaModel):
    lunar_month: int
    branch_index: int
    branch_vi: str
    palace_name: str


class ZiweiThaiTueTuLinhIR(SovanaModel):
    menh_in_thai_tue_tam_hop: bool
    than_in_thai_tue_tam_hop: bool
    menh_tam_hop_tu_linh_stars: list[str]
    menh_tam_phuong_tu_linh_stars: list[str]
    has_full_tu_linh_in_menh_tam_hop: bool
    has_full_tu_linh_in_menh_tam_phuong: bool
    is_thai_tue_tu_linh_way: bool


class ZiweiLuuNienIR(SovanaModel):
    target_year: int
    year_stem_index: int
    year_branch_index: int
    year_can_chi_vi: str
    nominal_age: int
    luu_nien_palace_branch: int
    tieu_han_palace_branch: int
    active_dai_han_palace_branch: int | None = None
    luu_dong_tinh_by_branch: list[list[str]]
    luu_nien_sihua: list[ZiweiLuuNienSihuaIR]
    nguyet_han: list[ZiweiNguyetHanEntryIR]


class ZiweiChartIR(SovanaModel):
    silo: ZiweiSilo
    silo_name_vi: str
    gender: Gender
    yin_yang_label_vi: str
    direction: Direction
    menh_branch: int
    than_branch: int
    menh_chu_star: str
    than_chu_star: str
    cuc_number: CucNumber
    cuc_name_vi: str
    ban_menh_nap_am_vi: str
    tu_vi_branch: int
    thien_phu_branch: int
    tuan_trung_branches: tuple[int, int]
    triet_lo_branches: tuple[int, int]
    palaces: list[ZiweiPalaceIR]
    thai_tue_tam_hop_tu_linh: ZiweiThaiTueTuLinhIR
    luu_nien: ZiweiLuuNienIR | None = None


class ForkedStarDetailIR(SovanaModel):
    star_name: str
    branch_index: int
    palace_name: str
    nam_phai_sihua: SihuaTransform | None = None
    toan_thu_sihua: SihuaTransform | None = None


class EmpiricalForkIR(SovanaModel):
    has_sihua_fork: bool
    forked_stars: list[ForkedStarDetailIR]
    brightness_diff_count: int
    is_lunar_divergent_vn_cn: bool
    is_boundary_ambiguous: bool
    consensus_mode: bool


class BaziHiddenStemIR(SovanaModel):
    stem_index: int
    stem_vi: str
    element_vi: str
    weight_bps: int
    ten_god: str


class BaziPillarDetailIR(SovanaModel):
    position: BaziPillarPosition
    pillar: PillarPair
    stem_element_vi: str
    branch_element_vi: str
    stem_ten_god: str
    hidden_stems: list[BaziHiddenStemIR]
    nap_am_vi: str
    nap_am_element_vi: str
    trang_sinh_vi: str
    tuan_khong_branches: tuple[int, int]
    tuan_khong_vi: tuple[str, str]


class BaziDaiVanStartDetailIR(SovanaModel):
    years: int
    months: int
    days: int
    hours: int
    start_solar_iso: str
    start_solar_year: int
    nominal_start_age: int


class BaziDaiVanIR(SovanaModel):
    index: int
    pillar: PillarPair
    start_age: int
    end_age: int
    start_year: int
    end_year: int
    stem_ten_god: str
    nap_am_vi: str
    element_vi: str
    truong_sinh_vi: str
    tuan_khong_branches: tuple[int, int]
    tuan_khong_vi: tuple[str, str]


class BaziDieuHauIR(SovanaModel):
    primary_god_stem_indices: list[int]
    primary_god_stems_vi: list[str]
    summary_vi: str


class BaziPhuUcDungThanIR(SovanaModel):
    method: Literal["THONG_QUAN", "PHU_UC", "CAN_BANG_DIEU_TIET"]
    dung_than_element_vi: str
    hy_than_element_vi: str
    ky_than_elements_vi: list[str]
    thieu_hanh_elements_vi: list[str]
    summary_vi: str


class BaziThanSatEntryIR(SovanaModel):
    name_vi: str
    pillar_positions: list[BaziPillarPosition]
    branches_vi: list[str]
    category: Literal["cat", "hung", "trung"]
    meaning_vi: str


class BaziStemInteractionIR(SovanaModel):
    kind: Literal["NGU_HOP", "THIEN_CAN_XUNG"]
    positions: list[str]
    stems_vi: tuple[str, str]
    classical_name_vi: str
    result_element_vi: str | None = None
    hoa_status: Literal["HOP_HOA", "HOP_BAN", "TRANH_HOP"] | None = None
    is_adjacent: bool


class BaziBranchInteractionIR(SovanaModel):
    kind: Literal[
        "LUC_HOP",
        "LUC_XUNG",
        "TAM_HOP",
        "BAN_TAM_HOP",
        "TAM_HOI",
        "TAM_HINH",
        "LUC_HAI",
        "TUONG_PHA",
    ]
    positions: list[str]
    branches_vi: list[str]
    result_element_vi: str | None = None
    alt_element_vi: str | None = None
    hoa_status: Literal["HOP_HOA", "HOP_BAN"] | None = None
    subtype: str | None = None
    overridden_by_luc_hop: bool


class BaziInteractionsIR(SovanaModel):
    stem_interactions: list[BaziStemInteractionIR]
    branch_interactions: list[BaziBranchInteractionIR]
    summary_tags: list[str]


class BaziStrengthBreakdownIR(SovanaModel):
    dac_lenh: bool
    month_phase_vi: str
    dac_dia: bool
    rooted_positions: list[str]
    dac_tro: bool
    support_score_bps: int
    tiet_hao_khac_score_bps: int
    interaction_adjustment_bps: int
    effective_day_master_score_bps: int
    effective_strength_class: BaziStrengthClass
    special_pattern: BaziSpecialPattern
    special_pattern_label_vi: str


class BaziDungThanSynthesisIR(SovanaModel):
    priority_mode: Literal["CONVERGENT", "DIEU_HAU_PRIMARY", "PHU_UC_PRIMARY", "TONG_CACH"]
    dung_than_element_vi: str
    hy_than_element_vi: str
    nhan_than_element_vi: str
    ky_than_elements_vi: list[str]
    dieu_hau_primary_stems_vi: list[str]
    thong_quan_element_vi: str | None = None
    special_pattern: BaziSpecialPattern
    benh_duoc_summary_vi: str


class BaziLuuNguyetIR(SovanaModel):
    index: int
    solar_term_start_vi: str
    pillar: PillarPair
    stem_element_vi: str
    branch_element_vi: str
    stem_ten_god: str
    truong_sinh_vi: str
    interactions: BaziInteractionsIR


class BaziLuuNienIR(SovanaModel):
    target_year: int
    pillar: PillarPair
    stem_element_vi: str
    branch_element_vi: str
    stem_ten_god: str
    hidden_stems: list[BaziHiddenStemIR]
    nap_am_vi: str
    truong_sinh_vi: str
    nominal_age: int
    active_dai_van_index: int | None = None
    active_dai_van_pillar: PillarPair | None = None
    interactions: BaziInteractionsIR


class BaziChartIR(SovanaModel):
    gender: Gender
    direction: Direction
    day_master_stem_index: int
    day_master_stem_vi: str
    day_master_element_vi: str
    year_pillar: BaziPillarDetailIR
    month_pillar: BaziPillarDetailIR
    day_pillar: BaziPillarDetailIR
    hour_pillar: BaziPillarDetailIR
    day_master_score_bps: int
    strength_class: BaziStrengthClass
    element_scores_bps: dict[str, int]
    seconds_to_target_jie: int
    dai_van_start_age_months: int
    dai_van_start_age_years: int
    dai_van_start_detail: BaziDaiVanStartDetailIR
    dai_van: list[BaziDaiVanIR]
    dieu_hau: BaziDieuHauIR
    phu_uc_dung_than: BaziPhuUcDungThanIR
    tai_yuan: PillarPair
    ming_gong: PillarPair
    than_sat: list[BaziThanSatEntryIR]
    interactions: BaziInteractionsIR
    strength_breakdown: BaziStrengthBreakdownIR
    dung_than_synthesis: BaziDungThanSynthesisIR
    luu_nien: BaziLuuNienIR | None = None
    luu_nguyet: list[BaziLuuNguyetIR]
    climate_audit_note: str


class LiuyaoHexagramSummaryIR(SovanaModel):
    bits_index: int
    code6bit: str
    king_wen_number: int
    name_vi: str
    upper_trigram: str
    lower_trigram: str
    house_name_vi: str
    house_element_vi: str
    generation_type: str
    the_line: int
    ung_line: int


class LiuyaoLineIR(SovanaModel):
    line_number: int
    raw_value: LiuyaoLineValue
    is_yang: bool
    is_moving: bool
    is_the: bool
    is_ung: bool
    stem_index: int
    stem_vi: str
    branch_index: int
    branch_vi: str
    element_vi: str
    relative_vi: str
    beast_vi: str
    is_tuan_khong: bool
    is_nguyet_pha: bool
    transformed_branch_index: int | None = None
    transformed_branch_vi: str | None = None
    transformed_element_vi: str | None = None
    transformed_relative_vi: str | None = None
    season_strength: LiuyaoSeasonStrength
    month_stage4_vi: str | None = None
    day_stage4_vi: str | None = None
    tuan_khong_kind: LiuyaoTuanKhongKind
    nguyet_pha_status: LiuyaoNguyetPhaStatus
    is_nhat_xung: bool
    is_am_dong: bool
    is_nhat_pha: bool
    is_dong_tan: bool
    transformation_tags: list[str]


class LiuyaoPhucThanIR(SovanaModel):
    line_number: int
    missing_relative_vi: str
    stem_index: int
    branch_index: int
    branch_vi: str
    element_vi: str
    phi_than_branch_vi: str
    phi_than_element_vi: str
    phi_than_relative_vi: str
    phi_sinh_phuc: bool
    phi_khac_phuc: bool
    phuc_khac_phi: bool
    phi_blocks_phuc: bool
    status: Literal["HUU_DUNG", "VO_DUNG"]
    reasons_vi: list[str]


class LiuyaoDungThanAnalysisIR(SovanaModel):
    focus_relative: LiuyaoFocusRelative | None = None
    effective_target_vi: LiuyaoFocusRelative
    dung_than_source: LiuyaoDungThanSource
    primary_dung_than_line: int | None = None
    dung_than_line_numbers: list[int]
    is_luong_hien: bool
    dung_than_element_vi: str
    nguyen_than_element_vi: str
    ky_than_element_vi: str
    cuu_than_element_vi: str
    dung_than_relative_vi: str
    nguyen_than_relative_vi: str
    ky_than_relative_vi: str
    cuu_than_relative_vi: str


class LiuyaoHexagramDiagnosticsIR(SovanaModel):
    primary_structural_mode: LiuyaoStructuralMode
    transformed_structural_mode: LiuyaoStructuralMode | None = None
    is_phan_ngam: bool
    is_phuc_ngam: bool
    is_du_hon: bool
    is_quy_hon: bool
    summary_tags: list[str]


class LiuyaoChartIR(SovanaModel):
    method: LiuyaoCastMethod
    line_values: list[int]
    primary_hexagram: LiuyaoHexagramSummaryIR
    transformed_hexagram: LiuyaoHexagramSummaryIR
    has_moving_lines: bool
    moving_lines: list[int]
    month_branch_index: int
    nguyet_pha_branch: int
    nhat_than_branch: int
    tuan_khong_branches: tuple[int, int]
    lines: list[LiuyaoLineIR]
    phuc_than: list[LiuyaoPhucThanIR]
    dung_than_analysis: LiuyaoDungThanAnalysisIR
    hexagram_diagnostics: LiuyaoHexagramDiagnosticsIR


class ChartIR(SovanaModel):
    schema_version: str
    gender: Gender
    temporal: NormalizedBirthTemporal
    ziwei_nam_phai: ZiweiChartIR
    ziwei_toan_thu: ZiweiChartIR
    ziwei_bac_phai_phi_tinh: ZiweiChartIR | None = None
    empirical_forks: EmpiricalForkIR
    bazi: BaziChartIR
    liuyao: LiuyaoChartIR | None = None

    def to_canonical_dict(self) -> dict[str, Any]:
        data = super().to_canonical_dict()
        if data.get("ziweiBacPhaiPhiTinh") is None:
            data.pop("ziweiBacPhaiPhiTinh", None)
        return data


class InquiryDivinationIR(SovanaModel):
    now_ms: int
    utc7_iso_wall_clock: str
    inquiry_time_label_vi: str
    inquiry_temporal: NormalizedBirthTemporal
    liuyao: LiuyaoChartIR


# --- Multi-Layer Si Hua, Phi Cung Matrix, & Classical Pattern IR Models ---


class ZiweiSihuaPlacementIR(SovanaModel):
    transform: SihuaTransform
    star_name: str
    branch_index: int
    branch_vi: str
    palace_name: str


class ZiweiDongHanEntryIR(SovanaModel):
    nominal_age: int
    year: int
    branch_index: int
    branch_vi: str
    palace_name: str
    stem_index: int
    stem_vi: str


class ZiweiDongHanIR(SovanaModel):
    has_dong_han: bool
    start_age: int
    end_age: int
    entries: list[ZiweiDongHanEntryIR]
    is_target_year_in_dong_han: bool
    active_entry: ZiweiDongHanEntryIR | None = None


class ZiweiTuHoaEntryIR(SovanaModel):
    transform: SihuaTransform
    star_name: str
    kind: ZiweiTuHoaEntryKind
    tu_hoa_direction: ZiweiTuHoaDirection
    target_branch_index: int
    target_branch_vi: str
    target_palace_name: str


class ZiweiCentripetalTuHoaEntryIR(ZiweiTuHoaEntryIR):
    source_branch_index: int
    source_branch_vi: str
    source_palace_name: str


class ZiweiPalaceTuHoaIR(SovanaModel):
    branch_index: int
    branch_vi: str
    stem_index: int
    stem_vi: str
    palace_name: str
    self_transforms: list[ZiweiTuHoaEntryIR]
    opposite_outward_transforms: list[ZiweiTuHoaEntryIR]
    centripetal_transforms: list[ZiweiCentripetalTuHoaEntryIR]
    tu_hoa_class: ZiweiPalaceTuHoaClass
    has_song_tu_hoa: bool
    song_tu_hoa_kind: ZiweiSongTuHoaKind


class ZiweiPhiTinhFlightIR(SovanaModel):
    from_branch_index: int
    from_branch_vi: str
    from_stem_index: int
    from_stem_vi: str
    from_palace_name: str
    transform: SihuaTransform
    star_name: str
    target_branch_index: int
    target_branch_vi: str
    target_palace_name: str
    opposite_branch_index: int
    opposite_branch_vi: str
    opposite_palace_name: str
    flow_relation: ZiweiFlowRelation
    is_self_transform: bool
    is_xung_menh: bool
    is_xung_doi_cung: bool
    is_nhap_menh: bool
    is_nhap_kho: bool
    nhap_kho_kind: ZiweiNhapKhoKind
    is_kho_leaking: bool


class ZiweiIncomingPhiTinhEntryIR(SovanaModel):
    from_branch_index: int
    from_branch_vi: str
    from_stem_index: int
    from_stem_vi: str
    from_palace_name: str
    transform: SihuaTransform
    star_name: str
    relation: ZiweiPhiTinhRelation
    landing_branch_index: int
    landing_branch_vi: str
    landing_palace_name: str
    is_xung_menh: bool
    is_xung_doi_cung: bool
    is_nhap_kho: bool


class ZiweiPhiCungMatrixIR(SovanaModel):
    outbound_by_branch: list[list[ZiweiPhiTinhFlightIR]]
    inbound_by_branch: list[list[ZiweiIncomingPhiTinhEntryIR]]
    matrix12x12: list[list[list[ZiweiPhiTinhFlightIR]]]


class ZiweiLaiNhanTheDungTargetIR(SovanaModel):
    transform: SihuaTransform
    star_name: str
    target_branch_index: int
    target_branch_vi: str
    target_palace_name: str
    target_palace_group: ZiweiPalaceGroup
    opposite_branch_index: int
    opposite_palace_name: str
    is_self_transform: bool
    is_xung_menh: bool
    is_xung_doi_cung: bool
    is_nhap_kho: bool


class ZiweiLaiNhanTheDungIR(SovanaModel):
    the_palace_name: str
    the_palace_group: ZiweiPalaceGroup
    the_role_vi: str
    dung_targets: list[ZiweiLaiNhanTheDungTargetIR]
    noi_cung_flight_count: int
    ngoai_cung_flight_count: int
    summary_vi: str


class ZiweiLaiNhanCungIR(SovanaModel):
    stem_index: int
    stem_vi: str
    primary_branch_index: int
    primary_branch_vi: str
    primary_palace_name: str
    all_matching_branches: list[int]
    palace_group: ZiweiPalaceGroup
    flights: list[ZiweiPhiTinhFlightIR]
    has_ly_tam_on_lai_nhan: bool
    has_huong_tam_on_lai_nhan: bool
    is_tu_hoa_on_lai_nhan: bool
    tu_hoa_class: ZiweiPalaceTuHoaClass
    the_dung: ZiweiLaiNhanTheDungIR


class ZiweiDaiHanSihuaIR(SovanaModel):
    source_kind: ZiweiSihuaSourceKind
    palace_branch_index: int
    palace_branch_vi: str
    palace_name: str
    stem_index: int
    stem_vi: str
    start_age: int
    end_age: int
    transforms: list[ZiweiSihuaPlacementIR]


class ZiweiLuuNguyetSihuaIR(SovanaModel):
    lunar_month: int
    stem_index: int
    stem_vi: str
    nguyet_han_branch_index: int
    nguyet_han_branch_vi: str
    nguyet_han_palace_name: str
    transforms: list[ZiweiSihuaPlacementIR]


class ZiweiLuuNhatSihuaIR(SovanaModel):
    stem_index: int
    stem_vi: str
    transforms: list[ZiweiSihuaPlacementIR]


class ZiweiLuuThoiSihuaIR(SovanaModel):
    stem_index: int
    stem_vi: str
    hour_branch: int
    hour_branch_vi: str
    transforms: list[ZiweiSihuaPlacementIR]


class ZiweiMultiLayerSihuaIR(SovanaModel):
    silo: ZiweiSilo
    geng_variant: GengSihuaVariant
    nham_variant: NhamSihuaVariant
    lai_nhan_cung: ZiweiLaiNhanCungIR
    dong_han: ZiweiDongHanIR
    ban_menh_sihua: list[ZiweiSihuaPlacementIR]
    dai_han_sihua: ZiweiDaiHanSihuaIR | None = None
    luu_nien_sihua: list[ZiweiSihuaPlacementIR]
    luu_nguyet_sihua: list[ZiweiLuuNguyetSihuaIR]
    luu_nhat_sihua: ZiweiLuuNhatSihuaIR | None = None
    luu_thoi_sihua: ZiweiLuuThoiSihuaIR | None = None
    tu_hoa_by_branch: list[ZiweiPalaceTuHoaIR]
    incoming_phi_tinh_by_branch: list[list[ZiweiIncomingPhiTinhEntryIR]]
    outbound_phi_tinh_by_branch: list[list[ZiweiPhiTinhFlightIR]]
    phi_cung_matrix: list[list[list[ZiweiPhiTinhFlightIR]]]


class ZiweiPatternConditionsIR(SovanaModel):
    required: list[str]
    bonus: list[str]
    breaking: list[str]


class ZiweiStructuredPatternIR(SovanaModel):
    id: str
    name_vi: str
    hanzi_original: str
    base_level: ZiweiPatternBaseLevel
    effective_level: ZiweiPatternLevel
    is_broken: bool
    palaces: list[str]
    classical_source: str
    conditions: ZiweiPatternConditionsIR
    description_vi: str
    advice_vi: str


class ZiweiDinhTapHitIR(SovanaModel):
    id: str
    no: int
    name_vi: str
    hanzi_original: str
    classical_note: str
    status: ZiweiDinhTapStatus
    unit: ZiweiDinhTapUnit
    polarity: ZiweiDinhTapPolarity
    start_age: int
    end_age: int
    start_year: int
    end_year: int
    palace_branch: int
    palace_branch_vi: str
    palace_name: str
    detail_vi: str
    advice_vi: str


class ZiweiDinhTapReportIR(SovanaModel):
    target_year: int | None = None
    target_age: int | None = None
    all_hits: list[ZiweiDinhTapHitIR]
    active_hits: list[ZiweiDinhTapHitIR]
