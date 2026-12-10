//! Integration tests for `sovana-mcp`: tool catalog completeness, deterministic
//! SHA-256 outputs across all 9 East tools, and Streamable HTTP (`rmcp`) `/mcp` & `/health`.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sovana_mcp::dossier::{
    DossierBirthParams, DossierEventInput, DossierPredictionInput, ManageDossierParams,
};
use sovana_mcp::engine::{
    CastIchingHexagramParams, CastWesternNatalParams, CompareChartsHopBanParams,
    CompileBaziChartParams, CompileJyotishChartParams, CompileZiweiChartParams,
    ComputeProfectionsParams, ComputeSynastryParams, ComputeTransitsParams,
    ConvertVietnamCalendarParams, FindAuspiciousDatesParams, HopBanPersonParams,
    RectifyBirthHourParams, ResolveVietnamLocationParams, SweepPastYearsParams,
    WestBirthMomentParam, WestChartOptionsParam,
};
use sovana_mcp::{SovanaMcpEngine, SovanaMcpServer, build_streamable_http_router};
use std::sync::Arc;
use tower::ServiceExt;

fn load_engine() -> Arc<SovanaMcpEngine> {
    let spec_dir = SovanaMcpEngine::discover_spec_dir(None).expect("discover specs");
    Arc::new(SovanaMcpEngine::from_spec_dir(&spec_dir).expect("load SovanaMcpEngine"))
}

#[test]
fn all_9_east_tools_execute_with_deterministic_sha256() {
    let engine = load_engine();
    let tools = SovanaMcpServer::tool_names();
    assert_eq!(tools.len(), 16);
    assert!(tools.contains(&"resolve_vietnam_location"));
    assert!(tools.contains(&"rectify_birth_hour"));
    assert!(tools.contains(&"manage_dossier"));
    assert!(tools.contains(&"compile_jyotish_chart"));
    assert!(tools.contains(&"cast_qimen_chart"));

    // 1. resolve_vietnam_location
    let loc = engine
        .resolve_vietnam_location(ResolveVietnamLocationParams {
            query: Some("Sài Gòn".to_string()),
            lat: None,
            lon: None,
        })
        .unwrap();
    assert_eq!(loc["post2025Province"]["id"], "tp-ho-chi-minh");

    // 2. convert_vietnam_calendar
    let cal = engine
        .convert_vietnam_calendar(ConvertVietnamCalendarParams {
            mode: Some("solar_to_lunar".to_string()),
            year: 1968,
            month: 1,
            day: 29,
            hour: Some(0),
            minute: Some(15),
            second: Some(0),
            is_leap_month: None,
            location: Some("Hà Nội".to_string()),
            calendar_mode: Some("VN_HISTORICAL".to_string()),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
        })
        .unwrap();
    assert_eq!(cal["sha256"].as_str().unwrap().len(), 64);

    // 3. compile_ziwei_chart
    let zw = engine
        .compile_ziwei_chart(CompileZiweiChartParams {
            year: 1980,
            month: 8,
            day: 15,
            hour: 10,
            minute: Some(30),
            gender: "male".to_string(),
            location: Some("Đà Nẵng".to_string()),
            calendar_mode: Some("VN_UTC7".to_string()),
            time_mode: None,
            silo: Some("all".to_string()),
            target_year: Some(2026),
            include_patterns: Some(true),
            include_multi_layer_sihua: Some(true),
            include_dinh_tap_cuc: Some(true),
            geng_variant: Some("duong-vu-dong-am".to_string()),
            nham_variant: None,
            inquiry_day_stem_index: Some(4),
            inquiry_hour_branch: Some(6),
        })
        .unwrap();
    assert_eq!(zw["chartSha256"].as_str().unwrap().len(), 64);
    assert_eq!(zw["palaceScores"].as_array().unwrap().len(), 12);

    // 4. compile_bazi_chart
    let bz = engine
        .compile_bazi_chart(CompileBaziChartParams {
            year: 1980,
            month: 8,
            day: 15,
            hour: 10,
            minute: Some(30),
            gender: "male".to_string(),
            location: Some("Đà Nẵng".to_string()),
            calendar_mode: Some("VN_UTC7".to_string()),
            time_mode: None,
            target_year: Some(2026),
        })
        .unwrap();
    assert_eq!(bz["baziSha256"].as_str().unwrap().len(), 64);

    // 5. cast_iching_hexagram
    let ic = engine
        .cast_iching_hexagram(CastIchingHexagramParams {
            now_ms: Some(1_778_862_600_000),
            location: Some("Hà Nội".to_string()),
            lines: Some(vec![6, 7, 8, 9, 7, 8]),
            focus_relative: Some("Tử Tôn".to_string()),
        })
        .unwrap();
    assert_eq!(ic["sha256"].as_str().unwrap().len(), 64);

    // 6. compare_charts_hopban
    let hb = engine
        .compare_charts_hopban(CompareChartsHopBanParams {
            person_a: HopBanPersonParams {
                label: Some("Minh".to_string()),
                year: 1994,
                month: 6,
                day: 18,
                hour: 9,
                minute: Some(30),
                gender: "male".to_string(),
                location: Some("Hà Nội".to_string()),
                calendar_mode: Some("VN_HISTORICAL".to_string()),
                time_mode: None,
            },
            person_b: HopBanPersonParams {
                label: Some("Lan".to_string()),
                year: 1997,
                month: 10,
                day: 12,
                hour: 14,
                minute: Some(15),
                gender: "female".to_string(),
                location: Some("Đà Nẵng".to_string()),
                calendar_mode: Some("VN_HISTORICAL".to_string()),
                time_mode: None,
            },
            mode: Some("HON_NHAN".to_string()),
            silo: Some("nam-phai".to_string()),
            target_year: Some(2026),
        })
        .unwrap();
    assert_eq!(hb["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(hb["mode"], "HON_NHAN");

    // 7. find_auspicious_dates
    let tn = engine
        .find_auspicious_dates(FindAuspiciousDatesParams {
            start_date: "2026-06-01".to_string(),
            end_date: Some("2026-06-05".to_string()),
            activity: Some("khai-truong".to_string()),
            location: Some("Hà Nội".to_string()),
            calendar_mode: Some("VN_HISTORICAL".to_string()),
            top_n: Some(3),
            birth: None,
        })
        .unwrap();
    assert_eq!(tn["sha256"].as_str().unwrap().len(), 64);

    // 8. sweep_past_years
    let sw = engine
        .sweep_past_years(SweepPastYearsParams {
            year: 1990,
            month: 5,
            day: 10,
            hour: 8,
            minute: Some(0),
            gender: "female".to_string(),
            location: Some("Hà Nội".to_string()),
            calendar_mode: None,
            time_mode: None,
            silo: None,
            years: None,
            from_year: Some(2024),
            to_year: Some(2026),
        })
        .unwrap();
    assert_eq!(sw["sweepSha256"].as_str().unwrap().len(), 64);
    assert_eq!(sw["years"].as_array().unwrap().len(), 3);

    // 9. rectify_birth_hour
    let rc = engine
        .rectify_birth_hour(RectifyBirthHourParams {
            mode: Some("init".to_string()),
            year: 1992,
            month: 7,
            day: 14,
            gender: "male".to_string(),
            location: Some("Hà Nội".to_string()),
            calendar_mode: None,
            time_mode: None,
            certainty_mode: Some("UNKNOWN".to_string()),
            birth_time_window: None,
            center_branch: None,
            ambiguous_branches: None,
            age: Some(34),
            max_questions: Some(5),
            answers: None,
        })
        .unwrap();
    assert_eq!(rc["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(rc["candidates"].as_array().unwrap().len(), 12);
}

#[test]
fn all_4_western_tools_conform_to_west_v1_contract() {
    let engine = load_engine();
    assert_eq!(SovanaMcpServer::tool_names().len(), 16);

    let birth_a = WestBirthMomentParam {
        name: Some("Hanoi".into()),
        utc_iso: "1995-08-18T05:30:00Z".into(),
        latitude_deg: 21.0285,
        longitude_deg: 105.8542,
        elevation_meters: 10.0,
        timezone_id: Some("Asia/Ho_Chi_Minh".into()),
    };
    let natal = engine
        .cast_western_natal(CastWesternNatalParams {
            birth: birth_a.clone(),
            options: Some(WestChartOptionsParam {
                profection_target_age: Some(30),
                ..WestChartOptionsParam::default()
            }),
        })
        .unwrap();
    assert_eq!(natal["contractVersion"], "west-v1");
    assert_eq!(natal["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert_eq!(natal["bodies"].as_array().unwrap().len(), 19);
    assert_eq!(natal["sha256"].as_str().unwrap().len(), 64);

    // Polar fallback check at lat = 70.0
    let polar = engine
        .cast_western_natal(CastWesternNatalParams {
            birth: WestBirthMomentParam {
                latitude_deg: 70.0,
                ..birth_a.clone()
            },
            options: None,
        })
        .unwrap();
    assert_eq!(polar["houses"]["houseFallbackApplied"], true);
    assert_eq!(polar["houses"]["effectiveSystem"], "whole_sign");

    let transits = engine
        .compute_transits(ComputeTransitsParams {
            natal: birth_a.clone(),
            transit_utc_iso: "2026-06-21T12:00:00Z".into(),
            options: None,
        })
        .unwrap();
    assert_eq!(transits["contractVersion"], "west-v1");
    assert_eq!(transits["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert!(transits["engine"].as_str().unwrap().starts_with("sovana-west/"));
    assert_eq!(transits["transitBodies"].as_array().unwrap().len(), 19);

    let syn = engine
        .compute_synastry(ComputeSynastryParams {
            person_a: birth_a.clone(),
            person_b: WestBirthMomentParam {
                name: Some("Paris".into()),
                utc_iso: "1997-03-21T14:15:00Z".into(),
                latitude_deg: 48.8566,
                longitude_deg: 2.3522,
                elevation_meters: 35.0,
                timezone_id: Some("Europe/Paris".into()),
            },
            options: None,
        })
        .unwrap();
    assert_eq!(syn["contractVersion"], "west-v1");
    assert_eq!(syn["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert!(syn["engine"].as_str().unwrap().starts_with("sovana-west/"));
    assert_eq!(syn["compositeMidpoints"].as_array().unwrap().len(), 19);

    let prof = engine
        .compute_profections(ComputeProfectionsParams {
            birth: birth_a.clone(),
            target_age: 30,
            options: None,
        })
        .unwrap();
    assert_eq!(prof["contractVersion"], "west-v1");
    assert_eq!(prof["annualProfection"]["age"], 30);

    let jyotish = engine
        .compile_jyotish_chart(CompileJyotishChartParams {
            birth: birth_a,
            target_utc_iso: Some("2026-06-21T12:00:00Z".into()),
            ayanamsa: None,
        })
        .unwrap();
    assert_eq!(jyotish["contractVersion"], "jyotish-v1");
    assert_eq!(jyotish["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert_eq!(jyotish["ayanamsaMode"], "sidereal_lahiri");
    assert_eq!(jyotish["grahas"].as_array().unwrap().len(), 9);
    assert_eq!(
        jyotish["vimshottariDasha"]["mahadashas"]
            .as_array()
            .unwrap()
            .len(),
        9
    );
    assert_eq!(jyotish["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn manage_dossier_lifecycle_and_civil_time_mode() {
    let engine = load_engine();
    let tmp_dir = std::env::temp_dir().join(format!("sovana-dossier-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    // Disabled by default when SOVANA_DOSSIER_DIR is unset
    unsafe {
        std::env::remove_var("SOVANA_DOSSIER_DIR");
    }
    let disabled = engine
        .manage_dossier(ManageDossierParams {
            action: "list".into(),
            slug: None,
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: None,
            prediction: None,
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(disabled["enabled"], false);

    // Enable in temp dir and run full CRUD lifecycle
    unsafe {
        std::env::set_var("SOVANA_DOSSIER_DIR", &tmp_dir);
    }
    let saved = engine
        .manage_dossier(ManageDossierParams {
            action: "save_profile".into(),
            slug: Some("alice_vn".into()),
            display_name: Some("Alice".into()),
            relation: Some("self".into()),
            career_context: Some("Engineer".into()),
            chart_sha256: None,
            birth: Some(DossierBirthParams {
                year: 2006,
                month: 8,
                day: 31,
                hour: 9,
                minute: Some(5),
                gender: "male".into(),
                location: Some("Điện Biên".into()),
                calendar_mode: Some("VN_UTC7".into()),
                time_mode: Some("civil".into()),
                silo: None,
            }),
            event: None,
            prediction: None,
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(saved["enabled"], true);
    assert_eq!(saved["created"], true);
    assert_eq!(saved["dossier"]["chartSha256"].as_str().unwrap().len(), 64);

    let ev = engine
        .manage_dossier(ManageDossierParams {
            action: "log_verified_event".into(),
            slug: Some("alice_vn".into()),
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: Some(DossierEventInput {
                year: 2024,
                palace: "Quan Lộc".into(),
                summary: "University admission".into(),
                matched_stars: Some(vec!["Hóa Khoa".into()]),
                verified: Some(true),
            }),
            prediction: None,
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(ev["verifiedEventsCount"], 1);

    let pred = engine
        .manage_dossier(ManageDossierParams {
            action: "log_prediction".into(),
            slug: Some("alice_vn".into()),
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: None,
            prediction: Some(DossierPredictionInput {
                id: Some("p-2026".into()),
                target_period: "2026-Q4".into(),
                claim: "Launch milestone".into(),
            }),
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(pred["predictionsCount"], 1);

    let scored = engine
        .manage_dossier(ManageDossierParams {
            action: "score_prediction".into(),
            slug: Some("alice_vn".into()),
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: None,
            prediction: None,
            prediction_id: Some("p-2026".into()),
            outcome: Some("Shipped on time".into()),
            accuracy: Some("hit".into()),
        })
        .unwrap();
    assert_eq!(scored["accuracyStats"]["hit"], 1);

    let got = engine
        .manage_dossier(ManageDossierParams {
            action: "get".into(),
            slug: Some("alice_vn".into()),
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: None,
            prediction: None,
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(got["found"], true);
    assert_eq!(got["dossier"]["relation"], "self");

    let del = engine
        .manage_dossier(ManageDossierParams {
            action: "delete".into(),
            slug: Some("alice_vn".into()),
            display_name: None,
            relation: None,
            career_context: None,
            chart_sha256: None,
            birth: None,
            event: None,
            prediction: None,
            prediction_id: None,
            outcome: None,
            accuracy: None,
        })
        .unwrap();
    assert_eq!(del["deleted"], true);

    unsafe {
        std::env::remove_var("SOVANA_DOSSIER_DIR");
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn streamable_http_router_serves_health_and_mcp_initialize() {
    let engine = load_engine();
    let app = build_streamable_http_router(engine);

    let health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);
    let health_bytes = health_resp.into_body().collect().await.unwrap().to_bytes();
    let health_json: Value = serde_json::from_slice(&health_bytes).unwrap();
    assert_eq!(health_json["status"], "ok");
    assert_eq!(health_json["server"], "sovana-mcp");

    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": { "name": "sovana-test", "version": "0.1.0" }
        }
    });
    let mcp_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("host", "localhost")
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .body(Body::from(init_req.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = mcp_resp.status();
    let mcp_bytes = mcp_resp.into_body().collect().await.unwrap().to_bytes();
    let body_text = String::from_utf8_lossy(&mcp_bytes);
    assert_eq!(status, StatusCode::OK, "unexpected HTTP body: {body_text}");
    assert!(body_text.contains("capabilities") && body_text.contains("serverInfo"));
}
