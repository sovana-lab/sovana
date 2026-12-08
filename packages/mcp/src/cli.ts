#!/usr/bin/env node
import { runContextSyncCli } from './contextSync.js';
import { MCP_SERVER_NAME, MCP_SERVER_VERSION, startStdioServer } from './server.js';

const args = process.argv.slice(2);
if (args.includes('--version') || args.includes('-v')) {
  process.stdout.write(`${MCP_SERVER_NAME} ${MCP_SERVER_VERSION}\n`);
  process.exit(0);
}
if (args.includes('--help') || args.includes('-h')) {
  process.stdout.write(
    `${MCP_SERVER_NAME} ${MCP_SERVER_VERSION}\n` +
      'Zero-dependency MCP stdio server for SOVANA deterministic Vietnamese astronomical calendar, GIS, Zi Wei Dou Shu, Bazi, I-Ching, Hop Ban, Trạch Nhật, Retrodictive Sweep, Birth-Hour Rectification & Opt-in Destiny Memory.\n' +
      'Usage:\n' +
      '  sovana-mcp [--version | --help]\n' +
      '  sovana-mcp --sync-context [--source claude|antigravity|all] [--days 30] [--dry-run] [--apply] [--slug self] [--format json|markdown]\n' +
      'Connect via any MCP host (Claude Desktop, Cursor, Windsurf, Antigravity) using stdio transport.\n',
  );
  process.exit(0);
}
if (args.includes('--sync-context')) {
  const res = runContextSyncCli(args);
  if (res.stdout) process.stdout.write(res.stdout);
  if (res.stderr) process.stderr.write(res.stderr);
  process.exit(res.exitCode);
}

startStdioServer();
