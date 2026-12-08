//! Differential verification tests for `sovana-ephemeris`:
//! 1. All 72 Skyfield/JPL reference epochs across 19 bodies (< 0.5 arcsec lon/lat/dec & < 0.01" GMST/GAST/nutation)
//! 2. Clean-room NASA NAIF DAF/SPK Type 2 reader (synthetic binary + live DE440s if cached)
//! 3. Analytical VSOP87D + ELP2000-82B fallback (out-of-range dates + J2000 sanity < 60")
//! 4. Retrograde, stationary, and lunar Out-of-Bounds physical checks

use serde::Deserialize;
use sovana_ephemeris::{
    parse_utc_iso_to_jd_ut, wrap_deg_signed, BodyId, EphemerisEngine, EphemerisSource,
    SpkType2Kernel,
};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceVectorFile {
    vector_count: usize,
    vectors: Vec<ReferenceEpoch>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceEpoch {
    utc_iso: String,
    jd_ut: f64,
    jd_tt: f64,
    delta_t_seconds: f64,
    dpsi_arcsec: f64,
    deps_arcsec: f64,
    obliquity_true_deg: f64,
    gmst_deg: f64,
    gast_deg: f64,
    bodies: HashMap<String, ReferenceBody>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceBody {
    longitude_deg: f64,
    latitude_deg: f64,
    distance_au: f64,
    declination_deg: f64,
    speed_lon_deg_per_day: f64,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn load_svneph02_bytes() -> Vec<u8> {
    std::fs::read(repo_root().join("specs/ephemeris/svneph02_1900_2100.bin"))
        .expect("read svneph02_1900_2100.bin")
}

#[test]
fn svneph02_matches_72_jpl_reference_vectors_sub_half_arcsec() {
    let bin = load_svneph02_bytes();
    assert!(bin.len() < 1_500_000, "SVNEPH02 size {} >= 1.5 MB", bin.len());
    let engine = EphemerisEngine::from_svneph02_bytes(&bin).expect("load SVNEPH02");

    let vec_raw = std::fs::read_to_string(
        repo_root().join("specs/ephemeris/svneph02_reference_vectors.json"),
    )
    .expect("read svneph02_reference_vectors.json");
    let vec_doc: ReferenceVectorFile = serde_json::from_str(&vec_raw).expect("parse reference JSON");
    assert!(vec_doc.vector_count >= 64);

    let mut max_lon_as = 0.0_f64;
    let mut max_lat_as = 0.0_f64;
    let mut max_dec_as = 0.0_f64;
    let mut max_nut_as = 0.0_f64;
    let mut max_gast_as = 0.0_f64;

    for epoch in &vec_doc.vectors {
        let jd_ut_parsed = parse_utc_iso_to_jd_ut(&epoch.utc_iso).expect("parse utcIso");
        assert!(
            (jd_ut_parsed - epoch.jd_ut).abs() < 1e-8,
            "{}: parsed jdUt {jd_ut_parsed} != {}",
            epoch.utc_iso,
            epoch.jd_ut
        );

        let ori = EphemerisEngine::compute_earth_orientation(jd_ut_parsed, 0.0);
        assert!(
            (ori.delta_t_seconds - epoch.delta_t_seconds).abs() < 1e-4,
            "{}: deltaT mismatch {} vs {}",
            epoch.utc_iso,
            ori.delta_t_seconds,
            epoch.delta_t_seconds
        );
        assert!((ori.jd_tt - epoch.jd_tt).abs() < 1e-8);

        let nut_err = (ori.dpsi_arcsec - epoch.dpsi_arcsec)
            .abs()
            .max((ori.deps_arcsec - epoch.deps_arcsec).abs());
        max_nut_as = max_nut_as.max(nut_err);
        assert!(nut_err < 0.001, "{}: nutation err {nut_err}\"", epoch.utc_iso);

        let eps_err_as = (ori.obliquity_true_deg - epoch.obliquity_true_deg).abs() * 3600.0;
        assert!(eps_err_as < 0.001, "{}: eps err {eps_err_as}\"", epoch.utc_iso);

        let gmst_err_as = wrap_deg_signed(ori.gmst_deg - epoch.gmst_deg).abs() * 3600.0;
        let gast_err_as = wrap_deg_signed(ori.gast_deg - epoch.gast_deg).abs() * 3600.0;
        max_gast_as = max_gast_as.max(gmst_err_as.max(gast_err_as));
        assert!(
            gmst_err_as < 0.01 && gast_err_as < 0.01,
            "{}: gmst={gmst_err_as}\" gast={gast_err_as}\"",
            epoch.utc_iso
        );

        for &body in &BodyId::ALL {
            let key = body.as_str();
            let ref_b = epoch
                .bodies
                .get(key)
                .unwrap_or_else(|| panic!("missing ref body {key}"));
            let st = engine.compute_body(body, ori.jd_tt);
            assert_eq!(st.source, EphemerisSource::Svneph02JplDe440s);
            assert!(
                st.longitude_deg.is_finite()
                    && st.latitude_deg.is_finite()
                    && st.distance_au.is_finite()
                    && st.speed_lon_deg_per_day.is_finite()
                    && st.declination_deg.is_finite()
                    && st.right_ascension_deg.is_finite()
            );

            let dlon_as = wrap_deg_signed(st.longitude_deg - ref_b.longitude_deg).abs() * 3600.0;
            let dlat_as = (st.latitude_deg - ref_b.latitude_deg).abs() * 3600.0;
            let ddec_as = (st.declination_deg - ref_b.declination_deg).abs() * 3600.0;
            max_lon_as = max_lon_as.max(dlon_as);
            max_lat_as = max_lat_as.max(dlat_as);
            max_dec_as = max_dec_as.max(ddec_as);

            assert!(
                dlon_as < 0.5,
                "{} {key}: dlon={dlon_as:.4}\" (got {}, ref {})",
                epoch.utc_iso,
                st.longitude_deg,
                ref_b.longitude_deg
            );
            assert!(
                dlat_as < 0.5,
                "{} {key}: dlat={dlat_as:.4}\"",
                epoch.utc_iso
            );
            assert!(
                ddec_as < 0.5,
                "{} {key}: ddec={ddec_as:.4}\"",
                epoch.utc_iso
            );
            assert!(
                (st.distance_au - ref_b.distance_au).abs() < 1e-4,
                "{} {key}: dist {} vs {}",
                epoch.utc_iso,
                st.distance_au,
                ref_b.distance_au
            );
            assert!(
                (st.speed_lon_deg_per_day - ref_b.speed_lon_deg_per_day).abs() < 0.02,
                "{} {key}: speed {} vs {}",
                epoch.utc_iso,
                st.speed_lon_deg_per_day,
                ref_b.speed_lon_deg_per_day
            );
            if ref_b.speed_lon_deg_per_day.abs() > 0.01 {
                assert_eq!(st.is_retrograde, ref_b.speed_lon_deg_per_day < 0.0);
            }
        }
    }

    eprintln!(
        "[B2 SVNEPH02] {} epochs x 19 bodies: max_lon={max_lon_as:.5}\" max_lat={max_lat_as:.5}\" max_dec={max_dec_as:.5}\" max_nut={max_nut_as:.6}\" max_gast={max_gast_as:.6}\"",
        vec_doc.vector_count
    );
}

#[test]
fn daf_spk_type2_reader_synthetic_and_live_de440s() {
    // 1. Construct a valid synthetic LTL-IEEE DAF/SPK Type 2 file in memory
    let mut img = vec![0u8; 4 * 1024];
    img[..8].copy_from_slice(b"DAF/SPK ");
    img[8..12].copy_from_slice(&2i32.to_le_bytes()); // ND = 2
    img[12..16].copy_from_slice(&6i32.to_le_bytes()); // NI = 6
    img[76..80].copy_from_slice(&2i32.to_le_bytes()); // FWARD = rec 2
    img[80..84].copy_from_slice(&2i32.to_le_bytes()); // BWARD = rec 2
    img[88..96].copy_from_slice(b"LTL-IEEE");

    // Summary record at rec 2 (offset 1024), data segment starts at rec 3 (1-based word 257)
    let init_et = -86_400.0_f64;
    let intlen = 172_800.0_f64; // 2 days -> mid=0, radius=86400
    let start_word = 257_usize;
    let n_records = 1_usize;
    let coeff_count = 3_usize; // degree 2
    let rsize = 2 + 3 * coeff_count; // 11 words
    let end_word = start_word + n_records * rsize + 4 - 1; // inclusive 1-based

    let srec = 1024;
    img[srec..srec + 8].copy_from_slice(&0.0f64.to_le_bytes()); // next
    img[srec + 8..srec + 16].copy_from_slice(&0.0f64.to_le_bytes()); // prev
    img[srec + 16..srec + 24].copy_from_slice(&1.0f64.to_le_bytes()); // nsum = 1
    let sum_off = srec + 24;
    img[sum_off..sum_off + 8].copy_from_slice(&init_et.to_le_bytes());
    img[sum_off + 8..sum_off + 16].copy_from_slice(&(init_et + intlen).to_le_bytes());
    img[sum_off + 16..sum_off + 20].copy_from_slice(&10i32.to_le_bytes()); // target 10
    img[sum_off + 20..sum_off + 24].copy_from_slice(&0i32.to_le_bytes()); // center 0
    img[sum_off + 24..sum_off + 28].copy_from_slice(&1i32.to_le_bytes()); // J2000
    img[sum_off + 28..sum_off + 32].copy_from_slice(&2i32.to_le_bytes()); // Type 2
    img[sum_off + 32..sum_off + 36].copy_from_slice(&(start_word as i32).to_le_bytes());
    img[sum_off + 36..sum_off + 40].copy_from_slice(&(end_word as i32).to_le_bytes());

    let words: [f64; 15] = [
        0.0,
        86_400.0, // mid=0 (J2000), radius=86400s
        149_597_870.7,
        0.0,
        0.0, // X(u) = 1 AU
        0.0,
        149_597_870.7 * 0.5,
        0.0, // Y(u) = 0.5*u AU -> dy/dt = 0.5 AU/day
        0.0,
        0.0,
        149_597_870.7, // Z(u) = T_2(u) AU = 2u^2 - 1
        init_et,
        intlen,
        rsize as f64,
        n_records as f64,
    ];
    for (idx, w) in words.iter().enumerate() {
        let byte_off = (start_word - 1 + idx) * 8;
        img[byte_off..byte_off + 8].copy_from_slice(&w.to_le_bytes());
    }

    let kernel = SpkType2Kernel::from_bytes(&img).expect("parse synthetic SPK");
    assert_eq!(kernel.segment_count(), 1);
    let (p, v) = kernel
        .evaluate_pair(0, 10, 2_451_545.5) // u = 0.5
        .expect("eval synthetic SPK");
    assert!((p[0] - 1.0).abs() < 1e-12);
    assert!((p[1] - 0.25).abs() < 1e-12);
    assert!((p[2] - (-0.5)).abs() < 1e-12); // T_2(0.5) = 2*(0.25) - 1 = -0.5
    assert!((v[1] - 0.5).abs() < 1e-12);
    assert!((v[2] - 2.0).abs() < 1e-12); // d/du (2u^2 - 1) = 4u = 2.0 at u=0.5

    // 2. If local .cache/skyfield/de440s.bsp is present, verify live DE440s SPK Type 2 vs SVNEPH02
    let de440s_path = repo_root().join(".cache/skyfield/de440s.bsp");
    if de440s_path.exists() {
        let de_bytes = std::fs::read(&de440s_path).expect("read cached de440s.bsp");
        let sv_bytes = load_svneph02_bytes();
        let eng_sv = EphemerisEngine::from_svneph02_bytes(&sv_bytes).unwrap();
        let eng_spk = EphemerisEngine::from_spk_bytes(&de_bytes).unwrap();

        let test_isos = [
            "1925-07-04T00:00:00Z",
            "2000-01-01T12:00:00Z",
            "2025-06-21T02:42:00Z",
            "2085-11-15T18:00:00Z",
        ];
        let major = [
            BodyId::Sun,
            BodyId::Moon,
            BodyId::Mercury,
            BodyId::Venus,
            BodyId::Mars,
            BodyId::Jupiter,
            BodyId::Saturn,
            BodyId::Uranus,
            BodyId::Neptune,
            BodyId::Pluto,
        ];
        for iso in test_isos {
            let jd_ut = parse_utc_iso_to_jd_ut(iso).unwrap();
            let jd_tt = EphemerisEngine::compute_earth_orientation(jd_ut, 0.0).jd_tt;
            for b in major {
                let s1 = eng_sv.compute_body(b, jd_tt);
                let s2 = eng_spk.compute_body(b, jd_tt);
                assert_eq!(s2.source, EphemerisSource::JplSpkDirect);
                let diff_as = wrap_deg_signed(s1.longitude_deg - s2.longitude_deg).abs() * 3600.0;
                assert!(diff_as < 0.05, "{iso} {:?}: SV vs DE440s SPK = {diff_as}\"", b);
            }
        }
    }
}

#[test]
fn vsop87d_elp2000_fallback_out_of_range_and_j2000_sanity() {
    let bin = load_svneph02_bytes();
    let eng_sv = EphemerisEngine::from_svneph02_bytes(&bin).unwrap();
    let eng_fb = EphemerisEngine::fallback_only();

    // 1. Out-of-range dates via main SVNEPH02 engine must automatically cascade to fallback
    for iso in [
        "1776-07-04T12:00:00Z",
        "1850-06-15T00:00:00Z",
        "2250-01-01T00:00:00Z",
    ] {
        let jd_ut = parse_utc_iso_to_jd_ut(iso).unwrap();
        let jd_tt = EphemerisEngine::compute_earth_orientation(jd_ut, 0.0).jd_tt;
        for &b in &BodyId::ALL {
            let st = eng_sv.compute_body(b, jd_tt);
            assert_eq!(
                st.source,
                EphemerisSource::Vsop87dElp2000Fallback,
                "{iso} {:?} did not cascade to fallback",
                b
            );
            assert!(
                st.longitude_deg.is_finite()
                    && (0.0..360.0).contains(&st.longitude_deg)
                    && st.latitude_deg.is_finite()
                    && st.distance_au.is_finite()
                    && st.speed_lon_deg_per_day.is_finite()
                    && st.declination_deg.is_finite()
                    && st.right_ascension_deg.is_finite()
            );
        }
    }

    // 2. J2000 sanity check (< 60" for Sun, Moon, Mercury..Neptune) against SVNEPH02 DE440s
    let jd_tt = EphemerisEngine::compute_earth_orientation(
        parse_utc_iso_to_jd_ut("2000-01-01T12:00:00Z").unwrap(),
        0.0,
    )
    .jd_tt;

    for b in [
        BodyId::Sun,
        BodyId::Moon,
        BodyId::Mercury,
        BodyId::Venus,
        BodyId::Mars,
        BodyId::Jupiter,
        BodyId::Saturn,
        BodyId::Uranus,
        BodyId::Neptune,
        BodyId::Pluto,
        BodyId::Chiron,
        BodyId::Ceres,
        BodyId::Pallas,
        BodyId::Juno,
        BodyId::Vesta,
        BodyId::MeanNorthNode,
        BodyId::MeanLilith,
    ] {
        let ref_s = eng_sv.compute_body(b, jd_tt);
        let fb_s = eng_fb.compute_body(b, jd_tt);
        assert_eq!(fb_s.source, EphemerisSource::Vsop87dElp2000Fallback);
        let err_as = wrap_deg_signed(ref_s.longitude_deg - fb_s.longitude_deg).abs() * 3600.0;
        assert!(
            err_as < 60.0,
            "J2000 fallback {:?} err = {err_as:.2}\" (>= 60\")",
            b
        );
    }
}

#[test]
fn retrograde_station_and_out_of_bounds_detection() {
    let bin = load_svneph02_bytes();
    let engine = EphemerisEngine::from_svneph02_bytes(&bin).unwrap();

    // Mercury station retrograde: 2024-04-01T22:14:00Z (Station), 2024-04-12 (Rx), 2024-06-01 (Direct)
    let jd_station = EphemerisEngine::compute_earth_orientation(
        parse_utc_iso_to_jd_ut("2024-04-01T22:14:00Z").unwrap(),
        0.0,
    )
    .jd_tt;
    let m_station = engine.compute_body(BodyId::Mercury, jd_station);
    assert!(
        m_station.is_stationary,
        "Mercury expected stationary on 2024-04-01T22:14Z (speed={})",
        m_station.speed_lon_deg_per_day
    );

    let jd_rx = EphemerisEngine::compute_earth_orientation(
        parse_utc_iso_to_jd_ut("2024-04-12T00:00:00Z").unwrap(),
        0.0,
    )
    .jd_tt;
    let m_rx = engine.compute_body(BodyId::Mercury, jd_rx);
    assert!(m_rx.is_retrograde && m_rx.speed_lon_deg_per_day < -0.5);

    let jd_dir = EphemerisEngine::compute_earth_orientation(
        parse_utc_iso_to_jd_ut("2024-06-01T00:00:00Z").unwrap(),
        0.0,
    )
    .jd_tt;
    let m_dir = engine.compute_body(BodyId::Mercury, jd_dir);
    assert!(!m_dir.is_retrograde && !m_dir.is_stationary && m_dir.speed_lon_deg_per_day > 1.0);

    // 2025 Major Lunar Standstill Out-of-Bounds declination (|dec| > 23.436 deg)
    let jd_oob = EphemerisEngine::compute_earth_orientation(
        parse_utc_iso_to_jd_ut("2025-03-08T12:00:00Z").unwrap(),
        0.0,
    )
    .jd_tt;
    let moon_oob = engine.compute_body(BodyId::Moon, jd_oob);
    assert!(
        moon_oob.is_out_of_bounds && moon_oob.declination_deg.abs() > 26.0,
        "Expected Moon OOB on 2025-03-08 (dec={})",
        moon_oob.declination_deg
    );
}
