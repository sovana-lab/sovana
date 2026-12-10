//! Orchestration (`EastContext`, `compute_empirical_forks`, `compile_chart_ir`,
//! `cast_divination_at_instant`) matching `packages/kernel/src/core.ts` bit-for-bit.

use crate::bazi::cast_bazi_chart;
use crate::liuyao::{cast_liuyao_chart, derive_mai_hoa_lines};
use crate::normalize::{
    parse_bazi_axiom, parse_liuyao_axiom, parse_ziwei_axiom, parse_ziwei_pattern_catalog,
};
use crate::patterns::{detect_dinh_tap_cuc, detect_structured_patterns};
use crate::qimen::{QimenChartIR, cast_qimen_chart};
use crate::sihua::{
    analyze_ziwei_multi_layer_sihua, build_palace_canon_map, build_phi_cung_matrix,
    detect_palace_tu_hoa, find_ziwei_palace, get_palace_group, get_sihua_tuple_by_stem,
    normalize_palace_key, resolve_dong_han, resolve_lai_nhan_cung, resolve_sihua_placements,
};
use crate::types::{
    BaziAxiomSpec, BaziChartIR, CastDivinationInput, ChartIR, CompileChartInput, EmpiricalForkIR,
    ForkedStarDetailIR, Gender, GengSihuaVariant, InquiryDivinationIR, LiuyaoAxiomSpec,
    LiuyaoCastMethod, LiuyaoChartIR, LiuyaoDungThanAnalysisIR, LiuyaoFocusRelative,
    MultiLayerSihuaOptions, NhamSihuaVariant, ZiweiAxiomSpec, ZiweiChartIR, ZiweiDinhTapReportIR,
    ZiweiDongHanIR, ZiweiLaiNhanCungIR, ZiweiMultiLayerSihuaIR, ZiweiPalaceGroup, ZiweiPalaceIR,
    ZiweiPalaceTuHoaIR, ZiweiPatternCatalogSpec, ZiweiPhiCungMatrixIR, ZiweiSihuaPlacementIR,
    ZiweiSilo, ZiweiStructuredPatternIR,
};
use crate::ziwei::{cast_ziwei_chart, compare_code_point};
use sovana_geo_time::{
    CalendarMode, GeoTimeContext, LocationQuery, MS_PER_DAY, NormalizeBirthInput,
    NormalizedBirthTemporal, civil_from_epoch_day,
};
use std::cmp::Ordering;
use std::collections::HashMap;

/// Pure in-memory Eastern astrology context (Ziwei Nam Phai / Toan Thu / Bac Phai Phi Tinh,
/// Bazi, Liuyao, Patterns). Zero filesystem I/O.
pub struct EastContext {
    pub ziwei_nam_phai: ZiweiAxiomSpec,
    pub ziwei_toan_thu: ZiweiAxiomSpec,
    pub ziwei_bac_phai_phi_tinh: ZiweiAxiomSpec,
    pub bazi: BaziAxiomSpec,
    pub liuyao: LiuyaoAxiomSpec,
    pub patterns: ZiweiPatternCatalogSpec,
    palace_canon_map: HashMap<String, String>,
}

impl EastContext {
    /// Construct an `EastContext` directly from raw JSON `&[u8]` buffers.
    pub fn from_bytes(
        nam_phai_json: &[u8],
        toan_thu_json: &[u8],
        bac_phai_json: &[u8],
        bazi_json: &[u8],
        liuyao_json: &[u8],
        patterns_json: &[u8],
    ) -> Result<Self, String> {
        let ziwei_nam_phai = parse_ziwei_axiom(nam_phai_json, ZiweiSilo::NamPhai)?;
        let ziwei_toan_thu = parse_ziwei_axiom(toan_thu_json, ZiweiSilo::ToanThu)?;
        let ziwei_bac_phai_phi_tinh =
            parse_ziwei_axiom(bac_phai_json, ZiweiSilo::BacPhaiPhiTinh)?;
        let bazi = parse_bazi_axiom(bazi_json)?;
        let liuyao = parse_liuyao_axiom(liuyao_json)?;
        let patterns = parse_ziwei_pattern_catalog(patterns_json)?;
        let palace_canon_map = build_palace_canon_map(&bazi);

        Ok(Self {
            ziwei_nam_phai,
            ziwei_toan_thu,
            ziwei_bac_phai_phi_tinh,
            bazi,
            liuyao,
            patterns,
            palace_canon_map,
        })
    }

    pub fn ziwei_axiom(&self, silo: ZiweiSilo) -> &ZiweiAxiomSpec {
        match silo {
            ZiweiSilo::NamPhai => &self.ziwei_nam_phai,
            ZiweiSilo::ToanThu => &self.ziwei_toan_thu,
            ZiweiSilo::BacPhaiPhiTinh => &self.ziwei_bac_phai_phi_tinh,
        }
    }

    pub fn cast_ziwei_chart(
        &self,
        temporal: &NormalizedBirthTemporal,
        gender: Gender,
        silo: ZiweiSilo,
        target_year: Option<i32>,
    ) -> Result<ZiweiChartIR, String> {
        cast_ziwei_chart(
            self.ziwei_axiom(silo),
            &self.bazi,
            temporal,
            gender,
            silo,
            target_year,
        )
    }

    pub fn cast_bazi_chart(
        &self,
        geo_ctx: &GeoTimeContext,
        temporal: &NormalizedBirthTemporal,
        gender: Gender,
        target_year: Option<i32>,
    ) -> Result<BaziChartIR, String> {
        cast_bazi_chart(&geo_ctx.ephemeris, &self.bazi, temporal, gender, target_year)
    }

    pub fn cast_liuyao_chart(
        &self,
        temporal: &NormalizedBirthTemporal,
        line_values: &[u8],
        method: LiuyaoCastMethod,
        focus_relative: Option<LiuyaoFocusRelative>,
    ) -> Result<LiuyaoChartIR, String> {
        cast_liuyao_chart(&self.liuyao, temporal, line_values, method, focus_relative)
    }

    pub fn cast_qimen_chart(
        &self,
        temporal: &NormalizedBirthTemporal,
    ) -> Result<QimenChartIR, String> {
        cast_qimen_chart(temporal)
    }

    pub fn analyze_liuyao_focus_target(
        &self,
        chart: &LiuyaoChartIR,
        focus_relative: Option<LiuyaoFocusRelative>,
    ) -> Result<LiuyaoDungThanAnalysisIR, String> {
        crate::liuyao::analyze_liuyao_focus_target(
            &self.liuyao,
            &chart.primary_hexagram,
            chart.month_branch_index,
            chart.nhat_than_branch,
            &chart.lines,
            &chart.phuc_than,
            focus_relative,
        )
    }

    pub fn compile_chart_ir(
        &self,
        geo_ctx: &GeoTimeContext,
        input: &CompileChartInput<'_>,
    ) -> Result<ChartIR, String> {
        let ziwei_nam_phai = self.cast_ziwei_chart(
            input.temporal,
            input.gender,
            ZiweiSilo::NamPhai,
            input.target_year,
        )?;
        let ziwei_toan_thu = self.cast_ziwei_chart(
            input.temporal,
            input.gender,
            ZiweiSilo::ToanThu,
            input.target_year,
        )?;
        let ziwei_bac_phai_phi_tinh = if input.include_bac_phai_phi_tinh {
            Some(self.cast_ziwei_chart(
                input.temporal,
                input.gender,
                ZiweiSilo::BacPhaiPhiTinh,
                input.target_year,
            )?)
        } else {
            None
        };
        let empirical_forks =
            compute_empirical_forks(input.temporal, &ziwei_nam_phai, &ziwei_toan_thu);
        let bazi = self.cast_bazi_chart(geo_ctx, input.temporal, input.gender, input.target_year)?;

        let liuyao = if let Some(lines) = input.liuyao_lines {
            Some(self.cast_liuyao_chart(
                input.temporal,
                lines,
                LiuyaoCastMethod::ManualLines,
                input.liuyao_focus_relative,
            )?)
        } else if input.cast_mai_hoa {
            let derived = derive_mai_hoa_lines(input.temporal);
            Some(self.cast_liuyao_chart(
                input.temporal,
                &derived,
                LiuyaoCastMethod::MaiHoa,
                input.liuyao_focus_relative,
            )?)
        } else {
            None
        };

        Ok(ChartIR {
            schema_version: "1.0.0".to_string(),
            gender: input.gender,
            temporal: input.temporal.clone(),
            ziwei_nam_phai,
            ziwei_toan_thu,
            ziwei_bac_phai_phi_tinh,
            empirical_forks,
            bazi,
            liuyao,
        })
    }

    pub fn cast_divination_at_instant(
        &self,
        geo_ctx: &GeoTimeContext,
        input: &CastDivinationInput,
    ) -> Result<InquiryDivinationIR, String> {
        let effective_now_ms = input.now_ms;
        let utc7_ms = effective_now_ms + 25_200_000;
        let epoch_day = utc7_ms.div_euclid(MS_PER_DAY);
        let ms_of_day = utc7_ms - epoch_day * MS_PER_DAY;
        let (year, month, day) = civil_from_epoch_day(epoch_day);
        let total_seconds = ms_of_day / 1000;
        let hour = (total_seconds / 3600) as u32;
        let minute = ((total_seconds % 3600) / 60) as u32;
        let second = (total_seconds % 60) as u32;

        let inquiry_temporal = geo_ctx.normalize_birth_temporal(&NormalizeBirthInput {
            year,
            month,
            day,
            hour,
            minute,
            second: Some(second),
            location: input
                .location
                .clone()
                .unwrap_or_else(|| LocationQuery::NameOrCode("Hà Nội".to_string())),
            iana_time_zone: None,
            calendar_mode: Some(input.calendar_mode.unwrap_or(CalendarMode::VnUtc7)),
            leap_month_policy: None,
            late_zi_policy: None,
            time_mode: None,
            migration_destination: None,
        })?;

        let (method, liuyao) = match &input.lines {
            Some(lines) => (
                LiuyaoCastMethod::ManualLines,
                self.cast_liuyao_chart(
                    &inquiry_temporal,
                    lines,
                    LiuyaoCastMethod::ManualLines,
                    input.focus_relative,
                )?,
            ),
            None => {
                let derived = derive_mai_hoa_lines(&inquiry_temporal);
                (
                    LiuyaoCastMethod::MaiHoa,
                    self.cast_liuyao_chart(
                        &inquiry_temporal,
                        &derived,
                        LiuyaoCastMethod::MaiHoa,
                        input.focus_relative,
                    )?,
                )
            }
        };
        let _ = method;

        let utc7_iso_wall_clock =
            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        let inquiry_time_label_vi = format!(
            "Thời khắc hiện tại: {:02}:{:02} · {:02}/{:02}/{:04} (Giờ {} · {})",
            hour,
            minute,
            day,
            month,
            year,
            inquiry_temporal.true_solar_time.shichen_branch_vi,
            inquiry_temporal.pillars.day_pillar.label_vi
        );

        Ok(InquiryDivinationIR {
            now_ms: effective_now_ms,
            utc7_iso_wall_clock,
            inquiry_time_label_vi,
            inquiry_temporal,
            liuyao,
        })
    }

    pub fn normalize_palace_key(&self, name: &str) -> String {
        normalize_palace_key(&self.palace_canon_map, name)
    }

    pub fn find_ziwei_palace<'a>(
        &self,
        ziwei: &'a ZiweiChartIR,
        query: &str,
    ) -> Option<&'a ZiweiPalaceIR> {
        find_ziwei_palace(&self.palace_canon_map, ziwei, query)
    }

    pub fn get_palace_group(&self, palace_name: &str) -> ZiweiPalaceGroup {
        get_palace_group(&self.palace_canon_map, palace_name)
    }

    pub fn get_sihua_tuple_by_stem(
        &self,
        stem: i64,
        silo: ZiweiSilo,
        gv: GengSihuaVariant,
        nv: NhamSihuaVariant,
    ) -> [String; 4] {
        get_sihua_tuple_by_stem(self.ziwei_axiom(silo), &self.bazi, stem, gv, nv)
    }

    pub fn resolve_sihua_placements(
        &self,
        chart: &ZiweiChartIR,
        stem: i64,
        gv: GengSihuaVariant,
        nv: NhamSihuaVariant,
    ) -> Vec<ZiweiSihuaPlacementIR> {
        resolve_sihua_placements(self.ziwei_axiom(chart.silo), &self.bazi, chart, stem, gv, nv)
    }

    pub fn resolve_dong_han(
        &self,
        chart: &ZiweiChartIR,
        lunar_birth_year: i32,
        target_year: Option<i32>,
    ) -> ZiweiDongHanIR {
        resolve_dong_han(&self.bazi, chart, lunar_birth_year, target_year)
    }

    pub fn detect_palace_tu_hoa(
        &self,
        chart: &ZiweiChartIR,
        branch: i64,
        gv: GengSihuaVariant,
        nv: NhamSihuaVariant,
    ) -> ZiweiPalaceTuHoaIR {
        detect_palace_tu_hoa(self.ziwei_axiom(chart.silo), &self.bazi, chart, branch, gv, nv)
    }

    pub fn build_phi_cung_matrix(
        &self,
        chart: &ZiweiChartIR,
        gv: GengSihuaVariant,
        nv: NhamSihuaVariant,
    ) -> ZiweiPhiCungMatrixIR {
        build_phi_cung_matrix(self.ziwei_axiom(chart.silo), &self.bazi, chart, gv, nv, None)
    }

    pub fn resolve_lai_nhan_cung(
        &self,
        chart: &ZiweiChartIR,
        y_stem: i64,
        gv: GengSihuaVariant,
        nv: NhamSihuaVariant,
    ) -> ZiweiLaiNhanCungIR {
        resolve_lai_nhan_cung(
            self.ziwei_axiom(chart.silo),
            Some(&self.ziwei_bac_phai_phi_tinh),
            &self.bazi,
            &self.palace_canon_map,
            chart,
            y_stem,
            gv,
            nv,
            None,
            None,
        )
    }

    pub fn analyze_ziwei_multi_layer_sihua(
        &self,
        chart: &ZiweiChartIR,
        temporal: &NormalizedBirthTemporal,
        opts: Option<&MultiLayerSihuaOptions>,
    ) -> ZiweiMultiLayerSihuaIR {
        analyze_ziwei_multi_layer_sihua(
            self.ziwei_axiom(chart.silo),
            Some(&self.ziwei_bac_phai_phi_tinh),
            &self.bazi,
            &self.palace_canon_map,
            chart,
            temporal,
            opts,
        )
    }

    pub fn detect_structured_patterns(&self, chart: &ZiweiChartIR) -> Vec<ZiweiStructuredPatternIR> {
        detect_structured_patterns(&self.patterns, chart)
    }

    pub fn detect_dinh_tap_cuc(
        &self,
        chart: &ZiweiChartIR,
        l_year: i32,
        target_year: Option<i32>,
    ) -> ZiweiDinhTapReportIR {
        detect_dinh_tap_cuc(&self.patterns, chart, l_year, target_year)
    }
}

/// Compare *Nam Phái* and *Toàn Thư* Ziwei charts + VN/CN lunar & boundary uncertainty forks.
pub fn compute_empirical_forks(
    temporal: &NormalizedBirthTemporal,
    nam_phai: &ZiweiChartIR,
    toan_thu: &ZiweiChartIR,
) -> EmpiricalForkIR {
    let mut forked_stars = Vec::new();
    let mut brightness_diff_count = 0usize;

    for b in 0..12 {
        let p_nam = &nam_phai.palaces[b];
        let p_toan = &toan_thu.palaces[b];
        for (s_nam, s_toan) in p_nam.major_stars.iter().zip(p_toan.major_stars.iter()) {
            if s_nam.brightness != s_toan.brightness {
                brightness_diff_count += 1;
            }
            if s_nam.sihua_transform != s_toan.sihua_transform {
                forked_stars.push(ForkedStarDetailIR {
                    star_name: s_nam.name.clone(),
                    branch_index: b,
                    palace_name: p_nam.palace_name.clone(),
                    nam_phai_sihua: s_nam.sihua_transform,
                    toan_thu_sihua: s_toan.sihua_transform,
                });
            }
        }

        let toan_minors = &p_toan.minor_stars;
        let mut ti = 0usize;
        let t_len = toan_minors.len();
        for s_nam in &p_nam.minor_stars {
            while ti < t_len && compare_code_point(&toan_minors[ti].name, &s_nam.name) == Ordering::Less {
                ti += 1;
            }
            let toan_sihua = if ti < t_len && toan_minors[ti].name == s_nam.name {
                toan_minors[ti].sihua_transform
            } else {
                None
            };
            if s_nam.sihua_transform != toan_sihua {
                forked_stars.push(ForkedStarDetailIR {
                    star_name: s_nam.name.clone(),
                    branch_index: b,
                    palace_name: p_nam.palace_name.clone(),
                    nam_phai_sihua: s_nam.sihua_transform,
                    toan_thu_sihua: toan_sihua,
                });
            }
        }
    }

    forked_stars.sort_by(|a, b| compare_code_point(&a.star_name, &b.star_name));
    let has_sihua_fork = !forked_stars.is_empty();
    let is_lunar_divergent_vn_cn = temporal.lunar_vn.lunar_year != temporal.lunar_cn.lunar_year
        || temporal.lunar_vn.lunar_month != temporal.lunar_cn.lunar_month
        || temporal.lunar_vn.lunar_day != temporal.lunar_cn.lunar_day
        || temporal.lunar_vn.is_leap_month != temporal.lunar_cn.is_leap_month;
    let is_boundary_ambiguous = temporal.uncertainty.is_boundary_ambiguous;

    EmpiricalForkIR {
        has_sihua_fork,
        forked_stars,
        brightness_diff_count,
        is_lunar_divergent_vn_cn,
        is_boundary_ambiguous,
        consensus_mode: !has_sihua_fork && !is_boundary_ambiguous,
    }
}
