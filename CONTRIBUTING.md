# Contributing to SOVANA

Thank you for helping make **SOVANA** (`sovana-lab/sovana`) a deterministic, zero-hallucination, clean-room AGPL-3.0 astronomical ephemeris, bi-temporal Vietnam GIS, symbolic kernel, and Model Context Protocol (MCP) server for the open-source community.

Community discussions and `[MKT -> TECH]` / `[TECH -> MKT]` coordination happen primarily in the umbrella hub at **[`sovana-lab/tuvi-master` Discussions](https://github.com/sovana-lab/tuvi-master/discussions)** (and **[`sovana-lab/sovana` Discussions](https://github.com/sovana-lab/sovana/discussions)**).

---

## Core Engineering & Clean-Room Invariants

Every contribution must preserve four non-negotiable invariants:

1. **100% Clean-Room & Public-Domain Provenance:**
   - Never copy, import, embed, or cite proprietary rulebooks or non-commercial corpora in source code, specifications, tests, or documentation.
   - Classical citations must come strictly from verified public-domain classics (e.g., *Tử Vi Đẩu Số Toàn Thư*, *Trích Thiên Tủy*, *Cùng Thông Bảo Giám*, *Tăng San Bốc Dịch*, *Mai Hoa Dịch Số*, *Quốc Văn Chu Dịch Diễn Giải*) or clean-room MIT prior art listed in [`CREDITS.md`](./CREDITS.md).
2. **Zero Third-Party Runtime Dependencies:**
   - Core packages (`sovana-geo-time`, `sovana-kernel`, `sovana-solver`, and `sovana-mcp`) ship with **zero third-party runtime npm dependencies**. Do not add runtime entries to `"dependencies"` in those packages.
3. **Polyglot Lockstep (TypeScript ↔ Python):**
   - Any calculation change under `packages/*` MUST have a corresponding update under `python/sovana/` and pass `pnpm verify:lockstep` with **`0` RFC 8785 Canonical JSON SHA-256 mismatches** across all civil-day, adversarial, and full-stack test vectors.
4. **School & Calendar Isolation:**
   - Never silently merge Vietnamese *Nam Phái* (`nam-phai`) and *Toàn Thư* (`toan-thu`) rules or Vietnamese `UTC+7` (`Quyết định 121-CP`) and Beijing `UTC+8` lunar dates. Keep silos explicit and surface `empiricalForks` / divergence flags.

---

## Development Setup & Isolated Worktree Workflow

SOVANA supports isolated project-local git worktrees under `.worktrees/` (gitignored):

```bash
git clone https://github.com/sovana-lab/sovana.git
cd sovana

# Optional isolated worktree for feature/docs PRs
git worktree add .worktrees/my-feature -b feat/my-feature
cd .worktrees/my-feature

# Install JS + Python workspaces (requires Node.js >= 22, pnpm 10, Python >= 3.11, uv)
pnpm install
uv sync --all-packages
```

---

## Required Verification Gates

Run the full polyglot verification suite before opening a Pull Request:

```bash
# TypeScript build, types, unit/property tests, plugin & packed tarball checks
pnpm build
pnpm typecheck
pnpm test
pnpm validate:plugin
pnpm verify:packed

# Python lint, static types, and pytest suite
uv run ruff check
uv run mypy python/sovana/src
uv run pytest

# Cross-runtime RFC 8785 SHA-256 lockstep (requires 0 mismatches)
pnpm verify:lockstep
```

---

## Pull Request Process

1. Keep PRs focused on a single concern (engine fix, axiom verification, DevRel/MCP improvement, or docs).
2. Include exact before/after test outputs (`pnpm test`, `pnpm verify:lockstep`, `uv run pytest`) in the PR description.
3. If your PR changes `README.md`, community files, or packages, make sure `pnpm validate:plugin` remains green and no non-commercial or PII paths are introduced.
4. Once reviewed and CI (`Polyglot Lockstep CI` on Ubuntu + Windows) passes, maintainers will squash-merge and remove temporary worktrees (`git worktree remove`).

---

## License & Support

- **License:** [AGPL-3.0-only](./LICENSE) ([NOTICE](./NOTICE) · [TRADEMARK.md](./TRADEMARK.md))
- **Live Free Community App:** [vanmenh-tuvi.vercel.app](https://vanmenh-tuvi.vercel.app)
- **Author:** Nguyễn Thanh Thế ([Sovana Lab](https://github.com/sovana-lab))
