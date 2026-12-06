# `sovana-kernel`

Zero-dependency TypeScript/ESM symbolic compiler (`Node.js >= 22` & Browser) for **Zi Wei Dou Shu (*Tử Vi Đẩu Số*)**, **BaZi Four Pillars (*Tứ Trụ Bát Tự*)**, and **64-Hexagram Chu Dịch (*Mai Hoa* & *Tăng San Bốc Dịch* *Lục Hào*)**.

- **Source Repository:** [https://github.com/sovana-lab/sovana](https://github.com/sovana-lab/sovana)
- **Live Reference App:** [https://vanmenh-tuvi.vercel.app](https://vanmenh-tuvi.vercel.app)
- **MCP Server:** `npx -y sovana-mcp@0.2.2`
- **Support Free Open-Source MIT Work:** [https://ko-fi.com/vanmenhtuvi](https://ko-fi.com/vanmenhtuvi)

---

## Install

```bash
npm install sovana-kernel sovana-geo-time
# or
pnpm add sovana-kernel sovana-geo-time
```

*(Note: Python `sovana` on PyPI is currently pending (`HTTP 404`); use TypeScript `sovana-kernel` or build Python `sovana` from `https://github.com/sovana-lab/sovana`.)*

---

## Key Capabilities

- **3-School Zi Wei Isolation:** Compiles Vietnamese *Nam Phái* (`nam-phai`: **`105` natal stars** — `14` major + `91` minor/ring/sha — plus **`9` Lưu Niên transit stars**), *Toàn Thư* (`toan-thu`: **`104` natal stars**), and **`bac-phai-phi-tinh`** (12×12 *Phi Cung* matrix, *Tự Hóa Ly Tâm / Hướng Tâm / Song Tự Hóa*, *Lai Nhân Cung Thể/Dụng*) side-by-side without silent mixing, surfacing explicit `empiricalForks`.
- **Multi-Layer Tứ Hóa & `42+8` Classical Patterns:** Supports `analyzeZiweiMultiLayerSihua` (`gengVariant`, `nhamVariant`, *Đồng Hạn*, *Lưu Nhật / Lưu Thời*), `detectStructuredPatterns` (`42` patterns), and `detectDinhTapCuc` (`8` *Định Tạp Cục* rules).
- **Full Bát Tự Engine & *Cùng Thông Bảo Giám*:** Computes Four Pillars, hidden stems, Ten Gods, quantitative Day Master strength (`bps`), `10` *Đại Vận* cycles (100 years), *Thần Sát*, stem/branch interactions (*Ngũ Hợp*, *Lục Hợp*, *Tam Hợp / Tam Hội*, *Lục Xung*, *Tam Hình*, *Lục Hại*, *Tương Phá*), *Đắc Lệnh/Đắc Địa/Đắc Trợ* & *Tòng Cách* breakdown, unified *Dụng Thần* synthesis (*Phù Ức + Điều Hậu + Thông Quan*), optional *Lưu Niên/Lưu Nguyệt*, and Köppen climate audit notes.
- **64-Hexagram Chu Dịch (*Tăng San Bốc Dịch*):** Supports deterministic *Mai Hoa* (`castDivinationAtInstant`) and 6-coin *Lục Hào* (`castLiuyaoChart`) with Nạp Giáp, Lục Thân, Lục Thú, Thế/Ứng, *Dụng/Nguyên/Kỵ/Cừu Thần* analysis, *Chân/Giả Tuần Không*, *Ám Động / Nhật Phá / Động Tán*, 10-way moving-line transformations, *Phục Thần* (`HUU_DUNG`/`VO_DUNG`), and hexagram structural diagnostics.
- **Bundle Size & Speed:** `25,486 B` gzipped ESM (`0` third-party runtime dependencies); `0.1161 ms/op` chart compilation with `0` TS↔Python SHA-256 drift.

---

## Usage

```ts
import { normalizeBirthTemporal, sha256Canonical } from 'sovana-geo-time';
import {
  analyzeZiweiMultiLayerSihua,
  compileChartIR,
  detectStructuredPatterns,
} from 'sovana-kernel';

const temporal = normalizeBirthTemporal({
  year: 1990,
  month: 6,
  day: 15,
  hour: 14,
  minute: 30,
  location: 'Hà Nội',
  calendarMode: 'VN_HISTORICAL',
});

const chart = compileChartIR({ temporal, gender: 'male', targetYear: 2026 });
const patterns = detectStructuredPatterns(chart.ziweiNamPhai);
const sihua = analyzeZiweiMultiLayerSihua(chart.ziweiNamPhai, temporal, { targetYear: 2026 });

console.log({
  chartSha256: sha256Canonical(chart),
  hasSihuaFork: chart.empiricalForks.hasSihuaFork,
  patterns: patterns.map((p) => p.nameVi),
  luuNienSihua: sihua.luuNienSihua,
});
```

---

## License

MIT (clean-room; non-commercial share-alike (NC-SA) corpora strictly excluded) — [https://github.com/sovana-lab/sovana/blob/main/LICENSE](https://github.com/sovana-lab/sovana/blob/main/LICENSE)
