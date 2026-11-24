<p align="center">
  <img src="./brand/sovana-logo.svg" alt="SOVANA" width="600" />
</p>

<p align="center">
  <strong>Deterministic Astronomical Ephemeris, Bi-Temporal Vietnam GIS, Multi-Dialect Symbolic Kernel &amp; Stratified DAG Solver</strong><br/>
  <code>MIT License</code> · <code>TypeScript (@sovana/*)</code> · <code>Python (sovana)</code> · <code>Stdio MCP (@sovana/mcp · sovana-mcp)</code> · <code>Bit-Exact SHA-256 Lockstep</code>
</p>

---

## Four Core Pillars

**SOVANA** separates open mathematical, astronomical, geospatial, and symbolic-inference infrastructure (`MIT`) from downstream applications:

1. **Computational Astronomical Ephemeris & Bi-Temporal Historical GIS (`@sovana/geo-time` · `sovana.geo_time`):**
   - Pre-compiled `SVNEPH01` little-endian binary (`specs/ephemeris/ephemeris_1900_2100.bin`, `~21 KB`) built offline from NASA JPL **`de440s.bsp`** via `skyfield`, eliminating IEEE-754 trigonometric drift across `1900–2100`.
   - Tracks all Vietnam `UTC+7` (`Quyết định 121-CP`) vs Beijing `UTC+8` lunisolar divergences (`1968`, `1985`, `2007`, `2030`).
   - Bidirectional Vietnam GIS mapping **63 legacy provinces (~705 districts)** ↔ **34 post-2025 provinces** (**Nghị quyết `202/2025/QH15`**), historical regional timezones (`1945 UTC+9`, `1960–1975` DRV `UTC+7` vs RVN `UTC+8`), Meeus True Solar Time, and WGS-84 Vincenty migration azimuth.
2. **Deterministic Finite-Ring ($\mathbb{Z}_{10} \times \mathbb{Z}_{12}$) Symbolic Kernel (`@sovana/kernel` · `sovana.kernel`):**
   - Compiles immutable `ChartIR` across isolated axiomatic silos (`specs/axioms/`): Tử Vi (`nam-phai` & `toan-thu`), quantitative Tứ Trụ Bát Tự (`bps` + *Cùng Thông Bảo Giám* Điều Hậu), and 64-hexagram Chu Dịch Lục Hào / Mai Hoa.
3. **Stratified Forward-Chaining DAG Solver & Shannon-Entropy Disambiguator (`@sovana/solver` · `sovana.solver`):**
   - Church-Rosser confluent forward-chaining DAG evaluation with shortest-proof-depth `ProvenanceAST` and `ParaconsistentConflict` tracking (`CROSS_SILO` & `INTRA_SILO_PARACONSISTENT`).
   - Anti-Barnum Bayesian birth-hour rectification maximizing Shannon Information Gain (`probMicro` integer quantization, `LOCKED` safety brake at $P \ge 0.80, \text{ratio} \ge 3.0$, fallback `Invariant Intersection`).
4. **Zero-Dependency Polyglot MCP & Telemetry Inspector (`@sovana/mcp` · `sovana.mcp` · `examples/xray-inspector`):**
   - Identical JSON-RPC 2.0 stdio MCP servers (`npx @sovana/mcp` & `uvx --from sovana sovana-mcp`) exposing 5 deterministic tools (`sovana_resolve_location`, `sovana_normalize_birth`, `sovana_cast_chart`, `sovana_solve_dag`, `sovana_rectify_birth_hour`).
   - Self-contained DeepTech Astronomical Telemetry & Proof-DAG X-Ray Inspector (`examples/xray-inspector`).

## Monorepo Verification

```bash
# TypeScript workspace (Node >= 22, pnpm 10)
pnpm install
pnpm build
pnpm typecheck
pnpm test

# Python workspace (Python >= 3.11, uv)
uv sync --all-packages
uv run ruff check
uv run mypy python/sovana/src
uv run pytest

# Cross-runtime RFC 8785 Canonical JSON SHA-256 lockstep (73,414 days + 10,000 geo-time + 1,200 full-stack vectors)
pnpm verify:lockstep
```
