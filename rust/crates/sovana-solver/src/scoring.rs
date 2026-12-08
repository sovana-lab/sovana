//! Deterministic expert palace scoring (12 Ziwei palaces, natal + Lưu Niên delta)
//! matching `packages/solver/src/scoring.ts` bit-for-bit.

use crate::types::{ExpertPalaceScore, ExpertScoreTierVi};
use sovana_east::{SihuaTransform, ZiweiChartIR, ZiweiPalaceIR, ZiweiStarCategory, ZiweiStarIR};
use sovana_geo_time::js_round;
use std::collections::HashSet;

pub const CAT_AUX_STARS: &[&str] = &[
    "Lộc Tồn",
    "Thiên Mã",
    "Tả Phụ",
    "Hữu Bật",
    "Văn Xương",
    "Văn Khúc",
    "Thiên Khôi",
    "Thiên Việt",
    "Hồng Loan",
    "Thiên Hỷ",
    "Thiên Quan",
    "Thiên Phúc",
    "Long Trì",
    "Phượng Các",
    "Quốc Ấn",
    "Đường Phù",
    "Hóa Lộc",
    "Hóa Quyền",
    "Hóa Khoa",
    "Ân Quang",
    "Thiên Quý",
    "Tam Thai",
    "Bát Tọa",
    "Thai Phụ",
    "Phong Cáo",
    "Thiên Tài",
    "Thiên Thọ",
    "Giải Thần",
    "Thiên Giải",
    "Địa Giải",
];

pub const SAT_AUX_STARS: &[&str] = &[
    "Kình Dương",
    "Đà La",
    "Hỏa Tinh",
    "Linh Tinh",
    "Địa Không",
    "Địa Kiếp",
    "Thiên Hình",
    "Thiên Riêu",
    "Đại Hao",
    "Tiểu Hao",
    "Cô Thần",
    "Quả Tú",
    "Phục Binh",
    "Kiếp Sát",
    "Thiên Không",
    "Bạch Hổ",
    "Tang Môn",
    "Thiên Khốc",
    "Thiên Hư",
    "Quan Phù",
    "Điếu Khách",
    "Phá Toái",
    "Hóa Kỵ",
];

pub const STRONG_SAT_STARS: &[&str] = &[
    "Kình Dương",
    "Đà La",
    "Hỏa Tinh",
    "Linh Tinh",
    "Địa Không",
    "Địa Kiếp",
    "Thiên Hình",
    "Đại Hao",
];

const TOP_CAT_STARS: &[&str] = &["Lộc Tồn", "Tả Phụ", "Hữu Bật", "Thiên Khôi", "Thiên Việt"];

#[inline]
fn clamp_score(v: f64, lo: i64, hi: i64) -> i64 {
    js_round(v).clamp(lo, hi)
}

#[inline]
fn brightness_weight(brightness: Option<&str>) -> f64 {
    match brightness {
        Some("Miếu") => 14.0,
        Some("Vượng") => 10.0,
        Some("Đắc") => 6.0,
        Some("Hãm") => -10.0,
        _ => 0.0,
    }
}

pub fn get_effective_major_stars(palace: &ZiweiPalaceIR) -> &[ZiweiStarIR] {
    if palace.vo_chinh_dieu {
        &palace.borrowed_major_stars
    } else {
        &palace.major_stars
    }
}

pub fn score_tier_from_number(score: i64) -> ExpertScoreTierVi {
    if score >= 82 {
        ExpertScoreTierVi::DaiCat
    } else if score >= 70 {
        ExpertScoreTierVi::ThuanLoi
    } else if score >= 56 {
        ExpertScoreTierVi::TrungHoa
    } else if score >= 45 {
        ExpertScoreTierVi::CanLuuTam
    } else {
        ExpertScoreTierVi::BaoDong
    }
}

fn fmt_star(s: &ZiweiStarIR) -> String {
    match s.brightness.as_deref().filter(|b| !b.is_empty()) {
        Some(b) => format!("{} ({b})", s.name),
        None => s.name.clone(),
    }
}

fn unique_ordered<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item) {
            out.push(item.to_string());
        }
    }
    out
}

struct RawPalaceDelta {
    natal_delta: f64,
    transit_delta: f64,
    cat_stars: Vec<String>,
    sat_stars: Vec<String>,
}

fn raw_palace_delta(
    palace: &ZiweiPalaceIR,
    active_sihua: &[Vec<SihuaTransform>; 12],
) -> RawPalaceDelta {
    let effective_majors = get_effective_major_stars(palace);
    let mut major_sum = 0.0_f64;
    let mut has_ham_major = false;

    if !effective_majors.is_empty() {
        for st in effective_majors {
            if st.brightness.as_deref() == Some("Hãm") {
                has_ham_major = true;
            }
            major_sum += brightness_weight(st.brightness.as_deref());
        }
        major_sum /= effective_majors.len() as f64;
        if palace.vo_chinh_dieu {
            major_sum *= 0.8;
            major_sum += if !palace.tam_khong_types.is_empty() {
                3.0
            } else {
                -4.0
            };
        }
    } else {
        major_sum = -4.0;
    }

    let mut aux_delta = 0.0_f64;
    let mut cat_stars_raw: Vec<&str> = Vec::new();
    let mut sat_stars_raw: Vec<&str> = Vec::new();

    for st in palace.major_stars.iter().chain(palace.minor_stars.iter()) {
        match st.sihua_transform {
            Some(SihuaTransform::HoaLoc) => aux_delta += 9.0,
            Some(SihuaTransform::HoaKhoa) => aux_delta += 7.0,
            Some(SihuaTransform::HoaQuyen) => aux_delta += 6.0,
            Some(SihuaTransform::HoaKy) => aux_delta -= 11.0,
            None => {}
        }

        if st.category == ZiweiStarCategory::Major {
            continue;
        }

        if CAT_AUX_STARS.contains(&st.name.as_str()) {
            cat_stars_raw.push(&st.name);
            aux_delta += if TOP_CAT_STARS.contains(&st.name.as_str()) {
                5.0
            } else {
                3.0
            };
        } else if SAT_AUX_STARS.contains(&st.name.as_str()) {
            sat_stars_raw.push(&st.name);
            let mitigated = matches!(st.brightness.as_deref(), Some("Miếu" | "Đắc"));
            aux_delta -= if STRONG_SAT_STARS.contains(&st.name.as_str()) {
                if mitigated { 3.0 } else { 6.5 }
            } else if mitigated {
                1.5
            } else {
                3.0
            };
        }
    }

    aux_delta = aux_delta.clamp(-22.0, 22.0);

    let mut transit_delta = 0.0_f64;
    for tr in &active_sihua[palace.branch_index] {
        match tr {
            SihuaTransform::HoaLoc => transit_delta += 4.0,
            SihuaTransform::HoaKhoa => transit_delta += 3.0,
            SihuaTransform::HoaQuyen => transit_delta += 2.0,
            SihuaTransform::HoaKy => transit_delta -= 6.0,
        }
    }

    let mut tt_delta = 0.0_f64;
    if palace.tuan_trung || palace.triet_lo {
        let strong_sat_count = sat_stars_raw
            .iter()
            .filter(|&&s| STRONG_SAT_STARS.contains(&s))
            .count();
        if has_ham_major || strong_sat_count >= 2 {
            tt_delta += 4.0;
        } else if major_sum >= 8.0 {
            tt_delta -= 5.0;
        } else {
            tt_delta -= 2.0;
        }
    }

    RawPalaceDelta {
        natal_delta: major_sum + aux_delta + tt_delta,
        transit_delta,
        cat_stars: unique_ordered(cat_stars_raw),
        sat_stars: unique_ordered(sat_stars_raw),
    }
}

fn build_palace_short_summary(
    palace: &ZiweiPalaceIR,
    tier_vi: ExpertScoreTierVi,
    effective_majors: &[ZiweiStarIR],
    cat_stars: &[String],
    sat_stars: &[String],
) -> String {
    let star_text = if effective_majors.is_empty() {
        "Vô Chính Diệu".to_string()
    } else {
        effective_majors
            .iter()
            .map(fmt_star)
            .collect::<Vec<_>>()
            .join(" – ")
    };
    let vcd_prefix = if palace.vo_chinh_dieu {
        format!("Vô Chính Diệu (mượn {star_text})")
    } else {
        star_text
    };
    let tt_note = if palace.tuan_trung && palace.triet_lo {
        ", gặp cả Tuần lẫn Triệt nên khởi đầu chậm mà chắc"
    } else if palace.triet_lo {
        ", có Triệt án ngữ nên cần kiên nhẫn trước tuổi 30"
    } else if palace.tuan_trung {
        ", có Tuần điều tiết nên vận tiến từng bước"
    } else {
        ""
    };
    let good_note = if cat_stars.is_empty() {
        String::new()
    } else {
        let take = cat_stars.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        format!(" · Cát: {take}")
    };
    let risk_note = if sat_stars.is_empty() {
        String::new()
    } else {
        let take = sat_stars.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        format!(" · Lưu tâm: {take}")
    };

    match tier_vi {
        ExpertScoreTierVi::DaiCat | ExpertScoreTierVi::ThuanLoi => {
            format!("{vcd_prefix}{tt_note}{good_note}{risk_note} — nền tảng sáng, dễ phát huy.")
        }
        ExpertScoreTierVi::BaoDong | ExpertScoreTierVi::CanLuuTam => {
            format!("{vcd_prefix}{tt_note}{risk_note}{good_note} — dễ có biến động, cần đi chậm.")
        }
        ExpertScoreTierVi::TrungHoa => {
            format!("{vcd_prefix}{tt_note}{good_note}{risk_note} — vận khí cân bằng.")
        }
    }
}

pub fn compute_expert_palace_scores(sheet: &ZiweiChartIR) -> Vec<ExpertPalaceScore> {
    let mut active_sihua: [Vec<SihuaTransform>; 12] = Default::default();
    if let Some(ln) = &sheet.luu_nien {
        for sh in &ln.luu_nien_sihua {
            if sh.branch_index < 12 {
                active_sihua[sh.branch_index].push(sh.transform);
            }
        }
    }

    let base_raw: Vec<RawPalaceDelta> = sheet
        .palaces
        .iter()
        .map(|p| raw_palace_delta(p, &active_sihua))
        .collect();
    let annual_year = sheet.luu_nien.as_ref().map(|ln| ln.target_year);

    sheet
        .palaces
        .iter()
        .enumerate()
        .map(|(idx, palace)| {
            let opp_idx = (idx + 6) % 12;
            let tri1_idx = (idx + 4) % 12;
            let tri2_idx = (idx + 8) % 12;

            let self_natal = base_raw[idx].natal_delta;
            let opp_natal = base_raw[opp_idx].natal_delta;
            let tri_natal = (base_raw[tri1_idx].natal_delta + base_raw[tri2_idx].natal_delta) / 2.0;

            let score = clamp_score(
                64.0 + self_natal + opp_natal * 0.25 + tri_natal * 0.18,
                25,
                98,
            );
            let tier_vi = score_tier_from_number(score);

            let annual_delta = if sheet.luu_nien.is_some() {
                let self_transit = base_raw[idx].transit_delta;
                let opp_transit = base_raw[opp_idx].transit_delta;
                let tri_transit =
                    (base_raw[tri1_idx].transit_delta + base_raw[tri2_idx].transit_delta) / 2.0;
                js_round(self_transit + opp_transit * 0.25 + tri_transit * 0.18)
            } else {
                0
            };
            let annual_score = clamp_score((score + annual_delta) as f64, 25, 98);

            let mut external_supports = Vec::new();
            let mut external_pressures = Vec::new();
            for (neighbor_idx, rel_label) in [
                (opp_idx, "Xung chiếu"),
                (tri1_idx, "Tam hợp"),
                (tri2_idx, "Tam hợp"),
            ] {
                let np = &sheet.palaces[neighbor_idx];
                let good: Vec<&str> = base_raw[neighbor_idx]
                    .cat_stars
                    .iter()
                    .take(2)
                    .map(|s| s.as_str())
                    .collect();
                let bad: Vec<&str> = base_raw[neighbor_idx]
                    .sat_stars
                    .iter()
                    .filter(|s| STRONG_SAT_STARS.contains(&s.as_str()) || s.as_str() == "Hóa Kỵ")
                    .take(2)
                    .map(|s| s.as_str())
                    .collect();
                if !good.is_empty() {
                    external_supports.push(format!("{rel_label} {}: {}", np.branch_vi, good.join(", ")));
                }
                if !bad.is_empty() {
                    external_pressures.push(format!("{rel_label} {}: {}", np.branch_vi, bad.join(", ")));
                }
            }
            external_supports.truncate(2);
            external_pressures.truncate(2);

            let effective_majors = get_effective_major_stars(palace);
            let mut tuan_triet_flags = Vec::new();
            if palace.tuan_trung {
                tuan_triet_flags.push("Tuần".to_string());
            }
            if palace.triet_lo {
                tuan_triet_flags.push("Triệt".to_string());
            }

            let summary_vi = build_palace_short_summary(
                palace,
                tier_vi,
                effective_majors,
                &base_raw[idx].cat_stars,
                &base_raw[idx].sat_stars,
            );

            ExpertPalaceScore {
                branch_index: palace.branch_index,
                branch_vi: palace.branch_vi.clone(),
                palace_name: palace.palace_name.clone(),
                score,
                tier_vi,
                annual_year,
                annual_delta,
                annual_score,
                is_vo_chinh_dieu: palace.vo_chinh_dieu,
                effective_major_stars: effective_majors.iter().map(fmt_star).collect(),
                cat_stars: base_raw[idx].cat_stars.iter().take(4).cloned().collect(),
                sat_stars: base_raw[idx].sat_stars.iter().take(4).cloned().collect(),
                external_supports,
                external_pressures,
                tuan_triet_flags,
                summary_vi,
            }
        })
        .collect()
}
