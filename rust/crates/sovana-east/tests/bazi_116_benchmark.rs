//! 116 Classical Bazi Golden Cases Benchmark & Calibration Harness.
//! Reads `tools/ultra_research/staged/golden_bazi_cases.jsonl` (or `BAZI_116_JSONL`),
//! evaluates every case through `cast_bazi_chart` with the exact 4 pillars,
//! and optionally dumps detailed JSON results to `BAZI_116_OUT_JSON`.

use serde::{Deserialize, Serialize};
use sovana_east::{
    BaziSpecialPattern, BaziStrengthClass, Gender, cast_bazi_chart, parse_bazi_axiom,
};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery,
    NormalizeBirthInput, PillarPair,
};
use std::collections::HashMap;
use std::path::PathBuf;

const STEMS_ZH: [char; 10] = ['甲', '乙', '丙', '丁', '戊', '己', '庚', '辛', '壬', '癸'];
const BRANCHES_ZH: [char; 12] = ['子', '丑', '寅', '卯', '辰', '巳', '午', '未', '申', '酉', '戌', '亥'];

#[derive(Deserialize)]
struct PillarsZh {
    year: String,
    month: String,
    day: String,
    hour: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoldenCase {
    id: String,
    pillars: PillarsZh,
    gender: String,
    expected_strength: String,
    classical_source: String,
    #[serde(default)]
    notes: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EvalRow {
    id: String,
    pillars: [String; 4],
    gender: String,
    expected_strength: String,
    predicted_strength_class: String,
    predicted_special_pattern: String,
    day_master_score_bps: i64,
    interaction_adjustment_bps: i64,
    effective_day_master_score_bps: i64,
    dac_lenh: bool,
    dac_dia: bool,
    dac_tro: bool,
    month_phase_vi: String,
    rooted_positions: Vec<String>,
    element_scores_bps: HashMap<String, i64>,
    classical_source: String,
    notes: String,
}

fn parse_zh_pillar(s: &str) -> (i64, i64) {
    let mut chars = s.chars();
    let st = chars.next().expect("stem char");
    let br = chars.next().expect("branch char");
    let si = STEMS_ZH
        .iter()
        .position(|&c| c == st)
        .unwrap_or_else(|| panic!("unknown stem {st} in {s}")) as i64;
    let bi = BRANCHES_ZH
        .iter()
        .position(|&c| c == br)
        .unwrap_or_else(|| panic!("unknown branch {br} in {s}")) as i64;
    (si, bi)
}

fn strength_str(c: BaziStrengthClass) -> &'static str {
    match c {
        BaziStrengthClass::ThanVuong => "THAN_VUONG",
        BaziStrengthClass::ThanNhuoc => "THAN_NHUOC",
        BaziStrengthClass::CanBang => "CAN_BANG",
    }
}

fn pattern_str(p: BaziSpecialPattern) -> &'static str {
    match p {
        BaziSpecialPattern::None => "NONE",
        BaziSpecialPattern::TongTai => "TONG_TAI",
        BaziSpecialPattern::TongSat => "TONG_SAT",
        BaziSpecialPattern::TongNhi => "TONG_NHI",
        BaziSpecialPattern::TongVuong => "TONG_VUONG",
        BaziSpecialPattern::ChuyenVuong => "CHUYEN_VUONG",
    }
}

fn sovana_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn benchmark_116_classical_bazi_cases() {
    let root = sovana_root();
    let jsonl_path = std::env::var("BAZI_116_JSONL")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("../tools/ultra_research/staged/golden_bazi_cases.jsonl"));

    if !jsonl_path.exists() {
        eprintln!(
            "[bazi_116_benchmark] Skipping: {} not found",
            jsonl_path.display()
        );
        return;
    }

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

    let base_temporal = geo_ctx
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

    let content = std::fs::read_to_string(&jsonl_path).expect("read jsonl");
    let mut rows = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let case: GoldenCase = serde_json::from_str(trimmed).expect("parse case");
        let y = parse_zh_pillar(&case.pillars.year);
        let m = parse_zh_pillar(&case.pillars.month);
        let d = parse_zh_pillar(&case.pillars.day);
        let h = parse_zh_pillar(&case.pillars.hour);

        let mut temporal = base_temporal.clone();
        temporal.pillars.bazi_year_pillar = PillarPair::new(y.0, y.1);
        temporal.pillars.bazi_month_pillar = PillarPair::new(m.0, m.1);
        temporal.pillars.day_pillar = PillarPair::new(d.0, d.1);
        temporal.pillars.hour_pillar = PillarPair::new(h.0, h.1);

        let gender = if case.gender.eq_ignore_ascii_case("female") {
            Gender::Female
        } else {
            Gender::Male
        };

        let chart = cast_bazi_chart(&geo_ctx.ephemeris, &bazi_ax, &temporal, gender, None)
            .expect("cast_bazi_chart");
        assert_eq!(
            chart.strength_class,
            chart.strength_breakdown.effective_strength_class
        );

        rows.push(EvalRow {
            id: case.id,
            pillars: [
                case.pillars.year,
                case.pillars.month,
                case.pillars.day,
                case.pillars.hour,
            ],
            gender: case.gender,
            expected_strength: case.expected_strength,
            predicted_strength_class: strength_str(chart.strength_class).to_string(),
            predicted_special_pattern: pattern_str(chart.strength_breakdown.special_pattern)
                .to_string(),
            day_master_score_bps: chart.day_master_score_bps,
            interaction_adjustment_bps: chart.strength_breakdown.interaction_adjustment_bps,
            effective_day_master_score_bps: chart
                .strength_breakdown
                .effective_day_master_score_bps,
            dac_lenh: chart.strength_breakdown.dac_lenh,
            dac_dia: chart.strength_breakdown.dac_dia,
            dac_tro: chart.strength_breakdown.dac_tro,
            month_phase_vi: chart.strength_breakdown.month_phase_vi,
            rooted_positions: chart.strength_breakdown.rooted_positions,
            element_scores_bps: chart.element_scores_bps,
            classical_source: case.classical_source,
            notes: case.notes,
        });
    }

    assert_eq!(rows.len(), 116, "expected 116 golden bazi cases");

    if let Ok(out_path) = std::env::var("BAZI_116_OUT_JSON") {
        let json = serde_json::to_string_pretty(&rows).expect("serialize rows");
        std::fs::write(&out_path, json).expect("write BAZI_116_OUT_JSON");
    }
}
