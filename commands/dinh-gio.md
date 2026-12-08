---
description: Run Blind Birth-Hour Rectification (Định Bàn / Tìm Giờ Sinh) via sovana-mcp rectify_birth_hour Bayesian Shannon-entropy engine
---

# `/dinh-gio` — Bayesian Birth-Hour Rectification

Follow the `thay-dinh-gio` skill strictly.

1. Collect the user's birth date, `gender`, `location`, optional `age`, and approximate time clue (`EXACT_TIME`, `TIME_WINDOW` (`SANG|TRUA|CHIEU|TOI|DEM`), or `UNKNOWN`).
2. Call `resolve_vietnam_location` and (when an approximate clock time exists) `convert_vietnam_calendar` to inspect True Solar Time, `secondsToShichenBoundary`, and pre-1975 South/North timezone flags.
3. Initialize Bayesian rectification by calling **`rectify_birth_hour`** with `mode: "init"`, then ask the returned `nextQuestion` cleanly without astrology jargon.
4. On each user reply, replay accumulated answers through **`rectify_birth_hour`** with `mode: "step"` until `status` is `"LOCKED"` or `"INVARIANT_INTERSECTION"`.
5. On `"LOCKED"`, confirm the winning *shichen* with `compile_ziwei_chart` + `sweep_past_years` and cite both `sha256` and `chartSha256`; otherwise transparently report only the top surviving candidate branches.
