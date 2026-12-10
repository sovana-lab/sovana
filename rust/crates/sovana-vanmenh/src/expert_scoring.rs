//! Pure-Rust 1:1 port of `vanmenh/api/_lib/expertScoring.ts`.
//!
//! Includes:
//! - Non-Masking Malefic Cap & "Cát trung tàng Sát" detector (`compute_expert_palace_scores_capped`)
//! - Tử Huyệt risk alert (`detect_tu_huyet_alert`)
//! - Past 3-year retrodictive checks (`compute_past_three_years`)
//! - 12-month lunar fortune wave (`compute_monthly_fortune_wave`)
//! - Annual transit summary (`compute_annual_transit_summary`)
//! - BaZi strength consistency assessment & rule consistency filter
//! - Structural pattern & Tam Phương Tứ Chính hierarchy ranker (`rank_structural_hierarchy`)

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sovana_east::EastContext;
use sovana_east::types::{
    BaziStrengthClass, DinhTapPolarity, Gender, MultiLayerSihuaOptions, SihuaTransform,
    ZiweiChartIR, ZiweiMultiLayerSihuaIR, ZiweiPalaceIR, ZiweiPatternLevel, ZiweiSilo,
    ZiweiStructuredPatternIR,
};
use sovana_geo_time::{NormalizedBirthTemporal, js_round};
use sovana_solver::scoring::{
    compute_expert_palace_scores as compute_base_expert_palace_scores, get_effective_major_stars,
    score_tier_from_number,
};
use sovana_solver::types::ExpertScoreTierVi;
use std::collections::{HashMap, HashSet};

#[inline]
fn clamp_i64(v: i64, lo: i64, hi: i64) -> i64 {
    v.clamp(lo, hi)
}

#[inline]
fn is_strong_brightness(b: Option<&str>) -> bool {
    let Some(s) = b.map(str::trim) else {
        return false;
    };
    let lower = s.to_lowercase();
    lower.starts_with("miếu")
        || lower.starts_with("vượng")
        || lower.starts_with('m')
        || lower.starts_with('v')
}

#[inline]
fn is_ham_brightness(b: Option<&str>) -> bool {
    let Some(s) = b.map(str::trim) else {
        return false;
    };
    let lower = s.to_lowercase();
    lower.starts_with("hãm") || lower.starts_with('h')
}

#[inline]
fn is_sensitive_malefic_palace(name: &str) -> bool {
    matches!(
        name,
        "Phu Thê" | "Phúc Đức" | "Mệnh" | "Tài Bạch" | "Tật Ách"
    )
}

#[inline]
pub fn is_strong_sat_star(name: &str) -> bool {
    matches!(
        name,
        "Địa Không"
            | "Địa Kiếp"
            | "Kình Dương"
            | "Đà La"
            | "Hỏa Tinh"
            | "Linh Tinh"
            | "Thiên Hình"
            | "Kiếp Sát"
    )
}

#[inline]
fn is_luc_sat_star(name: &str) -> bool {
    matches!(
        name,
        "Địa Không" | "Địa Kiếp" | "Kình Dương" | "Đà La" | "Hỏa Tinh" | "Linh Tinh"
    )
}

fn sihua_label(t: SihuaTransform) -> &'static str {
    match t {
        SihuaTransform::HoaLoc => "Hóa Lộc",
        SihuaTransform::HoaQuyen => "Hóa Quyền",
        SihuaTransform::HoaKhoa => "Hóa Khoa",
        SihuaTransform::HoaKy => "Hóa Kỵ",
    }
}

fn pattern_level_str(lvl: ZiweiPatternLevel) -> &'static str {
    match lvl {
        ZiweiPatternLevel::ThuongCach => "THUONG_CACH",
        ZiweiPatternLevel::CatCach => "CAT_CACH",
        ZiweiPatternLevel::TrungCach => "TRUNG_CACH",
        ZiweiPatternLevel::PhaCach => "PHA_CACH",
        ZiweiPatternLevel::CanhBao => "CANH_BAO",
    }
}

fn pattern_level_rank(lvl: ZiweiPatternLevel) -> usize {
    match lvl {
        ZiweiPatternLevel::ThuongCach => 0,
        ZiweiPatternLevel::PhaCach => 1,
        ZiweiPatternLevel::CanhBao => 2,
        ZiweiPatternLevel::CatCach => 3,
        ZiweiPatternLevel::TrungCach => 9,
    }
}

fn palace_risk_remedy(palace_name: &str) -> &'static str {
    match palace_name {
        "Mệnh" => "Giữ nhịp quyết định điềm tĩnh, tránh nóng vội khi gặp áp lực.",
        "Phụ Mẫu" => "Quan tâm sức khỏe cha mẹ và giữ giao tiếp mềm mỏng với cấp trên.",
        "Phúc Đức" => "Ưu tiên ngủ đủ, giải tỏa căng thẳng định kỳ và tránh thị phi.",
        "Điền Trạch" => "Kiểm tra kỹ giấy tờ pháp lý trước khi mua bán nhà đất.",
        "Quan Lộc" => "Làm việc theo quy trình rõ ràng, lưu văn bản và tránh ôm đồm.",
        "Nô Bộc" => "Thận trọng khi cho vay mượn, bảo lãnh hoặc hùn hạp làm ăn.",
        "Thiên Di" => "Chuẩn bị kế hoạch dự phòng khi đi xa và giữ lời nói chuẩn mực.",
        "Tật Ách" => "Khám sức khỏe định kỳ, điều chỉnh giờ ngủ và ăn uống điều độ.",
        "Tài Bạch" => "Giữ quỹ dự phòng tối thiểu 6 tháng, tránh lướt sóng hay vay nợ quá sức.",
        "Tử Tức" => "Kiên nhẫn lắng nghe con cái, đồng hành nhẹ nhàng thay vì áp đặt.",
        "Phu Thê" => "Tìm hiểu kỹ trước khi cam kết, ưu tiên đối thoại thẳng thắn.",
        "Huynh Đệ" => "Minh bạch ranh giới tài chính giữa anh em, tránh đứng ra vay hộ.",
        _ => "Chủ động quản trị rủi ro, đi chậm ở các quyết định lớn và giữ quỹ dự phòng an toàn.",
    }
}

fn palace_year_theme(palace_name: &str) -> &'static str {
    match palace_name {
        "Mệnh" => "định hướng cá nhân",
        "Phụ Mẫu" => "gia đình & giấy tờ",
        "Phúc Đức" => "tinh thần & nghỉ ngơi",
        "Điền Trạch" => "nhà cửa & tài sản",
        "Quan Lộc" => "công việc & học tập",
        "Nô Bộc" => "đồng nghiệp & hợp tác",
        "Thiên Di" => "di chuyển & giao tiếp",
        "Tật Ách" => "sức khỏe & sinh hoạt",
        "Tài Bạch" => "thu chi & dòng tiền",
        "Tử Tức" => "con cái & sáng tạo",
        "Phu Thê" => "tình cảm & gia đạo",
        "Huynh Đệ" => "anh em & bạn thân",
        _ => "nhịp sống thường ngày",
    }
}

fn palace_plain_domain(palace_name: &str) -> &'static str {
    match palace_name {
        "Mệnh" => "định hướng cá nhân",
        "Phụ Mẫu" => "gia đình & giấy tờ",
        "Phúc Đức" => "tinh thần & nghỉ ngơi",
        "Điền Trạch" => "nhà cửa & tài sản",
        "Quan Lộc" => "công việc & học tập",
        "Nô Bộc" => "đồng nghiệp & hợp tác",
        "Thiên Di" => "di chuyển & giao tiếp",
        "Tật Ách" => "sức khỏe & sinh hoạt",
        "Tài Bạch" => "thu chi & dòng tiền",
        "Tử Tức" => "con cái & sáng tạo",
        "Phu Thê" => "tình cảm & gia đạo",
        "Huynh Đệ" => "anh em & bạn thân",
        _ => "định hướng chung",
    }
}

struct MonthActions {
    do1: &'static str,
    do2: &'static str,
    dont1: &'static str,
    dont2: &'static str,
}

fn month_action_by_palace(palace_name: &str) -> MonthActions {
    match palace_name {
        "Phụ Mẫu" => MonthActions {
            do1: "Hoàn tất giấy tờ, trao đổi rõ.",
            do2: "Quan tâm sức khỏe gia đình.",
            dont1: "Tránh tranh cãi, ký vội.",
            dont2: "Tránh quyết định vội.",
        },
        "Phúc Đức" => MonthActions {
            do1: "Nghỉ ngơi đều, giữ tinh thần.",
            do2: "Giữ kỷ luật kế hoạch.",
            dont1: "Tránh thức khuya, lo nghĩ.",
            dont2: "Tránh tranh cãi không cần thiết.",
        },
        "Điền Trạch" => MonthActions {
            do1: "Kiểm kỹ pháp lý nhà đất.",
            do2: "Giữ quỹ dự phòng an toàn.",
            dont1: "Tránh cọc thiếu giấy tờ.",
            dont2: "Tránh quyết định vội.",
        },
        "Quan Lộc" => MonthActions {
            do1: "Bàn giao kết quả rõ ràng.",
            do2: "Giữ kỷ luật kế hoạch.",
            dont1: "Tránh ôm việc quá sức.",
            dont2: "Tránh quyết định vội.",
        },
        "Nô Bộc" => MonthActions {
            do1: "Kết nối cộng sự tin cậy.",
            do2: "Rà soát kỹ trước khi chốt.",
            dont1: "Tránh cho vay, bảo lãnh.",
            dont2: "Tránh tranh cãi không cần thiết.",
        },
        "Thiên Di" => MonthActions {
            do1: "Chủ động gặp đối tác mới.",
            do2: "Rà soát kỹ trước khi chốt.",
            dont1: "Tránh đi vội, giữ an toàn.",
            dont2: "Tránh quyết định vội.",
        },
        "Tật Ách" => MonthActions {
            do1: "Ưu tiên giấc ngủ, khám sớm.",
            do2: "Quan tâm sức khỏe gia đình.",
            dont1: "Tránh thức khuya, bỏ bữa.",
            dont2: "Tránh ôm việc quá sức.",
        },
        "Tài Bạch" => MonthActions {
            do1: "Rà soát thu chi, giữ quỹ.",
            do2: "Giữ quỹ dự phòng an toàn.",
            dont1: "Tránh vay nợ, lướt sóng.",
            dont2: "Tránh quyết định vội.",
        },
        "Tử Tức" => MonthActions {
            do1: "Dành thời gian cho gia đình.",
            do2: "Quan tâm sức khỏe gia đình.",
            dont1: "Tránh nóng nảy, áp đặt.",
            dont2: "Tránh tranh cãi không cần thiết.",
        },
        "Phu Thê" => MonthActions {
            do1: "Trò chuyện thẳng thắn.",
            do2: "Giữ kỷ luật kế hoạch.",
            dont1: "Tránh nóng nảy, áp đặt.",
            dont2: "Tránh tranh cãi không cần thiết.",
        },
        "Huynh Đệ" => MonthActions {
            do1: "Giữ hòa nhã, minh bạch tiền.",
            do2: "Rà soát kỹ trước khi chốt.",
            dont1: "Tránh cho vay, bảo lãnh.",
            dont2: "Tránh tranh cãi không cần thiết.",
        },
        _ => MonthActions {
            do1: "Chốt mục tiêu cốt lõi.",
            do2: "Giữ kỷ luật kế hoạch.",
            dont1: "Tránh ôm việc quá sức.",
            dont2: "Tránh quyết định vội.",
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VanmenhExpertPalaceScore {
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cat_trung_tang_sat_vi: Option<Option<String>>,
}

/// Non-Masking Malefic Cap & "Cát trung tàng Sát" detector on top of `sovana-solver` base scores.
pub fn compute_expert_palace_scores_capped(sheet: &ZiweiChartIR) -> Vec<VanmenhExpertPalaceScore> {
    let base_scores = compute_base_expert_palace_scores(sheet);
    base_scores
        .into_iter()
        .map(|entry| {
            let mut out = VanmenhExpertPalaceScore {
                branch_index: entry.branch_index,
                branch_vi: entry.branch_vi,
                palace_name: entry.palace_name,
                score: entry.score,
                tier_vi: entry.tier_vi,
                annual_year: entry.annual_year,
                annual_delta: entry.annual_delta,
                annual_score: entry.annual_score,
                is_vo_chinh_dieu: entry.is_vo_chinh_dieu,
                effective_major_stars: entry.effective_major_stars,
                cat_stars: entry.cat_stars,
                sat_stars: entry.sat_stars,
                external_supports: entry.external_supports,
                external_pressures: entry.external_pressures,
                tuan_triet_flags: entry.tuan_triet_flags,
                summary_vi: entry.summary_vi,
                cat_trung_tang_sat_vi: None,
            };

            let Some(palace) = sheet.palaces.get(out.branch_index) else {
                return out;
            };

            let minor_names: HashSet<&str> =
                palace.minor_stars.iter().map(|s| s.name.as_str()).collect();
            let has_dia_khong = minor_names.contains("Địa Không");
            let has_dia_kiep = minor_names.contains("Địa Kiếp");
            let khong_kiep_count = usize::from(has_dia_khong) + usize::from(has_dia_kiep);

            let kinh_da_stars: Vec<_> = palace
                .minor_stars
                .iter()
                .filter(|s| s.name == "Kình Dương" || s.name == "Đà La")
                .collect();
            let has_kinh_da = !kinh_da_stars.is_empty();
            let has_kinh_da_ham = kinh_da_stars
                .iter()
                .any(|s| is_ham_brightness(s.brightness.as_deref()));
            let has_thien_hinh = minor_names.contains("Thiên Hình");
            let has_co_qua = minor_names.contains("Cô Thần") || minor_names.contains("Quả Tú");
            let has_hoa_linh =
                minor_names.contains("Hỏa Tinh") || minor_names.contains("Linh Tinh");
            let has_hoa_ky = palace
                .major_stars
                .iter()
                .chain(palace.minor_stars.iter())
                .any(|s| s.sihua_transform == Some(SihuaTransform::HoaKy));

            let mut severe_malefics: Vec<String> = Vec::new();
            if has_dia_khong {
                severe_malefics.push("Địa Không".to_string());
            }
            if has_dia_kiep {
                severe_malefics.push("Địa Kiếp".to_string());
            }
            for kd in &kinh_da_stars {
                if is_ham_brightness(kd.brightness.as_deref()) {
                    severe_malefics.push(format!("{} (Hãm)", kd.name));
                } else {
                    severe_malefics.push(kd.name.clone());
                }
            }
            if has_thien_hinh {
                severe_malefics.push("Thiên Hình".to_string());
            }
            if minor_names.contains("Cô Thần") {
                severe_malefics.push("Cô Thần".to_string());
            }
            if minor_names.contains("Quả Tú") {
                severe_malefics.push("Quả Tú".to_string());
            }
            if has_hoa_ky {
                severe_malefics.push("Hóa Kỵ".to_string());
            }

            let extra_cluster = usize::from(has_kinh_da)
                + usize::from(has_thien_hinh)
                + usize::from(has_co_qua)
                + usize::from(has_hoa_linh)
                + usize::from(has_hoa_ky);

            let is_sensitive = is_sensitive_malefic_palace(&out.palace_name);
            let mut penalty: i64 = 0;
            let mut cap: i64 = 100;

            if is_sensitive {
                if khong_kiep_count >= 2
                    || (khong_kiep_count >= 1 && (has_kinh_da_ham || extra_cluster >= 2))
                {
                    penalty = 18;
                    cap = 60;
                } else if khong_kiep_count == 1 {
                    penalty = 14;
                    cap = 74;
                } else if has_kinh_da_ham && (has_thien_hinh || has_co_qua || has_hoa_ky) {
                    penalty = 12;
                    cap = 68;
                }
            } else if khong_kiep_count >= 2 {
                penalty = 12;
                cap = 72;
            } else if khong_kiep_count == 1 && extra_cluster >= 2 {
                penalty = 10;
                cap = 74;
            }

            if penalty == 0 && cap == 100 {
                return out;
            }

            let raw_score = out.score;
            let adjusted_score = clamp_i64((raw_score - penalty).min(cap), 18, 98);
            let has_bright_mask = raw_score >= 72
                || palace
                    .major_stars
                    .iter()
                    .any(|s| is_strong_brightness(s.brightness.as_deref()))
                || out.cat_stars.len() >= 2;

            let malefic_label = severe_malefics
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let cat_trung_tang_sat_vi = if has_bright_mask && !severe_malefics.is_empty() {
                Some(format!(
                    "Cát trung tàng Sát: cung {} đồng cung {}, dễ có áp lực ngầm nếu chủ quan.",
                    out.palace_name, malefic_label
                ))
            } else {
                None
            };

            let adjusted_annual_score = clamp_i64(adjusted_score + out.annual_delta, 15, 99);
            let adjusted_tier = score_tier_from_number(adjusted_score);

            if let Some(ref ctts) = cat_trung_tang_sat_vi {
                if !out.summary_vi.contains("Cát trung tàng Sát") {
                    out.summary_vi =
                        format!("{} [Cát trung tàng Sát: đồng cung {}]", out.summary_vi, malefic_label);
                }
                out.cat_trung_tang_sat_vi = Some(Some(ctts.clone()));
            } else {
                out.cat_trung_tang_sat_vi = Some(None);
            }

            out.score = adjusted_score;
            out.tier_vi = adjusted_tier;
            out.annual_score = adjusted_annual_score;
            out
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertTuHuyetAlert {
    pub palace_name: String,
    pub branch_vi: String,
    pub branch_index: usize,
    pub score: i64,
    pub risk_percent: i64,
    pub headline_vi: String,
    pub plain_reason_vi: String,
    pub remedy_vi: String,
    pub source_vi: String,
}

pub fn detect_tu_huyet_alert(
    east: &EastContext,
    sheet: &ZiweiChartIR,
    scores: &[VanmenhExpertPalaceScore],
    lunar_birth_year: Option<i32>,
) -> Result<ExpertTuHuyetAlert, String> {
    let patterns = east.detect_structured_patterns(sheet);
    let dinh_tap = lunar_birth_year.map(|y| east.detect_dinh_tap_cuc(sheet, y, None));

    let mut sorted: Vec<&VanmenhExpertPalaceScore> = scores.iter().collect();
    sorted.sort_by_key(|s| s.score);
    let lowest = sorted
        .first()
        .copied()
        .ok_or_else(|| "Scores array must not be empty".to_string())?;
    let risk_percent = clamp_i64(100 - lowest.score, 8, 75);

    let severe_pattern = patterns.iter().find(|p| {
        matches!(
            p.effective_level,
            ZiweiPatternLevel::PhaCach | ZiweiPatternLevel::CanhBao
        )
    });
    let hung_active_hit = dinh_tap
        .as_ref()
        .and_then(|dt| dt.active_hits.iter().find(|h| h.polarity == DinhTapPolarity::Hung));

    let sat_list: Vec<&str> = lowest.sat_stars.iter().take(3).map(String::as_str).collect();
    let press_list: Vec<&str> = lowest
        .external_pressures
        .iter()
        .take(2)
        .map(String::as_str)
        .collect();
    let mut reason_parts: Vec<String> = Vec::new();

    if !sat_list.is_empty() {
        reason_parts.push(format!("tụ {} ngay tại cung", sat_list.join(", ")));
    }
    if !press_list.is_empty() {
        reason_parts.push(format!("chịu lực xung từ {}", press_list.join(" và ")));
    }
    if !lowest.tuan_triet_flags.is_empty() && lowest.score < 55 {
        reason_parts.push(format!(
            "có {} cản nhịp phát triển sớm",
            lowest.tuan_triet_flags.join("/")
        ));
    }
    if let Some(sp) = severe_pattern {
        if sp.palaces.iter().any(|p| p == &lowest.palace_name) {
            reason_parts.push(format!("ứng thế \"{}\"", sp.name_vi));
        }
    }

    let reason_body = if !reason_parts.is_empty() {
        format!(
            "Cung {} ({}) là điểm yếu rõ nhất trên lá số ({}/100) do {}.",
            lowest.palace_name,
            lowest.branch_vi,
            lowest.score,
            reason_parts.join("; ")
        )
    } else {
        format!(
            "Cung {} ({}) có điểm vận khí thấp nhất bàn ({}/100), đòi hỏi sự tỉnh táo hơn các mảng khác.",
            lowest.palace_name, lowest.branch_vi, lowest.score
        )
    };

    let extra_active = if let Some(hit) = hung_active_hit {
        format!(
            " Trong năm xem hạn, cần chú ý thêm tín hiệu \"{}\" tại cung {}.",
            hit.name_vi, hit.palace_name
        )
    } else {
        String::new()
    };

    let source_vi = if let Some(sp) = severe_pattern {
        sp.classical_source.clone()
    } else if let Some(hit) = hung_active_hit {
        format!("Định Tập · {}", hit.classical_note)
    } else {
        "Tử Vi Đẩu Số Toàn Thư · Nguyên tắc Cát Hung Tam Phương Tứ Chính".to_string()
    };

    Ok(ExpertTuHuyetAlert {
        palace_name: lowest.palace_name.clone(),
        branch_vi: lowest.branch_vi.clone(),
        branch_index: lowest.branch_index,
        score: lowest.score,
        risk_percent,
        headline_vi: format!(
            "Điểm cần lưu tâm nhất: Cung {} ({})",
            lowest.palace_name, lowest.branch_vi
        ),
        plain_reason_vi: format!("{reason_body}{extra_active}"),
        remedy_vi: palace_risk_remedy(&lowest.palace_name).to_string(),
        source_vi,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertPastYearCheck {
    pub year: i32,
    pub year_can_chi_vi: String,
    pub nominal_age: i64,
    pub luu_nien_palace_name: String,
    pub luu_nien_branch_vi: String,
    pub tieu_han_palace_name: String,
    pub active_dai_han_palace_name: String,
    pub transit_tags: Vec<String>,
    pub headline_vi: String,
    pub summary_vi: String,
    pub check_prompt_vi: String,
    pub tone: String,
}

pub fn compute_past_three_years(
    east: &EastContext,
    temporal: &NormalizedBirthTemporal,
    gender: Gender,
    birth_year: i32,
    target_year: i32,
    silo: ZiweiSilo,
) -> Result<Vec<ExpertPastYearCheck>, String> {
    let mut results = Vec::new();
    for y in (target_year - 3)..=(target_year - 1) {
        if y < birth_year {
            continue;
        }
        let year_sheet = east.cast_ziwei_chart(temporal, gender, silo, Some(y))?;
        let Some(ln) = year_sheet.luu_nien.as_ref() else {
            continue;
        };

        let ln_palace = &year_sheet.palaces[ln.luu_nien_palace_branch];
        let tieu_han_palace = &year_sheet.palaces[ln.tieu_han_palace_branch];
        let dh_palace = match ln.active_dai_han_palace_branch {
            Some(b) => &year_sheet.palaces[b],
            None => &year_sheet.palaces[year_sheet.menh_branch],
        };

        let ln_stars = ln
            .luu_dong_tinh_by_branch
            .get(ln.luu_nien_palace_branch)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let sihua_in_ln: Vec<_> = ln
            .luu_nien_sihua
            .iter()
            .filter(|s| {
                s.branch_index == ln.luu_nien_palace_branch
                    || s.branch_index == ln.tieu_han_palace_branch
            })
            .collect();
        let hoa_ky = ln
            .luu_nien_sihua
            .iter()
            .find(|s| s.transform == SihuaTransform::HoaKy);
        let hoa_loc = ln
            .luu_nien_sihua
            .iter()
            .find(|s| s.transform == SihuaTransform::HoaLoc);

        let sat_in_palace_count = ln_palace
            .minor_stars
            .iter()
            .filter(|s| is_strong_sat_star(&s.name))
            .count();

        let has_hard_transit = ln_stars.iter().any(|s| {
            matches!(
                s.as_str(),
                "Lưu Kình Dương" | "Lưu Đà La" | "Lưu Bạch Hổ" | "Lưu Tang Môn"
            )
        }) || sihua_in_ln
            .iter()
            .any(|s| s.transform == SihuaTransform::HoaKy)
            || sat_in_palace_count >= 2;
        let has_good_transit = ln_stars
            .iter()
            .any(|s| matches!(s.as_str(), "Lưu Lộc Tồn" | "Lưu Thiên Mã"))
            || sihua_in_ln.iter().any(|s| {
                matches!(
                    s.transform,
                    SihuaTransform::HoaLoc | SihuaTransform::HoaKhoa | SihuaTransform::HoaQuyen
                )
            });

        let tone = if has_hard_transit && !has_good_transit {
            "THU_THACH"
        } else if has_good_transit && !has_hard_transit {
            "CAT"
        } else {
            "TRUNG"
        };

        let theme_main = palace_year_theme(&ln_palace.palace_name);
        let theme_sub = if tieu_han_palace.palace_name != ln_palace.palace_name {
            let sub_name = match tieu_han_palace.palace_name.as_str() {
                "Mệnh" | "Phụ Mẫu" | "Phúc Đức" | "Điền Trạch" | "Quan Lộc" | "Nô Bộc"
                | "Thiên Di" | "Tật Ách" | "Tài Bạch" | "Tử Tức" | "Phu Thê" | "Huynh Đệ" => {
                    palace_year_theme(&tieu_han_palace.palace_name)
                }
                other => other,
            };
            format!(" và mảng {sub_name}")
        } else {
            String::new()
        };

        let headline_vi = match tone {
            "THU_THACH" => format!(
                "Năm {y} ({}) · Thử thách tại {}",
                ln.year_can_chi_vi, ln_palace.palace_name
            ),
            "CAT" => format!(
                "Năm {y} ({}) · Điểm sáng tại {}",
                ln.year_can_chi_vi, ln_palace.palace_name
            ),
            _ => format!(
                "Năm {y} ({}) · Chuyển nhịp tại {}",
                ln.year_can_chi_vi, ln_palace.palace_name
            ),
        };

        let mut transit_notes: Vec<String> = Vec::new();
        if let Some(hl) = hoa_loc {
            transit_notes.push(format!("Lưu Hóa Lộc tại {}", hl.palace_name));
        }
        if let Some(hk) = hoa_ky {
            transit_notes.push(format!("Lưu Hóa Kỵ tại {}", hk.palace_name));
        }
        if !ln_stars.is_empty() {
            transit_notes.push(
                ln_stars
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }

        let summary_vi = if transit_notes.is_empty() {
            format!(
                "Tuổi {} (ĐH {}), trọng tâm {}{}.",
                ln.nominal_age, dh_palace.palace_name, theme_main, theme_sub
            )
        } else {
            format!(
                "Tuổi {} (ĐH {}), trọng tâm {}{}. {}.",
                ln.nominal_age,
                dh_palace.palace_name,
                theme_main,
                theme_sub,
                transit_notes.join("; ")
            )
        };

        let check_prompt_vi = format!("Đối chiếu {y}: mảng {theme_main} có nổi bật không?");

        let mut transit_tags: Vec<String> = Vec::new();
        let mut push_unique = |t: String| {
            if !transit_tags.contains(&t) {
                transit_tags.push(t);
            }
        };
        push_unique(format!("LN: {}", ln_palace.palace_name));
        push_unique(format!("TH: {}", tieu_han_palace.palace_name));
        if let Some(s) = ln_stars.first() {
            push_unique(s.clone());
        }
        if let Some(sh) = sihua_in_ln.first() {
            push_unique(format!("Lưu {}", sihua_label(sh.transform)));
        }

        results.push(ExpertPastYearCheck {
            year: y,
            year_can_chi_vi: ln.year_can_chi_vi.clone(),
            nominal_age: ln.nominal_age,
            luu_nien_palace_name: ln_palace.palace_name.clone(),
            luu_nien_branch_vi: ln_palace.branch_vi.clone(),
            tieu_han_palace_name: tieu_han_palace.palace_name.clone(),
            active_dai_han_palace_name: dh_palace.palace_name.clone(),
            transit_tags,
            headline_vi,
            summary_vi,
            check_prompt_vi,
            tone: tone.to_string(),
        });
    }
    Ok(results)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichedExpertMonthlyWaveEntry {
    pub lunar_month: usize,
    pub branch_index: usize,
    pub branch_vi: String,
    pub palace_name: String,
    pub score: i64,
    pub tag: String,
    pub sihua_tags: Vec<String>,
    pub headline_vi: String,
    pub plain_summary_vi: String,
    pub expert_detail_vi: String,
    pub nen_lam_vi: Vec<String>,
    pub can_tranh_vi: Vec<String>,
}

pub fn compute_monthly_fortune_wave(
    east: &EastContext,
    sheet: &ZiweiChartIR,
    temporal: &NormalizedBirthTemporal,
    scores: &[VanmenhExpertPalaceScore],
    target_year: i32,
) -> Vec<EnrichedExpertMonthlyWaveEntry> {
    let ln = sheet.luu_nien.as_ref();
    let multi = east.analyze_ziwei_multi_layer_sihua(
        sheet,
        temporal,
        Some(&MultiLayerSihuaOptions {
            geng_variant: None,
            nham_variant: None,
            target_year: Some(target_year),
            inquiry_day_stem_index: None,
            inquiry_hour_branch: None,
        }),
    );
    let score_by_branch: HashMap<usize, i64> =
        scores.iter().map(|s| (s.branch_index, s.score)).collect();

    let mut entries: Vec<EnrichedExpertMonthlyWaveEntry> = Vec::with_capacity(12);

    for m in 1..=12usize {
        let branch_index = ln
            .and_then(|l| l.nguyet_han.get(m - 1))
            .map(|nh| nh.branch_index)
            .unwrap_or((m - 1) % 12);
        let opp_branch_index = (branch_index + 6) % 12;
        let palace = &sheet.palaces[branch_index];
        let base_score = score_by_branch.get(&branch_index).copied().unwrap_or(64);

        let effective_majors = get_effective_major_stars(palace);
        let bright_majors_count = effective_majors
            .iter()
            .filter(|s| is_strong_brightness(s.brightness.as_deref()))
            .count() as i64;
        let dim_majors_count = effective_majors
            .iter()
            .filter(|s| is_ham_brightness(s.brightness.as_deref()))
            .count() as i64;
        let mut major_delta = (bright_majors_count * 3).min(6) - (dim_majors_count * 3).min(6);
        if palace.vo_chinh_dieu {
            major_delta -= 1;
        }

        let mut sat_stars_here: Vec<String> = Vec::new();
        let mut sat_delta: i64 = 0;
        for s in &palace.minor_stars {
            if is_luc_sat_star(&s.name) {
                if is_ham_brightness(s.brightness.as_deref()) {
                    sat_stars_here.push(format!("{} (Hãm)", s.name));
                } else {
                    sat_stars_here.push(s.name.clone());
                }
            }
            if s.name == "Địa Không" || s.name == "Địa Kiếp" {
                sat_delta -= 4;
            } else if s.name == "Kình Dương" || s.name == "Đà La" {
                sat_delta -= 3;
            } else if s.name == "Hỏa Tinh" || s.name == "Linh Tinh" {
                sat_delta -= 2;
            }
        }
        sat_delta = sat_delta.max(-12);

        let month_sihua_entry = multi
            .luu_nguyet_sihua
            .iter()
            .find(|x| x.lunar_month == m);
        let month_sihua_here: Vec<_> = month_sihua_entry
            .map(|e| {
                e.transforms
                    .iter()
                    .filter(|t| t.branch_index == branch_index || t.branch_index == opp_branch_index)
                    .collect()
            })
            .unwrap_or_default();
        let annual_sihua_here: Vec<_> = ln
            .map(|l| {
                l.luu_nien_sihua
                    .iter()
                    .filter(|t| t.branch_index == branch_index || t.branch_index == opp_branch_index)
                    .collect()
            })
            .unwrap_or_default();

        let mut sihua_delta: i64 = 0;
        let mut loc_count: usize = 0;
        let mut ky_count: usize = 0;

        for s in palace.major_stars.iter().chain(palace.minor_stars.iter()) {
            match s.sihua_transform {
                Some(SihuaTransform::HoaLoc) => loc_count += 1,
                Some(SihuaTransform::HoaKy) => ky_count += 1,
                _ => {}
            }
        }

        for t in &month_sihua_here {
            let hit_self = t.branch_index == branch_index;
            match t.transform {
                SihuaTransform::HoaLoc => {
                    sihua_delta += if hit_self { 12 } else { 7 };
                    loc_count += 1;
                }
                SihuaTransform::HoaKhoa => sihua_delta += if hit_self { 9 } else { 5 },
                SihuaTransform::HoaQuyen => sihua_delta += if hit_self { 8 } else { 4 },
                SihuaTransform::HoaKy => {
                    sihua_delta -= if hit_self { 14 } else { 9 };
                    ky_count += 1;
                }
            }
        }

        for t in &annual_sihua_here {
            let hit_self = t.branch_index == branch_index;
            match t.transform {
                SihuaTransform::HoaLoc => {
                    sihua_delta += if hit_self { 7 } else { 4 };
                    loc_count += 1;
                }
                SihuaTransform::HoaKhoa => sihua_delta += if hit_self { 5 } else { 3 },
                SihuaTransform::HoaQuyen => sihua_delta += if hit_self { 5 } else { 3 },
                SihuaTransform::HoaKy => {
                    sihua_delta -= if hit_self { 8 } else { 5 };
                    ky_count += 1;
                }
            }
        }

        let ln_stars_here = ln
            .and_then(|l| l.luu_dong_tinh_by_branch.get(branch_index))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut luu_tinh_delta: i64 = 0;
        let mut has_luu_loc_ton = false;
        let mut malefic_luu_tinh: Vec<String> = Vec::new();
        for s in ln_stars_here {
            match s.as_str() {
                "Lưu Lộc Tồn" => {
                    luu_tinh_delta += 6;
                    has_luu_loc_ton = true;
                }
                "Lưu Thiên Mã" => luu_tinh_delta += 5,
                "Lưu Kình Dương" | "Lưu Đà La" | "Lưu Bạch Hổ" => {
                    luu_tinh_delta -= 7;
                    malefic_luu_tinh.push(s.clone());
                }
                "Lưu Tang Môn" | "Lưu Thiên Khốc" | "Lưu Thiên Hư" => {
                    luu_tinh_delta -= 4;
                    malefic_luu_tinh.push(s.clone());
                }
                _ => {}
            }
        }

        let is_song_loc = loc_count >= 2 || (loc_count >= 1 && has_luu_loc_ton);
        let is_song_ky = ky_count >= 2;
        let is_loc_ky_clash = loc_count >= 1 && ky_count >= 1;
        let mut combo_tags: Vec<String> = Vec::new();
        if is_song_loc && !is_loc_ky_clash {
            sihua_delta += 7;
            combo_tags.push("Song Lộc".to_string());
        }
        if is_song_ky {
            sihua_delta -= 10;
            combo_tags.push("Song Kỵ".to_string());
        }
        if is_loc_ky_clash {
            sihua_delta -= 4;
            combo_tags.push("Lộc Kỵ giao chiến".to_string());
        }

        let mut final_sihua_tags: Vec<String> = Vec::new();
        for tag in combo_tags.into_iter().chain(
            month_sihua_here
                .iter()
                .map(|t| format!("L.Nguyệt {} ({})", sihua_label(t.transform), t.star_name)),
        ) {
            if !final_sihua_tags.contains(&tag) {
                final_sihua_tags.push(tag);
                if final_sihua_tags.len() >= 3 {
                    break;
                }
            }
        }

        let mut tuan_triet_flags: Vec<&str> = Vec::new();
        if palace.tuan_trung {
            tuan_triet_flags.push("Tuần Trung");
        }
        if palace.triet_lo {
            tuan_triet_flags.push("Triệt Lộ");
        }
        let mut tuan_triet_delta: i64 = 0;
        if !tuan_triet_flags.is_empty() {
            if sat_delta <= -6 || ky_count >= 1 {
                tuan_triet_delta = 2;
            } else if sihua_delta >= 8 || bright_majors_count > 0 {
                tuan_triet_delta = -3;
            }
        }

        let mut anchor_delta: i64 = 0;
        if let Some(l) = ln {
            if l.luu_nien_palace_branch == branch_index {
                anchor_delta += 3;
            }
            if l.tieu_han_palace_branch == branch_index {
                anchor_delta += 2;
            }
        }

        let total_delta =
            major_delta + sat_delta + sihua_delta + luu_tinh_delta + tuan_triet_delta + anchor_delta;
        let final_score = clamp_i64(base_score + total_delta, 30, 96);
        let acts = month_action_by_palace(&palace.palace_name);

        let has_ky = ky_count > 0;
        let has_loc = loc_count > 0;

        let plain_tone = if is_song_ky
            || final_score <= 50
            || sat_stars_here.len() >= 2
            || !malefic_luu_tinh.is_empty()
        {
            "ưu tiên an toàn."
        } else if is_song_loc || final_score >= 78 {
            "thuận đẩy tiến độ."
        } else {
            "ổn định từng bước."
        };
        let plain_summary_vi = format!("T{m} ÂL: {plain_tone} {}", acts.do1);

        let eff_names = effective_majors
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let major_label = if palace.vo_chinh_dieu {
            if !effective_majors.is_empty() {
                format!("Vô Chính Diệu ({eff_names})")
            } else {
                "Vô Chính Diệu".to_string()
            }
        } else if !effective_majors.is_empty() {
            format!("Chính tinh: {eff_names}")
        } else {
            "Chính tinh: Không".to_string()
        };

        let primary_malefic = sat_stars_here
            .first()
            .or_else(|| malefic_luu_tinh.first())
            .map(String::as_str);
        let mut expert_parts: Vec<String> = vec![format!("Cung {}: {major_label}", palace.palace_name)];
        if let Some(first_tag) = final_sihua_tags.first() {
            expert_parts.push(first_tag.clone());
        }
        if !tuan_triet_flags.is_empty() {
            expert_parts.push(tuan_triet_flags.join("/"));
        }
        if let Some(pm) = primary_malefic {
            expert_parts.push(format!("Sát: {pm}"));
        }
        let expert_detail_vi = format!("{}.", expert_parts.join("; "));

        entries.push(EnrichedExpertMonthlyWaveEntry {
            lunar_month: m,
            branch_index,
            branch_vi: palace.branch_vi.clone(),
            palace_name: palace.palace_name.clone(),
            score: final_score,
            tag: "BINH".to_string(),
            sihua_tags: final_sihua_tags,
            headline_vi: format!("T{m} ÂL · {}", palace.palace_name),
            plain_summary_vi,
            expert_detail_vi,
            nen_lam_vi: vec![
                acts.do1.to_string(),
                if has_loc {
                    "Tận dụng Hóa Lộc để chốt việc.".to_string()
                } else {
                    acts.do2.to_string()
                },
            ],
            can_tranh_vi: vec![
                acts.dont1.to_string(),
                if has_ky {
                    "Kiểm kỹ, tránh vội do Hóa Kỵ.".to_string()
                } else {
                    acts.dont2.to_string()
                },
            ],
        });
    }

    let max_score = entries.iter().map(|e| e.score).max().unwrap_or(0);
    let min_score = entries.iter().map(|e| e.score).min().unwrap_or(0);

    for e in &mut entries {
        e.tag = if e.score == max_score || e.score >= 82 {
            "DINH_LOC"
        } else if e.score == min_score || e.score <= 48 {
            "DAY_HAN"
        } else if e.score >= 68 {
            "THUAN"
        } else {
            "BINH"
        }
        .to_string();
    }

    if !entries.iter().any(|e| e.tag == "DINH_LOC") {
        if let Some(best) = entries.iter_mut().find(|e| e.score == max_score) {
            best.tag = "DINH_LOC".to_string();
        }
    }
    if !entries.iter().any(|e| e.tag == "DAY_HAN") {
        if let Some(idx) = entries
            .iter()
            .rposition(|e| e.score == min_score && e.tag != "DINH_LOC")
            .or_else(|| entries.len().checked_sub(1))
        {
            entries[idx].tag = "DAY_HAN".to_string();
        }
    }

    entries
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertAnnualSihuaPlacement {
    pub transform: SihuaTransform,
    pub star_name: String,
    pub palace_name: String,
    pub branch_index: usize,
    pub branch_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertAnnualMonthHighlight {
    pub lunar_month: usize,
    pub palace_name: String,
    pub branch_vi: String,
    pub score: i64,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertAnnualTransitSummary {
    pub target_year: i32,
    pub year_can_chi_vi: String,
    pub nominal_age: i64,
    pub luu_nien_palace_name: String,
    pub luu_nien_branch_index: usize,
    pub luu_nien_branch_vi: String,
    pub tieu_han_palace_name: String,
    pub tieu_han_branch_index: usize,
    pub tieu_han_branch_vi: String,
    pub luu_nien_sihua: Vec<ExpertAnnualSihuaPlacement>,
    pub brightest_months: Vec<ExpertAnnualMonthHighlight>,
    pub defensive_months: Vec<ExpertAnnualMonthHighlight>,
    pub plain_summary_vi: String,
    pub expert_summary_vi: String,
}

pub fn compute_annual_transit_summary(
    sheet: &ZiweiChartIR,
    monthly_wave: &[EnrichedExpertMonthlyWaveEntry],
    target_year: i32,
) -> ExpertAnnualTransitSummary {
    let ln = sheet.luu_nien.as_ref();
    let ln_branch = ln
        .map(|l| l.luu_nien_palace_branch)
        .unwrap_or(sheet.menh_branch);
    let th_branch = ln
        .map(|l| l.tieu_han_palace_branch)
        .unwrap_or(sheet.menh_branch);
    let ln_palace = sheet
        .palaces
        .get(ln_branch)
        .unwrap_or(&sheet.palaces[sheet.menh_branch]);
    let th_palace = sheet
        .palaces
        .get(th_branch)
        .unwrap_or(&sheet.palaces[sheet.menh_branch]);

    let luu_nien_sihua: Vec<ExpertAnnualSihuaPlacement> = ln
        .map(|l| {
            l.luu_nien_sihua
                .iter()
                .map(|item| ExpertAnnualSihuaPlacement {
                    transform: item.transform,
                    star_name: item.star_name.clone(),
                    palace_name: item.palace_name.clone(),
                    branch_index: item.branch_index,
                    branch_vi: sheet
                        .palaces
                        .get(item.branch_index)
                        .map(|p| p.branch_vi.clone())
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();

    let mut sorted_desc: Vec<&EnrichedExpertMonthlyWaveEntry> = monthly_wave.iter().collect();
    sorted_desc.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.lunar_month.cmp(&b.lunar_month))
    });
    let brightest_months: Vec<ExpertAnnualMonthHighlight> = sorted_desc
        .iter()
        .take(2)
        .map(|m| ExpertAnnualMonthHighlight {
            lunar_month: m.lunar_month,
            palace_name: m.palace_name.clone(),
            branch_vi: m.branch_vi.clone(),
            score: m.score,
            reason_vi: format!("{} ({}/100)", m.palace_name, m.score),
        })
        .collect();

    let bright_set: HashSet<usize> = brightest_months.iter().map(|m| m.lunar_month).collect();
    let mut sorted_asc: Vec<&EnrichedExpertMonthlyWaveEntry> = monthly_wave
        .iter()
        .filter(|m| !bright_set.contains(&m.lunar_month))
        .collect();
    sorted_asc.sort_by(|a, b| {
        a.score
            .cmp(&b.score)
            .then_with(|| a.lunar_month.cmp(&b.lunar_month))
    });
    let defensive_months: Vec<ExpertAnnualMonthHighlight> = sorted_asc
        .iter()
        .take(2)
        .map(|m| ExpertAnnualMonthHighlight {
            lunar_month: m.lunar_month,
            palace_name: m.palace_name.clone(),
            branch_vi: m.branch_vi.clone(),
            score: m.score,
            reason_vi: format!("{} ({}/100)", m.palace_name, m.score),
        })
        .collect();

    let year_can_chi_vi = ln
        .map(|l| l.year_can_chi_vi.clone())
        .unwrap_or_else(|| target_year.to_string());
    let nominal_age = ln.map(|l| l.nominal_age).unwrap_or(0);

    let main_theme = palace_plain_domain(&ln_palace.palace_name);
    let bright_label = brightest_months
        .iter()
        .map(|m| format!("T{}", m.lunar_month))
        .collect::<Vec<_>>()
        .join(", ");
    let defensive_label = defensive_months
        .iter()
        .map(|m| format!("T{}", m.lunar_month))
        .collect::<Vec<_>>()
        .join(", ");

    let plain_summary_vi = format!(
        "Năm {target_year} ({year_can_chi_vi}): trọng tâm {main_theme}. Thuận: {bright_label} ÂL; phòng thủ: {defensive_label} ÂL."
    );

    let sihua_summary = luu_nien_sihua
        .iter()
        .map(|s| {
            format!(
                "{}({})→{}",
                sihua_label(s.transform).replace("Hóa ", ""),
                s.star_name,
                s.palace_name
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let expert_summary_vi = format!(
        "Lưu Niên {target_year} ({year_can_chi_vi}, {nominal_age}t) {}({}), Tiểu Hạn {}({}). Tứ Hóa Lưu Niên: {sihua_summary}.",
        ln_palace.palace_name, ln_palace.branch_vi, th_palace.palace_name, th_palace.branch_vi
    );

    ExpertAnnualTransitSummary {
        target_year,
        year_can_chi_vi,
        nominal_age,
        luu_nien_palace_name: ln_palace.palace_name.clone(),
        luu_nien_branch_index: ln_palace.branch_index,
        luu_nien_branch_vi: ln_palace.branch_vi.clone(),
        tieu_han_palace_name: th_palace.palace_name.clone(),
        tieu_han_branch_index: th_palace.branch_index,
        tieu_han_branch_vi: th_palace.branch_vi.clone(),
        luu_nien_sihua,
        brightest_months,
        defensive_months,
        plain_summary_vi,
        expert_summary_vi,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziStrengthAssessment {
    pub effective_strength_class: BaziStrengthClass,
    pub raw_strength_class: BaziStrengthClass,
    pub effective_day_master_score_bps: i64,
    pub is_borderline: bool,
    pub strength_label_vi: String,
    pub borderline_note_vi: Option<String>,
    pub special_pattern: String,
    pub special_pattern_label_vi: String,
    pub priority_mode: String,
    pub dung_than_element_vi: String,
    pub hy_than_element_vi: String,
    pub ky_than_elements_vi: Vec<String>,
    pub dieu_hau_primary_stems_vi: Vec<String>,
    pub benh_duoc_summary_vi: String,
    pub dieu_hau_summary_vi: String,
}

const BORDERLINE_HALF_BAND_BPS: i64 = 450;

pub fn format_bazi_strength_label_vi(cls: BaziStrengthClass) -> &'static str {
    match cls {
        BaziStrengthClass::ThanVuong => "Thân Vượng",
        BaziStrengthClass::ThanNhuoc => "Thân Nhược",
        BaziStrengthClass::CanBang => "Cân Bằng",
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaziStrengthInput {
    pub strength_class: BaziStrengthClass,
    #[serde(default)]
    pub day_master_score_bps: i64,
    #[serde(default)]
    pub strength_breakdown: Option<sovana_east::types::BaziStrengthBreakdownIR>,
    #[serde(default)]
    pub dung_than_synthesis: Option<sovana_east::types::BaziDungThanSynthesisIR>,
    #[serde(default)]
    pub phu_uc_dung_than: Option<sovana_east::types::BaziPhuUcDungThanIR>,
    #[serde(default)]
    pub dieu_hau: Option<sovana_east::types::BaziDieuHauIR>,
}

pub fn assess_bazi_strength_consistency(bazi: &BaziStrengthInput) -> BaziStrengthAssessment {
    let breakdown = bazi.strength_breakdown.as_ref();
    let effective_strength_class = breakdown
        .map(|b| b.effective_strength_class)
        .unwrap_or(bazi.strength_class);
    let raw_strength_class = bazi.strength_class;
    let effective_day_master_score_bps = breakdown
        .map(|b| b.effective_day_master_score_bps)
        .unwrap_or(bazi.day_master_score_bps);
    let is_borderline = effective_strength_class == BaziStrengthClass::CanBang
        || (effective_day_master_score_bps - 5000).abs() <= BORDERLINE_HALF_BAND_BPS
        || effective_strength_class != raw_strength_class;

    let strength_label_vi = format_bazi_strength_label_vi(effective_strength_class).to_string();
    let borderline_note_vi = if is_borderline {
        Some(
            "sát ngưỡng cân bằng nên đại vận và lưu niên có thể xoay nhẹ thế vượng suy".to_string(),
        )
    } else {
        None
    };

    let synth = bazi.dung_than_synthesis.as_ref();
    let pu = bazi.phu_uc_dung_than.as_ref();
    let dung_than_element_vi = synth
        .map(|s| s.dung_than_element_vi.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            pu.map(|p| p.dung_than_element_vi.as_str())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("hành cân bằng")
        .to_string();
    let hy_than_element_vi = synth
        .map(|s| s.hy_than_element_vi.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            pu.map(|p| p.hy_than_element_vi.as_str())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(&dung_than_element_vi)
        .to_string();
    let ky_than_elements_vi = match synth {
        Some(s) if !s.ky_than_elements_vi.is_empty() => s.ky_than_elements_vi.clone(),
        _ => pu.map(|p| p.ky_than_elements_vi.clone()).unwrap_or_default(),
    };
    let dieu_hau_primary_stems_vi = match synth {
        Some(s) if !s.dieu_hau_primary_stems_vi.is_empty() => s.dieu_hau_primary_stems_vi.clone(),
        _ => bazi
            .dieu_hau
            .as_ref()
            .map(|d| d.primary_god_stems_vi.clone())
            .unwrap_or_default(),
    };

    let special_pattern = breakdown
        .map(|b| sovana_solver::types::special_pattern_as_str(b.special_pattern))
        .or_else(|| synth.map(|s| sovana_solver::types::special_pattern_as_str(s.special_pattern)))
        .unwrap_or("NONE")
        .to_string();
    let special_pattern_label_vi = breakdown
        .map(|b| b.special_pattern_label_vi.clone())
        .unwrap_or_default();
    let priority_mode = synth
        .map(|s| {
            serde_json::to_value(s.priority_mode)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_else(|| "PHU_UC_PRIMARY".to_string())
        })
        .unwrap_or_else(|| "PHU_UC_PRIMARY".to_string());
    let benh_duoc_summary_vi = synth
        .map(|s| s.benh_duoc_summary_vi.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| pu.map(|p| p.summary_vi.as_str()).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string();

    BaziStrengthAssessment {
        effective_strength_class,
        raw_strength_class,
        effective_day_master_score_bps,
        is_borderline,
        strength_label_vi,
        borderline_note_vi,
        special_pattern,
        special_pattern_label_vi,
        priority_mode,
        dung_than_element_vi,
        hy_than_element_vi,
        ky_than_elements_vi,
        dieu_hau_primary_stems_vi,
        benh_duoc_summary_vi,
        dieu_hau_summary_vi: bazi
            .dieu_hau
            .as_ref()
            .map(|d| d.summary_vi.clone())
            .unwrap_or_default(),
    }
}

fn extract_ast_strength_value(node: &Value) -> Option<BaziStrengthClass> {
    let obj = node.as_object()?;
    if obj.get("op").and_then(|v| v.as_str()) == Some("bazi_strength_is") {
        if let Some(val) = obj.get("value").and_then(|v| v.as_str()) {
            return match val {
                "THAN_VUONG" => Some(BaziStrengthClass::ThanVuong),
                "THAN_NHUOC" => Some(BaziStrengthClass::ThanNhuoc),
                "CAN_BANG" => Some(BaziStrengthClass::CanBang),
                _ => None,
            };
        }
    }
    if obj.get("op").and_then(|v| v.as_str()) == Some("and") {
        if let Some(args) = obj.get("args").and_then(|v| v.as_array()) {
            for child in args {
                if let Some(found) = extract_ast_strength_value(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn contains_than_keyword(text: &str, targets: &[&str]) -> bool {
    let lower = text.to_lowercase();
    let mut search_from = 0usize;
    while let Some(pos) = lower[search_from..].find("thân") {
        let after_idx = search_from + pos + "thân".len();
        let rest = lower[after_idx..].trim_start();
        if targets.iter().any(|t| rest.starts_with(t)) {
            return true;
        }
        search_from = after_idx;
    }
    false
}

pub fn is_rule_consistent_with_bazi_strength(
    silo: Option<&str>,
    claim_vi: Option<&str>,
    when: Option<&Value>,
    effective_strength_class: BaziStrengthClass,
) -> bool {
    if let Some(w) = when {
        if let Some(ast_str) = extract_ast_strength_value(w) {
            if ast_str != effective_strength_class {
                return false;
            }
        }
    }
    if !matches!(silo, Some("bazi") | Some("cross")) {
        return true;
    }
    let claim = claim_vi.unwrap_or("");
    let claims_strong = contains_than_keyword(claim, &["vượng", "cường"]);
    let claims_weak = contains_than_keyword(claim, &["nhược", "yếu"]);
    if claims_strong && !claims_weak && effective_strength_class == BaziStrengthClass::ThanNhuoc {
        return false;
    }
    if claims_weak && !claims_strong && effective_strength_class == BaziStrengthClass::ThanVuong {
        return false;
    }
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StructuralPatternPriorityItem {
    pub name_vi: String,
    pub hanzi_original: String,
    pub effective_level: String,
    pub is_broken: bool,
    pub palaces: Vec<String>,
    pub tuan_triet_modifiers: Vec<String>,
    pub sat_modifiers: Vec<String>,
    pub classical_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TamPhuongSihuaConvergence {
    pub focus_palace_name: String,
    pub focus_branch_vi: String,
    pub opposite_palace_name: String,
    pub tam_hop_palaces: [String; 2],
    pub sihua_hits: Vec<String>,
    pub tuan_triet_on_focus: Vec<String>,
    pub net_cat_vs_sat: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StructuralHierarchySummary {
    pub top_patterns: Vec<StructuralPatternPriorityItem>,
    pub broken_patterns: Vec<StructuralPatternPriorityItem>,
    pub tam_phuong_convergence: TamPhuongSihuaConvergence,
}

pub fn rank_structural_hierarchy(
    sheet: &ZiweiChartIR,
    scores: &[VanmenhExpertPalaceScore],
    patterns: &[ZiweiStructuredPatternIR],
    focus_palace: Option<&ZiweiPalaceIR>,
    multi_sihua: Option<&ZiweiMultiLayerSihuaIR>,
) -> StructuralHierarchySummary {
    let score_by_palace_name: HashMap<&str, &VanmenhExpertPalaceScore> =
        scores.iter().map(|s| (s.palace_name.as_str(), s)).collect();

    let mut sorted_patterns: Vec<&ZiweiStructuredPatternIR> = patterns.iter().collect();
    sorted_patterns.sort_by(|a, b| {
        let ra = pattern_level_rank(a.effective_level);
        let rb = pattern_level_rank(b.effective_level);
        ra.cmp(&rb)
            .then_with(|| usize::from(b.is_broken).cmp(&usize::from(a.is_broken)))
    });

    let ranked_patterns: Vec<StructuralPatternPriorityItem> = sorted_patterns
        .into_iter()
        .map(|p| {
            let mut tuan_triet_modifiers: Vec<String> = Vec::new();
            let mut sat_modifiers: Vec<String> = Vec::new();
            for pn in &p.palaces {
                let Some(sc) = score_by_palace_name.get(pn.as_str()) else {
                    continue;
                };
                for f in &sc.tuan_triet_flags {
                    if !tuan_triet_modifiers.contains(f) {
                        tuan_triet_modifiers.push(f.clone());
                    }
                }
                for sat in &sc.sat_stars {
                    if (is_strong_sat_star(sat) || sat == "Hóa Kỵ")
                        && !sat_modifiers.contains(sat)
                    {
                        sat_modifiers.push(sat.clone());
                    }
                }
            }
            sat_modifiers.truncate(4);
            StructuralPatternPriorityItem {
                name_vi: p.name_vi.clone(),
                hanzi_original: p.hanzi_original.clone(),
                effective_level: pattern_level_str(p.effective_level).to_string(),
                is_broken: p.is_broken,
                palaces: p.palaces.clone(),
                tuan_triet_modifiers,
                sat_modifiers,
                classical_source: p.classical_source.clone(),
            }
        })
        .collect();

    let target = focus_palace.unwrap_or(&sheet.palaces[sheet.menh_branch]);
    let opp = &sheet.palaces[(target.branch_index + 6) % 12];
    let tri1 = &sheet.palaces[(target.branch_index + 4) % 12];
    let tri2 = &sheet.palaces[(target.branch_index + 8) % 12];
    let tp_branches: HashSet<usize> = [
        target.branch_index,
        opp.branch_index,
        tri1.branch_index,
        tri2.branch_index,
    ]
    .into_iter()
    .collect();
    let tp_palaces = [target, opp, tri1, tri2];

    let mut raw_hits: Vec<String> = Vec::new();
    for p in tp_palaces {
        for s in p.major_stars.iter().chain(p.minor_stars.iter()) {
            if let Some(tr) = s.sihua_transform {
                raw_hits.push(format!("{} {} ({})", s.name, sihua_label(tr), p.palace_name));
            }
        }
    }
    if let Some(ms) = multi_sihua {
        if let Some(dh) = ms.dai_han_sihua.as_ref() {
            for tr in &dh.transforms {
                if tp_branches.contains(&tr.branch_index) {
                    raw_hits.push(format!(
                        "ĐH {} {} ({})",
                        tr.star_name,
                        sihua_label(tr.transform),
                        tr.palace_name
                    ));
                }
            }
        }
    }
    if let Some(ln) = sheet.luu_nien.as_ref() {
        for tr in &ln.luu_nien_sihua {
            if tp_branches.contains(&tr.branch_index) {
                raw_hits.push(format!(
                    "LN {} {} ({})",
                    tr.star_name,
                    sihua_label(tr.transform),
                    tr.palace_name
                ));
            }
        }
    }

    let mut sihua_hits: Vec<String> = Vec::new();
    for h in raw_hits {
        if !sihua_hits.contains(&h) {
            sihua_hits.push(h);
            if sihua_hits.len() >= 8 {
                break;
            }
        }
    }

    let mut cat_total: i64 = 0;
    let mut sat_total: i64 = 0;
    for p in tp_palaces {
        if let Some(sc) = scores.iter().find(|s| s.branch_index == p.branch_index) {
            cat_total += sc.cat_stars.len() as i64;
            sat_total += sc
                .sat_stars
                .iter()
                .filter(|s| is_strong_sat_star(s) || s.as_str() == "Hóa Kỵ")
                .count() as i64;
        }
    }

    let mut tuan_triet_on_focus: Vec<String> = Vec::new();
    if target.tuan_trung {
        tuan_triet_on_focus.push("Tuần Trung".to_string());
    }
    if target.triet_lo {
        tuan_triet_on_focus.push("Triệt Lộ".to_string());
    }

    let top_patterns = ranked_patterns
        .iter()
        .filter(|p| !p.is_broken)
        .take(4)
        .cloned()
        .collect();
    let broken_patterns = ranked_patterns
        .iter()
        .filter(|p| p.is_broken || p.effective_level == "PHA_CACH")
        .take(4)
        .cloned()
        .collect();

    let _ = js_round; // keep import clean if needed later

    StructuralHierarchySummary {
        top_patterns,
        broken_patterns,
        tam_phuong_convergence: TamPhuongSihuaConvergence {
            focus_palace_name: target.palace_name.clone(),
            focus_branch_vi: target.branch_vi.clone(),
            opposite_palace_name: opp.palace_name.clone(),
            tam_hop_palaces: [tri1.palace_name.clone(), tri2.palace_name.clone()],
            sihua_hits,
            tuan_triet_on_focus,
            net_cat_vs_sat: cat_total - sat_total,
        },
    }
}
