# SOVANA Public Verification & Cross-Engine Benchmark

> **Methodological Principle (Epistemic Honesty):**
> Deterministic computation (`RFC 8785 SHA-256`) proves **reproducibility and rule traceability** — it does **not** by itself prove that any single astrological school's interpretive claim is an empirical law of nature. SOVANA therefore separates verification strictly into **three independent tiers**:

| Verification Tier | What It Proves | What It Does **NOT** Claim |
|---|---|---|
| **Tier 1 — Astronomical & Calendar Foundation** | Mathematical accuracy against NASA JPL `DE440s`, historical Vietnam timezones, and civil/solar conversions | Does not validate interpretive astrology |
| **Tier 2 — School Rule Parity & Provenance** | Faithful, isolated implementation of each school's published placement rules (`nam-phai`, `toan-thu`, `bac-phai-phi-tinh`), cross-checked against independent engines | Does not claim one school is "truer" than another |
| **Tier 3 — Interpretation & Empirical Research** | Every interpretive statement traces back to explicit stars, palaces, rules, and classical sources (`X-Ray Inspector`) | Does not claim predictive certainty; empirical correlation requires independent longitudinal studies |

---

## Tier 1 — Astronomical, Calendar & Timezone Verification

| Suite | Scope | Mismatches | Measured Result / Evidence |
|---|---|---:|---|
| **Western JPL `DE440s` Oracle (`SVNEPH02`)** | `1,024` natal/transit/polar vectors (19 bodies, 9 house systems) | **`0`** | Max body error **`0.369″`**, max angle error **`0.009″`**, `0.843 ms/chart` (Node WASM) |
| **Full Civil-Day Solar ↔ Lunar Sweep (`1900–2100`)** | `73,414` days (`146,828` VN `UTC+7` + CN `UTC+8` checks) | **`0`** | **`2,874`** VN↔CN divergent civil days automatically flagged |
| **Independent BaZi Convention Probes ([Jade Almanac CC0](https://jadealmanac.com/bazi-calculator/conventions))** | `13` fixed birth probes (Li Chun, Late Zi, Kashgar/Beijing solar correction, China 1986–1991 DST) across TS, Python & Rust | **`0`** | [`jade-almanac-probes.test.ts`](./packages/geo-time/tests/jade-almanac-probes.test.ts) · [`test_jade_almanac_probes.py`](./python/sovana/tests/test_jade_almanac_probes.py) · [`jade_almanac_probes.rs`](./rust/crates/sovana-geo-time/tests/jade_almanac_probes.rs) |
| **Adversarial Geo-Time Lockstep (`TS ↔ Python`)** | `10,000` edge-case vectors (pre-1975 17th-parallel RVN/DRV, `63 ↔ 34` GIS) | **`0`** | `0.079 ms/op` (Win CI) · `0.0957 ms/op` (Ubuntu CI) |

---

## Tier 2 — Cross-Engine Parity & Multi-School Audit

Reproduced locally via `node scripts/run-benchmark.mjs` (Node.js v24, `sovana@0.5.0`):

### 2.1 Independent Cross-Engine Parity (`SOVANA Toàn Thư` vs `iztro@2.5.8`)
Tested across **`116`** non-leap standard civil charts (`1955–2023`, `CN_UTC8`, both genders, all daytime/evening shichens):

| Metric | Matched / Tested | Parity Rate |
|---|---:|---:|
| **Mệnh Palace Branch (`menhBranch`)** | `116 / 116` | **100.0%** |
| **Thân Palace Branch (`thanBranch`)** | `116 / 116` | **100.0%** |
| **All 14 Major Stars Placement (`Tử Vi` & `Thiên Phủ` chains)** | `116 / 116` | **100.0%** |

> *Why non-leap civil `CN_UTC8`?* `iztro` implements Chinese `UTC+8` Toàn Thư conventions without Vietnam `Quyết định 121-CP` (`UTC+7`) or pre-1975 RVN/DRV historical timezone regimes. Aligning calendar mode isolates pure star-placement math from intentional regional calendar forks.

### 2.2 Stratified Multi-School Benchmark (`240` charts, `1905–2095`, `VN_HISTORICAL`)

| Metric | Measured Value | Significance |
|---|---:|---|
| **RFC 8785 SHA-256 Determinism** | **`240 / 240` (`0` mismatches)** | Bit-exact repeatability across runs |
| **Combined Throughput (`geo-time` + `Nam Phái` + `Toàn Thư` + `BaZi` + `I-Ching`)** | **`2.46 ms/chart`** (`1,180.7 ms` / 480 compilations) | Sub-3ms full multi-system compilation |
| **VN `UTC+7` vs CN `UTC+8` Lunar Divergences Flagged** | **`8 / 240` (`3.3%`)** | Explicitly surfaced in `empiricalForks.isLunarDivergentVnCn` |
| **Tứ Hóa Cross-School Forks (`Nam Phái` vs `Toàn Thư`)** | **`55 / 240` (`22.9%`)** | Explicitly surfaced in `empiricalForks.hasSihuaFork` (Can Mậu / Canh / Nhâm / Quý) |
| **Isolated School Star-Ring Differences** | **`240 / 240` (`100%`)** | Nam Phái & Toàn Thư never silently blended |

### 2.3 Large-Scale Structural Invariants & Confluence

| Suite | Scope | Mismatches | Evidence |
|---|---|---:|---|
| **Full-Stack Polyglot Lockstep (`TS ↔ Python`)** | `1,200` full charts + `120` Phi Tinh + `20` Trạch Nhật + `36` Hợp Bàn pairs | **`0`** | [`tests/golden/verify_full_stack_lockstep.mjs`](./tests/golden/verify_full_stack_lockstep.mjs) |
| **Empirical Rarity & Unreachability Audit** | `100,000` charts (`1900–2100`) | **`0`** | `7/7` invariants pass; `5` mathematically unreachable Toàn Thư patterns proven (`0` hits) |
| **Church-Rosser Rule-Order Confluence** | `100` random rule permutations | **`0`** | Identical RFC 8785 SHA-256 digest regardless of evaluation order |

---

## Tier 3 — Transparency & Limitations

1. **Late-Tý (`23:00–23:59`) Convention:** Vietnamese Tử Vi software (`tuvi.vn`, `lasotuvi`) advances the lunar day at `23:00` (`lateZiPolicy: 'next-day'`), while some Chinese BaZi schools keep the civil day until `00:00` (`current-day`). SOVANA exposes `lateZiPolicy` explicitly rather than hiding the choice.
2. **True Solar Time vs Civil Clock:** Default civil clock time (`timeMode: 'civil'`) matches Vietnamese user expectation; True Solar Time (`timeMode: 'true-solar'`) is always computed alongside and flagged whenever civil and solar shichens diverge.
3. **Zero-Hallucination Scope:** "Zero hallucination" applies strictly to **deterministic astronomical, calendar, and star-placement computation** returned by SOVANA MCP tools. When an external LLM (ChatGPT, Claude, Gemini) narrates prose from SOVANA output, prose quality remains bounded by the host LLM following SOVANA's grounded JSON/Markdown.

---

## Reproduce Locally

```bash
# 1. Build TypeScript packages
pnpm build

# 2. Run reproducible multi-school + iztro cross-engine benchmark
node scripts/run-benchmark.mjs

# 3. Run full unit & cross-runtime SHA-256 lockstep verification
pnpm test
pnpm verify:lockstep
```
