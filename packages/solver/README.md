# `sovana-solver`

Zero-dependency TypeScript/ESM rule solver, Bayesian birth-hour rectifier, and 2-chart *Hợp Bàn* synastry engine (`Node.js >= 22` & Browser) for **SOVANA**.

- **Source Repository:** [https://github.com/sovana-lab/sovana](https://github.com/sovana-lab/sovana)
- **Live Reference App:** [https://vanmenh-tuvi.vercel.app](https://vanmenh-tuvi.vercel.app)
- **MCP Server:** `npx -y sovana-mcp@0.3.1`

---

## Install

```bash
npm install sovana-solver sovana-kernel sovana-geo-time
# or
pnpm add sovana-solver sovana-kernel sovana-geo-time
```

*(Note: Python `sovana` on PyPI is currently pending (`HTTP 404`); use TypeScript `sovana-solver` or build Python `sovana` from `https://github.com/sovana-lab/sovana`.)*

---

## Key Capabilities

- **Church-Rosser Confluent Rule DAG (`evaluateRulesDAG`):** Stratified forward-chaining evaluation over `72` clean-room rules (`nam-phai`, `toan-thu`, `bac-phai-phi-tinh`, `bazi`, `liuyao`, `cross`) including Phi Tinh AST ops and 7 V2-M2 Bát Tự / Lục Hào AST ops, with paraconsistent conflict tracking (`CROSS_SILO` and `INTRA_SILO_PARACONSISTENT`).
- **Shannon-Entropy Anti-Barnum Bayesian Birth-Hour Rectifier (`selectNextQuestion`, `answerQuestion`, `computeInvariantIntersection`):** Ranks candidate Shichen hours by expected information gain (`millibits`), locks when posterior exceeds `0.80` (with `>= 3.0×` ratio vs runner-up), and degrades safely to `INVARIANT_INTERSECTION` mode without leaking unconfirmed hour branches.
- **3-Mode 2-Chart *Hợp Bàn* Synastry (`evaluateHopBan`):** Evaluates Marriage (`HON_NHAN`), Business Co-founder (`HOP_TAC`), and Parent–Child (`CHA_ME_CON_CAI`) compatibility across 5 deterministic pillars plus cross-chart Phi Hóa flights (`A → B` and `B → A`) and BaZi element complementarity.
- **Bundle Footprint:** `24,790 B` gzipped ESM (`0` third-party runtime dependencies).

---

## Usage

```ts
import { normalizeBirthTemporal, sha256Canonical } from 'sovana-geo-time';
import { compileChartIR } from 'sovana-kernel';
import { evaluateHopBan } from 'sovana-solver';

const chartA = compileChartIR({
  temporal: normalizeBirthTemporal({
    year: 1992,
    month: 3,
    day: 9,
    hour: 10,
    minute: 0,
    location: 'Hà Nội',
  }),
  gender: 'male',
  targetYear: 2026,
});

const chartB = compileChartIR({
  temporal: normalizeBirthTemporal({
    year: 1994,
    month: 9,
    day: 21,
    hour: 16,
    minute: 0,
    location: 'Đà Nẵng',
  }),
  gender: 'female',
  targetYear: 2026,
});

const report = evaluateHopBan(chartA, chartB, {
  silo: 'nam-phai',
  labelA: 'Founder A',
  labelB: 'Founder B',
  targetYear: 2026,
});

console.log({
  sha256: sha256Canonical(report),
  honNhanScore: report.honNhan.totalScore,
  hopTacScore: report.hopTac.totalScore,
  chaMeConCaiScore: report.chaMeConCai.totalScore,
  flights: report.crossPhiHoaFlights.length,
});
```

---

## License

AGPL-3.0-only (clean-room; non-commercial share-alike (NC-SA) corpora strictly excluded; Commercial Dual-License & Trademark Policy apply) — [https://github.com/sovana-lab/sovana/blob/main/LICENSE](https://github.com/sovana-lab/sovana/blob/main/LICENSE)
