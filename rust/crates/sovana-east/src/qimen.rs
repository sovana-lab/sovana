//! Pure Rust deterministic QiMen Dun Jia (*Kỳ Môn Độn Giáp*) engine.
//!
//! Implements classical **Chai Bu (拆補)** Thời Gia Chuyển Bàn Kỳ Môn Độn Giáp
//! (Hour-Chart Rotating-Plate QiMen Dun Jia):
//! - Dương Độn / Âm Độn from astronomical 24 Solar Terms (`SVNEPH01` NASA JPL DE440s)
//! - Thượng / Trung / Hạ Nguyên (Yuan) from Day Pillar Phù Đầu (`day_sexagenary_index % 15`)
//! - Cục số (`1..=9`)
//! - Địa Bàn (Earth Plate: Mậu Kỷ Canh Tân Nhâm Quý Đinh Bính Ất)
//! - Thiên Bàn (Heaven Plate) & Cửu Tinh (9 Stars) rotated by Trực Phù (`Trực Phù tùy Thời Can`),
//!   with Trung Cung 5 (Thiên Cầm + Địa Bàn Trung Cung) accompanying Khôn 2 (`ký cung Khôn 2`)
//! - Bát Môn (8 Gates) rotated by Trực Sử (`Trực Sử tùy Thời Chi`)
//! - Bát Thần (8 Deities) clockwise in Dương Độn, counter-clockwise in Âm Độn
//! - Tuần Thủ, Trực Phù, Trực Sử, Tuần Không (Không Vong), Mã Tinh (Dịch Mã)
//! - Canonical RFC 8785 JCS SHA-256 `digest`
//!
//! Zero filesystem I/O, zero `tokio`, `wasm32-unknown-unknown`-compatible.

use crate::ziwei::sexagenary_index;
use serde::{Deserialize, Serialize};
use sovana_geo_time::{BRANCHES_VI, NormalizedBirthTemporal, STEMS_VI, sha256_canonical};

/// QiMen stem sequence: Lục Nghi (Mậu..Quý) followed by Tam Kỳ (Đinh, Bính, Ất).
/// Indices into `STEMS_VI` (`0=Giáp, 1=Ất, 2=Bính, 3=Đinh, 4=Mậu, 5=Kỷ, 6=Canh, 7=Tân, 8=Nhâm, 9=Quý`).
pub const QIMEN_STEM_SEQUENCE: [usize; 9] = [4, 5, 6, 7, 8, 9, 3, 2, 1];

/// Clockwise outer Lo Shu ring (N -> NE -> E -> SE -> S -> SW -> W -> NW).
pub const QIMEN_OUTER_RING: [u8; 8] = [1, 8, 3, 4, 9, 2, 7, 6];

/// Classical 24 Solar Terms -> `(is_yang_dun, [upper_ju, middle_ju, lower_ju])`.
/// Indexed by `SOLAR_TERMS_VI` (`0=Xuân Phân .. 6=Hạ Chí .. 18=Đông Chí .. 23=Kinh Trập`).
pub const SOLAR_TERM_JU_TABLE: [(bool, [u8; 3]); 24] = [
    (true, [3, 9, 6]),  // 0:  Xuân Phân
    (true, [4, 1, 7]),  // 1:  Thanh Minh
    (true, [5, 2, 8]),  // 2:  Cốc Vũ
    (true, [4, 1, 7]),  // 3:  Lập Hạ
    (true, [5, 2, 8]),  // 4:  Tiểu Mãn
    (true, [6, 3, 9]),  // 5:  Mang Chủng
    (false, [9, 3, 6]), // 6:  Hạ Chí
    (false, [8, 2, 5]), // 7:  Tiểu Thử
    (false, [7, 1, 4]), // 8:  Đại Thử
    (false, [2, 5, 8]), // 9:  Lập Thu
    (false, [1, 4, 7]), // 10: Xử Thử
    (false, [9, 3, 6]), // 11: Bạch Lộ
    (false, [7, 1, 4]), // 12: Thu Phân
    (false, [6, 9, 3]), // 13: Hàn Lộ
    (false, [5, 8, 2]), // 14: Sương Giáng
    (false, [6, 9, 3]), // 15: Lập Đông
    (false, [5, 8, 2]), // 16: Tiểu Tuyết
    (false, [4, 7, 1]), // 17: Đại Tuyết
    (true, [1, 7, 4]),  // 18: Đông Chí
    (true, [2, 8, 5]),  // 19: Tiểu Hàn
    (true, [3, 9, 6]),  // 20: Đại Hàn
    (true, [8, 5, 2]),  // 21: Lập Xuân
    (true, [9, 6, 3]),  // 22: Vũ Thủy
    (true, [1, 7, 4]),  // 23: Kinh Trập
];

/// Lo Shu palace metadata (`index = palace - 1` for `palace` in `1..=9`).
const PALACE_META: [(&str, &str, &str); 9] = [
    ("Khảm", "Bắc", "Thủy"),           // 1
    ("Khôn", "Tây Nam", "Thổ"),        // 2
    ("Chấn", "Đông", "Mộc"),           // 3
    ("Tốn", "Đông Nam", "Mộc"),        // 4
    ("Trung", "Trung Cung", "Thổ"),    // 5
    ("Càn", "Tây Bắc", "Kim"),         // 6
    ("Đoài", "Tây", "Kim"),            // 7
    ("Cấn", "Đông Bắc", "Thổ"),        // 8
    ("Ly", "Nam", "Hỏa"),              // 9
];

/// Original 9 Stars (Cửu Tinh) by Lo Shu palace `1..=9` (`(id, vi_name, element_vi)`).
const ORIGINAL_STARS: [(&str, &str, &str); 9] = [
    ("thien-bong", "Thiên Bồng", "Thủy"), // 1
    ("thien-nhue", "Thiên Nhuế", "Thổ"),  // 2
    ("thien-xung", "Thiên Xung", "Mộc"),  // 3
    ("thien-phu", "Thiên Phụ", "Mộc"),    // 4
    ("thien-cam", "Thiên Cầm", "Thổ"),    // 5
    ("thien-tam", "Thiên Tâm", "Kim"),    // 6
    ("thien-tru", "Thiên Trụ", "Kim"),    // 7
    ("thien-nham", "Thiên Nhậm", "Thổ"),  // 8
    ("thien-anh", "Thiên Anh", "Hỏa"),    // 9
];

/// Original 8 Gates (Bát Môn) by Lo Shu palace `1..=9` (`Option<(id, vi_name, element_vi)>`).
/// Palace 5 has no native gate and uses Khôn 2's Tử Môn when acting as Trực Sử.
const ORIGINAL_GATES: [Option<(&str, &str, &str)>; 9] = [
    Some(("huu-mon", "Hưu Môn", "Thủy")),      // 1
    Some(("tu-mon", "Tử Môn", "Thổ")),         // 2
    Some(("thuong-mon", "Thương Môn", "Mộc")), // 3
    Some(("do-mon", "Đỗ Môn", "Mộc")),         // 4
    None,                                      // 5 (ký cung Khôn 2 -> Tử Môn)
    Some(("khai-mon", "Khai Môn", "Kim")),     // 6
    Some(("kinh-mon", "Kinh Môn", "Kim")),     // 7
    Some(("sinh-mon", "Sinh Môn", "Thổ")),     // 8
    Some(("canh-mon", "Cảnh Môn", "Hỏa")),     // 9
];

/// Classical 8 Deities (Bát Thần) in canonical order (`(id, vi_name)`).
const EIGHT_DEITIES: [(&str, &str); 8] = [
    ("truc-phu", "Trực Phù"),
    ("dang-xa", "Đằng Xà"),
    ("thai-am", "Thái Âm"),
    ("luc-hop", "Lục Hợp"),
    ("bach-ho", "Bạch Hổ"),
    ("huyen-vu", "Huyền Vũ"),
    ("cuu-dia", "Cửu Địa"),
    ("cuu-thien", "Cửu Thiên"),
];

/// Six Jia (Lục Giáp) Tuần names and hidden Lục Nghi stem indices.
const SIX_XUN: [(&str, usize, [usize; 2]); 6] = [
    ("Giáp Tý", 4, [10, 11]),   // Mậu, void Tuất/Hợi
    ("Giáp Tuất", 5, [8, 9]),   // Kỷ, void Thân/Dậu
    ("Giáp Thân", 6, [6, 7]),   // Canh, void Ngọ/Mùi
    ("Giáp Ngọ", 7, [4, 5]),    // Tân, void Thìn/Tỵ
    ("Giáp Thìn", 8, [2, 3]),   // Nhâm, void Dần/Mão
    ("Giáp Dần", 9, [0, 1]),    // Quý, void Tý/Sửu
];

/// Map earthly branch (`0=Tý..11=Hợi`) to Lo Shu outer palace (`1..=9`, excluding 5).
#[inline]
pub fn branch_to_loshu_palace(branch_index: usize) -> u8 {
    match branch_index % 12 {
        0 => 1,      // Tý -> Khảm 1
        1 | 2 => 8,  // Sửu, Dần -> Cấn 8
        3 => 3,      // Mão -> Chấn 3
        4 | 5 => 4,  // Thìn, Tỵ -> Tốn 4
        6 => 9,      // Ngọ -> Ly 9
        7 | 8 => 2,  // Mùi, Thân -> Khôn 2
        9 => 7,      // Dậu -> Đoài 7
        10 | 11 => 6, // Tuất, Hợi -> Càn 6
        _ => unreachable!(),
    }
}

/// Compute Dịch Mã (Post Horse / Mã Tinh) earthly branch from hour branch.
#[inline]
pub fn ma_tinh_branch_from_hour(hour_branch: usize) -> usize {
    match hour_branch % 12 {
        8 | 0 | 4 => 2,  // Thân Tý Thìn -> Dần
        2 | 6 | 10 => 8, // Dần Ngọ Tuất -> Thân
        5 | 9 | 1 => 11, // Tỵ Dậu Sửu -> Hợi
        11 | 3 | 7 => 5, // Hợi Mão Mùi -> Tỵ
        _ => unreachable!(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenPillarIR {
    pub stem_index: usize,
    pub branch_index: usize,
    pub sexagenary_index: usize,
    pub stem_vi: String,
    pub branch_vi: String,
    pub label_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenPillarsIR {
    pub year: QimenPillarIR,
    pub month: QimenPillarIR,
    pub day: QimenPillarIR,
    pub hour: QimenPillarIR,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenXunHeadIR {
    pub xun_index: usize,
    pub xun_name_vi: String,
    pub hidden_stem_index: usize,
    pub hidden_stem_vi: String,
    pub palace: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenTrucPhuIR {
    pub star_id: String,
    pub star_vi: String,
    pub origin_palace: u8,
    pub target_palace: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenTrucSuIR {
    pub gate_id: String,
    pub gate_vi: String,
    pub origin_palace: u8,
    pub target_palace: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenTuanKhongIR {
    pub branches: [usize; 2],
    pub branches_vi: [String; 2],
    pub palaces: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenMaTinhIR {
    pub branch: usize,
    pub branch_vi: String,
    pub palace: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenPalaceIR {
    pub palace: u8,
    pub trigram_vi: String,
    pub direction_vi: String,
    pub element_vi: String,
    pub earth_stem_index: usize,
    pub earth_stem_vi: String,
    pub heaven_stem_index: Option<usize>,
    pub heaven_stem_vi: Option<String>,
    pub carried_heaven_stem_index: Option<usize>,
    pub carried_heaven_stem_vi: Option<String>,
    pub star_id: Option<String>,
    pub star_vi: Option<String>,
    pub star_element_vi: Option<String>,
    pub carried_star_id: Option<String>,
    pub carried_star_vi: Option<String>,
    pub gate_id: Option<String>,
    pub gate_vi: Option<String>,
    pub gate_element_vi: Option<String>,
    pub deity_id: Option<String>,
    pub deity_vi: Option<String>,
    pub is_truc_phu: bool,
    pub is_truc_su: bool,
    pub is_tuan_khong: bool,
    pub is_ma_tinh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QimenChartPayload {
    schema_version: String,
    method: String,
    iso_wall_clock: String,
    solar_term_index: usize,
    solar_term_vi: String,
    is_yang_dun: bool,
    dun_type: String,
    dun_type_vi: String,
    yuan_index: usize,
    yuan: String,
    yuan_vi: String,
    ju_number: u8,
    ju_label_vi: String,
    pillars: QimenPillarsIR,
    xun_head: QimenXunHeadIR,
    truc_phu: QimenTrucPhuIR,
    truc_su: QimenTrucSuIR,
    tuan_khong: QimenTuanKhongIR,
    ma_tinh: QimenMaTinhIR,
    palaces: Vec<QimenPalaceIR>,
}

/// Complete deterministic QiMen Dun Jia chart with canonical RFC 8785 JCS SHA-256 `digest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QimenChartIR {
    pub schema_version: String,
    pub method: String,
    pub iso_wall_clock: String,
    pub solar_term_index: usize,
    pub solar_term_vi: String,
    pub is_yang_dun: bool,
    pub dun_type: String,
    pub dun_type_vi: String,
    pub yuan_index: usize,
    pub yuan: String,
    pub yuan_vi: String,
    pub ju_number: u8,
    pub ju_label_vi: String,
    pub pillars: QimenPillarsIR,
    pub xun_head: QimenXunHeadIR,
    pub truc_phu: QimenTrucPhuIR,
    pub truc_su: QimenTrucSuIR,
    pub tuan_khong: QimenTuanKhongIR,
    pub ma_tinh: QimenMaTinhIR,
    pub palaces: Vec<QimenPalaceIR>,
    pub digest: String,
}

fn to_qimen_pillar(p: &sovana_geo_time::PillarPair) -> QimenPillarIR {
    QimenPillarIR {
        stem_index: p.stem_index,
        branch_index: p.branch_index,
        sexagenary_index: sexagenary_index(p.stem_index, p.branch_index),
        stem_vi: p.stem_vi.clone(),
        branch_vi: p.branch_vi.clone(),
        label_vi: p.label_vi.clone(),
    }
}

fn ring_index(palace: u8) -> usize {
    QIMEN_OUTER_RING
        .iter()
        .position(|&p| p == palace)
        .expect("outer ring palace 1..=9 excluding 5")
}

/// Cast a deterministic Chai Bu (拆補) Thời Gia Chuyển Bàn Kỳ Môn Độn Giáp chart
/// from a normalized temporal envelope (`NormalizedBirthTemporal`).
pub fn cast_qimen_chart(temporal: &NormalizedBirthTemporal) -> Result<QimenChartIR, String> {
    let term_index = temporal.solar_term.term_index;
    if term_index >= 24 {
        return Err(format!("Invalid solar term index: {term_index}"));
    }

    let (is_yang_dun, ju_triple) = SOLAR_TERM_JU_TABLE[term_index];

    // Chai Bu Yuan determination from Day Pillar Phù Đầu (5-day groups within 15-day half-cycle)
    let day_sex = sexagenary_index(
        temporal.pillars.day_pillar.stem_index,
        temporal.pillars.day_pillar.branch_index,
    );
    let yuan_index = (day_sex % 15) / 5;
    let (yuan, yuan_vi) = match yuan_index {
        0 => ("upper", "Thượng Nguyên"),
        1 => ("middle", "Trung Nguyên"),
        _ => ("lower", "Hạ Nguyên"),
    };
    let ju_number = ju_triple[yuan_index];
    let (dun_type, dun_type_vi) = if is_yang_dun {
        ("yang", "Dương Độn")
    } else {
        ("yin", "Âm Độn")
    };
    let ju_label_vi = format!("{dun_type_vi} {ju_number} Cục");

    // Step 1: Earth Plate (Địa Bàn) — 1-indexed array [1..=9] stored at [0..9]
    let mut earth_stems = [0usize; 9];
    for (k, &stem_idx) in QIMEN_STEM_SEQUENCE.iter().enumerate() {
        let palace_0 = if is_yang_dun {
            ((ju_number as usize - 1) + k) % 9
        } else {
            ((ju_number as usize - 1) + 9 - k) % 9
        };
        earth_stems[palace_0] = stem_idx;
    }

    // Step 2: Tuần Thủ (Xun Head), Trực Phù, Trực Sử from Hour Pillar
    let hour_stem = temporal.pillars.hour_pillar.stem_index % 10;
    let hour_branch = temporal.pillars.hour_pillar.branch_index % 12;
    let hour_sex = sexagenary_index(hour_stem, hour_branch);

    let xun_index = hour_sex / 10;
    let (xun_name_vi, hidden_stem_index, void_branches) = SIX_XUN[xun_index];

    let xun_head_palace = (earth_stems
        .iter()
        .position(|&s| s == hidden_stem_index)
        .ok_or_else(|| format!("Hidden stem {hidden_stem_index} not found on earth plate"))?
        + 1) as u8;

    let (truc_phu_star_id, truc_phu_star_vi, _) = ORIGINAL_STARS[(xun_head_palace - 1) as usize];
    let (truc_su_gate_id, truc_su_gate_vi, _) = match ORIGINAL_GATES[(xun_head_palace - 1) as usize]
    {
        Some(g) => g,
        None => ORIGINAL_GATES[1].expect("Khôn 2 gate"), // Center 5 ký cung Khôn 2 -> Tử Môn
    };

    // Step 3: Trực Phù target palace ("Trực Phù tùy Thời Can")
    let effective_hour_stem = if hour_stem == 0 {
        hidden_stem_index
    } else {
        hour_stem
    };
    let hour_stem_palace = (earth_stems
        .iter()
        .position(|&s| s == effective_hour_stem)
        .ok_or_else(|| format!("Hour stem {effective_hour_stem} not found on earth plate"))?
        + 1) as u8;

    let star_src_ring_palace = if xun_head_palace == 5 {
        2
    } else {
        xun_head_palace
    };
    let star_dst_ring_palace = if hour_stem_palace == 5 {
        2
    } else {
        hour_stem_palace
    };
    let star_src_idx = ring_index(star_src_ring_palace);
    let star_dst_idx = ring_index(star_dst_ring_palace);
    let star_shift = (star_dst_idx + 8 - star_src_idx) % 8;

    // Step 4: Trực Sử target palace ("Trực Sử tùy Thời Chi")
    let steps_from_xun_head = hour_sex % 10; // 0..=9
    let truc_su_raw_palace = if is_yang_dun {
        (((xun_head_palace as usize - 1) + steps_from_xun_head) % 9 + 1) as u8
    } else {
        (((xun_head_palace as usize - 1) + 9 - (steps_from_xun_head % 9)) % 9 + 1) as u8
    };
    let gate_src_ring_palace = if xun_head_palace == 5 {
        2
    } else {
        xun_head_palace
    };
    let gate_dst_ring_palace = if truc_su_raw_palace == 5 {
        2
    } else {
        truc_su_raw_palace
    };
    let gate_src_idx = ring_index(gate_src_ring_palace);
    let gate_dst_idx = ring_index(gate_dst_ring_palace);
    let gate_shift = (gate_dst_idx + 8 - gate_src_idx) % 8;

    // Step 5: Place Heaven Plate, 9 Stars, 8 Gates, 8 Deities on outer ring
    let mut heaven_stems: [Option<usize>; 9] = [None; 9];
    let mut carried_heaven_stems: [Option<usize>; 9] = [None; 9];
    let mut stars: [Option<(&str, &str, &str)>; 9] = [None; 9];
    let mut carried_stars: [Option<(&str, &str)>; 9] = [None; 9];
    let mut gates: [Option<(&str, &str, &str)>; 9] = [None; 9];
    let mut deities: [Option<(&str, &str)>; 9] = [None; 9];

    let center_earth_stem = earth_stems[4];
    let (cam_id, cam_vi, _) = ORIGINAL_STARS[4];

    for (i, &orig_palace) in QIMEN_OUTER_RING.iter().enumerate() {
        // Star + Heaven Stem rotation
        let dest_star_palace = QIMEN_OUTER_RING[(i + star_shift) % 8];
        let dst_s = (dest_star_palace - 1) as usize;
        let orig_s = (orig_palace - 1) as usize;
        heaven_stems[dst_s] = Some(earth_stems[orig_s]);
        stars[dst_s] = Some(ORIGINAL_STARS[orig_s]);
        if orig_palace == 2 {
            // Thiên Cầm & Center 5 earth stem accompany Thiên Nhuế (Khôn 2)
            carried_heaven_stems[dst_s] = Some(center_earth_stem);
            carried_stars[dst_s] = Some((cam_id, cam_vi));
        }

        // Gate rotation
        let dest_gate_palace = QIMEN_OUTER_RING[(i + gate_shift) % 8];
        let dst_g = (dest_gate_palace - 1) as usize;
        gates[dst_g] = ORIGINAL_GATES[orig_s];
    }

    // 8 Deities: Trực Phù starts at `star_dst_ring_palace`, clockwise in Yang Dun, CCW in Yin Dun
    for (k, &deity) in EIGHT_DEITIES.iter().enumerate() {
        let deity_ring_idx = if is_yang_dun {
            (star_dst_idx + k) % 8
        } else {
            (star_dst_idx + 8 - k) % 8
        };
        let dest_palace = QIMEN_OUTER_RING[deity_ring_idx];
        deities[(dest_palace - 1) as usize] = Some(deity);
    }

    // Step 6: Tuần Không (Không Vong) & Mã Tinh (Dịch Mã)
    let mut void_palaces: Vec<u8> = Vec::with_capacity(2);
    for &br in &void_branches {
        let p = branch_to_loshu_palace(br);
        if !void_palaces.contains(&p) {
            void_palaces.push(p);
        }
    }
    void_palaces.sort_unstable();

    let ma_branch = ma_tinh_branch_from_hour(hour_branch);
    let ma_palace = branch_to_loshu_palace(ma_branch);

    // Step 7: Assemble 9 Palaces (Lo Shu 1..=9)
    let mut palaces = Vec::with_capacity(9);
    for idx in 0..9 {
        let palace_num = (idx + 1) as u8;
        let (trigram_vi, direction_vi, element_vi) = PALACE_META[idx];
        let e_stem = earth_stems[idx];
        let h_stem = heaven_stems[idx];
        let ch_stem = carried_heaven_stems[idx];
        let (star_id, star_vi, star_element_vi) = match stars[idx] {
            Some((id, vi, el)) => (
                Some(id.to_string()),
                Some(vi.to_string()),
                Some(el.to_string()),
            ),
            None => (None, None, None),
        };
        let (carried_star_id, carried_star_vi) = match carried_stars[idx] {
            Some((id, vi)) => (Some(id.to_string()), Some(vi.to_string())),
            None => (None, None),
        };
        let (gate_id, gate_vi, gate_element_vi) = match gates[idx] {
            Some((id, vi, el)) => (
                Some(id.to_string()),
                Some(vi.to_string()),
                Some(el.to_string()),
            ),
            None => (None, None, None),
        };
        let (deity_id, deity_vi) = match deities[idx] {
            Some((id, vi)) => (Some(id.to_string()), Some(vi.to_string())),
            None => (None, None),
        };

        palaces.push(QimenPalaceIR {
            palace: palace_num,
            trigram_vi: trigram_vi.to_string(),
            direction_vi: direction_vi.to_string(),
            element_vi: element_vi.to_string(),
            earth_stem_index: e_stem,
            earth_stem_vi: STEMS_VI[e_stem].to_string(),
            heaven_stem_index: h_stem,
            heaven_stem_vi: h_stem.map(|s| STEMS_VI[s].to_string()),
            carried_heaven_stem_index: ch_stem,
            carried_heaven_stem_vi: ch_stem.map(|s| STEMS_VI[s].to_string()),
            star_id,
            star_vi,
            star_element_vi,
            carried_star_id,
            carried_star_vi,
            gate_id,
            gate_vi,
            gate_element_vi,
            deity_id,
            deity_vi,
            is_truc_phu: palace_num == star_dst_ring_palace,
            is_truc_su: palace_num == gate_dst_ring_palace,
            is_tuan_khong: void_palaces.contains(&palace_num),
            is_ma_tinh: palace_num == ma_palace,
        });
    }

    let payload = QimenChartPayload {
        schema_version: "1.0.0".to_string(),
        method: "chai_bu".to_string(),
        iso_wall_clock: temporal.input_echo.iso_wall_clock.clone(),
        solar_term_index: term_index,
        solar_term_vi: temporal.solar_term.term_name_vi.clone(),
        is_yang_dun,
        dun_type: dun_type.to_string(),
        dun_type_vi: dun_type_vi.to_string(),
        yuan_index,
        yuan: yuan.to_string(),
        yuan_vi: yuan_vi.to_string(),
        ju_number,
        ju_label_vi,
        pillars: QimenPillarsIR {
            year: to_qimen_pillar(&temporal.pillars.bazi_year_pillar),
            month: to_qimen_pillar(&temporal.pillars.bazi_month_pillar),
            day: to_qimen_pillar(&temporal.pillars.day_pillar),
            hour: to_qimen_pillar(&temporal.pillars.hour_pillar),
        },
        xun_head: QimenXunHeadIR {
            xun_index,
            xun_name_vi: xun_name_vi.to_string(),
            hidden_stem_index,
            hidden_stem_vi: STEMS_VI[hidden_stem_index].to_string(),
            palace: xun_head_palace,
        },
        truc_phu: QimenTrucPhuIR {
            star_id: truc_phu_star_id.to_string(),
            star_vi: truc_phu_star_vi.to_string(),
            origin_palace: xun_head_palace,
            target_palace: star_dst_ring_palace,
        },
        truc_su: QimenTrucSuIR {
            gate_id: truc_su_gate_id.to_string(),
            gate_vi: truc_su_gate_vi.to_string(),
            origin_palace: xun_head_palace,
            target_palace: gate_dst_ring_palace,
        },
        tuan_khong: QimenTuanKhongIR {
            branches: void_branches,
            branches_vi: [
                BRANCHES_VI[void_branches[0]].to_string(),
                BRANCHES_VI[void_branches[1]].to_string(),
            ],
            palaces: void_palaces,
        },
        ma_tinh: QimenMaTinhIR {
            branch: ma_branch,
            branch_vi: BRANCHES_VI[ma_branch].to_string(),
            palace: ma_palace,
        },
        palaces,
    };

    let digest = sha256_canonical(&payload)?;

    Ok(QimenChartIR {
        schema_version: payload.schema_version,
        method: payload.method,
        iso_wall_clock: payload.iso_wall_clock,
        solar_term_index: payload.solar_term_index,
        solar_term_vi: payload.solar_term_vi,
        is_yang_dun: payload.is_yang_dun,
        dun_type: payload.dun_type,
        dun_type_vi: payload.dun_type_vi,
        yuan_index: payload.yuan_index,
        yuan: payload.yuan,
        yuan_vi: payload.yuan_vi,
        ju_number: payload.ju_number,
        ju_label_vi: payload.ju_label_vi,
        pillars: payload.pillars,
        xun_head: payload.xun_head,
        truc_phu: payload.truc_phu,
        truc_su: payload.truc_su,
        tuan_khong: payload.tuan_khong,
        ma_tinh: payload.ma_tinh,
        palaces: payload.palaces,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sovana_geo_time::{CalendarMode, GeoTimeContext, LocationQuery, NormalizeBirthInput, TimeMode};
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn load_geo() -> GeoTimeContext {
        let root = repo_root();
        let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin")).unwrap();
        let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json")).unwrap();
        let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json")).unwrap();
        let elec = std::fs::read(root.join("specs/axioms/electional.json")).unwrap();
        GeoTimeContext::from_bytes(&eph, &geo, &tz, &elec).unwrap()
    }

    fn cast_date(
        geo: &GeoTimeContext,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        location: &str,
    ) -> QimenChartIR {
        let temporal = geo
            .normalize_birth_temporal(&NormalizeBirthInput {
                year,
                month,
                day,
                hour,
                minute,
                second: Some(0),
                location: LocationQuery::NameOrCode(location.to_string()),
                iana_time_zone: None,
                calendar_mode: Some(CalendarMode::VnUtc7),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: Some(TimeMode::TrueSolar),
                migration_destination: None,
            })
            .unwrap();
        cast_qimen_chart(&temporal).unwrap()
    }

    #[test]
    fn qimen_invariants_and_solstices() {
        let geo = load_geo();

        // Winter Solstice (Đông Chí -> Yang Dun)
        let winter = cast_date(&geo, 2024, 12, 22, 10, 0, "Hà Nội");
        assert!(winter.is_yang_dun);
        assert_eq!(winter.dun_type, "yang");
        assert_eq!(winter.solar_term_vi, "Đông Chí");
        assert!(matches!(winter.ju_number, 1 | 7 | 4));
        assert_eq!(winter.palaces.len(), 9);
        assert_eq!(winter.digest.len(), 64);

        // Summer Solstice (Hạ Chí -> Yin Dun)
        let summer = cast_date(&geo, 2024, 6, 22, 14, 0, "Hà Nội");
        assert!(!summer.is_yang_dun);
        assert_eq!(summer.dun_type, "yin");
        assert_eq!(summer.solar_term_vi, "Hạ Chí");
        assert!(matches!(summer.ju_number, 9 | 3 | 6));

        // Every outer palace (excluding 5) has 1 heaven stem, 1 star, 1 gate, 1 deity
        for chart in [&winter, &summer] {
            let mut earth_seen = [false; 10];
            let mut heaven_seen = [false; 10];
            let mut gate_count = 0;
            let mut deity_count = 0;
            let mut star_count = 0;
            let mut truc_phu_count = 0;
            let mut truc_su_count = 0;

            for p in &chart.palaces {
                assert!(!earth_seen[p.earth_stem_index]);
                earth_seen[p.earth_stem_index] = true;
                if p.palace == 5 {
                    assert!(p.heaven_stem_index.is_none());
                    assert!(p.star_id.is_none());
                    assert!(p.gate_id.is_none());
                    assert!(p.deity_id.is_none());
                } else {
                    let hs = p.heaven_stem_index.expect("outer heaven stem");
                    assert!(!heaven_seen[hs]);
                    heaven_seen[hs] = true;
                    if let Some(chs) = p.carried_heaven_stem_index {
                        assert!(!heaven_seen[chs]);
                        heaven_seen[chs] = true;
                        assert_eq!(p.carried_star_id.as_deref(), Some("thien-cam"));
                    }
                    assert!(p.star_id.is_some());
                    assert!(p.gate_id.is_some());
                    assert!(p.deity_id.is_some());
                    star_count += 1;
                    gate_count += 1;
                    deity_count += 1;
                }
                if p.is_truc_phu {
                    truc_phu_count += 1;
                }
                if p.is_truc_su {
                    truc_su_count += 1;
                }
            }
            // All 9 QiMen stems (1..=9, i.e., Ất..Quý) appear once on Earth Plate and once on Heaven Plate (8 + 1 carried)
            for s in 1..=9 {
                assert!(earth_seen[s], "missing earth stem {s}");
                assert!(heaven_seen[s], "missing heaven stem {s}");
            }
            assert_eq!(star_count, 8);
            assert_eq!(gate_count, 8);
            assert_eq!(deity_count, 8);
            assert_eq!(truc_phu_count, 1);
            assert_eq!(truc_su_count, 1);
        }
    }

    #[test]
    fn qimen_golden_vectors_match() {
        let path = repo_root().join("tests/golden/qimen_golden_vectors.json");
        if !path.exists() {
            return;
        }
        let geo = load_geo();
        let raw = std::fs::read_to_string(&path).expect("read qimen_golden_vectors.json");
        let vectors: serde_json::Value = serde_json::from_str(&raw).expect("parse golden JSON");
        let list = vectors["vectors"].as_array().expect("vectors array");
        assert!(list.len() >= 10, "expected at least 10 golden vectors");

        for v in list {
            let id = v["id"].as_str().unwrap();
            let inp = &v["input"];
            let chart = cast_date(
                &geo,
                inp["year"].as_i64().unwrap() as i32,
                inp["month"].as_u64().unwrap() as u32,
                inp["day"].as_u64().unwrap() as u32,
                inp["hour"].as_u64().unwrap() as u32,
                inp["minute"].as_u64().unwrap() as u32,
                inp["location"].as_str().unwrap(),
            );
            let exp = &v["expected"];
            assert_eq!(chart.dun_type, exp["dunType"].as_str().unwrap(), "{id} dunType");
            assert_eq!(chart.solar_term_vi, exp["solarTermVi"].as_str().unwrap(), "{id} solarTermVi");
            assert_eq!(chart.yuan, exp["yuan"].as_str().unwrap(), "{id} yuan");
            assert_eq!(chart.ju_number as u64, exp["juNumber"].as_u64().unwrap(), "{id} juNumber");
            assert_eq!(chart.xun_head.xun_name_vi, exp["xunHeadVi"].as_str().unwrap(), "{id} xunHeadVi");
            assert_eq!(chart.truc_phu.star_vi, exp["trucPhuStarVi"].as_str().unwrap(), "{id} trucPhuStarVi");
            assert_eq!(chart.truc_phu.target_palace as u64, exp["trucPhuTargetPalace"].as_u64().unwrap(), "{id} trucPhuTargetPalace");
            assert_eq!(chart.truc_su.gate_vi, exp["trucSuGateVi"].as_str().unwrap(), "{id} trucSuGateVi");
            assert_eq!(chart.truc_su.target_palace as u64, exp["trucSuTargetPalace"].as_u64().unwrap(), "{id} trucSuTargetPalace");
            assert_eq!(chart.digest, exp["digest"].as_str().unwrap(), "{id} digest");
        }
    }
}
