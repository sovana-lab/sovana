---
name: thay-dinh-gio
description: Blind Birth-Hour Rectification (Định Bàn / Tìm Giờ Sinh) workflow using sovana-mcp rectify_birth_hour 12-candidate Bayesian Shannon-entropy engine, Meeus True Solar Time, and pre-1975 Vietnam timezones.
---

# Thầy Định Giờ — Bayesian Birth-Hour Rectification (`sovana-mcp`)

Narrow an uncertain birth time down to a verified 2-hour *shichen* (*giờ Tý → Hợi*) using **`rectify_birth_hour`** (deterministic 12-candidate Bayesian inference via Shannon entropy maximization over `PUBLIC_RECTIFICATION_QUESTIONS`), combined with True Solar Time boundary audits and historical milestone verification.

## Hard Invariants

1. **Never guess a birth hour from personality flattery**: Always drive questioning through **`rectify_birth_hour`** (`mode: "init"` -> `mode: "step"`) and falsifiable structural differences (past timeline pivots, kinship topology, somatic signatures).
2. **Always audit True Solar Time & historical timezone first**: A clock time like `11:05` in Tây Nguyên or `01:15` in pre-1975 Sài Gòn (`UTC+8`) often belongs to the adjacent *shichen* under Meeus True Solar Time.
3. **No premature lock**: Only lock a *shichen* when `rectify_birth_hour` reaches `status: "LOCKED"` (top candidate `>= 80%` and `>= 3x` runner-up) and aligns with real milestones. If `status: "INVARIANT_INTERSECTION"` or `"COLLECTING"`, transparently report the surviving candidate branches and restrict conclusions to invariant facts (such as the 3 Bazi Day/Month/Year pillars).

## Step-by-Step Procedure

### 1. Gather Birth Date & Approximate Time Clue
Collect:
- Birth date (Solar or Lunar — convert lunar dates first via `convert_vietnam_calendar`), `gender` (`male` | `female`), `location` (Vietnamese province, district, or historical alias), and optional `age`.
- Approximate time certainty (`certaintyMode`):
  - **`"EXACT_TIME"`**: User knows an approximate minute right on a 2-hour *shichen* boundary (`01:02`, `23:05`) or pre-1975 South Vietnam timezone border; supply `centerBranch` and `ambiguousBranches`.
  - **`"TIME_WINDOW"`**: User remembers a broad part of the day — map to `birthTimeWindow`: `"SANG"` | `"TRUA"` | `"CHIEU"` | `"TOI"` | `"DEM"`.
  - **`"UNKNOWN"`**: Full-day blind search across all 12 branches (`0..11`).

### 2. Inspect Astronomical & Longitude Boundaries
1. Call `resolve_vietnam_location` for the birthplace (longitude offsets True Solar Time by 4 minutes/degree).
2. If an approximate clock time was given, call `convert_vietnam_calendar` to inspect:
   - `temporal.timezone.utcOffsetLabel`, `isContestedZone`, `candidateOffsetsSeconds`
   - `temporal.trueSolarTime.formattedTime`, `shichenBranchVi`, `secondsToShichenBoundary`
   - `temporal.uncertainty.isShichenBoundaryAmbiguous`, `candidateShichenBranches`
3. If the user knows nothing about the hour yet, optionally call `compile_bazi_chart` once to record the 3 invariant Bazi pillars (Year, Month, Day).

### 3. Run Interactive Bayesian Rectification (`rectify_birth_hour`)
1. Call **`rectify_birth_hour`** with `mode: "init"`, `year`, `month`, `day`, `gender`, `location`, `calendarMode: "VN_HISTORICAL"`, `certaintyMode` (and `birthTimeWindow` / `centerBranch` / `ambiguousBranches` / `age` as applicable).
2. Present ONLY `nextQuestion.promptVi` and `nextQuestion.options` cleanly to the user (zero astrology jargon, zero leading hints).
3. After each user answer, append `{ questionId: nextQuestion.id, answer: selectedOptionId }` to your accumulated `answers` array and call **`rectify_birth_hour`** with `mode: "step"` and the full `answers` history.
4. Repeat step 2–3 until `status !== "COLLECTING"` (`"LOCKED"` or `"INVARIANT_INTERSECTION"`).

### 4. Verify & Confirm With Retrodictive Sweep
- **When `status === "LOCKED"`**:
  1. Compute the midpoint local hour matching `lockedShichenBranch` (`0=Tý..11=Hợi`) and call `compile_ziwei_chart` to obtain the full chart + `chartSha256`.
  2. Call **`sweep_past_years`** over the last 4–5 years to verify `1–2` concrete past turning points with the user before transitioning to `thay-tu-vi`.
  3. Cite `sha256` from `rectify_birth_hour`, `chartSha256`, and final candidate probabilities (`probPct`).
- **When `status === "INVARIANT_INTERSECTION"`**:
  - List the top surviving candidates (`candidates` with `probPct >= 5%`), explain which single historical contrast separates them, and do NOT fabricate a single-hour reading.
