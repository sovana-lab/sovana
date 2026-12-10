import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { getSovanaWasmEngine } from 'sovana-geo-time';
import { handleManageDossier } from './dossier.js';
import { getActiveBackend } from './wasmBridge.js';

export interface McpToolAnnotations {
  readonly readOnlyHint?: boolean;
  readonly destructiveHint?: boolean;
  readonly idempotentHint?: boolean;
  readonly openWorldHint?: boolean;
}

export interface McpToolDefinition {
  readonly name: string;
  readonly description: string;
  readonly inputSchema: Record<string, unknown>;
  readonly annotations?: McpToolAnnotations;
}

const __toolsDir = path.dirname(fileURLToPath(import.meta.url));
let cachedTools: readonly McpToolDefinition[] | null = null;
function loadTools(): readonly McpToolDefinition[] {
  if (!cachedTools) {
    const candidates = [
      path.resolve(__toolsDir, 'runtime/mcp_tools.json'),
      path.resolve(__toolsDir, '../dist/runtime/mcp_tools.json'),
      path.resolve(__toolsDir, '../../../rust/crates/sovana-wasm/src/mcp_tools.json'),
    ];
    const staticFile = candidates.find((p) => fs.existsSync(p));
    if (staticFile) {
      cachedTools = JSON.parse(fs.readFileSync(staticFile, 'utf8')) as McpToolDefinition[];
    } else {
      cachedTools = JSON.parse(
        getSovanaWasmEngine().mcpToolDefinitionsJson(),
      ) as McpToolDefinition[];
    }
  }
  return cachedTools;
}

export const SOVANA_MCP_TOOLS: readonly McpToolDefinition[] = new Proxy(
  [] as McpToolDefinition[],
  {
    get(_t, prop) {
      const list = loadTools();
      const v = Reflect.get(list, prop, list);
      return typeof v === 'function' ? v.bind(list) : v;
    },
    ownKeys() {
      return Reflect.ownKeys(loadTools());
    },
    getOwnPropertyDescriptor(_t, prop) {
      return Reflect.getOwnPropertyDescriptor(loadTools(), prop);
    },
  },
);

const WASM_ONLY_TOOLS = new Set([
  'cast_western_natal',
  'compute_transits',
  'compute_synastry',
  'compute_profections',
  'compile_jyotish_chart',
  'cast_qimen_chart',
]);

const STRING_ENUM_FIELDS = new Set([
  'silo',
  'calendarMode',
  'leapMonthPolicy',
  'lateZiPolicy',
  'timeMode',
  'gengVariant',
  'nhamVariant',
  'focusRelative',
  'certaintyMode',
  'birthTimeWindow',
  'mode',
  'gender',
]);

function rejectExplicitNulls(obj: unknown, toolName: string, pathPrefix = ''): void {
  if (!obj || typeof obj !== 'object') return;
  if (Array.isArray(obj)) {
    for (let i = 0; i < obj.length; i++) rejectExplicitNulls(obj[i], toolName, `${pathPrefix}[${i}]`);
    return;
  }
  for (const [k, v] of Object.entries(obj)) {
    if (v === null) throw new RangeError(`Field '${pathPrefix ? `${pathPrefix}.${k}` : k}' must not be null`);
    if (STRING_ENUM_FIELDS.has(k) && v !== undefined && typeof v !== 'string') {
      if (k === 'mode') {
        if (toolName === 'convert_vietnam_calendar') {
          throw new RangeError(`Invalid conversion mode: ${typeof v}`);
        }
        throw new RangeError(
          `Invalid mode: ${typeof v} (expected HON_NHAN, HOP_TAC, CHA_ME_CON_CAI, or ALL)`,
        );
      }
      if (k === 'gender') {
        throw new RangeError(`Field 'gender' must be "male" or "female", got ${typeof v}`);
      }
      throw new RangeError(`Invalid ${k}: ${typeof v}`);
    }
    if (typeof v === 'object') rejectExplicitNulls(v, toolName, pathPrefix ? `${pathPrefix}.${k}` : k);
  }
}

function validateJsPreSerialize(name: string, args: Record<string, unknown>): void {
  rejectExplicitNulls(args, name);
  if (name === 'cast_iching_hexagram' && Array.isArray(args.lines)) {
    for (let i = 0; i < args.lines.length; i++) {
      const v = args.lines[i];
      if (!(i in args.lines) || typeof v !== 'number' || ![6, 7, 8, 9].includes(v)) {
        const label = !(i in args.lines) ? 'undefined' : typeof v === 'string' ? v.slice(0, 64) : typeof v;
        throw new RangeError(`Invalid coin line value: ${label} (expected 6, 7, 8, or 9)`);
      }
    }
  }
}

export function callSovanaTool(
  name: string,
  args: Record<string, unknown>,
): Record<string, unknown> {
  if (name === 'manage_dossier') {
    return handleManageDossier(args);
  }
  if (WASM_ONLY_TOOLS.has(name) && getActiveBackend() !== 'wasm') {
    throw new Error(
      `Tool '${name}' requires the compiled SOVANA WASM backend (do not force SOVANA_BACKEND=ts).`,
    );
  }
  validateJsPreSerialize(name, args);
  const normalizedArgs =
    name === 'cast_iching_hexagram' && args.nowMs === undefined
      ? { ...args, nowMs: Date.now() }
      : args;
  try {
    return JSON.parse(
      getSovanaWasmEngine().callMcpTool(name, JSON.stringify(normalizedArgs)),
    ) as Record<string, unknown>;
  } catch (err) {
    let msg: string | null = null;
    try {
      if (err instanceof Error && typeof err.message === 'string') msg = err.message;
    } catch {
      msg = null;
    }
    if (msg !== null) {
      const m = /^Invalid (silo|calendarMode|leapMonthPolicy|lateZiPolicy|timeMode|gengVariant|nhamVariant|focusRelative|certaintyMode|birthTimeWindow): (.+)$/.exec(
        msg,
      );
      if (m && m[2]!.length > 128) {
        throw new RangeError(`Invalid ${m[1]}: ${m[2]!.slice(0, 125)}...`);
      }
    }
    throw err;
  }
}
