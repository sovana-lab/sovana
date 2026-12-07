# Security Policy

## Supported Versions

Security updates and deterministic bug fixes are actively maintained on the following release line:

| Version | Supported | Notes |
| --- | --- | --- |
| `0.3.x` | Yes | Current npm release (`sovana-geo-time`, `sovana-kernel`, `sovana-solver`, `sovana-mcp`) and `main` branch |
| `< 0.3.0` | No | Please upgrade to `0.3.x` (`npx -y sovana-mcp@0.3.0`) |

---

## Architectural Security & Privacy Posture

- **Zero Third-Party Runtime Dependencies:** `sovana-geo-time`, `sovana-kernel`, `sovana-solver`, and `sovana-mcp` have zero external runtime npm dependencies, minimizing supply-chain attack surface.
- **Zero Persistence / Zero Telemetry:** `sovana-mcp` operates strictly over local stdio JSON-RPC 2.0 and does not phone home, store birth profiles, or emit telemetry.
- **Input & Clean-Room Guardrails:** All CLI/MCP inputs undergo explicit integer/enum range checks (`year` in `[1900, 2100]`, valid school/calendar regimes), and `pnpm validate:plugin` enforces clean-room AGPL-3.0 checks on every CI run.

---

## Reporting a Vulnerability

**Please do NOT open a public GitHub Issue for security vulnerabilities** (such as JSON-RPC stdio injection, prototype pollution, path traversal, or dependency/packaging supply-chain issues).

Instead, report privately via **GitHub Security Advisories**:

- **Preferred Channel:** [Open a private Security Advisory on `sovana-lab/sovana`](https://github.com/sovana-lab/sovana/security/advisories/new)

Please include:
1. Affected package(s) (`sovana-geo-time`, `sovana-kernel`, `sovana-solver`, `sovana-mcp`, or `python/sovana`) and version.
2. Minimal reproduction steps or JSON-RPC payload.
3. Expected vs actual behavior and potential impact.

Maintainers aim to acknowledge private reports within **72 hours** and coordinate a clean-room patch and advisory once verified.
