//! Four Pillars (*Bát Tự* / BaZi) + *Cùng Thông Bảo Giám* (*Điều Hầu*) + *Phù Ức* +
//! *Thần Sát* + Stem/Branch Interactions + *Đại Vận* / *Lưu Niên* / *Lưu Nguyệt*.
//! Matches `packages/kernel/src/bazi.ts` bit-for-bit.

use crate::types::{
    BaziAxiomSpec, BaziBranchInteractionIR, BaziBranchInteractionKind, BaziChartIR,
    BaziDaiVanIR, BaziDaiVanStartDetailIR, BaziDieuHauIR, BaziDungThanSynthesisIR,
    BaziHiddenStemIR, BaziHoaStatus, BaziInteractionsIR, BaziLuuNguyetIR, BaziLuuNienIR,
    BaziPhuUcDungThanIR, BaziPhuUcMethod, BaziPillarDetailIR, BaziPillarPosition,
    BaziPriorityMode, BaziSpecialPattern, BaziStemInteractionIR, BaziStemInteractionKind,
    BaziStrengthBreakdownIR, BaziStrengthClass, BaziThanSatEntryIR, Gender, ThanSatCategory,
};
use crate::ziwei::{compare_code_point, sexagenary_index};
use sovana_geo_time::{
    BRANCHES_VI, EphemerisTable, NormalizedBirthTemporal, PillarPair, STEMS_VI,
    civil_from_epoch_day, epoch_day_from_civil, floor_mod, format_iso_date,
    get_civil_month_days, js_round,
};
use std::collections::{HashMap, HashSet};

pub const ELEMENTS_VI: [&str; 5] = ["Mộc", "Hỏa", "Thổ", "Kim", "Thủy"];
const PHASE_BY_DIFF: [usize; 5] = [0, 2, 3, 4, 1];
const LH_MAP: [usize; 12] = [0, 0, 1, 2, 3, 4, 5, 5, 4, 3, 2, 1];

#[inline]
pub fn stem_element_index(stem: usize) -> usize {
    stem >> 1
}

#[inline]
pub fn compute_ten_god_index(dm: usize, target: usize) -> usize {
    let diff = floor_mod((target >> 1) as i64 - (dm >> 1) as i64, 5) as usize;
    diff * 2 + if dm % 2 == target % 2 { 0 } else { 1 }
}

fn fmt_tpl(tpl: &str, args: &[&str]) -> String {
    let bytes = tpl.as_bytes();
    let mut out = String::with_capacity(tpl.len() + 32);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' && i + 2 < bytes.len() && bytes[i + 2] == b'}' && bytes[i + 1].is_ascii_digit() {
            let idx = (bytes[i + 1] - b'0') as usize;
            if let Some(rep) = args.get(idx) {
                out.push_str(rep);
            }
            i += 3;
            continue;
        }
        let ch = tpl[i..].chars().next().expect("valid UTF-8");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[inline]
fn tk_of(s: usize, b: usize) -> [usize; 2] {
    [
        floor_mod(b as i64 + 9 - s as i64 + 1, 12) as usize,
        floor_mod(b as i64 + 9 - s as i64 + 2, 12) as usize,
    ]
}

fn ts_of(ax: &BaziAxiomSpec, dm: usize, b: usize) -> String {
    let Some(starts) = &ax.trang_sinh_start_by_stem else {
        return String::new();
    };
    let Some(stages) = &ax.trang_sinh_stages_vi else {
        return String::new();
    };
    let start = starts[floor_mod(dm as i64, 10) as usize] as i64;
    let offset = if dm.is_multiple_of(2) { b as i64 } else { -(b as i64) };
    let idx = floor_mod(start + offset, 12) as usize;
    stages.get(idx).cloned().unwrap_or_default()
}

/// Twelve Life Stages (*Tràng Sinh*) label for a Day Master stem at branch `b`.
pub fn compute_bazi_trang_sinh(ax: &BaziAxiomSpec, dm: usize, b: usize) -> String {
    ts_of(ax, dm, b)
}

#[inline]
fn str_of(v: i64) -> BaziStrengthClass {
    if v >= 5200 {
        BaziStrengthClass::ThanVuong
    } else if v <= 4400 {
        BaziStrengthClass::ThanNhuoc
    } else {
        BaziStrengthClass::CanBang
    }
}

#[inline]
fn tg_of(ax: &BaziAxiomSpec, dm: usize, s: usize) -> String {
    ax.ten_gods_names_vi[compute_ten_god_index(dm, s)].clone()
}

fn mk_hidden(ax: &BaziAxiomSpec, dm: usize, b: usize) -> Vec<BaziHiddenStemIR> {
    let src = &ax.hidden_stems_by_branch[&b.to_string()];
    src.iter()
        .map(|h| BaziHiddenStemIR {
            stem_index: h.stem_index,
            stem_vi: STEMS_VI[h.stem_index].to_string(),
            element_vi: ELEMENTS_VI[h.stem_index >> 1].to_string(),
            weight_bps: h.weight_bps,
            ten_god: tg_of(ax, dm, h.stem_index),
        })
        .collect()
}

fn mk_pil(
    ax: &BaziAxiomSpec,
    dm: usize,
    b_els: &[String],
    position: BaziPillarPosition,
    p: &PillarPair,
) -> BaziPillarDetailIR {
    let s = p.stem_index;
    let b = p.branch_index;
    let na = &ax.nap_am_60[sexagenary_index(s, b)];
    let [tk0, tk1] = tk_of(s, b);
    BaziPillarDetailIR {
        position,
        pillar: p.clone(),
        stem_element_vi: ELEMENTS_VI[s >> 1].to_string(),
        branch_element_vi: b_els[b].clone(),
        stem_ten_god: if position == BaziPillarPosition::Day {
            "Nhật Chủ".to_string()
        } else {
            tg_of(ax, dm, s)
        },
        hidden_stems: mk_hidden(ax, dm, b),
        nap_am_vi: na.nap_am_vi.clone(),
        nap_am_element_vi: na.element_vi.clone(),
        trang_sinh_vi: ts_of(ax, dm, b),
        tuan_khong_branches: [tk0, tk1],
        tuan_khong_vi: [BRANCHES_VI[tk0].to_string(), BRANCHES_VI[tk1].to_string()],
    }
}

fn secs_to_jie(eph: &EphemerisTable, t: &NormalizedBirthTemporal, dir: i8) -> Result<i64, String> {
    let ms = t.true_solar_time.instant_unix_ms;
    let terms = &eph.solar_terms;
    let f0 = eph.first_solar_term_index;
    let start_k: isize = if dir == 1 {
        (t.solar_term.index + 1) as isize
    } else {
        t.solar_term.index as isize
    };
    let mut k = start_k;
    while if dir == 1 {
        k < terms.len() as isize
    } else {
        k >= 0
    } {
        let ku = k as usize;
        if (f0 + ku) % 2 == 1 {
            let diff_ms = if dir == 1 {
                terms[ku] - ms
            } else {
                ms - terms[ku]
            };
            return Ok(diff_ms.div_euclid(1000).max(0));
        }
        k += dir as isize;
    }
    Err(format!("Target Jie out of bounds for {ms}"))
}

fn dv_start_detail(
    t: &NormalizedBirthTemporal,
    secs: i64,
) -> Result<BaziDaiVanStartDetailIR, String> {
    let tm = secs.div_euclid(60);
    let years = tm.div_euclid(4320);
    let mut r = tm - years * 4320;
    let months = r.div_euclid(360);
    r -= months * 360;
    let days = r.div_euclid(12);
    let hours = (r - days * 12) * 2;

    let b = &t.true_solar_time;
    let mut sy = b.year + years as i32;
    let mut sm = b.month;
    let mut sd = b.day;
    if sm == 2 && sd > 28 && !((sy % 4 == 0 && sy % 100 != 0) || sy % 400 == 0) {
        sd = 28;
    }
    let tot_m = (sy as i64) * 12 + (sm as i64 - 1) + months;
    sy = tot_m.div_euclid(12) as i32;
    sm = (tot_m.rem_euclid(12) + 1) as u32;
    sd = sd.min(get_civil_month_days(sy, sm)?);

    let extra_days = ((b.hour as i64) * 3600
        + (b.minute as i64) * 60
        + (b.second as i64)
        + (days * 24 + hours) * 3600)
        .div_euclid(86_400);
    let (cy, cm, cd) = civil_from_epoch_day(epoch_day_from_civil(sy, sm, sd) + extra_days);
    Ok(BaziDaiVanStartDetailIR {
        years,
        months,
        days,
        hours,
        start_solar_iso: format_iso_date(cy, cm, cd),
        start_solar_year: cy,
        nominal_start_age: ((cy - b.year) as i64 + 1).max(1),
    })
}

fn compute_phu_uc(
    dm_e: usize,
    cls: BaziStrengthClass,
    s_arr: &[i64; 5],
    tpls: &HashMap<String, String>,
) -> BaziPhuUcDungThanIR {
    let s_i = dm_e;
    let r_i = (dm_e + 4) % 5;
    let o_i = (dm_e + 1) % 5;
    let w_i = (dm_e + 2) % 5;
    let f_i = (dm_e + 3) % 5;

    let mut th_idx: Vec<usize> = (0..5).filter(|&i| s_arr[i] < 800).collect();
    th_idx.sort_by_key(|&a| s_arr[a]);

    let fav = |m: usize| -> bool {
        match cls {
            BaziStrengthClass::ThanVuong => m == o_i || m == w_i || m == f_i,
            BaziStrengthClass::ThanNhuoc => m == r_i || m == s_i,
            BaziStrengthClass::CanBang => true,
        }
    };

    let mut b_s: Option<usize> = None;
    let mut b_m: Option<usize> = None;
    let mut b_t: Option<usize> = None;
    let mut b_c: i64 = -1;
    for a in 0..5 {
        let b = (a + 2) % 5;
        let m = (a + 1) % 5;
        let c = s_arr[a] + s_arr[b] - s_arr[m];
        if s_arr[a] >= 2000 && s_arr[b] >= 2000 && s_arr[m] < 1200 && fav(m) && c > b_c {
            b_s = Some(a);
            b_m = Some(m);
            b_t = Some(b);
            b_c = c;
        }
    }

    let desc = |mut xs: Vec<usize>| -> Vec<usize> {
        xs.sort_by(|&a, &b| s_arr[b].cmp(&s_arr[a]));
        xs
    };

    let (method, d, h, ks, t_key) = if let (Some(bs), Some(bm), Some(bt)) = (b_s, b_m, b_t) {
        let mth = BaziPhuUcMethod::ThongQuan;
        let d = bm;
        match cls {
            BaziStrengthClass::ThanVuong => {
                let h = [bt, bs, o_i, w_i, f_i]
                    .into_iter()
                    .find(|&i| i != d && i != r_i && i != s_i)
                    .expect("h exists");
                (mth, d, h, vec![r_i, s_i], "thongQuan")
            }
            BaziStrengthClass::ThanNhuoc => {
                let h = [bt, bs, r_i, s_i]
                    .into_iter()
                    .find(|&i| i != d && i != f_i && i != w_i && i != o_i)
                    .expect("h exists");
                let mut ks = desc(vec![f_i, w_i, o_i]);
                ks.truncate(2);
                (mth, d, h, ks, "thongQuan")
            }
            BaziStrengthClass::CanBang => {
                let st = if s_arr[bs] >= s_arr[bt] { bs } else { bt };
                let h = if st == bs { bt } else { bs };
                let rem = desc(
                    (0..5)
                        .filter(|&i| i != d && i != h && i != st)
                        .collect(),
                );
                let ks = if !rem.is_empty() && s_arr[rem[0]] >= 2000 {
                    vec![st, rem[0]]
                } else {
                    vec![st]
                };
                (mth, d, h, ks, "thongQuan")
            }
        }
    } else if cls == BaziStrengthClass::ThanVuong {
        let d = if (s_arr[r_i] >= 2500 && s_arr[o_i] < 1200) || s_arr[o_i] < 800 {
            o_i
        } else {
            desc(vec![o_i, w_i, f_i])[0]
        };
        let h = if d == o_i {
            w_i
        } else if d == w_i {
            o_i
        } else {
            w_i
        };
        (BaziPhuUcMethod::PhuUc, d, h, vec![r_i, s_i], "vuong")
    } else if cls == BaziStrengthClass::ThanNhuoc {
        let d = if s_arr[w_i] >= 2600 && s_arr[s_i] <= s_arr[r_i] {
            s_i
        } else {
            r_i
        };
        let h = if d == r_i { s_i } else { r_i };
        let mut ks = desc(vec![f_i, w_i, o_i]);
        ks.truncate(2);
        (BaziPhuUcMethod::PhuUc, d, h, ks, "nhuoc")
    } else {
        let mut rk = [o_i, w_i, r_i, f_i];
        rk.sort_by_key(|&a| s_arr[a]);
        let d = rk[0];
        let h = rk[1];
        let k0 = desc((0..5).filter(|&i| i != d && i != h).collect())[0];
        (
            BaziPhuUcMethod::CanBangDieuTiet,
            d,
            h,
            vec![k0],
            "canBang",
        )
    };

    let du = ELEMENTS_VI[d];
    let hy = ELEMENTS_VI[h];
    let ky: Vec<String> = ks.iter().map(|&i| ELEMENTS_VI[i].to_string()).collect();
    let ky_joined = ky.join(", ");
    let tpl = tpls.get(t_key).map(String::as_str).unwrap_or("");
    BaziPhuUcDungThanIR {
        method,
        dung_than_element_vi: du.to_string(),
        hy_than_element_vi: hy.to_string(),
        ky_than_elements_vi: ky,
        thieu_hanh_elements_vi: th_idx
            .into_iter()
            .map(|i| ELEMENTS_VI[i].to_string())
            .collect(),
        summary_vi: fmt_tpl(tpl, &[du, hy, &ky_joined]),
    }
}

#[inline]
fn th_grp(b: usize) -> usize {
    [1, 2, 0, 3][b % 4]
}

fn compute_than_sat(
    fps: &[BaziPillarDetailIR; 4],
    dm: usize,
    yb: usize,
    mb: usize,
    db: usize,
    ax: &BaziAxiomSpec,
) -> Vec<BaziThanSatEntryIR> {
    let Some(cat) = &ax.than_sat_catalog else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut bm: u32 = 0;
    for p in fps {
        bm |= 1u32 << p.pillar.branch_index;
    }

    let add = |out: &mut Vec<BaziThanSatEntryIR>,
               name_vi: &str,
               t0: i64,
               t1: i64,
               category: ThanSatCategory,
               meaning_vi: &str| {
        let mask = (1u32 << t0) | if t1 >= 0 { 1u32 << t1 } else { 0 };
        if (bm & mask) == 0 {
            return;
        }
        let mut pos = Vec::new();
        let mut br_vi = Vec::new();
        for p in fps {
            let b = p.pillar.branch_index as i64;
            if b == t0 || b == t1 {
                pos.push(p.position);
                if !br_vi.contains(&p.pillar.branch_vi) {
                    br_vi.push(p.pillar.branch_vi.clone());
                }
            }
        }
        out.push(BaziThanSatEntryIR {
            name_vi: name_vi.to_string(),
            pillar_positions: pos,
            branches_vi: br_vi,
            category,
            meaning_vi: meaning_vi.to_string(),
        });
    };

    let dp = &fps[2];
    if cat.khoi_cuong_labels.contains(&dp.pillar.label_vi) {
        out.push(BaziThanSatEntryIR {
            name_vi: "Khôi Cương".to_string(),
            pillar_positions: vec![BaziPillarPosition::Day],
            branches_vi: vec![dp.pillar.branch_vi.clone()],
            category: ThanSatCategory::Trung,
            meaning_vi: cat.khoi_cuong_meaning_vi.clone(),
        });
    }

    for (i, (nm, ctg, rows, mng)) in cat.by_stem.iter().enumerate() {
        let r = &rows[dm];
        let t0 = r[0] as i64;
        let t1 = r.get(1).map(|&v| v as i64).unwrap_or(-1);
        add(&mut out, nm, t0, t1, *ctg, mng);
        if i == 6 {
            add(
                &mut out,
                "Thiên Y",
                floor_mod(mb as i64 - 1, 12),
                -1,
                ThanSatCategory::Cat,
                &cat.thien_y_meaning_vi,
            );
        }
    }

    let yg = th_grp(yb);
    let dg = th_grp(db);
    for (nm, ctg, row, mng) in &cat.by_tam_hop {
        add(
            &mut out,
            nm,
            row[yg] as i64,
            row[dg] as i64,
            *ctg,
            mng,
        );
    }

    out
}

#[derive(Clone, Copy)]
struct Slot<'a> {
    pos: &'a str,
    stem: usize,
    branch: usize,
}

fn detect_inter(
    slots: &[Slot<'_>],
    mb: usize,
    ax: &BaziAxiomSpec,
    focus: Option<&str>,
) -> BaziInteractionsIR {
    let Some(ic) = &ax.interactions_catalog else {
        return BaziInteractionsIR {
            stem_interactions: Vec::new(),
            branch_interactions: Vec::new(),
            summary_tags: Vec::new(),
        };
    };
    let b_els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);
    let mut s_cnt = [0usize; 10];
    let mut br_mask: u32 = 0;
    for s in slots {
        s_cnt[s.stem] += 1;
        br_mask |= 1u32 << s.branch;
    }

    let mut stem_interactions = Vec::new();
    let mut branch_interactions = Vec::new();
    let mut th_mask: u32 = 0;

    let mut tri = |b0: usize,
                   b1: usize,
                   b2: usize,
                   el: &str,
                   kind: BaziBranchInteractionKind,
                   subtype: Option<&str>,
                   el_idx: isize| {
        let m = (1u32 << b0) | (1u32 << b1) | (1u32 << b2);
        if (br_mask & m) != m {
            return;
        }
        let f0 = slots.iter().find(|s| s.branch == b0).expect("f0");
        let f1 = slots.iter().find(|s| s.branch == b1).expect("f1");
        let f2 = slots.iter().find(|s| s.branch == b2).expect("f2");
        if let Some(foc) = focus {
            if f0.pos != foc && f1.pos != foc && f2.pos != foc {
                return;
            }
        }
        if kind == BaziBranchInteractionKind::TamHop && el_idx >= 0 {
            th_mask |= 1u32 << (el_idx as u32);
        }
        let hoa = if mb == b0 || mb == b1 || mb == b2 || b_els[mb] == el {
            BaziHoaStatus::HopHoa
        } else {
            BaziHoaStatus::HopBan
        };
        branch_interactions.push(BaziBranchInteractionIR {
            kind,
            positions: vec![f0.pos.to_string(), f1.pos.to_string(), f2.pos.to_string()],
            branches_vi: vec![
                BRANCHES_VI[b0].to_string(),
                BRANCHES_VI[b1].to_string(),
                BRANCHES_VI[b2].to_string(),
            ],
            result_element_vi: Some(el.to_string()),
            alt_element_vi: None,
            hoa_status: Some(hoa),
            subtype: subtype.map(str::to_string),
            overridden_by_luc_hop: false,
        });
    };

    for (ti, (b0, b1, b2, el)) in ic.tam_hop.iter().enumerate().take(4) {
        tri(*b0, *b1, *b2, el, BaziBranchInteractionKind::TamHop, None, ti as isize);
    }
    for (b0, b1, b2, el, sub) in &ic.tam_hoi {
        tri(
            *b0,
            *b1,
            *b2,
            el,
            BaziBranchInteractionKind::TamHoi,
            Some(sub.as_str()),
            -1,
        );
    }

    let m_el = &b_els[mb];
    let mut tag_set: HashSet<String> = branch_interactions
        .iter()
        .map(|bi| bi.kind.as_str().to_string())
        .collect();

    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            let a = &slots[i];
            let b = &slots[j];
            if let Some(foc) = focus {
                if a.pos != foc && b.pos != foc {
                    continue;
                }
            }
            let is_adjacent = focus.is_some() || j == i + 1;
            let pos = vec![a.pos.to_string(), b.pos.to_string()];
            let s1 = a.stem;
            let s2 = b.stem;
            let b1 = a.branch;
            let b2 = b.branch;
            let br = vec![BRANCHES_VI[b1].to_string(), BRANCHES_VI[b2].to_string()];

            if s1.abs_diff(s2) == 5 {
                let h = &ic.ngu_hop[s1.min(s2)];
                tag_set.insert("NGU_HOP".to_string());
                let hoa_status = if s_cnt[h.0] + s_cnt[h.1] >= 3 {
                    BaziHoaStatus::TranhHop
                } else if is_adjacent && h.4.contains(&mb) {
                    BaziHoaStatus::HopHoa
                } else {
                    BaziHoaStatus::HopBan
                };
                stem_interactions.push(BaziStemInteractionIR {
                    kind: BaziStemInteractionKind::NguHop,
                    positions: pos.clone(),
                    stems_vi: [STEMS_VI[s1].to_string(), STEMS_VI[s2].to_string()],
                    classical_name_vi: h.3.clone(),
                    result_element_vi: Some(h.2.clone()),
                    hoa_status: Some(hoa_status),
                    is_adjacent,
                });
            } else if s1.abs_diff(s2) == 6 {
                tag_set.insert("THIEN_CAN_XUNG".to_string());
                stem_interactions.push(BaziStemInteractionIR {
                    kind: BaziStemInteractionKind::ThienCanXung,
                    positions: pos.clone(),
                    stems_vi: [STEMS_VI[s1].to_string(), STEMS_VI[s2].to_string()],
                    classical_name_vi: "Thiên Can Tương Xung".to_string(),
                    result_element_vi: None,
                    hoa_status: None,
                    is_adjacent,
                });
            }

            let mut push_b = |kind: BaziBranchInteractionKind,
                              res: Option<String>,
                              alt: Option<String>,
                              hoa: Option<BaziHoaStatus>,
                              sub: Option<String>,
                              over: bool| {
                tag_set.insert(kind.as_str().to_string());
                branch_interactions.push(BaziBranchInteractionIR {
                    kind,
                    positions: pos.clone(),
                    branches_vi: br.clone(),
                    result_element_vi: res,
                    alt_element_vi: alt,
                    hoa_status: hoa,
                    subtype: sub,
                    overridden_by_luc_hop: over,
                });
            };

            if (b1 + b2) % 12 == 1 {
                let lh = &ic.luc_hop[LH_MAP[b1]];
                let hoa = if m_el == &lh.2 || lh.3.as_ref().is_some_and(|ae| m_el == ae) {
                    BaziHoaStatus::HopHoa
                } else {
                    BaziHoaStatus::HopBan
                };
                push_b(
                    BaziBranchInteractionKind::LucHop,
                    Some(lh.2.clone()),
                    lh.3.clone(),
                    Some(hoa),
                    None,
                    false,
                );
            }
            if (b1 + 6) % 12 == b2 {
                let sub = ic.luc_xung_subs.as_ref().map(|v| v[b1 % 3].clone());
                push_b(BaziBranchInteractionKind::LucXung, None, None, None, sub, false);
            }
            if b1 != b2 && (b1 & 3) == (b2 & 3) {
                let th_i = (4 - (b1 & 3)) & 3;
                let th = &ic.tam_hop[th_i];
                let has_b = |x: usize| b1 == x || b2 == x;
                if (th_mask & (1u32 << th_i)) == 0 {
                    let sub_idx = if has_b(th.0) && has_b(th.1) {
                        0
                    } else if has_b(th.1) {
                        1
                    } else {
                        2
                    };
                    let sub = ic.ban_tam_hop_subs.as_ref().map(|v| v[sub_idx].clone());
                    push_b(
                        BaziBranchInteractionKind::BanTamHop,
                        Some(th.3.clone()),
                        None,
                        None,
                        sub,
                        false,
                    );
                }
            }

            let hinh = if b1 == b2 {
                if matches!(b1, 4 | 6 | 9 | 11) {
                    Some("TU_HINH")
                } else {
                    None
                }
            } else if b1 + b2 == 3 && (b1 == 0 || b2 == 0) {
                Some("VO_LE")
            } else if b1 % 3 == 2 && b2 % 3 == 2 && b1 != 11 && b2 != 11 {
                Some("VO_AN")
            } else if b1 % 3 == 1 && b2 % 3 == 1 && b1 != 4 && b2 != 4 {
                Some("THI_THE")
            } else {
                None
            };
            if let Some(h_sub) = hinh {
                push_b(
                    BaziBranchInteractionKind::TamHinh,
                    None,
                    None,
                    None,
                    Some(h_sub.to_string()),
                    false,
                );
            }
            if (b1 + b2) % 12 == 7 {
                push_b(BaziBranchInteractionKind::LucHai, None, None, None, None, false);
            }
            if b2 == (b1 + if !b1.is_multiple_of(2) { 3 } else { 9 }) % 12 {
                push_b(
                    BaziBranchInteractionKind::TuongPha,
                    None,
                    None,
                    None,
                    None,
                    (b1 + b2) % 12 == 1,
                );
            }
        }
    }

    let mut summary_tags: Vec<String> = tag_set.into_iter().collect();
    summary_tags.sort_by(|a, b| compare_code_point(a, b));
    BaziInteractionsIR {
        stem_interactions,
        branch_interactions,
        summary_tags,
    }
}

/// Compile a full Four Pillars (*Bát Tự*) chart matching TS `castBaziChart`.
pub fn cast_bazi_chart(
    eph: &EphemerisTable,
    ax: &BaziAxiomSpec,
    temporal: &NormalizedBirthTemporal,
    gender: Gender,
    target_year: Option<i32>,
) -> Result<BaziChartIR, String> {
    if let Some(ty) = target_year {
        if !(1900..=2100).contains(&ty) {
            return Err(format!("Invalid targetYear: {ty}"));
        }
    }
    let b_els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);
    let ps = &temporal.pillars;
    let dm_stem = ps.day_pillar.stem_index;
    let dm_e = dm_stem >> 1;
    let dm_el_vi = ELEMENTS_VI[dm_e];
    let m_br = ps.bazi_month_pillar.branch_index;
    let direction: i8 =
        if ps.bazi_year_pillar.stem_index.is_multiple_of(2) == (gender == Gender::Male) {
            1
        } else {
            -1
        };

    let year_pillar = mk_pil(ax, dm_stem, b_els, BaziPillarPosition::Year, &ps.bazi_year_pillar);
    let month_pillar = mk_pil(
        ax,
        dm_stem,
        b_els,
        BaziPillarPosition::Month,
        &ps.bazi_month_pillar,
    );
    let day_pillar = mk_pil(ax, dm_stem, b_els, BaziPillarPosition::Day, &ps.day_pillar);
    let hour_pillar = mk_pil(ax, dm_stem, b_els, BaziPillarPosition::Hour, &ps.hour_pillar);
    let fps = [year_pillar, month_pillar, day_pillar, hour_pillar];

    let r_i = (dm_e + 4) % 5;
    let o_i = (dm_e + 1) % 5;
    let w_i = (dm_e + 2) % 5;
    let f_i = (dm_e + 3) % 5;

    let pos_name = |pos: BaziPillarPosition| -> &'static str {
        match pos {
            BaziPillarPosition::Year => "year",
            BaziPillarPosition::Month => "month",
            BaziPillarPosition::Day => "day",
            BaziPillarPosition::Hour => "hour",
        }
    };
    let n_slots: Vec<Slot<'_>> = fps
        .iter()
        .map(|p| Slot {
            pos: pos_name(p.position),
            stem: p.pillar.stem_index,
            branch: p.pillar.branch_index,
        })
        .collect();
    let interactions = detect_inter(&n_slots, m_br, ax, None);

    // Pre-scan unbroken hostile Tam Hợp / Tam Hội branch absorption (Hợp Cục Hóa Sát/Tài/Thương)
    let is_sup = |el: Option<&str>| -> bool { el == Some(dm_el_vi) || el == Some(ELEMENTS_VI[r_i]) };
    let mut all_xung_pos: HashSet<String> = HashSet::new();
    for bi in &interactions.branch_interactions {
        if bi.kind == BaziBranchInteractionKind::LucXung {
            for p in &bi.positions {
                all_xung_pos.insert(p.clone());
            }
        }
    }
    let mut unbroken_hostile_branches: HashMap<usize, usize> = HashMap::new();
    for bi in &interactions.branch_interactions {
        if matches!(
            bi.kind,
            BaziBranchInteractionKind::TamHoi | BaziBranchInteractionKind::TamHop
        ) && !is_sup(bi.result_element_vi.as_deref())
            && !bi.positions.iter().any(|p| all_xung_pos.contains(p))
        {
            if let Some(res_el) = bi
                .result_element_vi
                .as_deref()
                .and_then(|e| ELEMENTS_VI.iter().position(|&x| x == e))
            {
                for b_vi in &bi.branches_vi {
                    if let Some(b_idx) = BRANCHES_VI.iter().position(|&x| x == b_vi) {
                        unbroken_hostile_branches.insert(b_idx, res_el);
                    }
                }
            }
        }
    }
    let has_unabsorbed_strong_branch_root = fps.iter().any(|p| {
        !unbroken_hostile_branches.contains_key(&p.pillar.branch_index)
            && p.hidden_stems
                .iter()
                .any(|h| ((h.stem_index >> 1) == dm_e || (h.stem_index >> 1) == r_i) && h.weight_bps >= 600)
    });
    let apply_hostile_frame_transfer =
        unbroken_hostile_branches.contains_key(&m_br) && !has_unabsorbed_strong_branch_root;

    let mut raw_e = [0i64; 5];
    let mut has_el_root = [false; 5];
    let mut has_el_main = [false; 5];
    for p in &fps {
        for h in &p.hidden_stems {
            if h.weight_bps >= 300 {
                has_el_root[h.stem_index >> 1] = true;
            }
            if h.weight_bps >= 600 {
                has_el_main[h.stem_index >> 1] = true;
            }
        }
    }
    for p in &fps {
        let se = p.pillar.stem_index >> 1;
        let child_e = (se + 1) % 5;
        let stem_w = if has_el_root[se] || has_el_main[child_e] {
            1_000_000
        } else {
            let mult = ax.seasonal_multiplier_bps[ELEMENTS_VI[se]][m_br];
            if mult <= 650 {
                mult * 500
            } else if mult < 1000 {
                mult * 1000
            } else {
                1_000_000
            }
        };
        raw_e[se] += stem_w;
        let absorbed_target = if apply_hostile_frame_transfer {
            unbroken_hostile_branches.get(&p.pillar.branch_index).copied()
        } else {
            None
        };
        for h in &p.hidden_stems {
            let he = h.stem_index >> 1;
            let w = h.weight_bps * ax.seasonal_multiplier_bps[ELEMENTS_VI[he]][m_br];
            if let Some(target_e) = absorbed_target {
                if he == dm_e || he == r_i {
                    let transferred = (w * 3) / 4;
                    raw_e[he] += w - transferred;
                    raw_e[target_e] += transferred;
                    continue;
                }
            }
            raw_e[he] += w;
        }
    }
    let tot: i64 = raw_e.iter().sum();

    let day_master_score_bps = js_round(((raw_e[dm_e] + raw_e[r_i]) * 10_000) as f64 / tot as f64);
    let mut s_arr = [0i64; 5];
    let mut element_scores_bps = HashMap::with_capacity(5);
    for i in 0..5 {
        let v = js_round((raw_e[i] * 10_000) as f64 / tot as f64);
        s_arr[i] = v;
        element_scores_bps.insert(ELEMENTS_VI[i].to_string(), v);
    }

    let seconds_to_target_jie = secs_to_jie(eph, temporal, direction)?;
    let dai_van_start_age_months = seconds_to_target_jie.div_euclid(21_600);
    let dai_van_start_detail = dv_start_detail(temporal, seconds_to_target_jie)?;
    let dai_van_start_age_years = dai_van_start_detail.nominal_start_age;

    let mut dai_van = Vec::with_capacity(10);
    for idx in 0..10usize {
        let k = idx + 1;
        let step = (direction as i64) * (k as i64);
        let p = PillarPair::new(
            ps.bazi_month_pillar.stem_index as i64 + step,
            m_br as i64 + step,
        );
        let sa = dai_van_start_age_years + (idx as i64) * 10;
        let sy = dai_van_start_detail.start_solar_year + (idx as i32) * 10;
        let [tk0, tk1] = tk_of(p.stem_index, p.branch_index);
        dai_van.push(BaziDaiVanIR {
            index: k,
            stem_ten_god: tg_of(ax, dm_stem, p.stem_index),
            nap_am_vi: ax.nap_am_60[sexagenary_index(p.stem_index, p.branch_index)]
                .nap_am_vi
                .clone(),
            element_vi: ELEMENTS_VI[p.stem_index >> 1].to_string(),
            truong_sinh_vi: ts_of(ax, dm_stem, p.branch_index),
            tuan_khong_branches: [tk0, tk1],
            tuan_khong_vi: [BRANCHES_VI[tk0].to_string(), BRANCHES_VI[tk1].to_string()],
            pillar: p,
            start_age: sa,
            end_age: sa + 9,
            start_year: sy,
            end_year: sy + 9,
        });
    }

    let raw_dh = &ax.cung_thong_bao_giam_dieu_hau[&dm_stem.to_string()][&m_br.to_string()];
    let dieu_hau = BaziDieuHauIR {
        primary_god_stem_indices: raw_dh.primary_god_stem_indices.clone(),
        primary_god_stems_vi: raw_dh
            .primary_god_stem_indices
            .iter()
            .map(|&i| STEMS_VI[i].to_string())
            .collect(),
        summary_vi: raw_dh.summary_vi.clone(),
    };
    let tai_yuan = PillarPair::new(
        ps.bazi_month_pillar.stem_index as i64 + 1,
        m_br as i64 + 3,
    );
    let mg_sum = (floor_mod(m_br as i64 - 2, 12) + 1)
        + (floor_mod(ps.hour_pillar.branch_index as i64 - 2, 12) + 1);
    let mg_off = if mg_sum >= 14 { 26 } else { 14 } - mg_sum;
    let ming_gong = PillarPair::new(
        (ps.bazi_year_pillar.stem_index as i64 + 1) * 2 + mg_off - 1,
        mg_off + 1,
    );
    let than_sat = compute_than_sat(
        &fps,
        dm_stem,
        ps.bazi_year_pillar.branch_index,
        m_br,
        ps.day_pillar.branch_index,
        ax,
    );

    // 1. Đắc Lệnh: seasonal main element + Tứ Mộ (Sửu/Thìn/Mùi/Tuất) dư khí / tiến khí
    let m_ei = ELEMENTS_VI
        .iter()
        .position(|&e| e == b_els[m_br])
        .unwrap_or(0);
    let phase_idx = PHASE_BY_DIFF[floor_mod(m_ei as i64 - dm_e as i64, 5) as usize];
    let is_tu_mo_month = matches!(m_br, 1 | 4 | 7 | 10);
    let tu_mo_dm_du_khi = is_tu_mo_month
        && fps[1]
            .hidden_stems
            .iter()
            .any(|h| (h.stem_index >> 1) == dm_e && h.weight_bps >= 300);
    let tu_mo_resource_du_khi = is_tu_mo_month
        && fps[1]
            .hidden_stems
            .iter()
            .any(|h| (h.stem_index >> 1) == r_i && h.weight_bps >= 300)
        && ax.seasonal_multiplier_bps[dm_el_vi][m_br] >= 800;
    let dac_lenh = phase_idx <= 1 || tu_mo_dm_du_khi || tu_mo_resource_du_khi;
    let month_phase_vi = if phase_idx <= 1 {
        ax.month_phase_by_diff
            .as_ref()
            .and_then(|v| v.get(phase_idx).cloned())
            .unwrap_or_default()
    } else if tu_mo_dm_du_khi {
        "Tướng (Dư Khí Tứ Mộ)".to_string()
    } else if tu_mo_resource_du_khi {
        "Tướng (Tiến Khí Tứ Mộ)".to_string()
    } else {
        ax.month_phase_by_diff
            .as_ref()
            .and_then(|v| v.get(phase_idx).cloned())
            .unwrap_or_default()
    };

    // 2. Đắc Địa & Đắc Thế: DM roots, Ấn (resource) main-qi roots, Day Branch seat & Tứ Mộ khố
    let stg = ax.trang_sinh_stages_vi.as_deref().unwrap_or(&[]);
    let stg_ts = stg.first().map(String::as_str).unwrap_or("");
    let stg_lq = stg.get(3).map(String::as_str).unwrap_or("");
    let stg_dv = stg.get(4).map(String::as_str).unwrap_or("");
    let mut rooted_positions = Vec::new();
    let mut strong_root_positions = Vec::new();
    let mut strong_root_count = 0usize;
    let mut day_seat_strong = false;
    let mut exp_sup = 0usize;
    for (i, p) in fps.iter().enumerate() {
        let pe = p.pillar.stem_index >> 1;
        if i != 2 && (pe == dm_e || pe == r_i) {
            exp_sup += 1;
        }
        let has_dm_main = p
            .hidden_stems
            .iter()
            .any(|h| (h.stem_index >> 1) == dm_e && h.weight_bps >= 600);
        let has_dm_mid = p
            .hidden_stems
            .iter()
            .any(|h| (h.stem_index >> 1) == dm_e && h.weight_bps >= 300);
        let has_res_main = p
            .hidden_stems
            .iter()
            .any(|h| (h.stem_index >> 1) == r_i && h.weight_bps >= 600);
        let has_day_kho = i == 2
            && matches!(p.pillar.branch_index, 1 | 4 | 7 | 10)
            && p.hidden_stems
                .iter()
                .any(|h| (h.stem_index >> 1) == dm_e && h.weight_bps >= 100);
        let is_strong_stage = p.trang_sinh_vi == stg_lq || p.trang_sinh_vi == stg_dv;
        // Only Yang Tràng Sinh (Dần/Tỵ/Thân/Hợi) holds physical qi; Yin Tràng Sinh (Ngọ/Dậu/Tý/Mão) is conceptual.
        let is_any_root_stage =
            (dm_stem.is_multiple_of(2) && p.trang_sinh_vi == stg_ts) || is_strong_stage;

        if has_dm_main || has_res_main || is_strong_stage {
            strong_root_count += 1;
            strong_root_positions.push(pos_name(p.position).to_string());
            if i == 2 && (has_dm_main || has_res_main) {
                day_seat_strong = true;
            }
        }
        if has_dm_mid || has_res_main || is_any_root_stage || has_day_kho {
            rooted_positions.push(pos_name(p.position).to_string());
        }
    }
    let dac_dia = !rooted_positions.is_empty();
    let support_score_bps = s_arr[dm_e] + s_arr[r_i];
    let sc_out = s_arr[o_i];
    let sc_wlt = s_arr[w_i];
    let sc_off = s_arr[f_i];
    let tiet_hao_khac_score_bps = sc_out + sc_wlt + sc_off;
    let dac_tro = exp_sup >= 1 || support_score_bps >= 4500;

    // 3. Hợp Hóa & Structural Adjustments (widened clamp ±2500 bps)
    let mut adj: i64 = 0;
    let mut has_dm_tam_hop_or_hoi = false;
    let mut hostile_absorbed_pos: HashSet<String> = HashSet::new();
    let mut clashed_pos: HashSet<String> = HashSet::new();
    let mut day_bound_by_month_luc_hop = false;
    for bi in &interactions.branch_interactions {
        if bi.kind == BaziBranchInteractionKind::LucHop
            && bi.hoa_status == Some(BaziHoaStatus::HopBan)
            && bi.positions.iter().any(|p| p == "month")
            && bi.positions.iter().any(|p| p == "day")
            && !is_sup(bi.result_element_vi.as_deref())
            && !is_sup(bi.alt_element_vi.as_deref())
        {
            day_bound_by_month_luc_hop = true;
        }
    }
    for si in &interactions.stem_interactions {
        if si.hoa_status == Some(BaziHoaStatus::HopHoa) {
            adj += if is_sup(si.result_element_vi.as_deref()) {
                450
            } else {
                -350
            };
        }
    }
    let mut seen_ban_tam_hop: HashSet<String> = HashSet::new();
    let mut seen_luc_hop: HashSet<String> = HashSet::new();
    let mut seen_luc_xung: HashSet<String> = HashSet::new();
    for bi in &interactions.branch_interactions {
        match bi.kind {
            BaziBranchInteractionKind::TamHoi => {
                let is_hoa = bi.hoa_status == Some(BaziHoaStatus::HopHoa);
                let broken_by_xung = bi.positions.iter().any(|p| all_xung_pos.contains(p));
                if is_sup(bi.result_element_vi.as_deref()) {
                    has_dm_tam_hop_or_hoi = true;
                    adj += if broken_by_xung {
                        if is_hoa { 750 } else { 550 }
                    } else if is_hoa {
                        1500
                    } else {
                        1100
                    };
                } else {
                    for p in &bi.positions {
                        hostile_absorbed_pos.insert(p.clone());
                    }
                    adj += if broken_by_xung {
                        if is_hoa { -600 } else { -425 }
                    } else if is_hoa {
                        -1200
                    } else {
                        -850
                    };
                }
            }
            BaziBranchInteractionKind::TamHop => {
                let is_hoa = bi.hoa_status == Some(BaziHoaStatus::HopHoa);
                let broken_by_xung = bi.positions.iter().any(|p| all_xung_pos.contains(p));
                if is_sup(bi.result_element_vi.as_deref()) {
                    has_dm_tam_hop_or_hoi = true;
                    adj += if broken_by_xung {
                        if is_hoa { 600 } else { 450 }
                    } else if is_hoa {
                        1200
                    } else {
                        900
                    };
                } else {
                    for p in &bi.positions {
                        hostile_absorbed_pos.insert(p.clone());
                    }
                    adj += if broken_by_xung {
                        if is_hoa { -320 } else { -230 }
                    } else if is_hoa {
                        -950
                    } else {
                        -700
                    };
                }
            }
            BaziBranchInteractionKind::BanTamHop => {
                let key = format!(
                    "{}:{}",
                    bi.result_element_vi.as_deref().unwrap_or(""),
                    bi.subtype.as_deref().unwrap_or("")
                );
                if !seen_ban_tam_hop.insert(key) {
                    continue;
                }
                let sub = bi.subtype.as_deref();
                if sub == Some("SINH_VUONG") {
                    adj += if is_sup(bi.result_element_vi.as_deref()) {
                        450
                    } else {
                        -350
                    };
                } else if sub == Some("VUONG_MO") {
                    adj += if is_sup(bi.result_element_vi.as_deref()) {
                        350
                    } else {
                        -250
                    };
                }
            }
            BaziBranchInteractionKind::LucHop if bi.hoa_status == Some(BaziHoaStatus::HopHoa) => {
                let mut pair = bi.branches_vi.clone();
                pair.sort();
                let key = pair.join("-");
                if !seen_luc_hop.insert(key) {
                    continue;
                }
                let supports = is_sup(bi.result_element_vi.as_deref())
                    || is_sup(bi.alt_element_vi.as_deref());
                adj += if supports { 550 } else { -400 };
            }
            BaziBranchInteractionKind::LucXung
                if bi.positions.iter().any(|p| rooted_positions.contains(p)) =>
            {
                let mut pair = bi.branches_vi.clone();
                pair.sort();
                let key = pair.join("-");
                if !seen_luc_xung.insert(key) {
                    continue;
                }
                let is_earth_tu_mo_xung = bi
                    .branches_vi
                    .iter()
                    .all(|b| matches!(b.as_str(), "Sửu" | "Thìn" | "Mùi" | "Tuất"));
                if dm_e == 2 && is_earth_tu_mo_xung {
                    // Tứ Mộ Earth clash (Thìn-Tuất / Sửu-Mùi) stimulates Earth DM (Thổ xung tắc vượng)
                    adj += 250;
                } else {
                    for p in &bi.positions {
                        clashed_pos.insert(p.clone());
                    }
                    adj -= if strong_root_count >= 2 && rooted_positions.len() >= 2 {
                        100
                    } else {
                        200
                    };
                }
            }
            _ => {}
        }
    }
    if apply_hostile_frame_transfer {
        // Month branch and all strong roots are captured by unbroken hostile Tam Hợp / Tam Hội
        adj -= 650;
    }
    if tu_mo_dm_du_khi && phase_idx > 1 {
        adj += 300;
    }
    let all_dm_stems = fps.iter().all(|p| (p.pillar.stem_index >> 1) == dm_e);
    let hour_is_quy_loc = fps[3].trang_sinh_vi == stg_lq || fps[3].trang_sinh_vi == stg_dv;
    if !dac_lenh {
        if day_seat_strong {
            if day_bound_by_month_luc_hop {
                // Hostile Lục Hợp (Hợp Phược) with Month binds the Day seat root
                adj -= 250;
            } else {
                adj += 350;
            }
        }
        if day_master_score_bps < 5000 {
            if strong_root_count >= 2 && rooted_positions.len() >= 3 && sc_off <= 500 && hour_is_quy_loc {
                // Thời Quy Lộc + 3 rooted branches + zero/minimal Officer-Killings attacking the root
                adj += 1350;
            } else if strong_root_count >= 2 && (exp_sup >= 1 || rooted_positions.len() >= 3) {
                adj += 500;
            } else if rooted_positions.len() >= 2 && exp_sup >= 2 {
                adj += 400;
            }
        }
        // Tỷ Kiên Lâm Lập (all 4 stems same element as DM, e.g. 4x Nhâm Dần) when Month is Thực Thương
        if all_dm_stems && m_ei == o_i {
            adj += 1100;
        }
    }
    // Classical equilibrium calibration:
    // (a) Thân–Địch Lưỡng Đình: moderately strong DM (5300..=6550) facing a single strong opposing pillar
    //     (>= 3000 bps, or strong Officer/Killings >= 2500 with total opposing >= 4000)
    // (b) Đắc Lệnh Hữu Căn Kháng Tiết: in-command DM with >= 2 roots resists falling into pure Thân Nhược
    let pre_eq_eff = (day_master_score_bps + adj.clamp(-2500, 2500)).clamp(0, 10_000);
    let max_opp = sc_out.max(sc_wlt).max(sc_off);
    let luong_dinh_opp =
        max_opp >= 3000 || (dac_lenh && sc_off >= 2500 && tiet_hao_khac_score_bps >= 4000);
    if !all_dm_stems
        && !(has_dm_tam_hop_or_hoi && !dac_lenh)
        && rooted_positions.len() < 4
        && (5300..=6550).contains(&pre_eq_eff)
        && luong_dinh_opp
    {
        adj -= if pre_eq_eff >= 6000 { 1000 } else { 700 };
    } else if dac_lenh
        && rooted_positions.len() >= 2
        && (3700..=4400).contains(&pre_eq_eff)
        && sc_out < 5500
    {
        adj += 550;
    } else if dac_lenh
        && day_master_score_bps >= 4500
        && (3900..=4400).contains(&pre_eq_eff)
    {
        adj += 400;
    } else if !dac_lenh
        && day_seat_strong
        && strong_root_count >= 2
        && s_arr[dm_e] >= 3500
        && (4000..=4400).contains(&pre_eq_eff)
    {
        adj += 300;
    }
    adj = adj.clamp(-2500, 2500);
    let eff_bps = (day_master_score_bps + adj).clamp(0, 10_000);
    let effective_strength_class = str_of(eff_bps);

    let strong_unabsorbed_roots = strong_root_positions
        .iter()
        .filter(|p| !hostile_absorbed_pos.contains(*p) && !clashed_pos.contains(*p))
        .count();
    let month_root_clashed = clashed_pos.contains("month");

    let mut sp = BaziSpecialPattern::None;
    if eff_bps <= 3400
        && (m_ei != dm_e || hostile_absorbed_pos.contains("month"))
        && sc_out >= sc_wlt
        && sc_out >= sc_off
        && sc_out >= 3500
        && (sc_out + sc_wlt) >= 5800
        && sc_off <= 1200
        && (!dac_lenh || is_tu_mo_month || sc_out >= 5000)
    {
        sp = BaziSpecialPattern::TongNhi;
    } else if (!dac_lenh || month_root_clashed)
        && eff_bps <= 3600
        && (strong_unabsorbed_roots == 0
            || (eff_bps <= 2700 && sc_off >= 5000 && s_arr[r_i] <= 300)
            || (eff_bps <= 2500
                && sc_wlt >= 4500
                && (sc_wlt + sc_out) >= 7000
                && s_arr[r_i] <= 400))
    {
        if sc_off >= sc_wlt
            && sc_off >= sc_out
            && (sc_off >= 3000
                || (sc_off + sc_wlt >= 5500 && sc_off >= 2400)
                || (sc_off >= 2400 && tiet_hao_khac_score_bps >= 6500))
        {
            sp = BaziSpecialPattern::TongSat;
        } else if (sc_wlt >= sc_off && sc_wlt >= sc_out && sc_wlt >= 3000)
            || (sc_wlt + sc_out >= 5800 && sc_wlt >= 2500 && sc_off > 1200)
        {
            sp = BaziSpecialPattern::TongTai;
        }
    } else if eff_bps >= 8500 && sc_off <= 550 {
        sp = BaziSpecialPattern::TongVuong;
    } else if (dac_lenh || has_dm_tam_hop_or_hoi)
        && ((eff_bps >= 7400 && sc_off <= 900)
            || (has_dm_tam_hop_or_hoi && eff_bps >= 8500 && sc_off <= 1500)
            || (eff_bps >= 6400
                && (eff_bps + sc_out) >= 9200
                && sc_off <= 400
                && rooted_positions.len() >= 3)
            || (dm_e == 2 && eff_bps >= 6400 && sc_off <= 300 && rooted_positions.len() == 4))
    {
        sp = BaziSpecialPattern::ChuyenVuong;
    }

    let sp_key = match sp {
        BaziSpecialPattern::None => "NONE",
        BaziSpecialPattern::TongTai => "TONG_TAI",
        BaziSpecialPattern::TongSat => "TONG_SAT",
        BaziSpecialPattern::TongNhi => "TONG_NHI",
        BaziSpecialPattern::TongVuong => "TONG_VUONG",
        BaziSpecialPattern::ChuyenVuong => "CHUYEN_VUONG",
    };
    let sp_label = ax
        .special_pattern_labels_vi
        .as_ref()
        .and_then(|m| m.get(sp_key).cloned())
        .unwrap_or_else(|| sp_key.to_string());

    let strength_breakdown = BaziStrengthBreakdownIR {
        dac_lenh,
        month_phase_vi,
        dac_dia,
        rooted_positions,
        dac_tro,
        support_score_bps,
        tiet_hao_khac_score_bps,
        interaction_adjustment_bps: adj,
        effective_day_master_score_bps: eff_bps,
        effective_strength_class,
        special_pattern: sp,
        special_pattern_label_vi: sp_label,
    };

    let strength_class = effective_strength_class;
    let phu_uc_dung_than = compute_phu_uc(
        dm_e,
        strength_class,
        &s_arr,
        ax.phu_uc_templates_vi.as_ref().unwrap_or(&HashMap::new()),
    );

    let mut dh_el_vis: Vec<String> = Vec::new();
    for &i in &dieu_hau.primary_god_stem_indices {
        let el = ELEMENTS_VI[i >> 1].to_string();
        if !dh_el_vis.contains(&el) {
            dh_el_vis.push(el);
        }
    }
    let empty_syn = HashMap::new();
    let syn = ax.synthesis_templates_vi.as_ref().unwrap_or(&empty_syn);
    let mut p_mode = BaziPriorityMode::PhuUcPrimary;
    let mut s_d = phu_uc_dung_than.dung_than_element_vi.clone();
    let mut s_h = phu_uc_dung_than.hy_than_element_vi.clone();
    let mut s_k = phu_uc_dung_than.ky_than_elements_vi.clone();
    let sum = if sp != BaziSpecialPattern::None {
        p_mode = BaziPriorityMode::TongCach;
        let [di, hi, k1, k2] = ax
            .interactions_catalog
            .as_ref()
            .and_then(|ic| ic.tong_spec.as_ref())
            .and_then(|ts| ts.get(sp_key))
            .copied()
            .expect("tongSpec present");
        s_d = ELEMENTS_VI[(dm_e + di) % 5].to_string();
        s_h = ELEMENTS_VI[(dm_e + hi) % 5].to_string();
        s_k = vec![
            ELEMENTS_VI[(dm_e + k1) % 5].to_string(),
            ELEMENTS_VI[(dm_e + k2) % 5].to_string(),
        ];
        let sk_joined = s_k.join(", ");
        fmt_tpl(
            syn.get("tongCach").map(String::as_str).unwrap_or(""),
            &[
                &strength_breakdown.special_pattern_label_vi,
                &s_d,
                &s_h,
                &sk_joined,
            ],
        )
    } else if dh_el_vis.contains(&s_d) {
        p_mode = BaziPriorityMode::Convergent;
        if dh_el_vis.len() > 1 && !s_k.contains(&dh_el_vis[1]) && dh_el_vis[1] != s_d {
            s_h = dh_el_vis[1].clone();
        }
        let m_str = match phu_uc_dung_than.method {
            BaziPhuUcMethod::ThongQuan => "THONG_QUAN",
            BaziPhuUcMethod::PhuUc => "PHU_UC",
            BaziPhuUcMethod::CanBangDieuTiet => "CAN_BANG_DIEU_TIET",
        };
        fmt_tpl(
            syn.get("convergent").map(String::as_str).unwrap_or(""),
            &[&s_d, m_str, &s_h],
        )
    } else if matches!(m_br, 11 | 0 | 1 | 5 | 6 | 7)
        && !dh_el_vis.is_empty()
        && phu_uc_dung_than.method != BaziPhuUcMethod::ThongQuan
    {
        p_mode = BaziPriorityMode::DieuHauPrimary;
        s_d = dh_el_vis[0].clone();
        s_h = phu_uc_dung_than.dung_than_element_vi.clone();
        s_k.retain(|e| e != &s_d);
        fmt_tpl(
            syn.get("dieuHauPrimary").map(String::as_str).unwrap_or(""),
            &[&s_d, &s_h],
        )
    } else {
        if !dh_el_vis.is_empty() && dh_el_vis[0] != s_d && !s_k.contains(&dh_el_vis[0]) {
            s_h = dh_el_vis[0].clone();
        }
        let arg1 = dh_el_vis.first().unwrap_or(&s_h);
        fmt_tpl(
            syn.get("phuUcPrimary").map(String::as_str).unwrap_or(""),
            &[&s_d, arg1],
        )
    };

    let nhan_than_element_vi = ELEMENTS_VI
        .iter()
        .find(|&&e| e != s_d && e != s_h && !s_k.iter().any(|k| k == e))
        .or_else(|| ELEMENTS_VI.iter().find(|&&e| e != s_d))
        .copied()
        .unwrap_or(dm_el_vi)
        .to_string();

    let dung_than_synthesis = BaziDungThanSynthesisIR {
        priority_mode: p_mode,
        dung_than_element_vi: s_d,
        hy_than_element_vi: s_h,
        nhan_than_element_vi,
        ky_than_elements_vi: s_k,
        dieu_hau_primary_stems_vi: dieu_hau.primary_god_stems_vi.clone(),
        thong_quan_element_vi: if phu_uc_dung_than.method == BaziPhuUcMethod::ThongQuan {
            Some(phu_uc_dung_than.dung_than_element_vi.clone())
        } else {
            None
        },
        special_pattern: sp,
        benh_duoc_summary_vi: sum,
    };

    let mut luu_nien = None;
    let mut luu_nguyet = Vec::new();
    if let Some(ty) = target_year {
        let ty_s = floor_mod(ty as i64 - 4, 10) as usize;
        let ty_b = floor_mod(ty as i64 - 4, 12) as usize;
        let dv = dai_van
            .iter()
            .find(|x| ty >= x.start_year && ty <= x.end_year);
        let mut ln_slots: Vec<Slot<'_>> = n_slots.clone();
        if let Some(d) = dv {
            ln_slots.push(Slot {
                pos: "dai_van",
                stem: d.pillar.stem_index,
                branch: d.pillar.branch_index,
            });
        }
        ln_slots.push(Slot {
            pos: "luu_nien",
            stem: ty_s,
            branch: ty_b,
        });

        luu_nien = Some(BaziLuuNienIR {
            target_year: ty,
            pillar: PillarPair::new(ty_s as i64, ty_b as i64),
            stem_element_vi: ELEMENTS_VI[ty_s >> 1].to_string(),
            branch_element_vi: b_els[ty_b].clone(),
            stem_ten_god: tg_of(ax, dm_stem, ty_s),
            hidden_stems: mk_hidden(ax, dm_stem, ty_b),
            nap_am_vi: ax.nap_am_60[sexagenary_index(ty_s, ty_b)]
                .nap_am_vi
                .clone(),
            truong_sinh_vi: ts_of(ax, dm_stem, ty_b),
            nominal_age: (ty - temporal.true_solar_time.year) as i64 + 1,
            active_dai_van_index: dv.map(|d| d.index),
            active_dai_van_pillar: dv.map(|d| d.pillar.clone()),
            interactions: detect_inter(&ln_slots, m_br, ax, Some("luu_nien")),
        });

        let jan_s = ((ty_s % 5) * 2 + 2) % 10;
        let terms = ax
            .interactions_catalog
            .as_ref()
            .map(|ic| ic.luu_nguyet_solar_terms_vi.as_slice())
            .unwrap_or(&[]);
        for m in 0..12 {
            let m_s = (jan_s + m) % 10;
            let m_b = (2 + m) % 12;
            let mut m_slots = ln_slots.clone();
            m_slots.push(Slot {
                pos: "luu_nguyet",
                stem: m_s,
                branch: m_b,
            });
            luu_nguyet.push(BaziLuuNguyetIR {
                index: m + 1,
                solar_term_start_vi: terms.get(m).cloned().unwrap_or_default(),
                pillar: PillarPair::new(m_s as i64, m_b as i64),
                stem_element_vi: ELEMENTS_VI[m_s >> 1].to_string(),
                branch_element_vi: b_els[m_b].clone(),
                stem_ten_god: tg_of(ax, dm_stem, m_s),
                truong_sinh_vi: ts_of(ax, dm_stem, m_b),
                interactions: detect_inter(&m_slots, m_br, ax, Some("luu_nguyet")),
            });
        }
    }

    let climate_audit_note = temporal
        .location
        .koppen_zone
        .as_ref()
        .and_then(|k| ax.climate_audit_notes.as_ref().and_then(|m| m.get(k)))
        .cloned()
        .or_else(|| ax.default_climate_audit_note.clone())
        .unwrap_or_default();

    let [year_p, month_p, day_p, hour_p] = fps;
    Ok(BaziChartIR {
        gender,
        direction,
        day_master_stem_index: dm_stem,
        day_master_stem_vi: STEMS_VI[dm_stem].to_string(),
        day_master_element_vi: dm_el_vi.to_string(),
        year_pillar: year_p,
        month_pillar: month_p,
        day_pillar: day_p,
        hour_pillar: hour_p,
        day_master_score_bps,
        strength_class,
        element_scores_bps,
        seconds_to_target_jie,
        dai_van_start_age_months,
        dai_van_start_age_years,
        dai_van_start_detail,
        dai_van,
        dieu_hau,
        phu_uc_dung_than,
        tai_yuan,
        ming_gong,
        than_sat,
        interactions,
        strength_breakdown,
        dung_than_synthesis,
        luu_nien,
        luu_nguyet,
        climate_audit_note,
    })
}
