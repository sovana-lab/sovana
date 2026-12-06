"""Structured Ziwei Classical Pattern Detector (42 PAT + 8 Định Tạp Cục)."""

from __future__ import annotations

import re

from sovana.geo_time.ephemeris import floor_mod
from sovana.kernel.data import load_ziwei_pattern_catalog
from sovana.kernel.models import (
    SihuaTransform,
    ZiweiChartIR,
    ZiweiDinhTapHitIR,
    ZiweiDinhTapReportIR,
    ZiweiPalaceIR,
    ZiweiPatternBaseLevel,
    ZiweiPatternConditionsIR,
    ZiweiPatternLevel,
    ZiweiStarIR,
    ZiweiStructuredPatternIR,
)

_KD_DL: tuple[str, ...] = ("Kình Dương", "Đà La")
_HL_LT: tuple[str, ...] = ("Hỏa Tinh", "Linh Tinh")
_TU_SAT: tuple[str, ...] = (*_KD_DL, *_HL_LT)
_KHONG_KIEP: tuple[str, ...] = ("Địa Không", "Địa Kiếp")
_LUC_SAT: tuple[str, ...] = (*_TU_SAT, *_KHONG_KIEP)
_BAT_CAT_LOC_MA: tuple[str, ...] = (
    "Tả Phụ",
    "Hữu Bật",
    "Văn Xương",
    "Văn Khúc",
    "Thiên Khôi",
    "Thiên Việt",
    "Lộc Tồn",
    "Thiên Mã",
)
_TU_MO = frozenset({1, 4, 7, 10})


def _find_star(p: ZiweiPalaceIR, name: str) -> ZiweiStarIR | None:
    for s in p.major_stars:
        if s.name == name:
            return s
    for s in p.minor_stars:
        if s.name == name:
            return s
    return None


def _has_star(p: ZiweiPalaceIR, name: str) -> bool:
    return _find_star(p, name) is not None


def _find_pal(c: ZiweiChartIR, name: str) -> ZiweiPalaceIR | None:
    for p in c.palaces:
        if _has_star(p, name):
            return p
    return None


def _sf_branches(b: int) -> tuple[int, int, int, int]:
    x = floor_mod(b, 12)
    return (x, (x + 4) % 12, (x + 8) % 12, (x + 6) % 12)


def _sf_set_of(c: ZiweiChartIR, b: int | None = None) -> set[str]:
    base = c.menh_branch if b is None else b
    s: set[str] = set()
    for idx in _sf_branches(base):
        p = c.palaces[idx]
        for st in p.major_stars:
            s.add(st.name)
        for st in p.minor_stars:
            s.add(st.name)
    return s


def _is_clamping(prev: ZiweiPalaceIR, nxt: ZiweiPalaceIR, a: str, b: str) -> bool:
    return (_has_star(prev, a) and _has_star(nxt, b)) or (
        _has_star(prev, b) and _has_star(nxt, a)
    )


def _is_bright(p: ZiweiPalaceIR, name: str) -> bool:
    st = _find_star(p, name)
    return st is not None and st.brightness in ("Miếu", "Vượng", "Đắc")


def _is_miao_wang(s: ZiweiStarIR) -> bool:
    return s.brightness in ("Miếu", "Vượng")


def _is_ham(p: ZiweiPalaceIR, name: str) -> bool:
    st = _find_star(p, name)
    return st is not None and st.brightness == "Hãm"


def _get_sh(p: ZiweiPalaceIR, name: str) -> SihuaTransform | None:
    st = _find_star(p, name)
    return st.sihua_transform if st is not None else None


def _sh_in(p: ZiweiPalaceIR, name: str, *ts: SihuaTransform) -> bool:
    return _get_sh(p, name) in ts


def _pal_has_sh(p: ZiweiPalaceIR, t: SihuaTransform) -> bool:
    return any(s.sihua_transform == t for s in p.major_stars) or any(
        s.sihua_transform == t for s in p.minor_stars
    )


def _sf_has_sh(c: ZiweiChartIR, t: SihuaTransform, b: int | None = None) -> bool:
    base = c.menh_branch if b is None else b
    return any(_pal_has_sh(c.palaces[idx], t) for idx in _sf_branches(base))


def _count_in_pal(p: ZiweiPalaceIR, lst: tuple[str, ...]) -> int:
    return sum(1 for st in lst if _has_star(p, st))


def _count_in_sf(c: ZiweiChartIR, lst: tuple[str, ...], b: int | None = None) -> int:
    base = c.menh_branch if b is None else b
    return sum(_count_in_pal(c.palaces[idx], lst) for idx in _sf_branches(base))


def _has_loc(p: ZiweiPalaceIR) -> bool:
    return _has_star(p, "Lộc Tồn") or _pal_has_sh(p, "Hóa Lộc")


def _effective_tier(
    base: ZiweiPatternBaseLevel,
    bonus: list[str],
    breaking: list[str],
) -> ZiweiPatternLevel:
    if base == "CANH_BAO":
        return "TRUNG_CACH" if len(bonus) >= 2 and len(breaking) == 0 else "CANH_BAO"
    if len(breaking) > 0:
        return "PHA_CACH"
    if base == "CAT_CACH" and len(bonus) >= 2:
        return "THUONG_CACH"
    if base == "TRUNG_CACH" and len(bonus) >= 1:
        return "CAT_CACH"
    return base


def _clause_fn(clauses: tuple[str, ...]):
    def c(idx: int, *args: object) -> str:
        s = clauses[idx]
        return re.sub(r"\{(\d+)\}", lambda m: str(args[int(m.group(1))]), s) if args else s

    return c


def detect_structured_patterns(chart: ZiweiChartIR) -> list[ZiweiStructuredPatternIR]:
    cat = load_ziwei_pattern_catalog()
    c = _clause_fn(cat.clauses)
    out: list[ZiweiStructuredPatternIR] = []
    ming = chart.palaces[chart.menh_branch]
    opp_ming = chart.palaces[(chart.menh_branch + 6) % 12]
    prev_ming = chart.palaces[floor_mod(chart.menh_branch - 1, 12)]
    next_ming = chart.palaces[floor_mod(chart.menh_branch + 1, 12)]
    sf = _sf_set_of(chart)
    ming_sf_br = _sf_branches(chart.menh_branch)
    clamp_pals = ["Mệnh", prev_ming.palace_name, next_ming.palace_name]

    def has_k(p: ZiweiPalaceIR, *stars: str) -> bool:
        return _count_in_pal(p, stars) > 0

    def emit(
        pat_id: str,
        palaces: list[str],
        required: list[str],
        bonus: list[str] | None = None,
        breaking: list[str] | None = None,
        override_name: str | None = None,
        override_base: ZiweiPatternBaseLevel | None = None,
    ) -> None:
        meta = cat.patterns.get(pat_id)
        if meta is None:
            return
        bn = bonus if bonus is not None else []
        br = breaking if breaking is not None else []
        base_level = override_base if override_base is not None else meta[2]
        eff = _effective_tier(base_level, bn, br)
        out.append(
            ZiweiStructuredPatternIR(
                id=pat_id,
                name_vi=override_name if override_name is not None else meta[0],
                hanzi_original=meta[1],
                base_level=base_level,
                effective_level=eff,
                is_broken=(eff == "PHA_CACH"),
                palaces=palaces,
                classical_source=meta[3],
                conditions=ZiweiPatternConditionsIR(
                    required=required,
                    bonus=bn,
                    breaking=br,
                ),
                description_vi=meta[4],
                advice_vi=meta[5],
            )
        )

    if _has_star(ming, "Tử Vi") and "Tả Phụ" in sf and "Hữu Bật" in sf:
        bn: list[str] = []
        br: list[str] = []
        if "Văn Xương" in sf or "Văn Khúc" in sf:
            bn.append(c(0))
        if "Thiên Khôi" in sf or "Thiên Việt" in sf:
            bn.append(c(1))
        if _sh_in(ming, "Tử Vi", "Hóa Quyền", "Hóa Khoa"):
            bn.append(c(2))
        if _count_in_sf(chart, _KHONG_KIEP) >= 2:
            br.append(c(3))
        if ming.triet_lo:
            br.append(c(4))
        emit("PAT-01", ["Mệnh"], [c(5), c(6)], bn, br)

    zw_pal = _find_pal(chart, "Tử Vi")
    tp_pal = _find_pal(chart, "Thiên Phủ")
    if zw_pal is not None and tp_pal is not None and zw_pal.branch_index == tp_pal.branch_index:
        bn, br = [], []
        if "Tả Phụ" in sf and "Hữu Bật" in sf:
            bn.append(c(7))
        if _has_loc(zw_pal):
            bn.append(c(8))
        if has_k(zw_pal, *_KHONG_KIEP):
            br.append(c(9))
        if _count_in_pal(zw_pal, _TU_SAT) >= 2:
            br.append(c(10))
        emit(
            "PAT-02",
            [zw_pal.palace_name],
            [c(11, zw_pal.palace_name)],
            bn,
            br,
            None,
            "THUONG_CACH" if zw_pal.branch_index == chart.menh_branch else "CAT_CACH",
        )

    tt_pal = _find_pal(chart, "Thiên Tướng")
    if (
        tp_pal is not None
        and tt_pal is not None
        and tp_pal.branch_index != tt_pal.branch_index
        and tp_pal.branch_index in ming_sf_br
        and tt_pal.branch_index in ming_sf_br
    ):
        bn, br = [], []
        if _has_star(ming, "Lộc Tồn") or _sf_has_sh(chart, "Hóa Lộc"):
            bn.append(c(12))
        if "Tả Phụ" in sf or "Hữu Bật" in sf:
            bn.append(c(13))
        if tt_pal.triet_lo:
            br.append(c(14))
        if _count_in_sf(chart, _TU_SAT) >= 3:
            br.append(c(15))
        emit(
            "PAT-03",
            [tp_pal.palace_name, tt_pal.palace_name],
            [c(16)],
            bn,
            br,
        )

    if (
        "Thái Dương" in sf
        and "Thiên Lương" in sf
        and "Văn Xương" in sf
        and "Lộc Tồn" in sf
    ):
        s_pal = _find_pal(chart, "Thái Dương")
        l_pal = _find_pal(chart, "Thiên Lương")
        assert s_pal is not None and l_pal is not None
        bn, br = [], []
        if _is_bright(s_pal, "Thái Dương"):
            bn.append(c(17))
        if _is_bright(l_pal, "Thiên Lương"):
            bn.append(c(18))
        if _sf_has_sh(chart, "Hóa Khoa"):
            bn.append(c(19))
        if _is_ham(s_pal, "Thái Dương"):
            br.append(c(20))
        if _count_in_sf(chart, _TU_SAT) >= 2:
            br.append(c(21))
        emit(
            "PAT-04",
            [s_pal.palace_name, l_pal.palace_name],
            [c(22)],
            bn,
            br,
        )

    tham_pal = _find_pal(chart, "Tham Lang")
    if tham_pal is not None and tham_pal.branch_index in ming_sf_br:
        for sha_name, pat_id in (("Hỏa Tinh", "PAT-05"), ("Linh Tinh", "PAT-06")):
            sha_pal = _find_pal(chart, sha_name)
            if sha_pal is not None and sha_pal.branch_index in _sf_branches(tham_pal.branch_index):
                same = tham_pal.branch_index == sha_pal.branch_index
                bn, br = [], []
                if same:
                    bn.append(c(23, sha_name))
                if _is_bright(tham_pal, "Tham Lang"):
                    bn.append(c(24))
                if _sh_in(tham_pal, "Tham Lang", "Hóa Lộc", "Hóa Quyền"):
                    bn.append(c(25))
                if has_k(tham_pal, *_KD_DL):
                    br.append(c(26))
                if has_k(tham_pal, *_KHONG_KIEP) or _get_sh(tham_pal, "Tham Lang") == "Hóa Kỵ":
                    br.append(c(27))
                emit(
                    pat_id,
                    [tham_pal.palace_name] if same else [tham_pal.palace_name, sha_pal.palace_name],
                    [c(28 if same else 29, sha_name)],
                    bn,
                    br,
                    None,
                    "THUONG_CACH" if same else "CAT_CACH",
                )

    vu_pal = _find_pal(chart, "Vũ Khúc")
    if (
        vu_pal is not None
        and tham_pal is not None
        and (
            vu_pal.branch_index == tham_pal.branch_index
            or (vu_pal.branch_index + 6) % 12 == tham_pal.branch_index
        )
        and (vu_pal.branch_index in ming_sf_br or tham_pal.branch_index in ming_sf_br)
    ):
        bn, br = [], []
        if "Hỏa Tinh" in sf or "Linh Tinh" in sf:
            bn.append(c(30))
        if _sh_in(vu_pal, "Vũ Khúc", "Hóa Lộc", "Hóa Quyền"):
            bn.append(c(31))
        if has_k(vu_pal, *_KD_DL, *_KHONG_KIEP):
            br.append(c(32))
        emit("PAT-07", [vu_pal.palace_name], [c(33)], bn, br)

    if "Thất Sát" in sf and "Phá Quân" in sf and "Tham Lang" in sf:
        bn, br = [], []
        if _sf_has_sh(chart, "Hóa Lộc") or _sf_has_sh(chart, "Hóa Quyền"):
            bn.append(c(34))
        if "Tả Phụ" in sf and "Hữu Bật" in sf:
            bn.append(c(35))
        if _count_in_sf(chart, _TU_SAT) >= 3:
            br.append(c(36))
        if has_k(ming, *_KHONG_KIEP):
            br.append(c(37))
        emit(
            "PAT-08",
            ["Mệnh", "Quan Lộc", "Tài Bạch"],
            [c(38)],
            bn,
            br,
        )

    cmdl = [s for s in ("Thiên Cơ", "Thái Âm", "Thiên Đồng", "Thiên Lương") if s in sf]
    if len(cmdl) == 4:
        bn, br = [], []
        if "Văn Xương" in sf or "Văn Khúc" in sf:
            bn.append(c(39))
        if _sf_has_sh(chart, "Hóa Khoa") or _sf_has_sh(chart, "Hóa Lộc"):
            bn.append(c(40))
        if _count_in_sf(chart, _TU_SAT) >= 3 or has_k(ming, *_TU_SAT):
            br.append(c(41))
        emit(
            "PAT-09",
            ["Mệnh", "Quan Lộc", "Tài Bạch"],
            [c(42)],
            bn,
            br,
        )
    elif len(cmdl) == 3:
        emit("PAT-34", ["Mệnh"], [c(43, ", ".join(cmdl))])

    liem_pal = _find_pal(chart, "Liêm Trinh")
    if liem_pal is not None and tt_pal is not None and liem_pal.branch_index == tt_pal.branch_index:
        bn, br = [], []
        if _has_star(liem_pal, "Lộc Tồn") or _get_sh(liem_pal, "Liêm Trinh") == "Hóa Lộc":
            bn.append(c(44))
        if _has_star(liem_pal, "Kình Dương"):
            br.append(c(45))
        if _get_sh(liem_pal, "Liêm Trinh") == "Hóa Kỵ":
            br.append(c(46))
        emit(
            "PAT-10",
            [liem_pal.palace_name],
            [c(47, liem_pal.branch_vi)],
            bn,
            br,
        )

    sat_pal = _find_pal(chart, "Thất Sát")
    if (
        vu_pal is not None
        and sat_pal is not None
        and vu_pal.branch_index == sat_pal.branch_index
        and vu_pal.branch_index in ming_sf_br
    ):
        bn, br = [], []
        if _sh_in(vu_pal, "Vũ Khúc", "Hóa Quyền", "Hóa Lộc"):
            bn.append(c(48))
        if _get_sh(vu_pal, "Vũ Khúc") == "Hóa Kỵ":
            br.append(c(49))
        if has_k(vu_pal, *_TU_SAT):
            br.append(c(50))
        emit(
            "PAT-11",
            [vu_pal.palace_name],
            [c(51, vu_pal.branch_vi)],
            bn,
            br,
        )

    dong_pal = _find_pal(chart, "Thiên Đồng")
    luong_pal = _find_pal(chart, "Thiên Lương")
    if (
        dong_pal is not None
        and luong_pal is not None
        and dong_pal.branch_index == luong_pal.branch_index
        and dong_pal.branch_index in ming_sf_br
    ):
        bn, br = [], []
        if (
            _get_sh(dong_pal, "Thiên Đồng") == "Hóa Lộc"
            or _get_sh(dong_pal, "Thiên Lương") == "Hóa Khoa"
        ):
            bn.append(c(52))
        if has_k(dong_pal, *_TU_SAT):
            br.append(c(53))
        emit(
            "PAT-12",
            [dong_pal.palace_name],
            [c(54, dong_pal.branch_vi)],
            bn,
            br,
        )

    sun_pal = _find_pal(chart, "Thái Dương")
    moon_pal = _find_pal(chart, "Thái Âm")
    if (
        sun_pal is not None
        and moon_pal is not None
        and sun_pal.branch_index == moon_pal.branch_index
        and sun_pal.branch_index in ming_sf_br
    ):
        bn, br = [], []
        if sun_pal.tuan_trung or sun_pal.triet_lo:
            bn.append(c(55))
        if "Văn Xương" in sf and "Văn Khúc" in sf:
            bn.append(c(56))
        if has_k(sun_pal, *_TU_SAT):
            br.append(c(57))
        emit(
            "PAT-13",
            [sun_pal.palace_name],
            [c(58, sun_pal.branch_vi)],
            bn,
            br,
        )

    if _is_clamping(prev_ming, next_ming, "Thái Dương", "Thái Âm"):
        s_p = prev_ming if _has_star(prev_ming, "Thái Dương") else next_ming
        m_p = prev_ming if _has_star(prev_ming, "Thái Âm") else next_ming
        emit(
            "PAT-14",
            list(clamp_pals),
            [c(59)],
            [c(60)] if _is_bright(s_p, "Thái Dương") and _is_bright(m_p, "Thái Âm") else [],
            [c(61)] if _is_ham(s_p, "Thái Dương") or _is_ham(m_p, "Thái Âm") else [],
        )

    cu_pal = _find_pal(chart, "Cự Môn")
    if (
        cu_pal is not None
        and sun_pal is not None
        and cu_pal.branch_index == sun_pal.branch_index
        and cu_pal.branch_index in ming_sf_br
    ):
        bn, br = [], []
        if cu_pal.branch_index == 2:
            bn.append(c(62))
        if _sh_in(cu_pal, "Cự Môn", "Hóa Lộc", "Hóa Quyền"):
            bn.append(c(63))
        if _get_sh(cu_pal, "Cự Môn") == "Hóa Kỵ" or _get_sh(cu_pal, "Thái Dương") == "Hóa Kỵ":
            br.append(c(64))
        emit(
            "PAT-15",
            [cu_pal.palace_name],
            [c(65, cu_pal.branch_vi)],
            bn,
            br,
            None,
            "THUONG_CACH" if cu_pal.branch_index == 2 else "CAT_CACH",
        )

    if _has_star(ming, "Cự Môn") and ming.branch_index in (0, 6):
        bn, br = [], []
        if _sh_in(ming, "Cự Môn", "Hóa Lộc", "Hóa Quyền") or _sf_has_sh(chart, "Hóa Khoa"):
            bn.append(c(66))
        if _get_sh(ming, "Cự Môn") == "Hóa Kỵ":
            br.append(c(67))
        if has_k(ming, *_TU_SAT):
            br.append(c(68))
        emit("PAT-16", ["Mệnh"], [c(69, ming.branch_vi)], bn, br)

    if (
        ming.branch_index == 7
        and ming.vo_chinh_dieu
        and _has_star(opp_ming, "Thái Dương")
        and _has_star(opp_ming, "Thái Âm")
    ):
        emit(
            "PAT-17",
            ["Mệnh", "Thiên Di"],
            [c(70)],
            [c(39)] if ("Văn Xương" in sf or "Văn Khúc" in sf) else [],
            [c(71)] if _count_in_sf(chart, _TU_SAT) >= 2 else [],
        )

    if _has_star(ming, "Tử Vi") and len(ming.major_stars) == 1:
        bn, br = [], []
        if "Tả Phụ" in sf or "Hữu Bật" in sf:
            bn.append(c(72))
        else:
            br.append(c(73))
        if has_k(ming, *_KHONG_KIEP):
            br.append(c(74))
        emit("PAT-18", ["Mệnh"], [c(75, ming.branch_vi)], bn, br)

    for a, b, pat_id, ci in (
        ("Tả Phụ", "Hữu Bật", "PAT-19", 76),
        ("Văn Xương", "Văn Khúc", "PAT-20", 77),
        ("Thiên Khôi", "Thiên Việt", "PAT-21", 78),
    ):
        if _is_clamping(prev_ming, next_ming, a, b):
            emit(pat_id, list(clamp_pals), [c(ci)])

    if "Lộc Tồn" in sf and _sf_has_sh(chart, "Hóa Lộc"):
        emit(
            "PAT-22",
            ["Mệnh", "Tài Bạch", "Quan Lộc"],
            [c(79)],
            [],
            [c(80)] if has_k(ming, *_KHONG_KIEP) else [],
        )

    h_loc = _sf_has_sh(chart, "Hóa Lộc")
    h_quyen = _sf_has_sh(chart, "Hóa Quyền")
    h_khoa = _sf_has_sh(chart, "Hóa Khoa")
    if h_loc and h_quyen and h_khoa:
        emit(
            "PAT-23",
            ["Mệnh", "Tài Bạch", "Quan Lộc"],
            [c(81)],
            [],
            [c(82)] if _count_in_sf(chart, _KHONG_KIEP) >= 2 else [],
        )
    elif h_quyen and h_khoa:
        emit("PAT-24", ["Mệnh"], [c(83)])

    lu_ming = next((s for s in ming.major_stars if s.sihua_transform == "Hóa Lộc"), None)
    if lu_ming is not None:
        emit(
            "PAT-25",
            ["Mệnh"],
            [c(84, lu_ming.name)],
            [],
            [],
            c(85, lu_ming.name),
        )

    tai_pal = next((p for p in chart.palaces if p.palace_name == "Tài Bạch"), None)
    lu_tai = (
        next((s for s in tai_pal.major_stars if s.sihua_transform == "Hóa Lộc"), None)
        if tai_pal is not None
        else None
    )
    if tai_pal is not None and lu_tai is not None:
        emit("PAT-26", ["Tài Bạch"], [c(86, lu_tai.name)])

    quan_pal = next((p for p in chart.palaces if p.palace_name == "Quan Lộc"), None)
    q_quan = (
        next((s for s in quan_pal.major_stars if s.sihua_transform == "Hóa Quyền"), None)
        if quan_pal is not None
        else None
    )
    if quan_pal is not None and q_quan is not None:
        emit("PAT-27", ["Quan Lộc"], [c(87, q_quan.name)])

    than_pal = chart.palaces[chart.than_branch]
    for t_pal in (ming, than_pal):
        k_star = next(
            (
                s
                for s in (*t_pal.major_stars, *t_pal.minor_stars)
                if s.sihua_transform == "Hóa Khoa"
            ),
            None,
        )
        if k_star is not None:
            emit(
                "PAT-28",
                [t_pal.palace_name],
                [c(88, k_star.name, t_pal.palace_name)],
                [],
                [],
                c(89 if t_pal.is_menh else 90),
            )
            break

    lt_pal = _find_pal(chart, "Lộc Tồn")
    if lt_pal is not None and lt_pal.branch_index in (chart.menh_branch, chart.than_branch):
        emit(
            "PAT-29",
            [lt_pal.palace_name],
            [c(91, lt_pal.palace_name)],
            [],
            [],
            c(92 if lt_pal.is_menh else 93),
        )

    ma_pal = _find_pal(chart, "Thiên Mã")
    if ma_pal is not None and ma_pal.branch_index in (chart.menh_branch, opp_ming.branch_index):
        with_lu = "Lộc Tồn" in sf or h_loc
        emit(
            "PAT-30",
            [ma_pal.palace_name],
            [c(94, ma_pal.palace_name), *([c(95)] if with_lu else [])],
            [],
            [c(96)] if (ma_pal.triet_lo or ma_pal.tuan_trung) else [],
            c(97 if with_lu else (98 if ma_pal.is_menh else 99)),
            "THUONG_CACH" if with_lu else "TRUNG_CACH",
        )

    if "Văn Xương" in sf and "Văn Khúc" in sf:
        vx_pal = _find_pal(chart, "Văn Xương")
        vk_pal = _find_pal(chart, "Văn Khúc")
        assert vx_pal is not None and vk_pal is not None
        xk_ky = (
            _get_sh(vx_pal, "Văn Xương") == "Hóa Kỵ"
            or _get_sh(vk_pal, "Văn Khúc") == "Hóa Kỵ"
        )
        emit(
            "PAT-31",
            ["Mệnh"],
            [c(100)],
            [],
            [c(101)] if xk_ky else [],
        )
    if "Tả Phụ" in sf and "Hữu Bật" in sf:
        emit("PAT-32", ["Mệnh"], [c(102)])
    if "Thiên Khôi" in sf and "Thiên Việt" in sf:
        emit("PAT-33", ["Mệnh"], [c(103)])

    for p in (ming, opp_ming):
        ky = next(
            (s for s in (*p.major_stars, *p.minor_stars) if s.sihua_transform == "Hóa Kỵ"),
            None,
        )
        if ky is not None:
            emit(
                "PAT-35",
                [p.palace_name],
                [c(104, ky.name, p.palace_name)],
                [c(105)] if (p.tuan_trung or p.triet_lo) else [],
                [],
                c(106 if p.branch_index == chart.menh_branch else 107, ky.name),
            )

    if _pal_has_sh(ming, "Hóa Kỵ") and _is_clamping(prev_ming, next_ming, "Kình Dương", "Đà La"):
        emit("PAT-36", list(clamp_pals), [c(108)])
    if _is_clamping(prev_ming, next_ming, "Hỏa Tinh", "Linh Tinh"):
        emit(
            "PAT-37",
            list(clamp_pals),
            [c(109)],
            [c(110)] if _has_star(ming, "Tham Lang") else [],
        )
    if _is_clamping(prev_ming, next_ming, "Địa Không", "Địa Kiếp"):
        emit("PAT-38", list(clamp_pals), [c(111)])
    if "Liêm Trinh" in sf and "Thất Sát" in sf and "Kình Dương" in sf:
        emit(
            "PAT-39",
            ["Mệnh"],
            [c(112)],
            [c(113)] if (h_khoa or "Thiên Khôi" in sf) else [],
        )
    if "Cự Môn" in sf and "Hỏa Tinh" in sf and "Kình Dương" in sf:
        emit("PAT-40", ["Mệnh"], [c(114)])
    if "Linh Tinh" in sf and "Văn Xương" in sf and "Đà La" in sf and "Vũ Khúc" in sf:
        emit("PAT-41", ["Mệnh"], [c(115)])
    if ming.branch_index == 6 and _has_star(ming, "Kình Dương"):
        bn = []
        if "Thất Sát" in sf or "Phá Quân" in sf or _has_star(ming, "Thiên Đồng"):
            bn.append(c(116))
        if "Thiên Khôi" in sf or "Thiên Việt" in sf or h_quyen:
            bn.append(c(117))
        emit("PAT-42", ["Mệnh"], [c(118)], bn)

    return out


def _is_weak_pal(c: ZiweiChartIR, b: int) -> bool:
    m = c.palaces[floor_mod(b, 12)].major_stars
    return len(m) == 0 or all(s.brightness == "Hãm" for s in m)


def _is_strong_pal(c: ZiweiChartIR, b: int) -> bool:
    return any(_is_miao_wang(s) for s in c.palaces[floor_mod(b, 12)].major_stars)


def _count_cat_br(c: ZiweiChartIR, brs: tuple[int, int, int, int]) -> int:
    total = 0
    for b in brs:
        p = c.palaces[floor_mod(b, 12)]
        total += _count_in_pal(p, _BAT_CAT_LOC_MA) + sum(
            1
            for s in p.major_stars
            if s.sihua_transform is not None and s.sihua_transform != "Hóa Kỵ"
        )
    return total


def _count_sat_br(c: ZiweiChartIR, brs: tuple[int, int, int, int]) -> int:
    return sum(_count_in_pal(c.palaces[floor_mod(b, 12)], _LUC_SAT) for b in brs)


def _is_han_hao(c: ZiweiChartIR, b: int) -> bool:
    if not _is_strong_pal(c, b):
        return False
    sf = _sf_branches(b)
    return _count_cat_br(c, sf) >= 2 and _count_sat_br(c, sf) <= 1


def _sits_kong(c: ZiweiChartIR, star_name: str) -> bool:
    p = _find_pal(c, star_name)
    return bool(
        p is not None
        and (
            p.tuan_trung
            or p.triet_lo
            or _count_in_pal(p, ("Địa Không", "Địa Kiếp", "Thiên Không")) > 0
        )
    )


def _ln_grade(c: ZiweiChartIR, birth_year: int, age: int) -> str:
    b = floor_mod(birth_year + age - 5, 12)
    p = c.palaces[b]
    if _pal_has_sh(p, "Hóa Kỵ") or _count_in_pal(p, _LUC_SAT) >= 2:
        return "HUNG"
    sf = _sf_branches(b)
    if any(_has_loc(c.palaces[x]) for x in sf) or _count_cat_br(c, sf) >= 2:
        return "CAT"
    return "BINH"


def detect_dinh_tap_cuc(
    chart: ZiweiChartIR,
    lunar_birth_year: int,
    *,
    target_year: int | None = None,
) -> ZiweiDinhTapReportIR:
    cat = load_ziwei_pattern_catalog()
    c = _clause_fn(cat.clauses)
    sorted_dx = sorted(chart.palaces, key=lambda p: p.dai_han_start_age)
    all_hits: list[ZiweiDinhTapHitIR] = []

    def push_dx(dt_id: str, dx: ZiweiPalaceIR, prefix_vi: str | None = None) -> None:
        meta = cat.dinh_tap.get(dt_id)
        if meta is None:
            return
        detail_str = (
            c(122, prefix_vi, meta[6])
            if prefix_vi is not None
            else c(
                119,
                dx.dai_han_start_age,
                dx.dai_han_end_age,
                dx.palace_name,
                dx.branch_vi,
                meta[6],
            )
        )
        all_hits.append(
            ZiweiDinhTapHitIR(
                id=dt_id,
                no=meta[0],
                name_vi=meta[1],
                hanzi_original=meta[2],
                classical_note=meta[3],
                status=meta[4],
                unit="DAI_HAN",
                polarity=meta[5],
                start_age=dx.dai_han_start_age,
                end_age=dx.dai_han_end_age,
                start_year=lunar_birth_year + dx.dai_han_start_age - 1,
                end_year=lunar_birth_year + dx.dai_han_end_age - 1,
                palace_branch=dx.branch_index,
                palace_branch_vi=dx.branch_vi,
                palace_name=dx.palace_name,
                detail_vi=detail_str,
                advice_vi=meta[7],
            )
        )

    if _is_weak_pal(chart, chart.menh_branch) and _is_weak_pal(chart, chart.than_branch):
        for dx in sorted_dx:
            sf = _sf_branches(dx.branch_index)
            if any(_has_loc(chart.palaces[b]) for b in sf) and any(
                _has_star(chart.palaces[b], "Thiên Mã") for b in sf
            ):
                push_dx("DT-01", dx)

    for dx in sorted_dx:
        if _count_in_pal(dx, _LUC_SAT) >= 1 and _is_han_hao(chart, dx.branch_index):
            push_dx("DT-02", dx)

    if _sits_kong(chart, "Lộc Tồn") and _sits_kong(chart, "Thiên Mã"):
        for dx in sorted_dx:
            if any(_has_star(chart.palaces[b], "Thất Sát") for b in _sf_branches(dx.branch_index)):
                push_dx("DT-03", dx)

    for dx in sorted_dx:
        if (
            dx.dai_han_start_age >= 40
            and dx.branch_index in _TU_MO
            and _is_strong_pal(chart, dx.branch_index)
        ):
            push_dx("DT-04", dx)

    for i in range(1, len(sorted_dx)):
        prev = sorted_dx[i - 1]
        cur = sorted_dx[i]
        if _is_weak_pal(chart, prev.branch_index) and _is_weak_pal(chart, cur.branch_index):
            push_dx(
                "DT-05",
                cur,
                c(
                    120,
                    prev.dai_han_start_age,
                    prev.dai_han_end_age,
                    cur.dai_han_start_age,
                    cur.dai_han_end_age,
                    cur.palace_name,
                ),
            )

    dt06 = cat.dinh_tap.get("DT-06")
    max_age = min(95, sorted_dx[-1].dai_han_end_age if sorted_dx else 90)
    if dt06 is not None:
        for age in range(1, max_age):
            g1 = _ln_grade(chart, lunar_birth_year, age)
            g2 = _ln_grade(chart, lunar_birth_year, age + 1)
            if (g1 == "CAT" and g2 == "HUNG") or (g1 == "HUNG" and g2 == "CAT"):
                y1 = lunar_birth_year + age - 1
                b2 = floor_mod(y1 - 3, 12)
                pal2 = chart.palaces[b2]
                all_hits.append(
                    ZiweiDinhTapHitIR(
                        id="DT-06",
                        no=dt06[0],
                        name_vi=dt06[1],
                        hanzi_original=dt06[2],
                        classical_note=dt06[3],
                        status=dt06[4],
                        unit="LUU_NIEN",
                        polarity="CAT" if g2 == "CAT" else "TRUNG",
                        start_age=age,
                        end_age=age + 1,
                        start_year=y1,
                        end_year=y1 + 1,
                        palace_branch=b2,
                        palace_branch_vi=pal2.branch_vi,
                        palace_name=pal2.palace_name,
                        detail_vi=c(121, y1, y1 + 1, age, age + 1, pal2.palace_name, dt06[6]),
                        advice_vi=dt06[7],
                    )
                )

    ming_weak = _is_weak_pal(chart, chart.menh_branch)
    ming_has_maj = len(chart.palaces[chart.menh_branch].major_stars) > 0
    for dx in sorted_dx:
        if not _is_han_hao(chart, dx.branch_index):
            continue
        if ming_weak:
            push_dx("DT-08", dx)
        elif ming_has_maj:
            push_dx("DT-07", dx)

    all_hits.sort(key=lambda h: (h.no, h.start_age))
    effective_year = (
        target_year
        if target_year is not None
        else (chart.luu_nien.target_year if chart.luu_nien is not None else None)
    )
    target_age = (
        effective_year - lunar_birth_year + 1 if effective_year is not None else None
    )
    active_hits = (
        [
            h
            for h in all_hits
            if (
                h.start_age <= target_age <= h.end_age
                if h.unit == "DAI_HAN"
                else target_age in (h.start_age, h.end_age)
            )
        ]
        if target_age is not None
        else []
    )

    return ZiweiDinhTapReportIR(
        target_year=effective_year,
        target_age=target_age,
        all_hits=all_hits,
        active_hits=active_hits,
    )
