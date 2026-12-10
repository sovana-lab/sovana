//! Pure-Rust deterministic Pythagorean & Chaldean Numerology, Western Solar Sign,
//! and 3-Tradition Convergence (Tử Vi × Bát Tự × Thần Số Học) matching
//! `vanmenh/api/_lib/numerology.ts` 1:1.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyPinnacle {
    pub index: u8,
    pub number: u32,
    pub start_age: u32,
    pub end_age: Option<u32>,
    pub is_active: bool,
    pub theme_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyChallenge {
    pub index: u8,
    pub number: u32,
    pub theme_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyResult {
    pub normalized_name: String,
    pub life_path: u32,
    pub life_path_base: u32,
    pub expression: Option<u32>,
    pub soul_urge: Option<u32>,
    pub personality: Option<u32>,
    pub birthday: u32,
    pub personal_year: u32,
    pub chaldean_expression: Option<u32>,
    pub chaldean_compound: Option<u32>,
    pub solar_sign_vi: String,
    pub solar_element_vi: String,
    pub pinnacles: Vec<NumerologyPinnacle>,
    pub challenges: Vec<NumerologyChallenge>,
    pub karmic_debts: Vec<String>,
    pub life_path_theme_vi: String,
    pub personal_year_theme_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConvergencePillars {
    pub tu_vi_vi: String,
    pub bat_tu_vi: String,
    pub than_so_hoc_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CrossTraditionConvergenceResult {
    pub alignment_score: u32,
    pub headline_vi: String,
    pub pillars: ConvergencePillars,
    pub shared_themes_vi: Vec<String>,
    pub timing_pulse_vi: String,
    pub actionable_focus_vi: String,
    pub disclaimer_vi: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyInput {
    #[serde(default)]
    pub full_name: Option<String>,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub target_year: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveDaiHanRef {
    pub palace_name: String,
    pub start_age: i32,
    pub end_age: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvergenceZiweiInput {
    pub nap_am_vi: String,
    #[serde(default)]
    pub menh_stars: Option<Vec<String>>,
    #[serde(default)]
    pub is_vo_chinh_dieu: Option<bool>,
    #[serde(default)]
    pub cuc_name_vi: Option<String>,
    #[serde(default)]
    pub cuc_element_vi: Option<String>,
    #[serde(default)]
    pub active_dai_han: Option<ActiveDaiHanRef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvergenceBaziInput {
    pub day_master_stem_vi: String,
    pub day_master_element: String,
    pub strength_label_vi: String,
    #[serde(default)]
    pub dung_than_element_vi: Option<String>,
    #[serde(default)]
    pub hy_than_element_vi: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvergenceInput {
    pub numerology: NumerologyResult,
    pub target_year: i32,
    pub is_invariant_only: bool,
    pub ziwei: ConvergenceZiweiInput,
    pub bazi: ConvergenceBaziInput,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyAndConvergenceInput {
    #[serde(default)]
    pub full_name: Option<String>,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub target_year: i32,
    pub is_invariant_only: bool,
    pub ziwei: ConvergenceZiweiInput,
    pub bazi: ConvergenceBaziInput,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumerologyAndConvergenceOutput {
    pub numerology: NumerologyResult,
    pub convergence: CrossTraditionConvergenceResult,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarSignInfo {
    pub solar_sign_vi: String,
    pub solar_element_vi: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TraitTag {
    Lead,
    Harmony,
    Express,
    Struct,
    Freedom,
    Care,
    Analyze,
    Exec,
    Wisdom,
}

struct NumberArchetype {
    title_vi: &'static str,
    theme_vi: &'static str,
    pinnacle_theme_vi: &'static str,
    challenge_theme_vi: &'static str,
    element_vi: &'static str,
    trait_tag: TraitTag,
}

fn archetype_for(num: u32) -> &'static NumberArchetype {
    const A0: NumberArchetype = NumberArchetype {
        title_vi: "Thử thách tổng hòa",
        theme_vi: "Làm chủ mọi bài học cùng lúc, giữ tâm thế tĩnh lặng trước biến số.",
        pinnacle_theme_vi: "Tổng hòa và tự chủ toàn diện.",
        challenge_theme_vi: "Đứng vững trước áp lực đa chiều, không phân tán nội lực.",
        element_vi: "Thổ",
        trait_tag: TraitTag::Wisdom,
    };
    const A1: NumberArchetype = NumberArchetype {
        title_vi: "Tiên phong & Tự chủ",
        theme_vi: "Khởi xướng hướng đi mới, quyết đoán và tự lập cao.",
        pinnacle_theme_vi: "Khẳng định dấu ấn cá nhân, tự lập dẫn đầu.",
        challenge_theme_vi: "Cân bằng cái tôi và biết lắng nghe để tránh độc đoán.",
        element_vi: "Hỏa",
        trait_tag: TraitTag::Lead,
    };
    const A2: NumberArchetype = NumberArchetype {
        title_vi: "Kết nối & Tinh tế",
        theme_vi: "Nhạy bén cảm xúc, giỏi hòa giải và hợp tác bền bỉ.",
        pinnacle_theme_vi: "Xây dựng quan hệ tin cậy, đồng hành và ngoại giao.",
        challenge_theme_vi: "Giữ ranh giới cá nhân, tránh nhạy cảm quá mức.",
        element_vi: "Thủy",
        trait_tag: TraitTag::Harmony,
    };
    const A3: NumberArchetype = NumberArchetype {
        title_vi: "Biểu đạt & Sáng tạo",
        theme_vi: "Truyền cảm hứng bằng ngôn từ, tư duy cởi mở và linh hoạt.",
        pinnacle_theme_vi: "Mở rộng giao tiếp, sáng tạo và lan tỏa giá trị.",
        challenge_theme_vi: "Giữ kỷ luật hoàn thành việc đang dở thay vì ôm đồm.",
        element_vi: "Mộc",
        trait_tag: TraitTag::Express,
    };
    const A4: NumberArchetype = NumberArchetype {
        title_vi: "Kỷ luật & Nền tảng",
        theme_vi: "Thực tế, bài bản, dựng xây hệ thống vững chãi từng bước.",
        pinnacle_theme_vi: "Củng cố chuyên môn, tài sản và quy trình dài hạn.",
        challenge_theme_vi: "Tránh cứng nhắc quá mức, mở lòng đón phương án linh hoạt.",
        element_vi: "Thổ",
        trait_tag: TraitTag::Struct,
    };
    const A5: NumberArchetype = NumberArchetype {
        title_vi: "Biến chuyển & Tự do",
        theme_vi: "Ưa trải nghiệm mới, thích nghi nhanh với dịch chuyển.",
        pinnacle_theme_vi: "Bứt phá khỏi vùng an toàn, mở rộng biên độ sống.",
        challenge_theme_vi: "Rèn sự kiên định để đổi mới không hóa thành bốc đồng.",
        element_vi: "Mộc",
        trait_tag: TraitTag::Freedom,
    };
    const A6: NumberArchetype = NumberArchetype {
        title_vi: "Trách nhiệm & Nuôi dưỡng",
        theme_vi: "Chăm lo gia đạo, tạo giá trị bền vững cho tập thể.",
        pinnacle_theme_vi: "Gắn kết gia đình, cộng đồng và phụng sự có chiều sâu.",
        challenge_theme_vi: "Không gánh thay quá mức, giữ cân bằng cho bản thân.",
        element_vi: "Thổ",
        trait_tag: TraitTag::Care,
    };
    const A7: NumberArchetype = NumberArchetype {
        title_vi: "Chiêm nghiệm & Tinh luyện",
        theme_vi: "Đào sâu bản chất, nghiên cứu độc lập và trực giác sắc bén.",
        pinnacle_theme_vi: "Đào sâu học thuật, nghiên cứu và nội tâm chín muồi.",
        challenge_theme_vi: "Mở lòng chia sẻ tri thức, tránh khép kín cô lập.",
        element_vi: "Kim",
        trait_tag: TraitTag::Analyze,
    };
    const A8: NumberArchetype = NumberArchetype {
        title_vi: "Thực thi & Thành tựu",
        theme_vi: "Quản trị nguồn lực, tài chính và khát vọng thành công hữu hình.",
        pinnacle_theme_vi: "Thu hoạch thành quả vật chất, khẳng định năng lực điều hành.",
        challenge_theme_vi: "Điều phối tham vọng hài hòa với đạo đức và sức khỏe.",
        element_vi: "Kim",
        trait_tag: TraitTag::Exec,
    };
    const A9: NumberArchetype = NumberArchetype {
        title_vi: "Hoàn tất & Nhân văn",
        theme_vi: "Tầm nhìn bao quát, buông bỏ điều cũ để phụng sự rộng mở.",
        pinnacle_theme_vi: "Đóng chu kỳ cũ, lan tỏa kinh nghiệm và giá trị cộng đồng.",
        challenge_theme_vi: "Học cách buông đúng lúc, không nặng lòng quá khứ.",
        element_vi: "Hỏa",
        trait_tag: TraitTag::Wisdom,
    };
    const A11: NumberArchetype = NumberArchetype {
        title_vi: "Trực giác & Khai sáng (Master 11)",
        theme_vi: "Trực giác mạnh, nhạy bén xu hướng tinh thần và truyền cảm hứng.",
        pinnacle_theme_vi: "Kích hoạt tầm nhìn trực giác và vai trò định hướng tinh thần.",
        challenge_theme_vi: "Chuyển hóa áp lực nhạy cảm thành hành động thực tế.",
        element_vi: "Thủy",
        trait_tag: TraitTag::Harmony,
    };
    const A22: NumberArchetype = NumberArchetype {
        title_vi: "Kiến tạo đại cục (Master 22)",
        theme_vi: "Biến tầm nhìn lớn thành công trình, tổ chức thực tế có sức bền.",
        pinnacle_theme_vi: "Xây dựng nền tảng quy mô lớn, kết hợp lý tưởng và kỷ luật.",
        challenge_theme_vi: "Chia nhỏ mục tiêu lớn để tránh quá tải.",
        element_vi: "Thổ",
        trait_tag: TraitTag::Struct,
    };
    const A33: NumberArchetype = NumberArchetype {
        title_vi: "Phụng sự & Nâng đỡ (Master 33)",
        theme_vi: "Trách nhiệm cao với cộng đồng, chữa lành và dẫn dắt bằng tấm lòng.",
        pinnacle_theme_vi: "Lan tỏa tri thức, nâng đỡ tập thể ở tầm rộng.",
        challenge_theme_vi: "Giữ vững năng lượng cá nhân trước kỳ vọng lớn.",
        element_vi: "Thổ",
        trait_tag: TraitTag::Care,
    };
    match num {
        0 => &A0,
        1 => &A1,
        2 => &A2,
        3 => &A3,
        4 => &A4,
        5 => &A5,
        6 => &A6,
        7 => &A7,
        8 => &A8,
        9 => &A9,
        11 => &A11,
        22 => &A22,
        33 => &A33,
        other => archetype_for(reduce_pythagorean(other as i64, false)),
    }
}

fn personal_year_theme(py: u32) -> &'static str {
    match py {
        1 => "Năm 1 · Khởi sự hướng mới, đặt viên gạch đầu chu kỳ 9 năm.",
        2 => "Năm 2 · Kết nối, kiên nhẫn ươm mầm và phối hợp đối tác.",
        3 => "Năm 3 · Mở rộng giao tiếp, biểu đạt ý tưởng và học hỏi.",
        4 => "Năm 4 · Siết kỷ luật, củng cố nền tảng tài chính và quy trình.",
        5 => "Năm 5 · Dịch chuyển, linh hoạt nắm bắt bước ngoặt mới.",
        6 => "Năm 6 · Chăm lo gia đạo, trách nhiệm và ổn định hậu phương.",
        7 => "Năm 7 · Chậm lại để chiêm nghiệm, nâng cấp chuyên môn sâu.",
        8 => "Năm 8 · Thu hoạch thành quả thực tế, tăng tốc tài chính và vị thế.",
        9 => "Năm 9 · Tổng kết, thanh lọc việc cũ để chuẩn bị chu kỳ mới.",
        _ => "Năm 1 · Khởi sự hướng mới, đặt viên gạch đầu chu kỳ 9 năm.",
    }
}

fn pythagorean_val(b: u8) -> u32 {
    match b {
        b'A' | b'J' | b'S' => 1,
        b'B' | b'K' | b'T' => 2,
        b'C' | b'L' | b'U' => 3,
        b'D' | b'M' | b'V' => 4,
        b'E' | b'N' | b'W' => 5,
        b'F' | b'O' | b'X' => 6,
        b'G' | b'P' | b'Y' => 7,
        b'H' | b'Q' | b'Z' => 8,
        b'I' | b'R' => 9,
        _ => 0,
    }
}

fn chaldean_val(b: u8) -> u32 {
    match b {
        b'A' | b'I' | b'J' | b'Q' | b'Y' => 1,
        b'B' | b'K' | b'R' => 2,
        b'C' | b'G' | b'L' | b'S' => 3,
        b'D' | b'M' | b'T' => 4,
        b'E' | b'H' | b'N' | b'X' => 5,
        b'U' | b'V' | b'W' => 6,
        b'O' | b'Z' => 7,
        b'F' | b'P' => 8,
        _ => 0,
    }
}

fn sum_digits(mut x: u32) -> u32 {
    let mut s = 0;
    while x > 0 {
        s += x % 10;
        x /= 10;
    }
    s
}

pub fn reduce_pythagorean(value: i64, keep_masters: bool) -> u32 {
    let mut n = value.unsigned_abs() as u32;
    while n > 9 {
        if keep_masters && matches!(n, 11 | 22 | 33) {
            return n;
        }
        n = sum_digits(n);
    }
    n
}

fn reduce_keep_11_22(value: i64) -> u32 {
    let mut n = value.unsigned_abs() as u32;
    while n > 9 {
        if matches!(n, 11 | 22) {
            return n;
        }
        n = sum_digits(n);
    }
    n
}

fn karmic_label(n: u32) -> Option<&'static str> {
    match n {
        13 => Some("13/4"),
        14 => Some("14/5"),
        16 => Some("16/7"),
        19 => Some("19/1"),
        _ => None,
    }
}

fn collect_karmic_debts(start_value: u32, out: &mut BTreeSet<String>) {
    let mut n = start_value;
    if let Some(lbl) = karmic_label(n) {
        out.insert(lbl.to_string());
    }
    while n > 9 {
        if matches!(n, 11 | 22 | 33) {
            break;
        }
        n = sum_digits(n);
        if let Some(lbl) = karmic_label(n) {
            out.insert(lbl.to_string());
        }
    }
}

pub fn normalize_vietnamese_letters(raw_name: Option<&str>) -> String {
    let Some(raw) = raw_name else {
        return String::new();
    };
    let replaced = raw.replace('đ', "d").replace('Đ', "D");
    let mut out = String::with_capacity(replaced.len());
    for ch in replaced.nfd() {
        let code = ch as u32;
        if (0x0300..=0x036F).contains(&code) {
            continue;
        }
        let up = ch.to_ascii_uppercase();
        if up.is_ascii_alphabetic() {
            out.push(up);
        }
    }
    out
}

fn tokenize_normalized_words(raw_name: Option<&str>) -> Vec<String> {
    let Some(raw) = raw_name else {
        return Vec::new();
    };
    raw.trim()
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '\'' | '.'))
        .map(|tok| normalize_vietnamese_letters(Some(tok)))
        .filter(|tok| !tok.is_empty())
        .collect()
}

fn is_core_vowel(b: u8) -> bool {
    matches!(b, b'A' | b'E' | b'I' | b'O' | b'U')
}

fn is_vowel_at(word: &[u8], idx: usize) -> bool {
    let ch = word[idx];
    if is_core_vowel(ch) {
        return true;
    }
    if ch != b'Y' {
        return false;
    }
    if !word.iter().any(|&c| is_core_vowel(c)) {
        return true;
    }
    let prev = if idx > 0 { word[idx - 1] } else { 0 };
    let prev2 = if idx > 1 { word[idx - 2] } else { 0 };
    let next = if idx + 1 < word.len() { word[idx + 1] } else { 0 };
    let after_qu = prev == b'U' && prev2 == b'Q';
    if idx + 1 == word.len() && prev == b'U' {
        return true;
    }
    let preceded_by_vowel = is_core_vowel(prev) && !after_qu;
    let followed_by_vowel = is_core_vowel(next);
    !preceded_by_vowel && !followed_by_vowel
}

pub fn get_western_solar_sign(month: u32, day: u32) -> SolarSignInfo {
    let md = month * 100 + day;
    let (sign, elem) = if (321..=419).contains(&md) {
        ("Bạch Dương", "Lửa")
    } else if (420..=520).contains(&md) {
        ("Kim Ngưu", "Đất")
    } else if (521..=620).contains(&md) {
        ("Song Tử", "Khí")
    } else if (621..=722).contains(&md) {
        ("Cự Giải", "Nước")
    } else if (723..=822).contains(&md) {
        ("Sư Tử", "Lửa")
    } else if (823..=922).contains(&md) {
        ("Xử Nữ", "Đất")
    } else if (923..=1022).contains(&md) {
        ("Thiên Bình", "Khí")
    } else if (1023..=1121).contains(&md) {
        ("Bọ Cạp", "Nước")
    } else if (1122..=1221).contains(&md) {
        ("Nhân Mã", "Lửa")
    } else if md >= 1222 || md <= 119 {
        ("Ma Kết", "Đất")
    } else if (120..=218).contains(&md) {
        ("Bảo Bình", "Khí")
    } else {
        ("Song Ngư", "Nước")
    };
    SolarSignInfo {
        solar_sign_vi: sign.to_string(),
        solar_element_vi: elem.to_string(),
    }
}

pub fn compute_numerology(input: &NumerologyInput) -> NumerologyResult {
    let words = tokenize_normalized_words(input.full_name.as_deref());
    let normalized_name = words.join("");

    let r_day = reduce_pythagorean(input.day as i64, true);
    let r_month = reduce_pythagorean(input.month as i64, true);
    let r_year = reduce_pythagorean(input.year as i64, true);
    let life_path_raw_sum = r_day + r_month + r_year;
    let life_path = reduce_pythagorean(life_path_raw_sum as i64, true);
    let life_path_base = reduce_pythagorean(life_path as i64, false);

    let birthday = reduce_keep_11_22(input.day as i64);

    let r_day_base = reduce_pythagorean(input.day as i64, false);
    let r_month_base = reduce_pythagorean(input.month as i64, false);
    let r_year_base = reduce_pythagorean(input.year as i64, false);
    let r_target_year_base = reduce_pythagorean(input.target_year as i64, false);
    let personal_year =
        reduce_pythagorean((r_day_base + r_month_base + r_target_year_base) as i64, false);

    let mut expression: Option<u32> = None;
    let mut soul_urge: Option<u32> = None;
    let mut personality: Option<u32> = None;
    let mut chaldean_expression: Option<u32> = None;
    let mut chaldean_compound: Option<u32> = None;

    let mut karmic_set: BTreeSet<String> = BTreeSet::new();
    if let Some(lbl) = karmic_label(input.day) {
        karmic_set.insert(lbl.to_string());
    }
    collect_karmic_debts(life_path_raw_sum, &mut karmic_set);

    if !normalized_name.is_empty() {
        let mut expr_sum = 0u32;
        let mut vowel_sum = 0u32;
        let mut cons_sum = 0u32;
        let mut has_vowel = false;
        let mut has_cons = false;
        let mut chaldean_sum = 0u32;

        for word in &words {
            let bytes = word.as_bytes();
            for i in 0..bytes.len() {
                let p_val = pythagorean_val(bytes[i]);
                let c_val = chaldean_val(bytes[i]);
                expr_sum += p_val;
                chaldean_sum += c_val;
                if is_vowel_at(bytes, i) {
                    vowel_sum += p_val;
                    has_vowel = true;
                } else {
                    cons_sum += p_val;
                    has_cons = true;
                }
            }
        }
        expression = Some(reduce_pythagorean(expr_sum as i64, true));
        soul_urge = if has_vowel {
            Some(reduce_pythagorean(vowel_sum as i64, true))
        } else {
            None
        };
        personality = if has_cons {
            Some(reduce_pythagorean(cons_sum as i64, true))
        } else {
            None
        };
        chaldean_compound = Some(chaldean_sum);
        chaldean_expression = Some(reduce_pythagorean(chaldean_sum as i64, false));
        collect_karmic_debts(expr_sum, &mut karmic_set);
    }

    let p1_num = reduce_keep_11_22((r_month_base + r_day_base) as i64);
    let p2_num = reduce_keep_11_22((r_day_base + r_year_base) as i64);
    let p3_num = reduce_keep_11_22((p1_num + p2_num) as i64);
    let p4_num = reduce_keep_11_22((r_month_base + r_year_base) as i64);

    let end1 = 36 - life_path_base;
    let end2 = end1 + 9;
    let end3 = end2 + 9;
    let current_age = (input.target_year - input.year).max(0) as u32;

    let specs = [
        (1u8, p1_num, 0u32, Some(end1)),
        (2, p2_num, end1 + 1, Some(end2)),
        (3, p3_num, end2 + 1, Some(end3)),
        (4, p4_num, end3 + 1, None),
    ];
    let pinnacles = specs
        .iter()
        .map(|&(index, number, start_age, end_age)| {
            let is_active = match end_age {
                None => current_age >= start_age,
                Some(ea) => current_age >= start_age && current_age <= ea,
            };
            NumerologyPinnacle {
                index,
                number,
                start_age,
                end_age,
                is_active,
                theme_vi: archetype_for(number).pinnacle_theme_vi.to_string(),
            }
        })
        .collect();

    let c1 = r_month_base.abs_diff(r_day_base);
    let c2 = r_day_base.abs_diff(r_year_base);
    let c3 = c1.abs_diff(c2);
    let c4 = r_month_base.abs_diff(r_year_base);
    let challenges = [
        (1u8, c1),
        (2, c2),
        (3, c3),
        (4, c4),
    ]
    .iter()
    .map(|&(index, number)| NumerologyChallenge {
        index,
        number,
        theme_vi: archetype_for(number).challenge_theme_vi.to_string(),
    })
    .collect();

    let solar = get_western_solar_sign(input.month, input.day);
    let life_arch = archetype_for(life_path);

    NumerologyResult {
        normalized_name,
        life_path,
        life_path_base,
        expression,
        soul_urge,
        personality,
        birthday,
        personal_year,
        chaldean_expression,
        chaldean_compound,
        solar_sign_vi: solar.solar_sign_vi,
        solar_element_vi: solar.solar_element_vi,
        pinnacles,
        challenges,
        karmic_debts: karmic_set.into_iter().collect(),
        life_path_theme_vi: format!("{} — {}", life_arch.title_vi, life_arch.theme_vi),
        personal_year_theme_vi: personal_year_theme(personal_year).to_string(),
    }
}

fn element_generates(el: &str) -> &'static str {
    match el {
        "Kim" => "Thủy",
        "Thủy" => "Mộc",
        "Mộc" => "Hỏa",
        "Hỏa" => "Thổ",
        "Thổ" => "Kim",
        _ => "",
    }
}

fn solar_to_five_element(solar: &str) -> &'static str {
    match solar {
        "Lửa" => "Hỏa",
        "Đất" => "Thổ",
        "Khí" => "Kim",
        _ => "Thủy",
    }
}

fn element_relation_score(a: &str, b: &str) -> i32 {
    if a == b {
        return 6;
    }
    if element_generates(a) == b || element_generates(b) == a {
        return 8;
    }
    2
}

pub fn build_cross_tradition_convergence(
    input: &ConvergenceInput,
) -> CrossTraditionConvergenceResult {
    let num = &input.numerology;
    let life_arch = archetype_for(num.life_path);
    let num_elem = life_arch.element_vi;
    let solar_five = solar_to_five_element(&num.solar_element_vi);
    let active_pinnacle = num
        .pinnacles
        .iter()
        .find(|p| p.is_active)
        .unwrap_or(&num.pinnacles[0]);

    let mut score = 60i32;
    score += element_relation_score(&input.bazi.day_master_element, num_elem);
    if let Some(ref dt) = input.bazi.dung_than_element_vi {
        score += if dt == num_elem {
            8
        } else if element_relation_score(dt, solar_five) >= 6 {
            5
        } else {
            2
        };
    }
    score += if element_relation_score(solar_five, &input.bazi.day_master_element) >= 6 {
        4
    } else {
        1
    };

    let active_pinnacle_base = reduce_pythagorean(active_pinnacle.number as i64, false);
    if num.personal_year == num.life_path_base || num.personal_year == active_pinnacle_base {
        score += 5;
    } else {
        score += 2;
    }
    if let Some(expr) = num.expression {
        let expr_arch = archetype_for(expr);
        score += if expr_arch.element_vi == num_elem
            || element_generates(expr_arch.element_vi) == num_elem
        {
            4
        } else {
            2
        };
    }

    const STAR_HINTS: &[(&[&str], &[TraitTag], &str)] = &[
        (
            &["Tử Vi", "Thiên Phủ", "Thái Dương", "Vũ Khúc"],
            &[TraitTag::Lead, TraitTag::Exec, TraitTag::Struct],
            "năng lực tự chủ, quản trị và dựng nền tảng dài hạn",
        ),
        (
            &["Thiên Cơ", "Thái Âm", "Thiên Đồng"],
            &[TraitTag::Analyze, TraitTag::Harmony, TraitTag::Express],
            "tư duy chiến lược, quan sát tinh tế và linh hoạt xoay chuyển",
        ),
        (
            &["Thất Sát", "Phá Quân", "Tham Lang", "Liêm Trinh"],
            &[TraitTag::Lead, TraitTag::Freedom, TraitTag::Exec],
            "khí chất đột phá, quyết liệt và dám mở lối đi mới",
        ),
        (
            &["Thiên Tướng", "Thiên Lương", "Cự Môn"],
            &[
                TraitTag::Care,
                TraitTag::Wisdom,
                TraitTag::Analyze,
                TraitTag::Struct,
            ],
            "trách nhiệm, nguyên tắc và chiều sâu phản biện",
        ),
    ];

    let mut matched_star_note = String::new();
    let is_vcd = input.ziwei.is_vo_chinh_dieu.unwrap_or(false);
    let empty_stars: Vec<String> = Vec::new();
    let stars = input.ziwei.menh_stars.as_ref().unwrap_or(&empty_stars);

    if !input.is_invariant_only {
        if let Some(ref cuc_el) = input.ziwei.cuc_element_vi {
            score += if element_relation_score(cuc_el, num_elem) >= 6 {
                6
            } else {
                2
            };
        }
        if is_vcd {
            score += if matches!(
                life_arch.trait_tag,
                TraitTag::Harmony | TraitTag::Freedom | TraitTag::Express
            ) {
                6
            } else {
                3
            };
            matched_star_note = "thế Mệnh Vô Chính Diệu linh hoạt mượn lực môi trường".to_string();
        } else if let Some(&(_, traits, label_vi)) = STAR_HINTS
            .iter()
            .find(|(h_stars, _, _)| h_stars.iter().any(|hs| stars.iter().any(|s| s == hs)))
        {
            score += if traits.contains(&life_arch.trait_tag) {
                7
            } else {
                3
            };
            matched_star_note = label_vi.to_string();
        }
    } else {
        score += 3;
    }

    let alignment_score = score.clamp(55, 96) as u32;
    let cuc_or_nap_am = input
        .ziwei
        .cuc_name_vi
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&input.ziwei.nap_am_vi);

    let menh_summary = if input.is_invariant_only {
        format!(
            "Bản mệnh {} (chưa chốt giờ sinh nên tạm ẩn 12 cung & Đại Hạn)",
            input.ziwei.nap_am_vi
        )
    } else {
        let stars_label = if is_vcd {
            "Vô Chính Diệu".to_string()
        } else if !stars.is_empty() {
            stars.join(" · ")
        } else {
            "Chính tinh".to_string()
        };
        let dh_suffix = match &input.ziwei.active_dai_han {
            Some(dh) => format!(
                " · ĐH {} ({}–{}t)",
                dh.palace_name, dh.start_age, dh.end_age
            ),
            None => String::new(),
        };
        format!("Mệnh {} · {}{}", stars_label, cuc_or_nap_am, dh_suffix)
    };

    let bat_tu_summary = format!(
        "Nhật Chủ {} ({}) · {}{}{}",
        input.bazi.day_master_stem_vi,
        input.bazi.day_master_element,
        input.bazi.strength_label_vi,
        input
            .bazi
            .dung_than_element_vi
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|d| format!(" · Dụng Thần {d}"))
            .unwrap_or_default(),
        input
            .bazi
            .hy_than_element_vi
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|h| format!(" · Hỷ Thần {h}"))
            .unwrap_or_default()
    );

    let than_so_hoc_summary = format!(
        "Chủ đạo {}{} · Năm cá nhân {} · {} ({})",
        num.life_path,
        num.expression
            .map(|e| format!(" · Sứ mệnh {e}"))
            .unwrap_or_default(),
        num.personal_year,
        num.solar_sign_vi,
        num.solar_element_vi
    );

    let mut shared_themes: Vec<String> = Vec::new();
    shared_themes.push(format!(
        "Trục bản chất: Đường đời {} ({}, thiên khí {}) phối hợp cùng Nhật Chủ {} ({}, {}){}.",
        num.life_path,
        life_arch.title_vi,
        num_elem,
        input.bazi.day_master_stem_vi,
        input.bazi.day_master_element,
        input.bazi.strength_label_vi,
        input
            .bazi
            .dung_than_element_vi
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|d| format!(" và Dụng Thần {d}"))
            .unwrap_or_default()
    ));

    if !input.is_invariant_only {
        let star_clause = if is_vcd {
            "Cung Mệnh Vô Chính Diệu".to_string()
        } else if !stars.is_empty() {
            format!("Chính tinh {}", stars.join(" · "))
        } else {
            "Chính tinh Mệnh".to_string()
        };
        let note_clause = if !matched_star_note.is_empty() {
            format!(" củng cố {matched_star_note}")
        } else {
            String::new()
        };
        shared_themes.push(format!(
            "Giao thoa Tử Vi × Thần Số: {} trong {}{}, đồng điệu với {} ({}).",
            star_clause, cuc_or_nap_am, note_clause, num.solar_sign_vi, num.solar_element_vi
        ));
    } else {
        shared_themes.push(format!(
            "Tín hiệu bất biến theo ngày sinh: Nạp Âm {} kết hợp {} ({}) và Ngày sinh số {} giữ nguyên dù chưa chốt giờ sinh.",
            input.ziwei.nap_am_vi, num.solar_sign_vi, num.solar_element_vi, num.birthday
        ));
    }

    if let (Some(expr), Some(soul)) = (num.expression, num.soul_urge) {
        let ch_str = num
            .chaldean_expression
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".to_string());
        let p_str = num
            .personality
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".to_string());
        shared_themes.push(format!(
            "Động lực danh tính: Sứ mệnh {} (Chaldean {}) đi cùng Linh hồn {} và Nhân cách {} cho thấy cách bạn thể hiện năng lực ra bên ngoài.",
            expr, ch_str, soul, p_str
        ));
    } else {
        shared_themes.push(format!(
            "Chu kỳ nền: Đỉnh Cao {} (số {}) nhấn mạnh \"{}\" làm điểm tựa thực hành trong giai đoạn hiện tại.",
            active_pinnacle.index, active_pinnacle.number, active_pinnacle.theme_vi
        ));
    }

    if !num.karmic_debts.is_empty() {
        shared_themes.push(format!(
            "Lưu ý bài học lặp ({}): Giữ kỷ luật minh bạch và không đốt cháy giai đoạn khi cơ hội đến nhanh.",
            num.karmic_debts.join(", ")
        ));
    }
    shared_themes.truncate(4);

    let age_span = match active_pinnacle.end_age {
        Some(ea) => format!("{}–{}t", active_pinnacle.start_age, ea),
        None => format!("{}t+", active_pinnacle.start_age),
    };
    let timing_pulse_vi = match (&input.ziwei.active_dai_han, input.is_invariant_only) {
        (Some(dh), false) => format!(
            "Giao điểm {}: Đại Hạn Tử Vi tại cung {} ({}–{} tuổi) gặp Năm Cá Nhân {} và Đỉnh Cao {} (số {}, {}) — {}",
            input.target_year,
            dh.palace_name,
            dh.start_age,
            dh.end_age,
            num.personal_year,
            active_pinnacle.index,
            active_pinnacle.number,
            age_span,
            num.personal_year_theme_vi
        ),
        _ => format!(
            "Giao điểm {}: Năm Cá Nhân {} nằm trong Đỉnh Cao {} (số {}, {}) song hành Lưu Niên Bát Tự {} — {}",
            input.target_year,
            num.personal_year,
            active_pinnacle.index,
            active_pinnacle.number,
            age_span,
            input.target_year,
            num.personal_year_theme_vi
        ),
    };

    let actionable_focus_vi = match input
        .bazi
        .dung_than_element_vi
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        Some(dt) => format!(
            "Ưu tiên kích hoạt Dụng Thần {} kết hợp nhịp \"{}\" trong năm cá nhân {} để giữ đà ổn định.",
            dt, active_pinnacle.theme_vi, num.personal_year
        ),
        None => format!(
            "Tập trung hoàn thành từng cột mốc của Đỉnh Cao {} (số {}) theo nhịp năm cá nhân {}.",
            active_pinnacle.index, active_pinnacle.number, num.personal_year
        ),
    };

    let star_tail = if !input.is_invariant_only && !stars.is_empty() {
        format!(
            " × {}",
            if is_vcd {
                "Mệnh VCD"
            } else {
                stars[0].as_str()
            }
        )
    } else {
        String::new()
    };
    let headline_vi = format!(
        "Độ hội tụ {}/100 · Chủ đạo {} × {} {}{}",
        alignment_score,
        num.life_path,
        input.bazi.day_master_stem_vi,
        input.bazi.day_master_element,
        star_tail
    );

    CrossTraditionConvergenceResult {
        alignment_score,
        headline_vi,
        pillars: ConvergencePillars {
            tu_vi_vi: menh_summary,
            bat_tu_vi: bat_tu_summary,
            than_so_hoc_vi: than_so_hoc_summary,
        },
        shared_themes_vi: shared_themes,
        timing_pulse_vi,
        actionable_focus_vi,
        disclaimer_vi: "Tổng hợp tham chiếu từ 3 hệ độc lập (Tử Vi · Bát Tự · Thần Số Học) nhằm gợi ý tự quan sát, không thay thế quyết định chuyên môn.".to_string(),
    }
}

pub fn compute_numerology_and_convergence(
    input: &NumerologyAndConvergenceInput,
) -> NumerologyAndConvergenceOutput {
    let numerology = compute_numerology(&NumerologyInput {
        full_name: input.full_name.clone(),
        year: input.year,
        month: input.month,
        day: input.day,
        target_year: input.target_year,
    });
    let convergence = build_cross_tradition_convergence(&ConvergenceInput {
        numerology: numerology.clone(),
        target_year: input.target_year,
        is_invariant_only: input.is_invariant_only,
        ziwei: input.ziwei.clone(),
        bazi: input.bazi.clone(),
    });
    NumerologyAndConvergenceOutput {
        numerology,
        convergence,
    }
}
