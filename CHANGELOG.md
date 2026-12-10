# Changelog

All notable changes to **SOVANA** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.0] - 2026-12-10

### Features
- **QiMen Dun Jia (`cast_qimen_chart`)**: Added Chai Bu QiMen Dun Jia engine across Rust, WASM, TypeScript, and MCP (now **16** local MCP tools and **12** remote Zero-PII MCP tools).
- **Full-Rust Zi Wei Diagnosis & Calibrated BaZi 116**: Ported Zi Wei diagnosis and calibrated BaZi strength/Yong Shen scoring (116-case benchmark) into the unified Rust/WASM core.

## [0.6.0] - 2026-12-09

### Architecture & Rust Single-Source-of-Truth
- **Phase 2 TypeScript Thin-WASM Cutover (`-3.7k LOC`)**: Replaced duplicated TypeScript calculation kernels across `sovana-geo-time`, `sovana-kernel`, and `sovana-solver` with thin bindings delegating to the unified Rust/WASM core (`sovana-wasm`), eliminating polyglot drift while preserving zero third-party runtime dependencies.
- **46 WASM Exports**: Expanded `sovana-wasm` to export 46 deterministic entry points covering NASA JPL DE440s ephemeris, Vietnam bi-temporal `63 <-> 34` GIS, historical timezones, Meeus True Solar Time, Zi Wei Dou Shu (3 schools), Bazi, I-Ching, Hop Ban, Trach Nhat, Retrodictive Sweep, Bayesian Birth-Hour Rectification, Western Astrology, and Vedic/Jyotish.
- **Phase 3 `sovana-py` PyO3 Crate**: Added native Rust PyO3 extension crate (`rust/crates/sovana-py`) with automated cross-platform wheel workflow (`.github/workflows/python-wheels.yml`) and optional Rust acceleration bridge in Python `sovana`.

### Features
- **Vedic / Jyotish Astrology (`compile_jyotish_chart`)**: Added D1 (Rashi), D9 (Navamsha), and D10 (Dashamsha) divisional charts, 27 Nakshatras, and Vimshottari Dasha periods across Rust, WASM, and MCP (15 MCP tools total).
- **LobeHub & Remote MCP Registry**: Added verified LobeHub Market manifest (`lhm.plugin.json`), public 3-tier `BENCHMARK.md`, and Streamable HTTP remote endpoint in `server.json`.

### Bug Fixes & Verification
- **Polyglot Parity Fixes (`PAT-03` & `_JS_WS`)**: Fixed cross-language pattern rule (`PAT-03`) and JavaScript/Python whitespace/canonicalization (`_JS_WS`) edge cases so TypeScript/WASM, Rust, and Python remain bit-exact under RFC 8785 SHA-256 lockstep.
- **Differential Verification Gate**: Verified `15/15` passing probes under `vibecode-anything` (`parity: 1`, `antiCheat: clean`) alongside full Cargo, pnpm, lockstep, and pytest suites.

## [0.5.0] - 2026-12-09

- Unified `0.5.0` across all npm, Python, Rust, and cross-harness plugin manifests.
- Added standalone Rust/WASM runtime bundling for `sovana-mcp`, Western JPL DE440s tools, opt-in `manage_dossier` with atomic nonce hardening, and cross-platform CI lockstep verification.
