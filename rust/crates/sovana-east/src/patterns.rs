//! Classical 3-Tier Structured Patterns (`detect_structured_patterns`) and
//! 8 *Định Tạp Cục* Transit Patterns (`detect_dinh_tap_cuc`), matching
//! `packages/kernel/src/patterns.ts` bit-for-bit.

use crate::types::{
    DinhTapPolarity, DinhTapUnit, SihuaTransform, ZiweiChartIR, ZiweiDinhTapHitIR,
    ZiweiDinhTapReportIR, ZiweiPalaceIR, ZiweiPatternCatalogSpec, ZiweiPatternConditionsIR,
    ZiweiPatternLevel, ZiweiStarIR, ZiweiStructuredPatternIR,
};
use serde_json::Value;
use sovana_geo_time::floor_mod;
use std::collections::HashSet;

#[inline]
fn is_tu_mo(b: usize) -> bool {
    matches!(b, 1 | 4 | 7 | 10)
}

fn find_star<'a>(p: &'a ZiweiPalaceIR, n: &str) -> Option<&'a ZiweiStarIR> {
    p.major_stars
        .iter()
        .find(|s| s.name == n)
        .or_else(|| p.minor_stars.iter().find(|s| s.name == n))
}

#[inline]
fn has_star(p: &ZiweiPalaceIR, n: &str) -> bool {
    find_star(p, n).is_some()
}

fn find_pal<'a>(c: &'a ZiweiChartIR, n: &str) -> Option<&'a ZiweiPalaceIR> {
    c.palaces.iter().find(|p| has_star(p, n))
}

#[inline]
fn sf_brs(b: usize) -> [usize; 4] {
    let x = b % 12;
    [x, (x + 4) % 12, (x + 8) % 12, (x + 6) % 12]
}

fn clamp_pal(prev: &ZiweiPalaceIR, nxt: &ZiweiPalaceIR, a: &str, b: &str) -> bool {
    (has_star(prev, a) && has_star(nxt, b)) || (has_star(prev, b) && has_star(nxt, a))
}

fn pal_sh(p: &ZiweiPalaceIR, t: SihuaTransform) -> bool {
    p.major_stars.iter().any(|s| s.sihua_transform == Some(t))
        || p.minor_stars.iter().any(|s| s.sihua_transform == Some(t))
}

fn sf_sh(c: &ZiweiChartIR, t: SihuaTransform, b: usize) -> bool {
    sf_brs(b).iter().any(|&idx| pal_sh(&c.palaces[idx], t))
}

fn cnt_p(p: &ZiweiPalaceIR, l: &[String]) -> usize {
    l.iter().filter(|st| has_star(p, st)).count()
}

fn cnt_sf(c: &ZiweiChartIR, l: &[String], b: usize) -> usize {
    sf_brs(b).iter().map(|&idx| cnt_p(&c.palaces[idx], l)).sum()
}

fn tier(
    base: ZiweiPatternLevel,
    bn: &[String],
    br: &[String],
) -> ZiweiPatternLevel {
    if base == ZiweiPatternLevel::CanhBao {
        if bn.len() >= 2 && br.is_empty() {
            ZiweiPatternLevel::TrungCach
        } else {
            ZiweiPatternLevel::CanhBao
        }
    } else if !br.is_empty() {
        ZiweiPatternLevel::PhaCach
    } else if base == ZiweiPatternLevel::CatCach && bn.len() >= 2 {
        ZiweiPatternLevel::ThuongCach
    } else if base == ZiweiPatternLevel::TrungCach && !bn.is_empty() {
        ZiweiPatternLevel::CatCach
    } else {
        base
    }
}

fn fmt_clause(cls: &[String], idx: usize, args: &[&str]) -> String {
    let s = cls.get(idx).map(String::as_str).unwrap_or("");
    if args.is_empty() {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(close) = bytes[i + 1..].iter().position(|&b| b == b'}') {
                if close > 0 && bytes[i + 1..i + 1 + close].iter().all(u8::is_ascii_digit) {
                    let k: usize = s[i + 1..i + 1 + close].parse().unwrap_or(0);
                    if let Some(val) = args.get(k) {
                        out.push_str(val);
                    }
                    i += close + 2;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().expect("valid UTF-8");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_sihua(s: &str) -> Option<SihuaTransform> {
    match s {
        "Hóa Lộc" => Some(SihuaTransform::HoaLoc),
        "Hóa Quyền" => Some(SihuaTransform::HoaQuyen),
        "Hóa Khoa" => Some(SihuaTransform::HoaKhoa),
        "Hóa Kỵ" => Some(SihuaTransform::HoaKy),
        _ => None,
    }
}

fn parse_pattern_level(s: &str) -> ZiweiPatternLevel {
    match s {
        "THUONG_CACH" => ZiweiPatternLevel::ThuongCach,
        "CAT_CACH" => ZiweiPatternLevel::CatCach,
        "TRUNG_CACH" => ZiweiPatternLevel::TrungCach,
        "PHA_CACH" => ZiweiPatternLevel::PhaCach,
        _ => ZiweiPatternLevel::CanhBao,
    }
}

/// Detect all 3-tier classical Ziwei patterns (`THUONG_CACH`..`CANH_BAO`) matching TS `detectStructuredPatterns`.
pub fn detect_structured_patterns(
    cat: &ZiweiPatternCatalogSpec,
    chart: &ZiweiChartIR,
) -> Vec<ZiweiStructuredPatternIR> {
    let cls = cat.clauses.as_deref().unwrap_or(&[]);
    let s_refs = cat.star_refs.as_deref().unwrap_or(&[]);
    let p_refs = cat.pal_refs.as_deref().unwrap_or(&[]);

    let mut grp3 = s_refs[0..2].to_vec();
    grp3.extend_from_slice(&s_refs[4..6]);
    let grps: [Vec<String>; 4] = [
        s_refs[0..4].to_vec(),
        s_refs[4..6].to_vec(),
        s_refs[0..2].to_vec(),
        grp3,
    ];

    let hl = SihuaTransform::HoaLoc;
    let hq = SihuaTransform::HoaQuyen;
    let hk = SihuaTransform::HoaKhoa;
    let hky = SihuaTransform::HoaKy;

    let is_brt = |p: &ZiweiPalaceIR, n: &str| -> bool {
        matches!(
            find_star(p, n).and_then(|s| s.brightness.as_deref()),
            Some(b) if b == s_refs[33] || b == s_refs[34] || b == s_refs[35]
        )
    };
    let is_ham = |p: &ZiweiPalaceIR, n: &str| -> bool {
        find_star(p, n).and_then(|s| s.brightness.as_deref()) == Some(s_refs[36].as_str())
    };

    let ming = &chart.palaces[chart.menh_branch];
    let opp = &chart.palaces[(chart.menh_branch + 6) % 12];
    let prev = &chart.palaces[floor_mod(chart.menh_branch as i64 - 1, 12) as usize];
    let nxt = &chart.palaces[(chart.menh_branch + 1) % 12];

    let m_sf = sf_brs(chart.menh_branch);
    let mut sf_set = HashSet::new();
    for &idx in &m_sf {
        for st in &chart.palaces[idx].major_stars {
            sf_set.insert(st.name.as_str());
        }
        for st in &chart.palaces[idx].minor_stars {
            sf_set.insert(st.name.as_str());
        }
    }

    let p_m = vec![p_refs[0].clone()];
    let p_mqt = vec![p_refs[0].clone(), p_refs[1].clone(), p_refs[2].clone()];
    let p_mtq = vec![p_refs[0].clone(), p_refs[2].clone(), p_refs[1].clone()];
    let p_clamp = vec![
        p_refs[0].clone(),
        prev.palace_name.clone(),
        nxt.palace_name.clone(),
    ];

    struct PatternEvalCtx<'a> {
        chart: &'a ZiweiChartIR,
        ming: &'a ZiweiPalaceIR,
        opp: &'a ZiweiPalaceIR,
        prev: &'a ZiweiPalaceIR,
        nxt: &'a ZiweiPalaceIR,
        m_sf: [usize; 4],
        s_refs: &'a [String],
        grps: &'a [Vec<String>; 4],
        sf_set: &'a HashSet<&'a str>,
    }

    impl<'a> PatternEvalCtx<'a> {
        fn fp(&self, i: usize) -> Option<&'a ZiweiPalaceIR> {
            find_pal(self.chart, &self.s_refs[i])
        }

        fn in_sf(&self, i: usize) -> bool {
            self.sf_set.contains(self.s_refs[i].as_str())
        }

        fn res_pal(&self, r: &Value) -> Option<&'a ZiweiPalaceIR> {
            if r.as_str() == Some("M") {
                Some(self.ming)
            } else if r.as_str() == Some("O") {
                Some(self.opp)
            } else if let Some(arr) = r.as_array() {
                arr.get(1)
                    .and_then(|v| v.as_u64())
                    .and_then(|i| self.fp(i as usize))
            } else {
                None
            }
        }

        fn is_brt(&self, p: &ZiweiPalaceIR, n: &str) -> bool {
            matches!(
                find_star(p, n).and_then(|s| s.brightness.as_deref()),
                Some(b)
                    if b == self.s_refs[33] || b == self.s_refs[34] || b == self.s_refs[35]
            )
        }

        fn is_ham(&self, p: &ZiweiPalaceIR, n: &str) -> bool {
            find_star(p, n).and_then(|s| s.brightness.as_deref())
                == Some(self.s_refs[36].as_str())
        }

        fn eval_cond(&self, e: &Value) -> bool {
            let Some(arr) = e.as_array() else {
                return false;
            };
            let op = arr.first().and_then(|v| v.as_str()).unwrap_or("");
            match op {
                "and" => arr[1..].iter().all(|sub| self.eval_cond(sub)),
                "or" => arr[1..].iter().any(|sub| self.eval_cond(sub)),
                "not" => !self.eval_cond(&arr[1]),
                "inSf" => self.in_sf(arr[1].as_u64().unwrap_or(0) as usize),
                "allSf" => arr[1].as_array().is_some_and(|xs| {
                    xs.iter()
                        .all(|x| self.in_sf(x.as_u64().unwrap_or(0) as usize))
                }),
                "inMSf" => self
                    .fp(arr[1].as_u64().unwrap_or(0) as usize)
                    .is_some_and(|p| self.m_sf.contains(&p.branch_index)),
                "sfSh" => {
                    let idx = arr[1].as_u64().unwrap_or(0) as usize;
                    parse_sihua(&self.s_refs[idx])
                        .is_some_and(|sh| sf_sh(self.chart, sh, self.chart.menh_branch))
                }
                "clamp" => clamp_pal(
                    self.prev,
                    self.nxt,
                    &self.s_refs[arr[1].as_u64().unwrap_or(0) as usize],
                    &self.s_refs[arr[2].as_u64().unwrap_or(0) as usize],
                ),
                "cntSfG" => {
                    let g = arr[1].as_u64().unwrap_or(0) as usize;
                    let min_c = arr[2].as_u64().unwrap_or(0) as usize;
                    cnt_sf(self.chart, &self.grps[g], self.chart.menh_branch) >= min_c
                }
                "samePal" | "diffPal" | "oppOrSame" => {
                    let a = self.fp(arr[1].as_u64().unwrap_or(0) as usize);
                    let b = self.fp(arr[2].as_u64().unwrap_or(0) as usize);
                    match (a, b) {
                        (Some(pa), Some(pb)) => match op {
                            "samePal" => pa.branch_index == pb.branch_index,
                            "diffPal" => {
                                pa.branch_index != pb.branch_index
                                    && self.m_sf.contains(&pa.branch_index)
                                    && self.m_sf.contains(&pb.branch_index)
                            }
                            _ => {
                                pa.branch_index == pb.branch_index
                                    || (pa.branch_index + 6) % 12 == pb.branch_index
                            }
                        },
                        _ => false,
                    }
                }
                "brt" | "ham" => {
                    let idx = arr[1].as_u64().unwrap_or(0) as usize;
                    self.fp(idx).is_some_and(|p| {
                        if op == "brt" {
                            self.is_brt(p, &self.s_refs[idx])
                        } else {
                            self.is_ham(p, &self.s_refs[idx])
                        }
                    })
                }
                _ => {
                    let pal = match arr.get(1).and_then(|v| v.as_u64()) {
                        Some(idx) => self.fp(idx as usize),
                        None => self.res_pal(&arr[1]),
                    };
                    let Some(pal) = pal else {
                        return false;
                    };
                    match op {
                        "hs" => has_star(pal, &self.s_refs[arr[2].as_u64().unwrap_or(0) as usize]),
                        "hasLoc" => {
                            has_star(pal, &self.s_refs[12])
                                || pal_sh(pal, SihuaTransform::HoaLoc)
                        }
                        "hasK" => {
                            cnt_p(pal, &self.grps[arr[2].as_u64().unwrap_or(0) as usize]) > 0
                        }
                        "cntPG" => {
                            let g = arr[2].as_u64().unwrap_or(0) as usize;
                            let min_c = arr[3].as_u64().unwrap_or(0) as usize;
                            cnt_p(pal, &self.grps[g]) >= min_c
                        }
                        "shIn" => {
                            let s_idx = arr[2].as_u64().unwrap_or(0) as usize;
                            let tr = find_star(pal, &self.s_refs[s_idx])
                                .and_then(|s| s.sihua_transform);
                            tr.is_some_and(|t| {
                                arr[3].as_array().is_some_and(|ks| {
                                    ks.iter().any(|k| {
                                        let ki = k.as_u64().unwrap_or(0) as usize;
                                        parse_sihua(&self.s_refs[ki]) == Some(t)
                                    })
                                })
                            })
                        }
                        "palSh" => {
                            let s_idx = arr[2].as_u64().unwrap_or(0) as usize;
                            parse_sihua(&self.s_refs[s_idx]).is_some_and(|sh| pal_sh(pal, sh))
                        }
                        "flag" => {
                            if arr[2].as_str() == Some("triet") {
                                pal.triet_lo
                            } else {
                                pal.tuan_trung
                            }
                        }
                        "brEq" => pal.branch_index == arr[2].as_u64().unwrap_or(0) as usize,
                        "vcd" => pal.vo_chinh_dieu,
                        "majCnt" => {
                            pal.major_stars.len() == arr[2].as_u64().unwrap_or(0) as usize
                        }
                        _ => false,
                    }
                }
            }
        }
    }

    let pctx = PatternEvalCtx {
        chart,
        ming,
        opp,
        prev,
        nxt,
        m_sf,
        s_refs,
        grps: &grps,
        sf_set: &sf_set,
    };
    let fp = |i: usize| pctx.fp(i);
    let in_sf = |i: usize| pctx.in_sf(i);
    let res_pal = |r: &Value| pctx.res_pal(r);
    let eval_cond = |e: &Value| pctx.eval_cond(e);

    let mut out = Vec::new();
    let emit = |out: &mut Vec<ZiweiStructuredPatternIR>,
                id: &str,
                palaces: Vec<String>,
                required: Vec<String>,
                bonus: Vec<String>,
                breaking: Vec<String>,
                override_name: Option<String>,
                override_base: Option<ZiweiPatternLevel>| {
        let Some(m) = cat.patterns.get(id) else {
            return;
        };
        let base_level = override_base.unwrap_or(m.2);
        let eff = tier(base_level, &bonus, &breaking);
        out.push(ZiweiStructuredPatternIR {
            id: id.to_string(),
            name_vi: override_name.unwrap_or_else(|| m.0.clone()),
            hanzi_original: m.1.clone(),
            base_level,
            effective_level: eff,
            is_broken: eff == ZiweiPatternLevel::PhaCach,
            palaces,
            classical_source: m.3.clone(),
            conditions: ZiweiPatternConditionsIR {
                required,
                bonus,
                breaking,
            },
            description_vi: m.4.clone(),
            advice_vi: m.5.clone(),
        });
    };

    let blocks = cat.rule_blocks.as_deref().unwrap_or(&[]);
    let run_block = |blk_idx: usize, out: &mut Vec<ZiweiStructuredPatternIR>| {
        let Some(rules) = blocks.get(blk_idx) else {
            return;
        };
        for rule_val in rules {
            let Some(rule) = rule_val.as_array() else {
                continue;
            };
            if !eval_cond(&rule[1]) {
                continue;
            }
            let pals = match rule[2].as_str() {
                Some("M") => p_m.clone(),
                Some("MQT") => p_mqt.clone(),
                Some("MTQ") => p_mtq.clone(),
                Some("MD") => vec![p_refs[0].clone(), p_refs[3].clone()],
                Some("CLAMP") => p_clamp.clone(),
                _ => {
                    let arr = rule[2].as_array().expect("palace array");
                    if arr[0].as_str() == Some("P") {
                        let s_idx = arr[1].as_u64().unwrap_or(0) as usize;
                        vec![fp(s_idx).expect("palace").palace_name.clone()]
                    } else {
                        let s0 = arr[0].as_u64().unwrap_or(0) as usize;
                        let s1 = arr[1].as_u64().unwrap_or(0) as usize;
                        vec![
                            fp(s0).expect("pal0").palace_name.clone(),
                            fp(s1).expect("pal1").palace_name.clone(),
                        ]
                    }
                }
            };

            let req: Vec<String> = rule[3]
                .as_array()
                .map(|xs| {
                    xs.iter()
                        .map(|r| {
                            if let Some(ci) = r.as_u64() {
                                fmt_clause(cls, ci as usize, &[])
                            } else {
                                let pair = r.as_array().expect("clause pair");
                                let ci = pair[0].as_u64().unwrap_or(0) as usize;
                                let arg = pair[1].as_array().expect("clause arg");
                                let arg_idx = arg[1].as_u64().unwrap_or(0) as usize;
                                let val_str = if arg[0].as_str() == Some("pName") {
                                    fp(arg_idx).map(|p| p.palace_name.as_str()).unwrap_or("")
                                } else {
                                    res_pal(&arg[1])
                                        .or_else(|| fp(arg_idx))
                                        .map(|p| p.branch_vi.as_str())
                                        .unwrap_or("")
                                };
                                fmt_clause(cls, ci, &[val_str])
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            let chk = |val: Option<&Value>| -> Vec<String> {
                val.and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| {
                                let pair = item.as_array()?;
                                if eval_cond(&pair[0]) {
                                    let ci = pair[1].as_u64()? as usize;
                                    Some(fmt_clause(cls, ci, &[]))
                                } else {
                                    None
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };

            let ov_b = rule.get(6).and_then(|v| v.as_array()).map(|ov| {
                let cond_met = if ov[0].as_str() == Some("ifMenh") {
                    let si = ov[1].as_u64().unwrap_or(0) as usize;
                    fp(si).expect("ov pal").branch_index == chart.menh_branch
                } else {
                    let si = ov[1].as_u64().unwrap_or(0) as usize;
                    let br_target = ov[2].as_u64().unwrap_or(0) as usize;
                    fp(si).expect("ov pal").branch_index == br_target
                };
                let lvl_s = if cond_met {
                    ov[ov.len() - 2].as_str().unwrap_or("")
                } else {
                    ov[ov.len() - 1].as_str().unwrap_or("")
                };
                parse_pattern_level(lvl_s)
            });

            emit(
                out,
                rule[0].as_str().unwrap_or(""),
                pals,
                req,
                chk(rule.get(4)),
                chk(rule.get(5)),
                None,
                ov_b,
            );
        }
    };

    run_block(0, &mut out);
    if let Some(tham) = fp(19) {
        if m_sf.contains(&tham.branch_index) {
            for (si, pat_id) in [(2usize, "PAT-05"), (3usize, "PAT-06")] {
                let sha_n = &s_refs[si];
                if let Some(sha_p) = fp(si) {
                    if sf_brs(tham.branch_index).contains(&sha_p.branch_index) {
                        let same = tham.branch_index == sha_p.branch_index;
                        let mut bn = Vec::new();
                        let mut br = Vec::new();
                        let t_sh = find_star(tham, &s_refs[19]).and_then(|s| s.sihua_transform);
                        if same {
                            bn.push(fmt_clause(cls, 23, &[sha_n]));
                        }
                        if is_brt(tham, &s_refs[19]) {
                            bn.push(fmt_clause(cls, 24, &[]));
                        }
                        if t_sh == Some(hl) || t_sh == Some(hq) {
                            bn.push(fmt_clause(cls, 25, &[]));
                        }
                        if cnt_p(tham, &grps[2]) > 0 {
                            br.push(fmt_clause(cls, 26, &[]));
                        }
                        if cnt_p(tham, &grps[1]) > 0 || t_sh == Some(hky) {
                            br.push(fmt_clause(cls, 27, &[]));
                        }
                        emit(
                            &mut out,
                            pat_id,
                            if same {
                                vec![tham.palace_name.clone()]
                            } else {
                                vec![tham.palace_name.clone(), sha_p.palace_name.clone()]
                            },
                            vec![fmt_clause(cls, if same { 28 } else { 29 }, &[sha_n])],
                            bn,
                            br,
                            None,
                            Some(if same {
                                ZiweiPatternLevel::ThuongCach
                            } else {
                                ZiweiPatternLevel::CatCach
                            }),
                        );
                    }
                }
            }
        }
    }

    run_block(1, &mut out);
    let cmdl: Vec<&str> = [23usize, 24, 25, 18]
        .iter()
        .map(|&i| s_refs[i].as_str())
        .filter(|&s| sf_set.contains(s))
        .collect();
    if cmdl.len() == 3 {
        let joined = cmdl.join(", ");
        emit(
            &mut out,
            "PAT-34",
            p_m.clone(),
            vec![fmt_clause(cls, 43, &[&joined])],
            Vec::new(),
            Vec::new(),
            None,
            None,
        );
    }

    run_block(2, &mut out);
    if clamp_pal(prev, nxt, &s_refs[17], &s_refs[24]) {
        let s_p = if has_star(prev, &s_refs[17]) { prev } else { nxt };
        let m_p = if has_star(prev, &s_refs[24]) { prev } else { nxt };
        let bn = if is_brt(s_p, &s_refs[17]) && is_brt(m_p, &s_refs[24]) {
            vec![fmt_clause(cls, 60, &[])]
        } else {
            Vec::new()
        };
        let br = if is_ham(s_p, &s_refs[17]) || is_ham(m_p, &s_refs[24]) {
            vec![fmt_clause(cls, 61, &[])]
        } else {
            Vec::new()
        };
        emit(
            &mut out,
            "PAT-14",
            p_clamp.clone(),
            vec![fmt_clause(cls, 59, &[])],
            bn,
            br,
            None,
            None,
        );
    }

    run_block(3, &mut out);
    let tai_p = chart.palaces.iter().find(|p| p.palace_name == p_refs[2]);
    let quan_p = chart.palaces.iter().find(|p| p.palace_name == p_refs[1]);
    let tri_checks = [
        (Some(ming), hl, "PAT-25", 84usize, 85usize, p_m.clone()),
        (tai_p, hl, "PAT-26", 86usize, 0usize, vec![p_refs[2].clone()]),
        (quan_p, hq, "PAT-27", 87usize, 0usize, vec![p_refs[1].clone()]),
    ];
    for (pal_opt, tr, id, c1, c2, pn) in tri_checks {
        if let Some(pal) = pal_opt {
            if let Some(st) = pal.major_stars.iter().find(|s| s.sihua_transform == Some(tr)) {
                emit(
                    &mut out,
                    id,
                    pn,
                    vec![fmt_clause(cls, c1, &[&st.name])],
                    Vec::new(),
                    Vec::new(),
                    if c2 != 0 {
                        Some(fmt_clause(cls, c2, &[&st.name]))
                    } else {
                        None
                    },
                    None,
                );
            }
        }
    }

    fn find_sh(p: &ZiweiPalaceIR, t: SihuaTransform) -> Option<&ZiweiStarIR> {
        p.major_stars
            .iter()
            .find(|s| s.sihua_transform == Some(t))
            .or_else(|| p.minor_stars.iter().find(|s| s.sihua_transform == Some(t)))
    }
    for tp2 in [ming, &chart.palaces[chart.than_branch]] {
        if let Some(ks) = find_sh(tp2, hk) {
            emit(
                &mut out,
                "PAT-28",
                vec![tp2.palace_name.clone()],
                vec![fmt_clause(cls, 88, &[&ks.name, &tp2.palace_name])],
                Vec::new(),
                Vec::new(),
                Some(fmt_clause(cls, if tp2.is_menh { 89 } else { 90 }, &[])),
                None,
            );
            break;
        }
    }

    if let Some(lt_p) = fp(12) {
        if lt_p.branch_index == chart.menh_branch || lt_p.branch_index == chart.than_branch {
            emit(
                &mut out,
                "PAT-29",
                vec![lt_p.palace_name.clone()],
                vec![fmt_clause(cls, 91, &[&lt_p.palace_name])],
                Vec::new(),
                Vec::new(),
                Some(fmt_clause(cls, if lt_p.is_menh { 92 } else { 93 }, &[])),
                None,
            );
        }
    }

    let h_loc = sf_sh(chart, hl, chart.menh_branch);
    if let Some(ma_p) = fp(13) {
        if ma_p.branch_index == chart.menh_branch || ma_p.branch_index == opp.branch_index {
            let wl = in_sf(12) || h_loc;
            let mut req = vec![fmt_clause(cls, 94, &[&ma_p.palace_name])];
            if wl {
                req.push(fmt_clause(cls, 95, &[]));
            }
            let br = if ma_p.triet_lo || ma_p.tuan_trung {
                vec![fmt_clause(cls, 96, &[])]
            } else {
                Vec::new()
            };
            let ov_name_idx = if wl {
                97
            } else if ma_p.is_menh {
                98
            } else {
                99
            };
            emit(
                &mut out,
                "PAT-30",
                vec![ma_p.palace_name.clone()],
                req,
                Vec::new(),
                br,
                Some(fmt_clause(cls, ov_name_idx, &[])),
                Some(if wl {
                    ZiweiPatternLevel::ThuongCach
                } else {
                    ZiweiPatternLevel::TrungCach
                }),
            );
        }
    }

    run_block(4, &mut out);
    for p in [ming, opp] {
        if let Some(ky) = find_sh(p, hky) {
            let bn = if p.tuan_trung || p.triet_lo {
                vec![fmt_clause(cls, 105, &[])]
            } else {
                Vec::new()
            };
            emit(
                &mut out,
                "PAT-35",
                vec![p.palace_name.clone()],
                vec![fmt_clause(cls, 104, &[&ky.name, &p.palace_name])],
                bn,
                Vec::new(),
                Some(fmt_clause(
                    cls,
                    if p.branch_index == chart.menh_branch {
                        106
                    } else {
                        107
                    },
                    &[&ky.name],
                )),
                None,
            );
        }
    }

    run_block(5, &mut out);
    out
}

/// Detect 8 *Định Tạp Cục* transit patterns matching TS `detectDinhTapCuc`.
pub fn detect_dinh_tap_cuc(
    cat: &ZiweiPatternCatalogSpec,
    chart: &ZiweiChartIR,
    l_year: i32,
    target_year: Option<i32>,
) -> ZiweiDinhTapReportIR {
    let cls = cat.clauses.as_deref().unwrap_or(&[]);
    let s_refs = cat.star_refs.as_deref().unwrap_or(&[]);
    let ls = &s_refs[0..6];
    let bat = &s_refs[6..14];
    let hky = SihuaTransform::HoaKy;
    let hl = SihuaTransform::HoaLoc;

    let p_at = |b: i64| -> &ZiweiPalaceIR { &chart.palaces[floor_mod(b, 12) as usize] };
    let is_wk = |b: usize| -> bool {
        let m = &chart.palaces[b].major_stars;
        m.is_empty()
            || m.iter()
                .all(|s| s.brightness.as_deref() == Some(s_refs[36].as_str()))
    };
    let is_st = |b: usize| -> bool {
        chart.palaces[b].major_stars.iter().any(|s| {
            matches!(
                s.brightness.as_deref(),
                Some(br) if br == s_refs[33] || br == s_refs[34]
            )
        })
    };
    let c_cat = |brs: &[usize; 4]| -> usize {
        brs.iter()
            .map(|&b| {
                cnt_p(&chart.palaces[b], bat)
                    + chart.palaces[b]
                        .major_stars
                        .iter()
                        .filter(|s| s.sihua_transform.is_some() && s.sihua_transform != Some(hky))
                        .count()
            })
            .sum()
    };
    let is_hh = |b: usize| -> bool {
        let brs = sf_brs(b);
        is_st(b)
            && c_cat(&brs) >= 2
            && brs.iter().map(|&x| cnt_p(&chart.palaces[x], ls)).sum::<usize>() <= 1
    };
    let sits_k = |idx: usize| -> bool {
        find_pal(chart, &s_refs[idx]).is_some_and(|p| {
            p.tuan_trung
                || p.triet_lo
                || cnt_p(
                    p,
                    &[
                        s_refs[4].clone(),
                        s_refs[5].clone(),
                        s_refs[28].clone(),
                    ],
                ) > 0
        })
    };

    let mut s_dx: Vec<&ZiweiPalaceIR> = chart.palaces.iter().collect();
    s_dx.sort_by_key(|p| p.dai_han_start_age);

    let mut hits = Vec::new();
    let push_dt = |hits: &mut Vec<ZiweiDinhTapHitIR>,
                   id: &str,
                   unit: DinhTapUnit,
                   pol: Option<DinhTapPolarity>,
                   sa: i64,
                   ea: i64,
                   pal: &ZiweiPalaceIR,
                   det: String| {
        let Some(m) = cat.dinh_tap.get(id) else {
            return;
        };
        hits.push(ZiweiDinhTapHitIR {
            id: id.to_string(),
            no: m.0,
            name_vi: m.1.clone(),
            hanzi_original: m.2.clone(),
            classical_note: m.3.clone(),
            status: m.4,
            unit,
            polarity: pol.unwrap_or(m.5),
            start_age: sa,
            end_age: ea,
            start_year: l_year + sa as i32 - 1,
            end_year: l_year + ea as i32 - 1,
            palace_branch: pal.branch_index,
            palace_branch_vi: pal.branch_vi.clone(),
            palace_name: pal.palace_name.clone(),
            detail_vi: det,
            advice_vi: m.7.clone(),
        });
    };

    let p_dx = |hits: &mut Vec<ZiweiDinhTapHitIR>,
                id: &str,
                dx: &ZiweiPalaceIR,
                pfx: Option<&str>| {
        if let Some(m) = cat.dinh_tap.get(id) {
            let det = match pfx {
                Some(p) => fmt_clause(cls, 122, &[p, &m.6]),
                None => fmt_clause(
                    cls,
                    119,
                    &[
                        &dx.dai_han_start_age.to_string(),
                        &dx.dai_han_end_age.to_string(),
                        &dx.palace_name,
                        &dx.branch_vi,
                        &m.6,
                    ],
                ),
            };
            push_dt(
                hits,
                id,
                DinhTapUnit::DaiHan,
                None,
                dx.dai_han_start_age,
                dx.dai_han_end_age,
                dx,
                det,
            );
        }
    };

    let sf_has = |sf: &[usize; 4], i: usize| -> bool {
        sf.iter().any(|&b| has_star(&chart.palaces[b], &s_refs[i]))
    };

    let m_wk = is_wk(chart.menh_branch);
    let t_wk = is_wk(chart.than_branch);
    let m_mj = !chart.palaces[chart.menh_branch].major_stars.is_empty();
    let k_sit = sits_k(12) && sits_k(13);

    for (i, dx) in s_dx.iter().enumerate() {
        let sf = sf_brs(dx.branch_index);
        let hh = is_hh(dx.branch_index);
        if m_wk
            && t_wk
            && (sf_has(&sf, 12) || sf.iter().any(|&b| pal_sh(&chart.palaces[b], hl)))
            && sf_has(&sf, 13)
        {
            p_dx(&mut hits, "DT-01", dx, None);
        }
        if cnt_p(dx, ls) >= 1 && hh {
            p_dx(&mut hits, "DT-02", dx, None);
        }
        if k_sit && sf_has(&sf, 21) {
            p_dx(&mut hits, "DT-03", dx, None);
        }
        if dx.dai_han_start_age >= 40 && is_tu_mo(dx.branch_index) && is_st(dx.branch_index) {
            p_dx(&mut hits, "DT-04", dx, None);
        }
        if i > 0 && is_wk(s_dx[i - 1].branch_index) && is_wk(dx.branch_index) {
            let pfx = fmt_clause(
                cls,
                120,
                &[
                    &s_dx[i - 1].dai_han_start_age.to_string(),
                    &s_dx[i - 1].dai_han_end_age.to_string(),
                    &dx.dai_han_start_age.to_string(),
                    &dx.dai_han_end_age.to_string(),
                    &dx.palace_name,
                ],
            );
            p_dx(&mut hits, "DT-05", dx, Some(&pfx));
        }
        if hh {
            if m_wk {
                p_dx(&mut hits, "DT-08", dx, None);
            } else if m_mj {
                p_dx(&mut hits, "DT-07", dx, None);
            }
        }
    }

    if let Some(dt06) = cat.dinh_tap.get("DT-06") {
        let max_a = s_dx.last().map(|d| d.dai_han_end_age).unwrap_or(90).min(95);
        #[derive(PartialEq, Eq)]
        enum LnGrade {
            Cat,
            Hung,
            Binh,
        }
        let ln_g = |age: i64| -> LnGrade {
            let b = floor_mod(l_year as i64 + age - 5, 12) as usize;
            let p = &chart.palaces[b];
            if pal_sh(p, hky) || cnt_p(p, ls) >= 2 {
                return LnGrade::Hung;
            }
            let sf = sf_brs(b);
            if sf_has(&sf, 12)
                || sf.iter().any(|&x| pal_sh(&chart.palaces[x], hl))
                || c_cat(&sf) >= 2
            {
                LnGrade::Cat
            } else {
                LnGrade::Binh
            }
        };
        for age in 1..max_a {
            let g1 = ln_g(age);
            let g2 = ln_g(age + 1);
            if (g1 == LnGrade::Cat && g2 == LnGrade::Hung)
                || (g1 == LnGrade::Hung && g2 == LnGrade::Cat)
            {
                let y1 = l_year + age as i32 - 1;
                let p2 = p_at(y1 as i64 - 3);
                let det = fmt_clause(
                    cls,
                    121,
                    &[
                        &y1.to_string(),
                        &(y1 + 1).to_string(),
                        &age.to_string(),
                        &(age + 1).to_string(),
                        &p2.palace_name,
                        &dt06.6,
                    ],
                );
                push_dt(
                    &mut hits,
                    "DT-06",
                    DinhTapUnit::LuuNien,
                    Some(if g2 == LnGrade::Cat {
                        DinhTapPolarity::Cat
                    } else {
                        DinhTapPolarity::Trung
                    }),
                    age,
                    age + 1,
                    p2,
                    det,
                );
            }
        }
    }

    hits.sort_by(|a, b| a.no.cmp(&b.no).then_with(|| a.start_age.cmp(&b.start_age)));
    let ty = target_year.or_else(|| chart.luu_nien.as_ref().map(|ln| ln.target_year));
    let ta = ty.map(|y| (y - l_year) as i64 + 1);
    let active_hits = match ta {
        Some(a) => hits
            .iter()
            .filter(|h| {
                if h.unit == DinhTapUnit::DaiHan {
                    a >= h.start_age && a <= h.end_age
                } else {
                    a == h.start_age || a == h.end_age
                }
            })
            .cloned()
            .collect(),
        None => Vec::new(),
    };

    ZiweiDinhTapReportIR {
        target_year: ty,
        target_age: ta,
        all_hits: hits,
        active_hits,
    }
}
