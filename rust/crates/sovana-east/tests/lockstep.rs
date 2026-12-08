//! Bit-exact RFC 8785 JCS SHA-256 lockstep & 10,000-trial algebraic invariant tests
//! for `sovana-east` against `packages/kernel`.

use sovana_east::{
    CastDivinationInput, CompileChartInput, EastContext, Gender, GengSihuaVariant,
    LiuyaoFocusRelative, MultiLayerSihuaOptions, NhamSihuaVariant, SihuaTransform, ZiweiChartIR,
    ZiweiPalaceGroup, ZiweiPalaceTuHoaClass, ZiweiPatternLevel, ZiweiSilo,
};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LateZiPolicy, LeapMonthPolicy, LocationQuery, MS_PER_DAY,
    NormalizeBirthInput, Sha256, civil_from_epoch_day, epoch_day_from_civil, sha256_canonical,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_contexts() -> (GeoTimeContext, EastContext) {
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

    (geo_ctx, east_ctx)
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

        let _b0 = rng.next() % 12;
        let cm = calendar_modes[rng.next() % 3];
        let lp = leap_policies[rng.next() % 4];
        let lz = late_zi_policies[rng.next() % 2];
        let gender = genders[rng.next() % 2];
        let target_year = if idx.is_multiple_of(4) {
            None
        } else {
            Some(2025 + (rng.next() % 4) as i32)
        };
        let _user_age = 16 + (rng.next() % 60);
        let _answer_opt = rng.next() % 6;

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
        });
    }

    vectors
}

#[test]
fn full_1200_compile_chart_ir_lockstep_sha256() {
    let (geo_ctx, east_ctx) = load_contexts();
    let vecs = build_full_stack_vectors(&geo_ctx, 1200);
    assert_eq!(vecs.len(), 1200);

    let expected_samples: [(usize, &str); 10] = [
        (0, "cf58067449b0deadcdfd1e1a08ac26b4850ca3ff43e8bea02e79b663deb0d3fa"),
        (1, "6497334228cfa9c13d1a8fa4c9c6e55b3dccd0ac59f106e6fd0253bed1a2ba81"),
        (2, "4c4fea3a909aa70d540f9989e8387d32c67677a0940c44391bf74345abcea037"),
        (3, "bf1f01a89fc06999d013a84ec70ee966a51ea1485e21e403162e695b213b7a51"),
        (5, "5fd9c6ddd36a644515cd2d3add526f4c651694637391a9752a954d5ca98ca80c"),
        (8, "0a610a44ef569456c9942eb0bbbf56f8d5d29869b3bf26c4ee61b93f3730638d"),
        (12, "3a626c944fad0294975fa2c16bfdfee04ade96f2971ff8e8a64c22c0f6539518"),
        (100, "ab47bdd7b3fef8f632945e08dc8b82c6e231f83a828909aa65fc42f8f8c755f3"),
        (500, "29bd8d682d2288b0ae366f6562ae6bab6497cd551e2b7a1671a4ba97a22fe1b0"),
        (1199, "02cf751dec1dba507feca73c5eefb1e9006e6f83a3242b8c38e10dd651860dda"),
    ];

    let t0 = Instant::now();
    let mut agg = Sha256::new();
    for (i, v) in vecs.iter().enumerate() {
        let temporal = geo_ctx
            .normalize_birth_temporal(&v.birth)
            .unwrap_or_else(|e| panic!("temporal {i}: {e}"));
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
            .unwrap_or_else(|e| panic!("compile_chart_ir {i}: {e}"));
        let h = sha256_canonical(&chart).expect("sha256 chart");
        if let Some(&(_, exp)) = expected_samples.iter().find(|&&(idx, _)| idx == i) {
            assert_eq!(h, exp, "sample index {i} mismatch");
        }
        agg.update(h.as_bytes());
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let root = agg.finalize_hex();
    println!("Rust 1,200 full-stack ChartIR sweep elapsed: {elapsed_ms:.2} ms | SHA-256: {root}");
    assert_eq!(
        root,
        "86898e529ca5938e62025ca9c8b24a90cbee57a76cde3d3ed43caec7bbfb69ea"
    );
}

#[test]
fn ziwei_10000_trial_algebraic_invariants() {
    let (geo_ctx, east_ctx) = load_contexts();
    let mut rng = Xorshift32(0x14_04_12_10);
    let start_day = epoch_day_from_civil(1900, 2, 1);
    let end_day = epoch_day_from_civil(2099, 11, 30);
    let span_days = (end_day - start_day + 1) as usize;
    let p63 = geo_ctx.list_provinces_63();

    let mut can_canh_count = 0usize;
    let mut can_nham_count = 0usize;

    for i in 0..10_000usize {
        let ed = start_day + (rng.next() % span_days) as i64;
        let (year, month, day) = civil_from_epoch_day(ed);
        let loc = p63[i % p63.len()].code.clone();
        let gender = if i.is_multiple_of(2) {
            Gender::Male
        } else {
            Gender::Female
        };
        let temporal = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year,
                month,
                day,
                hour: (rng.next() % 24) as u32,
                minute: (rng.next() % 60) as u32,
                second: Some(0),
                location: LocationQuery::NameOrCode(loc),
                iana_time_zone: None,
                calendar_mode: Some(if i.is_multiple_of(3) {
                    CalendarMode::CnUtc8
                } else {
                    CalendarMode::VnUtc7
                }),
                leap_month_policy: Some(if i.is_multiple_of(2) {
                    LeapMonthPolicy::Split15
                } else {
                    LeapMonthPolicy::Keep
                }),
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap();

        let np = east_ctx
            .cast_ziwei_chart(&temporal, gender, ZiweiSilo::NamPhai, None)
            .unwrap();
        let tt = east_ctx
            .cast_ziwei_chart(&temporal, gender, ZiweiSilo::ToanThu, None)
            .unwrap();
        for zw in [&np, &tt] {
            assert_eq!(zw.palaces.len(), 12);
            let mut branches = HashSet::new();
            let mut palace_names = HashSet::new();
            let mut majors = Vec::new();
            let mut tuan_cnt = 0;
            let mut triet_cnt = 0;
            let mut tu_vi_pos = None;
            let mut thien_phu_pos = None;
            for p in &zw.palaces {
                branches.insert(p.branch_index);
                palace_names.insert(p.palace_name.as_str());
                if p.tuan_trung {
                    tuan_cnt += 1;
                }
                if p.triet_lo {
                    triet_cnt += 1;
                }
                for s in &p.major_stars {
                    majors.push(s.name.as_str());
                    if s.name == "Tử Vi" {
                        tu_vi_pos = Some(p.branch_index);
                    }
                    if s.name == "Thiên Phủ" {
                        thien_phu_pos = Some(p.branch_index);
                    }
                }
            }
            assert_eq!(branches.len(), 12);
            assert_eq!(palace_names.len(), 12);
            assert_eq!(majors.len(), 14);
            let unique_majors: HashSet<&str> = majors.into_iter().collect();
            assert_eq!(unique_majors.len(), 14);
            assert_eq!((tu_vi_pos.unwrap() + thien_phu_pos.unwrap()) % 12, 4);
            assert_eq!(tuan_cnt, 2);
            assert_eq!(triet_cnt, 2);
        }

        let y_stem = temporal.pillars.lunar_year_pillar.stem_index;
        if y_stem == 6 || y_stem == 8 {
            let forks = sovana_east::compute_empirical_forks(&temporal, &np, &tt);
            assert!(forks.has_sihua_fork);
            if y_stem == 6 {
                can_canh_count += 1;
            } else {
                can_nham_count += 1;
            }
        }
    }
    assert!(can_canh_count > 500 && can_nham_count > 500);
}

#[test]
fn multi_layer_sihua_bac_phai_and_phi_cung_lockstep() {
    let (geo_ctx, east_ctx) = load_contexts();

    let t2006 = geo_ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 2006,
            month: 8,
            day: 31,
            hour: 1,
            minute: 45,
            second: None,
            location: LocationQuery::NameOrCode("Thái Bình".into()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnHistorical),
            leap_month_policy: Some(LeapMonthPolicy::Keep),
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })
        .unwrap();
    let c2006 = east_ctx
        .compile_chart_ir(
            &geo_ctx,
            &CompileChartInput {
                temporal: &t2006,
                gender: Gender::Male,
                target_year: Some(2026),
                liuyao_lines: None,
                liuyao_focus_relative: None,
                cast_mai_hoa: false,
                include_bac_phai_phi_tinh: true,
            },
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&c2006).unwrap(),
        "aedbbf0638f4634b6639c2675faa8375ffa51d68ab48216bdeaa9263403b166e"
    );

    let ml2026 = east_ctx.analyze_ziwei_multi_layer_sihua(
        &c2006.ziwei_nam_phai,
        &t2006,
        Some(&MultiLayerSihuaOptions {
            target_year: Some(2026),
            inquiry_day_stem_index: Some(8),
            inquiry_hour_branch: Some(1),
            ..Default::default()
        }),
    );
    assert_eq!(
        sha256_canonical(&ml2026).unwrap(),
        "8ee4f465d022ee83c4aa1f7799633cd42967218374e849b1a0708ad2a11078e1"
    );

    let ml2006 = east_ctx.analyze_ziwei_multi_layer_sihua(
        &c2006.ziwei_nam_phai,
        &t2006,
        Some(&MultiLayerSihuaOptions {
            target_year: Some(2006),
            ..Default::default()
        }),
    );
    assert_eq!(
        sha256_canonical(&ml2006).unwrap(),
        "287da8154f2c42571e9abc01e55b727f624f81ca53cfcb1b82fbadf337141ec2"
    );

    let t1992 = geo_ctx
        .normalize_birth_temporal(&NormalizeBirthInput {
            year: 1992,
            month: 6,
            day: 15,
            hour: 10,
            minute: 0,
            second: None,
            location: LocationQuery::NameOrCode("Hà Nội".into()),
            iana_time_zone: None,
            calendar_mode: Some(CalendarMode::VnHistorical),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })
        .unwrap();
    let c1992 = east_ctx
        .compile_chart_ir(
            &geo_ctx,
            &CompileChartInput {
                temporal: &t1992,
                gender: Gender::Female,
                target_year: Some(2026),
                liuyao_lines: None,
                liuyao_focus_relative: None,
                cast_mai_hoa: false,
                include_bac_phai_phi_tinh: true,
            },
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&c1992).unwrap(),
        "dddb69f28790bb438eba144ab52cccf6fe5a579a4b08c91fc295c45b39020fd3"
    );

    let bp = c1992.ziwei_bac_phai_phi_tinh.as_ref().unwrap();
    assert_eq!(bp.silo, ZiweiSilo::BacPhaiPhiTinh);
    assert!(!bp
        .palaces
        .iter()
        .any(|p| p.minor_stars.iter().any(|s| s.name == "Thiên Không")));

    let ml1992 = east_ctx.analyze_ziwei_multi_layer_sihua(
        bp,
        &t1992,
        Some(&MultiLayerSihuaOptions {
            target_year: Some(2026),
            nham_variant: Some(NhamSihuaVariant::LuongTuPhuVu),
            inquiry_day_stem_index: Some(2),
            inquiry_hour_branch: Some(4),
            ..Default::default()
        }),
    );
    assert_eq!(
        sha256_canonical(&ml1992).unwrap(),
        "a4317fa0bfcc82d94407bd6ba87e093297c8a5e8b8866f50f5f5c7888be584ef"
    );

    let ml1992_geng = east_ctx.analyze_ziwei_multi_layer_sihua(
        &c1992.ziwei_toan_thu,
        &t1992,
        Some(&MultiLayerSihuaOptions {
            target_year: Some(2026),
            geng_variant: Some(GengSihuaVariant::DuongVuPhuDong),
            ..Default::default()
        }),
    );
    assert_eq!(
        sha256_canonical(&ml1992_geng).unwrap(),
        "380b30b78e40b528e82554d7b29beb4dba531acdedff6c77e329aabd9c48f321"
    );

    // Opposite-symmetry theorem & 48 matrix entries
    assert_eq!(ml1992.phi_cung_matrix.iter().flatten().flatten().count(), 48);
    for b in 0..12 {
        let opp = (b + 6) % 12;
        let out_a: Vec<(SihuaTransform, &str)> = ml1992.tu_hoa_by_branch[b]
            .opposite_outward_transforms
            .iter()
            .map(|e| (e.transform, e.star_name.as_str()))
            .collect();
        let in_b: Vec<(SihuaTransform, &str)> = ml1992.tu_hoa_by_branch[opp]
            .centripetal_transforms
            .iter()
            .map(|e| (e.transform, e.star_name.as_str()))
            .collect();
        assert_eq!(out_a, in_b);
        for fl in &ml1992.outbound_phi_tinh_by_branch[b] {
            if fl.transform != SihuaTransform::HoaKy {
                assert!(!fl.is_xung_menh && !fl.is_xung_doi_cung && !fl.is_nhap_menh);
            }
            assert_eq!(
                fl.is_nhap_kho,
                fl.target_branch_index % 3 == 1 || fl.target_palace_name == "Điền Trạch"
            );
        }
    }

    // Lai Nhân Cung & Tu Hoa classes + normalizePalaceKey safety
    assert_eq!(ml1992.lai_nhan_cung.flights.len(), 4);
    assert_eq!(
        ml1992.lai_nhan_cung.the_dung.noi_cung_flight_count
            + ml1992.lai_nhan_cung.the_dung.ngoai_cung_flight_count,
        4
    );
    assert!(matches!(
        ml1992.lai_nhan_cung.palace_group,
        ZiweiPalaceGroup::LucNoiCung | ZiweiPalaceGroup::LucNgoaiCung
    ));
    assert_eq!(east_ctx.normalize_palace_key("Giao Hữu"), "Nô Bộc");
    assert_eq!(east_ctx.normalize_palace_key("  giao   hữu  "), "Nô Bộc");
    assert_eq!(east_ctx.normalize_palace_key("dien trach"), "Điền Trạch");
    assert_eq!(east_ctx.normalize_palace_key("__proto__"), "__proto__");

    let mut seen_classes = HashSet::new();
    for h in (0..24).step_by(2) {
        let t = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: 1984,
                month: 4,
                day: 12,
                hour: h,
                minute: 0,
                second: None,
                location: LocationQuery::NameOrCode("Hà Nội".into()),
                iana_time_zone: None,
                calendar_mode: None,
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap();
        let ch: ZiweiChartIR = east_ctx
            .cast_ziwei_chart(&t, Gender::Male, ZiweiSilo::BacPhaiPhiTinh, None)
            .unwrap();
        let mtx = east_ctx.build_phi_cung_matrix(&ch, GengSihuaVariant::Default, NhamSihuaVariant::Default);
        assert_eq!(mtx.outbound_by_branch.iter().flatten().count(), 48);
        for b in 0..12 {
            let th = east_ctx.detect_palace_tu_hoa(
                &ch,
                b,
                GengSihuaVariant::Default,
                NhamSihuaVariant::Default,
            );
            seen_classes.insert(format!("{:?}", th.tu_hoa_class));
            if th.has_song_tu_hoa {
                assert_eq!(th.tu_hoa_class, ZiweiPalaceTuHoaClass::SongTuHoa);
            }
        }
    }
    assert!(seen_classes.contains("LyTam"));
    assert!(seen_classes.contains("HuongTam"));
    assert!(seen_classes.contains("SongTuHoa"));
}

#[test]
fn structured_patterns_and_dinh_tap_cuc_lockstep() {
    let (geo_ctx, east_ctx) = load_contexts();
    let samples = [
        (2006, 8, 31, 1, 45, Gender::Male),
        (1990, 5, 15, 10, 0, Gender::Female),
        (1984, 11, 8, 23, 15, Gender::Male),
        (1992, 3, 9, 10, 0, Gender::Female),
    ];

    let mut pat_agg = Sha256::new();
    let mut dt_agg = Sha256::new();
    for (y, m, d, h, min, gender) in samples {
        let t = geo_ctx
            .normalize_birth_temporal(&NormalizeBirthInput {
                year: y,
                month: m,
                day: d,
                hour: h,
                minute: min,
                second: None,
                location: LocationQuery::NameOrCode("Hà Nội".into()),
                iana_time_zone: None,
                calendar_mode: Some(CalendarMode::VnHistorical),
                leap_month_policy: None,
                late_zi_policy: None,
                time_mode: None,
                migration_destination: None,
            })
            .unwrap();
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
                    include_bac_phai_phi_tinh: false,
                },
            )
            .unwrap();
        let pats = east_ctx.detect_structured_patterns(&ch.ziwei_nam_phai);
        for p in &pats {
            assert!(!p.conditions.required.is_empty());
            if !p.conditions.breaking.is_empty() && p.base_level != ZiweiPatternLevel::CanhBao {
                assert_eq!(p.effective_level, ZiweiPatternLevel::PhaCach);
                assert!(p.is_broken);
            }
        }
        let dt = east_ctx.detect_dinh_tap_cuc(
            &ch.ziwei_nam_phai,
            t.lunar_active.lunar_year,
            Some(2026),
        );
        pat_agg.update(sha256_canonical(&pats).unwrap().as_bytes());
        dt_agg.update(sha256_canonical(&dt).unwrap().as_bytes());
    }

    assert_eq!(
        pat_agg.finalize_hex(),
        "c9c39a539e4c6216f95e4ef3078dccf73468ee3f889cac032c398e30ca2fbb95"
    );
    assert_eq!(
        dt_agg.finalize_hex(),
        "ce9faf6c9a67ebc8e633fb2cb4794dafaacabe55ba4042b0799f4de4fe071689"
    );
}

#[test]
fn divination_at_instant_and_liuyao_edge_cases_lockstep() {
    let (geo_ctx, east_ctx) = load_contexts();

    let div_mh = east_ctx
        .cast_divination_at_instant(
            &geo_ctx,
            &CastDivinationInput {
                now_ms: 1_771_300_000_000,
                location: Some(LocationQuery::NameOrCode("Hà Nội".into())),
                calendar_mode: Some(CalendarMode::VnUtc7),
                lines: None,
                focus_relative: None,
            },
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&div_mh).unwrap(),
        "d1ce0fd9a53e19ac460b0660e7a661b2f99bde0e1fb46cc764a4ac9f184dbad2"
    );

    let div_manual = east_ctx
        .cast_divination_at_instant(
            &geo_ctx,
            &CastDivinationInput {
                now_ms: 1_771_300_000_000,
                location: Some(LocationQuery::NameOrCode("TP. Hồ Chí Minh".into())),
                calendar_mode: Some(CalendarMode::VnHistorical),
                lines: Some(vec![6, 7, 8, 9, 6, 8]),
                focus_relative: Some(LiuyaoFocusRelative::TheTai),
            },
        )
        .unwrap();
    assert_eq!(
        sha256_canonical(&div_manual).unwrap(),
        "29eb98af1957e3a36244221e77e2c25688b9ff25c2e2ea08450e256ae9b18b77"
    );

    // Validation guards
    assert!(east_ctx
        .cast_liuyao_chart(
            &div_mh.inquiry_temporal,
            &[6, 7, 8, 9, 7],
            sovana_east::LiuyaoCastMethod::ManualLines,
            None,
        )
        .is_err());
    assert!(east_ctx
        .cast_liuyao_chart(
            &div_mh.inquiry_temporal,
            &[6, 7, 8, 9, 7, 5],
            sovana_east::LiuyaoCastMethod::ManualLines,
            None,
        )
        .is_err());
}
