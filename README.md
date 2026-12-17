<p align="center">
  <img src="./brand/sovana-logo.svg" alt="SOVANA" width="560" />
</p>

<p align="center">
  <strong>Zero-Dependency Astronomical Ephemeris (NASA JPL DE440s), Bi-Temporal Vietnam GIS (63↔34), Multi-System Symbolic Kernel, MCP Server &amp; Cross-Harness Agent Plugin</strong><br/>
  <a href="https://github.com/sovana-lab/sovana/actions/workflows/ci.yml"><img src="https://github.com/sovana-lab/sovana/actions/workflows/ci.yml/badge.svg" alt="Polyglot Lockstep CI" /></a>
  <a href="./LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-blue.svg" alt="AGPL-3.0-only License" /></a>
  <a href="./TRADEMARK.md"><img src="https://img.shields.io/badge/trademark-SOVANA%E2%84%A2-D9381E.svg" alt="Trademark Policy" /></a>
  <a href="https://www.npmjs.com/package/sovana-mcp"><img src="https://img.shields.io/npm/v/sovana-mcp?color=10B981&label=npm%20sovana-mcp" alt="npm sovana-mcp" /></a>
  <img src="https://img.shields.io/badge/TypeScript-ESM%20%2B%20Browser-3178C6.svg" alt="TypeScript" />
  <img src="https://img.shields.io/badge/Python-3.11%2B-3776AB.svg" alt="Python 3.11+" />
</p>

<p align="center">
  <strong>Live Free Community App:</strong> <a href="https://vanmenh-tuvi.vercel.app">vanmenh-tuvi.vercel.app</a> ·
  <strong>MCP:</strong> <code>npx -y sovana-mcp@0.8.0</code> ·
  <strong>Community:</strong> <a href="https://github.com/sovana-lab/sovana/discussions">Discussions</a> ·
  <strong>License:</strong> <a href="./LICENSE">AGPL-3.0-only</a> · <a href="./TRADEMARK.md">Trademark</a> · <a href="./NOTICE">Commercial</a>
</p>

<p align="center">
  <a href="https://www.youtube.com/watch?v=or415NS4cik" title="Watch the 60s SOVANA × VẬN MỆNH Ecosystem Tour on YouTube">
    <img src="https://img.youtube.com/vi/or415NS4cik/maxresdefault.jpg" alt="Watch the 60s SOVANA × VẬN MỆNH Ecosystem Intro Video on YouTube" width="780" />
  </a>
  <br />
  <sub>▶ <strong>60s Ecosystem Walkthrough:</strong> <a href="https://www.youtube.com/watch?v=or415NS4cik">Watch on YouTube</a></sub>
</p>

---

## Why SOVANA?

LLMs cannot reliably compute lunisolar dates, solar terms, historical timezones, or star placements — and most existing East Asian calendar libraries hardcode `UTC+8` (Beijing) or flat `GMT+7`, silently breaking Vietnamese historical and astronomical edge cases:

| Real-World Edge Case | Typical Calendar / Horoscope Library | SOVANA (`sovana-*` · `sovana`) |
|---|---|---|
| **Pre-1975 South Vietnam births** (`1960–1975` RVN `UTC+8` vs DRV `UTC+7`, `1945 UTC+9`) | Hardcodes `UTC+7` → shifts night births by 1 shichen (wrong Mệnh palace) | Statutory historical timezone regime resolver split along the 17th parallel |
| **VN `UTC+7` (`Quyết định 121-CP`) vs CN `UTC+8` lunar divergences** (`1968`, `1985`, `2007`, `2030`) | Treats Beijing lunar calendar as Vietnam lunar calendar | Dual-calendar NASA JPL **`DE440s`** ephemeris (`58,904 B` / `58.9 KB` binary, `73,414` days `1900–2100`), automatically flags `2,874` divergent days |
| **Vietnam 2025 Administrative Merger** (`Nghị quyết 202/2025/QH15`: `63 → 34` provinces) | Unmapped or stale province list | Bidirectional GIS: **63 legacy provinces (696 legacy districts) ↔ 34 post-2025 provinces** + `26` historical aliases (`Sài Gòn`, `Gia Định`, `Hà Tây`) + `24` special zones |
| **True Solar Time & Geodesics** | Uses civil clock time directly | Meeus Equation of Time + longitude meridian offset + WGS-84 Vincenty geodesic azimuth |
| **Cross-School Integrity** | Mixes Vietnamese *Nam Phái*, *Toàn Thư*, and *Phi Tinh* rules silently | Compiles isolated `nam-phai` (`105` natal stars: `14` major + `91` auxiliary/ring/sha, plus `9` Lưu Niên transit stars), `toan-thu` (`105` natal + `9` Lưu Niên stars), & **`bac-phai-phi-tinh`** (`104` natal + `9` Lưu Niên stars, 12×12 *Phi Cung*, *Tự Hóa Ly Tâm/Hướng Tâm*, *Lai Nhân Cung Thể/Dụng*) with explicit `empiricalForks` |
| **AI Thầy Số & Hallucination Control** | Prompts ask LLM to calculate dates/stars or guess twin charts blindly | First-class zero-dependency **MCP server (`npx -y sovana-mcp@0.8.0` TS stdio & native Rust `sovana-mcp`: `16` tools; public Remote HTTP `https://vanmenh-tuvi.vercel.app/api/mcp`: `17` stateless Zero-PII tools)**, **6 Thầy Số Agent Skills**, **6 Slash Commands**, **2 Specialist Subagents**, opt-in `--sync-context` CLI & RFC 8785 SHA-256 digests |

---

## Quickstart 1: Zero-Install Remote MCP URL or `npx -y sovana-mcp@0.8.0`

**Fastest way (ChatGPT Free/Plus, Claude.ai Web, Cursor, VS Code — zero Node.js required):**
Paste **`https://vanmenh-tuvi.vercel.app/api/mcp`** (Authentication: `None` / Streamable HTTP, `v1.0.0`, `17` stateless Zero-PII tools) into ChatGPT Plugins or Claude Custom Connectors — see 1-click links at **[vanmenh-tuvi.vercel.app/agents](https://vanmenh-tuvi.vercel.app/agents)**.

SOVANA also ships as a **Cross-Harness Agent Plugin** — one canonical source of **Skills**, **Slash Commands**, **Specialist Subagents**, **Operating Rules**, and **local stdio MCP Tools** (`npx -y sovana-mcp@0.8.0`, `16` tools) with native manifests for every major AI coding harness:

| Harness | Install / Connect Command | Native Manifest |
|---|---|---|
| **Claude Code** | `/plugin marketplace add sovana-lab/sovana` then `/plugin install sovana` | `.claude-plugin/marketplace.json`, `.claude-plugin/plugin.json`, `.mcp.json` |
| **Any Agent (`skills.sh`)** | `npx skills add sovana-lab/sovana` | `skills/*/SKILL.md` |
| **Gemini CLI** | `gemini extensions install https://github.com/sovana-lab/sovana` | `gemini-extension.json`, `GEMINI.md` |
| **Antigravity** | Install plugin from `https://github.com/sovana-lab/sovana` or configure `mcp_config.json` | `plugin.json`, `mcp_config.json`, `rules/AGENTS.md` |
| **Cursor** | Install plugin from `.cursor-plugin/plugin.json` or use `.mcp.json` | `.cursor-plugin/plugin.json`, `.mcp.json` |
| **OpenCode** | Clone/open repo (auto-loads `opencode.json` + `AGENTS.md`) | `opencode.json`, `AGENTS.md` |
| **OpenAI Codex** | Reads `AGENTS.md` + `skills/` natively; add 3-line `[mcp_servers.sovana]` block below | `AGENTS.md`, `skills/*/SKILL.md` |

### Standalone MCP Config (`npx -y sovana-mcp`)

Supported across **Claude** (Desktop & Code), **Cursor**, **VS Code** (`.vscode/mcp.json`), **Windsurf**, **Antigravity**, **Gemini CLI**, **Continue**, **OpenCode**, **Codex**, **Goose**, **Zed**, **Cline**, and **Roo Code** — see complete copy-paste configs in [`docs/CLIENT_SETUP_GUIDES.md`](./docs/CLIENT_SETUP_GUIDES.md), [`packages/mcp/README.md`](./packages/mcp/README.md), and the [Interactive AI Agents & MCP Guide](https://vanmenh-tuvi.vercel.app/agents).

<details open>
<summary><strong>Claude Desktop / Cursor / Windsurf / Antigravity (JSON)</strong></summary>

```json
{
  "mcpServers": {
    "sovana": {
      "command": "npx",
      "args": ["-y", "sovana-mcp"]
    }
  }
}
```
</details>

<details>
<summary><strong>VS Code (<code>.vscode/mcp.json</code>) &amp; Continue (<code>~/.continue/mcpServers/sovana.yaml</code>)</strong></summary>

VS Code (`.vscode/mcp.json`):

```json
{
  "servers": {
    "sovana": {
      "type": "stdio",
      "command": "npx",
      "args": ["-y", "sovana-mcp"]
    }
  }
}
```

Continue (`~/.continue/mcpServers/sovana.yaml`):

```yaml
name: sovana
version: 0.8.0
schema: v1
mcpServers:
  - name: sovana
    command: npx
    args:
      - -y
      - sovana-mcp
```
</details>

<details>
<summary><strong>Claude Code CLI, Gemini CLI &amp; OpenAI Codex CLI</strong></summary>

```bash
# Claude Code
claude mcp add sovana -- npx -y sovana-mcp

# Gemini CLI (native extension + MCP)
gemini extensions install https://github.com/sovana-lab/sovana

# Opt-in redacted session context preview (dry-run; never writes without --apply + SOVANA_DOSSIER_DIR)
npx -y sovana-mcp@0.8.0 --sync-context --source all --days 30 --dry-run
```

```toml
# OpenAI Codex (~/.codex/config.toml)
[mcp_servers.sovana]
command = "npx"
args = ["-y", "sovana-mcp"]
```
</details>

<details>
<summary><strong>Run From Local Source (Without npm Registry)</strong></summary>

```bash
git clone https://github.com/sovana-lab/sovana.git
cd sovana
pnpm install && pnpm build
node packages/mcp/dist/cli.js --version
```

Point your MCP client `command` to `node` and `args` to `["/absolute/path/to/sovana/packages/mcp/dist/cli.js"]`.
</details>

### Bundled Agent Capabilities

| Layer | Included Components |
|---|---|
| **6 Specialist Skills (`skills/`)** | `thay-tu-vi` (3-Stage Master Consultation across Nam Phái `105` natal + `9` Lưu Niên stars, Toàn Thư & Bắc Phái Phi Tinh) · `thay-dinh-gio` (12-Candidate Bayesian Birth-Hour Rectification) · `thay-bat-tu` (Four Pillars & *Cùng Thông Bảo Giám* Điều Hậu) · `thay-gieo-que` (64-hexagram Chu Dịch & Lục Hào) · `thay-hop-ban` (3-mode 2-chart Synastry) · `thay-nghiem-ly` (Retrodictive Verification & Opt-In Destiny Memory) |
| **6 Slash Commands (`commands/`)** | `/tu-vi` · `/dinh-gio` · `/bat-tu` · `/gieo-que` · `/hop-ban` · `/nghiem-ly` |
| **2 Specialist Subagents (`agents/`)** | `sovana-diviner` (multi-system chart reading) · `sovana-rectifier` (ambiguous shichen & pre-1975 timezone rectification) |
| **16 Local MCP Tools (`sovana-mcp` TS & Rust)** | `resolve_vietnam_location` · `convert_vietnam_calendar` · `compile_ziwei_chart` · `compile_bazi_chart` · `cast_iching_hexagram` · `cast_qimen_chart` · `compare_charts_hopban` · `find_auspicious_dates` · `sweep_past_years` · `rectify_birth_hour` · `manage_dossier` *(opt-in via `SOVANA_DOSSIER_DIR`)* · `cast_western_natal` · `compute_transits` · `compute_synastry` · `compute_profections` · `compile_jyotish_chart` |

### MCP Tool Parity (`v0.8.0`)

| Surface | Transport & Runtime | Tool Count | Tools Exposed |
|---|---|---:|---|
| **Local MCP (TS)** (`packages/mcp`, `npx -y sovana-mcp@0.8.0`) | stdio JSON-RPC 2.0 (Node `>=22` + bundled Rust/WASM) | **16** | 10 East (`resolve_vietnam_location`, `convert_vietnam_calendar`, `compile_ziwei_chart`, `compile_bazi_chart`, `cast_iching_hexagram`, `cast_qimen_chart`, `compare_charts_hopban`, `find_auspicious_dates`, `sweep_past_years`, `rectify_birth_hour`) + 1 opt-in Destiny Memory (`manage_dossier`) + 4 Western (`cast_western_natal`, `compute_transits`, `compute_synastry`, `compute_profections`) + 1 Vedic/Jyotish (`compile_jyotish_chart`) |
| **Local / Self-Hosted MCP (Rust)** (`rust/crates/sovana-mcp`) | Native `rmcp` stdio + Streamable HTTP (`/mcp`) | **16** | Exact 16-tool parity with TS `sovana-mcp` (same names, schemas, and RFC 8785 SHA-256 outputs) |
| **Remote Public MCP** (`https://vanmenh-tuvi.vercel.app/api/mcp`) | Streamable HTTP (`v1.0.0`, Auth: None / optional API key) | **17** | 6 Zi Wei & BaZi (`cast_ziwei_bazi_chart`, `inspect_ziwei_detail`, `get_grounded_reading`, `rectify_birth_hour`, `sweep_years`, `ask_ziwei_master`) + 6 Synastry/I Ching/Qi Men/Geo/Calendar (`analyze_hop_ban_synastry`, `cast_liuyao_iching`, `cast_qimen_chart`, `resolve_vietnam_location`, `convert_vietnam_calendar`, `find_auspicious_dates`) + 5 Western/Vedic (`cast_western_natal`, `compute_transits`, `compute_synastry`, `compute_profections`, `cast_vedic_chart`) — *intentionally omits `manage_dossier` to preserve strict Zero-PII statelessness* |

See [`packages/mcp/README.md`](./packages/mcp/README.md) for local package schemas, plus the [Agent Skill Blueprint](https://vanmenh-tuvi.vercel.app/skill.md) and [Interactive MCP Guide](https://vanmenh-tuvi.vercel.app/agents).

---

## Monorepo Packages

| Package | Runtime | Gzipped Size | Purpose |
|---|---|---:|---|
| [`sovana-geo-time`](./packages/geo-time) | Node.js & Browser | `22.1 KB` (`22,135 B`) | NASA JPL DE440s ephemeris (`1900–2100`), VN/CN lunisolar converter, bi-temporal `63↔34` Vietnam GIS (`696` legacy districts), historical timezones, Meeus True Solar Time, WGS-84 Vincenty, and Trạch Nhật electional engine (`12 Trực`, `28 Tú`, `Hoàng/Hắc Đạo`) |
| [`sovana-kernel`](./packages/kernel) | Node.js & Browser | `25.5 KB` (`25,495 B`) | Immutable `ChartIR` compiler: 3-silo Tử Vi (`nam-phai` `105` natal + `9` Lưu Niên stars; `toan-thu` `105` natal + `9` Lưu Niên stars; `bac-phai-phi-tinh` `104` natal + `9` Lưu Niên stars), 12×12 Phi Cung, *Tự Hóa*, *Lai Nhân Cung*, `42+8` patterns, full M1+V2-M2 Bát Tự (10 Đại Vận, *Thần Sát*, Chi/Can interactions, *Dụng Thần* synthesis, *Lưu Niên/Lưu Nguyệt*, *Điều Hậu*), and *Tăng San Bốc Dịch* Chu Dịch |
| [`sovana-solver`](./packages/solver) | Node.js & Browser | `24.8 KB` (`24,790 B`) | Stratified forward-chaining DAG rule solver (`72` sample rules, Church-Rosser confluent, incl. Phi Tinh + 7 V2-M2 Bát Tự/Lục Hào AST ops), paraconsistent conflict tracking, unified 12-palace scoring, Shannon-entropy rectifier (`[0, 120]` age-clamped), and 3-mode Hợp Bàn (`HON_NHAN`, `HOP_TAC`, `CHA_ME_CON_CAI`) |
| [`sovana-mcp`](./packages/mcp) | Node.js (`>=22`) | Zero deps | Model Context Protocol (`2025-03-26` / `2024-11-05`) stdio JSON-RPC 2.0 server (`npx -y sovana-mcp@0.8.0`) exposing 16 tools (`11` Eastern incl. QiMen & opt-in `manage_dossier` + `4` Western + `1` Vedic/Jyotish via bundled standalone Rust/WASM) & `--sync-context` CLI |
| [`sovana`](./python/sovana) | Python `>=3.11` | Pure Python + Pydantic | Bit-exact Python mirror (`0.8.0` in repo; PyPI publication pending — use local workspace install today) verified via RFC 8785 Canonical JSON SHA-256 lockstep |
| [`examples/xray-inspector`](./examples/xray-inspector) | Browser | Self-contained HTML | Standalone visual X-Ray inspector for 12-palace charts, DAG provenance graphs, and astronomical telemetry |

---

## Quickstart 2: TypeScript (`sovana-*`)

```ts
import { normalizeBirthTemporal, resolveLocation } from 'sovana-geo-time';
import { compileChartIR, detectStructuredPatterns } from 'sovana-kernel';
import { evaluateHopBan } from 'sovana-solver';

// 1. Bi-temporal Vietnam GIS (63 <-> 34 merger under Nghị quyết 202/2025/QH15)
const loc = resolveLocation('Sài Gòn');
console.log(loc.canonicalName, loc.post2025Id, loc.tzZone);
// -> Sài Gòn, tp-ho-chi-minh, VN_SOUTH_RVN

// 2. Historical pre-1975 timezone (South Vietnam UTC+8) + Meeus True Solar Time
const temporal = normalizeBirthTemporal({
  year: 1968,
  month: 5,
  day: 15,
  hour: 1,
  minute: 15,
  location: 'Sài Gòn',
  calendarMode: 'VN_HISTORICAL',
});
console.log(temporal.timezone.utcOffsetLabel, temporal.trueSolarTime.formattedTime);
// -> +08:00, 00:25:xx (exact True Solar Time via DE440s + Meeus EoT)

// 3. Compile Nam Phái (105 natal + 9 Lưu Niên stars), Toàn Thư (105 natal + 9 Lưu Niên) & Bắc Phái Phi Tinh (104 natal + 9 Lưu Niên) charts + Bazi + Structured Patterns
const chart = compileChartIR({ temporal, gender: 'male', targetYear: 2026 });
const patterns = detectStructuredPatterns(chart.ziweiNamPhai);
console.log(chart.ziweiNamPhai.cucNameVi, chart.empiricalForks.consensusMode, patterns.length);
```

---

## Quickstart 3: Python (`sovana`)

> **Installation status:** Python `sovana` (`0.8.0` in repo) is pending PyPI publication (`HTTP 404` today — `pip`/`uvx` registry install is not yet published). Today, install directly from this repository (`uv sync --all-packages` or `pip install -e ./python/sovana`), or use the zero-install Node/MCP server via `npx -y sovana-mcp@0.8.0`. See [`python/sovana`](./python/sovana) and [`packages/mcp/README.md`](./packages/mcp/README.md) for usage examples.

```python
from sovana.geo_time import normalize_birth_temporal, resolve_location, sha256_canonical
from sovana.kernel import compile_chart_ir

loc = resolve_location("Huế")
temporal = normalize_birth_temporal(
    year=1985,
    month=4,
    day=16,
    hour=10,
    minute=0,
    location="Huế",
    calendar_mode="VN_UTC7",
)

# Detects VN UTC+7 vs CN UTC+8 1985 leap-month divergence automatically
chart = compile_chart_ir(temporal=temporal, gender="female", target_year=2026)
print(chart.empirical_forks.is_lunar_divergent_vn_cn)  # True
print(sha256_canonical(temporal))  # Bit-exact match with TypeScript sovana-geo-time
```

---

## Comparison with Prior Art

SOVANA builds respectfully on ideas from open-source pioneers (`iztro`, `lunar-typescript`, `lasotuvi`, `astronomy-engine`) while focusing specifically on **astronomical determinism, Vietnam historical regimes, polyglot lockstep, and cross-harness AI agent tooling**:

| Capability | `lasotuvi` (Py) | `iztro` (TS) | `lunar-typescript` | **SOVANA (TS + Py + MCP + Plugin)** |
|---|:---:|:---:|:---:|:---:|
| NASA JPL `DE440s` binary ephemeris (`1900–2100`) | — | — | — | **Yes (`58,904 B` / `58.9 KB`)** |
| Pre-1975 Vietnam North/South historical timezones | — | — | — | **Yes** |
| VN `UTC+7` (`121-CP`) vs CN `UTC+8` divergence tracking | — | — | — | **Yes (`2,874` divergent days / `146,828` checks)** |
| Vietnam `63 ↔ 34` province GIS (`202/2025/QH15`) | — | — | — | **Yes (`696` legacy districts + `26` aliases)** |
| Multi-school Zi Wei (`Nam Phái` `105` natal + `9` Lưu Niên, `Toàn Thư` `105` natal + `9` Lưu Niên & `Bắc Phái Phi Tinh` `104` natal + `9` Lưu Niên) | Nam Phái | Toàn Thư | — | **All 3 silos + 12×12 Phi Cung** |
| Quantitative Bazi (*Cùng Thông Bảo Giám*) + 64-hex I-Ching | — | — | Bazi | **Both + Köppen climate audit** |
| Bayesian Blind Birth-Hour Rectification + DAG Solver | — | — | — | **Yes (Church-Rosser confluent)** |
| Bit-Exact TypeScript ↔ Python SHA-256 Lockstep | — | — | — | **Yes (RFC 8785 JCS)** |
| Zero-Dependency MCP Server (`npx -y sovana-mcp@0.8.0`) | — | — | — | **Yes (`16` local TS/Rust tools + `17` remote Zero-PII tools + `--sync-context`)** |
| Cross-Harness Agent Plugin (Claude / Antigravity / Codex / OpenCode / Cursor) | — | — | — | **Yes (`6` skills, `6` commands, `2` agents)** |

---

## Verified Benchmarks & Lockstep Proofs

> **Full Public Report & Methodological Boundaries:** See **[BENCHMARK.md](./BENCHMARK.md)** for the complete 3-tier verification report (Tier 1 Astronomical JPL `DE440s` `<1 arcsec` · Tier 2 **`116/116` (100%) `iztro@2.5.8` cross-engine parity** & multi-school `empiricalForks` · Tier 3 Epistemic limits — SHA-256 proves computational determinism, not predictive fate certainty). Reproduce anytime via `node scripts/run-benchmark.mjs` and `pnpm verify:lockstep`.

Every commit is verified in GitHub Actions across **Ubuntu + Windows** (`pnpm verify:lockstep`, including `v0.5.0` polyglot Rust/WASM + TS + Python CI). Summary benchmarks & lockstep suites below:

| Verification Suite | Scope | Mismatches | Measured Speed / Evidence |
|---|---|---:|---|
| Independent BaZi Convention Probes ([Jade Almanac CC0 Audit](https://jadealmanac.com/bazi-calculator/conventions)) | `13` fixed birth probes (Li Chun, Late Zi, Kashgar/Beijing solar correction, China 1986–1991 DST) across TS, Python & Rust | **`0`** | [`jade-almanac-probes.test.ts`](./packages/geo-time/tests/jade-almanac-probes.test.ts) · [`test_jade_almanac_probes.py`](./python/sovana/tests/test_jade_almanac_probes.py) · [`jade_almanac_probes.rs`](./rust/crates/sovana-geo-time/tests/jade_almanac_probes.rs) |
| Western Astrology JPL DE440s Oracle (`SVNEPH02`, 1.42 MB) | `1,024` natal/transit/polar vectors (19 bodies, 9 house systems) | **`0`** | Max body err `0.369″`, max angle err `0.009″`, `0.843 ms/chart` in Node WASM |
| Full Civil-Day Solar ↔ Lunar Sweep (`1900–2100`) | `73,414` days (`146,828` VN + CN checks) | **`0`** | TS `1.97 s` · Py `21.6 s` (README) / `1.63 s` · `14.10 s` (CI `47635574609`) |
| Adversarial Geo-Time Lockstep (`TS ↔ Py`) | `10,000` edge-case vectors | **`0`** | TS **`0.0957 ms/op`** Ubuntu CI / **`0.079 ms/op`** Win CI (`0.227 ms/op` README) |
| Full-Stack Lockstep (`geo-time` + `kernel` + `solver`) | `1,200` full charts + `+120` V2-M1 Phi Tinh + `20` V2-M3 Trạch Nhật suites (`269` days) + `36` V2-M5a 3-mode Hợp Bàn pairs (`108` evals) + `12` `[0, 120]` rectify clamp ages | **`0`** | TS `3.54 ms/vec` Ubuntu CI / `2.65 ms/vec` Win CI (`3.35 ms/vec` README) |
| Algebraic `Z12` Invariants & Kernel Throughput | `10,000` trials / `2,000` bench ops | **`0`** | **`0.0326 ms/chart`** (README) · **`0.0422 ms/op`** (Cycle 1) · **`0.0481 ms/op`** Ubuntu / **`0.0336 ms/op`** Win (CI `47635574609`) |
| Empirical Rarity & Unreachability Audit | `100,000` charts (`1900–2100`, `empirical_rarity_report.json`) | **`0`** | `7/7` invariants pass · `35` verified + `9` disputed + **`5` unreachable Toàn Thư patterns (`0` hits)** |
| Church-Rosser Rule-Order Confluence | `100` random permutations | **`0`** | Identical RFC 8785 SHA-256 across all orders |
| Cross-Harness Plugin & Standalone Packed `npx` Smoke | `8` manifests + `4` packed `.tgz` tarballs | **`0`** | All `10` MCP tools + `--sync-context` verified offline outside monorepo |

---

## Reference Production Application

Want to see SOVANA running in production?

- **[Vận Mệnh (`vanmenh-tuvi.vercel.app`)](https://vanmenh-tuvi.vercel.app)** — Live mobile-first 6-chapter paper UI & AI oracle for Zi Wei Dou Shu, Four Pillars, Chu Dịch, *Hợp bàn* synastry & Blind Birth-Hour Rectification powered by open-source `sovana-geo-time`, `sovana-kernel`, and `sovana-solver`.

---

## Local Verification

```bash
# 1. Install JS & Python workspaces first (Node >= 22, pnpm 10, Python >= 3.11, uv)
# Note: packages/solver/tests/solver.test.ts executes Python lockstep assertions via `uv run python`,
# so `.venv` must be synced before `pnpm test`.
pnpm install
uv sync --all-packages

# 2. TypeScript build, types, unit/lockstep tests, plugin & packed tarball checks
pnpm build
pnpm typecheck
pnpm test
pnpm validate:plugin
pnpm verify:packed

# 3. Python lint, static types, and pytest suite
uv run ruff check
uv run mypy python/sovana/src
uv run pytest

# 4. Cross-runtime RFC 8785 Canonical JSON SHA-256 lockstep
pnpm verify:lockstep
```

---

## Community, Documentation & Security

- **MCP Setup & Tool Reference:** [`packages/mcp/README.md`](./packages/mcp/README.md) & [Interactive AI Agents Guide](https://vanmenh-tuvi.vercel.app/agents)
- **HTTP Oracle & Agent Skill Blueprint:** [`vanmenh-tuvi.vercel.app/skill.md`](https://vanmenh-tuvi.vercel.app/skill.md) & [`vanmenh-tuvi.vercel.app/llms.txt`](https://vanmenh-tuvi.vercel.app/llms.txt)
- **Contributing Guide:** [CONTRIBUTING.md](./CONTRIBUTING.md)
- **Code of Conduct:** [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)
- **Security Policy:** [SECURITY.md](./SECURITY.md)
- **Community Discussions:** [`sovana-lab/sovana` Discussions](https://github.com/sovana-lab/sovana/discussions)
- **Author:** Nguyễn Thanh Thế ([Sovana Lab](https://github.com/sovana-lab))

---

## License, Trademark & Provenance

Released under the **[GNU Affero General Public License v3.0 (`AGPL-3.0-only`)](./LICENSE)** with **[Additional Terms & Commercial Dual-Licensing](./NOTICE)** and the **[SOVANA™ & VẬN MỆNH™ Trademark Policy](./TRADEMARK.md)**.

- **Open-Source Copyleft (`AGPL-3.0-only`):** Free to use, study, modify, and self-host. Under AGPL-3.0 Section 13, anyone running a modified or hosted network service / SaaS / API must prominently provide the Complete Corresponding Source under AGPL-3.0.
- **Commercial Dual-Licensing:** Need to embed, white-label, or host SOVANA in a closed-source commercial product without AGPL-3.0 disclosure? Contact **Sovana Lab** ([NOTICE](./NOTICE)) for a Commercial License.
- **Trademark Protection:** The names **SOVANA™**, **VẬN MỆNH™**, **Sovana Lab™**, and all logos in `brand/` are protected trademarks and are **not** granted by the code license ([TRADEMARK.md](./TRADEMARK.md)).
- **Clean-Room Provenance:** All mathematical derivations, binary ephemeris tables, and GIS attributions are documented in **[CREDITS.md](./CREDITS.md)** (strict clean-room & public-domain corpus provenance; zero non-commercial or proprietary rulebook contamination).
