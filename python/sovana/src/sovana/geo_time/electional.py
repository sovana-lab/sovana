"""Deterministic Trạch Nhật (Electional Astrology) engine — bit-exact mirror of electional.ts."""

from __future__ import annotations

import math
import re
from typing import Any, Literal, cast

from sovana.geo_time.canonical import sha256_canonical
from sovana.geo_time.data import load_electional_axiom, load_ephemeris
from sovana.geo_time.ephemeris import (
    BRANCHES_VI,
    MS_PER_DAY,
    STEMS_VI,
    civil_from_epoch_day,
    epoch_day_from_civil,
    find_solar_term_at,
    floor_mod,
    format_iso_date,
    is_valid_civil_date,
    js_round,
)
from sovana.geo_time.geo import resolve_location
from sovana.geo_time.lunar import compute_sexagenary_pillars, solar_to_lunar
from sovana.geo_time.models import (
    CalendarMode,
    ElectionalActivity,
    ElectionalDayResult,
    ElectionalHourSlot,
    ElectionalLunarDate,
    ElectionalPersonalProfile,
    ElectionalRating,
    ElectionalTierVi,
    ElectionalTrucInfo,
    ElectionalTu28Info,
    EphemerisTable,
    FindAuspiciousDatesResult,
    ResolvedLocation,
)
from sovana.geo_time.tz import resolve_historical_timezone

ELECTIONAL_MAX_RANGE_DAYS = 93

_ISO_DATE_RE = re.compile(r"\A([0-9]{4})-([0-9]{2})-([0-9]{2})\Z")


def _has_control_char(text: str) -> bool:
    return any(ord(ch) < 32 or ord(ch) == 127 for ch in text)


def _check_int_range(val: Any, name: str, min_val: int, max_val: int) -> int:
    if isinstance(val, bool) or not isinstance(val, int) or val < min_val or val > max_val:
        raise ValueError(
            f"Field '{name}' must be an integer in [{min_val}, {max_val}], got {val!r}"
        )
    return val


def _parse_civil_date(
    date_str: str,
    field_name: str,
) -> tuple[int, int, int, int, str]:
    if not isinstance(date_str, str):
        raise ValueError(f"Field '{field_name}' must be a YYYY-MM-DD date string")
    m = _ISO_DATE_RE.match(date_str)
    if m is None:
        raise ValueError(f"Field '{field_name}' must match YYYY-MM-DD, got '{date_str}'")
    year = int(m.group(1))
    month = int(m.group(2))
    day = int(m.group(3))
    if not is_valid_civil_date(year, month, day):
        raise ValueError(f"Invalid Gregorian civil date for '{field_name}': '{date_str}'")
    if year < 1900 or year > 2100:
        raise ValueError(f"Date '{date_str}' outside ephemeris range [1900-01-01..2100-12-31]")
    ep = epoch_day_from_civil(year, month, day)
    return year, month, day, ep, format_iso_date(year, month, day)


def normalize_electional_activity(
    raw: str | None,
    spec: dict[str, Any] | None = None,
) -> ElectionalActivity:
    if spec is None:
        spec = load_electional_axiom()
    if raw is None:
        return "tong-quat"
    if not isinstance(raw, str):
        raise ValueError("Electional activity must be a string")
    if _has_control_char(raw):
        raise ValueError("Electional activity contains forbidden control characters")
    key = raw.strip().lower()
    if not key:
        raise ValueError("Electional activity cannot be empty")
    activities: dict[str, Any] = spec["activities"]
    if key in activities:
        return cast(ElectionalActivity, key)
    aliases: dict[str, str] = spec["activityAliases"]
    aliased = aliases.get(key)
    if aliased is not None and aliased in activities:
        return cast(ElectionalActivity, aliased)
    raise ValueError(f"Unknown electional activity: '{raw}'")


def _validate_calendar_mode(mode: str | None) -> CalendarMode:
    m = "VN_HISTORICAL" if mode is None else mode
    if m not in ("VN_HISTORICAL", "VN_UTC7", "CN_UTC8"):
        raise ValueError(f"Invalid calendarMode: '{m}'")
    return cast(CalendarMode, m)


def _validate_location_query(loc: Any) -> str | dict[str, Any]:
    if isinstance(loc, str):
        if _has_control_char(loc):
            raise ValueError("Field 'location' contains forbidden control characters")
        if not loc.strip():
            raise ValueError("Field 'location' cannot be empty")
        return loc
    if not isinstance(loc, dict):
        raise ValueError("Field 'location' must be a string or dict")
    if "code" in loc:
        if not isinstance(loc["code"], str):
            raise ValueError("Field 'location.code' must be a string")
        if _has_control_char(loc["code"]):
            raise ValueError("Field 'location.code' contains forbidden control characters")
    if "name" in loc:
        if not isinstance(loc["name"], str):
            raise ValueError("Field 'location.name' must be a string")
        if _has_control_char(loc["name"]):
            raise ValueError("Field 'location.name' contains forbidden control characters")
    if "lat" in loc or "lon" in loc:
        lat = loc.get("lat")
        lon = loc.get("lon")
        if (
            isinstance(lat, bool)
            or not isinstance(lat, (int, float))
            or not math.isfinite(lat)
            or lat < -90.0
            or lat > 90.0
            or isinstance(lon, bool)
            or not isinstance(lon, (int, float))
            or not math.isfinite(lon)
            or lon < -180.0
            or lon > 180.0
        ):
            raise ValueError(
                "Field 'location' coordinates must be finite WGS-84 numbers "
                "(lat in [-90, 90], lon in [-180, 180])"
            )
    return loc


def _coerce_personal(
    personal: ElectionalPersonalProfile | dict[str, Any] | None,
) -> ElectionalPersonalProfile | None:
    if personal is None:
        return None
    if isinstance(personal, dict):
        p = ElectionalPersonalProfile.model_validate(personal)
    elif isinstance(personal, ElectionalPersonalProfile):
        p = personal
    else:
        raise ValueError("Field 'personal' must be ElectionalPersonalProfile or dict")
    _check_int_range(p.natal_year_stem_index, "personal.natalYearStemIndex", 0, 9)
    _check_int_range(p.natal_year_branch_index, "personal.natalYearBranchIndex", 0, 11)
    if p.natal_day_stem_index is not None:
        _check_int_range(p.natal_day_stem_index, "personal.natalDayStemIndex", 0, 9)
    if p.natal_day_branch_index is not None:
        _check_int_range(p.natal_day_branch_index, "personal.natalDayBranchIndex", 0, 11)
    if p.menh_branch_index is not None:
        _check_int_range(p.menh_branch_index, "personal.menhBranchIndex", 0, 11)
    if p.dung_than_element_vi is not None and _has_control_char(p.dung_than_element_vi):
        raise ValueError("Field 'personal.dungThanElementVi' contains forbidden control characters")
    if p.hy_than_element_vi is not None and _has_control_char(p.hy_than_element_vi):
        raise ValueError("Field 'personal.hyThanElementVi' contains forbidden control characters")
    if p.ky_than_elements_vi is not None:
        for el in p.ky_than_elements_vi:
            if _has_control_char(el):
                raise ValueError(
                    "Field 'personal.kyThanElementsVi' contains forbidden control characters"
                )
    return p


def _tier_from_score(score: int) -> ElectionalTierVi:
    if score >= 80:
        return "Đại Cát"
    if score >= 65:
        return "Thuận Lợi"
    if score >= 48:
        return "Trung Hòa"
    if score >= 32:
        return "Cần Lưu Tâm"
    return "Đại Kỵ"


def _eval_day_internal(
    eph: EphemerisTable,
    spec: dict[str, Any],
    loc: ResolvedLocation,
    year: int,
    month: int,
    day: int,
    epoch_day: int,
    activity: ElectionalActivity,
    calendar_mode: CalendarMode,
    personal: ElectionalPersonalProfile | None,
) -> ElectionalDayResult:
    effective_cal: CalendarMode
    if calendar_mode == "VN_UTC7":
        offset_seconds = 25_200
        effective_cal = "VN_UTC7"
    elif calendar_mode == "CN_UTC8":
        offset_seconds = 28_800
        effective_cal = "CN_UTC8"
    else:
        tz = resolve_historical_timezone(
            year=year,
            month=month,
            day=day,
            hour=12,
            minute=0,
            second=0,
            lat=loc.lat,
            lon=loc.lon,
            tz_zone=loc.tz_zone,
        )
        offset_seconds = tz.utc_offset_seconds
        if tz.decision121_cp_lunar:
            effective_cal = "VN_UTC7"
        elif offset_seconds == 28_800:
            effective_cal = "CN_UTC8"
        else:
            effective_cal = "VN_UTC7"

    instant_unix_ms = epoch_day * MS_PER_DAY + 43_200_000 - offset_seconds * 1000
    lunar = solar_to_lunar(eph, epoch_day, effective_cal, "keep")
    solar_term = find_solar_term_at(eph, instant_unix_ms)
    pillars = compute_sexagenary_pillars(
        eph=eph,
        instant_unix_ms=instant_unix_ms,
        lunar_year=lunar.lunar_year,
        true_solar_epoch_day=epoch_day,
        shichen_branch=6,
        is_late_zi=False,
        late_zi_policy="next-day",
    )

    jdn = epoch_day + 2_440_588
    day_stem = pillars.day_pillar.stem_index
    day_branch = pillars.day_pillar.branch_index
    day_branch_vi = BRANCHES_VI[day_branch]
    can_chi_day = pillars.day_pillar.label_vi
    bazi_month_branch = pillars.bazi_month_pillar.branch_index

    truc_index = floor_mod(day_branch - bazi_month_branch, 12)
    truc = spec["truc12"][truc_index]
    tu28_index = floor_mod(jdn + 11, 28)
    tu = spec["tu28"][tu28_index]

    thanh_long_day_start = floor_mod((bazi_month_branch % 6) * 2 + 8, 12)
    god_index = floor_mod(day_branch - thanh_long_day_start, 12)
    spirit = spec["hoangDaoSpirits12"][god_index]
    hoang_dao_day: bool = spirit["isHoangDao"]

    thanh_long_hour_start = floor_mod((day_branch % 6) * 2 + 8, 12)
    first_hour_stem = (day_stem % 5) * 2
    hoang_dao_hours: list[ElectionalHourSlot] = []
    for h in range(12):
        h_god_idx = floor_mod(h - thanh_long_hour_start, 12)
        h_spirit = spec["hoangDaoSpirits12"][h_god_idx]
        if not h_spirit["isHoangDao"]:
            continue
        h_stem = (first_hour_stem + h) % 10
        is_personal_clash = personal is not None and (
            floor_mod(h - personal.natal_year_branch_index, 12) == 6
            or (
                personal.natal_day_branch_index is not None
                and floor_mod(h - personal.natal_day_branch_index, 12) == 6
            )
        )
        hoang_dao_hours.append(
            ElectionalHourSlot(
                branch_index=h,
                branch_vi=BRANCHES_VI[h],
                can_chi_vi=f"{STEMS_VI[h_stem]} {BRANCHES_VI[h]}",
                time_range=spec["shichenTimeRanges"][h],
                god_vi=h_spirit["nameVi"],
                is_personal_clash=is_personal_clash,
            )
        )

    act_spec = spec["activities"][activity]
    act_label: str = act_spec["labelVi"]
    score: float = float(spec["baseScore"])
    taboos: list[str] = []
    clash_reasons: list[str] = []
    auspicious_reasons: list[str] = []

    score += float(truc["baseScoreDelta"])
    if activity in truc["suitableActivities"]:
        score += 5
        auspicious_reasons.append(f"Trực {truc['nameVi']} hợp {act_label}")
    elif activity in truc["avoidActivities"]:
        score -= 6
        clash_reasons.append(f"Trực {truc['nameVi']} bất lợi cho {act_label}")
    elif truc["rating"] == "CAT":
        auspicious_reasons.append(f"Trực {truc['nameVi']} thuộc cát trực")
    if truc_index == 6:
        taboos.append("Nguyệt Phá")
        clash_reasons.append("Nguyệt Phá (Trực Phá): Nhật chi xung Nguyệt lệnh")

    score += float(tu["baseScoreDelta"])
    if activity in tu["suitableActivities"]:
        score += 3
        auspicious_reasons.append(f"Sao {tu['fullNameVi']} cát lợi cho {act_label}")
    elif activity in tu["avoidActivities"]:
        score -= 4
        clash_reasons.append(f"Sao {tu['fullNameVi']} kỵ {act_label}")
    elif tu["rating"] == "CAT":
        auspicious_reasons.append(f"Sao {tu['fullNameVi']} thuộc cát tú")
    elif tu["rating"] == "HUNG":
        clash_reasons.append(f"Sao {tu['fullNameVi']} thuộc hung tú")

    score += float(spirit["baseScoreDelta"])
    if hoang_dao_day:
        auspicious_reasons.append(f"Ngày Hoàng Đạo ({spirit['nameVi']})")
    else:
        clash_reasons.append(f"Ngày Hắc Đạo ({spirit['nameVi']})")

    scale = float(act_spec["tabooPenaltyScale"])
    tr = spec["tabooRules"]
    if lunar.lunar_day in tr["nguyetKyDays"]:
        score -= 10 * scale
        taboos.append("Nguyệt Kỵ")
        clash_reasons.append(f"Phạm ngày Nguyệt Kỵ (ngày {lunar.lunar_day} âm lịch)")
    if lunar.lunar_day in tr["tamNuongDays"]:
        score -= 10 * scale
        taboos.append("Tam Nương")
        clash_reasons.append(f"Phạm ngày Tam Nương (ngày {lunar.lunar_day} âm lịch)")
    if tr["satChuByLunarMonth"][lunar.lunar_month - 1] == day_branch:
        score -= 14 * scale
        taboos.append("Sát Chủ")
        clash_reasons.append(
            f"Phạm ngày Sát Chủ (tháng {lunar.lunar_month} âm lịch, chi {day_branch_vi})"
        )
    if tr["thoTuByLunarMonth"][lunar.lunar_month - 1] == day_branch:
        score -= 12 * scale
        taboos.append("Thọ Tử")
        clash_reasons.append(
            f"Phạm ngày Thọ Tử (tháng {lunar.lunar_month} âm lịch, chi {day_branch_vi})"
        )
    if any(
        pair[0] == lunar.lunar_month and pair[1] == lunar.lunar_day
        for pair in tr["duongCongKyPairs"]
    ):
        score -= 12 * scale
        taboos.append("Dương Công Kỵ Nhật")
        clash_reasons.append(
            f"Phạm Dương Công Kỵ Nhật ({lunar.lunar_day}/{lunar.lunar_month} âm lịch)"
        )

    if personal is not None:
        day_stem_el: str = spec["stemElementsVi"][day_stem]
        day_branch_el: str = spec["branchElementsVi"][day_branch]
        n_year_branch = personal.natal_year_branch_index
        n_year_branch_vi = BRANCHES_VI[n_year_branch]

        if floor_mod(day_branch - n_year_branch, 12) == 6:
            score -= 26
            clash_reasons.append(
                f"Xung Thái Tuế bản mệnh (ngày {day_branch_vi} lục xung tuổi {n_year_branch_vi})"
            )

        if personal.natal_day_branch_index is not None:
            n_day_branch = personal.natal_day_branch_index
            n_day_branch_vi = BRANCHES_VI[n_day_branch]
            if floor_mod(day_branch - n_day_branch, 12) == 6:
                has_stem_clash = (
                    personal.natal_day_stem_index is not None
                    and spec["elementControls"].get(day_stem_el)
                    == spec["stemElementsVi"][personal.natal_day_stem_index]
                    and (day_stem % 2 == personal.natal_day_stem_index % 2)
                )
                if has_stem_clash and personal.natal_day_stem_index is not None:
                    score -= 28
                    clash_reasons.append(
                        f"Thiên Khắc Địa Xung Nhật Trụ ({can_chi_day} khắc xung "
                        f"{STEMS_VI[personal.natal_day_stem_index]} {n_day_branch_vi})"
                    )
                else:
                    score -= 20
                    clash_reasons.append(
                        f"Xung Nhật Chi bản mệnh (ngày {day_branch_vi} "
                        f"lục xung chi ngày {n_day_branch_vi})"
                    )

        if (
            personal.menh_branch_index is not None
            and personal.menh_branch_index != n_year_branch
            and personal.menh_branch_index != personal.natal_day_branch_index
            and floor_mod(day_branch - personal.menh_branch_index, 12) == 6
        ):
            score -= 10
            clash_reasons.append(
                f"Xung cung Mệnh Tử Vi (ngày {day_branch_vi} "
                f"xung cung Mệnh {BRANCHES_VI[personal.menh_branch_index]})"
            )

        if personal.ky_than_elements_vi and (
            day_stem_el in personal.ky_than_elements_vi
            or day_branch_el in personal.ky_than_elements_vi
        ):
            score -= 10
            clash_reasons.append(
                f"Ngũ hành ngày ({day_stem_el}/{day_branch_el}) chạm Kỵ Thần bản mệnh"
            )

        if personal.dung_than_element_vi and (
            day_stem_el == personal.dung_than_element_vi
            or day_branch_el == personal.dung_than_element_vi
        ):
            score += 12
            auspicious_reasons.append(
                f"Đắc Dụng Thần Bát Tự (ngũ hành {personal.dung_than_element_vi})"
            )
        elif personal.hy_than_element_vi and (
            day_stem_el == personal.hy_than_element_vi
            or day_branch_el == personal.hy_than_element_vi
        ):
            score += 7
            auspicious_reasons.append(
                f"Hợp Hỷ Thần Bát Tự (ngũ hành {personal.hy_than_element_vi})"
            )

        ref_branch = (
            personal.natal_day_branch_index
            if personal.natal_day_branch_index is not None
            else n_year_branch
        )
        ref_label = "Nhật Chi" if personal.natal_day_branch_index is not None else "Thái Tuế"
        ref_branch_vi = BRANCHES_VI[ref_branch]
        if spec["lucHopPartner"][day_branch] == ref_branch:
            score += 8
            auspicious_reasons.append(f"Lục Hợp {ref_label} ({day_branch_vi} – {ref_branch_vi})")
        elif (
            day_branch != ref_branch
            and spec["tamHopGroup"][day_branch] == spec["tamHopGroup"][ref_branch]
        ):
            score += 6
            auspicious_reasons.append(f"Tam Hợp {ref_label} ({day_branch_vi} – {ref_branch_vi})")
        if (
            personal.natal_day_branch_index is not None
            and personal.natal_day_branch_index != n_year_branch
            and spec["lucHopPartner"][day_branch] == n_year_branch
        ):
            score += 5
            auspicious_reasons.append(f"Lục Hợp Thái Tuế ({day_branch_vi} – {n_year_branch_vi})")

        ref_stem = (
            personal.natal_day_stem_index
            if personal.natal_day_stem_index is not None
            else personal.natal_year_stem_index
        )
        if day_branch in spec["thienAtQuyNhanByStem"][ref_stem]:
            score += 6
            auspicious_reasons.append(f"Đắc Thiên Ất Quý Nhân ({day_branch_vi})")
        if spec["locThanByStem"][ref_stem] == day_branch:
            score += 5
            auspicious_reasons.append(f"Đắc Lộc Thần ({day_branch_vi})")

    final_score = max(0, min(100, js_round(score)))
    leap_tag = " (Nhuận)" if lunar.is_leap_month else ""
    lunar_label = f"{lunar.lunar_day:02d}/{lunar.lunar_month:02d}{leap_tag}/{lunar.lunar_year} ÂL"

    return ElectionalDayResult(
        date=format_iso_date(year, month, day),
        epoch_day=epoch_day,
        jdn=jdn,
        lunar_date=ElectionalLunarDate(
            year=lunar.lunar_year,
            month=lunar.lunar_month,
            day=lunar.lunar_day,
            is_leap_month=lunar.is_leap_month,
            label_vi=lunar_label,
        ),
        solar_term_vi=solar_term.term_name_vi,
        can_chi_year=pillars.bazi_year_pillar.label_vi,
        can_chi_month=pillars.bazi_month_pillar.label_vi,
        can_chi_day=can_chi_day,
        day_stem_index=day_stem,
        day_branch_index=day_branch,
        bazi_month_branch_index=bazi_month_branch,
        truc12=ElectionalTrucInfo(
            index=int(truc["index"]),
            id=str(truc["id"]),
            name_vi=str(truc["nameVi"]),
            han_zi=str(truc["hanZi"]),
            rating=cast(ElectionalRating, truc["rating"]),
            is_nguyet_pha=truc_index == 6,
            summary_vi=str(truc["summaryVi"]),
        ),
        tu28=ElectionalTu28Info(
            index=int(tu["index"]),
            name_vi=str(tu["nameVi"]),
            han_zi=str(tu["hanZi"]),
            full_name_vi=str(tu["fullNameVi"]),
            element_vi=str(tu["elementVi"]),
            quadrant_vi=str(tu["quadrantVi"]),
            rating=cast(ElectionalRating, tu["rating"]),
            summary_vi=str(tu["summaryVi"]),
        ),
        hoang_dao_day=hoang_dao_day,
        hoang_dao_god_index=god_index,
        hoang_dao_god_vi=str(spirit["nameVi"]),
        hoang_dao_hours=hoang_dao_hours,
        taboos=list(dict.fromkeys(taboos)),
        score=final_score,
        tier_vi=_tier_from_score(final_score),
        clash_reasons=list(dict.fromkeys(clash_reasons)),
        auspicious_reasons=list(dict.fromkeys(auspicious_reasons)),
    )


def evaluate_electional_day(
    date: str,
    activity: str | None = None,
    location: str | dict[str, Any] = "Hà Nội",
    calendar_mode: CalendarMode = "VN_HISTORICAL",
    personal: ElectionalPersonalProfile | dict[str, Any] | None = None,
) -> ElectionalDayResult:
    eph = load_ephemeris()
    spec = load_electional_axiom()
    year, month, day, ep, _iso = _parse_civil_date(date, "date")
    norm_activity = normalize_electional_activity(activity, spec)
    norm_cal = _validate_calendar_mode(calendar_mode)
    norm_personal = _coerce_personal(personal)
    loc = resolve_location(_validate_location_query(location))
    return _eval_day_internal(
        eph,
        spec,
        loc,
        year,
        month,
        day,
        ep,
        norm_activity,
        norm_cal,
        norm_personal,
    )


def find_auspicious_dates(
    start_date: str,
    end_date: str | None = None,
    activity: str | None = None,
    location: str | dict[str, Any] = "Hà Nội",
    calendar_mode: CalendarMode = "VN_HISTORICAL",
    top_n: int = 5,
    personal: ElectionalPersonalProfile | dict[str, Any] | None = None,
) -> FindAuspiciousDatesResult:
    eph = load_ephemeris()
    spec = load_electional_axiom()
    _sy, _sm, _sd, start_ep, start_iso = _parse_civil_date(start_date, "startDate")
    if end_date is not None:
        _ey, _em, _ed, end_ep, end_iso = _parse_civil_date(end_date, "endDate")
    else:
        end_ep = start_ep
        end_iso = start_iso

    if end_ep < start_ep:
        raise ValueError(
            f"endDate ('{end_iso}') must be on or after startDate ('{start_iso}')"
        )
    max_span = int(spec.get("maxRangeDays", ELECTIONAL_MAX_RANGE_DAYS))
    total_days = end_ep - start_ep + 1
    if total_days > max_span:
        raise ValueError(
            f"Date range spans {total_days} days, exceeding maximum allowed {max_span} days"
        )

    norm_activity = normalize_electional_activity(activity, spec)
    norm_cal = _validate_calendar_mode(calendar_mode)
    _check_int_range(top_n, "topN", 1, max_span)
    norm_personal = _coerce_personal(personal)
    loc = resolve_location(_validate_location_query(location))

    days: list[ElectionalDayResult] = []
    for ep in range(start_ep, end_ep + 1):
        y, m, d = civil_from_epoch_day(ep)
        days.append(
            _eval_day_internal(
                eph,
                spec,
                loc,
                y,
                m,
                d,
                ep,
                norm_activity,
                norm_cal,
                norm_personal,
            )
        )

    top_days = sorted(days, key=lambda item: (-item.score, item.date))[:top_n]
    payload: dict[str, Any] = {
        "basis": spec["basis"],
        "calendarMode": norm_cal,
        "location": loc.canonical_name,
        "startDate": start_iso,
        "endDate": end_iso,
        "activity": norm_activity,
        "personalized": norm_personal is not None,
        "totalDaysEvaluated": len(days),
        "days": days,
        "topDays": top_days,
    }
    return FindAuspiciousDatesResult(
        sha256=sha256_canonical(payload),
        basis=cast(Literal["SOLAR_TERM_MONTH"], spec["basis"]),
        calendar_mode=norm_cal,
        location=loc.canonical_name,
        start_date=start_iso,
        end_date=end_iso,
        activity=norm_activity,
        personalized=norm_personal is not None,
        total_days_evaluated=len(days),
        days=days,
        top_days=top_days,
    )
