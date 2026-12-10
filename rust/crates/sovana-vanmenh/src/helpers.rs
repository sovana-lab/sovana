//! Pure-Rust 1:1 ports of `vanmenh/api/_lib/{starMetadata,thienThoi,locations}.ts`.

use serde::{Deserialize, Serialize};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery,
    NormalizeBirthInput, NormalizedBirthTemporal, ResolvedLocation, civil_from_epoch_day,
    normalize_search_key,
};

pub const BRANCH_ELEMENTS: [&str; 12] = [
    "Thủy", "Thổ", "Mộc", "Mộc", "Thổ", "Hỏa", "Hỏa", "Thổ", "Kim", "Kim", "Thổ", "Thủy",
];

pub fn get_star_element(star_name: &str, branch_fallback: usize) -> &'static str {
    match star_name {
        "Tử Vi" | "Thiên Phủ" | "Tả Phụ" | "Lộc Tồn" | "Cô Thần" | "Quả Tú" | "Phượng Các"
        | "Thiên Quý" | "Thiên Tài" | "Thiên Thọ" | "Quốc Ấn" | "Phong Cáo" | "Địa Giải"
        | "Thiên La" | "Địa Võng" | "Thiên Thương" | "Thiên Trù" | "Phúc Đức" | "Mộ" | "Tuyệt"
        | "Thai" => "Thổ",
        "Thiên Cơ" | "Thiên Lương" | "Đào Hoa" | "Giải Thần" | "Bát Tọa" | "Ân Quang"
        | "Đường Phù" | "Tang Môn" | "Dưỡng" | "Tướng Quân" | "Hóa Lộc" | "Hóa Quyền" => "Mộc",
        "Thái Dương" | "Liêm Trinh" | "Thiên Khôi" | "Thiên Việt" | "Thiên Mã" | "Hỏa Tinh"
        | "Linh Tinh" | "Địa Không" | "Địa Kiếp" | "Thiên Hình" | "Thiên Không" | "Nguyệt Đức"
        | "Thiên Đức" | "Thiên Quan" | "Thiên Phúc" | "Văn Tinh" | "Thiên Giải" | "Kiếp Sát"
        | "Phá Toái" | "Đẩu Quân" | "Thái Tuế" | "Thiếu Dương" | "Quan Phù" | "Tử Phù"
        | "Tuế Phá" | "Điếu Khách" | "Trực Phù" | "Bệnh" | "Lực Sĩ" | "Tiểu Hao" | "Phi Liêm"
        | "Hỷ Thần" | "Bệnh Phù" | "Đại Hao" | "Phục Binh" | "Quan Phủ" => "Hỏa",
        "Vũ Khúc" | "Thất Sát" | "Văn Xương" | "Kình Dương" | "Đà La" | "Thai Phụ" | "Hoa Cái"
        | "Bạch Hổ" | "Quan Đới" | "Lâm Quan" | "Đế Vượng" | "Tấu Thư" => "Kim",
        "Thiên Đồng" | "Thái Âm" | "Tham Lang" | "Cự Môn" | "Thiên Tướng" | "Phá Quân"
        | "Hữu Bật" | "Văn Khúc" | "Hồng Loan" | "Thiên Hỷ" | "Thiên Riêu" | "Long Trì"
        | "Tam Thai" | "Thiên Hư" | "Thiên Khốc" | "Thiên Y" | "Thiên Sứ" | "Lưu Hà"
        | "Thiếu Âm" | "Long Đức" | "Tràng Sinh" | "Mộc Dục" | "Suy" | "Tử" | "Bác Sỹ"
        | "Thanh Long" | "Hóa Khoa" | "Hóa Kỵ" => "Thủy",
        _ => BRANCH_ELEMENTS[branch_fallback % 12],
    }
}

const AUSPICIOUS_BY_BRANCH: [&str; 12] = [
    "Giờ Tý âm cực sinh dương — tĩnh tâm thu thần, thích hợp cân nhắc đại kế dài lâu và giữ giấc ngủ sâu.",
    "Giờ Sửu đất lạnh khí trầm — hợp củng cố nền tảng, rà soát sổ sách và chuẩn bị chu đáo cho việc trọng.",
    "Giờ Dần dương khí mới khởi — cát lợi để khơi mở ý niệm mới, lập định hướng rõ ràng cho chặng đường tới.",
    "Giờ Mão bình minh thanh quang — thuận lợi đọc sách, trao đổi thiện chí, khởi đầu công việc trong tâm thế sáng suốt.",
    "Giờ Thìn long khí quy tụ — đắc thời để quyết đoán việc then chốt, ký kết và triển khai kế hoạch chủ lực.",
    "Giờ Tỵ hỏa minh trí sáng — thích hợp phân tích dòng tiền, gỡ nút thắt chuyên môn và xử lý việc đòi hỏi tỉnh táo.",
    "Giờ Ngọ nhật chính trung thiên — dương khí cực thịnh, nên giữ lòng bình hòa, chớ nóng vội tranh biện.",
    "Giờ Mùi thổ khí ôn nhu — hợp kết nối quý nhân, chăm lo hòa khí cộng sự và gìn giữ sự ấm êm gia đạo.",
    "Giờ Thân kim khí linh hoạt — thuận lợi cho di chuyển, thương thảo và xoay chuyển thế cục khi gặp biến.",
    "Giờ Dậu khí thu về gốc — thích hợp tổng kết thành quả trong ngày, thu vén việc dang dở và giữ nếp kỷ luật.",
    "Giờ Tuất tĩnh tại an cư — hợp quây quần người thân, lắng nghe nội tâm và buông bớt muộn phiền ban ngày.",
    "Giờ Hợi thủy khí sâu lắng — thuận lợi tĩnh tọa, chiêm nghiệm mệnh thư và dưỡng sức cho chu kỳ ngày mới.",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerThienThoiPayload {
    pub solar_date: String,
    pub lunar_date: String,
    pub can_chi_year: String,
    pub can_chi_month: String,
    pub can_chi_day: String,
    pub can_chi_hour: String,
    pub solar_term: String,
    pub shichen_label: String,
    pub solar_date_label: String,
    pub lunar_date_label: String,
    pub year_can_chi_vi: String,
    pub month_can_chi_vi: String,
    pub day_can_chi_vi: String,
    pub hour_can_chi_vi: String,
    pub solar_term_vi: String,
    pub shichen_branch: usize,
    pub shichen_name_vi: String,
    pub auspicious_guidance_vi: String,
    pub temporal: Option<NormalizedBirthTemporal>,
}

pub fn compute_server_thien_thoi(geo: &GeoTimeContext, now_ms: i64) -> ServerThienThoiPayload {
    let vn_ms = now_ms + 7 * 3_600_000;
    let total_secs = vn_ms.div_euclid(1000);
    let epoch_day = total_secs.div_euclid(86_400);
    let sec_of_day = total_secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_epoch_day(epoch_day);
    let hh = (sec_of_day / 3600) as u32;
    let mm = ((sec_of_day % 3600) / 60) as u32;

    let solar_date_label = format!("{d:02}/{m:02}/{y} · {hh:02}:{mm:02}");
    let solar_date = format!("{y}-{m:02}-{d:02}");

    let input = NormalizeBirthInput {
        year: y,
        month: m,
        day: d,
        hour: hh,
        minute: mm,
        second: Some(0),
        location: LocationQuery::NameOrCode("Hà Nội".to_string()),
        calendar_mode: Some(CalendarMode::VnHistorical),
        leap_month_policy: Some(LeapMonthPolicy::Keep),
        late_zi_policy: Some(LateZiPolicy::NextDay),
        migration_destination: None,
        iana_time_zone: None,
        time_mode: None,
    };

    match geo.normalize_birth_temporal(&input) {
        Ok(temporal) => {
            let lv = &temporal.lunar_active;
            let leap_tag = if lv.is_leap_month { " nhuận" } else { "" };
            let lunar_date_label = format!(
                "{:02}/{:02}{leap_tag} Âm lịch",
                lv.lunar_day, lv.lunar_month
            );
            let p = &temporal.pillars;
            let year_can_chi_vi = format!(
                "{} {}",
                p.lunar_year_pillar.stem_vi, p.lunar_year_pillar.branch_vi
            );
            let month_can_chi_vi = format!(
                "{} {}",
                p.bazi_month_pillar.stem_vi, p.bazi_month_pillar.branch_vi
            );
            let day_can_chi_vi = format!("{} {}", p.day_pillar.stem_vi, p.day_pillar.branch_vi);
            let hour_can_chi_vi = format!("{} {}", p.hour_pillar.stem_vi, p.hour_pillar.branch_vi);
            let branch = temporal.true_solar_time.shichen_branch;
            let shichen_name_vi = p.hour_pillar.branch_vi.clone();
            let solar_term_vi = temporal.solar_term.term_name_vi.clone();

            ServerThienThoiPayload {
                solar_date,
                lunar_date: lunar_date_label.clone(),
                can_chi_year: year_can_chi_vi.clone(),
                can_chi_month: month_can_chi_vi.clone(),
                can_chi_day: day_can_chi_vi.clone(),
                can_chi_hour: hour_can_chi_vi.clone(),
                solar_term: solar_term_vi.clone(),
                shichen_label: format!("Giờ {shichen_name_vi} ({hour_can_chi_vi})"),
                solar_date_label,
                lunar_date_label,
                year_can_chi_vi,
                month_can_chi_vi,
                day_can_chi_vi,
                hour_can_chi_vi,
                solar_term_vi,
                shichen_branch: branch,
                shichen_name_vi,
                auspicious_guidance_vi: AUSPICIOUS_BY_BRANCH[branch % 12].to_string(),
                temporal: Some(temporal),
            }
        }
        Err(_) => {
            let fallback_branch = (((hh + 1) % 24) / 2) as usize;
            ServerThienThoiPayload {
                solar_date,
                lunar_date: "Lịch Thiên Văn Đại Việt".to_string(),
                can_chi_year: "Bính Ngọ".to_string(),
                can_chi_month: "Kỷ Hợi".to_string(),
                can_chi_day: "Nhật Lệnh".to_string(),
                can_chi_hour: "Đương Thời".to_string(),
                solar_term: "Tiểu Tuyết".to_string(),
                shichen_label: "Đương Thời".to_string(),
                solar_date_label,
                lunar_date_label: "Lịch Thiên Văn Đại Việt".to_string(),
                year_can_chi_vi: "Bính Ngọ".to_string(),
                month_can_chi_vi: "Kỷ Hợi".to_string(),
                day_can_chi_vi: "Nhật Lệnh".to_string(),
                hour_can_chi_vi: "Đương Thời".to_string(),
                solar_term_vi: "Tiểu Tuyết".to_string(),
                shichen_branch: fallback_branch,
                shichen_name_vi: "Đương Thời".to_string(),
                auspicious_guidance_vi: AUSPICIOUS_BY_BRANCH[fallback_branch % 12].to_string(),
                temporal: None,
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerLocationCandidate {
    pub id: String,
    pub query_value: String,
    pub display_name: String,
    pub subtitle: String,
    pub badge_label: String,
    pub kind: String,
    pub canonical_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post2025_name: Option<String>,
    pub lat: f64,
    pub lon: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wide_longitude_warning: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchLocationsResult {
    pub items: Vec<ServerLocationCandidate>,
    pub resolved: Option<ResolvedLocation>,
}

struct IndexedLocation {
    candidate: ServerLocationCandidate,
    search_tokens: String,
}

fn build_location_catalog(geo: &GeoTimeContext) -> Vec<IndexedLocation> {
    let ds = geo.geo.dataset();
    let mut list = Vec::new();

    for h in &ds.historical_aliases {
        let mut toks = vec![h.name.as_str()];
        for a in &h.aliases {
            toks.push(a.as_str());
        }
        toks.push(h.note.as_str());
        list.push(IndexedLocation {
            candidate: ServerLocationCandidate {
                id: format!("alias:{}", h.name),
                query_value: h.name.clone(),
                display_name: h.name.clone(),
                subtitle: format!("{} · {:.4}°N, {:.4}°E", h.note, h.lat, h.lon),
                badge_label: "Địa danh lịch sử".to_string(),
                kind: "historical_alias".to_string(),
                canonical_name: h.name.clone(),
                post2025_name: None,
                lat: h.lat,
                lon: h.lon,
                wide_longitude_warning: None,
            },
            search_tokens: normalize_search_key(&toks.join(" "), false),
        });
    }

    for p34 in &ds.provinces_post_2025 {
        let merged_note = if p34.is_merged {
            format!("Sáp nhập 2025 ({})", p34.merged_from_63_names.join(" + "))
        } else {
            "Tỉnh/TP giữ nguyên địa giới 2025".to_string()
        };
        let mut toks = vec![p34.name.as_str(), p34.short_name.as_str(), p34.id.as_str()];
        for m in &p34.merged_from_63_names {
            toks.push(m.as_str());
        }
        list.push(IndexedLocation {
            candidate: ServerLocationCandidate {
                id: format!("p34:{}", p34.id),
                query_value: p34.short_name.clone(),
                display_name: p34.name.clone(),
                subtitle: format!("{merged_note} · {:.4}°N, {:.4}°E", p34.lat, p34.lon),
                badge_label: "34 Tỉnh/TP (2025)".to_string(),
                kind: "post2025".to_string(),
                canonical_name: p34.name.clone(),
                post2025_name: Some(p34.name.clone()),
                lat: p34.lat,
                lon: p34.lon,
                wide_longitude_warning: Some(p34.wide_longitude_warning),
            },
            search_tokens: normalize_search_key(&toks.join(" "), false),
        });
    }

    for p63 in &ds.provinces_legacy_63 {
        let toks = [
            p63.name.as_str(),
            p63.short_name.as_str(),
            p63.post_2025_name.as_str(),
            p63.code.as_str(),
        ];
        list.push(IndexedLocation {
            candidate: ServerLocationCandidate {
                id: format!("p63:{}", p63.code),
                query_value: p63.short_name.clone(),
                display_name: format!("{} (63 tỉnh cũ)", p63.name),
                subtitle: format!(
                    "Nay thuộc {} · {:.4}°N, {:.4}°E",
                    p63.post_2025_name, p63.lat, p63.lon
                ),
                badge_label: "63 Tỉnh cũ".to_string(),
                kind: "legacy63".to_string(),
                canonical_name: p63.name.clone(),
                post2025_name: Some(p63.post_2025_name.clone()),
                lat: p63.lat,
                lon: p63.lon,
                wide_longitude_warning: None,
            },
            search_tokens: normalize_search_key(&toks.join(" "), false),
        });
    }

    for sz in &ds.special_zones {
        let toks = [sz.name.as_str(), sz.short_name.as_str(), sz.id.as_str()];
        list.push(IndexedLocation {
            candidate: ServerLocationCandidate {
                id: format!("sz:{}", sz.id),
                query_value: sz.short_name.clone(),
                display_name: sz.name.clone(),
                subtitle: format!("Hải đảo / Đặc khu · {:.4}°N, {:.4}°E", sz.lat, sz.lon),
                badge_label: "Hải đảo · Đặc khu".to_string(),
                kind: "special_zone".to_string(),
                canonical_name: sz.name.clone(),
                post2025_name: None,
                lat: sz.lat,
                lon: sz.lon,
                wide_longitude_warning: None,
            },
            search_tokens: normalize_search_key(&toks.join(" "), false),
        });
    }

    for d in &ds.districts_legacy {
        let query_val = format!("{}, {}", d.name, d.province_63_name);
        let toks = [
            d.name.as_str(),
            d.province_63_name.as_str(),
            d.post_2025_name.as_str(),
            d.code.as_str(),
        ];
        list.push(IndexedLocation {
            candidate: ServerLocationCandidate {
                id: format!("dist:{}", d.code),
                query_value: query_val.clone(),
                display_name: format!("{} — {}", d.name, d.province_63_name),
                subtitle: format!(
                    "Tỉnh mới 2025: {} · {:.4}°N, {:.4}°E",
                    d.post_2025_name, d.lat, d.lon
                ),
                badge_label: "Quận / Huyện".to_string(),
                kind: "district".to_string(),
                canonical_name: query_val,
                post2025_name: Some(d.post_2025_name.clone()),
                lat: d.lat,
                lon: d.lon,
                wide_longitude_warning: None,
            },
            search_tokens: normalize_search_key(&toks.join(" "), false),
        });
    }

    list
}

pub fn search_server_locations(
    geo: &GeoTimeContext,
    raw_query: &str,
    limit: usize,
) -> SearchLocationsResult {
    let catalog = build_location_catalog(geo);
    let q = normalize_search_key(raw_query, false);

    let resolved = if !raw_query.trim().is_empty() {
        geo.resolve_location(&LocationQuery::NameOrCode(raw_query.trim().to_string()))
            .ok()
    } else {
        None
    };

    if q.is_empty() {
        return SearchLocationsResult {
            items: catalog
                .into_iter()
                .take(limit)
                .map(|e| e.candidate)
                .collect(),
            resolved,
        };
    }

    let q_short = normalize_search_key(raw_query, true);
    let mut scored: Vec<(ServerLocationCandidate, i32)> = Vec::new();

    for entry in catalog {
        let item = entry.candidate;
        let name_key = normalize_search_key(&item.query_value, true);
        let mut score = if name_key == q_short || name_key == q {
            100
        } else if !q_short.is_empty() && name_key.starts_with(&q_short) {
            80
        } else if entry.search_tokens.starts_with(&q) {
            70
        } else if entry.search_tokens.contains(&q) {
            50
        } else if q_short.len() >= 2 && entry.search_tokens.contains(&q_short) {
            40
        } else {
            0
        };

        if score > 0 {
            if matches!(
                item.kind.as_str(),
                "historical_alias" | "post2025" | "special_zone"
            ) {
                score += 5;
            }
            scored.push((item, score));
        }
    }

    scored.sort_by_key(|a| std::cmp::Reverse(a.1));
    SearchLocationsResult {
        items: scored.into_iter().take(limit).map(|(it, _)| it).collect(),
        resolved,
    }
}
