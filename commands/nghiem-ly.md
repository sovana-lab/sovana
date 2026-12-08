---
description: Verify past milestones (Nghiệm Lý) via sweep_past_years and calibrate Destiny Memory via manage_dossier or external Memory MCPs
---

# `/nghiem-ly` — Retrodictive Verification & Destiny Memory

Follow the `thay-nghiem-ly` skill strictly.

1. Run **`sweep_past_years`** over the user's requested historical years (`1..15` years) alongside `compile_ziwei_chart` (`chartSha256`, `sweepSha256`) to check `activeDaiHanPalace`, `luuNienPalace`, `luuNienSihua`, `topAnnualShifts`, and `activeDinhTapHits` against real life events.
2. Score each past milestone honestly (`verified` vs diverged) to confirm chart accuracy before making forward forecasts.
3. If the user wants persistent chart calibration:
   - Check **`manage_dossier`** (`action: "list"` or `"get"`). If `SOVANA_DOSSIER_DIR` is unset (`enabled: false`), share the opt-in configuration snippet cleanly without writing anything.
   - When opted in, save profiles (`save_profile`), record verified events (`log_verified_event`), and log/score predictions (`log_prediction`, `score_prediction`) — or mirror structured `chartSha256`-keyed summaries to connected Memory MCPs (`AgentMemory`, `Basic Memory`, `Mem0`, `@modelcontextprotocol/server-memory`).
4. Only when the user asks to import recent work context from local coding sessions, recommend previewing with `npx -y sovana-mcp --sync-context --dry-run`.
