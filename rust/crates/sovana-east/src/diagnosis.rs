//! Pure-Rust 2-Axis Differential Diagnosis & Contradiction Detector for
//! Zi Wei Dou Shu (`ZiweiChartIR`).
//!
//! Evaluates three independent natal/active-transit axes:
//! - `inner_mind` (Mệnh, Phúc Đức, Thân, and optional active Đại Vận)
//! - `outer_career` (Quan Lộc with Vô Chính Diệu borrowing + Tài Bạch)
//! - `love_axis` (Phu Thê)
//!
//! And detects structural contradictions (`ContradictionFlag`) such as
//! `InnerBurnoutStrongCareer`, `StrongWillBlockedCareer`, and `GoodCareerUnstableLove`.
//!
//! Zero filesystem I/O, zero hardcoded paths, `wasm32-unknown-unknown`-compatible.

use crate::types::{SihuaTransform, ZiweiChartIR, ZiweiPalaceIR, ZiweiStarIR};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AxisStatus {
    Strong,
    Mixed,
    Strained,
}

impl AxisStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strong => "STRONG",
            Self::Mixed => "MIXED",
            Self::Strained => "STRAINED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContradictionFlag {
    InnerBurnoutStrongCareer,
    StrongWillBlockedCareer,
    GoodCareerUnstableLove,
}

impl ContradictionFlag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InnerBurnoutStrongCareer => "INNER_BURNOUT_STRONG_CAREER",
            Self::StrongWillBlockedCareer => "STRONG_WILL_BLOCKED_CAREER",
            Self::GoodCareerUnstableLove => "GOOD_CAREER_UNSTABLE_LOVE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxisDiagnosis {
    pub status: AxisStatus,
    pub score: i32,
    pub summary: String,
    pub palaces_evaluated: Vec<String>,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxesReport {
    pub inner_mind: AxisDiagnosis,
    pub outer_career: AxisDiagnosis,
    pub love_axis: AxisDiagnosis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DifferentialDiagnosisReport {
    pub axes: AxesReport,
    pub contradiction_flags: Vec<ContradictionFlag>,
}

// ---- Internal Star & Palace Helpers ----

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

fn sihua_label_vi(t: SihuaTransform) -> &'static str {
    match t {
        SihuaTransform::HoaLoc => "Hóa Lộc",
        SihuaTransform::HoaQuyen => "Hóa Quyền",
        SihuaTransform::HoaKhoa => "Hóa Khoa",
        SihuaTransform::HoaKy => "Hóa Kỵ",
    }
}

fn is_lucky_sihua_transform(t: SihuaTransform) -> bool {
    matches!(
        t,
        SihuaTransform::HoaLoc | SihuaTransform::HoaQuyen | SihuaTransform::HoaKhoa
    )
}

fn fmt_star(s: &ZiweiStarIR) -> String {
    match s.brightness.as_deref().map(str::trim) {
        Some(b) if !b.is_empty() => format!("{}({})", s.name, b),
        _ => s.name.clone(),
    }
}

fn is_heavy_sha_career(name: &str) -> bool {
    matches!(
        norm(name).as_str(),
        "địa không" | "địa kiếp" | "đà la" | "kình dương" | "thiên hình" | "hóa kỵ"
    )
}

fn is_luc_sat_or_malefic(name: &str) -> bool {
    matches!(
        norm(name).as_str(),
        "địa không"
            | "địa kiếp"
            | "đà la"
            | "kình dương"
            | "hỏa tinh"
            | "linh tinh"
            | "thiên hình"
            | "hóa kỵ"
    )
}

fn is_emotional_strain(name: &str) -> bool {
    matches!(
        norm(name).as_str(),
        "thiên khốc" | "thiên hư" | "cô thần" | "quả tú" | "tang môn" | "bạch hổ" | "điếu khách"
    )
}

fn is_bright_mv(brightness: Option<&str>) -> bool {
    matches!(
        brightness.map(str::trim),
        Some("Miếu") | Some("Vượng") | Some("M") | Some("V")
    )
}

fn is_ham(brightness: Option<&str>) -> bool {
    matches!(brightness.map(str::trim), Some("Hãm") | Some("H"))
}

fn brightness_score(brightness: Option<&str>) -> i32 {
    match brightness.map(str::trim) {
        Some("Miếu") | Some("M") => 3,
        Some("Vượng") | Some("V") => 2,
        Some("Đắc") | Some("Đ") => 1,
        Some("Hãm") | Some("H") => -2,
        _ => 0,
    }
}

fn inner_major_brightness_score(brightness: Option<&str>) -> i32 {
    match brightness.map(str::trim) {
        Some("Miếu") | Some("Vượng") | Some("M") | Some("V") => 2,
        Some("Đắc") | Some("Đ") => 1,
        Some("Hãm") | Some("H") => -3,
        _ => 0,
    }
}

fn borrowed_major_brightness_score(brightness: Option<&str>) -> i32 {
    match brightness.map(str::trim) {
        Some("Miếu") | Some("Vượng") | Some("M") | Some("V") => 2,
        Some("Đắc") | Some("Đ") => 1,
        Some("Hãm") | Some("H") => -1,
        _ => 0,
    }
}

fn find_palace_by_branch(chart: &ZiweiChartIR, branch_index: usize) -> Option<&ZiweiPalaceIR> {
    let idx = branch_index % 12;
    chart.palaces.iter().find(|p| p.branch_index == idx)
}

fn find_palace_by_name<'a>(chart: &'a ZiweiChartIR, expected: &str) -> Option<&'a ZiweiPalaceIR> {
    let target = norm(expected);
    chart.palaces.iter().find(|p| norm(&p.palace_name) == target)
}

#[inline]
fn opposite_branch(branch_index: usize) -> usize {
    (branch_index + 6) % 12
}

#[inline]
fn tam_hop_branches(branch_index: usize) -> (usize, usize) {
    ((branch_index + 4) % 12, (branch_index + 8) % 12)
}

fn format_tuan_triet_tag(tuan: bool, triet: bool) -> &'static str {
    match (tuan, triet) {
        (true, true) => " [Tuần, Triệt]",
        (true, false) => " [Tuần]",
        (false, true) => " [Triệt]",
        (false, false) => "",
    }
}

fn collect_palace_sha_labels(p: &ZiweiPalaceIR) -> Vec<String> {
    let mut sha = Vec::new();
    for s in &p.minor_stars {
        if is_luc_sat_or_malefic(&s.name) {
            sha.push(fmt_star(s));
        }
    }
    for s in p.major_stars.iter().chain(p.minor_stars.iter()) {
        if s.sihua_transform == Some(SihuaTransform::HoaKy) {
            sha.push(format!("Hóa Kỵ ({})", s.name));
        }
    }
    sha
}

// ---- Public Diagnosis API ----

/// Run the full 2-Axis Differential Diagnosis (`inner_mind`, `outer_career`, `love_axis`)
/// and automatic `ContradictionFlag` detection on a `ZiweiChartIR`.
///
/// If `active_dai_han_branch` is `None`, falls back to
/// `chart.luu_nien.as_ref().and_then(|ln| ln.active_dai_han_palace_branch)`.
pub fn diagnose_ziwei_chart(
    chart: &ZiweiChartIR,
    active_dai_han_branch: Option<usize>,
) -> DifferentialDiagnosisReport {
    let dai_han_branch = active_dai_han_branch.or_else(|| {
        chart
            .luu_nien
            .as_ref()
            .and_then(|ln| ln.active_dai_han_palace_branch)
    });

    let inner_mind = evaluate_inner_mind(chart, dai_han_branch);
    let outer_career = evaluate_outer_career(chart);
    let love_axis = evaluate_love_axis(chart);
    let contradiction_flags = detect_contradictions(chart, &inner_mind, &outer_career, &love_axis);

    DifferentialDiagnosisReport {
        axes: AxesReport {
            inner_mind,
            outer_career,
            love_axis,
        },
        contradiction_flags,
    }
}

/// Evaluate the Inner Mind axis (`Mệnh`, `Phúc Đức`, `Thân`, and optional active `Đại Vận`).
pub fn evaluate_inner_mind(
    chart: &ZiweiChartIR,
    active_dai_han_branch: Option<usize>,
) -> AxisDiagnosis {
    let mut role_map: BTreeMap<usize, Vec<&'static str>> = BTreeMap::new();

    if let Some(p) = find_palace_by_name(chart, "Mệnh")
        .or_else(|| chart.palaces.iter().find(|p| p.is_menh))
    {
        role_map.entry(p.branch_index).or_default().push("Mệnh");
    }
    if let Some(p) = find_palace_by_name(chart, "Phúc Đức") {
        role_map.entry(p.branch_index).or_default().push("Phúc Đức");
    }
    if let Some(p) = chart.palaces.iter().find(|p| p.is_than) {
        role_map.entry(p.branch_index).or_default().push("Thân");
    }
    if let Some(br) = active_dai_han_branch {
        if let Some(p) = find_palace_by_branch(chart, br) {
            role_map.entry(p.branch_index).or_default().push("Đại Vận");
        }
    }

    let mut total_score = 0;
    let mut palaces_evaluated = Vec::new();
    let mut evidence = Vec::new();

    for (branch_idx, roles) in role_map {
        let Some(p) = find_palace_by_branch(chart, branch_idx) else {
            continue;
        };
        let role_label = roles.join("+");
        palaces_evaluated.push(format!(
            "{} ({} - {}){}",
            role_label,
            p.branch_vi,
            p.palace_name,
            format_tuan_triet_tag(p.tuan_trung, p.triet_lo)
        ));

        let mut p_score = 0;
        let mut details = Vec::new();

        for s in &p.major_stars {
            let delta = inner_major_brightness_score(s.brightness.as_deref());
            p_score += delta;
            details.push(format!("{} ({:+})", fmt_star(s), delta));

            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    p_score += 2;
                    details.push(format!("{} (+2)", sihua_label_vi(sh)));
                } else {
                    p_score -= 3;
                    details.push(format!("{} (-3)", sihua_label_vi(sh)));
                }
            }
        }

        for s in &p.minor_stars {
            if is_luc_sat_or_malefic(&s.name) {
                let is_severe = matches!(norm(&s.name).as_str(), "hóa kỵ" | "thiên hình")
                    || is_ham(s.brightness.as_deref());
                let delta = if is_severe { -3 } else { -2 };
                p_score += delta;
                details.push(format!("{} ({:+})", fmt_star(s), delta));
            } else if is_emotional_strain(&s.name) {
                p_score -= 1;
                details.push(format!("{} (-1)", s.name));
            }

            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    p_score += 2;
                    details.push(format!("{} (+2)", sihua_label_vi(sh)));
                } else {
                    p_score -= 3;
                    details.push(format!("{} (-3)", sihua_label_vi(sh)));
                }
            }
        }

        if p.tuan_trung {
            p_score -= 2;
            details.push("Tuần (-2)".to_string());
        }
        if p.triet_lo {
            p_score -= 2;
            details.push("Triệt (-2)".to_string());
        }

        // Opposite palace (Xung chiếu) heavy sha check
        if let Some(opp) = find_palace_by_branch(chart, opposite_branch(p.branch_index)) {
            let opp_sha = collect_palace_sha_labels(opp);
            if !opp_sha.is_empty() {
                let pen = (opp_sha.len() as i32).min(3);
                p_score -= pen;
                details.push(format!(
                    "Đối cung {} xung sát: {} (-{})",
                    opp.branch_vi,
                    opp_sha.join(", "),
                    pen
                ));
            }
        }

        // Multi-role convergence amplification when strained (e.g. Thân + Phúc Đức + Đại Vận)
        if roles.len() >= 2 && p_score < 0 {
            p_score -= 2;
            details.push(format!("Hội tụ {} vai trò cùng chịu áp lực (-2)", roles.len()));
        }

        total_score += p_score;
        evidence.push(format!(
            "{} tại {} [{}]: {}",
            role_label,
            p.branch_vi,
            p_score,
            if details.is_empty() {
                "Bình hòa".to_string()
            } else {
                details.join("; ")
            }
        ));
    }

    let status = if total_score >= 3 {
        AxisStatus::Strong
    } else if total_score <= -3 {
        AxisStatus::Strained
    } else {
        AxisStatus::Mixed
    };

    let summary = match status {
        AxisStatus::Strong => {
            "Trục Nội Tâm (Mệnh/Phúc/Thân/Đại Vận) vững vàng, ít sát tinh xung phá.".to_string()
        }
        AxisStatus::Mixed => {
            "Trục Nội Tâm đan xen cát hung, có áp lực nhưng vẫn giữ được thế cân bằng.".to_string()
        }
        AxisStatus::Strained => {
            "Trục Nội Tâm chịu áp lực lớn (chính tinh hãm, Tuần/Triệt hoặc sát tinh/Hình/Kỵ hội chiếu)."
                .to_string()
        }
    };

    AxisDiagnosis {
        status,
        score: total_score,
        summary,
        palaces_evaluated,
        evidence,
    }
}

/// Evaluate the Outer Career & Wealth axis (`Quan Lộc` with Vô Chính Diệu
/// opposite + tam-hợp + chiếu-Tài borrowing, plus `Tài Bạch`).
pub fn evaluate_outer_career(chart: &ZiweiChartIR) -> AxisDiagnosis {
    let mut score = 0;
    let mut palaces_evaluated = Vec::new();
    let mut evidence = Vec::new();

    let quan = find_palace_by_name(chart, "Quan Lộc");
    let tai = find_palace_by_name(chart, "Tài Bạch");

    if let Some(q) = quan {
        palaces_evaluated.push(format!(
            "Quan Lộc ({}){}",
            q.branch_vi,
            format_tuan_triet_tag(q.tuan_trung, q.triet_lo)
        ));

        let is_vcd = q.major_stars.is_empty();

        if is_vcd {
            // Vô Chính Diệu: borrow opposite palace (Phu Thê) + tam hợp (Mệnh, Tài Bạch)
            // + illuminating opposite of Tài Bạch (Phúc Đức)
            let opp_br = opposite_branch(q.branch_index);
            let (th1, th2) = tam_hop_branches(q.branch_index);
            let mut borrow_sources = vec![("Đối cung", opp_br), ("Tam hợp", th1), ("Tam hợp", th2)];
            if let Some(t) = tai {
                let tai_opp = opposite_branch(t.branch_index);
                if tai_opp != opp_br && tai_opp != th1 && tai_opp != th2 {
                    borrow_sources.push(("Chiếu Tài", tai_opp));
                }
            }

            let mut borrowed_notes = Vec::new();
            let mut seen_stars: HashSet<String> = HashSet::new();

            for (label, br) in borrow_sources {
                if let Some(src) = find_palace_by_branch(chart, br) {
                    for s in &src.major_stars {
                        let key = format!("{}-{}", src.branch_index, norm(&s.name));
                        if seen_stars.insert(key) {
                            let delta = borrowed_major_brightness_score(s.brightness.as_deref());
                            score += delta;
                            borrowed_notes.push(format!(
                                "{} {} ({} {}): {:+}",
                                label,
                                fmt_star(s),
                                src.palace_name,
                                src.branch_vi,
                                delta
                            ));
                        }
                        if let Some(sh) = s.sihua_transform {
                            if is_lucky_sihua_transform(sh) {
                                let sh_label = sihua_label_vi(sh);
                                let sh_key = format!("{}-{}", src.branch_index, norm(sh_label));
                                if seen_stars.insert(sh_key) {
                                    score += 2;
                                    borrowed_notes.push(format!(
                                        "{} {} ({} {}): +2",
                                        label, sh_label, src.palace_name, src.branch_vi
                                    ));
                                }
                            }
                        }
                    }

                    for s in &src.minor_stars {
                        if let Some(sh) = s.sihua_transform {
                            if is_lucky_sihua_transform(sh) {
                                let sh_label = sihua_label_vi(sh);
                                let sh_key = format!("{}-{}", src.branch_index, norm(sh_label));
                                if seen_stars.insert(sh_key) {
                                    score += 2;
                                    borrowed_notes.push(format!(
                                        "{} {} ({} {}): +2",
                                        label, sh_label, src.palace_name, src.branch_vi
                                    ));
                                }
                            }
                        }
                    }
                }
            }

            evidence.push(format!(
                "Quan Lộc Vô Chính Diệu tại {} -> mượn chính tinh & Tứ Hóa tốt: {}",
                q.branch_vi,
                borrowed_notes.join("; ")
            ));
        } else {
            let mut q_notes = Vec::new();
            for s in &q.major_stars {
                let delta = brightness_score(s.brightness.as_deref());
                score += delta;
                q_notes.push(format!("{} ({:+})", fmt_star(s), delta));
                if let Some(sh) = s.sihua_transform {
                    if is_lucky_sihua_transform(sh) {
                        score += 2;
                        q_notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                    }
                }
            }
            for s in &q.minor_stars {
                if let Some(sh) = s.sihua_transform {
                    if is_lucky_sihua_transform(sh) {
                        score += 2;
                        q_notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                    }
                }
            }
            if q.tuan_trung {
                score -= 2;
                q_notes.push("Tuần (-2)".to_string());
            }
            if q.triet_lo {
                score -= 2;
                q_notes.push("Triệt (-2)".to_string());
            }
            evidence.push(format!(
                "Quan Lộc tại {}: {}",
                q.branch_vi,
                q_notes.join("; ")
            ));
        }

        // Heavy sha directly inside Quan Lộc
        let q_sha = collect_palace_sha_labels(q);
        if !q_sha.is_empty() {
            let mut pen = (q_sha.len() as i32) * 2;
            if q_sha.len() >= 2 {
                pen += 1;
            }
            score -= pen;
            evidence.push(format!(
                "Quan Lộc gặp sát tinh/Hình/Kỵ tại cung: {} (-{})",
                q_sha.join(", "),
                pen
            ));
        } else {
            evidence.push(format!(
                "Quan Lộc tại {} sạch sát tinh nặng tại bản cung.",
                q.branch_vi
            ));
        }
    }

    if let Some(t) = tai {
        palaces_evaluated.push(format!(
            "Tài Bạch ({}){}",
            t.branch_vi,
            format_tuan_triet_tag(t.tuan_trung, t.triet_lo)
        ));
        let mut t_notes = Vec::new();
        let mut has_bright_major = false;

        for s in &t.major_stars {
            let delta = brightness_score(s.brightness.as_deref());
            if is_bright_mv(s.brightness.as_deref()) {
                has_bright_major = true;
            }
            score += delta;
            t_notes.push(format!("{} ({:+})", fmt_star(s), delta));
            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    score += 2;
                    t_notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                }
            }
        }
        for s in &t.minor_stars {
            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    score += 2;
                    t_notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                }
            }
        }

        let t_sha = collect_palace_sha_labels(t);
        if !t_sha.is_empty() {
            let per = if has_bright_major { 1 } else { 2 };
            let pen = (t_sha.len() as i32) * per;
            score -= pen;
            t_notes.push(format!("Sát tinh: {} (-{})", t_sha.join(", "), pen));
        }
        if t.tuan_trung {
            score -= 2;
            t_notes.push("Tuần (-2)".to_string());
        }
        if t.triet_lo {
            score -= 2;
            t_notes.push("Triệt (-2)".to_string());
        }

        evidence.push(format!(
            "Tài Bạch tại {}: {}",
            t.branch_vi,
            if t_notes.is_empty() {
                "Vô Chính Diệu, bình hòa".to_string()
            } else {
                t_notes.join("; ")
            }
        ));
    }

    let status = if score >= 4 {
        AxisStatus::Strong
    } else if score <= -3 {
        AxisStatus::Strained
    } else {
        AxisStatus::Mixed
    };

    let summary = match status {
        AxisStatus::Strong => {
            "Trục Sự Nghiệp - Tài Chính (Quan Lộc + Tài Bạch) có lực chiếu sáng/mượn sao tốt, đủ nền tảng phát triển."
                .to_string()
        }
        AxisStatus::Mixed => {
            "Trục Sự Nghiệp - Tài Chính ở mức trung bình, cần chọn thời vận và chiến lược phù hợp."
                .to_string()
        }
        AxisStatus::Strained => {
            "Trục Sự Nghiệp - Tài Chính bị sát tinh nặng hoặc Tuần/Triệt cản trở trực tiếp."
                .to_string()
        }
    };

    AxisDiagnosis {
        status,
        score,
        summary,
        palaces_evaluated,
        evidence,
    }
}

/// Evaluate the Love & Relationship axis (`Phu Thê`).
pub fn evaluate_love_axis(chart: &ZiweiChartIR) -> AxisDiagnosis {
    let mut score = 0;
    let mut palaces_evaluated = Vec::new();
    let mut evidence = Vec::new();

    if let Some(p) = find_palace_by_name(chart, "Phu Thê") {
        palaces_evaluated.push(format!(
            "Phu Thê ({}){}",
            p.branch_vi,
            format_tuan_triet_tag(p.tuan_trung, p.triet_lo)
        ));
        let mut notes = Vec::new();

        for s in &p.major_stars {
            let delta = brightness_score(s.brightness.as_deref());
            score += delta;
            notes.push(format!("{} ({:+})", fmt_star(s), delta));
            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    score += 2;
                    notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                } else {
                    score -= 2;
                    notes.push(format!("{} (-2)", sihua_label_vi(sh)));
                }
            }
        }

        for s in &p.minor_stars {
            if is_luc_sat_or_malefic(&s.name) {
                score -= 2;
                notes.push(format!("{} (-2)", fmt_star(s)));
            } else if is_emotional_strain(&s.name) {
                score -= 1;
                notes.push(format!("{} (-1)", s.name));
            }
            if let Some(sh) = s.sihua_transform {
                if is_lucky_sihua_transform(sh) {
                    score += 2;
                    notes.push(format!("{} (+2)", sihua_label_vi(sh)));
                } else {
                    score -= 2;
                    notes.push(format!("{} (-2)", sihua_label_vi(sh)));
                }
            }
        }

        if p.tuan_trung {
            score -= 2;
            notes.push("Tuần (-2)".to_string());
        }
        if p.triet_lo {
            score -= 2;
            notes.push("Triệt (-2)".to_string());
        }
        evidence.push(format!("Phu Thê tại {}: {}", p.branch_vi, notes.join("; ")));
    }

    let status = if score >= 3 {
        AxisStatus::Strong
    } else if score <= -3 {
        AxisStatus::Strained
    } else {
        AxisStatus::Mixed
    };

    let summary = match status {
        AxisStatus::Strong => {
            "Trục Tình Cảm (Phu Thê) hài hòa, chính tinh sáng và ít sát tinh.".to_string()
        }
        AxisStatus::Mixed => {
            "Trục Tình Cảm có cả điểm sáng lẫn thử thách, cần giao tiếp rõ ràng.".to_string()
        }
        AxisStatus::Strained => {
            "Trục Tình Cảm dễ trắc trở hoặc áp lực do Tuần/Triệt, sát tinh hoặc Hóa Kỵ hội tụ."
                .to_string()
        }
    };

    AxisDiagnosis {
        status,
        score,
        summary,
        palaces_evaluated,
        evidence,
    }
}

/// Detect structural contradiction flags across the three axes and key natal palaces.
pub fn detect_contradictions(
    chart: &ZiweiChartIR,
    inner_mind: &AxisDiagnosis,
    outer_career: &AxisDiagnosis,
    love_axis: &AxisDiagnosis,
) -> Vec<ContradictionFlag> {
    let mut flags = Vec::new();

    // 1. INNER_BURNOUT_STRONG_CAREER
    if outer_career.status == AxisStatus::Strong && inner_mind.status == AxisStatus::Strained {
        flags.push(ContradictionFlag::InnerBurnoutStrongCareer);
    }

    // 2. STRONG_WILL_BLOCKED_CAREER
    let menh_strong_will = find_palace_by_name(chart, "Mệnh")
        .or_else(|| chart.palaces.iter().find(|p| p.is_menh))
        .map(|m| {
            m.major_stars.iter().any(|s| {
                is_bright_mv(s.brightness.as_deref())
                    || s.sihua_transform == Some(SihuaTransform::HoaKhoa)
            }) || m
                .minor_stars
                .iter()
                .any(|s| s.sihua_transform == Some(SihuaTransform::HoaKhoa))
        })
        .unwrap_or(false);

    let quan_heavy_sha_count = find_palace_by_name(chart, "Quan Lộc")
        .map(|q| {
            let minor_sha = q
                .minor_stars
                .iter()
                .filter(|s| is_heavy_sha_career(&s.name))
                .count();
            let hoa_ky_count = q
                .major_stars
                .iter()
                .chain(q.minor_stars.iter())
                .filter(|s| s.sihua_transform == Some(SihuaTransform::HoaKy))
                .count();
            minor_sha + hoa_ky_count
        })
        .unwrap_or(0);

    if menh_strong_will && quan_heavy_sha_count >= 2 {
        flags.push(ContradictionFlag::StrongWillBlockedCareer);
    }

    // 3. GOOD_CAREER_UNSTABLE_LOVE
    if outer_career.status == AxisStatus::Strong && love_axis.status == AxisStatus::Strained {
        flags.push(ContradictionFlag::GoodCareerUnstableLove);
    }

    flags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::EastContext;
    use crate::types::{Gender, ZiweiSilo};
    use sovana_geo_time::{CalendarMode, GeoTimeContext, LocationQuery, NormalizeBirthInput};
    use std::path::PathBuf;

    fn load_contexts() -> (GeoTimeContext, EastContext) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin"))
            .expect("read ephemeris_1900_2100.bin");
        let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json"))
            .expect("read vn_bi_temporal_geo.json");
        let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json"))
            .expect("read vn_tz_regimes.json");
        let elec = std::fs::read(root.join("specs/axioms/electional.json"))
            .expect("read electional.json");
        let geo_ctx = GeoTimeContext::from_bytes(&eph, &geo, &tz, &elec).expect("GeoTimeContext");

        let np = std::fs::read(root.join("specs/axioms/nam-phai.json")).expect("nam-phai.json");
        let tt = std::fs::read(root.join("specs/axioms/toan-thu.json")).expect("toan-thu.json");
        let bp = std::fs::read(root.join("specs/axioms/bac-phai-phi-tinh.json"))
            .expect("bac-phai-phi-tinh.json");
        let bz = std::fs::read(root.join("specs/axioms/bazi.json")).expect("bazi.json");
        let ly = std::fs::read(root.join("specs/axioms/liuyao.json")).expect("liuyao.json");
        let pat = std::fs::read(root.join("specs/axioms/ziwei-patterns.json"))
            .expect("ziwei-patterns.json");
        let east_ctx =
            EastContext::from_bytes(&np, &tt, &bp, &bz, &ly, &pat).expect("EastContext");

        (geo_ctx, east_ctx)
    }

    fn cast_nam_phai(
        geo_ctx: &GeoTimeContext,
        east_ctx: &EastContext,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        gender: Gender,
        target_year: Option<i32>,
    ) -> ZiweiChartIR {
        let birth = NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second: Some(0),
            location: LocationQuery::NameOrCode("Hà Nội".to_string()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnUtc7),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        };
        let temporal = geo_ctx
            .normalize_birth_temporal(&birth)
            .expect("normalize_birth_temporal");
        east_ctx
            .cast_ziwei_chart(&temporal, gender, ZiweiSilo::NamPhai, target_year)
            .expect("cast_ziwei_chart")
    }

    #[test]
    fn test_case_20_inner_burnout_strong_career() {
        let (geo_ctx, east_ctx) = load_contexts();
        let chart = cast_nam_phai(
            &geo_ctx,
            &east_ctx,
            1998,
            5,
            11,
            14,
            30,
            Gender::Male,
            Some(2026),
        );
        let report = diagnose_ziwei_chart(&chart, None);

        assert_eq!(
            report.axes.inner_mind.status,
            AxisStatus::Strained,
            "CASE-20 inner_mind expected Strained, got {:?} (score={}, evidence={:?})",
            report.axes.inner_mind.status,
            report.axes.inner_mind.score,
            report.axes.inner_mind.evidence
        );
        assert_eq!(
            report.axes.outer_career.status,
            AxisStatus::Strong,
            "CASE-20 outer_career expected Strong, got {:?} (score={}, evidence={:?})",
            report.axes.outer_career.status,
            report.axes.outer_career.score,
            report.axes.outer_career.evidence
        );
        assert!(
            report
                .contradiction_flags
                .contains(&ContradictionFlag::InnerBurnoutStrongCareer),
            "CASE-20 expected InnerBurnoutStrongCareer flag, got {:?}",
            report.contradiction_flags
        );
    }

    #[test]
    fn test_case_28_strong_will_blocked_career() {
        let (geo_ctx, east_ctx) = load_contexts();
        let chart = cast_nam_phai(
            &geo_ctx,
            &east_ctx,
            2005,
            7,
            26,
            18,
            0,
            Gender::Male,
            Some(2026),
        );
        let report = diagnose_ziwei_chart(&chart, None);

        assert!(
            report
                .contradiction_flags
                .contains(&ContradictionFlag::StrongWillBlockedCareer),
            "CASE-28 expected StrongWillBlockedCareer flag, got {:?} (inner={:?}, career={:?}, love={:?})",
            report.contradiction_flags,
            report.axes.inner_mind,
            report.axes.outer_career,
            report.axes.love_axis
        );
    }
}
