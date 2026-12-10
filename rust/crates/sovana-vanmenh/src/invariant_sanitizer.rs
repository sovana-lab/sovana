//! Pure-Rust 1:1 port of `vanmenh/api/_lib/invariantSanitizer.ts`.
//!
//! Algebraically projects a canonicalized BaziChartIR strictly to its 3 date-invariant pillars
//! (`[yearPillar, monthPillar, dayPillar]`) with zero contribution from the 4th (hour) pillar,
//! masks `NormalizedBirthTemporal` hour fields, and builds the masked Ziwei sheet for
//! unconfirmed birth-hour / `INVARIANT_INTERSECTION` mode.

use serde_json::{Map, Value, json};
use sovana_east::bazi::ELEMENTS_VI;
use sovana_east::types::{BaziAxiomSpec, ThanSatCategory};
use sovana_geo_time::{BRANCHES_VI, STEMS_VI, floor_mod, js_round};
use std::collections::BTreeSet;

const PHASE_BY_DIFF: [usize; 5] = [0, 2, 3, 4, 1];
const TV: &str = "THAN_VUONG";
const TN: &str = "THAN_NHUOC";
const CB: &str = "CAN_BANG";
const HH: &str = "HOP_HOA";
const HB: &str = "HOP_BAN";
const TH: &str = "TAM_HOP";
const THO: &str = "TAM_HOI";
const LX: &str = "LUC_XUNG";
const LH: &str = "LUC_HOP";
const LH_MAP: [usize; 12] = [0, 0, 1, 2, 3, 4, 5, 5, 4, 3, 2, 1];

#[derive(Clone)]
struct Slot {
    pos: String,
    stem: usize,
    branch: usize,
}

fn fmt_tpl(tpl: &str, args: &[&str]) -> String {
    let bytes = tpl.as_bytes();
    let mut out = String::with_capacity(tpl.len() + 32);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{'
            && i + 2 < bytes.len()
            && bytes[i + 2] == b'}'
            && bytes[i + 1].is_ascii_digit()
        {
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
fn str_of(v: i64) -> &'static str {
    if v >= 5200 {
        TV
    } else if v <= 4400 {
        TN
    } else {
        CB
    }
}

#[inline]
fn th_grp(b: usize) -> usize {
    [1, 2, 0, 3][b % 4]
}

fn category_str(c: ThanSatCategory) -> &'static str {
    match c {
        ThanSatCategory::Cat => "cat",
        ThanSatCategory::Hung => "hung",
        ThanSatCategory::Trung => "trung",
    }
}

fn req_obj<'a>(v: &'a Value, ctx: &str) -> Result<&'a Map<String, Value>, String> {
    v.as_object()
        .ok_or_else(|| format!("Expected JSON object for {ctx}"))
}

fn req_usize(v: &Value, key: &str) -> Result<usize, String> {
    v.get(key)
        .and_then(|x| x.as_u64())
        .map(|n| n as usize)
        .ok_or_else(|| format!("Missing unsigned integer field '{key}'"))
}

fn req_i64(v: &Value, key: &str) -> Result<i64, String> {
    v.get(key)
        .and_then(|x| x.as_i64())
        .ok_or_else(|| format!("Missing integer field '{key}'"))
}

fn req_str<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .ok_or_else(|| format!("Missing string field '{key}'"))
}

fn compute_phu_uc_3(
    dm_e: usize,
    cls: &str,
    s_arr: &[i64; 5],
    tpls: &std::collections::HashMap<String, String>,
) -> Value {
    let s_i = dm_e;
    let r_i = (dm_e + 4) % 5;
    let o_i = (dm_e + 1) % 5;
    let w_i = (dm_e + 2) % 5;
    let f_i = (dm_e + 3) % 5;

    let mut th_idx: Vec<usize> = (0..5).filter(|&i| s_arr[i] < 800).collect();
    th_idx.sort_by_key(|&i| s_arr[i]);

    let fav = |m: usize| -> bool {
        if cls == TV {
            m == o_i || m == w_i || m == f_i
        } else if cls == TN {
            m == r_i || m == s_i
        } else {
            true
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

    let a5 = [0usize, 1, 2, 3, 4];
    let method: &str;
    let d: usize;
    let h: usize;
    let ks: Vec<usize>;
    let t_key: &str;

    if let (Some(bs), Some(bm), Some(bt)) = (b_s, b_m, b_t) {
        method = "THONG_QUAN";
        d = bm;
        t_key = "thongQuan";
        if cls == TV {
            h = [bt, bs, o_i, w_i, f_i]
                .into_iter()
                .find(|&i| i != d && i != r_i && i != s_i)
                .unwrap_or(o_i);
            ks = vec![r_i, s_i];
        } else if cls == TN {
            h = [bt, bs, r_i, s_i]
                .into_iter()
                .find(|&i| i != d && i != f_i && i != w_i && i != o_i)
                .unwrap_or(r_i);
            ks = desc(vec![f_i, w_i, o_i]).into_iter().take(2).collect();
        } else {
            let st = if s_arr[bs] >= s_arr[bt] { bs } else { bt };
            h = if st == bs { bt } else { bs };
            let rem = desc(
                a5.into_iter()
                    .filter(|&i| i != d && i != h && i != st)
                    .collect(),
            );
            ks = if !rem.is_empty() && s_arr[rem[0]] >= 2000 {
                vec![st, rem[0]]
            } else {
                vec![st]
            };
        }
    } else if cls == TV {
        method = "PHU_UC";
        t_key = "vuong";
        d = if (s_arr[r_i] >= 2500 && s_arr[o_i] < 1200) || s_arr[o_i] < 800 {
            o_i
        } else {
            desc(vec![o_i, w_i, f_i])[0]
        };
        h = if d == o_i {
            w_i
        } else if d == w_i {
            o_i
        } else {
            w_i
        };
        ks = vec![r_i, s_i];
    } else if cls == TN {
        method = "PHU_UC";
        t_key = "nhuoc";
        d = if s_arr[w_i] >= 2600 && s_arr[s_i] <= s_arr[r_i] {
            s_i
        } else {
            r_i
        };
        h = if d == r_i { s_i } else { r_i };
        ks = desc(vec![f_i, w_i, o_i]).into_iter().take(2).collect();
    } else {
        method = "CAN_BANG_DIEU_TIET";
        t_key = "canBang";
        let mut rk = [o_i, w_i, r_i, f_i];
        rk.sort_by_key(|&i| s_arr[i]);
        d = rk[0];
        h = rk[1];
        ks = vec![desc(a5.into_iter().filter(|&i| i != d && i != h).collect())[0]];
    }

    let du = ELEMENTS_VI[d];
    let hy = ELEMENTS_VI[h];
    let ky: Vec<&str> = ks.iter().map(|&i| ELEMENTS_VI[i]).collect();
    let ky_joined = ky.join(", ");
    let th_vi: Vec<&str> = th_idx.iter().map(|&i| ELEMENTS_VI[i]).collect();
    let tpl = tpls.get(t_key).map(|s| s.as_str()).unwrap_or("");
    let summary_vi = fmt_tpl(tpl, &[du, hy, &ky_joined]);

    json!({
        "method": method,
        "dungThanElementVi": du,
        "hyThanElementVi": hy,
        "kyThanElementsVi": ky,
        "thieuHanhElementsVi": th_vi,
        "summaryVi": summary_vi,
    })
}

fn compute_than_sat_3(
    fps3: [&Value; 3],
    dm: usize,
    yb: usize,
    mb: usize,
    db: usize,
    ax: &BaziAxiomSpec,
) -> Result<Value, String> {
    let Some(cat) = ax.than_sat_catalog.as_ref() else {
        return Ok(json!([]));
    };

    struct PillarRef<'a> {
        position: &'a str,
        branch: usize,
        branch_vi: &'a str,
        label_vi: &'a str,
    }

    let mut prefs: Vec<PillarRef<'_>> = Vec::with_capacity(3);
    let mut bm: u32 = 0;
    for p in fps3 {
        let pillar = p
            .get("pillar")
            .ok_or_else(|| "Missing pillar in fps3".to_string())?;
        let branch = req_usize(pillar, "branchIndex")?;
        let branch_vi = req_str(pillar, "branchVi")?;
        let label_vi = req_str(pillar, "labelVi")?;
        let position = req_str(p, "position")?;
        bm |= 1u32 << branch;
        prefs.push(PillarRef {
            position,
            branch,
            branch_vi,
            label_vi,
        });
    }

    let mut out: Vec<Value> = Vec::new();
    let dp = &prefs[2];
    if cat.khoi_cuong_labels.iter().any(|l| l == dp.label_vi) {
        out.push(json!({
            "nameVi": "Khôi Cương",
            "pillarPositions": ["day"],
            "branchesVi": [dp.branch_vi],
            "category": "trung",
            "meaningVi": cat.khoi_cuong_meaning_vi,
        }));
    }

    let mut add = |name_vi: &str, t0: usize, t1: Option<usize>, category: &str, meaning_vi: &str| {
        let mask = (1u32 << t0) | t1.map(|x| 1u32 << x).unwrap_or(0);
        if (bm & mask) == 0 {
            return;
        }
        let mut pos: Vec<&str> = Vec::new();
        let mut br_vi: Vec<&str> = Vec::new();
        for p in &prefs {
            if p.branch == t0 || t1 == Some(p.branch) {
                pos.push(p.position);
                if !br_vi.contains(&p.branch_vi) {
                    br_vi.push(p.branch_vi);
                }
            }
        }
        out.push(json!({
            "nameVi": name_vi,
            "pillarPositions": pos,
            "branchesVi": br_vi,
            "category": category,
            "meaningVi": meaning_vi,
        }));
    };

    for (i, (nm, ctg, rows, mng)) in cat.by_stem.iter().enumerate() {
        let r = &rows[dm];
        let t0 = r[0];
        let t1 = r.get(1).copied();
        add(nm, t0, t1, category_str(*ctg), mng);
        if i == 6 {
            let ty_b = floor_mod(mb as i64 - 1, 12) as usize;
            add("Thiên Y", ty_b, None, "cat", &cat.thien_y_meaning_vi);
        }
    }

    let yg = th_grp(yb);
    let dg = th_grp(db);
    for (nm, ctg, row, mng) in &cat.by_tam_hop {
        add(nm, row[yg], Some(row[dg]), category_str(*ctg), mng);
    }

    Ok(Value::Array(out))
}

fn detect_inter_3(slots: &[Slot], mb: usize, ax: &BaziAxiomSpec, focus: Option<&str>) -> Value {
    let Some(ic) = ax.interactions_catalog.as_ref() else {
        return json!({
            "stemInteractions": [],
            "branchInteractions": [],
            "summaryTags": [],
        });
    };
    let b_els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);

    let mut s_cnt = [0usize; 10];
    let mut br_mask: u32 = 0;
    for s in slots {
        if s.stem < 10 {
            s_cnt[s.stem] += 1;
        }
        if s.branch < 12 {
            br_mask |= 1u32 << s.branch;
        }
    }

    let mut stem_interactions: Vec<Value> = Vec::new();
    let mut branch_interactions: Vec<Value> = Vec::new();
    let mut th_mask: u32 = 0;
    let mut tag_set: BTreeSet<&str> = BTreeSet::new();

    let mut tri = |b0: usize,
                   b1: usize,
                   b2: usize,
                   el: &str,
                   kind: &'static str,
                   subtype: Option<&str>,
                   el_idx: Option<usize>| {
        let m = (1u32 << b0) | (1u32 << b1) | (1u32 << b2);
        if (br_mask & m) != m {
            return;
        }
        let Some(f0) = slots.iter().find(|s| s.branch == b0) else {
            return;
        };
        let Some(f1) = slots.iter().find(|s| s.branch == b1) else {
            return;
        };
        let Some(f2) = slots.iter().find(|s| s.branch == b2) else {
            return;
        };
        if let Some(fc) = focus {
            if f0.pos != fc && f1.pos != fc && f2.pos != fc {
                return;
            }
        }
        if kind == TH {
            if let Some(idx) = el_idx {
                th_mask |= 1u32 << idx;
            }
        }
        let mb_el = b_els.get(mb).map(|s| s.as_str()).unwrap_or("");
        let hoa = if mb == b0 || mb == b1 || mb == b2 || mb_el == el {
            HH
        } else {
            HB
        };
        tag_set.insert(kind);
        branch_interactions.push(json!({
            "kind": kind,
            "positions": [f0.pos, f1.pos, f2.pos],
            "branchesVi": [BRANCHES_VI[b0], BRANCHES_VI[b1], BRANCHES_VI[b2]],
            "resultElementVi": el,
            "altElementVi": Value::Null,
            "hoaStatus": hoa,
            "subtype": subtype,
            "overriddenByLucHop": false,
        }));
    };

    for (ti, (b0, b1, b2, el)) in ic.tam_hop.iter().enumerate().take(4) {
        tri(*b0, *b1, *b2, el, TH, None, Some(ti));
    }
    for (b0, b1, b2, el, sub) in &ic.tam_hoi {
        tri(*b0, *b1, *b2, el, THO, Some(sub.as_str()), None);
    }

    let m_el = b_els.get(mb).map(|s| s.as_str()).unwrap_or("");
    let luc_xung_subs = ic.luc_xung_subs.as_deref().unwrap_or(&[]);
    let ban_tam_hop_subs = ic.ban_tam_hop_subs.as_deref().unwrap_or(&[]);

    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            let a = &slots[i];
            let b = &slots[j];
            if let Some(fc) = focus {
                if a.pos != fc && b.pos != fc {
                    continue;
                }
            }
            let is_adjacent = focus.is_some() || j == i + 1;
            let pos = [&a.pos, &b.pos];
            let s1 = a.stem;
            let s2 = b.stem;
            let b1 = a.branch;
            let b2 = b.branch;
            let br = [BRANCHES_VI[b1], BRANCHES_VI[b2]];

            let s_diff = s1.abs_diff(s2);
            if s_diff == 5 {
                let h = &ic.ngu_hop[s1.min(s2)];
                tag_set.insert("NGU_HOP");
                let hoa_status = if s_cnt[h.0] + s_cnt[h.1] >= 3 {
                    "TRANH_HOP"
                } else if is_adjacent && h.4.contains(&mb) {
                    HH
                } else {
                    HB
                };
                stem_interactions.push(json!({
                    "kind": "NGU_HOP",
                    "positions": pos,
                    "stemsVi": [STEMS_VI[s1], STEMS_VI[s2]],
                    "classicalNameVi": h.3,
                    "resultElementVi": h.2,
                    "hoaStatus": hoa_status,
                    "isAdjacent": is_adjacent,
                }));
            } else if s_diff == 6 {
                tag_set.insert("THIEN_CAN_XUNG");
                stem_interactions.push(json!({
                    "kind": "THIEN_CAN_XUNG",
                    "positions": pos,
                    "stemsVi": [STEMS_VI[s1], STEMS_VI[s2]],
                    "classicalNameVi": "Thiên Can Tương Xung",
                    "resultElementVi": Value::Null,
                    "hoaStatus": Value::Null,
                    "isAdjacent": is_adjacent,
                }));
            }

            let mut push_b = |kind: &'static str,
                              res: Option<&str>,
                              alt: Option<&str>,
                              hoa: Option<&str>,
                              sub: Option<&str>,
                              over: bool| {
                tag_set.insert(kind);
                branch_interactions.push(json!({
                    "kind": kind,
                    "positions": pos,
                    "branchesVi": br,
                    "resultElementVi": res,
                    "altElementVi": alt,
                    "hoaStatus": hoa,
                    "subtype": sub,
                    "overriddenByLucHop": over,
                }));
            };

            if (b1 + b2) % 12 == 1 {
                let lh = &ic.luc_hop[LH_MAP[b1]];
                let hoa = if m_el == lh.2
                    || lh.3.as_deref().map(|alt| m_el == alt).unwrap_or(false)
                {
                    HH
                } else {
                    HB
                };
                push_b(LH, Some(lh.2.as_str()), lh.3.as_deref(), Some(hoa), None, false);
            }
            if (b1 + 6) % 12 == b2 {
                let sub = luc_xung_subs.get(b1 % 3).map(|s| s.as_str());
                push_b(LX, None, None, None, sub, false);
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
                    let sub = ban_tam_hop_subs.get(sub_idx).map(|s| s.as_str());
                    push_b("BAN_TAM_HOP", Some(th.3.as_str()), None, None, sub, false);
                }
            }
            let hinh = if b1 == b2 {
                if b1 == 4 || b1 == 6 || b1 == 9 || b1 == 11 {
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
            if let Some(h) = hinh {
                push_b("TAM_HINH", None, None, None, Some(h), false);
            }
            if (b1 + b2) % 12 == 7 {
                push_b("LUC_HAI", None, None, None, None, false);
            }
            if b2 == (b1 + if !b1.is_multiple_of(2) { 3 } else { 9 }) % 12 {
                push_b("TUONG_PHA", None, None, None, None, (b1 + b2) % 12 == 1);
            }
        }
    }

    let summary_tags: Vec<&str> = tag_set.into_iter().collect();
    json!({
        "stemInteractions": stem_interactions,
        "branchInteractions": branch_interactions,
        "summaryTags": summary_tags,
    })
}

/// Algebraically projects a canonicalized `BaziChartIR` JSON strictly to its 3 date-invariant pillars
/// `[yearPillar, monthPillar, dayPillar]` with ZERO contribution from the 4th (hour) pillar.
pub fn project_invariant_three_pillar_bazi(
    bazi_json: &str,
    ax: &BaziAxiomSpec,
) -> Result<String, String> {
    let mut b_val: Value =
        serde_json::from_str(bazi_json).map_err(|e| format!("Invalid BaziChartIR JSON: {e}"))?;
    let b_obj = req_obj(&b_val, "BaziChartIR")?;

    let year_pillar = b_obj
        .get("yearPillar")
        .ok_or_else(|| "Missing yearPillar".to_string())?
        .clone();
    let month_pillar = b_obj
        .get("monthPillar")
        .ok_or_else(|| "Missing monthPillar".to_string())?
        .clone();
    let day_pillar = b_obj
        .get("dayPillar")
        .ok_or_else(|| "Missing dayPillar".to_string())?
        .clone();

    let fps3 = [&year_pillar, &month_pillar, &day_pillar];
    let dm_stem = req_usize(&b_val, "dayMasterStemIndex")?;
    let dm_e = dm_stem >> 1;
    let dm_el_vi = ELEMENTS_VI[dm_e];
    let y_br = req_usize(
        year_pillar
            .get("pillar")
            .ok_or_else(|| "Missing yearPillar.pillar".to_string())?,
        "branchIndex",
    )?;
    let m_br = req_usize(
        month_pillar
            .get("pillar")
            .ok_or_else(|| "Missing monthPillar.pillar".to_string())?,
        "branchIndex",
    )?;
    let d_br = req_usize(
        day_pillar
            .get("pillar")
            .ok_or_else(|| "Missing dayPillar.pillar".to_string())?,
        "branchIndex",
    )?;

    let b_els = ax.branch_elements_vi.as_deref().unwrap_or(&[]);

    let mut raw_e = [0i64; 5];
    for p in fps3 {
        let pillar = p
            .get("pillar")
            .ok_or_else(|| "Missing pillar".to_string())?;
        let se = req_usize(pillar, "stemIndex")? >> 1;
        raw_e[se] += 1_000_000;
        if let Some(hidden) = p.get("hiddenStems").and_then(|v| v.as_array()) {
            for h in hidden {
                let he = req_usize(h, "stemIndex")? >> 1;
                let w_bps = req_i64(h, "weightBps")?;
                let mult = ax
                    .seasonal_multiplier_bps
                    .get(ELEMENTS_VI[he])
                    .and_then(|row| row.get(m_br))
                    .copied()
                    .unwrap_or(1000);
                raw_e[he] += w_bps * mult;
            }
        }
    }

    let tot: i64 = raw_e.iter().sum();
    if tot <= 0 {
        return Err("Total 3-pillar element score must be positive".to_string());
    }
    let r_i = (dm_e + 4) % 5;
    let o_i = (dm_e + 1) % 5;
    let w_i = (dm_e + 2) % 5;
    let f_i = (dm_e + 3) % 5;

    let day_master_score_bps =
        js_round(((raw_e[dm_e] + raw_e[r_i]) as f64 * 10_000.0) / tot as f64);
    let strength_class = str_of(day_master_score_bps);

    let mut s_arr = [0i64; 5];
    let mut element_scores_bps = Map::new();
    for i in 0..5 {
        let v = js_round((raw_e[i] as f64 * 10_000.0) / tot as f64);
        s_arr[i] = v;
        element_scores_bps.insert(ELEMENTS_VI[i].to_string(), json!(v));
    }

    let empty_tpls = std::collections::HashMap::new();
    let phu_uc_dung_than = compute_phu_uc_3(
        dm_e,
        strength_class,
        &s_arr,
        ax.phu_uc_templates_vi.as_ref().unwrap_or(&empty_tpls),
    );
    let than_sat = compute_than_sat_3(fps3, dm_stem, y_br, m_br, d_br, ax)?;

    let mut n_slots_3: Vec<Slot> = Vec::with_capacity(3);
    for p in fps3 {
        let pillar = p
            .get("pillar")
            .ok_or_else(|| "Missing pillar".to_string())?;
        n_slots_3.push(Slot {
            pos: req_str(p, "position")?.to_string(),
            stem: req_usize(pillar, "stemIndex")?,
            branch: req_usize(pillar, "branchIndex")?,
        });
    }
    let interactions = detect_inter_3(&n_slots_3, m_br, ax, None);

    let m_el_str = b_els.get(m_br).map(|s| s.as_str()).unwrap_or("");
    let m_ei = ELEMENTS_VI
        .iter()
        .position(|&e| e == m_el_str)
        .unwrap_or(0);
    let phase_idx = PHASE_BY_DIFF[floor_mod(m_ei as i64 - dm_e as i64, 5) as usize];
    let dac_lenh = phase_idx <= 1;

    let stg = ax.trang_sinh_stages_vi.as_deref().unwrap_or(&[]);
    let stg0 = stg.first().map(|s| s.as_str()).unwrap_or("");
    let stg3 = stg.get(3).map(|s| s.as_str()).unwrap_or("");
    let stg4 = stg.get(4).map(|s| s.as_str()).unwrap_or("");

    let mut rooted_positions: Vec<String> = Vec::new();
    let mut exp_sup: usize = 0;
    for (i, p) in fps3.iter().enumerate() {
        let pillar = p
            .get("pillar")
            .ok_or_else(|| "Missing pillar".to_string())?;
        let pe = req_usize(pillar, "stemIndex")? >> 1;
        if i != 2 && (pe == dm_e || pe == r_i) {
            exp_sup += 1;
        }
        let has_hidden_root = p
            .get("hiddenStems")
            .and_then(|v| v.as_array())
            .map(|hs| {
                hs.iter().any(|h| {
                    let h_stem = h.get("stemIndex").and_then(|x| x.as_u64()).unwrap_or(99) as usize;
                    let h_w = h.get("weightBps").and_then(|x| x.as_i64()).unwrap_or(0);
                    (h_stem >> 1) == dm_e && h_w >= 300
                })
            })
            .unwrap_or(false);
        let ts_vi = p.get("trangSinhVi").and_then(|v| v.as_str()).unwrap_or("");
        if has_hidden_root || ts_vi == stg0 || ts_vi == stg3 || ts_vi == stg4 {
            rooted_positions.push(req_str(p, "position")?.to_string());
        }
    }

    let dac_dia = !rooted_positions.is_empty();
    let support_score_bps = s_arr[dm_e] + s_arr[r_i];
    let sc_out = s_arr[o_i];
    let sc_wlt = s_arr[w_i];
    let sc_off = s_arr[f_i];
    let tiet_hao_khac_score_bps = sc_out + sc_wlt + sc_off;
    let dac_tro = exp_sup >= 1 || support_score_bps >= 4500;

    let mut adj: i64 = 0;
    let is_sup = |el: Option<&str>| -> bool { el == Some(dm_el_vi) || el == Some(ELEMENTS_VI[r_i]) };
    if let Some(sis) = interactions
        .get("stemInteractions")
        .and_then(|v| v.as_array())
    {
        for si in sis {
            if si.get("hoaStatus").and_then(|v| v.as_str()) == Some(HH) {
                adj += if is_sup(si.get("resultElementVi").and_then(|v| v.as_str())) {
                    300
                } else {
                    -200
                };
            }
        }
    }
    if let Some(bis) = interactions
        .get("branchInteractions")
        .and_then(|v| v.as_array())
    {
        for bi in bis {
            let kind = bi.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            let res = bi.get("resultElementVi").and_then(|v| v.as_str());
            let hoa = bi.get("hoaStatus").and_then(|v| v.as_str());
            if kind == TH || kind == THO {
                adj += if is_sup(res) { 400 } else { -250 };
            } else if kind == LH && hoa == Some(HH) {
                adj += if is_sup(res) { 250 } else { -150 };
            } else if kind == LX {
                let hits_root = bi
                    .get("positions")
                    .and_then(|v| v.as_array())
                    .map(|ps| {
                        ps.iter().any(|p| {
                            p.as_str()
                                .map(|s| rooted_positions.iter().any(|r| r == s))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
                if hits_root {
                    adj -= 100;
                }
            }
        }
    }
    adj = adj.clamp(-1200, 1200);
    let eff_bps = (day_master_score_bps + adj).clamp(0, 10_000);

    let sp = if !dac_lenh && !dac_dia && exp_sup == 0 && eff_bps <= 2200 {
        if sc_wlt >= sc_off && sc_wlt >= sc_out && sc_wlt >= 4200 {
            "TONG_TAI"
        } else if sc_off >= sc_wlt && sc_off >= sc_out && sc_off >= 4200 {
            "TONG_SAT"
        } else if sc_out >= 4200 {
            "TONG_NHI"
        } else {
            "NONE"
        }
    } else if eff_bps >= 8500 && sc_off <= 400 {
        "TONG_VUONG"
    } else if dac_lenh && eff_bps >= 7800 && sc_off <= 800 {
        "CHUYEN_VUONG"
    } else {
        "NONE"
    };

    let month_phase_vi = ax
        .month_phase_by_diff
        .as_deref()
        .and_then(|v| v.get(phase_idx))
        .map(|s| s.as_str())
        .unwrap_or("");
    let special_pattern_label_vi = ax
        .special_pattern_labels_vi
        .as_ref()
        .and_then(|m| m.get(sp))
        .map(|s| s.as_str())
        .unwrap_or(sp);

    let strength_breakdown = json!({
        "dacLenh": dac_lenh,
        "monthPhaseVi": month_phase_vi,
        "dacDia": dac_dia,
        "rootedPositions": rooted_positions,
        "dacTro": dac_tro,
        "supportScoreBps": support_score_bps,
        "tietHaoKhacScoreBps": tiet_hao_khac_score_bps,
        "interactionAdjustmentBps": adj,
        "effectiveDayMasterScoreBps": eff_bps,
        "effectiveStrengthClass": str_of(eff_bps),
        "specialPattern": sp,
        "specialPatternLabelVi": special_pattern_label_vi,
    });

    let mut dh_el_vis: Vec<&str> = Vec::new();
    let dieu_hau_primary_stems_vi = b_obj
        .get("dieuHau")
        .and_then(|d| d.get("primaryGodStemsVi"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    if let Some(idxs) = b_obj
        .get("dieuHau")
        .and_then(|d| d.get("primaryGodStemIndices"))
        .and_then(|v| v.as_array())
    {
        for idx_v in idxs {
            if let Some(i) = idx_v.as_u64() {
                let el = ELEMENTS_VI[(i as usize) >> 1];
                if !dh_el_vis.contains(&el) {
                    dh_el_vis.push(el);
                }
            }
        }
    }

    let syn = ax.synthesis_templates_vi.as_ref();
    let syn_get = |k: &str| -> &str {
        syn.and_then(|m| m.get(k)).map(|s| s.as_str()).unwrap_or("")
    };

    let pu_method = phu_uc_dung_than
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("PHU_UC");
    let pu_du = phu_uc_dung_than
        .get("dungThanElementVi")
        .and_then(|v| v.as_str())
        .unwrap_or(dm_el_vi);
    let pu_hy = phu_uc_dung_than
        .get("hyThanElementVi")
        .and_then(|v| v.as_str())
        .unwrap_or(dm_el_vi);
    let pu_ky: Vec<&str> = phu_uc_dung_than
        .get("kyThanElementsVi")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    let mut p_mode = "PHU_UC_PRIMARY";
    let mut s_d = pu_du;
    let mut s_h = pu_hy;
    let mut s_k: Vec<&str> = pu_ky;
    let sum: String = if sp != "NONE" {
        p_mode = "TONG_CACH";
        let ts = ax
            .interactions_catalog
            .as_ref()
            .and_then(|ic| ic.tong_spec.as_ref())
            .and_then(|m| m.get(sp))
            .ok_or_else(|| format!("Missing tongSpec for {sp}"))?;
        s_d = ELEMENTS_VI[(dm_e + ts[0]) % 5];
        s_h = ELEMENTS_VI[(dm_e + ts[1]) % 5];
        s_k = vec![ELEMENTS_VI[(dm_e + ts[2]) % 5], ELEMENTS_VI[(dm_e + ts[3]) % 5]];
        let sk_joined = s_k.join(", ");
        fmt_tpl(
            syn_get("tongCach"),
            &[special_pattern_label_vi, s_d, s_h, &sk_joined],
        )
    } else if dh_el_vis.contains(&s_d) {
        p_mode = "CONVERGENT";
        if dh_el_vis.len() > 1 && !s_k.contains(&dh_el_vis[1]) && dh_el_vis[1] != s_d {
            s_h = dh_el_vis[1];
        }
        fmt_tpl(syn_get("convergent"), &[s_d, pu_method, s_h])
    } else if matches!(m_br, 11 | 0 | 1 | 5 | 6 | 7)
        && !dh_el_vis.is_empty()
        && pu_method != "THONG_QUAN"
    {
        p_mode = "DIEU_HAU_PRIMARY";
        s_d = dh_el_vis[0];
        s_h = pu_du;
        s_k.retain(|&e| e != s_d);
        fmt_tpl(syn_get("dieuHauPrimary"), &[s_d, s_h])
    } else {
        if !dh_el_vis.is_empty() && dh_el_vis[0] != s_d && !s_k.contains(&dh_el_vis[0]) {
            s_h = dh_el_vis[0];
        }
        fmt_tpl(
            syn_get("phuUcPrimary"),
            &[s_d, dh_el_vis.first().copied().unwrap_or(s_h)],
        )
    };

    let nhan_than = ELEMENTS_VI
        .iter()
        .copied()
        .find(|&e| e != s_d && e != s_h && !s_k.contains(&e))
        .or_else(|| ELEMENTS_VI.iter().copied().find(|&e| e != s_d))
        .unwrap_or(dm_el_vi);

    let thong_quan_el = if pu_method == "THONG_QUAN" {
        Value::String(pu_du.to_string())
    } else {
        Value::Null
    };

    let dung_than_synthesis = json!({
        "priorityMode": p_mode,
        "dungThanElementVi": s_d,
        "hyThanElementVi": s_h,
        "nhanThanElementVi": nhan_than,
        "kyThanElementsVi": s_k,
        "dieuHauPrimaryStemsVi": dieu_hau_primary_stems_vi,
        "thongQuanElementVi": thong_quan_el,
        "specialPattern": sp,
        "benhDuocSummaryVi": sum,
    });

    // Update luuNien & luuNguyet if present
    let mut new_luu_nien = b_obj.get("luuNien").cloned().unwrap_or(Value::Null);
    let mut new_luu_nguyet = b_obj.get("luuNguyet").cloned().unwrap_or_else(|| json!([]));

    if let Some(ln_obj) = new_luu_nien.as_object_mut() {
        let mut ln_slots_3 = n_slots_3.clone();
        if let Some(dv) = ln_obj
            .get("activeDaiVanPillar")
            .and_then(|v| v.as_object())
        {
            if let (Some(st), Some(br)) = (
                dv.get("stemIndex").and_then(|v| v.as_u64()),
                dv.get("branchIndex").and_then(|v| v.as_u64()),
            ) {
                ln_slots_3.push(Slot {
                    pos: "dai_van".to_string(),
                    stem: st as usize,
                    branch: br as usize,
                });
            }
        }
        let ln_pillar = ln_obj
            .get("pillar")
            .ok_or_else(|| "Missing luuNien.pillar".to_string())?;
        ln_slots_3.push(Slot {
            pos: "luu_nien".to_string(),
            stem: req_usize(ln_pillar, "stemIndex")?,
            branch: req_usize(ln_pillar, "branchIndex")?,
        });
        ln_obj.insert(
            "interactions".to_string(),
            detect_inter_3(&ln_slots_3, m_br, ax, Some("luu_nien")),
        );

        if let Some(lny_arr) = new_luu_nguyet.as_array_mut() {
            for m_val in lny_arr.iter_mut() {
                if let Some(m_obj) = m_val.as_object_mut() {
                    let mp = m_obj
                        .get("pillar")
                        .ok_or_else(|| "Missing luuNguyet[].pillar".to_string())?;
                    let mut m_slots = ln_slots_3.clone();
                    m_slots.push(Slot {
                        pos: "luu_nguyet".to_string(),
                        stem: req_usize(mp, "stemIndex")?,
                        branch: req_usize(mp, "branchIndex")?,
                    });
                    m_obj.insert(
                        "interactions".to_string(),
                        detect_inter_3(&m_slots, m_br, ax, Some("luu_nguyet")),
                    );
                }
            }
        }
    }

    let masked_hour_pillar = json!({
        "position": "hour",
        "pillar": {
            "stemIndex": -1,
            "branchIndex": -1,
            "stemVi": "Chưa rõ",
            "branchVi": "Chưa khóa giờ",
            "labelVi": "Chưa khóa giờ",
        },
        "stemElementVi": "—",
        "branchElementVi": "—",
        "stemTenGod": "",
        "hiddenStems": [],
        "napAmVi": "Chờ khóa giờ sinh",
        "napAmElementVi": "—",
        "trangSinhVi": "",
        "tuanKhongBranches": [-1, -1],
        "tuanKhongVi": ["—", "—"],
    });

    let out_obj = b_val.as_object_mut().expect("verified object");
    out_obj.insert("hourPillar".to_string(), masked_hour_pillar);
    out_obj.insert("dayMasterScoreBps".to_string(), json!(day_master_score_bps));
    out_obj.insert("strengthClass".to_string(), json!(strength_class));
    out_obj.insert(
        "elementScoresBps".to_string(),
        Value::Object(element_scores_bps),
    );
    out_obj.insert("phuUcDungThan".to_string(), phu_uc_dung_than);
    out_obj.insert("thanSat".to_string(), than_sat);
    out_obj.insert("interactions".to_string(), interactions);
    out_obj.insert("strengthBreakdown".to_string(), strength_breakdown);
    out_obj.insert("dungThanSynthesis".to_string(), dung_than_synthesis);
    out_obj.insert("luuNien".to_string(), new_luu_nien);
    out_obj.insert("luuNguyet".to_string(), new_luu_nguyet);

    serde_json::to_string(&b_val).map_err(|e| format!("Failed to serialize BaziChartIR: {e}"))
}

/// Strips all hour/minute/shichen fields from `NormalizedBirthTemporal` on the wire while retaining
/// canonical numeric longitudeCorrectionMs / eotMs / totalCorrectionMs.
pub fn mask_temporal_for_invariant(
    temporal_json: &str,
    year: i32,
    month: u32,
    day: u32,
) -> Result<String, String> {
    let mut t_val: Value = serde_json::from_str(temporal_json)
        .map_err(|e| format!("Invalid NormalizedBirthTemporal JSON: {e}"))?;
    let t_obj = t_val
        .as_object_mut()
        .ok_or_else(|| "Expected JSON object for NormalizedBirthTemporal".to_string())?;

    let date_only_iso = format!("{year:04}-{month:02}-{day:02}");

    if let Some(ie) = t_obj.get_mut("inputEcho").and_then(|v| v.as_object_mut()) {
        ie.insert("isoWallClock".to_string(), json!(date_only_iso));
    }

    if let Some(tst) = t_obj
        .get_mut("trueSolarTime")
        .and_then(|v| v.as_object_mut())
    {
        tst.insert("hour".to_string(), json!(-1));
        tst.insert("minute".to_string(), json!(-1));
        tst.insert("second".to_string(), json!(-1));
        tst.insert("formattedTime".to_string(), json!("Chưa khóa giờ"));
        tst.insert("shichenBranch".to_string(), json!(-1));
        tst.insert("shichenBranchVi".to_string(), json!("Chưa khóa giờ"));
        tst.insert("isLateZi".to_string(), json!(false));
        tst.insert("secondsToShichenBoundary".to_string(), json!(0));
        tst.insert("secondsToMidnightBoundary".to_string(), json!(0));
    }

    if let Some(pillars) = t_obj.get_mut("pillars").and_then(|v| v.as_object_mut()) {
        pillars.insert(
            "hourPillar".to_string(),
            json!({
                "stemIndex": -1,
                "branchIndex": -1,
                "stemVi": "Chưa rõ",
                "branchVi": "Chưa khóa giờ",
                "labelVi": "Chưa khóa giờ",
            }),
        );
    }

    if let Some(unc) = t_obj.get_mut("uncertainty").and_then(|v| v.as_object_mut()) {
        unc.insert("isShichenBoundaryAmbiguous".to_string(), json!(false));
        unc.insert("secondsToShichenBoundary".to_string(), json!(0));
        unc.insert("candidateShichenBranches".to_string(), json!([]));
    }

    serde_json::to_string(&t_val)
        .map_err(|e| format!("Failed to serialize masked temporal: {e}"))
}

/// Builds the canonical masked Ziwei sheet when hour is unconfirmed or `INVARIANT_INTERSECTION`.
pub fn build_masked_ziwei_sheet(params_json: &str) -> Result<String, String> {
    let p: Value = serde_json::from_str(params_json)
        .map_err(|e| format!("Invalid masked Ziwei sheet params JSON: {e}"))?;
    let silo = req_str(&p, "silo")?;
    let silo_label_vi = req_str(&p, "siloLabelVi")?;
    let geng_sihua_variant = req_str(&p, "gengSihuaVariant")?;
    let yin_yang_label_vi = req_str(&p, "yinYangLabelVi")?;
    let nap_am_vi = req_str(&p, "napAmVi")?;
    let target_year = req_i64(&p, "targetYear")?;
    let year_can_chi_vi = req_str(&p, "yearCanChiVi")?;
    let nominal_age = req_i64(&p, "nominalAge")?;

    let sheet = json!({
        "silo": silo,
        "siloLabelVi": silo_label_vi,
        "gengSihuaVariant": geng_sihua_variant,
        "isInvariantMasked": true,
        "yinYangLabelVi": yin_yang_label_vi,
        "amDuongLyVi": "Chưa khóa giờ sinh",
        "menhCucRelationVi": "",
        "cucNumber": 0,
        "cucNameVi": "Chưa khóa giờ sinh",
        "napAmVi": nap_am_vi,
        "menhBranch": -1,
        "thanBranch": -1,
        "menhChu": "Chưa khóa giờ",
        "thanChu": "Chưa khóa giờ",
        "tuanBranches": [-1, -1],
        "trietBranches": [-1, -1],
        "palacesByBranch": [],
        "thaiTueTamHopTuLinh": {
            "menhInThaiTueTamHop": false,
            "thanInThaiTueTamHop": false,
            "menhTamHopTuLinhStars": [],
            "menhTamPhuongTuLinhStars": [],
            "hasFullTuLinhInMenhTamHop": false,
            "hasFullTuLinhInMenhTamPhuong": false,
            "isThaiTueTuLinhWay": false,
        },
        "luuNienSihua": [],
        "nguyetHan": [],
        "laiNhanCung": Value::Null,
        "dongHan": {
            "hasDongHan": false,
            "startAge": 0,
            "endAge": 0,
            "entries": [],
            "isTargetYearInDongHan": false,
            "activeEntry": Value::Null,
        },
        "daiHanSihua": Value::Null,
        "daiHanCycles": [],
        "luuNguyetSihua": [],
        "structuredPatterns": [],
        "dinhTapReport": {
            "targetYear": target_year,
            "targetAge": nominal_age,
            "allHits": [],
            "activeHits": [],
        },
        "luuNienSummary": {
            "targetYear": target_year,
            "yearCanChiVi": year_can_chi_vi,
            "nominalAge": nominal_age,
            "luuNienPalaceBranch": -1,
            "tieuHanPalaceBranch": -1,
            "activeDaiHanPalaceBranch": Value::Null,
        },
    });

    serde_json::to_string(&sheet)
        .map_err(|e| format!("Failed to serialize masked Ziwei sheet: {e}"))
}
