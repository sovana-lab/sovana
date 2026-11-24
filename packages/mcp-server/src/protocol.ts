export interface JsonRpcRequest {
  jsonrpc: '2.0';
  id?: string | number | null;
  method: string;
  params?: Record<string, unknown>;
}

export interface JsonRpcSuccess {
  jsonrpc: '2.0';
  id: string | number | null;
  result: unknown;
}

export interface JsonRpcErrorResponse {
  jsonrpc: '2.0';
  id: string | number | null;
  error: {
    code: number;
    message: string;
    data?: unknown;
  };
}

export type JsonRpcResponse = JsonRpcSuccess | JsonRpcErrorResponse;

export interface McpToolDefinition {
  name: string;
  description: string;
  inputSchema: {
    type: 'object';
    properties: Record<string, unknown>;
    required?: readonly string[];
    additionalProperties?: boolean;
  };
  handler: (args: Record<string, unknown>) => Promise<unknown> | unknown;
}

const SUPPORTED_PROTOCOL_VERSIONS = new Set(['2025-06-18', '2025-03-26', '2024-11-05']);
const DEFAULT_PROTOCOL_VERSION = '2024-11-05';

export class McpProtocolDispatcher {
  private readonly toolsByName = new Map<string, McpToolDefinition>();
  private readonly toolList: McpToolDefinition[];

  public constructor(tools: readonly McpToolDefinition[]) {
    this.toolList = [...tools];
    for (const tool of tools) {
      this.toolsByName.set(tool.name, tool);
    }
  }

  public async handleRawFrame(rawText: string): Promise<JsonRpcResponse | JsonRpcResponse[] | null> {
    let parsed: unknown;
    try {
      parsed = JSON.parse(rawText);
    } catch (err) {
      return {
        jsonrpc: '2.0',
        id: null,
        error: {
          code: -32700,
          message: `Parse error: ${err instanceof Error ? err.message : String(err)}`,
        },
      };
    }

    if (Array.isArray(parsed)) {
      if (parsed.length === 0) {
        return {
          jsonrpc: '2.0',
          id: null,
          error: { code: -32600, message: 'Invalid Request: empty batch' },
        };
      }
      const responses: JsonRpcResponse[] = [];
      for (const item of parsed) {
        const res = await this.handleSingleObject(item);
        if (res !== null) responses.push(res);
      }
      return responses.length > 0 ? responses : null;
    }

    return this.handleSingleObject(parsed);
  }

  public async handleSingleObject(msg: unknown): Promise<JsonRpcResponse | null> {
    if (typeof msg !== 'object' || msg === null || Array.isArray(msg)) {
      return {
        jsonrpc: '2.0',
        id: null,
        error: { code: -32600, message: 'Invalid Request: expected JSON object' },
      };
    }

    const rec = msg as Record<string, unknown>;
    const hasId = Object.prototype.hasOwnProperty.call(rec, 'id') && rec['id'] !== undefined;
    const reqId = hasId ? (rec['id'] as string | number | null) : null;

    if (rec['jsonrpc'] !== '2.0' || typeof rec['method'] !== 'string') {
      return {
        jsonrpc: '2.0',
        id: reqId,
        error: { code: -32600, message: 'Invalid Request: jsonrpc must be "2.0" and method must be string' },
      };
    }

    const method = rec['method'];
    const rawParams = rec['params'];
    const params =
      typeof rawParams === 'object' && rawParams !== null && !Array.isArray(rawParams)
        ? (rawParams as Record<string, unknown>)
        : {};

    // Notifications (no `id`) MUST NOT emit a response frame in JSON-RPC 2.0 / MCP
    if (!hasId) {
      return null;
    }

    if (method === 'initialize') {
      const requested = typeof params['protocolVersion'] === 'string' ? params['protocolVersion'] : '';
      const negotiated = SUPPORTED_PROTOCOL_VERSIONS.has(requested) ? requested : DEFAULT_PROTOCOL_VERSION;
      return {
        jsonrpc: '2.0',
        id: reqId,
        result: {
          protocolVersion: negotiated,
          capabilities: {
            tools: { listChanged: false },
          },
          serverInfo: {
            name: 'sovana-mcp',
            version: '0.1.0',
          },
        },
      };
    }

    if (method === 'notifications/initialized' || method.startsWith('notifications/')) {
      return { jsonrpc: '2.0', id: reqId, result: {} };
    }

    if (method === 'ping') {
      return { jsonrpc: '2.0', id: reqId, result: {} };
    }

    if (method === 'tools/list') {
      return {
        jsonrpc: '2.0',
        id: reqId,
        result: {
          tools: this.toolList.map((t) => ({
            name: t.name,
            description: t.description,
            inputSchema: t.inputSchema,
          })),
        },
      };
    }

    if (method === 'tools/call') {
      const toolName = params['name'];
      if (typeof toolName !== 'string' || toolName.length === 0) {
        return {
          jsonrpc: '2.0',
          id: reqId,
          error: { code: -32602, message: 'Invalid params: "name" must be a non-empty string' },
        };
      }

      const tool = this.toolsByName.get(toolName);
      if (!tool) {
        return {
          jsonrpc: '2.0',
          id: reqId,
          error: { code: -32602, message: `Unknown tool: ${toolName}` },
        };
      }

      const rawArgs = params['arguments'];
      const toolArgs =
        typeof rawArgs === 'object' && rawArgs !== null && !Array.isArray(rawArgs)
          ? (rawArgs as Record<string, unknown>)
          : {};

      try {
        const output = await tool.handler(toolArgs);
        return {
          jsonrpc: '2.0',
          id: reqId,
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
        const errMsg = err instanceof Error ? err.message : String(err);
        return {
          jsonrpc: '2.0',
          id: reqId,
          result: {
            content: [
              {
                type: 'text',
                text: JSON.stringify({ error: errMsg }),
              },
            ],
            isError: true,
          },
        };
      }
    }

    return {
      jsonrpc: '2.0',
      id: reqId,
      error: { code: -32601, message: `Method not found: ${method}` },
    };
  }
}
