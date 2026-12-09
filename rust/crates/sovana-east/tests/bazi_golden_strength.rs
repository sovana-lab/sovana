//! Bazi Golden Strength calibration test suite (>= 15 canonical Tử Bình cases).
//! Covers:
//! - Thân Cường đắc lệnh (Kiến Lộc / Dương Nhận / Ấn thụ)
//! - Thân Cường thất lệnh nhờ Tam Hợp / Tam Hội / Bán Tam Hợp / Lục Hợp Hóa
//! - Thân Cường thất lệnh nhờ Đắc Địa + Đắc Thế (Nhật Chi tọa Lộc/Ấn + đa căn)
//! - Tứ Mộ (Thìn / Mùi / Sửu / Tuất) dư khí & táo thổ phân biệt
//! - Thân Nhược Tài Đa / Thực Thương tiết khí
//! - Tòng Cách (Tòng Tài, Tòng Sát, Tòng Vượng / Chuyên Vượng)
//! - Cân Bằng (borderline) & invariant consistency (`strength_class == effective_strength_class`)

use sovana_east::{
    BaziChartIR, BaziSpecialPattern, BaziStrengthClass, Gender, cast_bazi_chart, parse_bazi_axiom,
};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery,
    NormalizeBirthInput, PillarPair,
};
use std::path::PathBuf;

// Stem indices: 0=Giáp, 1=Ất, 2=Bính, 3=Đinh, 4=Mậu, 5=Kỷ, 6=Canh, 7=Tân, 8=Nhâm, 9=Quý
const GIAP: i64 = 0;
const AT: i64 = 1;
const BINH: i64 = 2;
const DINH: i64 = 3;
const MAU: i64 = 4;
const KY: i64 = 5;
const CANH: i64 = 6;
const TAN: i64 = 7;
const NHAM: i64 = 8;
const QUY: i64 = 9;

// Branch indices: 0=Tý, 1=Sửu, 2=Dần, 3=Mão, 4=Thìn, 5=Tỵ, 6=Ngọ, 7=Mùi, 8=Thân, 9=Dậu, 10=Tuất, 11=Hợi
const TY: i64 = 0;
const SUU: i64 = 1;
const DAN: i64 = 2;
const MAO: i64 = 3;
const THIN: i64 = 4;
const TI: i64 = 5;
const NGO: i64 = 6;
const MUI: i64 = 7;
const THAN: i64 = 8;
const DAU: i64 = 9;
const TUAT: i64 = 10;
const HOI: i64 = 11;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_fixture() -> (GeoTimeContext, sovana_east::BaziAxiomSpec) {
    let root = repo_root();
    let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin"))
        .expect("read ephemeris_1900_2100.bin");
    let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json"))
        .expect("read vn_bi_temporal_geo.json");
    let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json"))
        .expect("read vn_tz_regimes.json");
    let elec = std::fs::read(root.join("specs/axioms/electional.json"))
        .expect("read electional.json");
    let geo_ctx = GeoTimeContext::from_bytes(&eph, &geo, &tz, &elec).expect("GeoTimeContext");

    let bz = std::fs::read(root.join("specs/axioms/bazi.json")).expect("read bazi.json");
    let bazi_ax = parse_bazi_axiom(&bz).expect("parse bazi.json");
    (geo_ctx, bazi_ax)
}

fn cast_pillars(
    geo_ctx: &GeoTimeContext,
    bazi_ax: &sovana_east::BaziAxiomSpec,
    y: (i64, i64),
    m: (i64, i64),
    d: (i64, i64),
    h: (i64, i64),
) -> BaziChartIR {
    let mut temporal = geo_ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 1990,
            month: 6,
            day: 15,
            hour: 10,
            minute: 0,
            second: Some(0),
            location: LocationQuery::NameOrCode("Hà Nội".to_string()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnUtc7),
            leap_month_policy: Some(LeapMonthPolicy::Split15),
            late_zi_policy: Some(LateZiPolicy::NextDay),
            time_mode: None,
            migration_destination: None,
        })
        .expect("base temporal");
    temporal.pillars.bazi_year_pillar = PillarPair::new(y.0, y.1);
    temporal.pillars.bazi_month_pillar = PillarPair::new(m.0, m.1);
    temporal.pillars.day_pillar = PillarPair::new(d.0, d.1);
    temporal.pillars.hour_pillar = PillarPair::new(h.0, h.1);

    let chart = cast_bazi_chart(&geo_ctx.ephemeris, bazi_ax, &temporal, Gender::Male, None)
        .expect("cast_bazi_chart");
    // Core consistency invariant: top-level strength_class matches breakdown effective_strength_class
    assert_eq!(
        chart.strength_class, chart.strength_breakdown.effective_strength_class,
        "strength_class must stay aligned with strength_breakdown.effective_strength_class"
    );
    assert!(
        (-2500..=2500).contains(&chart.strength_breakdown.interaction_adjustment_bps),
        "adjustment must stay within ±2500 bps clamp"
    );
    chart
}

#[test]
fn golden_01_than_cuong_dac_lenh_kien_loc_moc() {
    let (geo, ax) = load_fixture();
    // Nhâm Tý / Quý Mão / Giáp Dần / Bính Dần — Giáp sinh tháng Mão (Dương Nhận), Tọa Lộc + Thủy Ấn
    let c = cast_pillars(&geo, &ax, (NHAM, TY), (QUY, MAO), (GIAP, DAN), (BINH, DAN));
    assert!(c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.dac_dia);
    assert!(c.strength_breakdown.dac_tro);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
    assert!(c.strength_breakdown.effective_day_master_score_bps >= 6000);
}

#[test]
fn golden_02_than_cuong_dac_lenh_hoa_thang_ty() {
    let (geo, ax) = load_fixture();
    // Giáp Dần / Kỷ Tỵ / Bính Ngọ / Mậu Tuất — Bính sinh tháng Tỵ, Dần-Ngọ-Tuất Tam Hợp Hỏa
    let c = cast_pillars(&geo, &ax, (GIAP, DAN), (KY, TI), (BINH, NGO), (MAU, TUAT));
    assert!(c.strength_breakdown.dac_lenh);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
    assert!(c.strength_breakdown.interaction_adjustment_bps >= 1000);
}

#[test]
fn golden_03_than_cuong_that_lenh_tam_hop_moc() {
    let (geo, ax) = load_fixture();
    // Mậu Thân / Kỷ Mùi / Giáp Mão / Ất Hợi — Giáp sinh tháng Mùi (Thất Lệnh),
    // nhưng Hợi-Mão-Mùi Tam Hợp Mộc + Tọa Mão + Ất Kiếp lộ can => Thân Vượng!
    let c = cast_pillars(&geo, &ax, (MAU, THAN), (KY, MUI), (GIAP, MAO), (AT, HOI));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.dac_dia);
    assert!(c.strength_breakdown.dac_tro);
    assert!(c.strength_breakdown.interaction_adjustment_bps >= 1200);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
    assert!(c.strength_breakdown.effective_day_master_score_bps >= 5200);
}

#[test]
fn golden_04_than_cuong_tam_hoi_thuy_tu_mo_suu() {
    let (geo, ax) = load_fixture();
    // Đinh Hợi / Quý Sửu / Nhâm Tý / Mậu Thân — Hợi-Tý-Sửu Tam Hội Thủy + Sửu tháng dư khí Quý
    let c = cast_pillars(&geo, &ax, (DINH, HOI), (QUY, SUU), (NHAM, TY), (MAU, THAN));
    assert!(c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.interaction_adjustment_bps >= 1500);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_05_than_cuong_that_lenh_tam_hop_hoa_thang_tuat() {
    let (geo, ax) = load_fixture();
    // Canh Dần / Bính Tuất / Bính Ngọ / Mậu Tý (wait: Ngọ-Tý xung, use Giáp Ngọ / Mậu Tuất / Bính Dần / Đinh Dậu -> Dần-Ngọ-Tuất Tam Hợp Hỏa!)
    let c = cast_pillars(&geo, &ax, (GIAP, NGO), (MAU, TUAT), (BINH, DAN), (DINH, DAU));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.dac_dia);
    assert!(c.strength_breakdown.interaction_adjustment_bps >= 1200);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_06_than_cuong_that_lenh_dac_dia_dac_the_luc_hop() {
    let (geo, ax) = load_fixture();
    // Quý Hợi / Mậu Ngọ / Giáp Dần / Ất Hợi — Giáp sinh tháng Ngọ (Thất Lệnh),
    // nhưng Tọa Dần Lộc + song Hợi Ấn + Dần-Hợi Lục Hợp + Quý/Ất lộ can => Thân Vượng!
    let c = cast_pillars(&geo, &ax, (QUY, HOI), (MAU, NGO), (GIAP, DAN), (AT, HOI));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.dac_dia);
    assert!(c.strength_breakdown.rooted_positions.len() >= 3);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_07_than_cuong_that_lenh_toa_loc_ban_tam_hop_kim() {
    let (geo, ax) = load_fixture();
    // Kỷ Sửu / Bính Ngọ / Canh Thân / Ất Dậu — Canh sinh tháng Ngọ (Thất Lệnh),
    // nhưng Tọa Thân Lộc + Dậu Dương Nhận + Dậu-Sửu Bán Tam Hợp Kim + Kỷ Ấn => Thân Vượng!
    let c = cast_pillars(&geo, &ax, (KY, SUU), (BINH, NGO), (CANH, THAN), (AT, DAU));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.dac_dia);
    assert!(c.strength_breakdown.interaction_adjustment_bps >= 700);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_08_tu_mo_thin_moc_dac_lenh_du_khi() {
    let (geo, ax) = load_fixture();
    // Mậu Thìn / Bính Thìn / Giáp Dần / Quý Dậu — Giáp sinh tháng Thìn (Quý Xuân, Ất Mộc dư khí 300)
    let c = cast_pillars(&geo, &ax, (MAU, THIN), (BINH, THIN), (GIAP, DAN), (QUY, DAU));
    assert!(c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.month_phase_vi.contains("Tứ Mộ"));
    assert!(c.strength_breakdown.dac_dia);
}

#[test]
fn golden_09_tu_mo_mui_hoa_dac_lenh_du_khi() {
    let (geo, ax) = load_fixture();
    // Canh Thân / Quý Mùi / Bính Ngọ / Giáp Ngọ — Bính sinh tháng Mùi (Quý Hạ, Đinh Hỏa dư khí 300)
    let c = cast_pillars(&geo, &ax, (CANH, THAN), (QUY, MUI), (BINH, NGO), (GIAP, NGO));
    assert!(c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.month_phase_vi.contains("Tứ Mộ"));
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_10_tu_mo_suu_thuy_dac_lenh_du_khi() {
    let (geo, ax) = load_fixture();
    // Canh Thân / Kỷ Sửu / Quý Hợi / Nhâm Tý — Quý sinh tháng Sửu (Quý Đông, Quý Thủy dư khí 300)
    let c = cast_pillars(&geo, &ax, (CANH, THAN), (KY, SUU), (QUY, HOI), (NHAM, TY));
    assert!(c.strength_breakdown.dac_lenh);
    assert!(c.strength_breakdown.month_phase_vi.contains("Tứ Mộ"));
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
}

#[test]
fn golden_11_tu_mo_tuat_thuy_that_lenh_tao_tho() {
    let (geo, ax) = load_fixture();
    // Mậu Ngọ / Nhâm Tuất / Quý Mùi / Đinh Tỵ — Quý sinh tháng Tuất (Táo Thổ khắc Thủy, không Đắc Lệnh)
    let c = cast_pillars(&geo, &ax, (MAU, NGO), (NHAM, TUAT), (QUY, MUI), (DINH, TI));
    assert!(!c.strength_breakdown.dac_lenh);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanNhuoc);
}

#[test]
fn golden_12_than_nhuoc_tai_da_than_yeu() {
    let (geo, ax) = load_fixture();
    // Mậu Thìn / Tân Dậu / Giáp Tuất / Kỷ Tỵ — Giáp sinh tháng Dậu, Tài Thổ + Quan Kim áp đảo,
    // có 1 chút Ấn/căn yếu không đủ Tòng nhưng chắc chắn Thân Nhược
    let c = cast_pillars(&geo, &ax, (MAU, THIN), (TAN, DAU), (GIAP, TUAT), (KY, TI));
    assert!(!c.strength_breakdown.dac_lenh);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanNhuoc);
    assert!(
        c.phu_uc_dung_than.dung_than_element_vi == "Thủy"
            || c.phu_uc_dung_than.dung_than_element_vi == "Mộc"
    );
}

#[test]
fn golden_13_than_nhuoc_thuc_thuong_tiet_khi() {
    let (geo, ax) = load_fixture();
    // Giáp Dần / Đinh Mão / Nhâm Ngọ / Bính Ngọ — Nhâm sinh tháng Mão, Mộc Hỏa quá vượng tiết hao
    let c = cast_pillars(&geo, &ax, (GIAP, DAN), (DINH, MAO), (NHAM, NGO), (BINH, NGO));
    assert!(!c.strength_breakdown.dac_lenh);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanNhuoc);
    assert!(c.strength_breakdown.effective_day_master_score_bps <= 3000);
}

#[test]
fn golden_14_tong_tai_cach() {
    let (geo, ax) = load_fixture();
    // Mậu Tuất / Kỷ Mùi / Giáp Tuất / Mậu Ngọ — Giáp không gốc, không trợ, Thổ Tài áp đảo (>42%)
    let c = cast_pillars(&geo, &ax, (MAU, TUAT), (KY, MUI), (GIAP, TUAT), (MAU, NGO));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(!c.strength_breakdown.dac_dia);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanNhuoc);
    assert_eq!(c.strength_breakdown.special_pattern, BaziSpecialPattern::TongTai);
}

#[test]
fn golden_15_tong_sat_cach() {
    let (geo, ax) = load_fixture();
    // Canh Thân / Tân Dậu / Ất Tỵ / Tân Tỵ — Ất không gốc không trợ, Kim Sát áp đảo
    let c = cast_pillars(&geo, &ax, (CANH, THAN), (TAN, DAU), (AT, TI), (TAN, TI));
    assert!(!c.strength_breakdown.dac_lenh);
    assert!(!c.strength_breakdown.dac_dia);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanNhuoc);
    assert_eq!(c.strength_breakdown.special_pattern, BaziSpecialPattern::TongSat);
}

#[test]
fn golden_16_chuyen_vuong_tong_vuong_cach() {
    let (geo, ax) = load_fixture();
    // Giáp Dần / Đinh Mão / Giáp Dần / Ất Hợi — Mộc cực vượng, không có Kim Quan Sát
    let c = cast_pillars(&geo, &ax, (GIAP, DAN), (DINH, MAO), (GIAP, DAN), (AT, HOI));
    assert!(c.strength_breakdown.dac_lenh);
    assert_eq!(c.strength_class, BaziStrengthClass::ThanVuong);
    assert!(matches!(
        c.strength_breakdown.special_pattern,
        BaziSpecialPattern::TongVuong | BaziSpecialPattern::ChuyenVuong
    ));
}

#[test]
fn golden_17_can_bang_borderline() {
    let (geo, ax) = load_fixture();
    // Canh Thân / Kỷ Mão / Giáp Ngọ / Quý Dậu — Mộc đắc lệnh Mão nhưng gặp Kim Tài Hỏa xung tiết cân bằng
    let c = cast_pillars(&geo, &ax, (CANH, THAN), (KY, MAO), (GIAP, NGO), (QUY, DAU));
    let eff = c.strength_breakdown.effective_day_master_score_bps;
    assert!(
        (4401..=5199).contains(&eff),
        "expected borderline CanBang score in 4401..5199, got {eff} (raw={}, adj={})",
        c.day_master_score_bps,
        c.strength_breakdown.interaction_adjustment_bps
    );
    assert_eq!(c.strength_class, BaziStrengthClass::CanBang);
}
