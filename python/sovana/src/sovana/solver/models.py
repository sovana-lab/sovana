"""Pydantic v2 models for sovana.solver (100% Canonical JSON lockstep with sovana-solver)."""

from __future__ import annotations

from typing import Any, Literal

from pydantic import StrictFloat, StrictInt

from sovana.geo_time.models import PillarPair, SovanaModel
from sovana.kernel.models import Gender, SihuaTransform, ZiweiSilo

RuleSilo = Literal["nam-phai", "toan-thu", "bac-phai-phi-tinh", "bazi", "liuyao", "cross"]
RulePolarity = Literal["CAT", "HUNG", "TRUNG"]
ConflictKind = Literal["CROSS_SILO", "INTRA_SILO_PARACONSISTENT"]
RectificationCategory = Literal[
    "RETRODICTIVE_TIMELINE",
    "SOMATIC_MEDICAL",
    "KINSHIP_TOPOLOGY",
]
RectificationStatus = Literal["ACTIVE", "LOCKED", "INVARIANT_INTERSECTION"]
BirthTimeCertaintyMode = Literal["EXACT_TIME", "TIME_WINDOW", "UNKNOWN"]
BirthTimeWindow = Literal["SANG", "TRUA", "CHIEU", "TOI", "DEM"]
MenhBranchGroup = Literal["TU_CHINH", "TU_MO", "TU_SINH"]
ChartPredicate = dict[str, Any]


class ContextFilterEcho(SovanaModel):
    career_category: str | None = None
    setting: str | None = None


class ProvenanceNode(SovanaModel):
    node_id: str
    silo: RuleSilo
    stratum: int
    proof_depth: int
    domain: str
    polarity: RulePolarity
    claim_vi: str
    actionable_advice_vi: str | None = None
    classical_source: str
    parent_node_ids: list[str]
    matched_facts: list[str]


class ParaconsistentConflict(SovanaModel):
    conflict_id: str
    domain: str
    kind: ConflictKind
    positive_node_ids: list[str]
    negative_node_ids: list[str]
    resolution_hint_vi: str


class SolverReportIR(SovanaModel):
    schema_version: str = "1.0.0"
    total_rules_evaluated: int
    strata_evaluated: list[int]
    context_filter: ContextFilterEcho | None = None
    nodes: list[ProvenanceNode]
    conflicts: list[ParaconsistentConflict]


class RectificationOption(SovanaModel):
    id: str
    label_vi: str


class RectificationQuestion(SovanaModel):
    id: str
    category: RectificationCategory
    age_cohort: str | None = None
    min_age: int | None = None
    max_age: int | None = None
    prompt_vi: str
    options: list[RectificationOption]
    likelihood_matrix_micro: Any
    chart_predicates: dict[str, ChartPredicate] | None = None


class ChartRectificationFeatures(SovanaModel):
    shichen_branch: int
    shichen_branch_vi: str
    menh_branch: int
    than_branch: int
    than_palace_name: str
    cuc_number: int
    menh_vo_chinh_dieu: bool
    menh_parity: int
    menh_major_stars: list[str]
    palace_signature_tags: dict[str, list[str]]


class RectificationCandidate(SovanaModel):
    shichen_branch: int
    shichen_branch_vi: str
    prob_micro: int


class RectificationAnswerRecord(SovanaModel):
    question_id: str
    option_id: str
    entropy_before_millibits: int
    entropy_after_millibits: int


class RectificationState(SovanaModel):
    schema_version: str = "1.0.0"
    status: RectificationStatus
    candidates: list[RectificationCandidate]
    entropy_millibits: int
    asked_question_ids: list[str]
    answers: list[RectificationAnswerRecord]
    max_questions: int
    user_age: StrictInt | StrictFloat | None = None
    locked_shichen_branch: int | None = None
    top1_prob_micro: int
    top2_prob_micro: int


class QuestionSelectionResult(SovanaModel):
    question: RectificationQuestion
    question_id: str
    current_entropy_millibits: int
    expected_posterior_entropy_millibits: int
    expected_info_gain_millibits: int


class InvariantBaziPillars(SovanaModel):
    year_pillar: PillarPair
    month_pillar: PillarPair
    day_pillar: PillarPair


class InvariantIntersectionReport(SovanaModel):
    schema_version: str = "1.0.0"
    mode: Literal["INVARIANT_INTERSECTION"] = "INVARIANT_INTERSECTION"
    surviving_candidate_count: int
    surviving_branches: list[int]
    invariant_nodes: list[ProvenanceNode]
    invariant_claims_vi: list[str]
    invariant_bazi_pillars: InvariantBaziPillars


class RectificationSession(SovanaModel):
    state: RectificationState
    compiled_bank: list[RectificationQuestion]
    chart_features: list[ChartRectificationFeatures]


ExpertScoreTierVi = Literal["Đại Cát", "Thuận Lợi", "Trung Hòa", "Cần Lưu Tâm", "Báo Động"]


class ExpertPalaceScore(SovanaModel):
    branch_index: int
    branch_vi: str
    palace_name: str
    score: int
    tier_vi: ExpertScoreTierVi
    annual_year: int | None = None
    annual_delta: int = 0
    annual_score: int = 0
    is_vo_chinh_dieu: bool
    effective_major_stars: list[str]
    cat_stars: list[str]
    sat_stars: list[str]
    external_supports: list[str]
    external_pressures: list[str]
    tuan_triet_flags: list[str]
    summary_vi: str


HopBanMode = Literal["HON_NHAN", "HOP_TAC", "CHA_ME_CON_CAI"]
HopBanBondType = Literal[
    "SONG_LOC_GIAO_DUYEN",
    "KHOA_LOC_TUONG_TRO",
    "QUYEN_LOC_BO_KHUYET",
    "NGHICH_DUYEN_CAN_TU",
    "BINH_HOA_DONG_HANH",
]
HopBanArchetypeId = Literal[
    "TU_PHU_VU_TUONG",
    "CO_NGUYET_DONG_LUONG",
    "SAT_PHA_THAM",
    "CU_NHAT",
    "HON_HOP",
]
HopBanPillarId = Literal[
    "cot_cach_menh_phuc",
    "doi_chieu_cung_chuyen_trach",
    "phi_hoa_tuong_tac_cheo",
    "bo_khuyet_bat_tu_ngu_hanh",
    "dong_pha_dai_han_luu_nien",
]
HopBanFlightDirection = Literal["A_TO_B", "B_TO_A"]
HopBanFlightImpact = Literal["CAT", "TRUNG", "CANH_BAO"]
HopBanStarRating = Literal[1, 2, 3, 4, 5]


class HopBanCrossPhiHoaFlightIR(SovanaModel):
    direction: HopBanFlightDirection
    from_person_label: str
    to_person_label: str
    stem_index: int
    stem_vi: str
    transform: SihuaTransform
    star_name: str
    target_branch_index: int
    target_branch_vi: str
    target_palace_name: str
    impact: HopBanFlightImpact
    note_vi: str


class HopBanPillarScoreIR(SovanaModel):
    id: HopBanPillarId
    title_vi: str
    score: int
    max_score: int
    verdict_vi: str
    highlights_vi: list[str]
    cautions_vi: list[str]


class HopBanModeEvaluationIR(SovanaModel):
    mode: HopBanMode
    mode_label_vi: str
    total_score: int
    star_rating: HopBanStarRating
    rating_label_vi: str
    bond_type: HopBanBondType
    bond_type_label_vi: str
    headline_vi: str
    pillars: list[HopBanPillarScoreIR]
    strengths_vi: list[str]
    friction_points_vi: list[str]
    actionable_advice_vi: list[str]
    best_timing_hint_vi: str


class HopBanPersonSummaryIR(SovanaModel):
    label: str
    gender: Gender
    lunar_year_can_chi_vi: str
    cuc_name_vi: str
    nap_am_vi: str
    archetype_id: HopBanArchetypeId
    archetype_label_vi: str
    menh_branch_vi: str
    menh_major_stars: list[str]
    phu_the_major_stars: list[str]
    phuc_duc_major_stars: list[str]
    quan_loc_major_stars: list[str]
    tai_bach_major_stars: list[str]
    phu_mau_major_stars: list[str]
    tu_tuc_major_stars: list[str]
    day_master_vi: str
    day_master_element_vi: str
    dung_than_element_vi: str
    hy_than_element_vi: str
    active_dai_han_range: str
    active_dai_han_palace_name: str


class HopBanReportIR(SovanaModel):
    schema_version: str = "1.0.0"
    silo: ZiweiSilo
    target_year: int
    person_a: HopBanPersonSummaryIR
    person_b: HopBanPersonSummaryIR
    cross_phi_hoa_flights: list[HopBanCrossPhiHoaFlightIR]
    hon_nhan: HopBanModeEvaluationIR
    hop_tac: HopBanModeEvaluationIR
    cha_me_con_cai: HopBanModeEvaluationIR


