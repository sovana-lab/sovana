"""Maximum-Information-Gain (Shannon Entropy) Anti-Barnum Bayesian Rectification."""

from __future__ import annotations

import math
from collections.abc import Mapping, Sequence
from typing import Any, cast

from sovana.geo_time.ephemeris import BRANCHES_VI, floor_mod, js_round
from sovana.geo_time.models import PillarPair, SovanaModel
from sovana.solver.models import (
    InvariantBaziPillars,
    InvariantIntersectionReport,
    ProvenanceNode,
    QuestionSelectionResult,
    RectificationAnswerRecord,
    RectificationCandidate,
    RectificationCategory,
    RectificationOption,
    RectificationQuestion,
    RectificationState,
    RectificationStatus,
    SolverReportIR,
)

MICRO_SCALE = 1_000_000
SURVIVING_THRESHOLD_MICRO = 50_000
LOCK_PROB_THRESHOLD_MICRO = 800_000
LOCK_RATIO_MULTIPLIER = 3

ALLOWED_CATEGORIES: frozenset[str] = frozenset(
    {
        "RETRODICTIVE_TIMELINE",
        "SOMATIC_MEDICAL",
        "KINSHIP_TOPOLOGY",
    }
)


def normalize_micro_probs(weights: Sequence[int]) -> list[int]:
    """Exact zero-float Largest Remainder normalization in arbitrary-precision int."""
    n = len(weights)
    if n == 0:
        raise ValueError("Cannot normalize empty probability weight vector")

    clean_weights = [max(0, int(w)) for w in weights]
    total = sum(clean_weights)
    effective_weights = [1] * n if total == 0 else clean_weights
    effective_sum = n if total == 0 else total

    quotients: list[int] = [0] * n
    remainders: list[tuple[int, int]] = []
    q_sum = 0

    for i, w in enumerate(effective_weights):
        scaled = w * MICRO_SCALE
        q = scaled // effective_sum
        r = scaled % effective_sum
        quotients[i] = q
        q_sum += q
        remainders.append((r, i))

    deficit = MICRO_SCALE - q_sum
    remainders.sort(key=lambda item: (-item[0], item[1]))
    for k in range(deficit):
        idx = remainders[k][1]
        quotients[idx] += 1

    return quotients


def _entropy_bits_float(probs_micro: Sequence[int]) -> float:
    h = 0.0
    for p in probs_micro:
        if p > 0:
            ratio = p / MICRO_SCALE
            h -= ratio * math.log2(ratio)
    return 0.0 if h < 0.0 else h


def compute_entropy_millibits(probs_micro: Sequence[int]) -> int:
    return js_round(_entropy_bits_float(probs_micro) * 1000.0)


PUBLIC_RECTIFICATION_QUESTIONS: tuple[RectificationQuestion, ...] = (
    RectificationQuestion(
        id="Q-01",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Giai đoạn sơ sinh và thiếu thời, nhịp thức–ngủ tự nhiên và "
            "thân nhiệt tay chân của bạn nghiêng rõ về nhóm nào?"
        ),
        options=[
            RectificationOption(
                id="OPT_DAWN_MORN",
                label_vi=(
                    "Dậy rất sớm từ bình minh, người ấm nhanh vào buổi sáng "
                    "(nhóm Dần–Mão–Thìn–Tỵ)"
                ),
            ),
            RectificationOption(
                id="OPT_NOON_DUSK",
                label_vi=(
                    "Tỉnh táo mạnh từ trưa đến chiều muộn, dễ nóng vùng mặt/ngực "
                    "(nhóm Ngọ–Mùi–Thân–Dậu)"
                ),
            ),
            RectificationOption(
                id="OPT_NIGHT_LATE",
                label_vi=(
                    "Tỉnh về đêm khuya, bàn tay bàn chân dễ lạnh khi trời trở gió "
                    "(nhóm Tuất–Hợi–Tý–Sửu)"
                ),
            ),
            RectificationOption(
                id="OPT_NA",
                label_vi="Không rõ / Không có xu hướng lệch biệt",
            ),
        ],
        likelihood_matrix_micro={
            "OPT_DAWN_MORN": [
                60000, 60000, 780000, 780000, 780000, 780000,
                60000, 60000, 60000, 60000, 60000, 60000,
            ],
            "OPT_NOON_DUSK": [
                60000, 60000, 60000, 60000, 60000, 60000,
                780000, 780000, 780000, 780000, 60000, 60000,
            ],
            "OPT_NIGHT_LATE": [
                780000, 780000, 60000, 60000, 60000, 60000,
                60000, 60000, 60000, 60000, 780000, 780000,
            ],
            "OPT_NA": [
                100000, 100000, 100000, 100000, 100000, 100000,
                100000, 100000, 100000, 100000, 100000, 100000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-02",
        category="KINSHIP_TOPOLOGY",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Đặc điểm xoáy tóc đỉnh đầu kết hợp vị thế sinh nở thực tế "
            "trong anh chị em ruột khớp nhất với mẫu nào?"
        ),
        options=[
            RectificationOption(
                id="OPT_THUY_CUC",
                label_vi=(
                    "Một xoáy chính giữa đỉnh, hợp nhóm con đầu hoặc tự lập sớm "
                    "(Thân–Tý–Thìn)"
                ),
            ),
            RectificationOption(
                id="OPT_KIM_CUC",
                label_vi=(
                    "Xoáy hơi lệch phải hoặc tóc cứng dày, anh chị em cách tuổi rõ "
                    "(Tỵ–Dậu–Sửu)"
                ),
            ),
            RectificationOption(
                id="OPT_HOA_CUC",
                label_vi=(
                    "Xoáy lệch trái hoặc hai xoáy, vai trưởng/đứng mũi chịu sào "
                    "trong nhà (Dần–Ngọ–Tuất)"
                ),
            ),
            RectificationOption(
                id="OPT_MOC_CUC",
                label_vi=(
                    "Tóc mềm xoáy thuận dịu, nhà đông anh em hoặc có anh chị em "
                    "kết nghĩa sát cánh (Hợi–Mão–Mùi)"
                ),
            ),
            RectificationOption(
                id="OPT_NA",
                label_vi="Không rõ / Chưa từng đối chiếu",
            ),
        ],
        likelihood_matrix_micro={
            "OPT_THUY_CUC": [
                790000, 40000, 40000, 40000, 790000, 40000,
                40000, 40000, 790000, 40000, 40000, 40000,
            ],
            "OPT_KIM_CUC": [
                40000, 790000, 40000, 40000, 40000, 790000,
                40000, 40000, 40000, 790000, 40000, 40000,
            ],
            "OPT_HOA_CUC": [
                40000, 40000, 790000, 40000, 40000, 40000,
                790000, 40000, 40000, 40000, 790000, 40000,
            ],
            "OPT_MOC_CUC": [
                40000, 40000, 40000, 790000, 40000, 40000,
                40000, 790000, 40000, 40000, 40000, 790000,
            ],
            "OPT_NA": [
                90000, 90000, 90000, 90000, 90000, 90000,
                90000, 90000, 90000, 90000, 90000, 90000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-03",
        category="RETRODICTIVE_TIMELINE",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Hoàn cảnh chuyển dịch nơi ở của gia đình trong 6 năm đầu đời "
            "hoặc dấu mốc xuất ngoại/đi xa lập nghiệp diễn ra như thế nào?"
        ),
        options=[
            RectificationOption(
                id="OPT_TU_CHINH",
                label_vi=(
                    "Gia đình ổn định tại một nơi suốt tuổi nhỏ, biến cố đổi hướng "
                    "đến đột ngột thành bước ngoặt rõ (Tý–Ngọ–Mão–Dậu)"
                ),
            ),
            RectificationOption(
                id="OPT_TU_MO",
                label_vi=(
                    "Gắn bó sâu với đất tổ/nhà cũ, tích lũy chậm chắc và ít dời đổi "
                    "chỗ ở liên tục (Sửu–Thìn–Mùi–Tuất)"
                ),
            ),
            RectificationOption(
                id="OPT_TU_SINH",
                label_vi=(
                    "Gia đình từng dời nhà/công tác hoặc bản thân sớm đi xa quê "
                    "học tập/lập nghiệp (Dần–Tỵ–Thân–Hợi)"
                ),
            ),
            RectificationOption(
                id="OPT_NA",
                label_vi="Không rõ / Thông tin trung tính",
            ),
        ],
        likelihood_matrix_micro={
            "OPT_TU_CHINH": [
                780000, 60000, 60000, 780000, 60000, 60000,
                780000, 60000, 60000, 780000, 60000, 60000,
            ],
            "OPT_TU_MO": [
                60000, 780000, 60000, 60000, 780000, 60000,
                60000, 780000, 60000, 60000, 780000, 60000,
            ],
            "OPT_TU_SINH": [
                60000, 60000, 780000, 60000, 60000, 780000,
                60000, 60000, 780000, 60000, 60000, 780000,
            ],
            "OPT_NA": [
                100000, 100000, 100000, 100000, 100000, 100000,
                100000, 100000, 100000, 100000, 100000, 100000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-04",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Khi mới sinh và tuổi nhỏ, tư thế nằm ngủ tự nhiên cùng phản xạ "
            "cơ vận động (cổ pháp phân định Dương chi / Âm chi cận biên) "
            "nghiêng về bên nào?"
        ),
        options=[
            RectificationOption(
                id="OPT_YANG_BRANCH",
                label_vi=(
                    "Hay nằm ngửa tay chân dang rộng, tiếng khóc/nói vang dứt khoát "
                    "(Dương chi: Tý–Dần–Thìn–Ngọ–Thân–Tuất)"
                ),
            ),
            RectificationOption(
                id="OPT_YIN_BRANCH",
                label_vi=(
                    "Hay nằm nghiêng co nhẹ hoặc úp, giấc ngủ sâu kín tiếng "
                    "(Âm chi: Sửu–Mão–Tỵ–Mùi–Dậu–Hợi)"
                ),
            ),
            RectificationOption(
                id="OPT_NA",
                label_vi="Không rõ / Thay đổi đều cả hai",
            ),
        ],
        likelihood_matrix_micro={
            "OPT_YANG_BRANCH": [
                800000, 100000, 800000, 100000, 800000, 100000,
                800000, 100000, 800000, 100000, 800000, 100000,
            ],
            "OPT_YIN_BRANCH": [
                100000, 800000, 100000, 800000, 100000, 800000,
                100000, 800000, 100000, 800000, 100000, 800000,
            ],
            "OPT_NA": [
                100000, 100000, 100000, 100000, 100000, 100000,
                100000, 100000, 100000, 100000, 100000, 100000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-05",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Tiền sử nhạy cảm cơ địa ở trục Đởm–Thận–Thính giác so với trục "
            "Tim mạch–Thị giác–Nhiệt miệng?"
        ),
        options=[
            RectificationOption(
                id="OPT_TY",
                label_vi=(
                    "Dễ mỏi lưng dưới, ù tai nhẹ hoặc nhạy cảm lạnh về đêm "
                    "(trục Giờ Tý)"
                ),
            ),
            RectificationOption(
                id="OPT_NGO",
                label_vi=(
                    "Dễ nóng trong, nhiệt miệng, mỏi mắt hoặc tim đập nhanh khi "
                    "thức khuya (trục Giờ Ngọ)"
                ),
            ),
            RectificationOption(
                id="OPT_OTHER_05",
                label_vi="Không thuộc hai nhóm triệu chứng nổi trội trên",
            ),
            RectificationOption(id="OPT_NA", label_vi="Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_TY": [
                760000, 100000, 100000, 100000, 100000, 100000,
                80000, 100000, 100000, 100000, 100000, 100000,
            ],
            "OPT_NGO": [
                80000, 100000, 100000, 100000, 100000, 100000,
                760000, 100000, 100000, 100000, 100000, 100000,
            ],
            "OPT_OTHER_05": [
                80000, 720000, 720000, 720000, 720000, 720000,
                80000, 720000, 720000, 720000, 720000, 720000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-06",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Tiền sử cơ địa tiêu hóa Can–Tỳ: bạn có hay bị đầy bụng ẩm trệ "
            "buổi chiều hoặc căng tức mạn sườn khi đổi mùa không?"
        ),
        options=[
            RectificationOption(
                id="OPT_SUU",
                label_vi=(
                    "Hay mỏi vai gáy, căng tức mạn sườn hoặc khó ngủ lại sau 2h sáng "
                    "(trục Giờ Sửu)"
                ),
            ),
            RectificationOption(
                id="OPT_MUI",
                label_vi=(
                    "Dễ đầy bụng, trào ngược nhẹ hoặc nhạy cảm tiêu hóa đầu giờ chiều "
                    "(trục Giờ Mùi)"
                ),
            ),
            RectificationOption(
                id="OPT_OTHER_06",
                label_vi="Hệ tiêu hóa Can–Tỳ bình thường, không nổi trội hai dấu hiệu trên",
            ),
            RectificationOption(id="OPT_NA", label_vi="Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_SUU": [
                100000, 760000, 100000, 100000, 100000, 100000,
                100000, 80000, 100000, 100000, 100000, 100000,
            ],
            "OPT_MUI": [
                100000, 80000, 100000, 100000, 100000, 100000,
                100000, 760000, 100000, 100000, 100000, 100000,
            ],
            "OPT_OTHER_06": [
                720000, 80000, 720000, 720000, 720000, 720000,
                720000, 80000, 720000, 720000, 720000, 720000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-07",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Về hệ Hô hấp – Phế khí lúc giao mùa sáng sớm so với tiết niệu – "
            "Bàng quang buổi chiều?"
        ),
        options=[
            RectificationOption(
                id="OPT_DAN",
                label_vi=(
                    "Nhạy cảm đường hô hấp trên/mũi họng lúc rạng sáng hoặc có vết "
                    "sẹo nhỏ vùng đầu–tay thời thơ ấu (trục Giờ Dần)"
                ),
            ),
            RectificationOption(
                id="OPT_THAN",
                label_vi=(
                    "Khát nước nhiều về chiều, dễ mỏi bắp chân hoặc hay đi tiểu "
                    "lắt nhắt khi lạnh (trục Giờ Thân)"
                ),
            ),
            RectificationOption(
                id="OPT_OTHER_07",
                label_vi="Không có đặc điểm nổi trội ở hai nhóm này",
            ),
            RectificationOption(id="OPT_NA", label_vi="Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_DAN": [
                100000, 100000, 760000, 100000, 100000, 100000,
                100000, 100000, 80000, 100000, 100000, 100000,
            ],
            "OPT_THAN": [
                100000, 100000, 80000, 100000, 100000, 100000,
                100000, 100000, 760000, 100000, 100000, 100000,
            ],
            "OPT_OTHER_07": [
                720000, 720000, 80000, 720000, 720000, 720000,
                720000, 720000, 80000, 720000, 720000, 720000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-08",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Phản xạ đường ruột buổi sáng sớm (5h–7h) so với sức bền da–hô hấp "
            "lúc chiều tối (17h–19h)?"
        ),
        options=[
            RectificationOption(
                id="OPT_MAO",
                label_vi=(
                    "Nhịp đại tiện rất đúng giờ sáng sớm, da nhạy cảm dị ứng thời tiết "
                    "(trục Giờ Mão)"
                ),
            ),
            RectificationOption(
                id="OPT_DAU",
                label_vi=(
                    "Dễ viêm mũi dị ứng / khô họng lúc chiều tối hoặc đổ mồ hôi trộm "
                    "tuổi nhỏ (trục Giờ Dậu)"
                ),
            ),
            RectificationOption(id="OPT_OTHER_08", label_vi="Không thuộc hai nhóm biểu hiện trên"),
            RectificationOption(id="OPT_NA", label_vi="Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_MAO": [
                100000, 100000, 100000, 760000, 100000, 100000,
                100000, 100000, 100000, 80000, 100000, 100000,
            ],
            "OPT_DAU": [
                100000, 100000, 100000, 80000, 100000, 100000,
                100000, 100000, 100000, 760000, 100000, 100000,
            ],
            "OPT_OTHER_08": [
                720000, 720000, 720000, 80000, 720000, 720000,
                720000, 720000, 720000, 80000, 720000, 720000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-09",
        category="SOMATIC_MEDICAL",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Thói quen bữa sáng – dạ dày (7h–9h) đối chiếu với giấc ngủ chập tối "
            "– tuần hoàn ngoại vi (19h–21h)?"
        ),
        options=[
            RectificationOption(
                id="OPT_THIN",
                label_vi=(
                    "Bỏ bữa sáng dễ đau thượng vị ngay, khung xương vai rộng vững "
                    "(trục Giờ Thìn)"
                ),
            ),
            RectificationOption(
                id="OPT_TUAT",
                label_vi=(
                    "Hay căng thẳng vùng ngực/cổ gáy buổi tối, khó vào giấc trước 22h "
                    "(trục Giờ Tuất)"
                ),
            ),
            RectificationOption(id="OPT_OTHER_09", label_vi="Không thuộc hai nhóm biểu hiện trên"),
            RectificationOption(id="OPT_NA", label_vi="Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_THIN": [
                100000, 100000, 100000, 100000, 760000, 100000,
                100000, 100000, 100000, 100000, 80000, 100000,
            ],
            "OPT_TUAT": [
                100000, 100000, 100000, 100000, 80000, 100000,
                100000, 100000, 100000, 100000, 760000, 100000,
            ],
            "OPT_OTHER_09": [
                720000, 720000, 720000, 720000, 80000, 720000,
                720000, 720000, 720000, 720000, 80000, 720000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-10",
        category="KINSHIP_TOPOLOGY",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Hoàn cảnh lúc mẹ chuyển dạ sinh bạn (theo lời kể gia đình / hồ sơ "
            "sinh) khớp với chi tiết khách quan nào?"
        ),
        options=[
            RectificationOption(
                id="OPT_TY_SNAKE",
                label_vi=(
                    "Chuyển dạ ban ngày nắng ấm, sinh nhanh hoặc có dấu bớt đỏ/nâu nhỏ "
                    "kín trên thân (trục Giờ Tỵ)"
                ),
            ),
            RectificationOption(
                id="OPT_HOI",
                label_vi=(
                    "Chuyển dạ đêm muộn hoặc trời mưa ẩm, sinh có can thiệp y tế/dây rốn "
                    "(trục Giờ Hợi)"
                ),
            ),
            RectificationOption(
                id="OPT_OTHER_10",
                label_vi="Ca sinh khung giờ khác / Không mang hai dấu hiệu trên",
            ),
            RectificationOption(id="OPT_NA", label_vi="Không rõ hồ sơ lúc sinh"),
        ],
        likelihood_matrix_micro={
            "OPT_TY_SNAKE": [
                100000, 100000, 100000, 100000, 100000, 760000,
                100000, 100000, 100000, 100000, 100000, 80000,
            ],
            "OPT_HOI": [
                100000, 100000, 100000, 100000, 100000, 80000,
                100000, 100000, 100000, 100000, 100000, 760000,
            ],
            "OPT_OTHER_10": [
                720000, 720000, 720000, 720000, 720000, 80000,
                720000, 720000, 720000, 720000, 720000, 80000,
            ],
            "OPT_NA": [
                80000, 80000, 80000, 80000, 80000, 80000,
                80000, 80000, 80000, 80000, 80000, 80000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-11",
        category="KINSHIP_TOPOLOGY",
        age_cohort=None,
        min_age=0,
        max_age=120,
        prompt_vi=(
            "Khoảng cách năm sinh giữa bạn với anh/chị/em liền kề và tương quan "
            "nghề nghiệp cha mẹ lúc bạn chào đời?"
        ),
        options=[
            RectificationOption(
                id="OPT_GAP_A",
                label_vi=(
                    "Cách anh/chị/em liền kề >= 4 năm hoặc con một; cha mẹ đổi việc "
                    "quanh năm sinh (Sửu–Dần–Mùi–Thân)"
                ),
            ),
            RectificationOption(
                id="OPT_GAP_B",
                label_vi=(
                    "Cách anh/chị/em liền kề 2–3 năm; cha mẹ làm nghề chuyên môn/"
                    "giáo dục/hành chính ổn định (Mão–Thìn–Dậu–Tuất)"
                ),
            ),
            RectificationOption(
                id="OPT_GAP_C",
                label_vi=(
                    "Gia đình kinh doanh/kỹ thuật dịch chuyển hoặc có anh chị em "
                    "dị bào/nuôi/xa cách địa lý (Tỵ–Ngọ–Hợi–Tý)"
                ),
            ),
            RectificationOption(id="OPT_NA", label_vi="Không rõ / Trung tính"),
        ],
        likelihood_matrix_micro={
            "OPT_GAP_A": [
                70000, 760000, 760000, 70000, 70000, 70000,
                70000, 760000, 760000, 70000, 70000, 70000,
            ],
            "OPT_GAP_B": [
                70000, 70000, 70000, 760000, 760000, 70000,
                70000, 70000, 70000, 760000, 760000, 70000,
            ],
            "OPT_GAP_C": [
                760000, 70000, 70000, 70000, 70000, 760000,
                760000, 70000, 70000, 70000, 70000, 760000,
            ],
            "OPT_NA": [
                100000, 100000, 100000, 100000, 100000, 100000,
                100000, 100000, 100000, 100000, 100000, 100000,
            ],
        },
    ),
    RectificationQuestion(
        id="Q-12",
        category="RETRODICTIVE_TIMELINE",
        age_cohort=None,
        min_age=12,
        max_age=120,
        prompt_vi="Giai đoạn 12–18 tuổi, biến cố khách quan lớn nhất của bạn thuộc mảng nào?",
        options=[
            RectificationOption(
                id="OPT_REV_A",
                label_vi=(
                    "Chuyển trường chuyên/lớp chọn hoặc thay đổi môi trường học tập "
                    "xa nhà (Dần–Mão–Thân–Dậu)"
                ),
            ),
            RectificationOption(
                id="OPT_REV_B",
                label_vi=(
                    "Biến động tài chính/nhà cửa của cha mẹ hoặc phẫu thuật/chấn thương "
                    "thể thao nhỏ (Tý–Sửu–Thìn–Tỵ)"
                ),
            ),
            RectificationOption(
                id="OPT_REV_C",
                label_vi=(
                    "Đạt giải thưởng/vai trò thủ lĩnh học đường sớm hoặc gánh vác việc "
                    "gia đình (Ngọ–Mùi–Tuất–Hợi)"
                ),
            ),
            RectificationOption(id="OPT_NA", label_vi="Không có biến cố đặc biệt / Không rõ"),
        ],
        likelihood_matrix_micro={
            "OPT_REV_A": [
                70000, 70000, 760000, 760000, 70000, 70000,
                70000, 70000, 760000, 760000, 70000, 70000,
            ],
            "OPT_REV_B": [
                760000, 760000, 70000, 70000, 760000, 760000,
                70000, 70000, 70000, 70000, 70000, 70000,
            ],
            "OPT_REV_C": [
                70000, 70000, 70000, 70000, 70000, 70000,
                760000, 760000, 70000, 70000, 760000, 760000,
            ],
            "OPT_NA": [
                100000, 100000, 100000, 100000, 100000, 100000,
                100000, 100000, 100000, 100000, 100000, 100000,
            ],
        },
    ),
)


def load_public_rectification_questions() -> list[RectificationQuestion]:
    return list(PUBLIC_RECTIFICATION_QUESTIONS)


def _coerce_question(q: RectificationQuestion | Mapping[str, Any]) -> RectificationQuestion:
    if isinstance(q, RectificationQuestion):
        return q
    cat = str(q.get("category", ""))
    if cat not in ALLOWED_CATEGORIES:
        raise ValueError(
            f"Anti-Barnum violation in question {q.get('id')!r}: category {cat!r} is forbidden; "
            "allowed categories are RETRODICTIVE_TIMELINE, SOMATIC_MEDICAL, KINSHIP_TOPOLOGY"
        )
    raw_opts = q.get("options")
    if not isinstance(raw_opts, Sequence) or isinstance(raw_opts, (str, bytes)):
        raise ValueError(f"Rectification question {q.get('id')!r} must define options list")
    opts = [
        o
        if isinstance(o, RectificationOption)
        else RectificationOption(
            id=str(o["id"]),
            label_vi=str(o.get("labelVi", o.get("label_vi", ""))),
        )
        for o in raw_opts
    ]
    age_cohort = q.get("ageCohort", q.get("age_cohort"))
    min_age = q.get("minAge", q.get("min_age"))
    max_age = q.get("maxAge", q.get("max_age"))
    return RectificationQuestion(
        id=str(q["id"]),
        category=cast(RectificationCategory, cat),
        age_cohort=str(age_cohort) if age_cohort is not None else None,
        min_age=int(min_age) if min_age is not None else None,
        max_age=int(max_age) if max_age is not None else None,
        prompt_vi=str(q.get("promptVi", q.get("prompt_vi", ""))),
        options=opts,
        likelihood_matrix_micro=q.get("likelihoodMatrixMicro", q.get("likelihood_matrix_micro")),
    )


def _get_raw_likelihood(
    question: RectificationQuestion,
    opt_idx: int,
    opt_id: str,
    branch: int,
) -> int:
    b = floor_mod(branch, 12)
    mat = question.likelihood_matrix_micro
    if isinstance(mat, Sequence) and not isinstance(mat, (str, bytes)):
        if opt_idx >= len(mat) or b >= len(mat[opt_idx]):
            raise ValueError(
                f"Missing likelihood entry for question {question.id!r}, "
                f"option {opt_id!r}, branch {b}"
            )
        return int(mat[opt_idx][b])
    if isinstance(mat, Mapping):
        entry = mat.get(opt_id)
        if entry is None:
            raise ValueError(
                f"Missing likelihood row for question {question.id!r}, option {opt_id!r}"
            )
        if isinstance(entry, Sequence) and not isinstance(entry, (str, bytes)):
            if b >= len(entry):
                raise ValueError(
                    f"Likelihood array for {question.id!r} option {opt_id!r} missing branch {b}"
                )
            return int(entry[b])
        if isinstance(entry, Mapping):
            val = entry.get(str(b), entry.get(b))
            if val is None:
                raise ValueError(
                    f"Likelihood map for {question.id!r} option {opt_id!r} missing branch {b}"
                )
            return int(val)
    raise ValueError(f"Unsupported likelihoodMatrixMicro format in question {question.id!r}")


def validate_question_bank(
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]],
) -> list[RectificationQuestion]:
    validated: list[RectificationQuestion] = []
    for raw_q in question_bank:
        if isinstance(raw_q, RectificationQuestion):
            cat_str = str(raw_q.category)
            if cat_str not in ALLOWED_CATEGORIES:
                raise ValueError(
                    f"Anti-Barnum violation in question {raw_q.id!r}: "
                    f"category {cat_str!r} is forbidden"
                )
            q = raw_q
        else:
            q = _coerce_question(raw_q)

        if len(q.options) < 2:
            raise ValueError(f"Rectification question {q.id!r} must define at least 2 options")
        for opt_idx, opt in enumerate(q.options):
            for b in range(12):
                val = _get_raw_likelihood(q, opt_idx, opt.id, b)
                if val <= 0:
                    raise ValueError(
                        f"Invalid likelihood {val} in question {q.id!r} "
                        f"option {opt.id!r} branch {b}"
                    )
        validated.append(q)
    return validated


def _build_normalized_column_matrix(question: RectificationQuestion) -> list[list[int]]:
    opt_count = len(question.options)
    table = [[0] * 12 for _ in range(opt_count)]
    for b in range(12):
        raw_col = [
            _get_raw_likelihood(question, o, question.options[o].id, b) for o in range(opt_count)
        ]
        norm_col = normalize_micro_probs(raw_col)
        for o in range(opt_count):
            table[o][b] = norm_col[o]
    return table


def _is_question_eligible_for_age(q: RectificationQuestion, user_age: int | None) -> bool:
    if user_age is None:
        return True
    if q.min_age is not None and user_age < q.min_age:
        return False
    if q.max_age is not None and user_age > q.max_age:
        return False
    return True


def _summarize_top_two(candidates: Sequence[RectificationCandidate]) -> tuple[int, int, int]:
    ordered = sorted(candidates, key=lambda c: (-c.prob_micro, c.shichen_branch))
    top1 = ordered[0].prob_micro if len(ordered) >= 1 else 0
    top2 = ordered[1].prob_micro if len(ordered) >= 2 else 0
    top_branch = ordered[0].shichen_branch if len(ordered) >= 1 else 0
    return top1, top2, top_branch


def _is_bayesian_locked(top1_prob_micro: int, top2_prob_micro: int) -> bool:
    return (
        top1_prob_micro >= LOCK_PROB_THRESHOLD_MICRO
        and top1_prob_micro >= LOCK_RATIO_MULTIPLIER * top2_prob_micro
    )


def create_initial_rectification_state(
    candidate_branches: Sequence[int] | None = None,
    prior_weights: Sequence[int] | Mapping[int, int] | None = None,
    max_questions: int = 5,
    user_age: int | None = None,
) -> RectificationState:
    raw_branches = candidate_branches if candidate_branches is not None else tuple(range(12))
    branches = sorted({floor_mod(int(b), 12) for b in raw_branches})
    if not branches:
        raise ValueError(
            "create_initial_rectification_state requires at least 1 candidate Shichen branch"
        )

    if prior_weights is None:
        raw_weights = [1] * len(branches)
    elif isinstance(prior_weights, Mapping):
        raw_weights = [int(prior_weights.get(b, 1)) for b in branches]
    else:
        seq_w = [int(x) for x in prior_weights]
        if len(seq_w) == len(branches):
            raw_weights = seq_w
        elif len(seq_w) == 12:
            raw_weights = [seq_w[b] for b in branches]
        else:
            raise ValueError("prior_weights length must match candidate_branches length or 12")

    probs_micro = normalize_micro_probs(raw_weights)
    candidates = [
        RectificationCandidate(
            shichen_branch=b,
            shichen_branch_vi=BRANCHES_VI[b],
            prob_micro=probs_micro[idx],
        )
        for idx, b in enumerate(branches)
    ]

    entropy_millibits = compute_entropy_millibits(probs_micro)
    top1, top2, top_branch = _summarize_top_two(candidates)
    locked = _is_bayesian_locked(top1, top2)

    status: RectificationStatus = (
        "LOCKED" if locked else ("INVARIANT_INTERSECTION" if max_questions <= 0 else "ACTIVE")
    )
    return RectificationState(
        schema_version="1.0.0",
        status=status,
        candidates=candidates,
        entropy_millibits=entropy_millibits,
        asked_question_ids=[],
        answers=[],
        max_questions=max_questions,
        user_age=user_age,
        locked_shichen_branch=top_branch if locked else None,
        top1_prob_micro=top1,
        top2_prob_micro=top2,
    )


def _coerce_state(state: RectificationState | Mapping[str, Any]) -> RectificationState:
    if isinstance(state, RectificationState):
        return state
    return RectificationState.model_validate(state)


def select_next_question(
    state: RectificationState | Mapping[str, Any],
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> QuestionSelectionResult | None:
    st = _coerce_state(state)
    bank = validate_question_bank(
        question_bank if question_bank is not None else PUBLIC_RECTIFICATION_QUESTIONS
    )

    if st.status != "ACTIVE" or len(st.answers) >= st.max_questions:
        return None

    asked_set = set(st.asked_question_ids)
    eligible = [
        q for q in bank if q.id not in asked_set and _is_question_eligible_for_age(q, st.user_age)
    ]
    if not eligible:
        return None

    prior_probs = [c.prob_micro for c in st.candidates]
    current_h_float = _entropy_bits_float(prior_probs)
    current_entropy_millibits = js_round(current_h_float * 1000.0)

    best_question: RectificationQuestion | None = None
    best_expected_post_millibits = current_entropy_millibits
    best_gain_millibits = -1
    best_gain_microbits = -1

    for q in eligible:
        col_matrix = _build_normalized_column_matrix(q)
        expected_post_h_float = 0.0

        for o in range(len(q.options)):
            opt_row = col_matrix[o]
            marginal_pico = 0
            unnorm_weights: list[int] = []

            for cand in st.candidates:
                l_micro = opt_row[cand.shichen_branch]
                w_pico = cand.prob_micro * l_micro
                unnorm_weights.append(w_pico)
                marginal_pico += w_pico

            if marginal_pico > 0:
                post_micro = normalize_micro_probs(unnorm_weights)
                post_h = _entropy_bits_float(post_micro)
                p_option = marginal_pico / 1_000_000_000_000.0
                expected_post_h_float += p_option * post_h

        expected_post_millibits = js_round(expected_post_h_float * 1000.0)
        gain_millibits = max(0, current_entropy_millibits - expected_post_millibits)
        gain_microbits = max(0, js_round((current_h_float - expected_post_h_float) * 1_000_000.0))

        is_better = (
            best_question is None
            or gain_millibits > best_gain_millibits
            or (gain_millibits == best_gain_millibits and gain_microbits > best_gain_microbits)
            or (
                gain_millibits == best_gain_millibits
                and gain_microbits == best_gain_microbits
                and q.id < best_question.id
            )
        )

        if is_better:
            best_question = q
            best_expected_post_millibits = expected_post_millibits
            best_gain_millibits = gain_millibits
            best_gain_microbits = gain_microbits

    if best_question is None:
        return None

    return QuestionSelectionResult(
        question=best_question,
        question_id=best_question.id,
        current_entropy_millibits=current_entropy_millibits,
        expected_posterior_entropy_millibits=best_expected_post_millibits,
        expected_info_gain_millibits=best_gain_millibits,
    )


def answer_question(
    state: RectificationState | Mapping[str, Any],
    question_id: str,
    answer_value: str,
    question_bank: Sequence[RectificationQuestion | Mapping[str, Any]] | None = None,
) -> RectificationState:
    st = _coerce_state(state)
    bank = validate_question_bank(
        question_bank if question_bank is not None else PUBLIC_RECTIFICATION_QUESTIONS
    )

    question = next((q for q in bank if q.id == question_id), None)
    if question is None:
        raise ValueError(f"Rectification question {question_id!r} not found in question bank")

    opt_index = next(
        (idx for idx, o in enumerate(question.options) if o.id == answer_value),
        -1,
    )
    if opt_index < 0:
        raise ValueError(
            f"Invalid option {answer_value!r} for rectification question {question_id!r}"
        )

    col_matrix = _build_normalized_column_matrix(question)
    opt_row = col_matrix[opt_index]

    unnorm_weights = [c.prob_micro * opt_row[c.shichen_branch] for c in st.candidates]
    post_micro = normalize_micro_probs(unnorm_weights)

    new_candidates = [
        RectificationCandidate(
            shichen_branch=c.shichen_branch,
            shichen_branch_vi=c.shichen_branch_vi,
            prob_micro=post_micro[idx],
        )
        for idx, c in enumerate(st.candidates)
    ]

    entropy_before = st.entropy_millibits
    entropy_after = compute_entropy_millibits(post_micro)

    asked_ids = (
        list(st.asked_question_ids)
        if question_id in st.asked_question_ids
        else [*st.asked_question_ids, question_id]
    )
    answers = [
        *st.answers,
        RectificationAnswerRecord(
            question_id=question_id,
            option_id=answer_value,
            entropy_before_millibits=entropy_before,
            entropy_after_millibits=entropy_after,
        ),
    ]

    top1, top2, top_branch = _summarize_top_two(new_candidates)
    locked = _is_bayesian_locked(top1, top2)

    asked_set = set(asked_ids)
    remaining_count = sum(
        1 for q in bank if q.id not in asked_set and _is_question_eligible_for_age(q, st.user_age)
    )

    locked_branch: int | None = None
    if locked:
        status: RectificationStatus = "LOCKED"
        locked_branch = top_branch
    elif len(answers) >= st.max_questions or remaining_count == 0:
        status = "INVARIANT_INTERSECTION"
    else:
        status = "ACTIVE"

    return RectificationState(
        schema_version="1.0.0",
        status=status,
        candidates=new_candidates,
        entropy_millibits=entropy_after,
        asked_question_ids=asked_ids,
        answers=answers,
        max_questions=st.max_questions,
        user_age=user_age if (user_age := st.user_age) is not None else None,
        locked_shichen_branch=locked_branch,
        top1_prob_micro=top1,
        top2_prob_micro=top2,
    )


def _coerce_report(item: SolverReportIR | Mapping[str, Any]) -> SolverReportIR:
    if isinstance(item, SolverReportIR):
        return item
    return SolverReportIR.model_validate(item)


def compute_invariant_intersection(
    candidate_reports: Sequence[SolverReportIR | Mapping[str, Any]],
    bazi: SovanaModel | Mapping[str, Any],
    probs_or_state: Sequence[int] | RectificationState | Mapping[str, Any] | None = None,
) -> InvariantIntersectionReport:
    surviving_reports: list[SolverReportIR] = []
    surviving_branches: list[int] = []

    if (
        len(candidate_reports) > 0
        and isinstance(candidate_reports[0], Mapping)
        and "report" in candidate_reports[0]
        and ("probMicro" in candidate_reports[0] or "prob_micro" in candidate_reports[0])
    ):
        weighted = [cast(Mapping[str, Any], x) for x in candidate_reports]
        filtered = [
            w
            for w in weighted
            if int(w.get("probMicro", w.get("prob_micro", 0))) >= SURVIVING_THRESHOLD_MICRO
        ]
        chosen = (
            filtered
            if filtered
            else [max(weighted, key=lambda w: int(w.get("probMicro", w.get("prob_micro", 0))))]
        )
        surviving_reports = [_coerce_report(w["report"]) for w in chosen]
        surviving_branches = sorted(
            int(w.get("shichenBranch", w.get("shichen_branch", idx)))
            for idx, w in enumerate(chosen)
        )
    else:
        plain_reports = [_coerce_report(r) for r in candidate_reports]
        if probs_or_state is None:
            surviving_reports = list(plain_reports)
            surviving_branches = list(range(len(plain_reports)))
        elif isinstance(probs_or_state, (RectificationState, Mapping)):
            st = _coerce_state(probs_or_state)
            indices: list[int] = []
            branches: list[int] = []
            limit = min(len(plain_reports), len(st.candidates))
            for i in range(limit):
                cand = st.candidates[i]
                if cand.prob_micro >= SURVIVING_THRESHOLD_MICRO:
                    indices.append(i)
                    branches.append(cand.shichen_branch)
            if not indices and limit > 0:
                best_idx = max(range(limit), key=lambda k: st.candidates[k].prob_micro)
                indices.append(best_idx)
                branches.append(st.candidates[best_idx].shichen_branch)
            surviving_reports = [plain_reports[i] for i in indices]
            surviving_branches = sorted(branches)
        else:
            probs = [int(p) for p in probs_or_state]
            indices = [
                i
                for i in range(len(plain_reports))
                if (probs[i] if i < len(probs) else 0) >= SURVIVING_THRESHOLD_MICRO
            ]
            if not indices and plain_reports:
                best_idx = max(
                    range(len(plain_reports)),
                    key=lambda k: probs[k] if k < len(probs) else 0,
                )
                indices.append(best_idx)
            surviving_reports = [plain_reports[i] for i in indices]
            surviving_branches = indices

    invariant_nodes: list[ProvenanceNode] = []
    invariant_claims_vi: list[str] = []

    if surviving_reports:
        first_report = surviving_reports[0]
        common_node_ids = {n.node_id for n in first_report.nodes}
        for rep in surviving_reports[1:]:
            common_node_ids &= {n.node_id for n in rep.nodes}

        invariant_nodes = sorted(
            (n for n in first_report.nodes if n.node_id in common_node_ids),
            key=lambda n: (n.stratum, n.node_id),
        )

        common_claims = {n.claim_vi for n in first_report.nodes}
        for rep in surviving_reports[1:]:
            common_claims &= {n.claim_vi for n in rep.nodes}

        seen_claims: set[str] = set()
        for node in first_report.nodes:
            if node.claim_vi in common_claims and node.claim_vi not in seen_claims:
                seen_claims.add(node.claim_vi)
                invariant_claims_vi.append(node.claim_vi)

    bazi_dict = bazi.to_canonical_dict() if isinstance(bazi, SovanaModel) else dict(bazi)
    year_p = PillarPair.model_validate(bazi_dict["yearPillar"]["pillar"])
    month_p = PillarPair.model_validate(bazi_dict["monthPillar"]["pillar"])
    day_p = PillarPair.model_validate(bazi_dict["dayPillar"]["pillar"])

    return InvariantIntersectionReport(
        schema_version="1.0.0",
        mode="INVARIANT_INTERSECTION",
        surviving_candidate_count=len(surviving_reports),
        surviving_branches=surviving_branches,
        invariant_nodes=invariant_nodes,
        invariant_claims_vi=invariant_claims_vi,
        invariant_bazi_pillars=InvariantBaziPillars(
            year_pillar=year_p,
            month_pillar=month_p,
            day_pillar=day_p,
        ),
    )
