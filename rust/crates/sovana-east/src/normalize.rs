//! Axiom JSON parsers & normalizers matching `packages/kernel/src/normalize.ts`.

use crate::types::{
    BaziAxiomSpec, LiuyaoAxiomSpec, LiuyaoHexagramSpec, LiuyaoPhucThanReasonsSpec,
    ZiweiAxiomSpec, ZiweiPatternCatalogSpec, ZiweiPhiTinhMetaSpec, ZiweiSilo,
};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawZiweiAxiom {
    silo_id: Option<ZiweiSilo>,
    name_vi: String,
    palace_order_counter_clockwise: Vec<String>,
    sihua_by_stem: HashMap<String, [String; 4]>,
    brightness_levels: Vec<String>,
    major_star_brightness_by_branch: HashMap<String, Vec<String>>,
    minor_star_brightness_by_branch: Option<HashMap<String, Vec<Option<String>>>>,
    thai_tue_ring: Vec<String>,
    trang_sinh_stages: Option<Vec<String>>,
    trang_sinh_start_by_cuc: Option<HashMap<String, usize>>,
    trang_sinh_ring: Option<RawTrangSinhRing>,
    bac_sy_ring: Vec<String>,
    loc_ton_by_stem: Vec<usize>,
    thien_khoi_viet_by_stem: Vec<[usize; 2]>,
    menh_chu_by_branch: Vec<String>,
    than_chu_by_branch: Vec<String>,
    triet_by_stem_pair: HashMap<String, [usize; 2]>,
    phi_tinh_meta: Option<ZiweiPhiTinhMetaSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTrangSinhRing {
    stages: Option<Vec<String>>,
    names: Option<Vec<String>>,
    start_branch_by_cuc: Option<HashMap<String, usize>>,
    start_by_cuc: Option<HashMap<String, usize>>,
}

/// Parse and normalize a Ziwei axiom JSON buffer (`nam-phai.json`, `toan-thu.json`, or `bac-phai-phi-tinh.json`).
pub fn parse_ziwei_axiom(bytes: &[u8], expected_silo: ZiweiSilo) -> Result<ZiweiAxiomSpec, String> {
    let raw: RawZiweiAxiom =
        serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse Ziwei axiom: {e}"))?;

    let mut triet = HashMap::new();
    for (k, v) in raw.triet_by_stem_pair {
        let first = k
            .split(['/', ','])
            .next()
            .unwrap_or("")
            .trim()
            .parse::<usize>()
            .map_err(|e| format!("Invalid triet stem key '{k}': {e}"))?;
        triet.insert((first % 5).to_string(), v);
    }

    let mut minor_br = HashMap::new();
    if let Some(raw_minor) = raw.minor_star_brightness_by_branch {
        for (star, row) in raw_minor {
            let mapped = row
                .into_iter()
                .map(|entry| entry.filter(|s| !s.is_empty()))
                .collect();
            minor_br.insert(star, mapped);
        }
    }

    let (trang_sinh_stages, trang_sinh_start_by_cuc) = match (
        raw.trang_sinh_stages,
        raw.trang_sinh_start_by_cuc,
        raw.trang_sinh_ring,
    ) {
        (Some(stages), Some(starts), _) => (stages, starts),
        (_, raw_starts, Some(ring)) => {
            let stages = ring
                .stages
                .or(ring.names)
                .ok_or_else(|| "Missing trangSinhRing stages/names".to_string())?;
            let starts = ring
                .start_branch_by_cuc
                .or(ring.start_by_cuc)
                .or(raw_starts)
                .ok_or_else(|| "Missing trangSinhRing startBranchByCuc/startByCuc".to_string())?;
            (stages, starts)
        }
        _ => {
            return Err("Missing trangSinhStages and trangSinhRing in Ziwei axiom".to_string());
        }
    };

    Ok(ZiweiAxiomSpec {
        silo_id: raw.silo_id.unwrap_or(expected_silo),
        name_vi: raw.name_vi,
        palace_order_counter_clockwise: raw.palace_order_counter_clockwise,
        sihua_by_stem: raw.sihua_by_stem,
        brightness_levels: raw.brightness_levels,
        major_star_brightness_by_branch: raw.major_star_brightness_by_branch,
        minor_star_brightness_by_branch: minor_br,
        thai_tue_ring: raw.thai_tue_ring,
        trang_sinh_stages,
        trang_sinh_start_by_cuc,
        bac_sy_ring: raw.bac_sy_ring,
        loc_ton_by_stem: raw.loc_ton_by_stem,
        thien_khoi_viet_by_stem: raw.thien_khoi_viet_by_stem,
        menh_chu_by_branch: raw.menh_chu_by_branch,
        than_chu_by_branch: raw.than_chu_by_branch,
        triet_by_stem_pair: triet,
        phi_tinh_meta: raw.phi_tinh_meta,
    })
}

/// Parse `specs/axioms/bazi.json` from bytes.
pub fn parse_bazi_axiom(bytes: &[u8]) -> Result<BaziAxiomSpec, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse Bazi axiom: {e}"))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawHexagramsField {
    List(Vec<LiuyaoHexagramSpec>),
    Map(HashMap<String, LiuyaoHexagramSpec>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLiuyaoAxiom {
    hexagrams_by_bits: Option<Vec<LiuyaoHexagramSpec>>,
    hexagrams: Option<RawHexagramsField>,
    hexagrams_by_code: Option<RawHexagramsField>,
    six_beasts_by_day_stem: HashMap<String, Vec<String>>,
    branch_elements_vi: Option<Vec<String>>,
    season_strength_labels: Option<Vec<String>>,
    trang_sinh_by_element: Option<HashMap<String, Vec<usize>>>,
    #[serde(rename = "stage4LabelsVi")]
    stage4_labels_vi: Option<Vec<String>>,
    tien_than_pairs: Option<Vec<String>>,
    thoai_than_pairs: Option<Vec<String>>,
    transformation_labels: Option<Vec<String>>,
    phuc_than_reasons_vi: Option<LiuyaoPhucThanReasonsSpec>,
    summary_tag_labels: Option<Vec<String>>,
}

/// Parse and normalize `specs/axioms/liuyao.json` into 64 bit-indexed hexagrams.
pub fn parse_liuyao_axiom(bytes: &[u8]) -> Result<LiuyaoAxiomSpec, String> {
    let raw: RawLiuyaoAxiom = serde_json::from_slice(bytes)
        .map_err(|e| format!("Failed to parse Liuyao axiom: {e}"))?;

    let hexagrams_by_bits = if let Some(by_bits) = raw.hexagrams_by_bits {
        by_bits
    } else {
        let hs = raw
            .hexagrams
            .or(raw.hexagrams_by_code)
            .ok_or_else(|| "Missing hexagrams in Liuyao axiom".to_string())?;
        let items: Vec<LiuyaoHexagramSpec> = match hs {
            RawHexagramsField::List(v) => v,
            RawHexagramsField::Map(m) => m.into_values().collect(),
        };
        let mut slots: Vec<Option<LiuyaoHexagramSpec>> = vec![None; 64];
        for item in items {
            let idx = item.bits_index;
            if idx >= 64 {
                return Err(format!("Liuyao hexagram bitsIndex out of range: {idx}"));
            }
            slots[idx] = Some(item);
        }
        slots
            .into_iter()
            .enumerate()
            .map(|(i, opt)| opt.ok_or_else(|| format!("Missing Liuyao hexagram for bits {i}")))
            .collect::<Result<Vec<_>, _>>()?
    };

    Ok(LiuyaoAxiomSpec {
        hexagrams_by_bits,
        six_beasts_by_day_stem: raw.six_beasts_by_day_stem,
        branch_elements_vi: raw.branch_elements_vi,
        season_strength_labels: raw.season_strength_labels,
        trang_sinh_by_element: raw.trang_sinh_by_element,
        stage4_labels_vi: raw.stage4_labels_vi,
        tien_than_pairs: raw.tien_than_pairs,
        thoai_than_pairs: raw.thoai_than_pairs,
        transformation_labels: raw.transformation_labels,
        phuc_than_reasons_vi: raw.phuc_than_reasons_vi,
        summary_tag_labels: raw.summary_tag_labels,
    })
}

/// Parse `specs/axioms/ziwei-patterns.json` from bytes.
pub fn parse_ziwei_pattern_catalog(bytes: &[u8]) -> Result<ZiweiPatternCatalogSpec, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse Ziwei pattern catalog: {e}"))
}
