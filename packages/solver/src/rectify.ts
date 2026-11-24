import { BRANCHES_VI, floorMod } from '@sovana/geo-time';
import type { BaziChartIR } from '@sovana/kernel';
import type {
  InitRectificationOptions,
  InvariantIntersectionReport,
  ProvenanceNode,
  QuestionSelectionResult,
  RectificationCandidate,
  RectificationCategory,
  RectificationQuestion,
  RectificationState,
  SolverReportIR,
  WeightedCandidateReport,
} from './types.js';

const MICRO_SCALE = 1_000_000;
const MICRO_SCALE_BIG = 1_000_000n;
const SURVIVING_THRESHOLD_MICRO = 50_000;
const LOCK_PROB_THRESHOLD_MICRO = 800_000;
const LOCK_RATIO_MULTIPLIER = 3;

const ALLOWED_CATEGORIES: ReadonlySet<string> = new Set<RectificationCategory>([
  'RETRODICTIVE_TIMELINE',
  'SOMATIC_MEDICAL',
  'KINSHIP_TOPOLOGY',
]);

function cmpStr(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function jsRound(x: number): number {
  return Math.floor(x + 0.5);
}

/**
 * Exact zero-float Largest Remainder (Hamilton) normalization in pure BigInt arithmetic.
 * Guarantees TS and Python produce 100% identical integer micro-probabilities summing to 1_000_000.
 */
export function normalizeMicroProbs(weights: readonly (number | bigint)[]): number[] {
  const n = weights.length;
  if (n === 0) {
    throw new Error('Cannot normalize empty probability weight vector');
  }

  const bigWeights: bigint[] = weights.map((w) => {
    const bw = typeof w === 'bigint' ? w : BigInt(Math.max(0, Math.trunc(w)));
    return bw < 0n ? 0n : bw;
  });

  let sum = 0n;
  for (const bw of bigWeights) {
    sum += bw;
  }

  const effectiveWeights = sum === 0n ? bigWeights.map(() => 1n) : bigWeights;
  const effectiveSum = sum === 0n ? BigInt(n) : sum;

  const quotients: number[] = new Array<number>(n);
  const remainders: Array<{ idx: number; rem: bigint }> = [];
  let qSum = 0;

  for (let i = 0; i < n; i++) {
    const scaled = effectiveWeights[i]! * MICRO_SCALE_BIG;
    const q = Number(scaled / effectiveSum);
    const r = scaled % effectiveSum;
    quotients[i] = q;
    qSum += q;
    remainders.push({ idx: i, rem: r });
  }

  const deficit = MICRO_SCALE - qSum;
  remainders.sort((a, b) => (a.rem > b.rem ? -1 : a.rem < b.rem ? 1 : a.idx - b.idx));

  for (let k = 0; k < deficit; k++) {
    const target = remainders[k]!;
    quotients[target.idx] = quotients[target.idx]! + 1;
  }

  return quotients;
}

function entropyBitsFloat(probsMicro: readonly number[]): number {
  let h = 0.0;
  for (const p of probsMicro) {
    if (p > 0) {
      const ratio = p / MICRO_SCALE;
      h -= ratio * Math.log2(ratio);
    }
  }
  return h < 0 ? 0 : h;
}

export function computeEntropyMillibits(probsMicro: readonly number[]): number {
  return jsRound(entropyBitsFloat(probsMicro) * 1000.0);
}

export const PUBLIC_RECTIFICATION_QUESTIONS: readonly RectificationQuestion[] = [
  {
    id: 'Q-01',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Giai đoạn sơ sinh và thiếu thời, nhịp thức–ngủ tự nhiên và thân nhiệt tay chân của bạn nghiêng rõ về nhóm nào?',
    options: [
      { id: 'OPT_DAWN_MORN', labelVi: 'Dậy rất sớm từ bình minh, người ấm nhanh vào buổi sáng (nhóm Dần–Mão–Thìn–Tỵ)' },
      { id: 'OPT_NOON_DUSK', labelVi: 'Tỉnh táo mạnh từ trưa đến chiều muộn, dễ nóng vùng mặt/ngực (nhóm Ngọ–Mùi–Thân–Dậu)' },
      { id: 'OPT_NIGHT_LATE', labelVi: 'Tỉnh về đêm khuya, bàn tay bàn chân dễ lạnh khi trời trở gió (nhóm Tuất–Hợi–Tý–Sửu)' },
      { id: 'OPT_NA', labelVi: 'Không rõ / Không có xu hướng lệch biệt' },
    ],
    likelihoodMatrixMicro: {
      OPT_DAWN_MORN: [60000, 60000, 780000, 780000, 780000, 780000, 60000, 60000, 60000, 60000, 60000, 60000],
      OPT_NOON_DUSK: [60000, 60000, 60000, 60000, 60000, 60000, 780000, 780000, 780000, 780000, 60000, 60000],
      OPT_NIGHT_LATE: [780000, 780000, 60000, 60000, 60000, 60000, 60000, 60000, 60000, 60000, 780000, 780000],
      OPT_NA: [100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000],
    },
  },
  {
    id: 'Q-02',
    category: 'KINSHIP_TOPOLOGY',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Đặc điểm xoáy tóc đỉnh đầu kết hợp vị thế sinh nở thực tế trong anh chị em ruột khớp nhất với mẫu nào?',
    options: [
      { id: 'OPT_THUY_CUC', labelVi: 'Một xoáy chính giữa đỉnh, hợp nhóm con đầu hoặc tự lập sớm (Thân–Tý–Thìn)' },
      { id: 'OPT_KIM_CUC', labelVi: 'Xoáy hơi lệch phải hoặc tóc cứng dày, anh chị em cách tuổi rõ (Tỵ–Dậu–Sửu)' },
      { id: 'OPT_HOA_CUC', labelVi: 'Xoáy lệch trái hoặc hai xoáy, vai trưởng/đứng mũi chịu sào trong nhà (Dần–Ngọ–Tuất)' },
      { id: 'OPT_MOC_CUC', labelVi: 'Tóc mềm xoáy thuận dịu, nhà đông anh em hoặc có anh chị em kết nghĩa sát cánh (Hợi–Mão–Mùi)' },
      { id: 'OPT_NA', labelVi: 'Không rõ / Chưa từng đối chiếu' },
    ],
    likelihoodMatrixMicro: {
      OPT_THUY_CUC: [790000, 40000, 40000, 40000, 790000, 40000, 40000, 40000, 790000, 40000, 40000, 40000],
      OPT_KIM_CUC: [40000, 790000, 40000, 40000, 40000, 790000, 40000, 40000, 40000, 790000, 40000, 40000],
      OPT_HOA_CUC: [40000, 40000, 790000, 40000, 40000, 40000, 790000, 40000, 40000, 40000, 790000, 40000],
      OPT_MOC_CUC: [40000, 40000, 40000, 790000, 40000, 40000, 40000, 790000, 40000, 40000, 40000, 790000],
      OPT_NA: [90000, 90000, 90000, 90000, 90000, 90000, 90000, 90000, 90000, 90000, 90000, 90000],
    },
  },
  {
    id: 'Q-03',
    category: 'RETRODICTIVE_TIMELINE',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Hoàn cảnh chuyển dịch nơi ở của gia đình trong 6 năm đầu đời hoặc dấu mốc xuất ngoại/đi xa lập nghiệp diễn ra như thế nào?',
    options: [
      { id: 'OPT_TU_CHINH', labelVi: 'Gia đình ổn định tại một nơi suốt tuổi nhỏ, biến cố đổi hướng đến đột ngột thành bước ngoặt rõ (Tý–Ngọ–Mão–Dậu)' },
      { id: 'OPT_TU_MO', labelVi: 'Gắn bó sâu với đất tổ/nhà cũ, tích lũy chậm chắc và ít dời đổi chỗ ở liên tục (Sửu–Thìn–Mùi–Tuất)' },
      { id: 'OPT_TU_SINH', labelVi: 'Gia đình từng dời nhà/công tác hoặc bản thân sớm đi xa quê học tập/lập nghiệp (Dần–Tỵ–Thân–Hợi)' },
      { id: 'OPT_NA', labelVi: 'Không rõ / Thông tin trung tính' },
    ],
    likelihoodMatrixMicro: {
      OPT_TU_CHINH: [780000, 60000, 60000, 780000, 60000, 60000, 780000, 60000, 60000, 780000, 60000, 60000],
      OPT_TU_MO: [60000, 780000, 60000, 60000, 780000, 60000, 60000, 780000, 60000, 60000, 780000, 60000],
      OPT_TU_SINH: [60000, 60000, 780000, 60000, 60000, 780000, 60000, 60000, 780000, 60000, 60000, 780000],
      OPT_NA: [100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000],
    },
  },
  {
    id: 'Q-04',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Khi mới sinh và tuổi nhỏ, tư thế nằm ngủ tự nhiên cùng phản xạ cơ vận động (cổ pháp phân định Dương chi / Âm chi cận biên) nghiêng về bên nào?',
    options: [
      { id: 'OPT_YANG_BRANCH', labelVi: 'Hay nằm ngửa tay chân dang rộng, tiếng khóc/nói vang dứt khoát (Dương chi: Tý–Dần–Thìn–Ngọ–Thân–Tuất)' },
      { id: 'OPT_YIN_BRANCH', labelVi: 'Hay nằm nghiêng co nhẹ hoặc úp, giấc ngủ sâu kín tiếng (Âm chi: Sửu–Mão–Tỵ–Mùi–Dậu–Hợi)' },
      { id: 'OPT_NA', labelVi: 'Không rõ / Thay đổi đều cả hai' },
    ],
    likelihoodMatrixMicro: {
      OPT_YANG_BRANCH: [800000, 100000, 800000, 100000, 800000, 100000, 800000, 100000, 800000, 100000, 800000, 100000],
      OPT_YIN_BRANCH: [100000, 800000, 100000, 800000, 100000, 800000, 100000, 800000, 100000, 800000, 100000, 800000],
      OPT_NA: [100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000],
    },
  },
  {
    id: 'Q-05',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Tiền sử nhạy cảm cơ địa ở trục Đởm–Thận–Thính giác so với trục Tim mạch–Thị giác–Nhiệt miệng?',
    options: [
      { id: 'OPT_TY', labelVi: 'Dễ mỏi lưng dưới, ù tai nhẹ hoặc nhạy cảm lạnh về đêm (trục Giờ Tý)' },
      { id: 'OPT_NGO', labelVi: 'Dễ nóng trong, nhiệt miệng, mỏi mắt hoặc tim đập nhanh khi thức khuya (trục Giờ Ngọ)' },
      { id: 'OPT_OTHER_05', labelVi: 'Không thuộc hai nhóm triệu chứng nổi trội trên' },
      { id: 'OPT_NA', labelVi: 'Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_TY: [760000, 100000, 100000, 100000, 100000, 100000, 80000, 100000, 100000, 100000, 100000, 100000],
      OPT_NGO: [80000, 100000, 100000, 100000, 100000, 100000, 760000, 100000, 100000, 100000, 100000, 100000],
      OPT_OTHER_05: [80000, 720000, 720000, 720000, 720000, 720000, 80000, 720000, 720000, 720000, 720000, 720000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-06',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Tiền sử cơ địa tiêu hóa Can–Tỳ: bạn có hay bị đầy bụng ẩm trệ buổi chiều hoặc căng tức mạn sườn khi đổi mùa không?',
    options: [
      { id: 'OPT_SUU', labelVi: 'Hay mỏi vai gáy, căng tức mạn sườn hoặc khó ngủ lại sau 2h sáng (trục Giờ Sửu)' },
      { id: 'OPT_MUI', labelVi: 'Dễ đầy bụng, trào ngược nhẹ hoặc nhạy cảm tiêu hóa đầu giờ chiều (trục Giờ Mùi)' },
      { id: 'OPT_OTHER_06', labelVi: 'Hệ tiêu hóa Can–Tỳ bình thường, không nổi trội hai dấu hiệu trên' },
      { id: 'OPT_NA', labelVi: 'Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_SUU: [100000, 760000, 100000, 100000, 100000, 100000, 100000, 80000, 100000, 100000, 100000, 100000],
      OPT_MUI: [100000, 80000, 100000, 100000, 100000, 100000, 100000, 760000, 100000, 100000, 100000, 100000],
      OPT_OTHER_06: [720000, 80000, 720000, 720000, 720000, 720000, 720000, 80000, 720000, 720000, 720000, 720000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-07',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Về hệ Hô hấp – Phế khí lúc giao mùa sáng sớm so với tiết niệu – Bàng quang buổi chiều?',
    options: [
      { id: 'OPT_DAN', labelVi: 'Nhạy cảm đường hô hấp trên/mũi họng lúc rạng sáng hoặc có vết sẹo nhỏ vùng đầu–tay thời thơ ấu (trục Giờ Dần)' },
      { id: 'OPT_THAN', labelVi: 'Khát nước nhiều về chiều, dễ mỏi bắp chân hoặc hay đi tiểu lắt nhắt khi lạnh (trục Giờ Thân)' },
      { id: 'OPT_OTHER_07', labelVi: 'Không có đặc điểm nổi trội ở hai nhóm này' },
      { id: 'OPT_NA', labelVi: 'Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_DAN: [100000, 100000, 760000, 100000, 100000, 100000, 100000, 100000, 80000, 100000, 100000, 100000],
      OPT_THAN: [100000, 100000, 80000, 100000, 100000, 100000, 100000, 100000, 760000, 100000, 100000, 100000],
      OPT_OTHER_07: [720000, 720000, 80000, 720000, 720000, 720000, 720000, 720000, 80000, 720000, 720000, 720000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-08',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Phản xạ đường ruột buổi sáng sớm (5h–7h) so với sức bền da–hô hấp lúc chiều tối (17h–19h)?',
    options: [
      { id: 'OPT_MAO', labelVi: 'Nhịp đại tiện rất đúng giờ sáng sớm, da nhạy cảm dị ứng thời tiết (trục Giờ Mão)' },
      { id: 'OPT_DAU', labelVi: 'Dễ viêm mũi dị ứng / khô họng lúc chiều tối hoặc đổ mồ hôi trộm tuổi nhỏ (trục Giờ Dậu)' },
      { id: 'OPT_OTHER_08', labelVi: 'Không thuộc hai nhóm biểu hiện trên' },
      { id: 'OPT_NA', labelVi: 'Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_MAO: [100000, 100000, 100000, 760000, 100000, 100000, 100000, 100000, 100000, 80000, 100000, 100000],
      OPT_DAU: [100000, 100000, 100000, 80000, 100000, 100000, 100000, 100000, 100000, 760000, 100000, 100000],
      OPT_OTHER_08: [720000, 720000, 720000, 80000, 720000, 720000, 720000, 720000, 720000, 80000, 720000, 720000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-09',
    category: 'SOMATIC_MEDICAL',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Thói quen bữa sáng – dạ dày (7h–9h) đối chiếu với giấc ngủ chập tối – tuần hoàn ngoại vi (19h–21h)?',
    options: [
      { id: 'OPT_THIN', labelVi: 'Bỏ bữa sáng dễ đau thượng vị ngay, khung xương vai rộng vững (trục Giờ Thìn)' },
      { id: 'OPT_TUAT', labelVi: 'Hay căng thẳng vùng ngực/cổ gáy buổi tối, khó vào giấc trước 22h (trục Giờ Tuất)' },
      { id: 'OPT_OTHER_09', labelVi: 'Không thuộc hai nhóm biểu hiện trên' },
      { id: 'OPT_NA', labelVi: 'Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_THIN: [100000, 100000, 100000, 100000, 760000, 100000, 100000, 100000, 100000, 100000, 80000, 100000],
      OPT_TUAT: [100000, 100000, 100000, 100000, 80000, 100000, 100000, 100000, 100000, 100000, 760000, 100000],
      OPT_OTHER_09: [720000, 720000, 720000, 720000, 80000, 720000, 720000, 720000, 720000, 720000, 80000, 720000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-10',
    category: 'KINSHIP_TOPOLOGY',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Hoàn cảnh lúc mẹ chuyển dạ sinh bạn (theo lời kể gia đình / hồ sơ sinh) khớp với chi tiết khách quan nào?',
    options: [
      { id: 'OPT_TY_SNAKE', labelVi: 'Chuyển dạ ban ngày nắng ấm, sinh nhanh hoặc có dấu bớt đỏ/nâu nhỏ kín trên thân (trục Giờ Tỵ)' },
      { id: 'OPT_HOI', labelVi: 'Chuyển dạ đêm muộn hoặc trời mưa ẩm, sinh có can thiệp y tế/dây rốn (trục Giờ Hợi)' },
      { id: 'OPT_OTHER_10', labelVi: 'Ca sinh khung giờ khác / Không mang hai dấu hiệu trên' },
      { id: 'OPT_NA', labelVi: 'Không rõ hồ sơ lúc sinh' },
    ],
    likelihoodMatrixMicro: {
      OPT_TY_SNAKE: [100000, 100000, 100000, 100000, 100000, 760000, 100000, 100000, 100000, 100000, 100000, 80000],
      OPT_HOI: [100000, 100000, 100000, 100000, 100000, 80000, 100000, 100000, 100000, 100000, 100000, 760000],
      OPT_OTHER_10: [720000, 720000, 720000, 720000, 720000, 80000, 720000, 720000, 720000, 720000, 720000, 80000],
      OPT_NA: [80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000, 80000],
    },
  },
  {
    id: 'Q-11',
    category: 'KINSHIP_TOPOLOGY',
    minAge: 0,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Khoảng cách năm sinh giữa bạn với anh/chị/em liền kề và tương quan nghề nghiệp cha mẹ lúc bạn chào đời?',
    options: [
      { id: 'OPT_GAP_A', labelVi: 'Cách anh/chị/em liền kề >= 4 năm hoặc con một; cha mẹ đổi việc quanh năm sinh (Sửu–Dần–Mùi–Thân)' },
      { id: 'OPT_GAP_B', labelVi: 'Cách anh/chị/em liền kề 2–3 năm; cha mẹ làm nghề chuyên môn/giáo dục/hành chính ổn định (Mão–Thìn–Dậu–Tuất)' },
      { id: 'OPT_GAP_C', labelVi: 'Gia đình kinh doanh/kỹ thuật dịch chuyển hoặc có anh chị em dị bào/nuôi/xa cách địa lý (Tỵ–Ngọ–Hợi–Tý)' },
      { id: 'OPT_NA', labelVi: 'Không rõ / Trung tính' },
    ],
    likelihoodMatrixMicro: {
      OPT_GAP_A: [70000, 760000, 760000, 70000, 70000, 70000, 70000, 760000, 760000, 70000, 70000, 70000],
      OPT_GAP_B: [70000, 70000, 70000, 760000, 760000, 70000, 70000, 70000, 70000, 760000, 760000, 70000],
      OPT_GAP_C: [760000, 70000, 70000, 70000, 70000, 760000, 760000, 70000, 70000, 70000, 70000, 760000],
      OPT_NA: [100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000],
    },
  },
  {
    id: 'Q-12',
    category: 'RETRODICTIVE_TIMELINE',
    minAge: 12,
    maxAge: 120,
    ageCohort: null,
    promptVi:
      'Giai đoạn 12–18 tuổi, biến cố khách quan lớn nhất của bạn thuộc mảng nào?',
    options: [
      { id: 'OPT_REV_A', labelVi: 'Chuyển trường chuyên/lớp chọn hoặc thay đổi môi trường học tập xa nhà (Dần–Mão–Thân–Dậu)' },
      { id: 'OPT_REV_B', labelVi: 'Biến động tài chính/nhà cửa của cha mẹ hoặc phẫu thuật/chấn thương thể thao nhỏ (Tý–Sửu–Thìn–Tỵ)' },
      { id: 'OPT_REV_C', labelVi: 'Đạt giải thưởng/vai trò thủ lĩnh học đường sớm hoặc gánh vác việc gia đình (Ngọ–Mùi–Tuất–Hợi)' },
      { id: 'OPT_NA', labelVi: 'Không có biến cố đặc biệt / Không rõ' },
    ],
    likelihoodMatrixMicro: {
      OPT_REV_A: [70000, 70000, 760000, 760000, 70000, 70000, 70000, 70000, 760000, 760000, 70000, 70000],
      OPT_REV_B: [760000, 760000, 70000, 70000, 760000, 760000, 70000, 70000, 70000, 70000, 70000, 70000],
      OPT_REV_C: [70000, 70000, 70000, 70000, 70000, 70000, 760000, 760000, 70000, 70000, 760000, 760000],
      OPT_NA: [100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000, 100000],
    },
  },
];

export function loadPublicRectificationQuestions(): RectificationQuestion[] {
  return [...PUBLIC_RECTIFICATION_QUESTIONS];
}

function getRawLikelihood(
  question: RectificationQuestion,
  optionIdx: number,
  optionId: string,
  branch: number,
): number {
  const b = floorMod(branch, 12);
  const mat = question.likelihoodMatrixMicro;

  if (Array.isArray(mat)) {
    const row = mat[optionIdx];
    if (!row || row[b] === undefined) {
      throw new Error(`Missing likelihood entry for question '${question.id}', option '${optionId}', branch ${b}`);
    }
    return Number(row[b]);
  }

  const entry = (mat as Readonly<Record<string, readonly number[] | Readonly<Record<string, number>>>>)[optionId];
  if (!entry) {
    throw new Error(`Missing likelihood row for question '${question.id}', option '${optionId}'`);
  }
  if (Array.isArray(entry)) {
    const val = entry[b];
    if (val === undefined) {
      throw new Error(`Likelihood array for '${question.id}' option '${optionId}' must cover 12 branches (missing ${b})`);
    }
    return Number(val);
  }

  const dictVal = (entry as Readonly<Record<string, number>>)[String(b)];
  if (dictVal === undefined) {
    throw new Error(`Likelihood map for '${question.id}' option '${optionId}' missing branch '${b}'`);
  }
  return Number(dictVal);
}

export function validateQuestionBank(questionBank: readonly RectificationQuestion[]): void {
  for (const q of questionBank) {
    if (!ALLOWED_CATEGORIES.has(q.category)) {
      throw new Error(
        `Anti-Barnum violation in question '${q.id}': category '${String(q.category)}' is forbidden; allowed categories are RETRODICTIVE_TIMELINE, SOMATIC_MEDICAL, KINSHIP_TOPOLOGY`,
      );
    }
    if (!q.options || q.options.length < 2) {
      throw new Error(`Rectification question '${q.id}' must define at least 2 options`);
    }
    for (let optIdx = 0; optIdx < q.options.length; optIdx++) {
      const opt = q.options[optIdx]!;
      for (let b = 0; b < 12; b++) {
        const val = getRawLikelihood(q, optIdx, opt.id, b);
        if (!Number.isFinite(val) || val <= 0) {
          throw new Error(
            `Invalid likelihood ${val} in question '${q.id}' option '${opt.id}' branch ${b}: must be positive`,
          );
        }
      }
    }
  }
}

/**
 * Returns a [options.length][12] table where each branch column sums to 1_000_000.
 */
function buildNormalizedColumnMatrix(question: RectificationQuestion): number[][] {
  const optCount = question.options.length;
  const table: number[][] = Array.from({ length: optCount }, () => new Array<number>(12).fill(0));

  for (let b = 0; b < 12; b++) {
    const rawCol: number[] = [];
    for (let o = 0; o < optCount; o++) {
      rawCol.push(getRawLikelihood(question, o, question.options[o]!.id, b));
    }
    const normCol = normalizeMicroProbs(rawCol);
    for (let o = 0; o < optCount; o++) {
      table[o]![b] = normCol[o]!;
    }
  }
  return table;
}

function isQuestionEligibleForAge(q: RectificationQuestion, userAge: number | null): boolean {
  if (userAge === null) return true;
  if (q.minAge !== undefined && q.minAge !== null && userAge < q.minAge) return false;
  if (q.maxAge !== undefined && q.maxAge !== null && userAge > q.maxAge) return false;
  return true;
}

function summarizeTopTwo(candidates: readonly RectificationCandidate[]): {
  top1ProbMicro: number;
  top2ProbMicro: number;
  topBranch: number;
} {
  const sorted = [...candidates].sort((a, b) =>
    b.probMicro !== a.probMicro ? b.probMicro - a.probMicro : a.shichenBranch - b.shichenBranch,
  );
  const top1 = sorted[0];
  const top2 = sorted[1];
  return {
    top1ProbMicro: top1 ? top1.probMicro : 0,
    top2ProbMicro: top2 ? top2.probMicro : 0,
    topBranch: top1 ? top1.shichenBranch : 0,
  };
}

function isBayesianLocked(top1ProbMicro: number, top2ProbMicro: number): boolean {
  return top1ProbMicro >= LOCK_PROB_THRESHOLD_MICRO && top1ProbMicro >= LOCK_RATIO_MULTIPLIER * top2ProbMicro;
}

export function createInitialRectificationState(options?: InitRectificationOptions): RectificationState {
  const rawBranches = options?.candidateBranches ?? [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
  const branchSet = new Set<number>();
  for (const b of rawBranches) {
    branchSet.add(floorMod(Math.trunc(b), 12));
  }
  const branches = Array.from(branchSet).sort((a, b) => a - b);
  if (branches.length === 0) {
    throw new Error('createInitialRectificationState requires at least 1 candidate Shichen branch');
  }

  let rawWeights: number[];
  if (options?.priorWeights === undefined) {
    rawWeights = branches.map(() => 1);
  } else if (Array.isArray(options.priorWeights)) {
    const arr = options.priorWeights as readonly number[];
    if (arr.length === branches.length) {
      rawWeights = [...arr];
    } else if (arr.length === 12) {
      rawWeights = branches.map((b) => arr[b] ?? 1);
    } else {
      throw new Error('priorWeights array length must match candidateBranches length or 12');
    }
  } else {
    const rec = options.priorWeights as Readonly<Record<number, number>>;
    rawWeights = branches.map((b) => rec[b] ?? 1);
  }

  const probsMicro = normalizeMicroProbs(rawWeights);
  const candidates: RectificationCandidate[] = branches.map((b, i) => ({
    shichenBranch: b,
    shichenBranchVi: BRANCHES_VI[b]!,
    probMicro: probsMicro[i]!,
  }));

  const entropyMillibits = computeEntropyMillibits(probsMicro);
  const maxQuestions = options?.maxQuestions ?? 5;
  const userAge = options?.userAge ?? null;
  const { top1ProbMicro, top2ProbMicro, topBranch } = summarizeTopTwo(candidates);
  const locked = isBayesianLocked(top1ProbMicro, top2ProbMicro);

  return {
    schemaVersion: '1.0.0',
    status: locked ? 'LOCKED' : maxQuestions <= 0 ? 'INVARIANT_INTERSECTION' : 'ACTIVE',
    candidates,
    entropyMillibits,
    askedQuestionIds: [],
    answers: [],
    maxQuestions,
    userAge,
    lockedShichenBranch: locked ? topBranch : null,
    top1ProbMicro,
    top2ProbMicro,
  };
}

export function selectNextQuestion(
  state: RectificationState,
  questionBank: readonly RectificationQuestion[] = PUBLIC_RECTIFICATION_QUESTIONS,
): QuestionSelectionResult | null {
  validateQuestionBank(questionBank);

  if (state.status !== 'ACTIVE' || state.answers.length >= state.maxQuestions) {
    return null;
  }

  const askedSet = new Set(state.askedQuestionIds);
  const eligible = questionBank.filter(
    (q) => !askedSet.has(q.id) && isQuestionEligibleForAge(q, state.userAge),
  );
  if (eligible.length === 0) {
    return null;
  }

  const priorProbs = state.candidates.map((c) => c.probMicro);
  const currentHFloat = entropyBitsFloat(priorProbs);
  const currentEntropyMillibits = jsRound(currentHFloat * 1000.0);

  let bestQuestion: RectificationQuestion | null = null;
  let bestExpectedPostMillibits = currentEntropyMillibits;
  let bestGainMillibits = -1;
  let bestGainMicrobits = -1;

  for (const q of eligible) {
    const colMatrix = buildNormalizedColumnMatrix(q);
    let expectedPostHFloat = 0.0;

    for (let o = 0; o < q.options.length; o++) {
      const optRow = colMatrix[o]!;
      let marginalPico = 0n;
      const unnormWeights: bigint[] = [];

      for (const cand of state.candidates) {
        const lMicro = BigInt(optRow[cand.shichenBranch]!);
        const wPico = BigInt(cand.probMicro) * lMicro;
        unnormWeights.push(wPico);
        marginalPico += wPico;
      }

      if (marginalPico > 0n) {
        const postMicro = normalizeMicroProbs(unnormWeights);
        const postH = entropyBitsFloat(postMicro);
        const pOption = Number(marginalPico) / 1_000_000_000_000.0;
        expectedPostHFloat += pOption * postH;
      }
    }

    const expectedPostMillibits = jsRound(expectedPostHFloat * 1000.0);
    const gainMillibits = Math.max(0, currentEntropyMillibits - expectedPostMillibits);
    const gainMicrobits = Math.max(0, jsRound((currentHFloat - expectedPostHFloat) * 1_000_000.0));

    const isBetter =
      bestQuestion === null ||
      gainMillibits > bestGainMillibits ||
      (gainMillibits === bestGainMillibits && gainMicrobits > bestGainMicrobits) ||
      (gainMillibits === bestGainMillibits &&
        gainMicrobits === bestGainMicrobits &&
        cmpStr(q.id, bestQuestion.id) < 0);

    if (isBetter) {
      bestQuestion = q;
      bestExpectedPostMillibits = expectedPostMillibits;
      bestGainMillibits = gainMillibits;
      bestGainMicrobits = gainMicrobits;
    }
  }

  if (!bestQuestion) return null;

  const canonicalQuestion: RectificationQuestion = {
    id: bestQuestion.id,
    category: bestQuestion.category,
    ageCohort: bestQuestion.ageCohort ?? null,
    minAge: bestQuestion.minAge ?? null,
    maxAge: bestQuestion.maxAge ?? null,
    promptVi: bestQuestion.promptVi,
    options: bestQuestion.options.map((o) => ({ id: o.id, labelVi: o.labelVi })),
    likelihoodMatrixMicro: bestQuestion.likelihoodMatrixMicro,
  };

  return {
    question: canonicalQuestion,
    questionId: bestQuestion.id,
    currentEntropyMillibits,
    expectedPosteriorEntropyMillibits: bestExpectedPostMillibits,
    expectedInfoGainMillibits: bestGainMillibits,
  };
}

export function answerQuestion(
  state: RectificationState,
  questionId: string,
  answerValue: string,
  questionBank: readonly RectificationQuestion[] = PUBLIC_RECTIFICATION_QUESTIONS,
): RectificationState {
  validateQuestionBank(questionBank);

  const question = questionBank.find((q) => q.id === questionId);
  if (!question) {
    throw new Error(`Rectification question '${questionId}' not found in question bank`);
  }

  const optIndex = question.options.findIndex((o) => o.id === answerValue);
  if (optIndex < 0) {
    throw new Error(`Invalid option '${answerValue}' for rectification question '${questionId}'`);
  }

  const colMatrix = buildNormalizedColumnMatrix(question);
  const optRow = colMatrix[optIndex]!;

  const unnormWeights: bigint[] = state.candidates.map(
    (c) => BigInt(c.probMicro) * BigInt(optRow[c.shichenBranch]!),
  );
  const postMicro = normalizeMicroProbs(unnormWeights);

  const newCandidates: RectificationCandidate[] = state.candidates.map((c, idx) => ({
    shichenBranch: c.shichenBranch,
    shichenBranchVi: c.shichenBranchVi,
    probMicro: postMicro[idx]!,
  }));

  const entropyBeforeMillibits = state.entropyMillibits;
  const entropyAfterMillibits = computeEntropyMillibits(postMicro);

  const askedQuestionIds = state.askedQuestionIds.includes(questionId)
    ? [...state.askedQuestionIds]
    : [...state.askedQuestionIds, questionId];

  const answers = [
    ...state.answers,
    {
      questionId,
      optionId: answerValue,
      entropyBeforeMillibits,
      entropyAfterMillibits,
    },
  ];

  const { top1ProbMicro, top2ProbMicro, topBranch } = summarizeTopTwo(newCandidates);
  const locked = isBayesianLocked(top1ProbMicro, top2ProbMicro);

  const askedSet = new Set(askedQuestionIds);
  const remainingCount = questionBank.filter(
    (q) => !askedSet.has(q.id) && isQuestionEligibleForAge(q, state.userAge),
  ).length;

  let status: RectificationState['status'];
  let lockedShichenBranch: number | null = null;
  if (locked) {
    status = 'LOCKED';
    lockedShichenBranch = topBranch;
  } else if (answers.length >= state.maxQuestions || remainingCount === 0) {
    status = 'INVARIANT_INTERSECTION';
  } else {
    status = 'ACTIVE';
  }

  return {
    schemaVersion: '1.0.0',
    status,
    candidates: newCandidates,
    entropyMillibits: entropyAfterMillibits,
    askedQuestionIds,
    answers,
    maxQuestions: state.maxQuestions,
    userAge: state.userAge,
    lockedShichenBranch,
    top1ProbMicro,
    top2ProbMicro,
  };
}

function isWeightedReportEntry(
  item: SolverReportIR | WeightedCandidateReport,
): item is WeightedCandidateReport {
  return 'report' in item && 'probMicro' in item;
}

export function computeInvariantIntersection(
  candidateReports: readonly (SolverReportIR | WeightedCandidateReport)[],
  bazi: BaziChartIR,
  probsOrState?: readonly number[] | RectificationState | undefined,
): InvariantIntersectionReport {
  let survivingReports: SolverReportIR[] = [];
  let survivingBranches: number[] = [];

  if (candidateReports.length > 0 && isWeightedReportEntry(candidateReports[0]!)) {
    const weighted = candidateReports as readonly WeightedCandidateReport[];
    const filtered = weighted.filter((w) => w.probMicro >= SURVIVING_THRESHOLD_MICRO);
    const chosen = filtered.length > 0 ? filtered : [weighted.reduce((a, b) => (b.probMicro > a.probMicro ? b : a))];
    survivingReports = chosen.map((w) => w.report);
    survivingBranches = chosen
      .map((w, idx) => (w.shichenBranch !== undefined ? w.shichenBranch : idx))
      .sort((a, b) => a - b);
  } else {
    const plainReports = candidateReports as readonly SolverReportIR[];
    if (probsOrState === undefined) {
      survivingReports = [...plainReports];
      survivingBranches = plainReports.map((_, idx) => idx);
    } else if (Array.isArray(probsOrState)) {
      const probs = probsOrState as readonly number[];
      const indices: number[] = [];
      for (let i = 0; i < plainReports.length; i++) {
        if ((probs[i] ?? 0) >= SURVIVING_THRESHOLD_MICRO) {
          indices.push(i);
        }
      }
      if (indices.length === 0 && plainReports.length > 0) {
        let bestIdx = 0;
        for (let i = 1; i < plainReports.length; i++) {
          if ((probs[i] ?? 0) > (probs[bestIdx] ?? 0)) bestIdx = i;
        }
        indices.push(bestIdx);
      }
      survivingReports = indices.map((i) => plainReports[i]!);
      survivingBranches = indices;
    } else {
      const rectState = probsOrState as RectificationState;
      const indices: number[] = [];
      const branches: number[] = [];
      for (let i = 0; i < plainReports.length && i < rectState.candidates.length; i++) {
        const cand = rectState.candidates[i]!;
        if (cand.probMicro >= SURVIVING_THRESHOLD_MICRO) {
          indices.push(i);
          branches.push(cand.shichenBranch);
        }
      }
      if (indices.length === 0 && plainReports.length > 0 && rectState.candidates.length > 0) {
        let bestIdx = 0;
        for (let i = 1; i < Math.min(plainReports.length, rectState.candidates.length); i++) {
          if (rectState.candidates[i]!.probMicro > rectState.candidates[bestIdx]!.probMicro) {
            bestIdx = i;
          }
        }
        indices.push(bestIdx);
        branches.push(rectState.candidates[bestIdx]!.shichenBranch);
      }
      survivingReports = indices.map((i) => plainReports[i]!);
      survivingBranches = branches.sort((a, b) => a - b);
    }
  }

  let invariantNodes: ProvenanceNode[] = [];
  let invariantClaimsVi: string[] = [];

  if (survivingReports.length > 0) {
    const firstReport = survivingReports[0]!;
    const commonNodeIds = new Set(firstReport.nodes.map((n) => n.nodeId));
    for (let i = 1; i < survivingReports.length; i++) {
      const ids = new Set(survivingReports[i]!.nodes.map((n) => n.nodeId));
      for (const id of Array.from(commonNodeIds)) {
        if (!ids.has(id)) commonNodeIds.delete(id);
      }
    }

    invariantNodes = firstReport.nodes
      .filter((n) => commonNodeIds.has(n.nodeId))
      .sort((a, b) => (a.stratum !== b.stratum ? a.stratum - b.stratum : cmpStr(a.nodeId, b.nodeId)));

    const commonClaims = new Set(firstReport.nodes.map((n) => n.claimVi));
    for (let i = 1; i < survivingReports.length; i++) {
      const claims = new Set(survivingReports[i]!.nodes.map((n) => n.claimVi));
      for (const cl of Array.from(commonClaims)) {
        if (!claims.has(cl)) commonClaims.delete(cl);
      }
    }

    const orderedClaims: string[] = [];
    const seenClaims = new Set<string>();
    for (const node of firstReport.nodes) {
      if (commonClaims.has(node.claimVi) && !seenClaims.has(node.claimVi)) {
        seenClaims.add(node.claimVi);
        orderedClaims.push(node.claimVi);
      }
    }
    invariantClaimsVi = orderedClaims;
  }

  return {
    schemaVersion: '1.0.0',
    mode: 'INVARIANT_INTERSECTION',
    survivingCandidateCount: survivingReports.length,
    survivingBranches,
    invariantNodes,
    invariantClaimsVi,
    invariantBaziPillars: {
      yearPillar: bazi.yearPillar.pillar,
      monthPillar: bazi.monthPillar.pillar,
      dayPillar: bazi.dayPillar.pillar,
    },
  };
}
