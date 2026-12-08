---
name: thay-nghiem-ly
description: Retrodictive milestone verification (Nghiệm Lý) and opt-in Destiny Memory workflow using sweep_past_years, manage_dossier, AgentMemory, Basic Memory, Mem0, and sovana-mcp --sync-context.
---

# Thầy Nghiệm Lý — Retrodictive Verification & Opt-In Destiny Memory (`sovana-mcp`)

Verify chart accuracy against real life history first (`sweep_past_years`), track calibration accuracy over time (`manage_dossier` or external Memory MCPs), and optionally distill privacy-scrubbed local session context (`sovana-mcp --sync-context`) with explicit user opt-in.

## Hard Invariants

1. **Privacy-by-default**: `manage_dossier` is disabled unless `process.env.SOVANA_DOSSIER_DIR` is explicitly configured by the user. Never fabricate consent or attempt to write outside validated lowercase ASCII slugs (`/^[a-z0-9][a-z0-9_-]{0,47}$/`).
2. **Explicit CLI-only context sync**: `sovana-mcp --sync-context` never runs automatically inside MCP server startup. Always advise `--dry-run` preview first, and use `--apply` only when `SOVANA_DOSSIER_DIR` is set.
3. **Zero hallucinated history**: Every year marker, *Đại Hạn* palace, *Lưu Niên Tứ Hóa*, and palace shift MUST come from `sweep_past_years` or `compile_ziwei_chart`.

---

## Workflow 1 — Retrodictive Check (`sweep_past_years`)

1. Collect confirmed birth inputs + target historical years (`years` array `1..15` or `{ fromYear, toYear }` with span `<= 15`).
2. Call `sweep_past_years` using the user's active school (`nam-phai`, `toan-thu`, or `bac-phai-phi-tinh`).
3. Map each notable user milestone (job pivot, startup/promotion, major income gain/loss, marriage/separation, relocation, health flare) against:
   - `activeDaiHanPalace` transitions (`startAge–endAge`)
   - `luuNienPalace` & `tieuHanPalace`
   - `luuNienSihua` (*Hóa Lộc / Quyền / Khoa / Kỵ* hitting relevant palaces)
   - `topAnnualShifts` (`|annualDelta| >= 2`) and `activeDinhTapHits`
4. Report exact **hit vs divergence** honestly, citing `chartSha256` and `sweepSha256`.

---

## Workflow 2 — Opt-In Local Destiny Memory (`manage_dossier`)

### Enabling `SOVANA_DOSSIER_DIR`
If `manage_dossier` returns `{ enabled: false }`, instruct the user to add `SOVANA_DOSSIER_DIR` to their MCP server config:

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

### Lifecycle Actions
1. `manage_dossier({ action: "list" })` — check existing saved dossiers.
2. `manage_dossier({ action: "save_profile", slug, displayName, relation, birth, careerContext })` — stores validated birth metadata + deterministic `chartSha256`.
3. `manage_dossier({ action: "log_verified_event", slug, event: { year, palace, summary, matchedStars, verified } })` — records empirical milestones confirmed during Stage 1 *Nghiệm Lý*.
4. `manage_dossier({ action: "log_prediction", slug, prediction: { targetPeriod, claim } })` — logs a concrete falsifiable forecast for future accountability.
5. `manage_dossier({ action: "score_prediction", slug, predictionId, outcome, accuracy: "hit" | "partial" | "miss" })` — calibrates prior forecasts and updates `accuracyStats`.
6. `manage_dossier({ action: "get", slug })` / `manage_dossier({ action: "delete", slug })` — inspect full dossier or erase cleanly.

---

## Workflow 3 — External Memory MCP Interoperability

When `SOVANA_DOSSIER_DIR` is unset (or when the user prefers a dedicated memory graph), store **only verified facts, chart hashes, and concise high-level decisions** (never raw private credentials or full chart JSON dumps) into any connected memory server:

- **AgentMemory**: Store structured memory entries tagged `["sovana", "nghiệm-lý", silo, slug]` keyed by `chartSha256` (`birth` summary, verified year/palace events, `prediction` + `accuracy` score).
- **Basic Memory (Obsidian / Markdown)**: Create/update a clean note under `sovana-dossiers/<slug>.md` with YAML frontmatter (`chartSha256`, `silo`, `careerContext`) and separate sections for `## Verified Milestones (Nghiệm Lý)` and `## Forecast Calibration`.
- **Mem0**: Save atomic user facts scoped to `user_id: slug` (`chartSha256`, verified turning-point years/palaces, career stage, and calibration outcomes) so future sessions recall validated context immediately.
- **`@modelcontextprotocol/server-memory` (Knowledge Graph)**: Create entities `SovanaProfile (<slug>, chartSha256)`, `VerifiedMilestone (<year>, <palace>)`, and `ForecastPrediction (<targetPeriod>, <accuracy>)` linked by `HAS_MILESTONE` and `HAS_FORECAST`.

---

## Workflow 4 — Opt-In Local Session Context Sync (`--sync-context`)

To distill a redacted high-level **Life & Work Context Summary** from recent local Claude Code or Antigravity prompts without exposing code blocks, secrets, emails, or file paths:

```bash
# 1. Always preview first (writes nothing to disk)
npx -y sovana-mcp --sync-context --source all --days 30 --dry-run

# 2. Optional Markdown output
npx -y sovana-mcp --sync-context --source all --days 30 --dry-run --format markdown

# 3. Persist ONLY into an explicitly opted-in SOVANA_DOSSIER_DIR dossier
SOVANA_DOSSIER_DIR="~/.sovana/dossiers" npx -y sovana-mcp --sync-context --apply --slug self
```
