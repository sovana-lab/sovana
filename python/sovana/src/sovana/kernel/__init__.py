"""Public exports and unified PyO3 ChartIR compiler for sovana.kernel."""

from __future__ import annotations

import json
from collections.abc import Sequence
from typing import Any

from sovana.geo_time.models import CalendarMode, NormalizedBirthTemporal
from sovana.kernel.bazi import (
    ELEMENTS_VI,
    cast_bazi_chart,
    compute_bazi_trang_sinh,
    compute_ten_god_index,
    stem_element_index,
)
from sovana.kernel.data import (
    load_bazi_axiom,
    load_liuyao_axiom,
    load_ziwei_axiom,
    load_ziwei_pattern_catalog,
)
from sovana.kernel.liuyao import (
    analyze_liuyao_focus_target,
    cast_liuyao_chart,
    compute_liuyao_relative_vi,
    derive_mai_hoa_lines,
)
from sovana.kernel.models import (
    BaziAxiomSpec,
    BaziBranchInteractionIR,
    BaziChartIR,
    BaziDaiVanIR,
    BaziDaiVanStartDetailIR,
    BaziDieuHauIR,
    BaziDungThanSynthesisIR,
    BaziHiddenStemIR,
    BaziInteractionsCatalogSpec,
    BaziInteractionsIR,
    BaziLuuNguyetIR,
    BaziLuuNienIR,
    BaziPhuUcDungThanIR,
    BaziPillarDetailIR,
    BaziPillarPosition,
    BaziSpecialPattern,
    BaziStemInteractionIR,
    BaziStrengthBreakdownIR,
    BaziStrengthClass,
    BaziThanSatCatalogSpec,
    BaziThanSatEntryIR,
    ChartIR,
    CucNumber,
    DieuHauEntrySpec,
    Direction,
    EmpiricalForkIR,
    ForkedStarDetailIR,
    Gender,
    GengSihuaVariant,
    HiddenStemSpec,
    InquiryDivinationIR,
    LiuyaoAxiomSpec,
    LiuyaoCastMethod,
    LiuyaoChartIR,
    LiuyaoDungThanAnalysisIR,
    LiuyaoDungThanSource,
    LiuyaoFocusRelative,
    LiuyaoHexagramDiagnosticsIR,
    LiuyaoHexagramSpec,
    LiuyaoHexagramSummaryIR,
    LiuyaoLineIR,
    LiuyaoLineValue,
    LiuyaoNguyetPhaStatus,
    LiuyaoPhucThanIR,
    LiuyaoSeasonStrength,
    LiuyaoStructuralMode,
    LiuyaoTuanKhongKind,
    NapAmEntrySpec,
    NhamSihuaVariant,
    SihuaTransform,
    ZiweiAxiomSpec,
    ZiweiCentripetalTuHoaEntryIR,
    ZiweiChartIR,
    ZiweiDaiHanSihuaIR,
    ZiweiDinhTapHitIR,
    ZiweiDinhTapPolarity,
    ZiweiDinhTapReportIR,
    ZiweiDinhTapStatus,
    ZiweiDinhTapUnit,
    ZiweiDongHanEntryIR,
    ZiweiDongHanIR,
    ZiweiFlowRelation,
    ZiweiIncomingPhiTinhEntryIR,
    ZiweiLaiNhanCungIR,
    ZiweiLaiNhanTheDungIR,
    ZiweiLaiNhanTheDungTargetIR,
    ZiweiLuuNguyetSihuaIR,
    ZiweiLuuNhatSihuaIR,
    ZiweiLuuNienIR,
    ZiweiLuuNienSihuaIR,
    ZiweiLuuThoiSihuaIR,
    ZiweiMultiLayerSihuaIR,
    ZiweiNguyetHanEntryIR,
    ZiweiNhapKhoKind,
    ZiweiPalaceGroup,
    ZiweiPalaceIR,
    ZiweiPalaceTuHoaClass,
    ZiweiPalaceTuHoaIR,
    ZiweiPatternBaseLevel,
    ZiweiPatternCatalogSpec,
    ZiweiPatternConditionsIR,
    ZiweiPatternLevel,
    ZiweiPhiCungMatrixIR,
    ZiweiPhiTinhAliasSpec,
    ZiweiPhiTinhFlightIR,
    ZiweiPhiTinhMetaSpec,
    ZiweiPhiTinhRelation,
    ZiweiSihuaPlacementIR,
    ZiweiSihuaSourceKind,
    ZiweiSilo,
    ZiweiSongTuHoaKind,
    ZiweiStarCategory,
    ZiweiStarIR,
    ZiweiStructuredPatternIR,
    ZiweiThaiTueTuLinhIR,
    ZiweiTuHoaDirection,
    ZiweiTuHoaEntryIR,
    ZiweiTuHoaEntryKind,
)
from sovana.kernel.patterns import detect_dinh_tap_cuc, detect_structured_patterns
from sovana.kernel.sihua import (
    analyze_ziwei_multi_layer_sihua,
    build_phi_cung_matrix,
    detect_palace_tu_hoa,
    find_ziwei_palace,
    get_luu_nguyet_stem_index,
    get_luu_thoi_stem_index,
    get_palace_group,
    get_sihua_tuple_by_stem,
    normalize_palace_key,
    resolve_dong_han,
    resolve_lai_nhan_cung,
    resolve_sihua_placements,
)
from sovana.kernel.ziwei import cast_ziwei_chart, compare_code_point, sexagenary_index
from sovana.rust_bridge import get_rust_engine, to_rust_json


def compute_empirical_forks(
    temporal: NormalizedBirthTemporal,
    nam_phai: ZiweiChartIR,
    toan_thu: ZiweiChartIR,
) -> EmpiricalForkIR:
    payload = {"temporal": temporal, "namPhai": nam_phai, "toanThu": toan_thu}
    return EmpiricalForkIR.model_validate_json(
        get_rust_engine().compute_empirical_forks(to_rust_json(payload))
    )


def compile_chart_ir(
    temporal: NormalizedBirthTemporal,
    gender: Gender,
    target_year: int | None = None,
    liuyao_lines: Sequence[int] | None = None,
    cast_mai_hoa: bool = False,
    include_bac_phai_phi_tinh: bool = False,
    liuyao_focus_relative: LiuyaoFocusRelative | None = None,
) -> ChartIR:
    payload: dict[str, Any] = {
        "temporal": temporal,
        "gender": gender,
        "castMaiHoa": cast_mai_hoa,
        "includeBacPhaiPhiTinh": include_bac_phai_phi_tinh,
    }
    if target_year is not None:
        payload["targetYear"] = target_year
    if liuyao_lines is not None:
        payload["liuyaoLines"] = [int(v) for v in liuyao_lines]
    if liuyao_focus_relative is not None:
        payload["liuyaoFocusRelative"] = liuyao_focus_relative
    return ChartIR.model_validate_json(get_rust_engine().compile_chart_ir(to_rust_json(payload)))


def cast_divination_at_instant(
    now_ms: int | None = None,
    location: str | dict[str, Any] = "Hà Nội",
    calendar_mode: CalendarMode = "VN_UTC7",
    lines: Sequence[int] | None = None,
    focus_relative: LiuyaoFocusRelative | None = None,
) -> InquiryDivinationIR:
    import time

    payload: dict[str, Any] = {
        "location": location,
        "calendarMode": calendar_mode,
        "nowMs": int(time.time() * 1000) if now_ms is None else int(now_ms),
    }
    if lines is not None:
        payload["lines"] = [int(v) for v in lines]
    if focus_relative is not None:
        payload["focusRelative"] = focus_relative
    return InquiryDivinationIR.model_validate_json(
        get_rust_engine().cast_divination_at_instant(to_rust_json(payload))
    )


def cast_qimen_chart(
    temporal: NormalizedBirthTemporal | None = None,
    **kwargs: Any,
) -> dict[str, Any]:
    """Cast a deterministic QiMen Dun Jia chart via Rust `_sovana_py`."""
    payload: dict[str, Any] = dict(kwargs)
    if temporal is not None:
        payload["temporal"] = temporal
    return dict(json.loads(get_rust_engine().cast_qimen_chart(to_rust_json(payload))))


__all__ = [
    "BaziAxiomSpec",
    "BaziBranchInteractionIR",
    "BaziChartIR",
    "BaziDaiVanIR",
    "BaziDaiVanStartDetailIR",
    "BaziDieuHauIR",
    "BaziDungThanSynthesisIR",
    "BaziHiddenStemIR",
    "BaziInteractionsCatalogSpec",
    "BaziInteractionsIR",
    "BaziLuuNguyetIR",
    "BaziLuuNienIR",
    "BaziPhuUcDungThanIR",
    "BaziPillarDetailIR",
    "BaziPillarPosition",
    "BaziSpecialPattern",
    "BaziStemInteractionIR",
    "BaziStrengthBreakdownIR",
    "BaziStrengthClass",
    "BaziThanSatCatalogSpec",
    "BaziThanSatEntryIR",
    "ChartIR",
    "CucNumber",
    "DieuHauEntrySpec",
    "Direction",
    "ELEMENTS_VI",
    "EmpiricalForkIR",
    "ForkedStarDetailIR",
    "Gender",
    "GengSihuaVariant",
    "HiddenStemSpec",
    "InquiryDivinationIR",
    "LiuyaoAxiomSpec",
    "LiuyaoCastMethod",
    "LiuyaoChartIR",
    "LiuyaoDungThanAnalysisIR",
    "LiuyaoDungThanSource",
    "LiuyaoFocusRelative",
    "LiuyaoHexagramDiagnosticsIR",
    "LiuyaoHexagramSpec",
    "LiuyaoHexagramSummaryIR",
    "LiuyaoLineIR",
    "LiuyaoLineValue",
    "LiuyaoNguyetPhaStatus",
    "LiuyaoPhucThanIR",
    "LiuyaoSeasonStrength",
    "LiuyaoStructuralMode",
    "LiuyaoTuanKhongKind",
    "NapAmEntrySpec",
    "NhamSihuaVariant",
    "SihuaTransform",
    "ZiweiAxiomSpec",
    "ZiweiCentripetalTuHoaEntryIR",
    "ZiweiChartIR",
    "ZiweiDaiHanSihuaIR",
    "ZiweiDinhTapHitIR",
    "ZiweiDinhTapPolarity",
    "ZiweiDinhTapReportIR",
    "ZiweiDinhTapStatus",
    "ZiweiDinhTapUnit",
    "ZiweiDongHanEntryIR",
    "ZiweiDongHanIR",
    "ZiweiFlowRelation",
    "ZiweiIncomingPhiTinhEntryIR",
    "ZiweiLaiNhanCungIR",
    "ZiweiLaiNhanTheDungIR",
    "ZiweiLaiNhanTheDungTargetIR",
    "ZiweiLuuNguyetSihuaIR",
    "ZiweiLuuNhatSihuaIR",
    "ZiweiLuuNienIR",
    "ZiweiLuuNienSihuaIR",
    "ZiweiLuuThoiSihuaIR",
    "ZiweiMultiLayerSihuaIR",
    "ZiweiNguyetHanEntryIR",
    "ZiweiNhapKhoKind",
    "ZiweiPalaceGroup",
    "ZiweiPalaceIR",
    "ZiweiPalaceTuHoaClass",
    "ZiweiPalaceTuHoaIR",
    "ZiweiPatternBaseLevel",
    "ZiweiPatternCatalogSpec",
    "ZiweiPatternConditionsIR",
    "ZiweiPatternLevel",
    "ZiweiPhiCungMatrixIR",
    "ZiweiPhiTinhAliasSpec",
    "ZiweiPhiTinhFlightIR",
    "ZiweiPhiTinhMetaSpec",
    "ZiweiPhiTinhRelation",
    "ZiweiSihuaPlacementIR",
    "ZiweiSihuaSourceKind",
    "ZiweiSilo",
    "ZiweiSongTuHoaKind",
    "ZiweiStarCategory",
    "ZiweiStarIR",
    "ZiweiStructuredPatternIR",
    "ZiweiThaiTueTuLinhIR",
    "ZiweiTuHoaDirection",
    "ZiweiTuHoaEntryIR",
    "ZiweiTuHoaEntryKind",
    "analyze_liuyao_focus_target",
    "analyze_ziwei_multi_layer_sihua",
    "build_phi_cung_matrix",
    "cast_bazi_chart",
    "cast_divination_at_instant",
    "cast_liuyao_chart",
    "cast_qimen_chart",
    "cast_ziwei_chart",
    "compare_code_point",
    "compile_chart_ir",
    "compute_bazi_trang_sinh",
    "compute_empirical_forks",
    "compute_liuyao_relative_vi",
    "compute_ten_god_index",
    "derive_mai_hoa_lines",
    "detect_dinh_tap_cuc",
    "detect_palace_tu_hoa",
    "detect_structured_patterns",
    "find_ziwei_palace",
    "get_luu_nguyet_stem_index",
    "get_luu_thoi_stem_index",
    "get_palace_group",
    "get_sihua_tuple_by_stem",
    "load_bazi_axiom",
    "load_liuyao_axiom",
    "load_ziwei_axiom",
    "load_ziwei_pattern_catalog",
    "normalize_palace_key",
    "resolve_dong_han",
    "resolve_lai_nhan_cung",
    "resolve_sihua_placements",
    "sexagenary_index",
    "stem_element_index",
]
