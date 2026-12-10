import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = resolve(fileURLToPath(import.meta.url), '..');
const ROOT = resolve(__dirname, '..');
const IS_WIN = process.platform === 'win32';
const PKG_DIRS = ['packages/geo-time', 'packages/kernel', 'packages/solver', 'packages/mcp'];

function runCmd(cmd, args, cwd) {
  const res = IS_WIN
    ? spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', [cmd, ...args].join(' ')], {
        cwd,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
      })
    : spawnSync(cmd, args, {
        cwd,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
      });
  if (res.status !== 0) {
    throw new Error(
      `Command failed (${cmd} ${args.join(' ')}) in ${cwd}:\nSTDOUT:\n${res.stdout}\nSTDERR:\n${res.stderr}`,
    );
  }
  return res.stdout.trim();
}

const workDir = mkdtempSync(join(tmpdir(), 'sovana-packed-npx-'));
try {
  const rootPkg = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8'));
  const version = rootPkg.version;
  const tarballs = {};

  // 1. Pack all 4 workspace packages with pnpm pack (rewrites workspace:* -> exact semver)
  for (const relDir of PKG_DIRS) {
    const pkgDir = join(ROOT, relDir);
    const pkgJson = JSON.parse(readFileSync(join(pkgDir, 'package.json'), 'utf8'));
    runCmd('pnpm', ['pack', '--pack-destination', workDir], pkgDir);
    const tgzName = `${pkgJson.name.replace('@', '').replace('/', '-')}-${version}.tgz`;
    tarballs[pkgJson.name] = tgzName;
  }

  // 2. Install packed tarballs in an isolated directory OUTSIDE the monorepo (100% offline)
  const testPkg = {
    name: 'sovana-offline-npx-smoke',
    private: true,
    dependencies: {
      'sovana-mcp': `file:./${tarballs['sovana-mcp']}`,
    },
    overrides: {
      'sovana-geo-time': `file:./${tarballs['sovana-geo-time']}`,
      'sovana-kernel': `file:./${tarballs['sovana-kernel']}`,
      'sovana-solver': `file:./${tarballs['sovana-solver']}`,
    },
  };
  writeFileSync(join(workDir, 'package.json'), `${JSON.stringify(testPkg, null, 2)}\n`, 'utf8');
  runCmd('npm', ['install', '--offline', '--no-audit', '--no-fund'], workDir);

  // 3. Verify packed sovana-mcp/package.json has zero leftover `workspace:` references
  const installedMcpPkg = JSON.parse(
    readFileSync(join(workDir, 'node_modules', 'sovana-mcp', 'package.json'), 'utf8'),
  );
  for (const [dep, spec] of Object.entries(installedMcpPkg.dependencies ?? {})) {
    if (String(spec).startsWith('workspace:')) {
      throw new Error(`Packed sovana-mcp still contains workspace protocol for ${dep}: ${spec}`);
    }
  }

  // 4. Verify CLI via npx --no-install sovana-mcp --version
  const verOut = runCmd('npx', ['--no-install', 'sovana-mcp', '--version'], workDir);
  if (verOut !== `sovana-mcp ${version}`) {
    throw new Error(`Unexpected version output from packed CLI: "${verOut}" (expected "sovana-mcp ${version}")`);
  }

  // 5. Execute real stdio JSON-RPC 2.0 calls across ALL 7 tools from outside the monorepo
  const cliPath = join(workDir, 'node_modules', 'sovana-mcp', 'dist', 'cli.js');
  const requests = [
    { jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-03-26' } },
    { jsonrpc: '2.0', method: 'notifications/initialized' },
    { jsonrpc: '2.0', id: 2, method: 'tools/list' },
    {
      jsonrpc: '2.0',
      id: 3,
      method: 'tools/call',
      params: { name: 'resolve_vietnam_location', arguments: { query: 'Sài Gòn' } },
    },
    {
      jsonrpc: '2.0',
      id: 4,
      method: 'tools/call',
      params: {
        name: 'convert_vietnam_calendar',
        arguments: { year: 1968, month: 5, day: 15, hour: 1, minute: 15, location: 'Sài Gòn' },
      },
    },
    {
      jsonrpc: '2.0',
      id: 5,
      method: 'tools/call',
      params: {
        name: 'compile_ziwei_chart',
        arguments: { year: 1990, month: 6, day: 15, hour: 14, minute: 30, gender: 'male', location: 'Hà Nội', silo: 'all', targetYear: 2026 },
      },
    },
    {
      jsonrpc: '2.0',
      id: 6,
      method: 'tools/call',
      params: {
        name: 'compile_bazi_chart',
        arguments: { year: 1985, month: 4, day: 16, hour: 10, gender: 'female', location: 'Huế' },
      },
    },
    {
      jsonrpc: '2.0',
      id: 7,
      method: 'tools/call',
      params: {
        name: 'cast_iching_hexagram',
        arguments: { nowMs: Date.UTC(2026, 10, 26, 9, 0, 0), lines: [7, 8, 9, 7, 6, 8] },
      },
    },
    {
      jsonrpc: '2.0',
      id: 8,
      method: 'tools/call',
      params: {
        name: 'compare_charts_hopban',
        arguments: {
          personA: { label: 'A', year: 1992, month: 3, day: 9, hour: 10, gender: 'male', location: 'Hà Nội' },
          personB: { label: 'B', year: 1994, month: 9, day: 21, hour: 16, gender: 'female', location: 'Đà Nẵng' },
          targetYear: 2026,
        },
      },
    },
    {
      jsonrpc: '2.0',
      id: 9,
      method: 'tools/call',
      params: {
        name: 'find_auspicious_dates',
        arguments: {
          startDate: '2026-06-01',
          endDate: '2026-06-14',
          activity: 'khai-truong',
          location: 'Hà Nội',
          birth: { year: 1990, month: 6, day: 15, hour: 14, minute: 30, gender: 'male', location: 'Hà Nội' },
        },
      },
    },
    {
      jsonrpc: '2.0',
      id: 10,
      method: 'tools/call',
      params: {
        name: 'sweep_past_years',
        arguments: {
          year: 1990,
          month: 6,
          day: 15,
          hour: 14,
          minute: 30,
          gender: 'male',
          location: 'Hà Nội',
          fromYear: 2023,
          toYear: 2026,
        },
      },
    },
    {
      jsonrpc: '2.0',
      id: 11,
      method: 'tools/call',
      params: {
        name: 'rectify_birth_hour',
        arguments: {
          mode: 'init',
          year: 1990,
          month: 6,
          day: 15,
          gender: 'male',
          location: 'Hà Nội',
          certaintyMode: 'UNKNOWN',
          age: 35,
        },
      },
    },
    {
      jsonrpc: '2.0',
      id: 12,
      method: 'tools/call',
      params: {
        name: 'manage_dossier',
        arguments: { action: 'list' },
      },
    },
    {
      jsonrpc: '2.0',
      id: 13,
      method: 'tools/call',
      params: {
        name: 'cast_western_natal',
        arguments: {
          birth: {
            name: 'Hanoi Sample',
            utcIso: '1990-06-15T07:30:00Z',
            latitudeDeg: 21.0285,
            longitudeDeg: 105.8542,
          },
          options: {
            zodiac: 'tropical',
            houseSystem: 'placidus',
          },
        },
      },
    },
    {
      jsonrpc: '2.0',
      id: 14,
      method: 'tools/call',
      params: {
        name: 'compile_jyotish_chart',
        arguments: {
          birth: {
            name: 'Hanoi Sample',
            utcIso: '1990-06-15T07:30:00Z',
            latitudeDeg: 21.0285,
            longitudeDeg: 105.8542,
          },
          targetUtcIso: '2026-06-21T12:00:00Z',
        },
      },
    },
  ];

  const replies = await new Promise((resolveDone, rejectDone) => {
    const cleanEnv = { ...process.env };
    delete cleanEnv.SOVANA_DOSSIER_DIR;
    const child = spawn(process.execPath, [cliPath], {
      cwd: workDir,
      env: cleanEnv,
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    const out = [];
    let buf = '';
    let errBuf = '';
    let settled = false;
    const finish = (fn, val) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      fn(val);
    };
    child.stderr.on('data', (c) => {
      errBuf += String(c);
    });
    child.stdout.on('data', (chunk) => {
      buf += String(chunk);
      const parts = buf.split('\n');
      buf = parts.pop() ?? '';
      for (const p of parts) {
        if (p.trim()) out.push(JSON.parse(p.trim()));
      }
      if (out.length === 14) {
        child.kill();
      }
    });
    child.on('close', () => {
      if (out.length === 14) {
        if (errBuf) finish(rejectDone, new Error(`Unexpected stderr: ${errBuf}`));
        else finish(resolveDone, out);
      } else {
        finish(rejectDone, new Error(`Child exited early with ${out.length}/14 replies; stderr=${errBuf}`));
      }
    });
    child.on('error', (err) => finish(rejectDone, err));
    const timer = setTimeout(() => {
      child.kill();
      finish(rejectDone, new Error(`Timed out waiting for 14 replies (got ${out.length}); stderr=${errBuf}`));
    }, 15000);
    for (const r of requests) child.stdin.write(`${JSON.stringify(r)}\n`);
    child.stdin.end();
  });

  if (replies[0].result.serverInfo.version !== version) {
    throw new Error(`Packed MCP server version mismatch: ${replies[0].result.serverInfo.version}`);
  }
  if (replies[1].result.tools.length !== 16) {
    throw new Error(`Expected 16 MCP tools, got ${replies[1].result.tools.length}`);
  }
  for (let i = 2; i < replies.length; i++) {
    if (replies[i].result.isError) {
      throw new Error(`Tool call id=${replies[i].id} returned isError=true: ${replies[i].result.content[0]?.text}`);
    }
  }
  if (replies[3].result.structuredContent.temporal.timezone.utcOffsetSeconds !== 28800) {
    throw new Error('1968 Saigon UTC+8 historical timezone failed in standalone packed tarball!');
  }
  if (!/^[0-9a-f]{64}$/.test(replies[4].result.structuredContent.chartSha256)) {
    throw new Error('Packed Zi Wei chartSha256 missing or invalid!');
  }
  if (
    replies[4].result.structuredContent.ziwei?.bacPhaiPhiTinh?.silo !== 'bac-phai-phi-tinh' ||
    !replies[4].result.structuredContent.phiTinhSummary?.laiNhanCung?.primaryPalaceName
  ) {
    throw new Error('Packed Zi Wei bac-phai-phi-tinh or phiTinhSummary missing!');
  }
  const hb = replies[7].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(hb.sha256) ||
    hb.report?.chaMeConCai?.mode !== 'CHA_ME_CON_CAI' ||
    hb.report?.chaMeConCai?.pillars?.length !== 5 ||
    hb.report?.chaMeConCai?.totalScore < 15 ||
    hb.report?.chaMeConCai?.totalScore > 99
  ) {
    throw new Error('Packed compare_charts_hopban 3-mode (CHA_ME_CON_CAI) verification failed!');
  }
  const tn = replies[8].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(tn.sha256) ||
    tn.days?.length !== 14 ||
    !tn.personalized ||
    tn.days[0]?.hoangDaoHours?.length !== 6 ||
    !tn.days.some((d) => Array.isArray(d.clashReasons) && d.clashReasons.length > 0)
  ) {
    throw new Error('Packed find_auspicious_dates verification failed!');
  }
  const sw = replies[9].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(sw.sweepSha256) ||
    sw.years?.length !== 4 ||
    sw.years[0]?.year !== 2023 ||
    sw.years[3]?.year !== 2026
  ) {
    throw new Error('Packed sweep_past_years verification failed!');
  }
  const rc = replies[10].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(rc.sha256) ||
    rc.status !== 'COLLECTING' ||
    rc.candidates?.length !== 12 ||
    !rc.nextQuestion?.id
  ) {
    throw new Error('Packed rectify_birth_hour verification failed!');
  }
  const ds = replies[11].result.structuredContent;
  if (ds.enabled !== false || !ds.optInConfigExample?.mcpServers?.sovana?.env?.SOVANA_DOSSIER_DIR) {
    throw new Error('Packed manage_dossier default opt-in guard failed!');
  }
  const wn = replies[12].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(wn.sha256) ||
    wn.ephemerisSource !== 'SVNEPH02_JPL_DE440S' ||
    !Array.isArray(wn.bodies) ||
    wn.bodies.length !== 19
  ) {
    throw new Error(
      `Packed cast_western_natal standalone WASM verification failed: ephemerisSource=${wn.ephemerisSource}, bodies=${wn.bodies?.length}`,
    );
  }
  const jy = replies[13].result.structuredContent;
  if (
    !/^[0-9a-f]{64}$/.test(jy.sha256) ||
    jy.contractVersion !== 'jyotish-v1' ||
    jy.ephemerisSource !== 'SVNEPH02_JPL_DE440S' ||
    jy.ayanamsaMode !== 'sidereal_lahiri' ||
    !Array.isArray(jy.grahas) ||
    jy.grahas.length !== 9 ||
    !Array.isArray(jy.vimshottariDasha?.mahadashas) ||
    jy.vimshottariDasha.mahadashas.length !== 9
  ) {
    throw new Error(
      `Packed compile_jyotish_chart standalone WASM verification failed: contractVersion=${jy.contractVersion}, ephemerisSource=${jy.ephemerisSource}`,
    );
  }

  const syncOut = runCmd(
    'npx',
    [
      '--no-install',
      'sovana-mcp',
      '--sync-context',
      '--dry-run',
      '--claude-dir',
      workDir,
      '--antigravity-dir',
      workDir,
    ],
    workDir,
  );
  const syncParsed = JSON.parse(syncOut);
  if (syncParsed.dryRun !== true || syncParsed.applied !== false) {
    throw new Error('Packed sovana-mcp --sync-context --dry-run check failed!');
  }

  console.log(
    `Standalone packed tarball & offline npx smoke test PASSED — sovana-mcp@${version} (all 16 tools + standalone Rust/WASM SVNEPH02 JPL DE440s + QiMen + Jyotish D1/D9/D10/Vimshottari + 3 Ziwei silos + 3-mode Hợp Bàn + Trạch Nhật + sweep_past_years + rectify_birth_hour + manage_dossier opt-in guard + --sync-context verified outside monorepo)`,
  );
} finally {
  rmSync(workDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
}
