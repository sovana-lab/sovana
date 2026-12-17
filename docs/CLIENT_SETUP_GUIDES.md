# SOVANA MCP Client Setup & Verification Guide (`sovana-mcp`)

Verified setup instructions and live `tools/list` verification notes for connecting **SOVANA** (`sovana-mcp@0.7.0`, source: <https://github.com/sovana-lab/sovana>) to **Goose**, **Zed**, **Cline**, **Roo Code**, and TOML-based MCP hosts.

- **Repository:** <https://github.com/sovana-lab/sovana>
- **npm Package:** `sovana-mcp` (`npx -y sovana-mcp`, requires **Node.js >= 22**)
- **Transport:** Local stdio (newline-delimited JSON-RPC 2.0, MCP protocol `2025-03-26` & `2024-11-05`)
- **Zero-Install Remote Alternative (12 stateless Zero-PII tools):** `https://vanmenh-tuvi.vercel.app/api/mcp`

---

## Prerequisites

1. **Node.js `>= 22.0.0`** (`node -v`) for `npx -y sovana-mcp` or local source execution.
2. **Optional local build from source** (for offline / pinned local development):

```bash
git clone https://github.com/sovana-lab/sovana.git
cd sovana
pnpm install
node rust/crates/sovana-wasm/scripts/build-node-wasm.mjs
pnpm --filter sovana-geo-time --filter sovana-kernel --filter sovana-solver --filter sovana-mcp build
node packages/mcp/dist/cli.js --version
# -> sovana-mcp 0.7.0
```

> **Opt-in Destiny Memory (`manage_dossier`):** Disabled by default for privacy. To enable local dossier persistence in any client below, add `"SOVANA_DOSSIER_DIR": "~/.sovana/dossiers"` to the server's `env` / `envs` block.

---

## 1. Goose (Block Goose CLI & Desktop)

Goose loads MCP stdio extensions from `~/.config/goose/config.yaml` (Linux/macOS) or `%APPDATA%\Block\goose\config\config.yaml` (Windows).

### Option A — Published npm (`npx -y sovana-mcp`)

```yaml
# ~/.config/goose/config.yaml
extensions:
  sovana:
    name: sovana
    type: stdio
    cmd: npx
    args:
      - "-y"
      - "sovana-mcp"
    envs: {}
    enabled: true
    timeout: 300
```

One-shot Goose CLI session (no config edit required):

```bash
goose session --with-extension "npx -y sovana-mcp"
```

### Option B — Local Source (`node packages/mcp/dist/cli.js`)

```yaml
# ~/.config/goose/config.yaml
extensions:
  sovana:
    name: sovana
    type: stdio
    cmd: node
    args:
      - "/absolute/path/to/sovana/packages/mcp/dist/cli.js"
    envs: {}
    enabled: true
    timeout: 300
```

---

## 2. Zed Editor

Zed configures MCP servers under `context_servers` in `~/.config/zed/settings.json` (open via **Zed → Open Settings**).

### Option A — Published npm (`npx -y sovana-mcp`)

```json
{
  "context_servers": {
    "sovana": {
      "source": "custom",
      "command": "npx",
      "args": ["-y", "sovana-mcp"],
      "env": {}
    }
  }
}
```

### Option B — Local Source (`node packages/mcp/dist/cli.js`)

```json
{
  "context_servers": {
    "sovana": {
      "source": "custom",
      "command": "node",
      "args": ["/absolute/path/to/sovana/packages/mcp/dist/cli.js"],
      "env": {}
    }
  }
}
```

> **Note for older Zed builds (`< 0.197`):** Use the nested object form `"command": { "path": "npx", "args": ["-y", "sovana-mcp"], "env": {} }` inside `context_servers.sovana`.

---

## 3. Cline (VS Code Extension)

In VS Code, open the **Cline** sidebar → **MCP Servers** icon → **Configure MCP Servers** to edit `cline_mcp_settings.json` (`<VSCode globalStorage>/saoudrizwan.claude-dev/settings/cline_mcp_settings.json`).

### Option A — Published npm (`npx -y sovana-mcp`)

```json
{
  "mcpServers": {
    "sovana": {
      "command": "npx",
      "args": ["-y", "sovana-mcp"],
      "disabled": false,
      "autoApprove": [
        "resolve_vietnam_location",
        "convert_vietnam_calendar",
        "compile_ziwei_chart",
        "compile_bazi_chart",
        "cast_iching_hexagram",
        "cast_qimen_chart"
      ]
    }
  }
}
```

### Option B — Local Source (`node packages/mcp/dist/cli.js`)

```json
{
  "mcpServers": {
    "sovana": {
      "command": "node",
      "args": ["/absolute/path/to/sovana/packages/mcp/dist/cli.js"],
      "disabled": false,
      "autoApprove": [
        "resolve_vietnam_location",
        "convert_vietnam_calendar"
      ]
    }
  }
}
```

---

## 4. Roo Code (VS Code Extension)

Roo Code supports both project-scoped `.roo/mcp.json` and global `<VSCode globalStorage>/rooveterinaryinc.roo-cline/settings/mcp_settings.json` (open via **Roo Code → MCP Servers → Edit Project/Global MCP**).

### Option A — Published npm (`npx -y sovana-mcp`)

```json
{
  "mcpServers": {
    "sovana": {
      "command": "npx",
      "args": ["-y", "sovana-mcp"],
      "disabled": false,
      "alwaysAllow": [
        "resolve_vietnam_location",
        "convert_vietnam_calendar",
        "compile_ziwei_chart",
        "compile_bazi_chart",
        "cast_iching_hexagram",
        "cast_qimen_chart"
      ]
    }
  }
}
```

### Option B — Local Source (`node packages/mcp/dist/cli.js`)

```json
{
  "mcpServers": {
    "sovana": {
      "command": "node",
      "args": ["/absolute/path/to/sovana/packages/mcp/dist/cli.js"],
      "disabled": false,
      "alwaysAllow": [
        "resolve_vietnam_location",
        "convert_vietnam_calendar"
      ]
    }
  }
}
```

---

## 5. TOML-Based MCP Clients (OpenAI Codex CLI & Compatible Hosts)

For hosts configured via TOML (such as `~/.codex/config.toml`):

```toml
# Published npm (Node >= 22)
[mcp_servers.sovana]
command = "npx"
args = ["-y", "sovana-mcp"]

# Or local source build:
# [mcp_servers.sovana]
# command = "node"
# args = ["/absolute/path/to/sovana/packages/mcp/dist/cli.js"]
```

---

## Live Stdio `tools/list` Verification Output

Reproduce the exact stdio JSON-RPC 2.0 handshake against a local build (`Node >= 22`):

```bash
node -e '
const { spawnSync } = require("node:child_process");
const input = [
  JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-03-26", clientInfo: { name: "mcp-setup-verifier", version: "1.0.0" }, capabilities: {} } }),
  JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }),
  JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/list", params: {} }),
].join("\n") + "\n";
const res = spawnSync(process.execPath, ["packages/mcp/dist/cli.js"], { input, encoding: "utf8" });
console.log(res.stdout);
'
```

### Verified Capture (`sovana-mcp@0.7.0`, Local `node packages/mcp/dist/cli.js`)

- **Exit code:** `0`
- **Protocol Version:** `2025-03-26`
- **Server Info:** `{ "name": "sovana-mcp", "version": "0.7.0" }`
- **Capabilities:** `{ "tools": { "listChanged": false } }`
- **Tool Count:** `16` (`15` read-only deterministic tools + `1` opt-in stateful `manage_dossier`)

```json
[
  { "name": "resolve_vietnam_location", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "convert_vietnam_calendar", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compile_ziwei_chart", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compile_bazi_chart", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "cast_iching_hexagram", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compare_charts_hopban", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "find_auspicious_dates", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "sweep_past_years", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "rectify_birth_hour", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "manage_dossier", "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false } },
  { "name": "cast_western_natal", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compute_transits", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compute_synastry", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compute_profections", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "compile_jyotish_chart", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } },
  { "name": "cast_qimen_chart", "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } }
]
```

> All 16 tools return deterministic RFC 8785 Canonical JSON SHA-256 verification digests and pass `pnpm validate:plugin` (`EXIT 0`).
