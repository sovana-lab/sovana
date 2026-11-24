import { PassThrough } from 'node:stream';
import { describe, expect, it } from 'vitest';
import { StdioFrameCodec, attachStdioServer, createSovanaMcpDispatcher } from '../src/index.js';

describe('@sovana/mcp JSON-RPC 2.0 & Dual Framing Server', () => {
  it('handles initialize, notifications/initialized, ping, and tools/list cleanly', async () => {
    const dispatcher = createSovanaMcpDispatcher();

    const initRes = await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: '2024-11-05',
        capabilities: {},
        clientInfo: { name: 'vitest-client', version: '1.0.0' },
      },
    });
    expect(initRes).toMatchObject({
      jsonrpc: '2.0',
      id: 1,
      result: {
        protocolVersion: '2024-11-05',
        serverInfo: { name: 'sovana-mcp', version: '0.1.0' },
      },
    });

    // Notification without id MUST return null (no frame emitted)
    const notifRes = await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      method: 'notifications/initialized',
    });
    expect(notifRes).toBeNull();

    const pingRes = await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 2,
      method: 'ping',
    });
    expect(pingRes).toEqual({ jsonrpc: '2.0', id: 2, result: {} });

    const listRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 3,
      method: 'tools/list',
    })) as { result: { tools: Array<{ name: string }> } };

    const names = listRes.result.tools.map((t) => t.name);
    expect(names).toEqual([
      'sovana_resolve_location',
      'sovana_normalize_birth',
      'sovana_cast_chart',
      'sovana_solve_dag',
      'sovana_rectify_birth_hour',
    ]);
  });

  it('executes all 5 MCP tools end-to-end with deterministic SHA-256', async () => {
    const dispatcher = createSovanaMcpDispatcher();

    // 1. sovana_resolve_location (63 <-> 34 + historical alias + islands)
    const locRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'loc-1',
      method: 'tools/call',
      params: {
        name: 'sovana_resolve_location',
        arguments: { query: 'Sài Gòn' },
      },
    })) as { result: { isError: boolean; structuredContent: Record<string, unknown> } };
    expect(locRes.result.isError).toBe(false);
    expect(locRes.result.structuredContent['sha256']).toMatch(/^[0-9a-f]{64}$/);

    // 2. sovana_normalize_birth (1968 Saigon RVN UTC+8 -> 00:25 Giờ Tý + migration)
    const normRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'norm-1',
      method: 'tools/call',
      params: {
        name: 'sovana_normalize_birth',
        arguments: {
          year: 1968,
          month: 5,
          day: 15,
          hour: 1,
          minute: 15,
          location: 'Sài Gòn',
          migrationDestination: 'Hà Nội',
        },
      },
    })) as {
      result: {
        isError: boolean;
        structuredContent: {
          temporal: { trueSolarTime: { shichenBranch: number; hour: number; minute: number } };
          sha256: string;
        };
      };
    };
    expect(normRes.result.isError).toBe(false);
    expect(normRes.result.structuredContent.temporal.trueSolarTime.shichenBranch).toBe(0); // Giờ Tý!
    expect(normRes.result.structuredContent.temporal.trueSolarTime.hour).toBe(0);
    expect(normRes.result.structuredContent.temporal.trueSolarTime.minute).toBe(25);

    // 3. sovana_cast_chart (1980 Can Canh Fork + Mai Hoa)
    const castRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'cast-1',
      method: 'tools/call',
      params: {
        name: 'sovana_cast_chart',
        arguments: {
          year: 1980,
          month: 8,
          day: 15,
          hour: 9,
          minute: 30,
          location: 'Đà Nẵng',
          migrationDestination: 'TP.HCM',
          gender: 'male',
          castMaiHoa: true,
        },
      },
    })) as {
      result: {
        isError: boolean;
        structuredContent: {
          chart: { empiricalForks: { hasSihuaFork: boolean } };
          sha256: string;
        };
      };
    };
    expect(castRes.result.isError).toBe(false);
    expect(castRes.result.structuredContent.chart.empiricalForks.hasSihuaFork).toBe(true);
    expect(castRes.result.structuredContent.sha256).toMatch(/^[0-9a-f]{64}$/);

    // 4. sovana_solve_dag
    const dagRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'dag-1',
      method: 'tools/call',
      params: {
        name: 'sovana_solve_dag',
        arguments: {
          year: 1980,
          month: 8,
          day: 15,
          hour: 9,
          minute: 30,
          location: 'Đà Nẵng',
          gender: 'male',
        },
      },
    })) as {
      result: {
        isError: boolean;
        structuredContent: {
          report: { nodes: unknown[]; conflicts: unknown[] };
          sha256: string;
        };
      };
    };
    expect(dagRes.result.isError).toBe(false);
    expect(Array.isArray(dagRes.result.structuredContent.report.nodes)).toBe(true);
    expect(dagRes.result.structuredContent.sha256).toMatch(/^[0-9a-f]{64}$/);

    // 5. sovana_rectify_birth_hour (initial + multi-step answer + invariant intersection)
    const rectRes = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'rect-1',
      method: 'tools/call',
      params: {
        name: 'sovana_rectify_birth_hour',
        arguments: {
          candidateBranches: [0, 1, 2],
        },
      },
    })) as {
      result: {
        isError: boolean;
        structuredContent: {
          state: Record<string, unknown>;
          nextQuestion: { questionId: string; question: { options: Array<{ id: string }> } } | null;
          sha256: string;
        };
      };
    };
    expect(rectRes.result.isError).toBe(false);
    expect(rectRes.result.structuredContent.state['status']).toBe('ACTIVE');
    expect(rectRes.result.structuredContent.nextQuestion).not.toBeNull();
    expect(rectRes.result.structuredContent.sha256).toMatch(/^[0-9a-f]{64}$/);

    const qId = rectRes.result.structuredContent.nextQuestion!.questionId;
    const optId = rectRes.result.structuredContent.nextQuestion!.question.options[0]!.id;

    const rectStep2 = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'rect-2',
      method: 'tools/call',
      params: {
        name: 'sovana_rectify_birth_hour',
        arguments: {
          state: rectRes.result.structuredContent.state,
          answers: [{ questionId: qId, answerValue: optId }],
          year: 1980,
          month: 8,
          day: 15,
          location: 'Đà Nẵng',
          gender: 'male',
          computeIntersection: true,
        },
      },
    })) as {
      result: {
        isError: boolean;
        structuredContent: {
          invariantIntersection: { mode: string } | null;
        };
      };
    };
    expect(rectStep2.result.isError).toBe(false);
    expect(rectStep2.result.structuredContent.invariantIntersection?.mode).toBe('INVARIANT_INTERSECTION');

    // Error handling checks
    const unkTool = (await dispatcher.handleSingleObject({
      jsonrpc: '2.0',
      id: 'err-1',
      method: 'tools/call',
      params: { name: 'unknown_tool', arguments: {} },
    })) as { error: { code: number } };
    expect(unkTool.error.code).toBe(-32602);

    const parseErr = (await dispatcher.handleRawFrame('{broken-json')) as { error: { code: number } };
    expect(parseErr.error.code).toBe(-32700);
  });

  it('auto-detects both NDJSON and multi-byte UTF-8 Content-Length frames over stdio streams', async () => {
    const input = new PassThrough();
    const output = new PassThrough();
    const dispatcher = createSovanaMcpDispatcher();
    const server = attachStdioServer(input, output, (raw) => dispatcher.handleRawFrame(raw));

    const chunks: Buffer[] = [];
    output.on('data', (c: Buffer) => chunks.push(c));

    // Send 1st request via Content-Length with multi-byte Vietnamese UTF-8 ('Hoàng Sa')
    const clBody = JSON.stringify({
      jsonrpc: '2.0',
      id: 'cl-utf8',
      method: 'tools/call',
      params: { name: 'sovana_resolve_location', arguments: { query: 'Hoàng Sa' } },
    });
    input.write(StdioFrameCodec.encode(JSON.parse(clBody), 'content-length'));

    // Send 2nd request via NDJSON
    input.write(`${JSON.stringify({ jsonrpc: '2.0', id: 'nd-ping', method: 'ping' })}\n`);
    input.end();

    await new Promise((r) => setTimeout(r, 40));
    server.close();

    const combined = Buffer.concat(chunks);
    const rxCodec = new StdioFrameCodec();
    const decoded = rxCodec.push(combined);
    expect(decoded).toHaveLength(2);
    expect(decoded[0]?.framing).toBe('content-length');
    expect(JSON.parse(decoded[0]!.rawText).id).toBe('cl-utf8');
    expect(decoded[1]?.framing).toBe('ndjson');
    expect(JSON.parse(decoded[1]!.rawText).id).toBe('nd-ping');
  });
});
