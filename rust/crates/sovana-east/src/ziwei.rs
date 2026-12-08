//! Zi Wei Dou Shu chart compiler (`nam-phai`, `toan-thu`, `bac-phai-phi-tinh`),
//! matching `packages/kernel/src/ziwei.ts` bit-for-bit.

use crate::types::{
    BaziAxiomSpec, Gender, SihuaTransform, ZiweiAxiomSpec, ZiweiChartIR, ZiweiLuuNienIR,
    ZiweiLuuNienSihuaIR, ZiweiNguyetHanEntryIR, ZiweiPalaceIR, ZiweiSilo, ZiweiStarCategory,
    ZiweiStarIR, ZiweiThaiTueTuLinhIR,
};
use sovana_geo_time::{BRANCHES_VI, NormalizedBirthTemporal, STEMS_VI, floor_mod};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Sexagenary cycle index `0..60` matching TS `sexagenaryIndex`.
#[inline]
pub fn sexagenary_index(stem_index: usize, branch_index: usize) -> usize {
    floor_mod(6 * (stem_index as i64) - 5 * (branch_index as i64), 60) as usize
}

/// ECMA-262 UTF-16 code unit lexicographical comparison matching JS `<` / `>`.
#[inline]
pub fn compare_code_point(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[inline]
fn a12(x: i64) -> usize {
    floor_mod(x, 12) as usize
}

fn hl_starts(y: usize, np: bool) -> [i64; 2] {
    match y % 4 {
        0 => [2, 10],
        1 => {
            if np {
                [10, 3]
            } else {
                [3, 10]
            }
        }
        2 => [1, 3],
        _ => [9, 10],
    }
}

#[inline]
fn tm_br(y: usize) -> i64 {
    [2, 11, 8, 5][y % 4]
}

fn add_zw_major(
    bk: &mut [Vec<ZiweiStarIR>; 12],
    tbl: &HashMap<String, Vec<String>>,
    name: &str,
    br: usize,
    sh: &[String; 4],
    sh_labels: &[SihuaTransform; 4],
) {
    let brightness = tbl.get(name).and_then(|row| row.get(br).cloned());
    let sihua_transform = sh
        .iter()
        .position(|s| s == name)
        .map(|idx| sh_labels[idx]);
    bk[br].push(ZiweiStarIR {
        name: name.to_string(),
        category: ZiweiStarCategory::Major,
        brightness,
        sihua_transform,
    });
}

fn add_zw_minor(
    bk: &mut [Vec<ZiweiStarIR>; 12],
    tbl: &HashMap<String, Vec<Option<String>>>,
    name: &str,
    br: usize,
    cat: ZiweiStarCategory,
    sh: &[String; 4],
    sh_labels: &[SihuaTransform; 4],
) {
    let brightness = tbl
        .get(name)
        .and_then(|row| row.get(br).cloned())
        .flatten();
    let sihua_transform = sh
        .iter()
        .position(|s| s == name)
        .map(|idx| sh_labels[idx]);
    bk[br].push(ZiweiStarIR {
        name: name.to_string(),
        category: cat,
        brightness,
        sihua_transform,
    });
}

/// Compile a deterministic Zi Wei Dou Shu chart for a given silo and optional transit year.
pub fn cast_ziwei_chart(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    temporal: &NormalizedBirthTemporal,
    gender: Gender,
    silo: ZiweiSilo,
    target_year: Option<i32>,
) -> Result<ZiweiChartIR, String> {
    let zm = bz
        .ziwei_meta
        .as_ref()
        .ok_or_else(|| "Missing ziweiMeta in BaziAxiomSpec".to_string())?;
    let m_list = &zm.minors;
    let sh_labels = &zm.sihua;

    let m = temporal.lunar_active.effective_lunar_month as i64;
    let d = temporal.lunar_active.lunar_day as i64;
    let m1 = m - 1;
    let d1 = d - 1;

    let y_s = temporal.pillars.lunar_year_pillar.stem_index;
    let y_b = temporal.pillars.lunar_year_pillar.branch_index;
    let h_b = temporal
        .effective_shichen_branch
        .unwrap_or(temporal.true_solar_time.shichen_branch) as i64;

    let is_yang = y_s.is_multiple_of(2);
    let direction: i8 = if is_yang == (gender == Gender::Male) {
        1
    } else {
        -1
    };
    let dir_i = direction as i64;
    let yin_yang_label_vi = format!(
        "{} {}",
        if is_yang { "Dương" } else { "Âm" },
        if gender == Gender::Male { "Nam" } else { "Nữ" }
    );

    let menh_b = a12(2 + m1 - h_b);
    let than_b = a12(2 + m1 + h_b);
    let tiger_s = ((y_s % 5) * 2 + 2) % 10;
    let menh_stem = (tiger_s + a12(menh_b as i64 - 2)) % 10;
    let cuc_number = bz.nap_am_60[sexagenary_index(menh_stem, menh_b)].cuc_number;
    let cuc_name_vi = zm.cuc_names[&cuc_number.to_string()].clone();
    let ban_menh_nap_am_vi = bz.nap_am_60[sexagenary_index(y_s, y_b)].nap_am_vi.clone();

    let cuc_i = cuc_number as i64;
    let rem = d % cuc_i;
    let x = if rem == 0 { 0 } else { cuc_i - rem };
    let q = (d + x) / cuc_i;
    let tu_vi_b = a12(2 + q - 1 + if x % 2 == 0 { x } else { -x });
    let thien_phu_b = a12(4 - tu_vi_b as i64);
    let sh_tup = &ax.sihua_by_stem[&y_s.to_string()];

    let mut maj: [Vec<ZiweiStarIR>; 12] = Default::default();
    let mut min: [Vec<ZiweiStarIR>; 12] = Default::default();

    for (st, off) in &zm.tu_vi {
        add_zw_major(
            &mut maj,
            &ax.major_star_brightness_by_branch,
            st,
            a12(tu_vi_b as i64 + *off),
            sh_tup,
            sh_labels,
        );
    }
    for (st, off) in &zm.thien_phu {
        add_zw_major(
            &mut maj,
            &ax.major_star_brightness_by_branch,
            st,
            a12(thien_phu_b as i64 + *off),
            sh_tup,
            sh_labels,
        );
    }

    let is_np = silo == ZiweiSilo::NamPhai;
    let is_tt = silo == ZiweiSilo::ToanThu;
    let y_bi = y_b as i64;
    let menh_bi = menh_b as i64;
    let than_bi = than_b as i64;

    let tp = a12(4 + m1) as i64;
    let hb = a12(10 - m1) as i64;
    let vk = a12(4 + h_b) as i64;
    let vx = a12(10 - h_b) as i64;
    let lt = ax.loc_ton_by_stem[y_s] as i64;
    let [khoi, viet] = ax.thien_khoi_viet_by_stem[y_s];
    let [hs, ls] = hl_starts(y_b, is_np);
    let tm = tm_br(y_b);
    let hl = a12(3 - y_bi) as i64;
    let aq = a12(vx + d - 2) as i64;
    let ct = a12((((y_b + 1) % 12) / 3 * 3 + 2) as i64) as i64;

    let toais = if is_np {
        zm.toais_nam_phai.as_deref().unwrap_or(&[9, 1, 5])
    } else {
        zm.toais.as_slice()
    };

    let brs: [usize; 55] = [
        tp as usize,
        hb as usize,
        vk as usize,
        vx as usize,
        lt as usize,
        a12(lt + 1),
        a12(lt - 1),
        khoi,
        viet,
        a12(11 + h_b),
        a12(11 - h_b),
        a12(hs + if is_tt { h_b } else { dir_i * h_b }),
        a12(ls + if is_tt { h_b } else { -dir_i * h_b }),
        tm as usize,
        hl as usize,
        a12(hl + 6),
        a12(9 + m1),
        a12(1 + m1),
        a12(y_bi + 1),
        if is_np { a12(5 + y_bi) } else { y_b },
        a12(9 + y_bi),
        a12(4 + y_bi),
        a12(10 - y_bi),
        a12(10 - y_bi),
        a12(tp + d1),
        a12(hb - d1),
        aq as usize,
        a12(2 - aq),
        a12(6 + y_bi),
        a12(6 - y_bi),
        a12(menh_bi + y_bi),
        a12(than_bi + y_bi),
        zm.quans[y_s],
        zm.phucs[y_s],
        a12(1 + m1),
        ct as usize,
        a12(ct - 4),
        a12(lt + 3),
        a12(lt + 5),
        a12(lt + 8),
        a12(6 + h_b),
        a12(2 + h_b),
        a12(8 + m1),
        a12(7 + m1),
        4,
        10,
        a12(menh_bi + 5),
        a12(menh_bi + 7),
        a12(tm + 2),
        a12(tm + 3),
        a12(tm + 7),
        toais[y_b % 3],
        a12(y_bi - m1 + h_b),
        zm.has[y_s],
        zm.trus[y_s],
    ];

    let mc = zm
        .min_cats
        .as_deref()
        .ok_or_else(|| "Missing minCats in ziweiMeta".to_string())?;
    for (i, (&br, cat_b)) in brs.iter().zip(mc.bytes()).enumerate() {
        if i != 18 || silo != ZiweiSilo::BacPhaiPhiTinh {
            let cat = if cat_b == b's' {
                ZiweiStarCategory::Sha
            } else {
                ZiweiStarCategory::Auxiliary
            };
            add_zw_minor(
                &mut min,
                &ax.minor_star_brightness_by_branch,
                &m_list[i],
                br,
                cat,
                sh_tup,
                sh_labels,
            );
        }
    }

    let end_b = a12(y_bi + 9 - y_s as i64) as i64;
    let tuan_trung_branches = [a12(end_b + 1), a12(end_b + 2)];
    let triet_lo_branches = ax.triet_by_stem_pair[&(y_s % 5).to_string()];
    let khoi_th = a12(10 - 3 * y_bi) as i64;
    let g_sign: i64 = if gender == Gender::Male { 1 } else { -1 };
    let ts_start = ax.trang_sinh_start_by_cuc[&cuc_number.to_string()] as i64;

    let mut palaces = Vec::with_capacity(12);
    for (b, branch_vi) in BRANCHES_VI.iter().enumerate() {
        let bi = b as i64;
        let s_idx = (tiger_s + a12(bi - 2)) % 10;
        let dai_han_start_age = cuc_i + (a12(dir_i * (bi - menh_bi)) as i64) * 10;
        let tieu_han_branch_index = a12(y_bi + g_sign * (a12(bi - khoi_th) as i64));

        let thai_tue_star = ax.thai_tue_ring[a12(bi - y_bi)].clone();
        let trang_sinh_star = ax.trang_sinh_stages[a12(dir_i * (bi - ts_start))].clone();
        let bac_sy_star = ax.bac_sy_ring[a12(dir_i * (bi - lt))].clone();

        add_zw_minor(
            &mut min,
            &ax.minor_star_brightness_by_branch,
            &thai_tue_star,
            b,
            ZiweiStarCategory::Ring,
            sh_tup,
            sh_labels,
        );
        add_zw_minor(
            &mut min,
            &ax.minor_star_brightness_by_branch,
            &trang_sinh_star,
            b,
            ZiweiStarCategory::Ring,
            sh_tup,
            sh_labels,
        );
        add_zw_minor(
            &mut min,
            &ax.minor_star_brightness_by_branch,
            &bac_sy_star,
            b,
            ZiweiStarCategory::Ring,
            sh_tup,
            sh_labels,
        );

        let mut major_stars = std::mem::take(&mut maj[b]);
        let mut minor_stars = std::mem::take(&mut min[b]);
        if major_stars.len() > 1 {
            major_stars.sort_by(|a, b| compare_code_point(&a.name, &b.name));
        }
        if minor_stars.len() > 1 {
            minor_stars.sort_by(|a, b| compare_code_point(&a.name, &b.name));
        }

        let tuan_trung = b == tuan_trung_branches[0] || b == tuan_trung_branches[1];
        let triet_lo = b == triet_lo_branches[0] || b == triet_lo_branches[1];
        let mut tam_khong_types = Vec::new();
        let mut tu_linh_present = Vec::new();
        if tuan_trung {
            tam_khong_types.push("Tuần".to_string());
        }
        if triet_lo {
            tam_khong_types.push("Triệt".to_string());
        }
        for s in &minor_stars {
            if s.name == m_list[18] || s.name == m_list[10] {
                tam_khong_types.push(s.name.clone());
            }
            if zm.tu_linh.contains(&s.name) {
                tu_linh_present.push(s.name.clone());
            }
        }
        if tam_khong_types.len() > 1 {
            tam_khong_types.sort_by(|a, b| compare_code_point(a, b));
        }

        let vo_chinh_dieu = major_stars.is_empty();
        palaces.push(ZiweiPalaceIR {
            branch_index: b,
            branch_vi: (*branch_vi).to_string(),
            stem_index: s_idx,
            stem_vi: STEMS_VI[s_idx].to_string(),
            palace_name: ax.palace_order_counter_clockwise[a12(menh_bi - bi)].clone(),
            is_menh: b == menh_b,
            is_than: b == than_b,
            tuan_trung,
            triet_lo,
            dai_han_start_age,
            dai_han_end_age: dai_han_start_age + 9,
            tieu_han_branch_index,
            tieu_han_branch_vi: BRANCHES_VI[tieu_han_branch_index].to_string(),
            thai_tue_star,
            trang_sinh_star,
            bac_sy_star,
            major_stars,
            minor_stars,
            vo_chinh_dieu,
            borrowed_major_stars: Vec::new(),
            tam_khong_types,
            tu_linh_present,
        });
    }

    for b in 0..12 {
        if palaces[b].vo_chinh_dieu {
            let opp_majors = palaces[(b + 6) % 12].major_stars.clone();
            palaces[b].borrowed_major_stars = opp_majors;
        }
    }

    let mut th_set = HashSet::new();
    for br in [menh_b, (menh_b + 4) % 12, (menh_b + 8) % 12] {
        for st in &palaces[br].tu_linh_present {
            th_set.insert(st.clone());
        }
    }
    let mut tp_set = th_set.clone();
    for st in &palaces[(menh_b + 6) % 12].tu_linh_present {
        tp_set.insert(st.clone());
    }
    let mut m_th: Vec<String> = th_set.into_iter().collect();
    m_th.sort_by(|a, b| compare_code_point(a, b));
    let mut m_tp: Vec<String> = tp_set.into_iter().collect();
    m_tp.sort_by(|a, b| compare_code_point(a, b));
    let m_in_tt = a12(menh_bi - y_bi).is_multiple_of(4);
    let full_th = m_th.len() == 4;
    let thai_tue_tam_hop_tu_linh = ZiweiThaiTueTuLinhIR {
        menh_in_thai_tue_tam_hop: m_in_tt,
        than_in_thai_tue_tam_hop: a12(than_bi - y_bi).is_multiple_of(4),
        menh_tam_hop_tu_linh_stars: m_th,
        menh_tam_phuong_tu_linh_stars: m_tp.clone(),
        has_full_tu_linh_in_menh_tam_hop: full_th,
        has_full_tu_linh_in_menh_tam_phuong: m_tp.len() == 4,
        is_thai_tue_tu_linh_way: m_in_tt && full_th,
    };

    let luu_nien = if let Some(ty) = target_year {
        let ty_s = floor_mod(ty as i64 - 4, 10) as usize;
        let ty_b = floor_mod(ty as i64 - 4, 12) as usize;
        let ty_bi = ty_b as i64;
        let nom = ty as i64 - temporal.lunar_active.lunar_year as i64 + 1;
        let th_pal = a12(khoi_th + g_sign * (a12(ty_bi - y_bi) as i64));
        let act_dx = palaces
            .iter()
            .find(|p| nom >= p.dai_han_start_age && nom <= p.dai_han_end_age)
            .map(|p| p.branch_index);
        let l_loc = ax.loc_ton_by_stem[ty_s] as i64;
        let mut luu_dong_tinh_by_branch: Vec<Vec<String>> = vec![Vec::new(); 12];
        let l_stars = &zm.luu_stars;
        let l_brs = [
            ty_b,
            a12(ty_bi + 2),
            a12(ty_bi + 8),
            a12(6 - ty_bi),
            a12(6 + ty_bi),
            l_loc as usize,
            a12(l_loc + 1),
            a12(l_loc - 1),
            tm_br(ty_b) as usize,
        ];
        for (idx, &br) in l_brs.iter().enumerate() {
            luu_dong_tinh_by_branch[br].push(l_stars[idx].clone());
        }
        for bk in &mut luu_dong_tinh_by_branch {
            if bk.len() > 1 {
                bk.sort_by(|a, b| compare_code_point(a, b));
            }
        }
        let luu_nien_sihua = ax.sihua_by_stem[&ty_s.to_string()]
            .iter()
            .enumerate()
            .map(|(i, star_name)| {
                let h = palaces
                    .iter()
                    .find(|p| {
                        p.major_stars.iter().any(|s| s.name == *star_name)
                            || p.minor_stars.iter().any(|s| s.name == *star_name)
                    })
                    .expect("sihua star present in chart");
                ZiweiLuuNienSihuaIR {
                    transform: sh_labels[i],
                    star_name: star_name.clone(),
                    branch_index: h.branch_index,
                    palace_name: h.palace_name.clone(),
                }
            })
            .collect();
        let m1_b = a12(th_pal as i64 - m1 + h_b) as i64;
        let mut nguyet_han = Vec::with_capacity(12);
        for idx in 0..12 {
            let b_idx = a12(m1_b + idx as i64);
            let pal = &palaces[b_idx];
            nguyet_han.push(ZiweiNguyetHanEntryIR {
                lunar_month: idx + 1,
                branch_index: b_idx,
                branch_vi: pal.branch_vi.clone(),
                palace_name: pal.palace_name.clone(),
            });
        }
        Some(ZiweiLuuNienIR {
            target_year: ty,
            year_stem_index: ty_s,
            year_branch_index: ty_b,
            year_can_chi_vi: format!("{} {}", STEMS_VI[ty_s], BRANCHES_VI[ty_b]),
            nominal_age: nom,
            luu_nien_palace_branch: ty_b,
            tieu_han_palace_branch: th_pal,
            active_dai_han_palace_branch: act_dx,
            luu_dong_tinh_by_branch,
            luu_nien_sihua,
            nguyet_han,
        })
    } else {
        None
    };

    Ok(ZiweiChartIR {
        silo,
        silo_name_vi: ax.name_vi.clone(),
        gender,
        yin_yang_label_vi,
        direction,
        menh_branch: menh_b,
        than_branch: than_b,
        menh_chu_star: ax.menh_chu_by_branch[menh_b].clone(),
        than_chu_star: ax.than_chu_by_branch[y_b].clone(),
        cuc_number,
        cuc_name_vi,
        ban_menh_nap_am_vi,
        tu_vi_branch: tu_vi_b,
        thien_phu_branch: thien_phu_b,
        tuan_trung_branches,
        triet_lo_branches,
        palaces,
        thai_tue_tam_hop_tu_linh,
        luu_nien,
    })
}
