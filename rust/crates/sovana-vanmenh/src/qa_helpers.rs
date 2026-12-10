//! Pure-Rust 1:1 ports of `vanmenh/api/_lib/{expertQa (intent + year scanner), mcpRemote (tool schema), bundle (menh-cuc relation)}`.

use serde::{Deserialize, Serialize};
use sovana_east::EastContext;
use sovana_east::types::{Gender, SihuaTransform, ZiweiSilo};
use sovana_geo_time::NormalizedBirthTemporal;
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

pub const REMOTE_MCP_TOOLS_JSON: &str = include_str!("remote_mcp_tools.json");

fn strip_vietnamese(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.nfd() {
        let cp = ch as u32;
        if (0x0300..=0x036F).contains(&cp) {
            continue;
        }
        match ch {
            'đ' | 'Đ' => out.push('d'),
            _ => {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

fn has_word(haystack: &str, word: &str) -> bool {
    let bytes = haystack.as_bytes();
    let wbytes = word.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = haystack[start..].find(word) {
        let abs = start + pos;
        let left_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric() && bytes[abs - 1] != b'_';
        let right_idx = abs + wbytes.len();
        let right_ok = right_idx >= bytes.len()
            || !bytes[right_idx].is_ascii_alphanumeric() && bytes[right_idx] != b'_';
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

fn extract_year_1950_2100(norm: &str) -> Option<i32> {
    let bytes = norm.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    while i + 4 <= n {
        if bytes[i..i + 4].iter().all(u8::is_ascii_digit) {
            let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_';
            let right_ok = i + 4 == n
                || !bytes[i + 4].is_ascii_alphanumeric() && bytes[i + 4] != b'_';
            if left_ok && right_ok {
                if let Ok(y) = norm[i..i + 4].parse::<i32>() {
                    if (1950..=2100).contains(&y) {
                        return Some(y);
                    }
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

fn has_what_is_like(norm: &str) -> bool {
    if let Some(pos) = norm.find("what is ") {
        let rest = &norm[pos + "what is ".len()..];
        if rest.contains(" like") {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpertQaIntent {
    pub topic_id: String,
    pub sub_intent: String,
    pub focus_year: i32,
    pub has_explicit_year: bool,
}

pub fn classify_question_intent(
    question_text: &str,
    explicit_topic: Option<&str>,
    default_year: i32,
) -> ExpertQaIntent {
    let norm = strip_vietnamese(question_text);

    let mut focus_year = default_year.clamp(1900, 2100);
    let mut has_explicit_year = false;
    if let Some(y) = extract_year_1950_2100(&norm) {
        focus_year = y.clamp(1900, 2100);
        has_explicit_year = true;
    } else if contains_any(&norm, &["sang nam", "nam sau", "nam toi"]) {
        focus_year = (default_year + 1).clamp(1900, 2100);
        has_explicit_year = true;
    }

    let detected_topic: Option<&str> = if has_word(&norm, "vo")
        || has_word(&norm, "chong")
        || contains_any(
            &norm,
            &[
                "phu the",
                "cuoi",
                "ket hon",
                "vo chong",
                "tinh duyen",
                "tinh cam",
                "tinh yeu",
                "nguoi yeu",
                "ban gai",
                "ban trai",
                "hon nhan",
                "ban doi",
                "nua kia",
                "duyen",
                "chia tay",
                "ly hon",
                "yeu duong",
                "lap gia dinh",
            ],
        ) {
        Some("tinh-duyen")
    } else if contains_any(
        &norm,
        &[
            "nha dat",
            "mua nha",
            "ban nha",
            "mua dat",
            "bat dong san",
            "dat dai",
            "dien trach",
            "can ho",
            "chung cu",
            "chuyen nha",
            "xay nha",
        ],
    ) {
        Some("nha-dat")
    } else if contains_any(
        &norm,
        &[
            "con cai",
            "sinh con",
            "tu tuc",
            "bau bi",
            "nuoi con",
            "em be",
            "hiem muon",
        ],
    ) {
        Some("con-cai")
    } else if has_word(&norm, "benh")
        || contains_any(
            &norm,
            &[
                "suc khoe",
                "tat ach",
                "dau om",
                "phau thuat",
                "giac ngu",
                "mat ngu",
                "stress",
            ],
        )
    {
        Some("suc-khoe")
    } else if has_word(&norm, "giau")
        || has_word(&norm, "luong")
        || contains_any(
            &norm,
            &[
                "tien bac",
                "tai chinh",
                "tai bach",
                "dau tu",
                "hao tien",
                "no nan",
                "kinh te",
                "thu nhap",
                "kiem tien",
                "tich san",
                "tai loc",
                "kinh doanh",
            ],
        )
    {
        Some("tien-bac")
    } else if contains_any(
        &norm,
        &[
            "cong danh",
            "su nghiep",
            "cong viec",
            "nghe nghiep",
            "nhay viec",
            "doi viec",
            "chuyen viec",
            "thang chuc",
            "thang tien",
            "quan loc",
            "khoi nghiep",
            "mo cong ty",
            "lam chu",
            "lam thue",
            "thi cu",
            "hoc hanh",
        ],
    ) {
        Some("cong-danh")
    } else if (has_explicit_year && explicit_topic.is_none())
        || contains_any(&norm, &["nam nay", "van han", "luu nien", "thang nao"])
    {
        Some("nam-hien-tai")
    } else {
        None
    };

    let topic_id = detected_topic.or(explicit_topic).unwrap_or("cong-danh");

    let sub_intent = if topic_id == "tinh-duyen" {
        let has_explicit_timing_words = has_word(&norm, "when")
            || contains_any(
                &norm,
                &[
                    "bao nhieu tuoi",
                    "may tuoi",
                    "tuoi nao",
                    "nam nao",
                    "khi nao",
                    "bao gio",
                    "luc nao",
                    "thoi diem",
                    "what age",
                    "which year",
                ],
            );
        let has_spouse_trait_cue = has_what_is_like(&norm)
            || contains_any(
                &norm,
                &[
                    "nguoi nhu nao",
                    "nhu nao",
                    "nhu the nao",
                    "ra sao",
                    "the nao",
                    "tinh cach",
                    "tinh net",
                    "tinh tinh",
                    "con nguoi",
                    "ngoai hinh",
                    "nhan sac",
                    "voc dang",
                    "dac diem",
                    "hinh mau",
                    "mau nguoi",
                    "hop khong",
                    "co hop",
                    "tuong hop",
                    "cung nao",
                    "lam nghe gi",
                    "nghe nghiep",
                    "gia canh",
                    "tuoi gi",
                    "menh gi",
                    "chan dung",
                    "personality",
                    "trait",
                    "traits",
                    "character",
                    "appearance",
                    "look like",
                    "compatible",
                    "compatibility",
                    "kind of person",
                ],
            );
        let has_marriage_timing_cue = has_word(&norm, "when")
            || contains_any(
                &norm,
                &[
                    "bao nhieu tuoi",
                    "may tuoi",
                    "tuoi nao",
                    "nam nao",
                    "khi nao",
                    "bao gio",
                    "luc nao",
                    "thoi diem",
                    "nen duyen",
                    "cuoi",
                    "ket hon",
                    "lap gia dinh",
                    "som hay muon",
                    "muon hay som",
                    "what age",
                    "which year",
                    "get married",
                    "wedding",
                    "marriage timing",
                ],
            );
        if has_explicit_timing_words || (has_marriage_timing_cue && !has_spouse_trait_cue) {
            "TIMING_MARRIAGE"
        } else {
            "SPOUSE_PROFILE"
        }
    } else if topic_id == "cong-danh" {
        if contains_any(
            &norm,
            &[
                "nhay viec",
                "doi viec",
                "khoi nghiep",
                "mo cong ty",
                "lam chu",
                "lam rieng",
                "chuyen nganh",
            ],
        ) {
            "CAREER_PIVOT"
        } else {
            "CAREER_GENERAL"
        }
    } else if topic_id == "tien-bac" {
        "WEALTH_RISK"
    } else if topic_id == "nha-dat" {
        "PROPERTY_TIMING"
    } else if topic_id == "suc-khoe" {
        "HEALTH_CARE"
    } else if topic_id == "con-cai" {
        "CHILDREN_CARE"
    } else {
        "ANNUAL_OUTLOOK"
    };

    ExpertQaIntent {
        topic_id: topic_id.to_string(),
        sub_intent: sub_intent.to_string(),
        focus_year,
        has_explicit_year,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaiHanScoreItem {
    pub start_age: i64,
    pub end_age: i64,
    pub score: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedYearHighlight {
    pub year: i32,
    pub year_can_chi_vi: String,
    pub nominal_age: i64,
    pub score: i64,
    pub reasons: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn scan_forward_years(
    east: &EastContext,
    temporal: &NormalizedBirthTemporal,
    gender: Gender,
    silo: ZiweiSilo,
    start_year: i32,
    span_years: i32,
    target_palace_name: &str,
    target_branch_index: usize,
    opp_branch_index: usize,
    tri1_branch_index: usize,
    tri2_branch_index: usize,
    bonus_branches: &[usize],
    dai_han_roadmap: &[DaiHanScoreItem],
) -> Result<Vec<ScannedYearHighlight>, String> {
    let bonus_set: HashSet<usize> = bonus_branches.iter().copied().collect();
    let mut hits: Vec<ScannedYearHighlight> = Vec::new();

    for offset in 0..span_years {
        let y = start_year + offset;
        if y > 2100 {
            break;
        }
        let ys = east.cast_ziwei_chart(temporal, gender, silo, Some(y))?;
        let Some(ln) = ys.luu_nien.as_ref() else {
            continue;
        };

        let mut score = 0i64;
        let mut reasons: Vec<String> = Vec::new();

        if let Some(dh) = dai_han_roadmap
            .iter()
            .find(|d| ln.nominal_age >= d.start_age && ln.nominal_age <= d.end_age)
        {
            if dh.score >= 70 {
                score += 3;
            } else if dh.score <= 52 {
                score -= 2;
            }
        }

        if ln.luu_nien_palace_branch == target_branch_index {
            score += 5;
            reasons.push(format!("Lưu Thái Tuế nhập trực tiếp cung {target_palace_name}"));
        } else if ln.luu_nien_palace_branch == opp_branch_index {
            score += 3;
            reasons.push(format!("Lưu Thái Tuế xung chiếu cung {target_palace_name}"));
        } else if ln.luu_nien_palace_branch == tri1_branch_index
            || ln.luu_nien_palace_branch == tri2_branch_index
        {
            score += 2;
            reasons.push(format!("Lưu Thái Tuế hội tam hợp cung {target_palace_name}"));
        }

        if ln.tieu_han_palace_branch == target_branch_index {
            score += 4;
            reasons.push(format!("Tiểu Hạn đi vào cung {target_palace_name}"));
        } else if bonus_set.contains(&ln.tieu_han_palace_branch) {
            score += 3;
            reasons.push(format!(
                "Tiểu Hạn kích hoạt cung chứa cát tinh liên quan ({})",
                ys.palaces[ln.tieu_han_palace_branch].palace_name
            ));
        }

        if bonus_set.contains(&ln.luu_nien_palace_branch)
            && ln.luu_nien_palace_branch != target_branch_index
        {
            score += 3;
            reasons.push(format!(
                "Lưu Thái Tuế kích hoạt cung {}",
                ys.palaces[ln.luu_nien_palace_branch].palace_name
            ));
        }

        let ln_stars_target = ln
            .luu_dong_tinh_by_branch
            .get(target_branch_index)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if ln_stars_target.iter().any(|s| s == "Lưu Lộc Tồn") {
            score += 3;
            reasons.push(format!("Lưu Lộc Tồn nhập cung {target_palace_name}"));
        }
        if ln_stars_target.iter().any(|s| s == "Lưu Thiên Mã") {
            score += 2;
            reasons.push(format!("Lưu Thiên Mã kích động cung {target_palace_name}"));
        }

        for sh in &ln.luu_nien_sihua {
            if sh.branch_index == target_branch_index || sh.branch_index == opp_branch_index {
                match sh.transform {
                    SihuaTransform::HoaLoc => {
                        score += 4;
                        reasons.push(format!(
                            "Lưu Hóa Lộc ({}) chiếu cung {target_palace_name}",
                            sh.star_name
                        ));
                    }
                    SihuaTransform::HoaKhoa => {
                        score += 3;
                        reasons.push(format!(
                            "Lưu Hóa Khoa ({}) trợ lực cung {target_palace_name}",
                            sh.star_name
                        ));
                    }
                    SihuaTransform::HoaQuyen => {
                        score += 2;
                        reasons.push(format!(
                            "Lưu Hóa Quyền ({}) thúc đẩy cung {target_palace_name}",
                            sh.star_name
                        ));
                    }
                    SihuaTransform::HoaKy => {
                        score -= 3;
                    }
                }
            }
        }

        if !reasons.is_empty() && score >= 4 {
            let mut uniq: Vec<String> = Vec::new();
            for r in reasons {
                if !uniq.contains(&r) {
                    uniq.push(r);
                    if uniq.len() >= 2 {
                        break;
                    }
                }
            }
            hits.push(ScannedYearHighlight {
                year: y,
                year_can_chi_vi: ln.year_can_chi_vi.clone(),
                nominal_age: ln.nominal_age,
                score,
                reasons: uniq,
            });
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.year.cmp(&b.year)));
    hits.truncate(3);
    Ok(hits)
}

pub fn compute_menh_cuc_relation_vi(nap_am_vi: &str, cuc_number: u8) -> String {
    let last = nap_am_vi.split_whitespace().last().unwrap_or("");
    let cuc_el = match cuc_number {
        2 => "Thủy",
        3 => "Mộc",
        4 => "Kim",
        5 => "Thổ",
        6 => "Hỏa",
        _ => return String::new(),
    };
    let generates = |el: &str| match el {
        "Kim" => Some("Thủy"),
        "Thủy" => Some("Mộc"),
        "Mộc" => Some("Hỏa"),
        "Hỏa" => Some("Thổ"),
        "Thổ" => Some("Kim"),
        _ => None,
    };
    let overcomes = |el: &str| match el {
        "Kim" => Some("Mộc"),
        "Mộc" => Some("Thổ"),
        "Thổ" => Some("Thủy"),
        "Thủy" => Some("Hỏa"),
        "Hỏa" => Some("Kim"),
        _ => None,
    };
    if generates(last).is_none() {
        return String::new();
    }
    if last == cuc_el {
        format!("Mệnh Cục bình hòa ({last})")
    } else if generates(last) == Some(cuc_el) {
        format!("Mệnh {last} sinh Cục {cuc_el}")
    } else if generates(cuc_el) == Some(last) {
        format!("Cục {cuc_el} sinh Mệnh {last}")
    } else if overcomes(last) == Some(cuc_el) {
        format!("Mệnh {last} khắc Cục {cuc_el}")
    } else {
        format!("Cục {cuc_el} khắc Mệnh {last}")
    }
}
