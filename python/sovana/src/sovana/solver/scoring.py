"""Thin PyO3 wrapper for deterministic 12-palace Zi Wei scoring."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any

from pydantic import TypeAdapter

from sovana.kernel.models import ZiweiChartIR, ZiweiPalaceIR, ZiweiStarIR
from sovana.rust_bridge import get_rust_engine, to_rust_json
from sovana.solver.models import ExpertPalaceScore, ExpertScoreTierVi

CAT_AUX_STARS: frozenset[str] = frozenset(
    {
        "Lộc Tồn",
        "Thiên Mã",
        "Tả Phụ",
        "Hữu Bật",
        "Văn Xương",
        "Văn Khúc",
        "Thiên Khôi",
        "Thiên Việt",
        "Hồng Loan",
        "Thiên Hỷ",
        "Thiên Quan",
        "Thiên Phúc",
        "Long Trì",
        "Phượng Các",
        "Quốc Ấn",
        "Đường Phù",
        "Hóa Lộc",
        "Hóa Quyền",
        "Hóa Khoa",
        "Ân Quang",
        "Thiên Quý",
        "Tam Thai",
        "Bát Tọa",
        "Thai Phụ",
        "Phong Cáo",
        "Thiên Tài",
        "Thiên Thọ",
        "Giải Thần",
        "Thiên Giải",
        "Địa Giải",
    }
)

SAT_AUX_STARS: frozenset[str] = frozenset(
    {
        "Kình Dương",
        "Đà La",
        "Hỏa Tinh",
        "Linh Tinh",
        "Địa Không",
        "Địa Kiếp",
        "Thiên Hình",
        "Thiên Riêu",
        "Đại Hao",
        "Tiểu Hao",
        "Cô Thần",
        "Quả Tú",
        "Phục Binh",
        "Kiếp Sát",
        "Thiên Không",
        "Bạch Hổ",
        "Tang Môn",
        "Thiên Khốc",
        "Thiên Hư",
        "Quan Phù",
        "Điếu Khách",
        "Phá Toái",
        "Hóa Kỵ",
    }
)

STRONG_SAT_STARS: frozenset[str] = frozenset(
    {
        "Kình Dương",
        "Đà La",
        "Hỏa Tinh",
        "Linh Tinh",
        "Địa Không",
        "Địa Kiếp",
        "Thiên Hình",
        "Đại Hao",
    }
)

_SCORES_ADAPTER = TypeAdapter(list[ExpertPalaceScore])


def get_effective_major_stars(palace: ZiweiPalaceIR) -> list[ZiweiStarIR]:
    """Return borrowed major stars for Vô Chính Diệu palaces, otherwise native major stars."""
    return list(palace.borrowed_major_stars if palace.vo_chinh_dieu else palace.major_stars)


def score_tier_from_number(score: int | float) -> ExpertScoreTierVi:
    """Map numeric palace score to its Vietnamese tier label."""
    if score >= 82:
        return "Đại Cát"
    if score >= 70:
        return "Thuận Lợi"
    if score >= 56:
        return "Trung Hòa"
    if score >= 45:
        return "Cần Lưu Tâm"
    return "Báo Động"


def compute_expert_palace_scores(
    sheet: ZiweiChartIR | Mapping[str, Any],
) -> list[ExpertPalaceScore]:
    model = sheet if isinstance(sheet, ZiweiChartIR) else ZiweiChartIR.model_validate(sheet)
    return _SCORES_ADAPTER.validate_json(
        get_rust_engine().compute_expert_palace_scores(to_rust_json(model))
    )
