//! Bit-exact RFC 8785 JCS SHA-256 lockstep verification for `sovana-solver` against
//! `packages/solver` (DAG, Church-Rosser confluence, Hợp Bàn 3-mode, Bayesian
//! rectification, chart-conditioned session compilation, Invariant Intersection,
//! and Expert Palace Scoring).

use serde::Serialize;
use sovana_east::{
    ChartIR, CompileChartInput, EastContext, Gender, LiuyaoPhucThanIR, LiuyaoPhucThanStatus,
    ZiweiPalaceGroup, ZiweiSilo,
};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery, MS_PER_DAY,
    NormalizeBirthInput, Sha256, civil_from_epoch_day, epoch_day_from_civil, sha256_canonical,
};
use sovana_solver::{
    BirthTimeCertaintyMode, BirthTimeWindow, ConditionAST, CreateRectificationSessionOptions,
    ExpertPalaceScore, FlySihuaMode, HopBanOptions, InitRectificationOptions,
    InvariantProbsOrState, IsomorphicContextFilter, LikelihoodMatrixInput, LikelihoodRow,
    LiuyaoStateFlag, RectificationCategory, RectificationOption, RectificationQuestion,
    RectificationState, RuleIR, RulePolarity, RuleSilo, SolverContext, SolverReportIR,
    TuHoaDirectionFilter, compute_certainty_prior_weights, compute_expert_palace_scores,
    compute_invariant_intersection_plain,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_contexts() -> (GeoTimeContext, EastContext, SolverContext) {
    let root = repo_root();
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
    let east_ctx = EastContext::from_bytes(&np, &tt, &bp, &bz, &ly, &pat).expect("EastContext");

    let rules = std::fs::read(root.join("specs/sample_rules/public_rules_50.json"))
        .expect("public_rules_50.json");
    let term = std::fs::read(root.join("specs/sample_rules/terminology_vi.json"))
        .expect("terminology_vi.json");
    let qs = std::fs::read(root.join("specs/sample_rules/rectification_questions.json"))
        .expect("rectification_questions.json");
    let solver_ctx = SolverContext::from_bytes(&rules, &term, &qs).expect("SolverContext");

    (geo_ctx, east_ctx, solver_ctx)
}

struct Xorshift32(u32);

impl Xorshift32 {
    fn next(&mut self) -> usize {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        s as usize
    }
}

struct FullStackVec {
    birth: NormalizeBirthInput,
    gender: Gender,
    target_year: Option<i32>,
    liuyao_lines: Option<Vec<u8>>,
    cast_mai_hoa: bool,
    user_age: f64,
    answer_option_idx: usize,
    candidate_branches: Vec<i64>,
}

fn build_full_stack_vectors(geo_ctx: &GeoTimeContext, target_count: usize) -> Vec<FullStackVec> {
    let mut rng = Xorshift32(0x507a2026);
    let calendar_modes = [
        CalendarMode::VnUtc7,
        CalendarMode::CnUtc8,
        CalendarMode::VnHistorical,
    ];
    let leap_policies = [
        LeapMonthPolicy::Keep,
        LeapMonthPolicy::Split15,
        LeapMonthPolicy::NextMonth,
        LeapMonthPolicy::PrevMonth,
    ];
    let late_zi_policies = [LateZiPolicy::NextDay, LateZiPolicy::CurrentDay];
    let genders = [Gender::Male, Gender::Female];
    let line_choices: [u8; 4] = [6, 7, 8, 9];
    let mut vectors = Vec::with_capacity(target_count);

    type CuratedRow = (
        i32,
        u32,
        u32,
        u32,
        u32,
        &'static str,
        Option<&'static str>,
        Option<CalendarMode>,
        Option<LeapMonthPolicy>,
        Option<LateZiPolicy>,
    );
    let curated: [CuratedRow; 12] = [
        (1968, 1, 29, 0, 15, "Hà Nội", None, Some(CalendarMode::VnUtc7), None, None),
        (1968, 1, 29, 0, 15, "Hà Nội", None, Some(CalendarMode::CnUtc8), None, None),
        (1968, 5, 15, 1, 15, "Sài Gòn", None, Some(CalendarMode::VnHistorical), None, None),
        (1968, 5, 15, 1, 15, "Hà Nội", None, Some(CalendarMode::VnHistorical), None, None),
        (1980, 8, 15, 9, 30, "Đà Nẵng", Some("TP. Hồ Chí Minh"), Some(CalendarMode::VnUtc7), None, None),
        (1985, 3, 25, 14, 0, "Huế", None, None, Some(LeapMonthPolicy::Split15), None),
        (1985, 4, 10, 14, 0, "Huế", None, None, Some(LeapMonthPolicy::Split15), None),
        (1985, 4, 10, 14, 0, "Huế", None, None, Some(LeapMonthPolicy::Keep), None),
        (1992, 10, 12, 23, 10, "Cần Thơ", None, None, None, Some(LateZiPolicy::NextDay)),
        (1992, 10, 12, 23, 10, "Cần Thơ", None, None, None, Some(LateZiPolicy::CurrentDay)),
        (2004, 2, 4, 19, 50, "Hải Phòng", None, Some(CalendarMode::VnUtc7), None, None),
        (2007, 2, 17, 23, 45, "Đà Nẵng", None, Some(CalendarMode::VnHistorical), None, None),
    ];

    for (i, &(y, m, d, h, min, loc, mig, cm, lp, lz)) in curated.iter().enumerate() {
        let manual = i.is_multiple_of(3);
        let mai_hoa = i % 3 == 1;
        let candidate_branches = if i.is_multiple_of(2) {
            vec![0, 1]
        } else {
            (0..12).collect()
        };
        vectors.push(FullStackVec {
            birth: NormalizeBirthInput {
                year: y,
                month: m,
                day: d,
                hour: h,
                minute: min,
                second: Some(0),
                location: LocationQuery::NameOrCode(loc.to_string()),
                iana_time_zone: None,
                calendar_mode: Some(cm.unwrap_or(CalendarMode::VnHistorical)),
                leap_month_policy: Some(lp.unwrap_or(LeapMonthPolicy::Split15)),
                late_zi_policy: Some(lz.unwrap_or(LateZiPolicy::NextDay)),
                time_mode: None,
                migration_destination: mig.map(|s| LocationQuery::NameOrCode(s.to_string())),
            },
            gender: genders[i % 2],
            target_year: Some(if i.is_multiple_of(2) { 2026 } else { 2027 }),
            liuyao_lines: if manual {
                Some(vec![6, 7, 8, 9, 7, 8])
            } else {
                None
            },
            cast_mai_hoa: mai_hoa,
            user_age: (28 + (i % 35)) as f64,
            answer_option_idx: i % 3,
            candidate_branches,
        });
    }

    let start_day = epoch_day_from_civil(1905, 1, 1);
    let end_day = epoch_day_from_civil(2095, 12, 31);
    let span_days = (end_day - start_day + 1) as usize;
    let p34 = geo_ctx.list_provinces_34();
    let p63 = geo_ctx.list_provinces_63();
    let special_zones = &geo_ctx.geo.dataset().special_zones;
    let districts = &geo_ctx.geo.dataset().districts_legacy;
    let terms = &geo_ctx.ephemeris.solar_terms;

    for idx in vectors.len()..target_count {
        let (ed, hour, minute, second) = if idx < 250 {
            let term_ms = terms[40 + ((idx * 17) % (terms.len() - 80))] + 25_200_000;
            let delta = ((idx % 5) as i64 - 2) * 180_000;
            let wall_ms = term_ms + delta;
            let ed = wall_ms.div_euclid(MS_PER_DAY);
            let sec_day = (wall_ms - ed * MS_PER_DAY).div_euclid(1000);
            (
                ed,
                (sec_day / 3600) as u32,
                ((sec_day % 3600) / 60) as u32,
                (sec_day % 60) as u32,
            )
        } else {
            let ed = start_day + (rng.next() % span_days) as i64;
            let hour = (rng.next() % 24) as u32;
            let minute = (rng.next() % 60) as u32;
            let second = if idx.is_multiple_of(4) {
                (rng.next() % 60) as u32
            } else {
                0
            };
            (ed, hour, minute, second)
        };

        let (year, month, day) = civil_from_epoch_day(ed);
        let location = if idx.is_multiple_of(5) {
            p34[rng.next() % p34.len()].id.clone()
        } else if idx % 5 == 1 {
            p63[rng.next() % p63.len()].code.clone()
        } else if idx.is_multiple_of(11) {
            special_zones[rng.next() % special_zones.len()].id.clone()
        } else {
            districts[rng.next() % districts.len()].code.clone()
        };

        let migration_destination = if idx.is_multiple_of(3) {
            Some(LocationQuery::NameOrCode(p34[rng.next() % p34.len()].id.clone()))
        } else {
            None
        };

        let manual = idx.is_multiple_of(3);
        let mai_hoa = idx % 3 == 1;
        let liuyao_lines = if manual {
            Some((0..6).map(|_| line_choices[rng.next() % 4]).collect())
        } else {
            None
        };

        let b0 = (rng.next() % 12) as i64;
        let candidate_branches = if idx.is_multiple_of(2) {
            vec![b0, (b0 + 1) % 12]
        } else {
            (0..12).collect()
        };

        let cm = calendar_modes[rng.next() % 3];
        let lp = leap_policies[rng.next() % 4];
        let lz = late_zi_policies[rng.next() % 2];
        let gender = genders[rng.next() % 2];
        let target_year = if idx.is_multiple_of(4) {
            None
        } else {
            Some(2025 + (rng.next() % 4) as i32)
        };
        let user_age = (16 + (rng.next() % 60)) as f64;
        let answer_option_idx = rng.next() % 6;

        vectors.push(FullStackVec {
            birth: NormalizeBirthInput {
                year,
                month,
                day,
                hour,
                minute,
                second: Some(second),
                location: LocationQuery::NameOrCode(location),
                iana_time_zone: None,
                calendar_mode: Some(cm),
                leap_month_policy: Some(lp),
                late_zi_policy: Some(lz),
                time_mode: None,
                migration_destination,
            },
            gender,
            target_year,
            liuyao_lines,
            cast_mai_hoa: mai_hoa,
            user_age,
            answer_option_idx,
            candidate_branches,
        });
    }

    vectors
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RectificationEvalView {
    initial: RectificationState,
    selected_question_id: Option<String>,
    expected_info_gain_millibits: i64,
    chosen_option_id: Option<String>,
    updated: RectificationState,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FullStackEvalView<'a> {
    chart: &'a ChartIR,
    dag_report: &'a SolverReportIR,
    rectification: &'a RectificationEvalView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PalaceScorePair {
    nam_phai: Vec<ExpertPalaceScore>,
    toan_thu: Vec<ExpertPalaceScore>,
}

#[test]
fn suite1_full_stack_1200_solver_and_scoring_lockstep() {
    let (geo_ctx, east_ctx, solver_ctx) = load_contexts();
    let vecs = build_full_stack_vectors(&geo_ctx, 1200);
    assert_eq!(vecs.len(), 1200);

    let mut full_agg = Sha256::new();
    let mut dag_agg = Sha256::new();
    let mut rect_agg = Sha256::new();
    let mut ps_agg = Sha256::new();

    for v in &vecs {
        let temporal = geo_ctx
            .normalize_birth_temporal(&v.birth)
            .expect("normalizeBirthTemporal");
        let chart = east_ctx
            .compile_chart_ir(
                &geo_ctx,
                &CompileChartInput {
                    temporal: &temporal,
                    gender: v.gender,
                    target_year: v.target_year,
                    liuyao_lines: v.liuyao_lines.as_deref(),
                    liuyao_focus_relative: None,
                    cast_mai_hoa: v.cast_mai_hoa,
                    include_bac_phai_phi_tinh: false,
                },
            )
            .expect("compileChartIR");

        let dag_report = solver_ctx
            .evaluate_rules_dag(&east_ctx, &chart, None, None)
            .expect("evaluateRulesDAG");

        let rect_init = sovana_solver::create_initial_rectification_state(Some(
            &InitRectificationOptions {
                candidate_branches: Some(v.candidate_branches.clone()),
                prior_weights: None,
                max_questions: Some(5),
                user_age: Some(v.user_age),
            },
        ))
        .expect("createInitialRectificationState");

        let next_pick = solver_ctx
            .select_next_question(&rect_init, None)
            .expect("selectNextQuestion");
        let mut rect_after = rect_init.clone();
        let mut chosen_option_id = None;
        let (selected_question_id, expected_info_gain_millibits) = match &next_pick {
            Some(pick) if !pick.question.options.is_empty() => {
                let opt = &pick.question.options[v.answer_option_idx % pick.question.options.len()];
                chosen_option_id = Some(opt.id.clone());
                rect_after = solver_ctx
                    .answer_question(&rect_init, &pick.question_id, &opt.id, None)
                    .expect("answerQuestion");
                (Some(pick.question_id.clone()), pick.expected_info_gain_millibits)
            }
            Some(pick) => (Some(pick.question_id.clone()), pick.expected_info_gain_millibits),
            None => (None, 0),
        };

        let rectification = RectificationEvalView {
            initial: rect_init,
            selected_question_id,
            expected_info_gain_millibits,
            chosen_option_id,
            updated: rect_after,
        };

        let full_hash = sha256_canonical(&FullStackEvalView {
            chart: &chart,
            dag_report: &dag_report,
            rectification: &rectification,
        })
        .expect("sha full");
        let dag_hash = sha256_canonical(&dag_report).expect("sha dag");
        let rect_hash = sha256_canonical(&rectification).expect("sha rect");
        let ps_hash = sha256_canonical(&PalaceScorePair {
            nam_phai: compute_expert_palace_scores(&chart.ziwei_nam_phai),
            toan_thu: compute_expert_palace_scores(&chart.ziwei_toan_thu),
        })
        .expect("sha palaceScores");

        full_agg.update(full_hash.as_bytes());
        dag_agg.update(dag_hash.as_bytes());
        rect_agg.update(rect_hash.as_bytes());
        ps_agg.update(ps_hash.as_bytes());
    }

    assert_eq!(
        dag_agg.finalize_hex(),
        "222fad6b6038841ee361df7a2fadc2651d931f848d4759483c5f3771b6a209c0"
    );
    assert_eq!(
        rect_agg.finalize_hex(),
        "129efe21d9c3a5f77cfa7fcdeae2bcfbdf9d3f8079e3301a3240ffa055b902fa"
    );
    assert_eq!(
        full_agg.finalize_hex(),
        "2c234cb8a3a26a46942b3ded26f1ef001e2bf0957148e15cf82bf0c14e7f3791"
    );
    assert_eq!(
        ps_agg.finalize_hex(),
        "f64015c7f38b64afe34c84220e3ca5ce08c50494b75a219bf6cd1a9e07730c07"
    );
}

#[test]
fn suite2_church_rosser_100_permutations_and_filters() {
    let (geo_ctx, east_ctx, solver_ctx) = load_contexts();
    let temp = geo_ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 1980,
            month: 8,
            day: 15,
            hour: 12,
            minute: 0,
            second: Some(0),
            location: LocationQuery::NameOrCode("Hà Nội".to_string()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnUtc7),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })
        .expect("temp");
    let chart_canh = east_ctx
        .compile_chart_ir(
            &geo_ctx,
            &CompileChartInput {
                temporal: &temp,
                gender: Gender::Male,
                target_year: None,
                liuyao_lines: None,
                liuyao_focus_relative: None,
                cast_mai_hoa: true,
                include_bac_phai_phi_tinh: false,
            },
        )
        .expect("chart");

    let baseline_report = solver_ctx
        .evaluate_rules_dag(&east_ctx, &chart_canh, None, None)
        .expect("baseline dag");
    let baseline_sha = sha256_canonical(&baseline_report).expect("sha baseline");
    assert_eq!(
        baseline_sha,
        "26ea037140ecdac9c98f2fd3bfaac8dcb6d2bd7db7befc3b748ee3aa9223c271"
    );

    let mut rng = Xorshift32(0x14_04_12_10);
    let mut perm = solver_ctx.sample_rules.clone();
    for p in 0..100 {
        for j in (1..perm.len()).rev() {
            let k = rng.next() % (j + 1);
            perm.swap(j, k);
        }
        let report = solver_ctx
            .evaluate_rules_dag(&east_ctx, &chart_canh, Some(&perm), None)
            .expect("perm dag");
        let sha = sha256_canonical(&report).expect("sha perm");
        assert_eq!(sha, baseline_sha, "Church-Rosser violated at perm {p}");
    }

    let filtered = solver_ctx
        .evaluate_rules_dag(
            &east_ctx,
            &chart_canh,
            None,
            Some(&IsomorphicContextFilter {
                career_category: Some("TECH".to_string()),
                setting: Some("URBAN".to_string()),
            }),
        )
        .expect("filtered dag");
    assert_eq!(
        sha256_canonical(&filtered).expect("sha filtered"),
        "ea9a27a2d6efd52fffb7d79f0ebc3df8ee598019663cb45bd8acedf36389e12f"
    );
}

#[test]
fn suite3_extended_ast_and_v2_phi_tinh_lockstep() {
    let (geo_ctx, east_ctx, solver_ctx) = load_contexts();

    let sample_dates = [
        (1980, 8, 15, 0, 30, "Đà Nẵng", Gender::Male, [7u8, 8, 7, 8, 7, 8]),
        (1995, 3, 21, 1, 15, "Hà Nội", Gender::Female, [6, 7, 8, 9, 7, 8]),
        (2002, 11, 4, 21, 40, "TP. Hồ Chí Minh", Gender::Male, [6, 7, 8, 9, 7, 8]),
    ];
    let expected_ast_shas = [
        "bfdd831f8c51d72b7849588dd0651b5d23119046694361ef1d33ab7e7d389f09",
        "9759d26153221d48ec2cb07f3c03e4fe5766538f4c2fb64bb7b857feedd110d8",
        "c152cd22d919bb78ff4e60e9431bfbd802dc814a7b212fbd62bd506f05086de0",
    ];

    for (i, &(year, month, day, hour, minute, loc, gender, lines)) in
        sample_dates.iter().enumerate()
    {
        let t = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year,
                month,
                day,
                hour,
                minute,
                second: Some(0),
                location: LocationQuery::NameOrCode(loc.to_string()),
                iana_time_zone: None,
                calendar_mode: None,
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .expect("t");
        let mut ch = east_ctx
            .compile_chart_ir(
                &geo_ctx,
                &CompileChartInput {
                    temporal: &t,
                    gender,
                    target_year: None,
                    liuyao_lines: Some(&lines),
                    liuyao_focus_relative: None,
                    cast_mai_hoa: false,
                    include_bac_phai_phi_tinh: false,
                },
            )
            .expect("ch");

        let menh = ch
            .ziwei_nam_phai
            .palaces
            .iter()
            .find(|p| p.palace_name == "Mệnh")
            .unwrap()
            .clone();
        let than = ch
            .ziwei_nam_phai
            .palaces
            .iter()
            .find(|p| p.is_than || p.branch_index == ch.ziwei_nam_phai.than_branch)
            .unwrap()
            .clone();
        let vcd = ch
            .ziwei_nam_phai
            .palaces
            .iter()
            .find(|p| p.major_stars.is_empty())
            .unwrap_or(&ch.ziwei_nam_phai.palaces[0])
            .clone();
        let mut sorted_pals = ch.ziwei_nam_phai.palaces.clone();
        sorted_pals.sort_by_key(|p| p.branch_index);
        let two_star_pal = sorted_pals
            .into_iter()
            .find(|p| p.major_stars.len() + p.minor_stars.len() >= 2)
            .unwrap();
        let pair_stars: Vec<String> = two_star_pal
            .major_stars
            .iter()
            .chain(two_star_pal.minor_stars.iter())
            .take(2)
            .map(|s| s.name.clone())
            .collect();
        let pick_star = |b: usize| -> String {
            let pal = ch
                .ziwei_nam_phai
                .palaces
                .iter()
                .find(|p| p.branch_index == b % 12)
                .unwrap();
            pal.major_stars
                .first()
                .or_else(|| pal.minor_stars.first())
                .map(|s| s.name.clone())
                .unwrap_or_else(|| pal.thai_tue_star.clone())
        };

        let ly = ch.liuyao.as_mut().unwrap();
        let the_idx = ly.lines.iter().position(|l| l.is_the).unwrap();
        let the_branch = ly.lines[the_idx].branch_index;
        ly.month_branch_index = 2;
        ly.nhat_than_branch = (the_branch + 6) % 12;
        for (idx, l) in ly.lines.iter_mut().enumerate() {
            if idx == the_idx {
                l.is_moving = false;
                l.element_vi = "Hỏa".to_string();
                l.is_tuan_khong = true;
                l.is_nguyet_pha = false;
            } else if idx == 0 {
                l.is_tuan_khong = false;
                l.is_nguyet_pha = true;
            } else {
                l.is_tuan_khong = false;
                l.is_nguyet_pha = false;
            }
        }
        ly.phuc_than = vec![
            LiuyaoPhucThanIR {
                line_number: 1,
                missing_relative_vi: "Thê Tài".to_string(),
                stem_index: 0,
                branch_index: 4,
                branch_vi: "Thìn".to_string(),
                element_vi: "Hỏa".to_string(),
                phi_than_branch_vi: "Dần".to_string(),
                phi_than_element_vi: "Mộc".to_string(),
                phi_than_relative_vi: "Huynh Đệ".to_string(),
                phi_sinh_phuc: false,
                phi_khac_phuc: false,
                phuc_khac_phi: false,
                phi_blocks_phuc: false,
                status: LiuyaoPhucThanStatus::HuuDung,
                reasons_vi: Vec::new(),
            },
            LiuyaoPhucThanIR {
                line_number: 2,
                missing_relative_vi: "Quan Quỷ".to_string(),
                stem_index: 1,
                branch_index: 6,
                branch_vi: "Ngọ".to_string(),
                element_vi: "Mộc".to_string(),
                phi_than_branch_vi: "Thân".to_string(),
                phi_than_element_vi: "Kim".to_string(),
                phi_than_relative_vi: "Phụ Mẫu".to_string(),
                phi_sinh_phuc: false,
                phi_khac_phuc: false,
                phuc_khac_phi: false,
                phi_blocks_phuc: false,
                status: LiuyaoPhucThanStatus::HuuDung,
                reasons_vi: Vec::new(),
            },
        ];

        let mk_rule = |id: &str, silo: RuleSilo, domain: &str, pol: RulePolarity, when: ConditionAST, claim: &str| RuleIR {
            id: id.to_string(),
            silo,
            stratum: 1,
            domain: domain.to_string(),
            polarity: pol,
            when,
            claim_vi: claim.to_string(),
            classical_source: "Lockstep".to_string(),
            actionable_advice_vi: None,
            career_category: None,
            career_categories: None,
            setting: None,
            settings: None,
        };

        let no_boc_b = ch
            .ziwei_toan_thu
            .palaces
            .iter()
            .find(|p| p.palace_name == "Nô Bộc")
            .unwrap()
            .branch_index;
        let mut ast_rules = vec![
            mk_rule(
                "LS-BRANCH-THAN",
                RuleSilo::NamPhai,
                "menh",
                RulePolarity::Cat,
                ConditionAST::PalaceBranchIn {
                    palace: "Thân".to_string(),
                    branches: vec![than.branch_index],
                    silo: None,
                },
                "Thân branch",
            ),
            mk_rule(
                "LS-BRANCH-GIAOHUU",
                RuleSilo::ToanThu,
                "menh",
                RulePolarity::Cat,
                ConditionAST::PalaceBranchIn {
                    palace: "Giao Hữu".to_string(),
                    branches: vec![no_boc_b],
                    silo: None,
                },
                "Giao Hữu branch",
            ),
        ];
        for (r_idx, rel) in ["opposite", "prev", "next", "nhi_hop"].iter().enumerate() {
            let b = menh.branch_index;
            let target = match *rel {
                "opposite" => (b + 6) % 12,
                "prev" => (b + 11) % 12,
                "next" => (b + 1) % 12,
                _ => (13 - b) % 12,
            };
            ast_rules.push(mk_rule(
                &format!("LS-REL-{r_idx}-{rel}"),
                RuleSilo::NamPhai,
                "menh",
                RulePolarity::Cat,
                ConditionAST::StarInRelativePalace {
                    palace: "Mệnh".to_string(),
                    relation: (*rel).to_string(),
                    star: pick_star(target),
                    silo: None,
                },
                &format!("Rel {rel}"),
            ));
        }
        ast_rules.push(mk_rule(
            "LS-MAJOR-COUNT",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Trung,
            ConditionAST::PalaceMajorCount {
                palace: vcd.palace_name.clone(),
                min: None,
                max: None,
                exact: Some(vcd.major_stars.len()),
                silo: None,
            },
            "Major count",
        ));
        ast_rules.push(mk_rule(
            "LS-STAR-COUNT",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Cat,
            ConditionAST::PalaceStarCountIn {
                palace: two_star_pal.palace_name.clone(),
                stars: vec![
                    pair_stars[0].clone(),
                    pair_stars[0].clone(),
                    pair_stars[1].clone(),
                ],
                min: 2,
                max: Some(2),
                silo: None,
            },
            "Star count",
        ));
        ast_rules.push(mk_rule(
            "LS-COLOC-PAL",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Cat,
            ConditionAST::StarCoLocated {
                palace: Some(two_star_pal.palace_name.clone()),
                stars: vec![pair_stars[1].clone(), pair_stars[0].clone()],
                silo: None,
            },
            "Co-located palace",
        ));
        ast_rules.push(mk_rule(
            "LS-COLOC-ANY",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Cat,
            ConditionAST::StarCoLocated {
                palace: None,
                stars: vec![pair_stars[1].clone(), pair_stars[0].clone()],
                silo: None,
            },
            "Co-located any",
        ));
        for flag in [
            LiuyaoStateFlag::HasPhucThan,
            LiuyaoStateFlag::PhiSinhPhuc,
            LiuyaoStateFlag::PhiKhacPhuc,
            LiuyaoStateFlag::PhiLamKhongPha,
            LiuyaoStateFlag::TheAmDong,
        ] {
            ast_rules.push(mk_rule(
                &format!("LS-LY-{}", flag.as_str()),
                RuleSilo::Liuyao,
                "quan",
                RulePolarity::Cat,
                ConditionAST::LiuyaoStateFlag { flag },
                &format!("Liuyao {}", flag.as_str()),
            ));
        }
        ast_rules.push(mk_rule(
            "LS-VCD-FLAG",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Trung,
            ConditionAST::VoChinhDieu {
                palace: vcd.palace_name.clone(),
                value: vcd.vo_chinh_dieu,
                silo: None,
            },
            "VCD flag",
        ));
        ast_rules.push(mk_rule(
            "LS-TAM-KHONG-0",
            RuleSilo::NamPhai,
            "menh",
            RulePolarity::Cat,
            ConditionAST::TamKhongInTamPhuong {
                palace: "Mệnh".to_string(),
                min_count: 0,
                silo: None,
            },
            "Tam Khong check",
        ));

        let rep = solver_ctx
            .evaluate_rules_dag(&east_ctx, &ch, Some(&ast_rules), None)
            .expect("ast rep");
        assert_eq!(rep.nodes.len(), ast_rules.len());
        assert_eq!(sha256_canonical(&rep).expect("sha"), expected_ast_shas[i]);
    }

    // 120 V2-M1 Bac Phai Phi Tinh DAG + PalaceScores
    let phi_tinh_rules = vec![
        RuleIR {
            id: "V2-FLY-ANY".to_string(),
            silo: RuleSilo::BacPhaiPhiTinh,
            stratum: 1,
            domain: "menh".to_string(),
            polarity: RulePolarity::Cat,
            when: ConditionAST::PalaceFliesSihuaTo {
                from_palace: "Mệnh".to_string(),
                to_palace: "Tài Bạch".to_string(),
                transform: "Hóa Lộc".to_string(),
                mode: Some(FlySihuaMode::Any),
                silo: None,
            },
            claim_vi: "Mệnh phi Lộc tới Tài".to_string(),
            classical_source: "Toàn Thư".to_string(),
            actionable_advice_vi: None,
            career_category: None,
            career_categories: None,
            setting: None,
            settings: None,
        },
        RuleIR {
            id: "V2-TH-SONG".to_string(),
            silo: RuleSilo::BacPhaiPhiTinh,
            stratum: 1,
            domain: "quan".to_string(),
            polarity: RulePolarity::Trung,
            when: ConditionAST::PalaceHasTuHoa {
                palace: "Quan Lộc".to_string(),
                direction: Some(TuHoaDirectionFilter::SongTuHoa),
                transform: None,
                silo: None,
            },
            claim_vi: "Quan Lộc Song Tự Hóa".to_string(),
            classical_source: "Toàn Thư".to_string(),
            actionable_advice_vi: None,
            career_category: None,
            career_categories: None,
            setting: None,
            settings: None,
        },
        RuleIR {
            id: "V2-LN-NOI".to_string(),
            silo: RuleSilo::BacPhaiPhiTinh,
            stratum: 1,
            domain: "menh".to_string(),
            polarity: RulePolarity::Cat,
            when: ConditionAST::LaiNhanCungIn {
                palaces: None,
                palace_group: Some(ZiweiPalaceGroup::LucNoiCung),
                silo: None,
            },
            claim_vi: "Lai Nhân Lục Nội".to_string(),
            classical_source: "Toàn Thư".to_string(),
            actionable_advice_vi: None,
            career_category: None,
            career_categories: None,
            setting: None,
            settings: None,
        },
    ];

    let mut v2_dag_agg = Sha256::new();
    let mut v2_score_agg = Sha256::new();
    for i in 0..120i32 {
        let year = 1965 + ((i * 7) % 45);
        let month = 1 + ((i * 5) % 12) as u32;
        let day = 1 + ((i * 11) % 28) as u32;
        let hour = ((i * 2) % 24) as u32;
        let gender = if i % 2 == 0 {
            Gender::Male
        } else {
            Gender::Female
        };
        let loc = if i % 3 == 0 {
            "Hà Nội"
        } else if i % 3 == 1 {
            "Sài Gòn"
        } else {
            "Đà Nẵng"
        };
        let t = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year,
                month,
                day,
                hour,
                minute: 15,
                second: Some(0),
                location: LocationQuery::NameOrCode(loc.to_string()),
                iana_time_zone: None,
                calendar_mode: None,
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .expect("t");
        let ch = east_ctx
            .compile_chart_ir(
                &geo_ctx,
                &CompileChartInput {
                    temporal: &t,
                    gender,
                    target_year: Some(2026),
                    liuyao_lines: None,
                    liuyao_focus_relative: None,
                    cast_mai_hoa: false,
                    include_bac_phai_phi_tinh: true,
                },
            )
            .expect("ch");
        let dag_rep = solver_ctx
            .evaluate_rules_dag(&east_ctx, &ch, Some(&phi_tinh_rules), None)
            .expect("v2 dag");
        let bp = ch.ziwei_bac_phai_phi_tinh.as_ref().unwrap();
        let sc = compute_expert_palace_scores(bp);
        v2_dag_agg.update(sha256_canonical(&dag_rep).unwrap().as_bytes());
        v2_score_agg.update(sha256_canonical(&sc).unwrap().as_bytes());
    }
    assert_eq!(
        v2_dag_agg.finalize_hex(),
        "45f3b2dd331d2d7f342d93ce57a8692b3cb601da04aaf4f6b64632670aca570b"
    );
    assert_eq!(
        v2_score_agg.finalize_hex(),
        "6c8938b64a510aa61f6963d927a7a8dc573255d2d2faa13cca0443337037c64f"
    );
}

#[test]
fn suite4_hop_ban_36_pairs_3mode_lockstep() {
    let (geo_ctx, east_ctx, solver_ctx) = load_contexts();
    let mut hb_rng = Xorshift32(0x2026_0501);
    let hb_silos = [
        ZiweiSilo::NamPhai,
        ZiweiSilo::ToanThu,
        ZiweiSilo::BacPhaiPhiTinh,
    ];
    let hb_locs = ["Hà Nội", "Sài Gòn", "Đà Nẵng", "Huế", "Cần Thơ", "Hải Phòng"];
    let hb_cals = [
        CalendarMode::VnHistorical,
        CalendarMode::VnUtc7,
        CalendarMode::CnUtc8,
    ];

    struct PersonSpec {
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        gender: Gender,
        location: String,
        cal: CalendarMode,
    }
    struct HopBanCase {
        person_a: PersonSpec,
        person_b: PersonSpec,
        silo: ZiweiSilo,
        target_year: Option<i32>,
        chart_target_year: Option<i32>,
        label_a: Option<String>,
        label_b: Option<String>,
    }

    let mk_p = |y, m, d, h, min, gender, loc: &str, cal| PersonSpec {
        year: y,
        month: m,
        day: d,
        hour: h,
        minute: min,
        gender,
        location: loc.to_string(),
        cal,
    };

    let mut cases = vec![
        HopBanCase {
            person_a: mk_p(1978, 4, 15, 9, 30, Gender::Male, "Hà Nội", CalendarMode::VnHistorical),
            person_b: mk_p(2006, 8, 20, 14, 15, Gender::Female, "Hà Nội", CalendarMode::VnHistorical),
            silo: ZiweiSilo::NamPhai,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("Phụ Huynh".to_string()),
            label_b: Some("Con Gái".to_string()),
        },
        HopBanCase {
            person_a: mk_p(2006, 8, 20, 14, 15, Gender::Female, "Hà Nội", CalendarMode::VnHistorical),
            person_b: mk_p(1978, 4, 15, 9, 30, Gender::Male, "Hà Nội", CalendarMode::VnHistorical),
            silo: ZiweiSilo::NamPhai,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("Con Gái".to_string()),
            label_b: Some("Phụ Huynh".to_string()),
        },
        HopBanCase {
            person_a: mk_p(1968, 5, 15, 1, 15, Gender::Female, "Sài Gòn", CalendarMode::VnHistorical),
            person_b: mk_p(1996, 11, 3, 21, 40, Gender::Male, "Đà Nẵng", CalendarMode::VnHistorical),
            silo: ZiweiSilo::ToanThu,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("Mẹ".to_string()),
            label_b: Some("Con Trai".to_string()),
        },
        HopBanCase {
            person_a: mk_p(1980, 8, 15, 10, 30, Gender::Male, "Đà Nẵng", CalendarMode::VnUtc7),
            person_b: mk_p(2012, 2, 19, 6, 0, Gender::Male, "Huế", CalendarMode::VnUtc7),
            silo: ZiweiSilo::BacPhaiPhiTinh,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("Cha (Canh)".to_string()),
            label_b: Some("Con (Nhâm)".to_string()),
        },
        HopBanCase {
            person_a: mk_p(1992, 6, 15, 10, 0, Gender::Female, "Hà Nội", CalendarMode::VnHistorical),
            person_b: mk_p(1992, 6, 15, 10, 0, Gender::Female, "Hà Nội", CalendarMode::VnHistorical),
            silo: ZiweiSilo::NamPhai,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("Bản A".to_string()),
            label_b: Some("Bản B".to_string()),
        },
        HopBanCase {
            person_a: mk_p(1995, 3, 10, 7, 45, Gender::Female, "Cần Thơ", CalendarMode::VnHistorical),
            person_b: mk_p(2024, 9, 5, 15, 20, Gender::Male, "Cần Thơ", CalendarMode::VnHistorical),
            silo: ZiweiSilo::BacPhaiPhiTinh,
            target_year: Some(2026),
            chart_target_year: None,
            label_a: Some("   ".to_string()),
            label_b: None,
        },
        HopBanCase {
            person_a: mk_p(1985, 4, 16, 10, 0, Gender::Male, "Huế", CalendarMode::CnUtc8),
            person_b: mk_p(1988, 12, 28, 23, 15, Gender::Female, "Hải Phòng", CalendarMode::VnUtc7),
            silo: ZiweiSilo::ToanThu,
            target_year: None,
            chart_target_year: Some(2027),
            label_a: Some("Minh".to_string()),
            label_b: Some("Lan".to_string()),
        },
        HopBanCase {
            person_a: mk_p(1972, 7, 22, 17, 5, Gender::Male, "Hà Nội", CalendarMode::VnHistorical),
            person_b: mk_p(1998, 1, 9, 3, 50, Gender::Male, "Sài Gòn", CalendarMode::VnHistorical),
            silo: ZiweiSilo::BacPhaiPhiTinh,
            target_year: Some(2028),
            chart_target_year: None,
            label_a: Some("Đối tác A".to_string()),
            label_b: Some("Đối tác B".to_string()),
        },
    ];

    for i in cases.len()..36 {
        let is_pc = i.is_multiple_of(3);
        let year_a = if is_pc {
            1958 + (hb_rng.next() % 30) as i32
        } else {
            1970 + (hb_rng.next() % 35) as i32
        };
        let year_b = if is_pc {
            year_a + 22 + (hb_rng.next() % 14) as i32
        } else {
            1970 + (hb_rng.next() % 35) as i32
        };
        let pa = PersonSpec {
            year: year_a,
            month: 1 + (hb_rng.next() % 12) as u32,
            day: 1 + (hb_rng.next() % 28) as u32,
            hour: (hb_rng.next() % 24) as u32,
            minute: ((hb_rng.next() % 4) * 15) as u32,
            gender: if i.is_multiple_of(2) {
                Gender::Male
            } else {
                Gender::Female
            },
            location: hb_locs[hb_rng.next() % hb_locs.len()].to_string(),
            cal: hb_cals[hb_rng.next() % hb_cals.len()],
        };
        let pb = PersonSpec {
            year: year_b,
            month: 1 + (hb_rng.next() % 12) as u32,
            day: 1 + (hb_rng.next() % 28) as u32,
            hour: (hb_rng.next() % 24) as u32,
            minute: ((hb_rng.next() % 4) * 15) as u32,
            gender: if (i + usize::from(!i.is_multiple_of(4))).is_multiple_of(2) {
                Gender::Male
            } else {
                Gender::Female
            },
            location: hb_locs[hb_rng.next() % hb_locs.len()].to_string(),
            cal: hb_cals[hb_rng.next() % hb_cals.len()],
        };
        cases.push(HopBanCase {
            person_a: pa,
            person_b: pb,
            silo: hb_silos[i % hb_silos.len()],
            target_year: Some(2024 + (i % 7) as i32),
            chart_target_year: None,
            label_a: Some(format!("Người A#{i}")),
            label_b: Some(format!("Người B#{i}")),
        });
    }

    let mut hb_agg = Sha256::new();
    for (i, hc) in cases.iter().enumerate() {
        let mk_chart = |ps: &PersonSpec, ty: Option<i32>| {
            let t = geo_ctx
                .normalize_birth_temporal(&NormalizeBirthInput {
                    year: ps.year,
                    month: ps.month,
                    day: ps.day,
                    hour: ps.hour,
                    minute: ps.minute,
                    second: Some(0),
                    location: LocationQuery::NameOrCode(ps.location.clone()),
                    iana_time_zone: None,
                    calendar_mode: Some(ps.cal),
                    leap_month_policy: None,
                    late_zi_policy: None,
                    time_mode: None,
                    migration_destination: None,
                })
                .unwrap();
            east_ctx
                .compile_chart_ir(
                    &geo_ctx,
                    &CompileChartInput {
                        temporal: &t,
                        gender: ps.gender,
                        target_year: ty,
                        liuyao_lines: None,
                        liuyao_focus_relative: None,
                        cast_mai_hoa: false,
                        include_bac_phai_phi_tinh: hc.silo == ZiweiSilo::BacPhaiPhiTinh,
                    },
                )
                .unwrap()
        };
        let chart_ty = hc.chart_target_year.or(hc.target_year);
        let c_a = mk_chart(&hc.person_a, chart_ty);
        let c_b = mk_chart(&hc.person_b, chart_ty);
        let rep = solver_ctx
            .evaluate_hop_ban(
                &east_ctx,
                &c_a,
                &c_b,
                Some(&HopBanOptions {
                    silo: Some(hc.silo),
                    target_year: hc.target_year,
                    label_a: hc.label_a.as_deref(),
                    label_b: hc.label_b.as_deref(),
                }),
            )
            .expect("evaluateHopBan");
        let h = sha256_canonical(&rep).unwrap();
        if i == 0 {
            assert_eq!(
                h,
                "9ea71ca29a517d44614102f09042b8576790441f470c52580dc83cda91b10f7a"
            );
        }
        hb_agg.update(h.as_bytes());
    }

    assert_eq!(
        hb_agg.finalize_hex(),
        "db1eba1908af4027439752da2dac04e1464d5b0d973cda96d986e5bd8ae5fc15"
    );
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RectClampView {
    state: RectificationState,
    selected_question_id: Option<String>,
    expected_info_gain_millibits: i64,
}

#[test]
fn suite5_rectify_age_clamp_sessions_priors_and_invariant_intersection() {
    let (geo_ctx, east_ctx, solver_ctx) = load_contexts();

    let mk_bank_q = |id: &str, cat, cohort: &str, min_a: f64, max_a: f64, prompt: &str, opts: &[(&str, &str)], row_a: [f64; 12], row_b: [f64; 12]| {
        let mut mat = BTreeMap::new();
        mat.insert(opts[0].0.to_string(), LikelihoodRow::Array(row_a.to_vec()));
        mat.insert(opts[1].0.to_string(), LikelihoodRow::Array(row_b.to_vec()));
        RectificationQuestion {
            id: id.to_string(),
            category: cat,
            age_cohort: Some(cohort.to_string()),
            min_age: Some(min_a),
            max_age: Some(max_a),
            prompt_vi: prompt.to_string(),
            options: opts
                .iter()
                .map(|(oid, lbl)| RectificationOption {
                    id: (*oid).to_string(),
                    label_vi: (*lbl).to_string(),
                })
                .collect(),
            likelihood_matrix_micro: LikelihoodMatrixInput::ByOption(mat),
            chart_predicates: None,
        }
    };

    let clamp_bank = vec![
        mk_bank_q(
            "CLAMP-YOUNG",
            RectificationCategory::RetrodictiveTimeline,
            "UNDER_25",
            0.0,
            24.0,
            "Câu hỏi nhóm dưới 25 tuổi",
            &[("Y_A", "Phương án A"), ("Y_B", "Phương án B")],
            [900000.0, 900000.0, 900000.0, 900000.0, 900000.0, 900000.0, 100000.0, 100000.0, 100000.0, 100000.0, 100000.0, 100000.0],
            [100000.0, 100000.0, 100000.0, 100000.0, 100000.0, 100000.0, 900000.0, 900000.0, 900000.0, 900000.0, 900000.0, 900000.0],
        ),
        mk_bank_q(
            "CLAMP-MID",
            RectificationCategory::SomaticMedical,
            "AGE_25_40",
            25.0,
            40.0,
            "Câu hỏi nhóm 25 đến 40 tuổi",
            &[("M_A", "Phương án A"), ("M_B", "Phương án B")],
            [850000.0, 850000.0, 850000.0, 850000.0, 850000.0, 850000.0, 150000.0, 150000.0, 150000.0, 150000.0, 150000.0, 150000.0],
            [150000.0, 150000.0, 150000.0, 150000.0, 150000.0, 150000.0, 850000.0, 850000.0, 850000.0, 850000.0, 850000.0, 850000.0],
        ),
        mk_bank_q(
            "CLAMP-SENIOR",
            RectificationCategory::KinshipTopology,
            "OVER_40",
            41.0,
            120.0,
            "Câu hỏi nhóm trên 40 tuổi",
            &[("S_A", "Phương án A"), ("S_B", "Phương án B")],
            [800000.0, 800000.0, 800000.0, 800000.0, 800000.0, 800000.0, 200000.0, 200000.0, 200000.0, 200000.0, 200000.0, 200000.0],
            [200000.0, 200000.0, 200000.0, 200000.0, 200000.0, 200000.0, 800000.0, 800000.0, 800000.0, 800000.0, 800000.0, 800000.0],
        ),
    ];

    let clamp_ages: [Option<f64>; 12] = [
        Some(-5.0),
        Some(-0.5),
        Some(0.0),
        Some(0.9),
        Some(24.9),
        Some(25.0),
        Some(40.9),
        Some(41.0),
        Some(120.0),
        Some(120.7),
        Some(126.0),
        None,
    ];
    let mut clamp_agg = Sha256::new();
    for age in clamp_ages {
        let st = sovana_solver::create_initial_rectification_state(Some(
            &InitRectificationOptions {
                user_age: age,
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(st.user_age, age);
        let sel = solver_ctx
            .select_next_question(&st, Some(&clamp_bank))
            .unwrap();
        let h = sha256_canonical(&RectClampView {
            state: st,
            selected_question_id: sel.as_ref().map(|s| s.question_id.clone()),
            expected_info_gain_millibits: sel
                .as_ref()
                .map_or(0, |s| s.expected_info_gain_millibits),
        })
        .unwrap();
        clamp_agg.update(h.as_bytes());
    }
    assert_eq!(
        clamp_agg.finalize_hex(),
        "04537b47354e1a0f3c234ace894e356d1f164d03733342cd4d6d199dc36782be"
    );

    // Chart-conditioned sessions & Invariant Intersection
    let mut cand_charts = Vec::with_capacity(12);
    for b in 0..12u32 {
        let t = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: 1990,
                month: 6,
                day: 15,
                hour: b * 2,
                minute: 30,
                second: Some(0),
                location: LocationQuery::NameOrCode("Hà Nội".to_string()),
                iana_time_zone: None,
                calendar_mode: Some(CalendarMode::VnUtc7),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap();
        cand_charts.push(
            east_ctx
                .compile_chart_ir(
                    &geo_ctx,
                    &CompileChartInput {
                        temporal: &t,
                        gender: Gender::Female,
                        target_year: Some(2026),
                        liuyao_lines: None,
                        liuyao_focus_relative: None,
                        cast_mai_hoa: false,
                        include_bac_phai_phi_tinh: false,
                    },
                )
                .unwrap(),
        );
    }

    let amb = [4i64, 5, 6];
    let session_exact = solver_ctx
        .create_rectification_session_from_charts(
            &east_ctx,
            &cand_charts,
            Some(&CreateRectificationSessionOptions {
                mode: Some(BirthTimeCertaintyMode::ExactTime),
                center_branch: Some(5),
                ambiguous_branches: Some(&amb),
                user_age: Some(36.0),
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&session_exact).unwrap(),
        "c48fc2d50b5846fd68146fb97d67fda2f17eca0e735a9ffd995352608b9e7547"
    );

    let session_window = solver_ctx
        .create_rectification_session_from_charts(
            &east_ctx,
            &cand_charts,
            Some(&CreateRectificationSessionOptions {
                mode: Some(BirthTimeCertaintyMode::TimeWindow),
                birth_time_window: Some(BirthTimeWindow::Chieu),
                user_age: Some(36.0),
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&session_window).unwrap(),
        "04bc51422a9fddbca33c1b941a92d7a12041c0d8fcdefe7f816fef0be1766d86"
    );

    let cand_reports: Vec<SolverReportIR> = cand_charts
        .iter()
        .map(|c| solver_ctx.evaluate_rules_dag(&east_ctx, c, None, None).unwrap())
        .collect();
    let inv_report = compute_invariant_intersection_plain(
        &cand_reports,
        &cand_charts[0].bazi,
        InvariantProbsOrState::State(&session_exact.state),
    );
    assert_eq!(
        sha256_canonical(&inv_report).unwrap(),
        "e6046d3fcba4b7a5bba1fc42ea553c65fc51fcd095b5c8f40207bbcc75d32a66"
    );

    // Multi-turn walk
    let mut st_walk = session_exact.state.clone();
    let pick1 = solver_ctx
        .select_next_question(&st_walk, Some(&session_exact.compiled_bank))
        .unwrap()
        .unwrap();
    st_walk = solver_ctx
        .answer_question(
            &st_walk,
            &pick1.question_id,
            &pick1.question.options[0].id,
            Some(&session_exact.compiled_bank),
        )
        .unwrap();
    let pick2 = solver_ctx
        .select_next_question(&st_walk, Some(&session_exact.compiled_bank))
        .unwrap()
        .unwrap();
    st_walk = solver_ctx
        .answer_question(
            &st_walk,
            &pick2.question_id,
            &pick2.question.options[0].id,
            Some(&session_exact.compiled_bank),
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&st_walk).unwrap(),
        "3b97b05ba8c12fb520010dad8466c3cbe54a4b7b525326a1266f5f9f8c7368e7"
    );

    // Certainty priors
    let mut prior_all = vec![compute_certainty_prior_weights(
        BirthTimeCertaintyMode::Unknown,
        &[],
        None,
        None,
    )];
    for w in [
        BirthTimeWindow::Sang,
        BirthTimeWindow::Trua,
        BirthTimeWindow::Chieu,
        BirthTimeWindow::Toi,
        BirthTimeWindow::Dem,
    ] {
        prior_all.push(compute_certainty_prior_weights(
            BirthTimeCertaintyMode::TimeWindow,
            &[],
            None,
            Some(w),
        ));
    }
    prior_all.push(compute_certainty_prior_weights(
        BirthTimeCertaintyMode::ExactTime,
        &[],
        Some(7),
        None,
    ));
    prior_all.push(compute_certainty_prior_weights(
        BirthTimeCertaintyMode::ExactTime,
        &[11, 0, 1],
        Some(0),
        None,
    ));
    assert_eq!(
        sha256_canonical(&prior_all).unwrap(),
        "66fb17f242fe59d3668e4c7a442fe44f75f60e5315fe2846284b9353b50bf8bb"
    );
}
