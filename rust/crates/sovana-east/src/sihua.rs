//! Multi-layer *Tứ Hóa* (*Si Hua*), 12×12 *Phi Cung* matrix, *Tự Hóa* (*Ly Tâm* / *Hướng Tâm* /
//! *Song Tự Hóa*), *Lai Nhân Cung* (*Thể/Dụng*), and *Đồng Hạn* engine matching
//! `packages/kernel/src/sihua.ts` bit-for-bit.

use crate::types::{
    BaziAxiomSpec, DaiHanSourceKind, GengSihuaVariant, LuuNguyetOptions, MultiLayerSihuaOptions,
    NhamSihuaVariant, SihuaTransform, ZiweiAxiomSpec, ZiweiCentripetalTuHoaEntryIR, ZiweiChartIR,
    ZiweiDaiHanSihuaIR, ZiweiDongHanEntryIR, ZiweiDongHanIR, ZiweiFlowRelation,
    ZiweiIncomingPhiTinhEntryIR, ZiweiIncomingRelation, ZiweiLaiNhanCungIR, ZiweiLaiNhanTheDungIR,
    ZiweiLaiNhanTheDungTargetIR, ZiweiLuuNguyetSihuaIR, ZiweiLuuNhatSihuaIR, ZiweiLuuThoiSihuaIR,
    ZiweiMultiLayerSihuaIR, ZiweiNhapKhoKind, ZiweiPalaceGroup, ZiweiPalaceIR,
    ZiweiPalaceTuHoaClass, ZiweiPalaceTuHoaIR, ZiweiPhiCungMatrixIR, ZiweiPhiTinhFlightIR,
    ZiweiSihuaMetaSpec, ZiweiSihuaPlacementIR, ZiweiSilo, ZiweiSongTuHoaKind, ZiweiTuHoaDirection,
    ZiweiTuHoaEntryIR, ZiweiTuHoaEntryKind,
};
use sovana_geo_time::{BRANCHES_VI, NormalizedBirthTemporal, STEMS_VI, floor_mod, strip_accents};
use std::collections::HashMap;

const LUC_NOI_NAMES: [&str; 6] = [
    "Mệnh",
    "Tài Bạch",
    "Tật Ách",
    "Quan Lộc",
    "Điền Trạch",
    "Phúc Đức",
];

fn sihua_meta(bz: &BaziAxiomSpec) -> &ZiweiSihuaMetaSpec {
    bz.ziwei_meta
        .as_ref()
        .and_then(|zm| zm.sihua_meta.as_ref())
        .expect("sihuaMeta present in BaziAxiomSpec")
}

fn sihua_labels(bz: &BaziAxiomSpec) -> &[SihuaTransform; 4] {
    &bz.ziwei_meta
        .as_ref()
        .expect("ziweiMeta present")
        .sihua
}

/// Build the canonical palace lookup map (`Giao Hữu` -> `Nô Bộc`, accent/case-insensitive).
pub fn build_palace_canon_map(bz: &BaziAxiomSpec) -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert("giao huu".to_string(), "Nô Bộc".to_string());
    for p in &sihua_meta(bz).pal_names {
        map.insert(p.clone(), p.clone());
        map.insert(strip_accents(p).to_lowercase(), p.clone());
    }
    map
}

/// Normalize palace names across Southern (*Nô Bộc*) and Northern (*Giao Hữu*) naming.
pub fn normalize_palace_key(canon_map: &HashMap<String, String>, name: &str) -> String {
    let t = name.trim();
    if let Some(hit) = canon_map.get(t) {
        return hit.clone();
    }
    let normalized = strip_accents(t)
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    canon_map
        .get(&normalized)
        .cloned()
        .unwrap_or_else(|| t.to_string())
}

/// Locate a palace by name (including `"Thân"` or `"Giao Hữu"`).
pub fn find_ziwei_palace<'a>(
    canon_map: &HashMap<String, String>,
    ziwei: &'a ZiweiChartIR,
    query: &str,
) -> Option<&'a ZiweiPalaceIR> {
    let t = normalize_palace_key(canon_map, query);
    if t == "Thân" {
        ziwei
            .palaces
            .iter()
            .find(|p| p.is_than || p.branch_index == ziwei.than_branch)
    } else {
        ziwei
            .palaces
            .iter()
            .find(|p| normalize_palace_key(canon_map, &p.palace_name) == t)
    }
}

/// Classify a palace into *Lục Nội Cung* (Ngã Cung) vs *Lục Ngoại Cung* (Tha Cung).
pub fn get_palace_group(canon_map: &HashMap<String, String>, palace_name: &str) -> ZiweiPalaceGroup {
    let key = normalize_palace_key(canon_map, palace_name);
    if LUC_NOI_NAMES.contains(&key.as_str()) {
        ZiweiPalaceGroup::LucNoiCung
    } else {
        ZiweiPalaceGroup::LucNgoaiCung
    }
}

/// Return the 4-star *Tứ Hóa* tuple `[Lộc, Quyền, Khoa, Kỵ]` for stem `0..9`.
pub fn get_sihua_tuple_by_stem(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    stem: i64,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
) -> [String; 4] {
    let s = floor_mod(stem, 10) as usize;
    let sm = sihua_meta(bz);
    if s == 6 && gv != GengSihuaVariant::Default {
        let pair = &sm.geng[gv.as_str()];
        return [
            "Thái Dương".to_string(),
            "Vũ Khúc".to_string(),
            pair[0].clone(),
            pair[1].clone(),
        ];
    }
    if s == 8 && nv != NhamSihuaVariant::Default {
        let star2 = &sm.nham[nv.as_str()];
        return [
            "Thiên Lương".to_string(),
            "Tử Vi".to_string(),
            star2.clone(),
            "Vũ Khúc".to_string(),
        ];
    }
    ax.sihua_by_stem[&s.to_string()].clone()
}

/// Compute *Lưu Nguyệt* stem using *Ngũ Hổ Độn* with optional split-15 leap policy.
pub fn get_luu_nguyet_stem_index(
    y_stem: i64,
    l_month: i64,
    opts: Option<&LuuNguyetOptions>,
) -> usize {
    let mut em = l_month.clamp(1, 12);
    let mut es = floor_mod(y_stem, 10);
    if let Some(o) = opts {
        if o.is_leap_month && o.lunar_day.unwrap_or(1) > 15 {
            if em >= 12 {
                em = 1;
                es = match o.next_year_stem_index {
                    Some(nys) => floor_mod(nys, 10),
                    None => floor_mod(es + 1, 10),
                };
            } else {
                em += 1;
            }
        }
    }
    (((((es as usize) % 5) * 2 + 2) % 10) + ((em as usize) - 1)) % 10
}

/// Compute *Lưu Thời* stem using *Ngũ Thử Độn*.
#[inline]
pub fn get_luu_thoi_stem_index(day_stem: i64, hour_branch: i64) -> usize {
    let ds = floor_mod(day_stem, 10) as usize;
    let hb = floor_mod(hour_branch, 12) as usize;
    ((ds % 5) * 2 + hb) % 10
}

#[inline]
fn has_star(pal: &ZiweiPalaceIR, name: &str) -> bool {
    pal.major_stars.iter().any(|s| s.name == name)
        || pal.minor_stars.iter().any(|s| s.name == name)
}

/// Resolve where the 4 *Tứ Hóa* transforms of a given stem land on the chart.
pub fn resolve_sihua_placements(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    chart: &ZiweiChartIR,
    stem: i64,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
) -> Vec<ZiweiSihuaPlacementIR> {
    let labels = sihua_labels(bz);
    get_sihua_tuple_by_stem(ax, bz, stem, gv, nv)
        .into_iter()
        .enumerate()
        .map(|(i, star_name)| {
            let h = chart
                .palaces
                .iter()
                .find(|p| has_star(p, &star_name))
                .unwrap_or(&chart.palaces[chart.menh_branch]);
            ZiweiSihuaPlacementIR {
                transform: labels[i],
                star_name,
                branch_index: h.branch_index,
                branch_vi: h.branch_vi.clone(),
                palace_name: h.palace_name.clone(),
            }
        })
        .collect()
}

/// Resolve *Đồng Hạn* childhood periods (`ages 1..cucNumber - 1`).
pub fn resolve_dong_han(
    bz: &BaziAxiomSpec,
    chart: &ZiweiChartIR,
    lunar_birth_year: i32,
    target_year: Option<i32>,
) -> ZiweiDongHanIR {
    let end_age = (chart.cuc_number as i64 - 1).max(0);
    if end_age < 1 {
        return ZiweiDongHanIR {
            has_dong_han: false,
            start_age: 1,
            end_age: 0,
            entries: Vec::new(),
            is_target_year_in_dong_han: false,
            active_entry: None,
        };
    }
    let dh_off = &sihua_meta(bz).dh_off;
    let mut entries = Vec::with_capacity(end_age as usize);
    for idx in 0..end_age {
        let age = idx + 1;
        let off = dh_off.get(&age.to_string()).copied().unwrap_or(0);
        let b = floor_mod(chart.menh_branch as i64 + off, 12) as usize;
        let pal = &chart.palaces[b];
        entries.push(ZiweiDongHanEntryIR {
            nominal_age: age,
            year: lunar_birth_year + idx as i32,
            branch_index: b,
            branch_vi: pal.branch_vi.clone(),
            palace_name: pal.palace_name.clone(),
            stem_index: pal.stem_index,
            stem_vi: pal.stem_vi.clone(),
        });
    }
    let ty = target_year.or_else(|| chart.luu_nien.as_ref().map(|ln| ln.target_year));
    let active_entry = ty.and_then(|y| {
        let nom = y as i64 - lunar_birth_year as i64 + 1;
        entries.iter().find(|e| e.nominal_age == nom).cloned()
    });
    ZiweiDongHanIR {
        has_dong_han: !entries.is_empty(),
        start_age: 1,
        end_age,
        entries,
        is_target_year_in_dong_han: active_entry.is_some(),
        active_entry,
    }
}

fn mk_tu(
    transform: SihuaTransform,
    star_name: &str,
    kind: ZiweiTuHoaEntryKind,
    dir: ZiweiTuHoaDirection,
    tgt: &ZiweiPalaceIR,
) -> ZiweiTuHoaEntryIR {
    ZiweiTuHoaEntryIR {
        transform,
        star_name: star_name.to_string(),
        kind,
        tu_hoa_direction: dir,
        target_branch_index: tgt.branch_index,
        target_branch_vi: tgt.branch_vi.clone(),
        target_palace_name: tgt.palace_name.clone(),
    }
}

/// Detect *Tự Hóa* (*Ly Tâm* / *Hướng Tâm* / *Song Tự Hóa*) for palace `branch`.
pub fn detect_palace_tu_hoa(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    chart: &ZiweiChartIR,
    branch: i64,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
) -> ZiweiPalaceTuHoaIR {
    let b = floor_mod(branch, 12) as usize;
    let pal = &chart.palaces[b];
    let opp = &chart.palaces[(b + 6) % 12];
    let labels = sihua_labels(bz);
    let tup = get_sihua_tuple_by_stem(ax, bz, pal.stem_index as i64, gv, nv);
    let opp_tup = get_sihua_tuple_by_stem(ax, bz, opp.stem_index as i64, gv, nv);

    let mut self_transforms = Vec::new();
    let mut opposite_outward_transforms = Vec::new();
    let mut centripetal_transforms = Vec::new();

    for i in 0..4 {
        let tr = labels[i];
        let st = &tup[i];
        let os = &opp_tup[i];
        if has_star(pal, st) {
            self_transforms.push(mk_tu(
                tr,
                st,
                ZiweiTuHoaEntryKind::TuHoaBanCung,
                ZiweiTuHoaDirection::LyTam,
                pal,
            ));
        } else if has_star(opp, st) {
            opposite_outward_transforms.push(mk_tu(
                tr,
                st,
                ZiweiTuHoaEntryKind::HoaXuatDoiCung,
                ZiweiTuHoaDirection::HuongTam,
                opp,
            ));
        }
        if has_star(pal, os) {
            centripetal_transforms.push(ZiweiCentripetalTuHoaEntryIR {
                transform: tr,
                star_name: os.clone(),
                kind: ZiweiTuHoaEntryKind::TuHoaHuongTam,
                tu_hoa_direction: ZiweiTuHoaDirection::HuongTam,
                target_branch_index: pal.branch_index,
                target_branch_vi: pal.branch_vi.clone(),
                target_palace_name: pal.palace_name.clone(),
                source_branch_index: opp.branch_index,
                source_branch_vi: opp.branch_vi.clone(),
                source_palace_name: opp.palace_name.clone(),
            });
        }
    }

    let lc = self_transforms.len();
    let hc = centripetal_transforms.len();
    let song_tu_hoa_kind = if lc >= 1 && hc >= 1 {
        ZiweiSongTuHoaKind::LyTamVaHuongTam
    } else if lc >= 2 {
        ZiweiSongTuHoaKind::SongLyTam
    } else if hc >= 2 {
        ZiweiSongTuHoaKind::SongHuongTam
    } else {
        ZiweiSongTuHoaKind::None
    };
    let has_song_tu_hoa = song_tu_hoa_kind != ZiweiSongTuHoaKind::None;
    let tu_hoa_class = if has_song_tu_hoa {
        ZiweiPalaceTuHoaClass::SongTuHoa
    } else if lc == 1 {
        ZiweiPalaceTuHoaClass::LyTam
    } else if hc == 1 {
        ZiweiPalaceTuHoaClass::HuongTam
    } else {
        ZiweiPalaceTuHoaClass::None
    };

    ZiweiPalaceTuHoaIR {
        branch_index: pal.branch_index,
        branch_vi: pal.branch_vi.clone(),
        stem_index: pal.stem_index,
        stem_vi: pal.stem_vi.clone(),
        palace_name: pal.palace_name.clone(),
        self_transforms,
        opposite_outward_transforms,
        centripetal_transforms,
        tu_hoa_class,
        has_song_tu_hoa,
        song_tu_hoa_kind,
    }
}

fn build_flights(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    chart: &ZiweiChartIR,
    src_b: usize,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
    by_br: &[ZiweiPalaceTuHoaIR],
) -> Vec<ZiweiPhiTinhFlightIR> {
    let src = &chart.palaces[src_b];
    let ky_lbl = sihua_labels(bz)[3];
    resolve_sihua_placements(ax, bz, chart, src.stem_index as i64, gv, nv)
        .into_iter()
        .map(|pl| {
            let tgt = pl.branch_index;
            let t_pal = &chart.palaces[tgt];
            let opp_b = (tgt + 6) % 12;
            let opp = &chart.palaces[opp_b];
            let d = floor_mod(tgt as i64 - src_b as i64, 12);
            let flow_relation = match d {
                0 => ZiweiFlowRelation::SelfPalace,
                6 => ZiweiFlowRelation::OppositePalace,
                4 | 8 => ZiweiFlowRelation::TamHop,
                _ => ZiweiFlowRelation::Other,
            };
            let is_ky = pl.transform == ky_lbl;
            let in_tm = tgt % 3 == 1;
            let in_dt = t_pal.palace_name == "Điền Trạch";
            let is_nhap_kho = in_tm || in_dt;
            let nhap_kho_kind = if in_tm && in_dt {
                ZiweiNhapKhoKind::Both
            } else if in_tm {
                ZiweiNhapKhoKind::TuMoBranch
            } else if in_dt {
                ZiweiNhapKhoKind::DienTrachKho
            } else {
                ZiweiNhapKhoKind::None
            };
            let is_kho_leaking = is_nhap_kho
                && by_br[tgt]
                    .self_transforms
                    .iter()
                    .any(|t| t.star_name == pl.star_name || t.transform == pl.transform);
            ZiweiPhiTinhFlightIR {
                from_branch_index: src.branch_index,
                from_branch_vi: src.branch_vi.clone(),
                from_stem_index: src.stem_index,
                from_stem_vi: src.stem_vi.clone(),
                from_palace_name: src.palace_name.clone(),
                transform: pl.transform,
                star_name: pl.star_name,
                target_branch_index: tgt,
                target_branch_vi: t_pal.branch_vi.clone(),
                target_palace_name: t_pal.palace_name.clone(),
                opposite_branch_index: opp_b,
                opposite_branch_vi: opp.branch_vi.clone(),
                opposite_palace_name: opp.palace_name.clone(),
                flow_relation,
                is_self_transform: tgt == src_b,
                is_xung_menh: is_ky && opp_b == chart.menh_branch,
                is_xung_doi_cung: is_ky && tgt == (src_b + 6) % 12,
                is_nhap_menh: is_ky && tgt == chart.menh_branch,
                is_nhap_kho,
                nhap_kho_kind,
                is_kho_leaking,
            }
        })
        .collect()
}

/// Build the full 12×12 *Phi Cung* matrix (48 flights total).
pub fn build_phi_cung_matrix(
    ax: &ZiweiAxiomSpec,
    bz: &BaziAxiomSpec,
    chart: &ZiweiChartIR,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
    by_br_opt: Option<&[ZiweiPalaceTuHoaIR]>,
) -> ZiweiPhiCungMatrixIR {
    let owned;
    let res = match by_br_opt {
        Some(slice) => slice,
        None => {
            owned = (0..12)
                .map(|b| detect_palace_tu_hoa(ax, bz, chart, b as i64, gv, nv))
                .collect::<Vec<_>>();
            &owned
        }
    };
    let mut outbound_by_branch = Vec::with_capacity(12);
    let mut inbound_by_branch = vec![Vec::new(); 12];
    let mut matrix_12x12 = vec![vec![Vec::new(); 12]; 12];

    for (sb, row) in matrix_12x12.iter_mut().enumerate() {
        let fls = build_flights(ax, bz, chart, sb, gv, nv, res);
        let src = &chart.palaces[sb];
        for fl in &fls {
            row[fl.target_branch_index].push(fl.clone());
            let mut push_in = |b: usize, relation: ZiweiIncomingRelation| {
                inbound_by_branch[b].push(ZiweiIncomingPhiTinhEntryIR {
                    from_branch_index: src.branch_index,
                    from_branch_vi: src.branch_vi.clone(),
                    from_stem_index: src.stem_index,
                    from_stem_vi: src.stem_vi.clone(),
                    from_palace_name: src.palace_name.clone(),
                    transform: fl.transform,
                    star_name: fl.star_name.clone(),
                    relation,
                    landing_branch_index: fl.target_branch_index,
                    landing_branch_vi: fl.target_branch_vi.clone(),
                    landing_palace_name: fl.target_palace_name.clone(),
                    is_xung_menh: fl.is_xung_menh,
                    is_xung_doi_cung: fl.is_xung_doi_cung,
                    is_nhap_kho: fl.is_nhap_kho,
                });
            };
            if fl.target_branch_index != sb {
                push_in(fl.target_branch_index, ZiweiIncomingRelation::NhapCung);
            }
            if fl.opposite_branch_index != sb {
                push_in(fl.opposite_branch_index, ZiweiIncomingRelation::XungChieu);
            }
        }
        outbound_by_branch.push(fls);
    }

    ZiweiPhiCungMatrixIR {
        outbound_by_branch,
        inbound_by_branch,
        matrix_12x12,
    }
}

/// Resolve *Lai Nhân Cung* and its *Thể / Dụng* inner-vs-outer palace breakdown.
#[allow(clippy::too_many_arguments)]
pub fn resolve_lai_nhan_cung(
    ax: &ZiweiAxiomSpec,
    bp_ax: Option<&ZiweiAxiomSpec>,
    bz: &BaziAxiomSpec,
    canon_map: &HashMap<String, String>,
    chart: &ZiweiChartIR,
    y_stem: i64,
    gv: GengSihuaVariant,
    nv: NhamSihuaVariant,
    by_br_opt: Option<&[ZiweiPalaceTuHoaIR]>,
    out_by_br_opt: Option<&[Vec<ZiweiPhiTinhFlightIR>]>,
) -> ZiweiLaiNhanCungIR {
    let ys = floor_mod(y_stem, 10) as usize;
    let matching: Vec<usize> = chart
        .palaces
        .iter()
        .filter(|p| p.stem_index == ys)
        .map(|p| p.branch_index)
        .collect();
    let pb = matching
        .iter()
        .copied()
        .find(|&b| b >= 2)
        .or_else(|| matching.first().copied())
        .unwrap_or(chart.menh_branch);
    let pal = &chart.palaces[pb];
    let pg = get_palace_group(canon_map, &pal.palace_name);

    let owned_tu_hoa;
    let res = match by_br_opt {
        Some(slice) => slice,
        None => {
            owned_tu_hoa = (0..12)
                .map(|b| detect_palace_tu_hoa(ax, bz, chart, b as i64, gv, nv))
                .collect::<Vec<_>>();
            &owned_tu_hoa
        }
    };
    let th = &res[pb];
    let fls = match out_by_br_opt {
        Some(out) => out[pb].clone(),
        None => build_flights(ax, bz, chart, pb, gv, nv, res),
    };
    let has_ly = !th.self_transforms.is_empty();
    let has_ht = !th.centripetal_transforms.is_empty();
    let is_tu = has_ly || has_ht;

    let mut noi = 0usize;
    let mut ngoai = 0usize;
    let dung_targets = fls
        .iter()
        .map(|f| {
            let t_pg = get_palace_group(canon_map, &f.target_palace_name);
            if t_pg == ZiweiPalaceGroup::LucNoiCung {
                noi += 1;
            } else {
                ngoai += 1;
            }
            ZiweiLaiNhanTheDungTargetIR {
                transform: f.transform,
                star_name: f.star_name.clone(),
                target_branch_index: f.target_branch_index,
                target_branch_vi: f.target_branch_vi.clone(),
                target_palace_name: f.target_palace_name.clone(),
                target_palace_group: t_pg,
                opposite_branch_index: f.opposite_branch_index,
                opposite_palace_name: f.opposite_palace_name.clone(),
                is_self_transform: f.is_self_transform,
                is_xung_menh: f.is_xung_menh,
                is_xung_doi_cung: f.is_xung_doi_cung,
                is_nhap_kho: f.is_nhap_kho,
            }
        })
        .collect();

    let the_role_vi = if chart.silo == ZiweiSilo::BacPhaiPhiTinh {
        bp_ax
            .and_then(|bp| bp.phi_tinh_meta.as_ref())
            .and_then(|m| m.the_role_vi.get(&pg).cloned())
    } else {
        None
    }
    .unwrap_or_else(|| sihua_meta(bz).role[&pg].clone());

    let pg_label = if pg == ZiweiPalaceGroup::LucNoiCung {
        "Lục Nội / Ngã Cung"
    } else {
        "Lục Ngoại / Tha Cung"
    };
    let suffix = if is_tu {
        " (có Tự Hóa trên trục Thể)"
    } else {
        ""
    };
    let summary_vi = format!(
        "Lai Nhân Cung tại {} ({}): {} hóa nhập Lục Nội, {} hóa nhập Lục Ngoại{}.",
        pal.palace_name, pg_label, noi, ngoai, suffix
    );

    ZiweiLaiNhanCungIR {
        stem_index: ys,
        stem_vi: STEMS_VI[ys].to_string(),
        primary_branch_index: pb,
        primary_branch_vi: pal.branch_vi.clone(),
        primary_palace_name: pal.palace_name.clone(),
        all_matching_branches: matching,
        palace_group: pg,
        flights: fls,
        has_ly_tam_on_lai_nhan: has_ly,
        has_huong_tam_on_lai_nhan: has_ht,
        is_tu_hoa_on_lai_nhan: is_tu,
        tu_hoa_class: th.tu_hoa_class,
        the_dung: ZiweiLaiNhanTheDungIR {
            the_palace_name: pal.palace_name.clone(),
            the_palace_group: pg,
            the_role_vi,
            dung_targets,
            noi_cung_flight_count: noi,
            ngoai_cung_flight_count: ngoai,
            summary_vi,
        },
    }
}

/// Complete multi-layer *Tứ Hóa* + *Phi Cung* + *Tự Hóa* + *Lai Nhân Cung* analysis.
#[allow(clippy::too_many_arguments)]
pub fn analyze_ziwei_multi_layer_sihua(
    ax: &ZiweiAxiomSpec,
    bp_ax: Option<&ZiweiAxiomSpec>,
    bz: &BaziAxiomSpec,
    canon_map: &HashMap<String, String>,
    chart: &ZiweiChartIR,
    temporal: &NormalizedBirthTemporal,
    opts: Option<&MultiLayerSihuaOptions>,
) -> ZiweiMultiLayerSihuaIR {
    let gv = opts.and_then(|o| o.geng_variant).unwrap_or_default();
    let nv = opts.and_then(|o| o.nham_variant).unwrap_or_default();
    let y_stem = temporal.pillars.lunar_year_pillar.stem_index as i64;
    let l_year = temporal.lunar_active.lunar_year;
    let ty = opts
        .and_then(|o| o.target_year)
        .or_else(|| chart.luu_nien.as_ref().map(|ln| ln.target_year));

    let dong_han = resolve_dong_han(bz, chart, l_year, ty);
    let ban_menh_sihua = resolve_sihua_placements(ax, bz, chart, y_stem, gv, nv);

    let mut dai_han_sihua = None;
    let mut luu_nien_sihua = Vec::new();
    let mut luu_nguyet_sihua = Vec::new();

    if let Some(target_y) = ty {
        let n_age = (target_y - l_year) as i64 + 1;
        if let Some(ref act) = dong_han.active_entry {
            dai_han_sihua = Some(ZiweiDaiHanSihuaIR {
                source_kind: DaiHanSourceKind::DongHan,
                palace_branch_index: act.branch_index,
                palace_branch_vi: act.branch_vi.clone(),
                palace_name: act.palace_name.clone(),
                stem_index: act.stem_index,
                stem_vi: act.stem_vi.clone(),
                start_age: act.nominal_age,
                end_age: act.nominal_age,
                transforms: resolve_sihua_placements(ax, bz, chart, act.stem_index as i64, gv, nv),
            });
        } else {
            let dx = chart
                .palaces
                .iter()
                .find(|p| n_age >= p.dai_han_start_age && n_age <= p.dai_han_end_age)
                .or_else(|| {
                    chart
                        .luu_nien
                        .as_ref()
                        .and_then(|ln| ln.active_dai_han_palace_branch)
                        .map(|b| &chart.palaces[b])
                });
            if let Some(p) = dx {
                dai_han_sihua = Some(ZiweiDaiHanSihuaIR {
                    source_kind: DaiHanSourceKind::DaiHan,
                    palace_branch_index: p.branch_index,
                    palace_branch_vi: p.branch_vi.clone(),
                    palace_name: p.palace_name.clone(),
                    stem_index: p.stem_index,
                    stem_vi: p.stem_vi.clone(),
                    start_age: p.dai_han_start_age,
                    end_age: p.dai_han_end_age,
                    transforms: resolve_sihua_placements(
                        ax,
                        bz,
                        chart,
                        p.stem_index as i64,
                        gv,
                        nv,
                    ),
                });
            }
        }

        let ty_stem = floor_mod(target_y as i64 - 4, 10) as i64;
        luu_nien_sihua = resolve_sihua_placements(ax, bz, chart, ty_stem, gv, nv);
        let n_es = chart
            .luu_nien
            .as_ref()
            .map(|ln| ln.nguyet_han.as_slice())
            .unwrap_or(&[]);
        for m in 1..=12usize {
            let m_stem = get_luu_nguyet_stem_index(ty_stem, m as i64, None);
            let b_idx = n_es
                .iter()
                .find(|e| e.lunar_month == m)
                .map(|e| e.branch_index)
                .unwrap_or_else(|| floor_mod(chart.menh_branch as i64 + (m as i64 - 1), 12) as usize);
            let pal = &chart.palaces[b_idx];
            luu_nguyet_sihua.push(ZiweiLuuNguyetSihuaIR {
                lunar_month: m,
                stem_index: m_stem,
                stem_vi: STEMS_VI[m_stem].to_string(),
                nguyet_han_branch_index: b_idx,
                nguyet_han_branch_vi: pal.branch_vi.clone(),
                nguyet_han_palace_name: pal.palace_name.clone(),
                transforms: resolve_sihua_placements(ax, bz, chart, m_stem as i64, gv, nv),
            });
        }
    }

    let mut luu_nhat_sihua = None;
    let mut luu_thoi_sihua = None;
    if let Some(ds_raw) = opts.and_then(|o| o.inquiry_day_stem_index) {
        let ds = floor_mod(ds_raw, 10) as usize;
        luu_nhat_sihua = Some(ZiweiLuuNhatSihuaIR {
            stem_index: ds,
            stem_vi: STEMS_VI[ds].to_string(),
            transforms: resolve_sihua_placements(ax, bz, chart, ds as i64, gv, nv),
        });
        if let Some(hb_raw) = opts.and_then(|o| o.inquiry_hour_branch) {
            let hb = floor_mod(hb_raw, 12) as usize;
            let hs = get_luu_thoi_stem_index(ds as i64, hb as i64);
            luu_thoi_sihua = Some(ZiweiLuuThoiSihuaIR {
                stem_index: hs,
                stem_vi: STEMS_VI[hs].to_string(),
                hour_branch: hb,
                hour_branch_vi: BRANCHES_VI[hb].to_string(),
                transforms: resolve_sihua_placements(ax, bz, chart, hs as i64, gv, nv),
            });
        }
    }

    let tu_hoa_by_branch: Vec<ZiweiPalaceTuHoaIR> = (0..12)
        .map(|b| detect_palace_tu_hoa(ax, bz, chart, b as i64, gv, nv))
        .collect();
    let matrix = build_phi_cung_matrix(ax, bz, chart, gv, nv, Some(&tu_hoa_by_branch));
    let lai_nhan_cung = resolve_lai_nhan_cung(
        ax,
        bp_ax,
        bz,
        canon_map,
        chart,
        y_stem,
        gv,
        nv,
        Some(&tu_hoa_by_branch),
        Some(&matrix.outbound_by_branch),
    );

    ZiweiMultiLayerSihuaIR {
        silo: chart.silo,
        geng_variant: gv,
        nham_variant: nv,
        lai_nhan_cung,
        dong_han,
        ban_menh_sihua,
        dai_han_sihua,
        luu_nien_sihua,
        luu_nguyet_sihua,
        luu_nhat_sihua,
        luu_thoi_sihua,
        tu_hoa_by_branch,
        incoming_phi_tinh_by_branch: matrix.inbound_by_branch,
        outbound_phi_tinh_by_branch: matrix.outbound_by_branch,
        phi_cung_matrix: matrix.matrix_12x12,
    }
}
