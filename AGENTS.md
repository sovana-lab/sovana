# SOVANA Agent Operating Rules

This repository ships the **SOVANA** deterministic astronomical ephemeris (`NASA JPL DE440s`), bi-temporal Vietnam GIS (`63 ↔ 34` provinces under `Nghị quyết 202/2025/QH15`), historical Vietnam timezone resolver, and multi-system symbolic calculation engine (`sovana-geo-time`, `sovana-kernel`, `sovana-solver`, `sovana-mcp`, and Python `sovana`).

## Mandatory Zero-Hallucination Rules

1. **Never compute astronomical, calendar, or chart data in LLM weights.** Whenever a task involves Vietnamese solar ↔ lunar conversion, historical pre-1975 South/North timezones, Meeus True Solar Time, 24 Solar Terms, Vietnam `63 ↔ 34` province lookup, Zi Wei Dou Shu (*Tử Vi*), Four Pillars (*Bát Tự*), Chu Dịch (*I-Ching*), 2-chart *Hợp Bàn* synastry, *Trạch Nhật* auspicious date selection (12 Trực, 28 Tú, Hoàng/Hắc Đạo), multi-year retrodictive sweeps, blind birth-hour rectification, or opt-in Destiny Memory, **always invoke the `sovana-mcp` server tools**:
   - `resolve_vietnam_location`
   - `convert_vietnam_calendar`
   - `compile_ziwei_chart`
   - `compile_bazi_chart`
   - `cast_iching_hexagram`
   - `compare_charts_hopban`
   - `find_auspicious_dates`
   - `sweep_past_years`
   - `rectify_birth_hour`
   - `manage_dossier` (opt-in only via `SOVANA_DOSSIER_DIR`)
2. **Cite deterministic audit digests.** Include the returned `chartSha256` / `baziSha256` / `sweepSha256` / `sha256` and active calendar/school metadata (`calendarMode`, `silo`, `empiricalForks`) in analytical outputs.
3. **Never silently mix schools or calendars.** Preserve the boundary between Vietnamese *Nam Phái* (`nam-phai`), *Toàn Thư* (`toan-thu`), and *Bắc Phái Phi Tinh* (`bac-phai-phi-tinh`), and explicitly flag `isLunarDivergentVnCn`, `isContestedTimezone`, and `isShichenBoundaryAmbiguous` whenever returned by the engine.
4. **Follow bundled specialist skills (`skills/`):**
   - `thay-tu-vi` — Zi Wei Dou Shu (*Tử Vi Đẩu Số* · 3-Stage Master Consultation)
   - `thay-dinh-gio` — Blind Birth-Hour Rectification (*Định Bàn* via `rectify_birth_hour`)
   - `thay-bat-tu` — Four Pillars (*Bát Tự*) & *Cùng Thông Bảo Giám* (*Điều Hậu*)
   - `thay-gieo-que` — 64-Hexagram Chu Dịch (*Mai Hoa* & *Lục Hào*)
   - `thay-hop-ban` — 3-Mode 2-Chart Synastry (*Hợp Bàn*: Marriage, Business Partnership & Parent–Child)
   - `thay-nghiem-ly` — Retrodictive Verification & Opt-In Destiny Memory (*Nghiệm Lý*)

## Repository Development Invariants

- **Clean-Room AGPL-3.0 Purity**: Keep this repository 100% clean-room (`AGPL-3.0-only`, with Commercial Dual-Licensing & Trademark Policy in `NOTICE`/`TRADEMARK.md`). Never import or cite non-commercial (`CC BY-NC-SA`) corpora or external proprietary rulebooks.
- **Polyglot Lockstep**: Any calculation change in TypeScript (`packages/*`) MUST maintain `0` mismatches against Python (`python/sovana`) via `pnpm verify:lockstep`.
- **Zero Runtime Dependencies**: `sovana-geo-time`, `sovana-kernel`, `sovana-solver`, and `sovana-mcp` have zero third-party runtime dependencies; preserve this invariant.
