## Summary
<!-- Describe what this PR changes and why -->

## Related Issues / Discussions
<!-- e.g. Fixes #123 or relates to tuvi-master Discussions #... -->

## Verification Checklist
- [ ] **Clean-Room AGPL-3.0 Purity:** Zero proprietary or non-commercial corpora, verbatim copyrighted prose, or local PII paths introduced.
- [ ] **Zero Runtime Dependencies:** No third-party runtime npm dependencies added to `sovana-geo-time`, `sovana-kernel`, `sovana-solver`, or `sovana-mcp`.
- [ ] **TypeScript Suite:** `pnpm build && pnpm typecheck && pnpm test` passes.
- [ ] **Plugin & Packed Tarball Smoke:** `pnpm validate:plugin && pnpm verify:packed` passes.
- [ ] **Python & Polyglot Lockstep** *(if engine/spec logic changed)*: `uv run ruff check && uv run mypy python/sovana/src && uv run pytest && pnpm verify:lockstep` passes with `0` SHA-256 mismatches.
