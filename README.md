<p align="center">
  <img src="./brand/sovana-logo.svg" alt="SOVANA" width="600" />
</p>

<p align="center">
  <strong>Deterministic Astronomical Ephemeris, Bi-Temporal Vietnam GIS &amp; Symbolic Calculation Engine</strong><br/>
  <code>MIT License</code> · <code>Node.js / TypeScript (@sovana/*)</code> · <code>Python (sovana)</code> · <code>Bit-Exact SHA-256 Lockstep</code>
</p>

---

## Architecture Overview

**SOVANA** separates open mathematical, astronomical, and geospatial infrastructure (`MIT`) from downstream editorial applications:

1. **Computational Astronomical Ephemeris (`specs/ephemeris/`):**
   - Pre-compiled `SVNEPH01` little-endian binary (`ephemeris_1900_2100.bin`) built offline from NASA JPL **`de440s.bsp`** via `skyfield`.
   - Eliminates cross-runtime IEEE-754 trigonometric drift for New Moons (`Điểm Sóc`) and 24 Solar Terms (`24 Tiết Khí`) across `1900–2100`.
   - Tracks all Vietnam `UTC+7` (`Quyết định 121-CP`) vs Beijing `UTC+8` lunisolar divergences (`vn_cn_divergences.json`, including `1968`, `1985`, `2007`, `2030`).
2. **Bi-Temporal Historical GIS & Timezones (`specs/geo/`):**
   - Bidirectional mapping between **63 legacy provinces (~705 districts)** and **34 post-2025 provinces** per **Nghị quyết `202/2025/QH15`**, plus historical pre-1997 names and 24+ islands/extreme points.
   - Regional historical timezone engine (`1900–2100`) distinguishing North (`VN_NORTH_DRV`, `UTC+7`) vs South (`VN_SOUTH_RVN`, `UTC+8` during `1960–1975`) across the 17th parallel (`17.006°N`) and `1945 UTC+9`.
3. **Polyglot Spec-Driven Lockstep (`packages/geo-time` ↔ `python/sovana`):**
   - **TypeScript (`@sovana/geo-time`):** Zero runtime dependencies, `< 25 KB` gzipped core.
   - **Python (`sovana`):** Pure Python `py3-none-any` package with `pydantic` v2 models.
   - **100% Bit-Exact Lockstep:** Canonical JSON (`RFC 8785`) `SHA-256` verified across all `73,414` days (`1900–2100`) and `10,000` adversarial boundary vectors.

## Quick Verification

```bash
# TypeScript workspace
pnpm install
pnpm typecheck && pnpm build && pnpm test

# Python workspace
uv sync
uv run pytest

# Cross-runtime SHA-256 lockstep
pnpm verify:lockstep
```
