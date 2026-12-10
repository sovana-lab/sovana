import { createInterface } from 'node:readline';
import { SOVANA_MCP_TOOLS, callSovanaTool } from './tools.js';

export const MCP_SERVER_NAME = 'sovana-mcp';
export const MCP_SERVER_VERSION = '0.7.0';
export const SUPPORTED_PROTOCOL_VERSIONS = ['2025-03-26', '2024-11-05'] as const;

export interface JsonRpcRequest {
  jsonrpc: '2.0';
  id?: string | number | null;
  method: string;
  params?: Record<string, unknown>;
}

export interface JsonRpcResponse {
  jsonrpc: '2.0';
  id: string | number | null;
  result?: unknown;
  error?: {
    code: number;
    message: string;
    data?: unknown;
  };
}

function makeError(
  id: string | number | null,
  code: number,
  message: string,
  data?: unknown,
): JsonRpcResponse {
  return {
    jsonrpc: '2.0',
    id,
    error: data !== undefined ? { code, message, data } : { code, message },
  };
}

function formatUnknownError(err: unknown): string {
  if (err === null) return 'null';
  if (typeof err === 'string') {
    return err.length > 256 ? `${err.slice(0, 253)}...` : err;
  }
  if (typeof err === 'number' || typeof err === 'boolean') {
    return String(err);
  }
  let isError = false;
  try {
    isError = err instanceof Error;
  } catch {
    return `Non-Error exception (${typeof err})`;
  }
  if (isError) {
    try {
      const msg: unknown = (err as Error).message;
      if (typeof msg === 'string') {
        return msg.length > 512 ? `${msg.slice(0, 509)}...` : msg;
      }
      return 'Error (non-string message)';
    } catch {
      return 'Error (unreadable message)';
    }
  }
  return `Non-Error exception (${typeof err})`;
}

/**
 * Pure, zero-dependency MCP JSON-RPC 2.0 dispatcher.
 * Returns `null` for JSON-RPC notifications (no `id`), which must not emit a response.
 */
export function handleJsonRpcRequest(raw: unknown): JsonRpcResponse | null {
  let id: string | number | null = null;
  try {
    if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
      return makeError(null, -32600, 'Invalid Request: expected JSON-RPC 2.0 object');
    }
    const req = raw as Partial<JsonRpcRequest>;
    const hasId = Object.prototype.hasOwnProperty.call(req, 'id');
    const rawId: unknown = req.id;
    id = typeof rawId === 'string' || typeof rawId === 'number' || rawId === null ? rawId : null;

    const jsonrpc: unknown = req.jsonrpc;
    const method: unknown = req.method;
    if (jsonrpc !== '2.0' || typeof method !== 'string') {
      return hasId ? makeError(id, -32600, 'Invalid Request: missing jsonrpc="2.0" or method') : null;
    }

    // Notifications carry no id and expect no reply
    if (!hasId) {
      return null;
    }

    const rawParams: unknown = req.params;
    const params =
      rawParams && typeof rawParams === 'object' && !Array.isArray(rawParams)
        ? (rawParams as Record<string, unknown>)
        : {};

    switch (method) {
      case 'initialize': {
        const rawProtocolVersion: unknown = params.protocolVersion;
        const requested = typeof rawProtocolVersion === 'string' ? rawProtocolVersion : '';
        const negotiated = (SUPPORTED_PROTOCOL_VERSIONS as readonly string[]).includes(requested)
          ? requested
          : SUPPORTED_PROTOCOL_VERSIONS[0];
        return {
          jsonrpc: '2.0',
          id,
          result: {
            protocolVersion: negotiated,
            capabilities: {
              tools: { listChanged: false },
            },
            serverInfo: {
              name: MCP_SERVER_NAME,
              version: MCP_SERVER_VERSION,
            },
            instructions:
              'SOVANA v0.7.0 deterministic astronomical ephemeris (NASA JPL DE440s + SVNEPH02), bi-temporal Vietnam GIS (63<->34 provinces), lunar calendar (VN 121-CP vs CN UTC+8, civil or True Solar Time), Zi Wei Dou Shu, Bazi, I-Ching, QiMen Dun Jia (cast_qimen_chart), Hop Ban, Trạch Nhật (find_auspicious_dates), multi-year retrodictive sweep (sweep_past_years), Bayesian birth-hour rectification (rectify_birth_hour), opt-in Destiny Memory (manage_dossier), Western Astrology (cast_western_natal, compute_transits, compute_synastry, compute_profections), and Jyotish/Vedic Astrology (compile_jyotish_chart). Always invoke these tools instead of estimating astronomical longitudes, lunar dates, solar terms, Can-Chi pillars, 12 Trực, 28 Tú, or star placements.',
          },
        };
      }

      case 'ping':
        return { jsonrpc: '2.0', id, result: {} };

      case 'tools/list':
        return {
          jsonrpc: '2.0',
          id,
          result: {
            tools: SOVANA_MCP_TOOLS,
          },
        };

      case 'tools/call': {
        const rawToolName: unknown = params.name;
        const toolName = typeof rawToolName === 'string' ? rawToolName : '';
        const maybeArgs: unknown = params.arguments;
        if (
          maybeArgs !== undefined &&
          (maybeArgs === null || typeof maybeArgs !== 'object' || Array.isArray(maybeArgs))
        ) {
          return makeError(id, -32602, 'Invalid params: arguments must be an object');
        }
        const rawArgs = (maybeArgs ?? {}) as Record<string, unknown>;
        if (!toolName) {
          return makeError(id, -32602, 'Invalid params: missing tool name');
        }
        try {
          const output = callSovanaTool(toolName, rawArgs);
          return {
            jsonrpc: '2.0',
            id,
            result: {
              content: [
                {
                  type: 'text',
                  text: JSON.stringify(output, null, 2),
                },
              ],
              structuredContent: output,
              isError: false,
            },
          };
        } catch (err) {
          const message = formatUnknownError(err);
          return {
            jsonrpc: '2.0',
            id,
            result: {
              content: [
                {
                  type: 'text',
                  text: `Error executing ${toolName}: ${message}`,
                },
              ],
              isError: true,
            },
          };
        }
      }

      default:
        return makeError(id, -32601, `Method not found: ${method}`);
    }
  } catch (err) {
    return makeError(id, -32600, `Invalid Request: ${formatUnknownError(err)}`);
  }
}

/**
 * Starts the MCP server over newline-delimited JSON-RPC 2.0 stdio transport.
 * Strictly writes ONLY JSON-RPC frames to stdout; diagnostics go to stderr.
 */
export function startStdioServer(
  input: NodeJS.ReadableStream = process.stdin,
  output: NodeJS.WritableStream = process.stdout,
): void {
  const rl = createInterface({ input, crlfDelay: Infinity });
  rl.on('line', (line) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    let parsed: unknown;
    try {
      parsed = JSON.parse(trimmed);
    } catch (err) {
      const msg = formatUnknownError(err);
      output.write(`${JSON.stringify(makeError(null, -32700, `Parse error: ${msg}`))}\n`);
      return;
    }
    const response = handleJsonRpcRequest(parsed);
    if (response !== null) {
      output.write(`${JSON.stringify(response)}\n`);
    }
  });
}
