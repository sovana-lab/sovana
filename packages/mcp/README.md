# `sovana-mcp`

Zero-dependency **Model Context Protocol (MCP)** stdio server (`Node.js >= 22`) for [SOVANA](https://github.com/sovana-lab/sovana) — deterministic NASA JPL `DE440s` astronomical ephemeris (`1900–2100`), bi-temporal `63 ↔ 34` Vietnam GIS (`Nghị quyết 202/2025/QH15`), historical pre-1975 Vietnam timezones, Meeus True Solar Time, Zi Wei Dou Shu (*Nam Phái* `105` natal + `9` Lưu Niên transit stars, *Toàn Thư* `105` natal stars & *Bắc Phái Phi Tinh*), BaZi Four Pillars (*Cùng Thông Bảo Giám*), 64-hexagram Chu Dịch (*Tăng San Bốc Dịch*), and 2-chart *Hợp Bàn* synastry.

- **Source Repository:** [https://github.com/sovana-lab/sovana](https://github.com/sovana-lab/sovana)
- **Live Free Community App (Paper UI):** [https://vanmenh-tuvi.vercel.app](https://vanmenh-tuvi.vercel.app)

---

## Why Use `sovana-mcp`?

LLMs routinely hallucinate lunar dates, solar terms, Can-Chi pillars, pre-1975 South vs North Vietnamese timezones, and 12-palace star placements. `sovana-mcp` gives any MCP-compatible host bit-exact NASA JPL `DE440s` calculations (`58,904` B bundled binary ephemeris) over newline-delimited JSON-RPC 2.0 (`2025-03-26` & `2024-11-05`) with **zero third-party runtime dependencies** and RFC 8785 SHA-256 verification digests.

---

## Quickstart (`npx` — Zero Setup)

```bash
npx -y sovana-mcp@0.4.1 --version
```

*(Note: Python `sovana` on PyPI is currently pending (`HTTP 404`); use `npx -y sovana-mcp` today.)*

### Standard MCP Client JSON (Claude Desktop / Cursor / Windsurf / Antigravity / Gemini CLI)

- **Claude Desktop:** `claude_desktop_config.json`
- **Cursor:** `.cursor/mcp.json` (or `.cursor-plugin/plugin.json`)
- **Windsurf:** `~/.codeium/windsurf/mcp_config.json`
- **Antigravity:** `mcp_config.json` (or `plugin.json`)
- **Gemini CLI:** `gemini extensions install https://github.com/sovana-lab/sovana` or `~/.gemini/settings.json`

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

### VS Code Copilot MCP (`.vscode/mcp.json`)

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

### Claude Code CLI & `skills.sh`

```bash
claude mcp add sovana -- npx -y sovana-mcp
npx skills add sovana-lab/sovana
```

### OpenAI Codex (`~/.codex/config.toml`)

```toml
[mcp_servers.sovana]
command = "npx"
args = ["-y", "sovana-mcp"]
```

### OpenCode (`opencode.json`) & Continue (`~/.continue/mcpServers/sovana.yaml`)

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "sovana": {
      "type": "local",
      "command": ["npx", "-y", "sovana-mcp"],
      "enabled": true
    }
  }
}
```

```yaml
# ~/.continue/mcpServers/sovana.yaml
name: sovana
version: 0.4.1
schema: v1
mcpServers:
  - name: sovana
    command: npx
    args:
      - "-y"
      - "sovana-mcp"
```

### Goose, Zed, Cline & Roo Code

Verified YAML / JSON / TOML setup snippets (both `npx -y sovana-mcp` and local `node packages/mcp/dist/cli.js`) plus live `tools/list` verification output (`16` tools) are documented in [`docs/CLIENT_SETUP_GUIDES.md`](../../docs/CLIENT_SETUP_GUIDES.md).

### Opt-In Destiny Memory (`manage_dossier`) & Context Sync (`--sync-context`)

`manage_dossier` is **disabled by default for privacy** unless `SOVANA_DOSSIER_DIR` is explicitly set in your MCP client config:

```json
{
  "mcpServers": {
    "sovana": {
      "command": "npx",
      "args": ["-y", "sovana-mcp"],
      "env": {
        "SOVANA_DOSSIER_DIR": "~/.sovana/dossiers"
      }
    }
  }
}
```

To optionally distill a redacted **Life & Work Context Summary** from recent local Claude Code or Antigravity sessions (strips code blocks, API keys/tokens, emails, and file paths; defaults to `--dry-run` without writing):

```bash
npx -y sovana-mcp@0.4.1 --sync-context --source all --days 30 --dry-run
```

### Local Development (From Source)

```bash
git clone https://github.com/sovana-lab/sovana.git
cd sovana
pnpm install && pnpm build
node packages/mcp/dist/cli.js --version
```

---

## Exposed Tools (`16` Tools: `15` Deterministic Read-Only + `1` Opt-In Dossier Store)

Tools `1–9` and `11–16` expose read-only annotations (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`, `openWorldHint: false`). Tool `10` (`manage_dossier`) exposes `{ readOnlyHint: false, destructiveHint: true, idempotentHint: false, openWorldHint: false }` and stays disabled until `SOVANA_DOSSIER_DIR` is explicitly set:

1. **`resolve_vietnam_location`** — Resolve any province, `696` legacy districts, `26` historical aliases (`Sài Gòn`, `Gia Định`, `Hà Tây`), `24` special zones, or WGS-84 coordinates with bidirectional `63 ↔ 34` province mapping (`Nghị quyết 202/2025/QH15`).
2. **`convert_vietnam_calendar`** — Bidirectional solar ↔ lunar (`1900–2100`), pre-1975 South (`UTC+8`) / North (`UTC+7`) timezone resolver, Meeus True Solar Time, 24 Solar Terms, and Vietnam `UTC+7` (`121-CP`) vs Beijing `UTC+8` divergence flag (`isLunarDivergentVnCn`).
3. **`compile_ziwei_chart`** — Compile `nam-phai` (`105` natal + `9` Lưu Niên transit stars), `toan-thu` (`105` natal stars), `bac-phai-phi-tinh` (`104` natal stars), `both`, or `all` with deterministic 12-palace scoring (`palaceScores`, `overallPalaceScore`), `empiricalForks`, structured patterns (`42` patterns), optional `includeDinhTapCuc` (`8` *Định Tạp Cục* rules), multi-layer Tứ Hóa (`gengVariant`, `nhamVariant`, `inquiryDayStemIndex`, `inquiryHourBranch`), 12×12 Phi Cung matrix, `phiTinhSummary`, and `chartSha256`.
4. **`compile_bazi_chart`** — Compile Four Pillars, hidden stems, Ten Gods, quantitative Day Master strength (`bps`), `10` *Đại Vận* cycles, *Thần Sát*, Chi/Can interactions, *Dụng Thần* synthesis (*Phù Ức + Điều Hậu + Thông Quan*), optional `targetYear` (*Lưu Niên / Lưu Nguyệt*), *Cùng Thông Bảo Giám* Điều Hậu, Köppen climate audit, and `baziSha256`.
5. **`cast_iching_hexagram`** — Cast 64-hexagram Chu Dịch via `mai-hoa` (timestamp) or `manual-lines` (`6` coin values `[6|7|8|9]`) with optional `focusRelative`, returning *Tăng San Bốc Dịch* diagnostics (*Chân/Giả Không*, *Ám Động*, *Nhật Phá*, *Động Tán*, 10-way transformations), *Phục Thần* (`HUU_DUNG`/`VO_DUNG`), *Dụng/Nguyên/Kỵ/Cừu Thần*, and `sha256`.
6. **`compare_charts_hopban`** — Compare two charts across Marriage (`HON_NHAN`), Business Co-founder (`HOP_TAC`), and Parent–Child (`CHA_ME_CON_CAI`) with optional `mode` (`HON_NHAN`, `HOP_TAC`, `CHA_ME_CON_CAI`, or `ALL`), 5-pillar scoring, and cross-chart Phi Hóa flights (`nam-phai`, `toan-thu`, or `bac-phai-phi-tinh`).
7. **`find_auspicious_dates`** — Deterministic personalized *Trạch Nhật* electional astrology (`1900–2100`, bounded range `<= 93` days): computes 12 Trực (*Kiến–Trừ*), 28 Lunar Mansions (*Nhị Thập Bát Tú*), 12 Hoàng/Hắc Đạo days & 6 Hoàng Đạo hours, classical taboos, and optional birth-chart *Thái Tuế / Nhật Trụ / Bát Tự Dụng Thần* resonance with RFC 8785 `sha256`.
8. **`sweep_past_years`** — Multi-year historical/forward sweep across `1..15` years (`years[]` or `{ fromYear, toYear }`) returning *Đại Hạn* palace transitions, *Lưu Niên* / *Tiểu Hạn* palaces, *Lưu Niên Tứ Hóa*, `topAnnualShifts` (`|annualDelta| >= 2`), `activeDinhTapHits`, and `sweepSha256`.
9. **`rectify_birth_hour`** — 12-candidate Bayesian birth-hour rectification (`mode: "init" | "step"`) via Shannon entropy maximization over `PUBLIC_RECTIFICATION_QUESTIONS`, returning ranked candidates (`probMicro`), `entropyMillibits`, `status` (`COLLECTING | LOCKED | INVARIANT_INTERSECTION`), `lockedShichenBranch`, and `nextQuestion`.
10. **`manage_dossier`** — Opt-in local Destiny Memory JSON store (`list`, `get`, `save_profile`, `log_verified_event`, `log_prediction`, `score_prediction`, `delete`) gated behind `SOVANA_DOSSIER_DIR`, strict ASCII slugs, symlink/traversal guards, `256 KB` cap, and atomic writes.
11. **`cast_qimen_chart`** — Chai Bu *Kỳ Môn Độn Giáp* chart (10 intents, Ký Khôn 2, 1080-chart layout) with deterministic `sha256`.
12. **`cast_western_natal`** — NASA JPL DE440s (`SVNEPH02`) Western natal chart (19 bodies, 9 house systems, Hellenistic dignities, 4 Lots).
13. **`compute_transits`** — Exact Western transit-to-natal aspects and orb diagnostics.
14. **`compute_synastry`** — Two-chart Western inter-aspect synastry matrix.
15. **`compute_profections`** — Annual Hellenistic profections, time lord, and solar return context.
16. **`compile_jyotish_chart`** — Vedic / Jyotish sidereal chart (`lahiri`, `raman`, `kp`, `true_citra`) with Vimshottari Dasha.

---

## License

AGPL-3.0-only (Commercial Dual-License & Trademark Policy apply) — [https://github.com/sovana-lab/sovana/blob/main/LICENSE](https://github.com/sovana-lab/sovana/blob/main/LICENSE)
