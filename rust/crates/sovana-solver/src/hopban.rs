//! Deterministic 3-mode 2-chart synastry (*Hợp Bàn*: `HON_NHAN`, `HOP_TAC`, `CHA_ME_CON_CAI`)
//! matching `packages/solver/src/hopban.ts` bit-for-bit.

use crate::dag::{format_positional_template, sihua_str};
use crate::types::{
    HopBanArchetypeId, HopBanBondType, HopBanCatalogSpec, HopBanCrossPhiHoaFlightIR,
    HopBanDirection, HopBanImpact, HopBanMode, HopBanModeEvaluationIR, HopBanOptions,
    HopBanPersonSummaryIR, HopBanPillarId, HopBanPillarScoreIR, HopBanReportIR,
};
use sovana_east::{
    BaziChartIR, ChartIR, EastContext, SihuaTransform, ZiweiChartIR, ZiweiPalaceIR, ZiweiSilo,
    ZiweiStarIR,
};
use sovana_geo_time::{BRANCHES_VI, STEMS_VI, floor_mod, js_round};
use std::borrow::Cow;
use std::collections::HashSet;

const SIHUA: [SihuaTransform; 4] = [
    SihuaTransform::HoaLoc,
    SihuaTransform::HoaQuyen,
    SihuaTransform::HoaKhoa,
    SihuaTransform::HoaKy,
];

const SAT: &[&str] = &[
    "Kình Dương",
    "Đà La",
    "Hỏa Tinh",
    "Linh Tinh",
    "Địa Không",
    "Địa Kiếp",
];

const CAT: &[&str] = &[
    "Tả Phụ",
    "Hữu Bật",
    "Văn Xương",
    "Văn Khúc",
    "Thiên Khôi",
    "Thiên Việt",
    "Lộc Tồn",
];

const DAO: &[&str] = &["Hồng Loan", "Thiên Hỷ", "Đào Hoa"];

const EL_ORD: [&str; 5] = ["Mộc", "Hỏa", "Thổ", "Kim", "Thủy"];

#[inline]
fn gen_el(el: &str) -> Option<&'static str> {
    match el {
        "Mộc" => Some("Hỏa"),
        "Hỏa" => Some("Thổ"),
        "Thổ" => Some("Kim"),
        "Kim" => Some("Thủy"),
        "Thủy" => Some("Mộc"),
        _ => None,
    }
}

#[inline]
fn fmt(cat: &HopBanCatalogSpec, idx: usize, args: &[&str]) -> String {
    match cat.templates.get(idx) {
        Some(tpl) => {
            if args.is_empty() {
                tpl.clone()
            } else {
                format_positional_template(tpl, args)
            }
        }
        None => format!("#{idx}"),
    }
}

#[inline]
fn clamp(n: i64, lo: i64, hi: i64) -> i64 {
    js_round(n as f64).clamp(lo, hi)
}

fn pal_of<'a>(z: &'a ZiweiChartIR, name: &str) -> &'a ZiweiPalaceIR {
    let target = if name == "Giao Hữu" { "Nô Bộc" } else { name };
    z.palaces
        .iter()
        .find(|p| p.palace_name == target)
        .unwrap_or(&z.palaces[z.menh_branch])
}

fn majors(p: &ZiweiPalaceIR) -> Vec<String> {
    let list = if p.vo_chinh_dieu {
        &p.borrowed_major_stars
    } else {
        &p.major_stars
    };
    list.iter().map(|s| s.name.clone()).collect()
}

fn all_stars(p: &ZiweiPalaceIR) -> impl Iterator<Item = &ZiweiStarIR> {
    p.major_stars.iter().chain(p.minor_stars.iter())
}

fn cnt_stars(p: &ZiweiPalaceIR, set: &[&str]) -> usize {
    all_stars(p).filter(|x| set.contains(&x.name.as_str())).count()
}

fn has_sihua(p: &ZiweiPalaceIR, t: SihuaTransform) -> bool {
    all_stars(p).any(|x| x.sihua_transform == Some(t))
}

fn host_of<'a>(z: &'a ZiweiChartIR, star: &str) -> &'a ZiweiPalaceIR {
    z.palaces
        .iter()
        .find(|p| all_stars(p).any(|x| x.name == star))
        .unwrap_or(&z.palaces[z.menh_branch])
}

fn triad(z: &ZiweiChartIR, b: usize, opp: bool) -> HashSet<String> {
    let mut s = HashSet::new();
    let offsets: &[i64] = if opp { &[0, 4, 8, 6] } else { &[0, 4, 8] };
    for &d in offsets {
        let idx = floor_mod(b as i64 + d, 12) as usize;
        for n in majors(&z.palaces[idx]) {
            s.insert(n);
        }
    }
    s
}

fn infer_dung_hy(b: &BaziChartIR) -> (&str, &str) {
    (
        &b.phu_uc_dung_than.dung_than_element_vi,
        &b.phu_uc_dung_than.hy_than_element_vi,
    )
}

fn arch_of(z: &ZiweiChartIR, cat: &HopBanCatalogSpec) -> (HopBanArchetypeId, String) {
    let s = triad(z, z.menh_branch, false);
    let has = |k: &str| s.contains(k);
    let id = if has("Thất Sát") || has("Phá Quân") || has("Tham Lang") {
        HopBanArchetypeId::SatPhaTham
    } else if ["Tử Vi", "Thiên Phủ", "Vũ Khúc", "Thiên Tướng"]
        .iter()
        .filter(|&&x| has(x))
        .count()
        >= 2
    {
        HopBanArchetypeId::TuPhuVuTuong
    } else if ["Thiên Cơ", "Thái Âm", "Thiên Đồng", "Thiên Lương"]
        .iter()
        .filter(|&&x| has(x))
        .count()
        >= 3
    {
        HopBanArchetypeId::CoNguyetDongLuong
    } else if has("Cự Môn") || has("Thái Dương") {
        HopBanArchetypeId::CuNhat
    } else {
        HopBanArchetypeId::HonHop
    };
    let label = cat
        .archetypes
        .get(id.as_str())
        .cloned()
        .unwrap_or_else(|| id.as_str().to_string());
    (id, label)
}

fn summarize(
    c: &ChartIR,
    z: &ZiweiChartIR,
    label: String,
    yr: i32,
    cat: &HopBanCatalogSpec,
) -> HopBanPersonSummaryIR {
    let age = yr as i64 - c.temporal.lunar_active.lunar_year as i64 + 1;
    let dx = z
        .palaces
        .iter()
        .find(|p| age >= p.dai_han_start_age && age <= p.dai_han_end_age)
        .unwrap_or(&z.palaces[z.menh_branch]);
    let (dung_than_el, hy_than_el) = infer_dung_hy(&c.bazi);
    let (archetype_id, archetype_label_vi) = arch_of(z, cat);
    let age_str = age.max(1).to_string();
    let active_dai_han_range = if age < z.cuc_number as i64 {
        fmt(cat, 2, &[&age_str])
    } else {
        format!("{}–{}t", dx.dai_han_start_age, dx.dai_han_end_age)
    };

    HopBanPersonSummaryIR {
        label,
        gender: c.gender,
        lunar_year_can_chi_vi: c.temporal.pillars.lunar_year_pillar.label_vi.clone(),
        cuc_name_vi: z.cuc_name_vi.clone(),
        nap_am_vi: z.ban_menh_nap_am_vi.clone(),
        archetype_id,
        archetype_label_vi,
        menh_branch_vi: z.palaces[z.menh_branch].branch_vi.clone(),
        menh_major_stars: majors(&z.palaces[z.menh_branch]),
        phu_the_major_stars: majors(pal_of(z, "Phu Thê")),
        phuc_duc_major_stars: majors(pal_of(z, "Phúc Đức")),
        quan_loc_major_stars: majors(pal_of(z, "Quan Lộc")),
        tai_bach_major_stars: majors(pal_of(z, "Tài Bạch")),
        phu_mau_major_stars: majors(pal_of(z, "Phụ Mẫu")),
        tu_tuc_major_stars: majors(pal_of(z, "Tử Tức")),
        day_master_vi: c.bazi.day_master_stem_vi.clone(),
        day_master_element_vi: c.bazi.day_master_element_vi.clone(),
        dung_than_element_vi: dung_than_el.to_string(),
        hy_than_element_vi: hy_than_el.to_string(),
        active_dai_han_range,
        active_dai_han_palace_name: dx.palace_name.clone(),
    }
}

struct FlightSide<'a> {
    chart: &'a ChartIR,
    ziwei: &'a ZiweiChartIR,
    label: &'a str,
}

struct EvalSide<'a> {
    chart: &'a ChartIR,
    ziwei: &'a ZiweiChartIR,
    summary: &'a HopBanPersonSummaryIR,
}

fn build_flights(
    east_ctx: &EastContext,
    a: &FlightSide<'_>,
    b: &FlightSide<'_>,
    cat: &HopBanCatalogSpec,
) -> Vec<HopBanCrossPhiHoaFlightIR> {
    let mut out = Vec::with_capacity(8);
    let key_all: &[&str] = &[
        "Mệnh",
        "Phu Thê",
        "Phúc Đức",
        "Quan Lộc",
        "Tài Bạch",
        "Điền Trạch",
        "Phụ Mẫu",
        "Tử Tức",
    ];
    let ky_pal_self: &[&str] = &[
        "Mệnh",
        "Phu Thê",
        "Quan Lộc",
        "Tài Bạch",
        "Phụ Mẫu",
        "Tử Tức",
    ];
    let ky_pal_opp: &[&str] = &["Mệnh", "Phu Thê", "Phụ Mẫu", "Tử Tức"];

    let mut emit = |dir: HopBanDirection, from: &str, to: &str, stem: usize, dst: &ZiweiChartIR| {
        let tup = east_ctx.get_sihua_tuple_by_stem(
            stem as i64,
            dst.silo,
            Default::default(),
            Default::default(),
        );
        let stem_vi = STEMS_VI[stem].to_string();
        for i in 0..4 {
            let tr = SIHUA[i];
            let tr_str = sihua_str(tr);
            let star = &tup[i];
            let h = host_of(dst, star);
            let opp = &dst.palaces[(h.branch_index + 6) % 12].palace_name;
            let is_key = key_all.contains(&h.palace_name.as_str());
            let (impact, note_vi) = if (tr == SihuaTransform::HoaLoc || tr == SihuaTransform::HoaKhoa)
                && is_key
            {
                (
                    HopBanImpact::Cat,
                    fmt(cat, 4, &[from, tr_str, star, &h.palace_name, to]),
                )
            } else if tr == SihuaTransform::HoaKy
                && (ky_pal_self.contains(&h.palace_name.as_str())
                    || ky_pal_opp.contains(&opp.as_str()))
            {
                (
                    HopBanImpact::CanhBao,
                    fmt(cat, 5, &[from, star, &h.palace_name, opp, to]),
                )
            } else {
                (
                    HopBanImpact::Trung,
                    fmt(cat, 3, &[from, &stem_vi, tr_str, star, &h.palace_name, to]),
                )
            };
            out.push(HopBanCrossPhiHoaFlightIR {
                direction: dir,
                from_person_label: from.to_string(),
                to_person_label: to.to_string(),
                stem_index: stem,
                stem_vi: stem_vi.clone(),
                transform: tr,
                star_name: star.clone(),
                target_branch_index: h.branch_index,
                target_branch_vi: h.branch_vi.clone(),
                target_palace_name: h.palace_name.clone(),
                impact,
                note_vi,
            });
        }
    };

    emit(
        HopBanDirection::AToB,
        a.label,
        b.label,
        a.chart.temporal.pillars.lunar_year_pillar.stem_index,
        b.ziwei,
    );
    emit(
        HopBanDirection::BToA,
        b.label,
        a.label,
        b.chart.temporal.pillars.lunar_year_pillar.stem_index,
        a.ziwei,
    );
    out
}

fn dx_grade(z: &ZiweiChartIR, birth_yr: i32, yr: i32) -> u8 {
    let age = (yr as i64 - birth_yr as i64 + 1).max(1);
    let dx = z
        .palaces
        .iter()
        .find(|p| age >= p.dai_han_start_age && age <= p.dai_han_end_age)
        .unwrap_or(&z.palaces[z.menh_branch]);
    let m = if dx.vo_chinh_dieu {
        &dx.borrowed_major_stars
    } else {
        &dx.major_stars
    };
    let bright = m.iter().any(|s| {
        matches!(
            s.brightness.as_deref(),
            Some("Miếu" | "Vượng" | "Đắc")
        )
    });
    let sat = cnt_stars(dx, SAT);
    let ky = has_sihua(dx, SihuaTransform::HoaKy);
    let cat = cnt_stars(dx, CAT) >= 1
        || has_sihua(dx, SihuaTransform::HoaLoc)
        || has_sihua(dx, SihuaTransform::HoaQuyen)
        || has_sihua(dx, SihuaTransform::HoaKhoa);
    if (bright || cat) && sat <= 1 && !ky {
        2
    } else if ky || sat >= 2 {
        0
    } else {
        1
    }
}

fn strong_els(b: &BaziChartIR) -> HashSet<String> {
    let mut entries: Vec<(&String, i64)> =
        b.element_scores_bps.iter().map(|(k, &v)| (k, v)).collect();
    entries.sort_by(|a, c| {
        c.1.cmp(&a.1).then_with(|| {
            let ia = EL_ORD.iter().position(|&e| e == a.0).unwrap_or(usize::MAX);
            let ic = EL_ORD.iter().position(|&e| e == c.0).unwrap_or(usize::MAX);
            ia.cmp(&ic)
        })
    });
    let mut s = HashSet::from([b.day_master_element_vi.clone()]);
    for (k, score) in entries.into_iter().take(2) {
        if score >= 2200 {
            s.insert(k.clone());
        }
    }
    s
}

fn eval_mode(
    mode: HopBanMode,
    a: &EvalSide<'_>,
    b: &EvalSide<'_>,
    flights: &[HopBanCrossPhiHoaFlightIR],
    yr: i32,
    cat: &HopBanCatalogSpec,
) -> HopBanModeEvaluationIR {
    let (c_a, z_a, s_a) = (a.chart, a.ziwei, a.summary);
    let (c_b, z_b, s_b) = (b.chart, b.ziwei, b.summary);
    let mar = mode == HopBanMode::HonNhan;
    let fam = mode == HopBanMode::ChaMeConCai;
    let t_a = triad(z_a, z_a.menh_branch, true);
    let t_b = triad(z_b, z_b.menh_branch, true);
    let (a_a, a_b) = (s_a.archetype_id, s_b.archetype_id);

    let mk = |id: HopBanPillarId,
              meta_key: &str,
              score: i64,
              max_score: i64,
              th: [i64; 2],
              h: Vec<String>,
              c: Vec<String>,
              fixed_title: Option<String>,
              fixed_verdict: Option<String>| {
        let default_m = [
            id.as_str().to_string(),
            id.as_str().to_string(),
            id.as_str().to_string(),
            id.as_str().to_string(),
        ];
        let m = cat.pillar_meta.get(meta_key);
        let get_m = |idx: usize| -> String {
            m.and_then(|v| v.get(idx))
                .cloned()
                .unwrap_or_else(|| default_m[idx].clone())
        };
        let title_vi = fixed_title.unwrap_or_else(|| get_m(0));
        let verdict_vi = fixed_verdict.unwrap_or_else(|| {
            if score >= th[0] {
                m.and_then(|v| v.get(1)).cloned().unwrap_or_default()
            } else if score >= th[1] {
                m.and_then(|v| v.get(2)).cloned().unwrap_or_default()
            } else {
                m.and_then(|v| v.get(3)).cloned().unwrap_or_default()
            }
        });
        HopBanPillarScoreIR {
            id,
            title_vi,
            score,
            max_score,
            verdict_vi,
            highlights_vi: h,
            cautions_vi: c,
        }
    };

    let arch_short_a = s_a
        .archetype_label_vi
        .split(" (")
        .next()
        .unwrap_or(&s_a.archetype_label_vi);
    let arch_short_b = s_b
        .archetype_label_vi
        .split(" (")
        .next()
        .unwrap_or(&s_b.archetype_label_vi);

    // Pillar 1: Cốt cách Mệnh - Phúc
    let mut p1: i64 = 15;
    let mut p1_h = Vec::new();
    let mut p1_c = Vec::new();
    if a_a == a_b {
        if a_a == HopBanArchetypeId::SatPhaTham {
            p1 = if mar { 11 } else if fam { 13 } else { 15 };
            let txt = fmt(cat, if mar { 6 } else if fam { 50 } else { 7 }, &[]);
            if mar || fam {
                p1_c.push(txt);
            } else {
                p1_h.push(txt);
            }
        } else {
            p1 = 17;
            p1_h.push(fmt(cat, 8, &[arch_short_a]));
        }
    } else if (a_a == HopBanArchetypeId::TuPhuVuTuong
        && a_b == HopBanArchetypeId::CoNguyetDongLuong)
        || (a_b == HopBanArchetypeId::TuPhuVuTuong
            && a_a == HopBanArchetypeId::CoNguyetDongLuong)
    {
        p1 = 18;
        p1_h.push(fmt(cat, 9, &[]));
    } else if a_a == HopBanArchetypeId::SatPhaTham || a_b == HopBanArchetypeId::SatPhaTham {
        p1 = 16;
        p1_h.push(fmt(cat, 10, &[]));
    } else {
        p1_h.push(fmt(cat, 11, &[&s_a.label, &s_b.label]));
    }
    let ph = |z: &ZiweiChartIR| {
        let p = pal_of(z, "Phúc Đức");
        cnt_stars(p, SAT) + usize::from(has_sihua(p, SihuaTransform::HoaKy))
    };
    let (pl_a, pl_b) = (ph(z_a), ph(z_b));
    if pl_a <= 1 && pl_b <= 1 {
        p1 += 2;
        p1_h.push(fmt(cat, 12, &[]));
    } else if pl_a >= 2 && pl_b >= 2 {
        p1 -= 2;
        p1_c.push(fmt(cat, 13, &[]));
    }
    p1 = clamp(p1, 4, 20);

    // Pillar 2: Đối chiếu cung chuyên trách
    let mut p2: i64 = 14;
    let mut p2_h = Vec::new();
    let mut p2_c = Vec::new();
    let m_a: HashSet<&str> = s_a.menh_major_stars.iter().map(|s| s.as_str()).collect();
    let m_b: HashSet<&str> = s_b.menh_major_stars.iter().map(|s| s.as_str()).collect();
    if mar {
        let ab_m = s_a.phu_the_major_stars.iter().any(|s| m_b.contains(s.as_str()));
        let ba_m = s_b.phu_the_major_stars.iter().any(|s| m_a.contains(s.as_str()));
        let ab_t = s_a.phu_the_major_stars.iter().any(|s| t_b.contains(s.as_str()));
        let ba_t = s_b.phu_the_major_stars.iter().any(|s| t_a.contains(s.as_str()));
        if ab_m && ba_m {
            p2 += 9;
            p2_h.push(fmt(cat, 14, &[]));
        } else if ab_m || ba_m {
            p2 += 6;
            p2_h.push(fmt(cat, 15, &[]));
        } else if ab_t && ba_t {
            p2 += 5;
            p2_h.push(fmt(cat, 16, &[]));
        } else if ab_t || ba_t {
            p2 += 2;
            p2_h.push(fmt(cat, 17, &[]));
        }
        for (c, z, lb) in [(c_a, z_a, s_a.label.as_str()), (c_b, z_b, s_b.label.as_str())] {
            let tg = if c.gender == sovana_east::Gender::Female {
                "Thái Dương"
            } else {
                "Thái Âm"
            };
            let st = all_stars(host_of(z, tg)).find(|x| x.name == tg);
            if let Some(star) = st {
                if let Some(br @ ("Miếu" | "Vượng")) = star.brightness.as_deref() {
                    p2 += 1;
                    p2_h.push(fmt(cat, 18, &[tg, lb, br]));
                } else if star.sihua_transform == Some(SihuaTransform::HoaKy)
                    && star.brightness.as_deref() == Some("Hãm")
                {
                    p2 -= 2;
                    p2_c.push(fmt(cat, 19, &[tg, lb]));
                }
            }
            let pt = pal_of(z, "Phu Thê");
            if has_sihua(pt, SihuaTransform::HoaKy) || cnt_stars(pt, SAT) >= 2 {
                p2 -= 2;
                p2_c.push(fmt(cat, 20, &[lb]));
            }
        }
    } else if fam {
        let a_tu_m = s_a.tu_tuc_major_stars.iter().any(|s| m_b.contains(s.as_str()));
        let b_ph_m = s_b.phu_mau_major_stars.iter().any(|s| m_a.contains(s.as_str()));
        let b_tu_m = s_b.tu_tuc_major_stars.iter().any(|s| m_a.contains(s.as_str()));
        let a_ph_m = s_a.phu_mau_major_stars.iter().any(|s| m_b.contains(s.as_str()));
        let a_tu_t = s_a.tu_tuc_major_stars.iter().any(|s| t_b.contains(s.as_str()));
        let b_ph_t = s_b.phu_mau_major_stars.iter().any(|s| t_a.contains(s.as_str()));
        let b_tu_t = s_b.tu_tuc_major_stars.iter().any(|s| t_a.contains(s.as_str()));
        let a_ph_t = s_a.phu_mau_major_stars.iter().any(|s| t_b.contains(s.as_str()));
        if (a_tu_m && b_ph_m) || (b_tu_m && a_ph_m) {
            p2 += 9;
            p2_h.push(fmt(cat, 51, &[]));
        } else if a_tu_m || b_ph_m || b_tu_m || a_ph_m {
            p2 += 6;
            p2_h.push(fmt(cat, 52, &[]));
        } else if (a_tu_t && b_ph_t) || (b_tu_t && a_ph_t) {
            p2 += 5;
            p2_h.push(fmt(cat, 53, &[]));
        } else if a_tu_t || b_ph_t || b_tu_t || a_ph_t {
            p2 += 2;
            p2_h.push(fmt(cat, 54, &[]));
        }
        for (z, lb) in [(z_a, s_a.label.as_str()), (z_b, s_b.label.as_str())] {
            let pm = pal_of(z, "Phụ Mẫu");
            let tt = pal_of(z, "Tử Tức");
            let ky = has_sihua(pm, SihuaTransform::HoaKy) || has_sihua(tt, SihuaTransform::HoaKy);
            let warm = majors(pm)
                .into_iter()
                .chain(majors(tt))
                .any(|x| x == "Thiên Đồng" || x == "Thiên Lương");
            if (cnt_stars(pm, CAT) + cnt_stars(tt, CAT) >= 2 || warm) && !ky {
                p2 += 2;
                p2_h.push(fmt(cat, 55, &[lb]));
            }
            if ky || cnt_stars(pm, SAT) >= 2 || cnt_stars(tt, SAT) >= 2 {
                p2 -= 2;
                p2_c.push(fmt(cat, 56, &[lb]));
            }
        }
    } else {
        let ab = s_a
            .quan_loc_major_stars
            .iter()
            .chain(s_a.tai_bach_major_stars.iter())
            .any(|s| t_b.contains(s.as_str()));
        let ba = s_b
            .quan_loc_major_stars
            .iter()
            .chain(s_b.tai_bach_major_stars.iter())
            .any(|s| t_a.contains(s.as_str()));
        if ab && ba {
            p2 += 7;
            p2_h.push(fmt(cat, 21, &[]));
        } else if ab || ba {
            p2 += 4;
            p2_h.push(fmt(cat, 22, &[]));
        }
        for (z, lb) in [(z_a, s_a.label.as_str()), (z_b, s_b.label.as_str())] {
            let nb = pal_of(z, "Nô Bộc");
            let hd = pal_of(z, "Huynh Đệ");
            let ky = has_sihua(nb, SihuaTransform::HoaKy) || has_sihua(hd, SihuaTransform::HoaKy);
            if cnt_stars(nb, CAT) + cnt_stars(hd, CAT) >= 2 && !ky {
                p2 += 2;
                p2_h.push(fmt(cat, 23, &[lb]));
            }
            if ky || (majors(nb).iter().any(|x| x == "Cự Môn") && cnt_stars(nb, SAT) >= 1) {
                p2 -= 2;
                p2_c.push(fmt(cat, 24, &[lb]));
            }
        }
    }
    p2 = clamp(p2, 5, 25);

    // Pillar 3: Phi Hóa tương tác chéo
    let mut p3: i64 = 15;
    let mut p3_h = Vec::new();
    let mut p3_c = Vec::new();
    let k_pal: &[&str] = if mar {
        &["Mệnh", "Phu Thê", "Phúc Đức", "Điền Trạch", "Tài Bạch"]
    } else if fam {
        &["Mệnh", "Phụ Mẫu", "Tử Tức", "Phúc Đức", "Điền Trạch"]
    } else {
        &["Mệnh", "Quan Lộc", "Tài Bạch", "Thiên Di", "Nô Bộc"]
    };
    let (mut lk_ab, mut lk_ba, mut qn) = (0usize, 0usize, 0usize);
    let (mut ky_ab, mut ky_ba) = (false, false);
    for fl in flights {
        let dst_chart = if fl.direction == HopBanDirection::AToB {
            z_b
        } else {
            z_a
        };
        let opp = &dst_chart.palaces[(fl.target_branch_index + 6) % 12].palace_name;
        let in_kpal = k_pal.contains(&fl.target_palace_name.as_str());
        if (fl.transform == SihuaTransform::HoaLoc || fl.transform == SihuaTransform::HoaKhoa)
            && in_kpal
        {
            p3 += if fl.transform == SihuaTransform::HoaLoc {
                4
            } else {
                3
            };
            if fl.direction == HopBanDirection::AToB {
                lk_ab += 1;
            } else {
                lk_ba += 1;
            }
            p3_h.push(fl.note_vi.clone());
        } else if fl.transform == SihuaTransform::HoaQuyen && in_kpal {
            p3 += 2;
            qn += 1;
            p3_h.push(fl.note_vi.clone());
        } else if fl.transform == SihuaTransform::HoaKy
            && (in_kpal
                || opp == "Mệnh"
                || (if mar {
                    opp == "Phu Thê"
                } else if fam {
                    opp == "Phụ Mẫu" || opp == "Tử Tức"
                } else {
                    opp == "Quan Lộc" || opp == "Tài Bạch"
                }))
        {
            p3 -= 4;
            if fl.direction == HopBanDirection::AToB {
                ky_ab = true;
            } else {
                ky_ba = true;
            }
            p3_c.push(fl.note_vi.clone());
        }
    }
    p3 = clamp(p3, 4, 25);

    let bond_type = if ky_ab && ky_ba && lk_ab + lk_ba == 0 {
        HopBanBondType::NghichDuyenCanTu
    } else if lk_ab >= 1 && lk_ba >= 1 {
        HopBanBondType::SongLocGiaoDuyen
    } else if lk_ab + lk_ba >= 2 {
        HopBanBondType::KhoaLocTuongTro
    } else if qn >= 1 && lk_ab + lk_ba >= 1 {
        HopBanBondType::QuyenLocBoKhuyet
    } else {
        HopBanBondType::BinhHoaDongHanh
    };
    let bond_type_label_vi = cat
        .bond_types
        .get(bond_type.as_str())
        .cloned()
        .unwrap_or_else(|| bond_type.as_str().to_string());

    // Pillar 4: Bổ khuyết Bát Tự Ngũ Hành
    let mut p4: i64 = 8;
    let mut p4_h = Vec::new();
    let mut p4_c = Vec::new();
    let (el_a, el_b) = (
        c_a.bazi.day_master_element_vi.as_str(),
        c_b.bazi.day_master_element_vi.as_str(),
    );
    if (c_a.bazi.day_master_stem_index as i64 - c_b.bazi.day_master_stem_index as i64).abs() == 5 {
        p4 += 4;
        p4_h.push(fmt(cat, 25, &[&s_a.day_master_vi, &s_b.day_master_vi]));
    } else if gen_el(el_a) == Some(el_b) || gen_el(el_b) == Some(el_a) {
        p4 += 2;
        p4_h.push(fmt(cat, 26, &[el_a, el_b]));
    }
    let (d_a, d_b) = (
        c_a.bazi.day_pillar.pillar.branch_index,
        c_b.bazi.day_pillar.pillar.branch_index,
    );
    let diff = floor_mod(d_a as i64 - d_b as i64, 12);
    if floor_mod((d_a + d_b) as i64, 12) == 1 || diff == 4 || diff == 8 {
        p4 += 2;
        p4_h.push(fmt(cat, 27, &[BRANCHES_VI[d_a], BRANCHES_VI[d_b]]));
    } else if diff == 6 {
        p4 -= 2;
        p4_c.push(fmt(cat, 28, &[BRANCHES_VI[d_a], BRANCHES_VI[d_b]]));
    }
    let st_a = strong_els(&c_a.bazi);
    let st_b = strong_els(&c_b.bazi);
    let ab_h =
        st_a.contains(&s_b.dung_than_element_vi) || st_a.contains(&s_b.hy_than_element_vi);
    let ba_h =
        st_b.contains(&s_a.dung_than_element_vi) || st_b.contains(&s_a.hy_than_element_vi);
    if ab_h && ba_h {
        p4 += 3;
        p4_h.push(fmt(
            cat,
            29,
            &[&s_a.dung_than_element_vi, &s_b.dung_than_element_vi],
        ));
    } else if ab_h || ba_h {
        p4 += 2;
        p4_h.push(fmt(
            cat,
            30,
            &[
                if ab_h { &s_a.label } else { &s_b.label },
                if ab_h {
                    &s_b.dung_than_element_vi
                } else {
                    &s_a.dung_than_element_vi
                },
            ],
        ));
    }
    p4 = clamp(p4, 3, 15);

    // Pillar 5: Đồng pha Đại Hạn & Lưu Niên
    let yr_str = yr.to_string();
    let yr2_str = (yr + 2).to_string();
    let mut p5_h = Vec::new();
    let mut p5_c = Vec::new();
    let (g_a, g_b) = (
        dx_grade(z_a, c_a.temporal.lunar_active.lunar_year, yr),
        dx_grade(z_b, c_b.temporal.lunar_active.lunar_year, yr),
    );
    let mut p5: i64 = if g_a == 2 && g_b == 2 {
        p5_h.push(fmt(cat, 31, &[&yr_str]));
        14
    } else if g_a == 0 && g_b == 0 {
        p5_c.push(fmt(cat, 32, &[&yr_str]));
        7
    } else if g_a == 2 || g_b == 2 {
        p5_h.push(fmt(
            cat,
            33,
            &[if g_a == 2 { &s_a.label } else { &s_b.label }],
        ));
        12
    } else {
        p5_h.push(fmt(cat, 34, &[]));
        11
    };
    let ty_b = floor_mod(yr as i64 - 4, 12) as usize;
    let (ln_a, ln_b) = (
        z_a.palaces[ty_b].palace_name.as_str(),
        z_b.palaces[ty_b].palace_name.as_str(),
    );
    if mar
        && (ln_a == "Phu Thê"
            || ln_b == "Phu Thê"
            || cnt_stars(&z_a.palaces[ty_b], DAO) > 0
            || cnt_stars(&z_b.palaces[ty_b], DAO) > 0)
    {
        p5 = clamp(p5 + 1, 4, 15);
        p5_h.push(fmt(cat, 35, &[&yr_str]));
    } else if fam
        && ["Phụ Mẫu", "Tử Tức", "Điền Trạch", "Phúc Đức"]
            .iter()
            .any(|&n| ln_a == n || ln_b == n)
    {
        p5 = clamp(p5 + 1, 4, 15);
        p5_h.push(fmt(cat, 57, &[&yr_str]));
    } else if !mar
        && !fam
        && ["Quan Lộc", "Tài Bạch"]
            .iter()
            .any(|&n| ln_a == n || ln_b == n)
    {
        p5 = clamp(p5 + 1, 4, 15);
        p5_h.push(fmt(cat, 36, &[&yr_str]));
    }

    let p5_title = cat
        .pillar_meta
        .get("dong_pha_dai_han_luu_nien")
        .and_then(|v| v.first())
        .map(|s| s.as_str())
        .unwrap_or("{0}")
        .replace("{0}", &yr_str);
    let p2_key = if mar {
        "doi_chieu_cung_chuyen_trach_hon_nhan"
    } else if fam {
        "doi_chieu_cung_chuyen_trach_cha_me_con_cai"
    } else {
        "doi_chieu_cung_chuyen_trach_hop_tac"
    };

    let pillars = vec![
        mk(
            HopBanPillarId::CotCachMenhPhuc,
            "cot_cach_menh_phuc",
            p1,
            20,
            [16, 13],
            p1_h,
            p1_c,
            None,
            None,
        ),
        mk(
            HopBanPillarId::DoiChieuCungChuyenTrach,
            p2_key,
            p2,
            25,
            [20, 15],
            p2_h,
            p2_c,
            None,
            None,
        ),
        mk(
            HopBanPillarId::PhiHoaTuongTacCheo,
            "phi_hoa_tuong_tac_cheo",
            p3,
            25,
            [20, 15],
            p3_h,
            p3_c,
            None,
            Some(bond_type_label_vi.clone()),
        ),
        mk(
            HopBanPillarId::BoKhuyetBatTuNguHanh,
            "bo_khuyet_bat_tu_ngu_hanh",
            p4,
            15,
            [12, 9],
            p4_h,
            p4_c,
            None,
            None,
        ),
        mk(
            HopBanPillarId::DongPhaDaiHanLuuNien,
            "dong_pha_dai_han_luu_nien",
            p5,
            15,
            [13, 10],
            p5_h,
            p5_c,
            Some(p5_title),
            None,
        ),
    ];

    let total_score = clamp(p1 + p2 + p3 + p4 + p5, 15, 99);
    let rating_tuple = cat
        .ratings
        .iter()
        .find(|(min_score, _, _)| total_score >= *min_score)
        .or_else(|| cat.ratings.last());
    let (star_rating, rating_label_vi) = match rating_tuple {
        Some(&(_, stars, ref label)) => (stars, label.clone()),
        None => (1, "1/5".to_string()),
    };

    let strengths_vi: Vec<String> = pillars
        .iter()
        .flat_map(|p| p.highlights_vi.iter().cloned())
        .take(5)
        .collect();
    let friction_points_vi: Vec<String> = pillars
        .iter()
        .flat_map(|p| p.cautions_vi.iter().cloned())
        .take(4)
        .collect();

    let total_score_str = total_score.to_string();
    let mode_word = fmt(cat, if mar { 38 } else if fam { 58 } else { 39 }, &[]);
    let headline_vi = fmt(
        cat,
        37,
        &[
            &mode_word,
            &s_a.label,
            &s_b.label,
            &total_score_str,
            &rating_label_vi,
            &bond_type_label_vi,
        ],
    );

    let actionable_advice_vi = if mar {
        vec![
            fmt(cat, 40, &[]),
            fmt(cat, if ky_ab || ky_ba { 41 } else { 42 }, &[]),
            fmt(cat, 43, &[&s_a.label, arch_short_a, &s_b.label, arch_short_b]),
        ]
    } else if fam {
        vec![
            fmt(cat, 59, &[]),
            fmt(cat, if ky_ab || ky_ba { 60 } else { 61 }, &[]),
            fmt(cat, 63, &[&s_a.label, arch_short_a, &s_b.label, arch_short_b]),
        ]
    } else {
        vec![
            fmt(cat, 44, &[]),
            fmt(
                cat,
                if !friction_points_vi.is_empty() {
                    45
                } else {
                    46
                },
                &[],
            ),
            fmt(cat, 47, &[&yr_str]),
        ]
    };

    let best_timing_hint_vi = fmt(
        cat,
        if mar { 48 } else if fam { 62 } else { 49 },
        &[&yr_str, &yr2_str],
    );

    HopBanModeEvaluationIR {
        mode,
        mode_label_vi: cat
            .mode_labels
            .get(mode.as_str())
            .cloned()
            .unwrap_or_else(|| mode.as_str().to_string()),
        total_score,
        star_rating,
        rating_label_vi,
        bond_type,
        bond_type_label_vi,
        headline_vi,
        pillars,
        strengths_vi,
        friction_points_vi,
        actionable_advice_vi,
        best_timing_hint_vi,
    }
}

fn pick_zw<'a>(
    east_ctx: &EastContext,
    c: &'a ChartIR,
    silo: ZiweiSilo,
) -> Result<Cow<'a, ZiweiChartIR>, String> {
    match silo {
        ZiweiSilo::NamPhai => Ok(Cow::Borrowed(&c.ziwei_nam_phai)),
        ZiweiSilo::ToanThu => Ok(Cow::Borrowed(&c.ziwei_toan_thu)),
        ZiweiSilo::BacPhaiPhiTinh => {
            if let Some(ref bp) = c.ziwei_bac_phai_phi_tinh {
                Ok(Cow::Borrowed(bp))
            } else {
                let ty = c.ziwei_nam_phai.luu_nien.as_ref().map(|ln| ln.target_year);
                let built = east_ctx.cast_ziwei_chart(
                    &c.temporal,
                    c.gender,
                    ZiweiSilo::BacPhaiPhiTinh,
                    ty,
                )?;
                Ok(Cow::Owned(built))
            }
        }
    }
}

pub fn evaluate_hop_ban(
    east_ctx: &EastContext,
    cat: &HopBanCatalogSpec,
    chart_a: &ChartIR,
    chart_b: &ChartIR,
    options: Option<&HopBanOptions<'_>>,
) -> Result<HopBanReportIR, String> {
    let silo = options.and_then(|o| o.silo).unwrap_or(ZiweiSilo::NamPhai);

    let z_a_cow = pick_zw(east_ctx, chart_a, silo)?;
    let z_b_cow = pick_zw(east_ctx, chart_b, silo)?;
    let z_a: &ZiweiChartIR = z_a_cow.as_ref();
    let z_b: &ZiweiChartIR = z_b_cow.as_ref();

    let target_year = options
        .and_then(|o| o.target_year)
        .or_else(|| z_a.luu_nien.as_ref().map(|l| l.target_year))
        .or_else(|| z_b.luu_nien.as_ref().map(|l| l.target_year))
        .unwrap_or(2026);

fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_whitespace)
}

    let label_a = options
        .and_then(|o| o.label_a)
        .map(js_trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| fmt(cat, 0, &[]));
    let label_b = options
        .and_then(|o| o.label_b)
        .map(js_trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| fmt(cat, 1, &[]));

    let person_a = summarize(chart_a, z_a, label_a.clone(), target_year, cat);
    let person_b = summarize(chart_b, z_b, label_b.clone(), target_year, cat);
    let side_a = FlightSide {
        chart: chart_a,
        ziwei: z_a,
        label: &label_a,
    };
    let side_b = FlightSide {
        chart: chart_b,
        ziwei: z_b,
        label: &label_b,
    };
    let cross_phi_hoa_flights = build_flights(east_ctx, &side_a, &side_b, cat);
    let eval_a = EvalSide {
        chart: chart_a,
        ziwei: z_a,
        summary: &person_a,
    };
    let eval_b = EvalSide {
        chart: chart_b,
        ziwei: z_b,
        summary: &person_b,
    };

    let hon_nhan = eval_mode(
        HopBanMode::HonNhan,
        &eval_a,
        &eval_b,
        &cross_phi_hoa_flights,
        target_year,
        cat,
    );
    let hop_tac = eval_mode(
        HopBanMode::HopTac,
        &eval_a,
        &eval_b,
        &cross_phi_hoa_flights,
        target_year,
        cat,
    );
    let cha_me_con_cai = eval_mode(
        HopBanMode::ChaMeConCai,
        &eval_a,
        &eval_b,
        &cross_phi_hoa_flights,
        target_year,
        cat,
    );

    Ok(HopBanReportIR {
        schema_version: "1.0.0".to_string(),
        silo,
        target_year,
        person_a,
        person_b,
        cross_phi_hoa_flights,
        hon_nhan,
        hop_tac,
        cha_me_con_cai,
    })
}
