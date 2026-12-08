import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { attachLifeContextSummary, resolveDossierDir, validateSlug } from './dossier.js';

export type ContextSyncSource = 'claude' | 'antigravity' | 'all';
export type ContextSyncFormat = 'json' | 'markdown';

export interface RedactionCounts {
  codeBlocks: number;
  secrets: number;
  emails: number;
  filePaths: number;
}

export interface ContextThemeCount {
  theme: string;
  labelVi: string;
  mentions: number;
}

export interface ContextIntensityPeriod {
  weekIso: string;
  promptCount: number;
  intensity: 'low' | 'moderate' | 'high';
}

export interface LifeWorkContextSummary {
  schemaVersion: '1.0.0';
  generatedAt: string;
  source: ContextSyncSource;
  windowDays: number;
  filesScanned: number;
  promptsAnalyzed: number;
  primaryWorkDomain: string;
  primaryWorkDomainLabelVi: string;
  recurringThemes: ContextThemeCount[];
  activeProjectsOrGoals: string[];
  intensityPeriods: ContextIntensityPeriod[];
  redactionCounts: RedactionCounts;
  markdownSummary: string;
}

export interface ContextSyncOptions {
  source?: ContextSyncSource | undefined;
  days?: number | undefined;
  dryRun?: boolean | undefined;
  apply?: boolean | undefined;
  slug?: string | undefined;
  format?: ContextSyncFormat | undefined;
  claudeDir?: string | undefined;
  antigravityDir?: string | undefined;
  nowMs?: number | undefined;
  env?: NodeJS.ProcessEnv | undefined;
}

export interface ContextSyncResult {
  dryRun: boolean;
  applied: boolean;
  writtenPath: string | null;
  slug: string;
  summary: LifeWorkContextSummary;
}

const MAX_FILES = 50;
const MAX_FILE_BYTES = 2 * 1024 * 1024;
const MAX_PROMPTS = 500;

interface DomainSpec {
  id: string;
  labelVi: string;
  goalLabel: string;
  keywords: readonly RegExp[];
}

const DOMAIN_TAXONOMY: readonly DomainSpec[] = [
  {
    id: 'software_engineering',
    labelVi: 'Kỹ thuật phần mềm & Hạ tầng',
    goalLabel: 'Software Architecture & Engineering Delivery',
    keywords: [
      /\b(software|engineering|typescript|javascript|python|rust|vitest|pytest|pnpm|docker|kubernetes|api|backend|frontend|compiler|refactor|deploy|database|postgres|sql|github|git|build|release)\b/iu,
      /(?<![\p{L}\p{N}_])(lập trình|mã nguồn|kiến trúc|triển khai|hệ thống)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    id: 'ai_ml_data',
    labelVi: 'AI Agents & Dữ liệu',
    goalLabel: 'AI Agents, Automation & Evaluation',
    keywords: [
      /\b(mcp|agent|llm|model|prompt|rag|embedding|evaluation|benchmark|inference|training|claude|gemini|openai|workflow)\b/iu,
      /(?<![\p{L}\p{N}_])(trí tuệ nhân tạo|tác tử|tự động hóa)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    id: 'finance_business',
    labelVi: 'Tài chính, Kinh doanh & Đầu tư',
    goalLabel: 'Financial Planning & Business Growth',
    keywords: [
      /\b(revenue|pricing|profit|cashflow|budget|invest|valuation|startup|cofounder|market|equity|margin|saas|customer)\b/iu,
      /(?<![\p{L}\p{N}_])(tài chính|dòng tiền|đầu tư|kinh doanh|khởi nghiệp|cổ phần|bất động sản|lợi nhuận)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    id: 'law_governance',
    labelVi: 'Pháp lý, Bản quyền & Quản trị',
    goalLabel: 'Licensing, Governance & Compliance',
    keywords: [
      /\b(license|agpl|trademark|compliance|policy|audit|governance|legal|contract|privacy|security|gdpr)\b/iu,
      /(?<![\p{L}\p{N}_])(pháp lý|hợp đồng|bản quyền|tuân thủ|quy chế|quản trị)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    id: 'product_design',
    labelVi: 'Sản phẩm & Thiết kế trải nghiệm',
    goalLabel: 'Product Strategy & UX Design',
    keywords: [
      /\b(product|roadmap|ux|ui|design|user|onboarding|retention|conversion|feature|launch|spec)\b/iu,
      /(?<![\p{L}\p{N}_])(sản phẩm|người dùng|trải nghiệm|thiết kế|chiến lược)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    id: 'research_education',
    labelVi: 'Nghiên cứu, Học thuật & Viết lách',
    goalLabel: 'Research, Writing & Knowledge Synthesis',
    keywords: [
      /\b(research|paper|study|writing|documentation|publish|teaching|curriculum|thesis|analysis)\b/iu,
      /(?<![\p{L}\p{N}_])(nghiên cứu|tài liệu|học thuật|giảng dạy|phân tích)(?![\p{L}\p{N}_])/iu,
    ],
  },
];

interface ThemeSpec {
  theme: string;
  labelVi: string;
  goalLabel: string;
  keywords: readonly RegExp[];
}

const THEME_TAXONOMY: readonly ThemeSpec[] = [
  {
    theme: 'software_engineering',
    labelVi: 'Phát triển phần mềm & Hệ thống',
    goalLabel: 'Shipping software systems reliably',
    keywords: [
      /\b(typescript|python|rust|test|release|package|cli|server|schema|typecheck|bug)\b/iu,
      /(?<![\p{L}\p{N}_])(phần mềm|lập trình|kiểm thử|phát hành)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    theme: 'ai_agents',
    labelVi: 'Thiết kế AI Agent & MCP',
    goalLabel: 'Building deterministic agent & MCP tooling',
    keywords: [/\b(mcp|agent|skill|plugin|tool|hallucination|prompt|memory|context)\b/iu],
  },
  {
    theme: 'metaphysics_astrology',
    labelVi: 'Nghiên cứu Tử Vi · Bát Tự · Chu Dịch',
    goalLabel: 'Chart analysis, rectification & destiny calibration',
    keywords: [
      /(?<![\p{L}\p{N}_])(tử vi|bát tự|chu dịch|dịch số|lục hào|hợp bàn|trạch nhật|đại hạn|đại vận|lưu niên|phi tinh|tứ hóa|nghiệm lý|giờ sinh|định bàn)(?![\p{L}\p{N}_])/iu,
      /\b(ziwei|bazi|iching|sihua|shichen)\b/iu,
    ],
  },
  {
    theme: 'career_decisions',
    labelVi: 'Định hướng sự nghiệp & Chuyển giai đoạn',
    goalLabel: 'Career role fit & milestone planning',
    keywords: [
      /\b(career|job|promotion|founder|role|offer|transition|leadership|team)\b/iu,
      /(?<![\p{L}\p{N}_])(công danh|sự nghiệp|chuyển việc|thăng tiến|cộng sự|đồng sáng lập)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    theme: 'finance_investment',
    labelVi: 'Quản trị dòng tiền & Tích sản',
    goalLabel: 'Cashflow discipline & asset accumulation',
    keywords: [
      /\b(finance|cashflow|invest|asset|income|saving|risk|debt|real estate)\b/iu,
      /(?<![\p{L}\p{N}_])(tài lộc|tiền bạc|tích sản|nhà đất|điền trạch|vốn|nợ)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    theme: 'family_relationships',
    labelVi: 'Gia đạo, Hôn nhân & Đối tác',
    goalLabel: 'Partnership & family harmony',
    keywords: [
      /\b(marriage|spouse|family|partner|parent|child|relationship)\b/iu,
      /(?<![\p{L}\p{N}_])(hôn nhân|gia đình|bạn đời|tình duyên|con cái|cha mẹ|vợ chồng)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    theme: 'health_wellbeing',
    labelVi: 'Sức khỏe & Nhịp sinh hoạt',
    goalLabel: 'Sustainable energy, sleep & health rhythm',
    keywords: [
      /\b(health|sleep|stress|burnout|recovery|exercise|medical)\b/iu,
      /(?<![\p{L}\p{N}_])(sức khỏe|giấc ngủ|căng thẳng|tật ách|nghỉ ngơi|bệnh)(?![\p{L}\p{N}_])/iu,
    ],
  },
  {
    theme: 'legal_compliance',
    labelVi: 'Pháp chế, Bảo mật & Tuân thủ',
    goalLabel: 'Privacy, licensing & security hardening',
    keywords: [
      /\b(security|privacy|redact|traversal|symlink|license|agpl|audit|compliance)\b/iu,
      /(?<![\p{L}\p{N}_])(bảo mật|pháp chế|tuân thủ|quyền riêng tư)(?![\p{L}\p{N}_])/iu,
    ],
  },
];

export function scrubSensitiveText(raw: string): { cleaned: string; counts: RedactionCounts } {
  const counts: RedactionCounts = {
    codeBlocks: 0,
    secrets: 0,
    emails: 0,
    filePaths: 0,
  };

  let text = raw;

  // 1. Strip fenced code blocks and inline code spans
  text = text.replace(/```[\s\S]*?```/g, () => {
    counts.codeBlocks++;
    return ' [code] ';
  });
  text = text.replace(/`[^`\n]{1,1000}`/g, () => {
    counts.codeBlocks++;
    return ' [code] ';
  });

  // 2. Strip PEM key blocks
  text = text.replace(
    /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----/g,
    () => {
      counts.secrets++;
      return ' [secret] ';
    },
  );

  // 3. Strip known API keys, tokens, JWTs, Bearer/Basic headers & secret assignments
  const secretPatterns: RegExp[] = [
    /\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\b/g,
    /\b(?:sk-proj-|sk-ant-|sk-|pk_live_|pk_test_|rk_live_|rk_test_|gh[pousr]_|github_pat_|npm_|hf_|xox[baprs]-|AIza)[A-Za-z0-9_-]{10,}\b/g,
    /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/g,
    /\b(?:Bearer|Basic)\s+[A-Za-z0-9._~+/-]{12,}=*/gi,
    /\b(?:api[_-]?key|secret|access[_-]?token|auth[_-]?token|refresh[_-]?token|password|passwd|private[_-]?key|NPM_TOKEN)\s*[:=]\s*["']?[^\s"']{6,}["']?/gi,
    /\b[A-Fa-f0-9]{32,}\b/g,
    /\b(?=[A-Za-z0-9_-]*[A-Z])(?=[A-Za-z0-9_-]*[a-z])(?=[A-Za-z0-9_-]*[0-9])[A-Za-z0-9_-]{28,}\b/g,
  ];
  for (const pat of secretPatterns) {
    text = text.replace(pat, () => {
      counts.secrets++;
      return ' [secret] ';
    });
  }

  // 4. Strip emails
  text = text.replace(/\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b/g, () => {
    counts.emails++;
    return ' [email] ';
  });

  // 5. Strip URLs and filesystem paths (POSIX & Windows; avoids matching plain dates like 15/06/1990)
  text = text.replace(/https?:\/\/[^\s)>\]]+/gi, () => {
    counts.filePaths++;
    return ' [url] ';
  });
  text = text.replace(/[A-Za-z]:\\[^\s"']+/g, () => {
    counts.filePaths++;
    return ' [path] ';
  });
  text = text.replace(
    /(?:^|[\s(])(?:~\/|\/(?:home|Users|var|etc|tmp|opt|usr|srv|mnt)\/)[^\s)>\]]+/g,
    (m) => {
      counts.filePaths++;
      return m.startsWith(' ') || m.startsWith('(') ? `${m[0]}[path]` : '[path]';
    },
  );
  text = text.replace(
    /(?:^|[\s(])(?:\.\.?\/)?[A-Za-z0-9_.-]*(?:[A-Za-z_.])[A-Za-z0-9_.-]*(?:\/[A-Za-z0-9_.-]+){2,}/g,
    (m) => {
      counts.filePaths++;
      return m.startsWith(' ') || m.startsWith('(') ? `${m[0]}[path]` : '[path]';
    },
  );

  const cleaned = text.replace(/\s+/g, ' ').trim();
  return { cleaned, counts };
}

interface ExtractedPrompt {
  timestampMs: number;
  text: string;
}

function extractTextFromContent(content: unknown): string {
  if (typeof content === 'string') return content;
  if (Array.isArray(content)) {
    const parts: string[] = [];
    for (const item of content) {
      if (typeof item === 'string') {
        parts.push(item);
      } else if (item && typeof item === 'object') {
        const obj = item as Record<string, unknown>;
        if (obj.type === 'tool_result' || obj.type === 'tool_use') continue;
        if (typeof obj.text === 'string') parts.push(obj.text);
        else if (typeof obj.content === 'string') parts.push(obj.content);
      }
    }
    return parts.join('\n');
  }
  if (content && typeof content === 'object') {
    const obj = content as Record<string, unknown>;
    if (typeof obj.text === 'string') return obj.text;
    if (obj.content !== undefined) return extractTextFromContent(obj.content);
  }
  return '';
}

function parseTimestampMs(val: unknown, fallbackMs: number): number {
  if (typeof val === 'number' && Number.isFinite(val)) {
    return val > 1e12 ? val : val * 1000;
  }
  if (typeof val === 'string' && val.trim()) {
    const parsed = Date.parse(val);
    if (Number.isFinite(parsed)) return parsed;
  }
  return fallbackMs;
}

function collectClaudeJsonlFiles(claudeRoot: string, cutoffMs: number): Array<{ path: string; mtimeMs: number }> {
  const projectsDir = path.join(claudeRoot, 'projects');
  const results: Array<{ path: string; mtimeMs: number }> = [];
  let rootStat: fs.Stats;
  try {
    rootStat = fs.lstatSync(projectsDir);
  } catch {
    return results;
  }
  if (rootStat.isSymbolicLink() || !rootStat.isDirectory()) return results;

  for (const projEntry of fs.readdirSync(projectsDir, { withFileTypes: true })) {
    if (projEntry.isSymbolicLink() || !projEntry.isDirectory()) continue;
    const projPath = path.join(projectsDir, projEntry.name);
    for (const fileEntry of fs.readdirSync(projPath, { withFileTypes: true })) {
      if (fileEntry.isSymbolicLink() || !fileEntry.isFile()) continue;
      if (!fileEntry.name.endsWith('.jsonl')) continue;
      const fullPath = path.join(projPath, fileEntry.name);
      try {
        const st = fs.lstatSync(fullPath);
        if (st.isSymbolicLink() || !st.isFile()) continue;
        if (st.size > MAX_FILE_BYTES || st.mtimeMs < cutoffMs) continue;
        results.push({ path: fullPath, mtimeMs: st.mtimeMs });
      } catch {
        // Ignore unreadable file
      }
    }
  }
  results.sort((a, b) => b.mtimeMs - a.mtimeMs);
  return results.slice(0, MAX_FILES);
}

function collectAntigravityTranscripts(
  agRoot: string,
  cutoffMs: number,
): Array<{ path: string; mtimeMs: number }> {
  const results: Array<{ path: string; mtimeMs: number }> = [];
  let rootStat: fs.Stats;
  try {
    rootStat = fs.lstatSync(agRoot);
  } catch {
    return results;
  }
  if (rootStat.isSymbolicLink() || !rootStat.isDirectory()) return results;

  const walk = (dir: string, depth: number) => {
    if (depth > 6 || results.length >= MAX_FILES * 2) return;
    let entries: fs.Dirent[];
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      if (entry.isSymbolicLink()) continue;
      const fullPath = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === 'node_modules' || entry.name === '.git') continue;
        walk(fullPath, depth + 1);
      } else if (
        entry.isFile() &&
        entry.name === 'transcript.jsonl' &&
        (dir.endsWith(`${path.sep}.system_generated${path.sep}logs`) ||
          dir.endsWith('/.system_generated/logs'))
      ) {
        try {
          const st = fs.lstatSync(fullPath);
          if (st.isSymbolicLink() || !st.isFile()) continue;
          if (st.size > MAX_FILE_BYTES || st.mtimeMs < cutoffMs) continue;
          results.push({ path: fullPath, mtimeMs: st.mtimeMs });
        } catch {
          // Ignore unreadable file
        }
      }
    }
  };

  walk(agRoot, 0);
  results.sort((a, b) => b.mtimeMs - a.mtimeMs);
  return results.slice(0, MAX_FILES);
}

function readPromptsFromJsonl(
  filePath: string,
  fallbackMtimeMs: number,
  cutoffMs: number,
): ExtractedPrompt[] {
  const out: ExtractedPrompt[] = [];
  let raw: string;
  try {
    raw = fs.readFileSync(filePath, 'utf8');
  } catch {
    return out;
  }
  for (const line of raw.split('\n')) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let obj: Record<string, unknown>;
    try {
      const parsed = JSON.parse(trimmed) as unknown;
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) continue;
      obj = parsed as Record<string, unknown>;
    } catch {
      continue;
    }
    if (obj.isMeta === true) continue;
    const msg =
      obj.message && typeof obj.message === 'object' && !Array.isArray(obj.message)
        ? (obj.message as Record<string, unknown>)
        : null;
    const isUser =
      obj.type === 'user' ||
      obj.role === 'user' ||
      obj.speaker === 'user' ||
      obj.author === 'user' ||
      msg?.role === 'user';
    if (!isUser) continue;

    const text =
      extractTextFromContent(msg?.content) ||
      extractTextFromContent(obj.content) ||
      extractTextFromContent(obj.prompt) ||
      extractTextFromContent(obj.text) ||
      extractTextFromContent(obj.parts);
    const cleaned = text.trim();
    if (!cleaned) continue;

    const ts = parseTimestampMs(obj.timestamp ?? obj.createdAt ?? obj.ts, fallbackMtimeMs);
    if (ts < cutoffMs) continue;
    out.push({ timestampMs: ts, text: cleaned });
  }
  return out;
}

function isoWeekKey(tsMs: number): string {
  const d = new Date(tsMs);
  const utc = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate()));
  const dayNum = utc.getUTCDay() || 7;
  utc.setUTCDate(utc.getUTCDate() + 4 - dayNum);
  const yearStart = new Date(Date.UTC(utc.getUTCFullYear(), 0, 1));
  const weekNo = Math.ceil(((utc.getTime() - yearStart.getTime()) / 86_400_000 + 1) / 7);
  return `${utc.getUTCFullYear()}-W${String(weekNo).padStart(2, '0')}`;
}

export function runContextSync(options: ContextSyncOptions = {}): ContextSyncResult {
  const source: ContextSyncSource = options.source ?? 'all';
  if (source !== 'claude' && source !== 'antigravity' && source !== 'all') {
    throw new Error(`Invalid context sync source '${String(source)}' (expected claude|antigravity|all)`);
  }
  const days = options.days ?? 30;
  if (!Number.isSafeInteger(days) || days < 1 || days > 365) {
    throw new Error(`Invalid --days value '${String(days)}' (expected integer in 1..365)`);
  }
  const apply = options.apply === true;
  const dryRun = options.dryRun !== undefined ? options.dryRun : !apply;
  const slug = validateSlug(options.slug ?? 'self');
  const env = options.env ?? process.env;
  const nowMs = options.nowMs ?? Date.now();
  const cutoffMs = nowMs - days * 86_400_000;

  const claudeDir = options.claudeDir ?? path.join(os.homedir(), '.claude');
  const antigravityDir = options.antigravityDir ?? path.join(os.homedir(), '.gemini');

  const files: Array<{ path: string; mtimeMs: number }> = [];
  if (source === 'claude' || source === 'all') {
    files.push(...collectClaudeJsonlFiles(claudeDir, cutoffMs));
  }
  if (source === 'antigravity' || source === 'all') {
    files.push(...collectAntigravityTranscripts(antigravityDir, cutoffMs));
  }

  files.sort((a, b) => b.mtimeMs - a.mtimeMs);
  const boundedFiles = files.slice(0, MAX_FILES);

  const extracted: ExtractedPrompt[] = [];
  for (const f of boundedFiles) {
    if (extracted.length >= MAX_PROMPTS) break;
    const prompts = readPromptsFromJsonl(f.path, f.mtimeMs, cutoffMs);
    for (const p of prompts) {
      extracted.push(p);
      if (extracted.length >= MAX_PROMPTS) break;
    }
  }

  const redactionCounts: RedactionCounts = {
    codeBlocks: 0,
    secrets: 0,
    emails: 0,
    filePaths: 0,
  };
  const domainScores = new Map<string, number>();
  const themeScores = new Map<string, number>();
  const weekCounts = new Map<string, number>();

  const countHits = (text: string, patterns: readonly RegExp[]): number => {
    let total = 0;
    for (const pat of patterns) {
      const m = text.match(new RegExp(pat.source, 'giu'));
      if (m) total += m.length;
    }
    return total;
  };

  for (const item of extracted) {
    const { cleaned, counts } = scrubSensitiveText(item.text);
    redactionCounts.codeBlocks += counts.codeBlocks;
    redactionCounts.secrets += counts.secrets;
    redactionCounts.emails += counts.emails;
    redactionCounts.filePaths += counts.filePaths;

    const wk = isoWeekKey(item.timestampMs);
    weekCounts.set(wk, (weekCounts.get(wk) ?? 0) + 1);

    for (const dom of DOMAIN_TAXONOMY) {
      const hits = countHits(cleaned, dom.keywords);
      if (hits > 0) {
        domainScores.set(dom.id, (domainScores.get(dom.id) ?? 0) + hits);
      }
    }
    for (const th of THEME_TAXONOMY) {
      if (th.keywords.some((re) => re.test(cleaned))) {
        themeScores.set(th.theme, (themeScores.get(th.theme) ?? 0) + 1);
      }
    }
  }

  let topDomain: DomainSpec | null = null;
  let topDomainHits = 0;
  for (const dom of DOMAIN_TAXONOMY) {
    const hits = domainScores.get(dom.id) ?? 0;
    if (hits > topDomainHits) {
      topDomainHits = hits;
      topDomain = dom;
    }
  }

  const primaryWorkDomain = topDomain?.id ?? 'general';
  const primaryWorkDomainLabelVi = topDomain?.labelVi ?? 'Đa lĩnh vực / Tổng quát';

  const recurringThemes: ContextThemeCount[] = THEME_TAXONOMY.map((th) => ({
    theme: th.theme,
    labelVi: th.labelVi,
    mentions: themeScores.get(th.theme) ?? 0,
  }))
    .filter((t) => t.mentions > 0)
    .sort((a, b) => b.mentions - a.mentions || a.theme.localeCompare(b.theme))
    .slice(0, 6);

  const activeProjectsOrGoals: string[] = [];
  if (topDomain) activeProjectsOrGoals.push(topDomain.goalLabel);
  for (const rt of recurringThemes.slice(0, 4)) {
    const spec = THEME_TAXONOMY.find((t) => t.theme === rt.theme);
    if (spec && !activeProjectsOrGoals.includes(spec.goalLabel)) {
      activeProjectsOrGoals.push(spec.goalLabel);
    }
  }

  const intensityPeriods: ContextIntensityPeriod[] = Array.from(weekCounts.entries())
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([weekIso, promptCount]) => ({
      weekIso,
      promptCount,
      intensity: promptCount >= 25 ? 'high' : promptCount >= 8 ? 'moderate' : 'low',
    }));

  const mdLines = [
    `# SOVANA Life & Work Context Summary (${days}d · ${source})`,
    `- **Primary Work Domain:** ${primaryWorkDomainLabelVi} (\`${primaryWorkDomain}\`)`,
    `- **Sessions Scanned:** ${boundedFiles.length} file(s), ${extracted.length} user prompt(s)`,
    `- **Recurring Themes:** ${recurringThemes.length > 0 ? recurringThemes.map((t) => `${t.labelVi} (${t.mentions})`).join(', ') : 'Chưa đủ tín hiệu'}`,
    `- **Active Focus Areas:** ${activeProjectsOrGoals.length > 0 ? activeProjectsOrGoals.join(' | ') : 'General exploration'}`,
    `- **Intensity Periods:** ${intensityPeriods.length > 0 ? intensityPeriods.map((p) => `${p.weekIso}: ${p.promptCount} (${p.intensity})`).join(', ') : 'None in window'}`,
    `- **Privacy Scrubbing:** redacted ${redactionCounts.codeBlocks} code spans, ${redactionCounts.secrets} secret-like tokens, ${redactionCounts.emails} emails, ${redactionCounts.filePaths} paths/URLs.`,
  ];

  const summary: LifeWorkContextSummary = {
    schemaVersion: '1.0.0',
    generatedAt: new Date(nowMs).toISOString(),
    source,
    windowDays: days,
    filesScanned: boundedFiles.length,
    promptsAnalyzed: extracted.length,
    primaryWorkDomain,
    primaryWorkDomainLabelVi,
    recurringThemes,
    activeProjectsOrGoals,
    intensityPeriods,
    redactionCounts,
    markdownSummary: mdLines.join('\n'),
  };

  if (apply && !dryRun) {
    if (!resolveDossierDir(env)) {
      throw new Error(
        'Refusing --apply: SOVANA_DOSSIER_DIR is not set. Configure SOVANA_DOSSIER_DIR or run with --dry-run.',
      );
    }
    const attached = attachLifeContextSummary(
      slug,
      summary as unknown as Record<string, unknown>,
      env,
    );
    return {
      dryRun: false,
      applied: true,
      writtenPath: attached.filePath,
      slug: attached.slug,
      summary,
    };
  }

  return {
    dryRun: true,
    applied: false,
    writtenPath: null,
    slug,
    summary,
  };
}

export function runContextSyncCli(
  argv: readonly string[],
  env: NodeJS.ProcessEnv = process.env,
): { exitCode: number; stdout: string; stderr: string } {
  try {
    let source: ContextSyncSource = 'all';
    let days = 30;
    let sawDryRun = false;
    let sawApply = false;
    let dryRun = true;
    let apply = false;
    let slug = 'self';
    let format: ContextSyncFormat = 'json';
    let claudeDir: string | undefined;
    let antigravityDir: string | undefined;

    for (let i = 0; i < argv.length; i++) {
      const arg = argv[i]!;
      if (arg === '--sync-context') continue;
      if (arg === '--dry-run') {
        sawDryRun = true;
        dryRun = true;
        apply = false;
      } else if (arg === '--apply') {
        sawApply = true;
        apply = true;
        dryRun = false;
      } else if (arg === '--source') {
        const val = argv[++i];
        if (val !== 'claude' && val !== 'antigravity' && val !== 'all') {
          throw new Error(`Invalid --source '${String(val)}' (expected claude|antigravity|all)`);
        }
        source = val;
      } else if (arg === '--days') {
        const rawDays = argv[++i];
        const parsed = Number(rawDays);
        if (!Number.isSafeInteger(parsed) || parsed < 1 || parsed > 365) {
          throw new Error(`Invalid --days '${String(rawDays)}' (expected integer 1..365)`);
        }
        days = parsed;
      } else if (arg === '--slug') {
        slug = validateSlug(argv[++i]);
      } else if (arg === '--format') {
        const fmt = argv[++i];
        if (fmt !== 'json' && fmt !== 'markdown') {
          throw new Error(`Invalid --format '${String(fmt)}' (expected json|markdown)`);
        }
        format = fmt;
      } else if (arg === '--claude-dir') {
        const val = argv[++i];
        if (!val || /[\x00-\x1f\x7f]/.test(val)) {
          throw new Error('Invalid or missing path after --claude-dir');
        }
        claudeDir = val;
      } else if (arg === '--antigravity-dir') {
        const val = argv[++i];
        if (!val || /[\x00-\x1f\x7f]/.test(val)) {
          throw new Error('Invalid or missing path after --antigravity-dir');
        }
        antigravityDir = val;
      } else {
        throw new Error(`Unknown --sync-context option: ${arg}`);
      }
    }

    if (sawDryRun && sawApply) {
      throw new Error('Cannot combine --dry-run and --apply');
    }

    const res = runContextSync({
      source,
      days,
      dryRun,
      apply,
      slug,
      format,
      claudeDir,
      antigravityDir,
      env,
    });

    if (format === 'markdown') {
      return {
        exitCode: 0,
        stdout: `${res.summary.markdownSummary}\n`,
        stderr: '',
      };
    }
    return {
      exitCode: 0,
      stdout: `${JSON.stringify(res, null, 2)}\n`,
      stderr: '',
    };
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return {
      exitCode: 1,
      stdout: '',
      stderr: `sovana-mcp --sync-context error: ${msg}\n`,
    };
  }
}
