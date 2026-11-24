import type { Readable, Writable } from 'node:stream';

export type FramingMode = 'ndjson' | 'content-length';

export interface ParsedFrame {
  rawText: string;
  framing: FramingMode;
}

/**
 * Dual-mode MCP stdio stream decoder/encoder supporting BOTH:
 * 1. Newline-delimited JSON-RPC (`{...}\n`) — MCP 2024-11-05 / 2025-03-26 standard
 * 2. LSP-style `Content-Length: <bytes>\r\n\r\n{...}` — legacy MCP hosts & inspectors
 *
 * Operates strictly on raw UTF-8 `Buffer` byte offsets so multi-byte Vietnamese strings
 * (`Hà Nội`, `Mậu Thân`, `Đà Nẵng`) never corrupt `Content-Length` framing.
 */
export class StdioFrameCodec {
  private buffer: Buffer = Buffer.alloc(0);

  public push(chunk: Buffer | string): ParsedFrame[] {
    const incoming = typeof chunk === 'string' ? Buffer.from(chunk, 'utf8') : chunk;
    if (incoming.length === 0) return [];
    this.buffer = this.buffer.length === 0 ? incoming : Buffer.concat([this.buffer, incoming]);
    return this.drain(false);
  }

  public flush(): ParsedFrame[] {
    return this.drain(true);
  }

  private drain(isEof: boolean): ParsedFrame[] {
    const frames: ParsedFrame[] = [];

    while (this.buffer.length > 0) {
      // Skip leading CR/LF/space/tab between frames
      let lead = 0;
      while (lead < this.buffer.length) {
        const b = this.buffer[lead]!;
        if (b === 0x0d || b === 0x0a || b === 0x20 || b === 0x09) {
          lead++;
        } else {
          break;
        }
      }
      if (lead > 0) {
        this.buffer = this.buffer.subarray(lead);
      }
      if (this.buffer.length === 0) break;

      // Auto-detect Content-Length header (ASCII case-insensitive 'content-length:')
      const headPreview = this.buffer.subarray(0, Math.min(this.buffer.length, 32)).toString('ascii');
      if (/^content-length\s*:/i.test(headPreview)) {
        const crlfSep = this.buffer.indexOf('\r\n\r\n');
        const lfSep = this.buffer.indexOf('\n\n');
        let headerEnd = -1;
        let sepLen = 0;
        if (crlfSep !== -1 && (lfSep === -1 || crlfSep < lfSep)) {
          headerEnd = crlfSep;
          sepLen = 4;
        } else if (lfSep !== -1) {
          headerEnd = lfSep;
          sepLen = 2;
        }

        if (headerEnd === -1) {
          // Wait for complete header block
          break;
        }

        const headerStr = this.buffer.subarray(0, headerEnd).toString('ascii');
        const match = /content-length\s*:\s*(\d+)/i.exec(headerStr);
        if (!match) {
          // Malformed header: drop past separator so stream does not livelock
          this.buffer = this.buffer.subarray(headerEnd + sepLen);
          frames.push({ rawText: headerStr, framing: 'content-length' });
          continue;
        }

        const byteLen = Number.parseInt(match[1]!, 10);
        const bodyStart = headerEnd + sepLen;
        if (this.buffer.length < bodyStart + byteLen) {
          // Wait for full UTF-8 byte body
          break;
        }

        const bodyBytes = this.buffer.subarray(bodyStart, bodyStart + byteLen);
        this.buffer = this.buffer.subarray(bodyStart + byteLen);
        frames.push({
          rawText: bodyBytes.toString('utf8'),
          framing: 'content-length',
        });
        continue;
      }

      // Otherwise: Newline-delimited JSON-RPC
      const nlIdx = this.buffer.indexOf(0x0a); // '\n'
      if (nlIdx === -1) {
        if (isEof) {
          const tail = this.buffer.toString('utf8').trim();
          this.buffer = Buffer.alloc(0);
          if (tail.length > 0) {
            frames.push({ rawText: tail, framing: 'ndjson' });
          }
        }
        break;
      }

      const lineBytes = this.buffer.subarray(0, nlIdx);
      this.buffer = this.buffer.subarray(nlIdx + 1);
      const line = lineBytes.toString('utf8').trim();
      if (line.length > 0) {
        frames.push({ rawText: line, framing: 'ndjson' });
      }
    }

    return frames;
  }

  public static encode(payload: unknown, framing: FramingMode): Buffer {
    const json = JSON.stringify(payload);
    if (framing === 'content-length') {
      const body = Buffer.from(json, 'utf8');
      const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii');
      return Buffer.concat([header, body]);
    }
    return Buffer.from(`${json}\n`, 'utf8');
  }
}

export function attachStdioServer(
  input: Readable,
  output: Writable,
  onFrame: (rawText: string) => Promise<unknown | null> | unknown | null,
): { close: () => void } {
  const codec = new StdioFrameCodec();
  let queue: Promise<void> = Promise.resolve();

  const processFrames = (frames: ParsedFrame[]): void => {
    for (const frame of frames) {
      queue = queue.then(async () => {
        const response = await onFrame(frame.rawText);
        if (response !== null && response !== undefined) {
          output.write(StdioFrameCodec.encode(response, frame.framing));
        }
      });
    }
  };

  const onData = (chunk: Buffer | string): void => {
    processFrames(codec.push(chunk));
  };

  const onEnd = (): void => {
    processFrames(codec.flush());
  };

  input.on('data', onData);
  input.on('end', onEnd);

  return {
    close: () => {
      input.off('data', onData);
      input.off('end', onEnd);
    },
  };
}
