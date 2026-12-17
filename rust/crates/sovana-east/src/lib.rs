//! Pure Rust Eastern astrology calculation engine (`sovana-east`), porting
//! `packages/kernel` with 100% bit-exact RFC 8785 JCS SHA-256 lockstep.
//! Zero filesystem I/O, zero `tokio`, `wasm32-unknown-unknown`-compatible.

pub mod bazi;
pub mod core;
pub mod diagnosis;
pub mod liuren;
pub mod liuyao;
pub mod normalize;
pub mod patterns;
pub mod qimen;
pub mod qizheng;
pub mod sihua;
pub mod types;
pub mod ziwei;

pub use bazi::{ELEMENTS_VI, cast_bazi_chart, compute_bazi_trang_sinh, compute_ten_god_index, stem_element_index};
pub use core::{EastContext, compute_empirical_forks};
pub use diagnosis::{
    AxesReport, AxisDiagnosis, AxisStatus, ContradictionFlag, DifferentialDiagnosisReport,
    detect_contradictions, diagnose_ziwei_chart, evaluate_inner_mind, evaluate_love_axis,
    evaluate_outer_career,
};
pub use liuren::{
    LIUREN_KY_CUNG, LIUREN_MONTH_GENERALS, LIUREN_TWELVE_GENERALS, LiurenChartIR,
    LiurenDirectInput, LiurenLessonIR, LiurenMonthGeneralIR, LiurenPalaceIR, LiurenQuyNhanIR,
    LiurenTamTruyenIR, LiurenTransmissionStepIR, LiurenTuanKhongIR, cast_liuren_chart,
    cast_liuren_direct, dich_ma_branch, is_daytime_hour_branch, ky_cung,
    month_general_from_solar_longitude, month_general_from_solar_term, quy_nhan_branch,
};
pub use liuyao::{analyze_liuyao_focus_target, cast_liuyao_chart, compute_liuyao_relative_vi, derive_mai_hoa_lines};
pub use normalize::{
    parse_bazi_axiom, parse_liuyao_axiom, parse_ziwei_axiom, parse_ziwei_pattern_catalog,
};
pub use patterns::{detect_dinh_tap_cuc, detect_structured_patterns};
pub use qimen::{
    QIMEN_OUTER_RING, QIMEN_STEM_SEQUENCE, QimenChartIR, QimenMaTinhIR, QimenPalaceIR,
    QimenPillarIR, QimenPillarsIR, QimenTrucPhuIR, QimenTrucSuIR, QimenTuanKhongIR,
    QimenXunHeadIR, SOLAR_TERM_JU_TABLE, branch_to_loshu_palace, cast_qimen_chart,
    ma_tinh_branch_from_hour,
};
pub use qizheng::{
    LUNAR_MANSIONS_28, QIZHENG_DAYS_PER_JULIAN_CENTURY, QIZHENG_DAYS_PER_JULIAN_YEAR,
    QIZHENG_JD_J2000, QIZHENG_PALACES_12, YUE_BEI_APOGEE_J2000_DEG, YUE_BEI_DEG_PER_JULIAN_YEAR,
    YUE_BEI_PERIGEE_J2000_DEG, ZI_QI_DEG_PER_DAY, ZI_QI_J2000_DEFAULT_LON_DEG, ZI_QI_PERIOD_DAYS,
    LunarMansionPlacement, LunarMansionSpec, QizhengBodyIR, QizhengChartIR, QizhengInput,
    QizhengLuminariesInput, QizhengPalaceIR, ZodiacPalaceMeta, ZodiacPalacePlacement,
    cast_qizheng_chart, cast_qizheng_from_ephemeris, compute_ketu_longitude,
    compute_rahu_longitude, compute_yue_bei_longitude, compute_zi_qi_longitude,
    normalize_ecliptic_deg, quantize_micro_deg, resolve_lunar_mansion, resolve_zodiac_palace,
};
pub use sihua::{
    analyze_ziwei_multi_layer_sihua, build_palace_canon_map, build_phi_cung_matrix,
    detect_palace_tu_hoa, find_ziwei_palace, get_luu_nguyet_stem_index, get_luu_thoi_stem_index,
    get_palace_group, get_sihua_tuple_by_stem, normalize_palace_key, resolve_dong_han,
    resolve_lai_nhan_cung, resolve_sihua_placements,
};
pub use types::*;
pub use ziwei::{cast_ziwei_chart, compare_code_point, sexagenary_index};

pub mod fengshui;
