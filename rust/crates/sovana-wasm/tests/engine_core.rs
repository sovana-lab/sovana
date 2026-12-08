//! Native integration test for `SovanaEngineCore` (same JSON contract exposed to Node 22 WASM).

use serde_json::json;
use sovana_wasm::{
    EastSpecBuffers, SovanaEngineCore, canonical_json_str, sha256_canonical_str,
};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn load_engine() -> SovanaEngineCore {
    let root = repo_root();
    let eph = std::fs::read(root.join("specs/ephemeris/ephemeris_1900_2100.bin")).unwrap();
    let geo = std::fs::read(root.join("specs/geo/vn_bi_temporal_geo.json")).unwrap();
    let tz = std::fs::read(root.join("specs/geo/vn_tz_regimes.json")).unwrap();
    let elec = std::fs::read(root.join("specs/axioms/electional.json")).unwrap();
    let np = std::fs::read(root.join("specs/axioms/nam-phai.json")).unwrap();
    let tt = std::fs::read(root.join("specs/axioms/toan-thu.json")).unwrap();
    let bp = std::fs::read(root.join("specs/axioms/bac-phai-phi-tinh.json")).unwrap();
    let bz = std::fs::read(root.join("specs/axioms/bazi.json")).unwrap();
    let ly = std::fs::read(root.join("specs/axioms/liuyao.json")).unwrap();
    let pat = std::fs::read(root.join("specs/axioms/ziwei-patterns.json")).unwrap();
    let rules = std::fs::read(root.join("specs/sample_rules/public_rules_50.json")).unwrap();
    let term = std::fs::read(root.join("specs/sample_rules/terminology_vi.json")).unwrap();
    let qs = std::fs::read(root.join("specs/sample_rules/rectification_questions.json")).unwrap();

    SovanaEngineCore::from_buffers(&EastSpecBuffers {
        ephemeris_bin: &eph,
        geo_json: &geo,
        tz_regimes_json: &tz,
        electional_json: &elec,
        nam_phai_json: &np,
        toan_thu_json: &tt,
        bac_phai_json: &bp,
        bazi_json: &bz,
        liuyao_json: &ly,
        patterns_json: &pat,
        sample_rules_json: &rules,
        terminology_json: &term,
        rectification_questions_json: &qs,
    })
    .expect("SovanaEngineCore::from_buffers")
}

#[test]
fn engine_core_json_contracts_and_determinism() {
    let eng = load_engine();

    let info: serde_json::Value =
        serde_json::from_str(&eng.engine_info_json().unwrap()).unwrap();
    assert_eq!(info["engine"], "sovana-wasm");
    assert_eq!(info["runtime"], "server-only-wasm");

    assert_eq!(canonical_json_str(r#"{"b":1,"a":-0.0}"#).unwrap(), r#"{"a":0,"b":1}"#);
    assert_eq!(
        sha256_canonical_str(r#"{"b":1,"a":-0.0}"#).unwrap().len(),
        64
    );

    let loc_json = eng.resolve_location(r#""Sài Gòn""#).unwrap();
    let loc: serde_json::Value = serde_json::from_str(&loc_json).unwrap();
    assert_eq!(loc["post2025Id"], "tp-ho-chi-minh");

    let p34: serde_json::Value = serde_json::from_str(&eng.map_63_to_34("79").unwrap()).unwrap();
    assert_eq!(p34["id"], "tp-ho-chi-minh");
    let p63: serde_json::Value =
        serde_json::from_str(&eng.map_34_to_63("tp-ho-chi-minh").unwrap()).unwrap();
    assert_eq!(p63.as_array().unwrap().len(), 3);

    // Compile chart from raw birth object + evaluate DAG + palace scores + Hop Ban + electional
    let birth = json!({
        "year": 1980,
        "month": 8,
        "day": 15,
        "hour": 9,
        "minute": 30,
        "location": "Đà Nẵng",
        "calendarMode": "VN_UTC7",
        "migrationDestination": "TP. Hồ Chí Minh"
    });
    let temp_json = eng.normalize_birth_temporal(&birth.to_string()).unwrap();
    let temp_val: serde_json::Value = serde_json::from_str(&temp_json).unwrap();

    let chart_json = eng
        .compile_chart_ir(
            &json!({
                "temporal": temp_val,
                "gender": "male",
                "targetYear": 2026,
                "castMaiHoa": true,
                "includeBacPhaiPhiTinh": true
            })
            .to_string(),
        )
        .unwrap();
    let chart_val: serde_json::Value = serde_json::from_str(&chart_json).unwrap();

    let dag_json = eng
        .evaluate_rules_dag(&json!({ "chart": chart_val }).to_string())
        .unwrap();
    let dag_val: serde_json::Value = serde_json::from_str(&dag_json).unwrap();
    assert_eq!(dag_val["totalRulesEvaluated"], 72);

    let scores_json = eng
        .compute_expert_palace_scores(&chart_val["ziweiNamPhai"].to_string())
        .unwrap();
    let scores_val: serde_json::Value = serde_json::from_str(&scores_json).unwrap();
    assert_eq!(scores_val.as_array().unwrap().len(), 12);

    let hb_json = eng
        .evaluate_hop_ban(
            &json!({
                "chartA": chart_val,
                "chartB": chart_val,
                "options": { "silo": "nam-phai", "targetYear": 2026 }
            })
            .to_string(),
        )
        .unwrap();
    let hb_val: serde_json::Value = serde_json::from_str(&hb_json).unwrap();
    assert_eq!(hb_val["crossPhiHoaFlights"].as_array().unwrap().len(), 8);

    let tn_json = eng
        .find_auspicious_dates(
            &json!({
                "startDate": "2026-06-01",
                "endDate": "2026-06-03",
                "activity": "khai-truong",
                "location": "Hà Nội",
                "topN": 3
            })
            .to_string(),
        )
        .unwrap();
    let tn_val: serde_json::Value = serde_json::from_str(&tn_json).unwrap();
    assert_eq!(tn_val["sha256"].as_str().unwrap().len(), 64);

    // Rectify init with empty options & select/answer
    let st0_json = eng.create_initial_rectification_state("{}").unwrap();
    let st0: serde_json::Value = serde_json::from_str(&st0_json).unwrap();
    assert_eq!(st0["candidates"].as_array().unwrap().len(), 12);
}

#[test]
fn western_tools_load_svneph02_and_conform_to_west_v1_contract() {
    let mut eng = load_engine();
    let sv_bytes = std::fs::read(repo_root().join("specs/ephemeris/svneph02_1900_2100.bin")).unwrap();
    eng.load_western_ephemeris(&sv_bytes).unwrap();

    let natal_json = eng
        .cast_western_natal(
            &json!({
                "birth": {
                    "utcIso": "1995-08-18T05:30:00Z",
                    "latitudeDeg": 21.0285,
                    "longitudeDeg": 105.8542
                },
                "options": {
                    "houseSystem": "placidus",
                    "profectionTargetAge": 30
                }
            })
            .to_string(),
        )
        .unwrap();
    let natal: serde_json::Value = serde_json::from_str(&natal_json).unwrap();
    assert_eq!(natal["contractVersion"], "west-v1");
    assert_eq!(natal["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert_eq!(natal["bodies"].as_array().unwrap().len(), 19);
    assert_eq!(natal["sha256"].as_str().unwrap().len(), 64);

    let tr_json = eng
        .compute_transits(
            &json!({
                "natal": {
                    "utcIso": "1995-08-18T05:30:00Z",
                    "latitudeDeg": 21.0285,
                    "longitudeDeg": 105.8542
                },
                "transitUtcIso": "2026-06-21T12:00:00Z"
            })
            .to_string(),
        )
        .unwrap();
    let tr: serde_json::Value = serde_json::from_str(&tr_json).unwrap();
    assert_eq!(tr["contractVersion"], "west-v1");
    assert_eq!(tr["transitBodies"].as_array().unwrap().len(), 19);
    assert_eq!(tr["sha256"].as_str().unwrap().len(), 64);

    let syn_json = eng
        .compute_synastry(
            &json!({
                "personA": {
                    "utcIso": "1995-08-18T05:30:00Z",
                    "latitudeDeg": 21.0285,
                    "longitudeDeg": 105.8542
                },
                "personB": {
                    "utcIso": "1997-03-21T14:15:00Z",
                    "latitudeDeg": 48.8566,
                    "longitudeDeg": 2.3522
                }
            })
            .to_string(),
        )
        .unwrap();
    let syn: serde_json::Value = serde_json::from_str(&syn_json).unwrap();
    assert_eq!(syn["contractVersion"], "west-v1");
    assert_eq!(syn["compositeMidpoints"].as_array().unwrap().len(), 19);
    assert_eq!(syn["sha256"].as_str().unwrap().len(), 64);

    let prof_json = eng
        .compute_profections(
            &json!({
                "birth": {
                    "utcIso": "1995-08-18T05:30:00Z",
                    "latitudeDeg": 21.0285,
                    "longitudeDeg": 105.8542
                },
                "targetAge": 30
            })
            .to_string(),
        )
        .unwrap();
    let prof: serde_json::Value = serde_json::from_str(&prof_json).unwrap();
    assert_eq!(prof["contractVersion"], "west-v1");
    assert_eq!(prof["annualProfection"]["age"], 30);
    assert_eq!(prof["sha256"].as_str().unwrap().len(), 64);

    let jyotish_req = json!({
        "birth": {
            "utcIso": "1995-08-18T05:30:00Z",
            "latitudeDeg": 21.0285,
            "longitudeDeg": 105.8542
        },
        "targetUtcIso": "2026-06-21T12:00:00Z"
    })
    .to_string();
    let jyotish: serde_json::Value =
        serde_json::from_str(&eng.compile_jyotish_chart(&jyotish_req).unwrap()).unwrap();
    assert_eq!(jyotish["contractVersion"], "jyotish-v1");
    assert_eq!(jyotish["ephemerisSource"], "SVNEPH02_JPL_DE440S");
    assert_eq!(jyotish["ayanamsaMode"], "sidereal_lahiri");
    assert_eq!(jyotish["grahas"].as_array().unwrap().len(), 9);
    assert_eq!(jyotish["sha256"].as_str().unwrap().len(), 64);

    let west_only = sovana_wasm::SovanaWestEngineCore::from_svneph02(&sv_bytes).unwrap();
    let jyotish_west: serde_json::Value =
        serde_json::from_str(&west_only.compile_jyotish_chart(&jyotish_req).unwrap()).unwrap();
    assert_eq!(jyotish_west["sha256"], jyotish["sha256"]);
}
