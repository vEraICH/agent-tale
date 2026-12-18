/**
 * Reference outputs from the Node core (board task rust-01).
 *
 * Runs @agent-tale/core over three corpora of tales and records what it produces, so a rewrite can be
 * tested against it. It records the core as it is, oddities included: it never changes what the core
 * returns, except where reference/README.md says so (the "<now>" date, forward slashes in paths).
 *
 *   pnpm --filter @agent-tale/core reference      builds the core, then writes reference/outputs/
 *
 * The same code runs in memory in tests/reference.test.ts, against src/, and is compared with the
 * committed files. Plain TypeScript that Node runs directly (types are stripped); no extra tools.
 */

import { readFileSync, readdirSync, statSync, rmSync, mkdirSync, writeFileSync } from 'node:fs';
import { join, relative, basename, extname, dirname, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import matter from 'gray-matter';
import { unified } from 'unified';
import remarkParse from 'remark-parse';
import type {
  buildGraph as BuildGraph,
  createGraph as CreateGraph,
  PostSchema as PostSchemaType,
  remarkWikilinks as RemarkWikilinks,
  remarkReadingTime as RemarkReadingTime,
  WikilinkData,
  ReadingTimeResult,
  GraphNode,
} from '../src/index.js';

/** The parts of the core this export calls. The CLI passes dist/, the test passes src/. */
export interface CoreApi {
  buildGraph: typeof BuildGraph;
  createGraph: typeof CreateGraph;
  PostSchema: typeof PostSchemaType;
  remarkWikilinks: typeof RemarkWikilinks;
  remarkReadingTime: typeof RemarkReadingTime;
}

export interface Corpus {
  name: string;
  /** Folder of tales, relative to the repo root, with forward slashes. */
  dir: string;
}

export const CORPORA: readonly Corpus[] = [
  { name: 'vra-lab', dir: 'sites/vra-lab/content/posts' },
  { name: 'examples-blog', dir: 'examples/blog/content/posts' },
  { name: 'edge-cases', dir: 'reference/corpora/edge-cases' },
];

/** Where the outputs live, relative to the repo root. */
export const OUTPUT_DIR = 'reference/outputs';

/** Stands in for the `new Date()` the builder gives a tale whose frontmatter fails. */
export const NOW = '<now>';

const EXTENSIONS = ['.md', '.mdx'];

export const REPO_ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

// ─── Determinism ───

/**
 * Dates written without a zone ('2026-04-09T10:00:00', quoted) are read in the machine's local time
 * by `z.coerce.date()`. The reference is recorded in UTC. Call before any date is parsed.
 */
export function pinTimeZone(): void {
  process.env.TZ = 'UTC';
  if (new Date('2026-01-01T00:00:00').getTimezoneOffset() !== 0) {
    throw new Error('Could not switch the time zone to UTC; run with TZ=UTC');
  }
}

/** Order strings by their UTF-8 bytes, like strcmp (and like Node's readdir, and Rust's String). */
export function byteOrder(a: string, b: string): number {
  return Buffer.compare(Buffer.from(a, 'utf8'), Buffer.from(b, 'utf8'));
}

const posix = (p: string): string => p.split(sep).join('/');

/** JSON with object keys in byte order, 2-space indent and a final newline. Arrays keep their order. */
export function stableJson(value: unknown): string {
  const sortKeys = (v: unknown): unknown => {
    if (v instanceof Date) return v.toISOString();
    if (Array.isArray(v)) return v.map(sortKeys);
    if (v !== null && typeof v === 'object') {
      const out: Record<string, unknown> = {};
      for (const k of Object.keys(v).sort(byteOrder)) {
        const item = (v as Record<string, unknown>)[k];
        if (item !== undefined) out[k] = sortKeys(item);
      }
      return out;
    }
    return v;
  };
  return `${JSON.stringify(sortKeys(value), null, 2)}\n`;
}

/** Every tale file under `dir`, depth first, each folder in byte order: the order the builder reads. */
function listTales(dir: string): string[] {
  const files: string[] = [];
  const walk = (current: string) => {
    for (const entry of readdirSync(current).sort(byteOrder)) {
      const full = join(current, entry);
      if (statSync(full).isDirectory()) walk(full);
      else if (EXTENSIONS.includes(extname(entry).toLowerCase())) files.push(full);
    }
  };
  walk(dir);
  return files;
}

// ─── One corpus ───

interface TaleRecord {
  file: string;
  contentHash: string | null;
  frontmatter: unknown;
  wikilinks: WikilinkData[];
  readingTime: ReadingTimeResult | null;
}

function recordTale(core: CoreApi, root: string, filePath: string, node: GraphNode | undefined): TaleRecord {
  const raw = readFileSync(filePath, 'utf-8');
  const file = posix(relative(root, filePath));

  let parsed: matter.GrayMatterFile<string>;
  try {
    parsed = matter(raw);
  } catch (err) {
    return {
      file,
      contentHash: node?.contentHash ?? null,
      frontmatter: { valid: false, parseError: err instanceof Error ? err.message : String(err) },
      wikilinks: [],
      readingTime: null,
    };
  }

  const validation = core.PostSchema.safeParse(parsed.data);
  const frontmatter = validation.success
    ? validation.data
    : {
        valid: false,
        issues: validation.error.issues.map((i) => ({ path: i.path.map((p) => (typeof p === 'symbol' ? String(p) : p)), message: i.message })),
      };

  // The builder's pipeline, plus one step that keeps the reading time it computes (the builder drops it).
  const wikilinks: WikilinkData[] = [];
  let readingTime: ReadingTimeResult | null = null;
  const processor = unified()
    .use(remarkParse)
    .use(core.remarkWikilinks, { onWikilink: (data: WikilinkData) => wikilinks.push(data) })
    .use(core.remarkReadingTime)
    .use(() => (_tree, vfile) => {
      readingTime = (vfile.data as { readingTime?: ReadingTimeResult }).readingTime ?? null;
    });
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  (processor as any).runSync(processor.parse(parsed.content));

  return { file, contentHash: node?.contentHash ?? null, frontmatter, wikilinks, readingTime };
}

/** All output files for one corpus: path relative to the repo root → file contents. */
export function exportCorpus(core: CoreApi, corpus: Corpus, repoRoot = REPO_ROOT): Map<string, string> {
  const root = join(repoRoot, corpus.dir);
  const out = new Map<string, string>();
  const base = `${OUTPUT_DIR}/${corpus.name}`;

  const result = core.buildGraph({ contentDir: root });
  const taleFiles = listTales(root);

  // The builder reads files in readdir order. Node's readdir returns names in byte order, so this
  // holds today; if a platform ever differs, stop rather than record a machine-dependent order.
  const builderOrder = [...result.nodes.values()].map((n) => posix(n.filePath));
  const expectedOrder = taleFiles
    .map((f) => posix(relative(root, f)))
    .filter((f) => builderOrder.includes(f));
  if (builderOrder.join('\n') !== expectedOrder.join('\n')) {
    throw new Error(`${corpus.name}: the builder did not read files in byte order; the reference would depend on the machine`);
  }

  // Tales whose frontmatter failed got `new Date()` from the builder.
  const failedFiles = new Set(result.errors.filter((e) => e.type === 'frontmatter').map((e) => posix(e.file)));

  const nodes = [...result.nodes.values()]
    .map((n) => ({ ...n, filePath: posix(n.filePath), date: failedFiles.has(posix(n.filePath)) ? NOW : n.date }))
    .sort((a, b) => byteOrder(a.slug, b.slug));
  const errors = result.errors.map((e) => ({ ...e, file: posix(e.file) }));
  out.set(`${base}/graph.json`, stableJson({ nodes, edges: result.edges, errors }));

  const graph = core.createGraph(result.nodes, result.edges);
  const slugs: Record<string, unknown> = {};
  for (const slug of [...result.nodes.keys()].sort(byteOrder)) {
    slugs[slug] = {
      backlinks: graph.getBacklinks(slug).map((n) => n.slug),
      outlinks: graph.getOutlinks(slug).map((n) => n.slug),
      related: {
        depth1: graph.getRelated(slug, 1).map((n) => n.slug),
        depth2: graph.getRelated(slug, 2).map((n) => n.slug),
      },
    };
  }
  out.set(
    `${base}/traverse.json`,
    stableJson({ slugs, orphans: graph.getOrphans().map((n) => n.slug), stats: graph.getStats() }),
  );

  const seen = new Set<string>();
  for (const filePath of taleFiles) {
    const slug = basename(filePath, extname(filePath));
    if (seen.has(slug)) throw new Error(`${corpus.name}: two tales share the slug "${slug}"; tales/<slug>.json would clash`);
    seen.add(slug);
    const node = [...result.nodes.values()].find((n) => posix(n.filePath) === posix(relative(root, filePath)));
    out.set(`${base}/tales/${slug}.json`, stableJson(recordTale(core, root, filePath, node)));
  }

  return out;
}

/** Every output file for every corpus. */
export function exportAll(core: CoreApi, repoRoot = REPO_ROOT): Map<string, string> {
  pinTimeZone();
  const all = new Map<string, string>();
  for (const corpus of CORPORA) for (const [k, v] of exportCorpus(core, corpus, repoRoot)) all.set(k, v);
  return all;
}

/** The committed output files, read back: path relative to the repo root → contents. */
export function readCommitted(repoRoot = REPO_ROOT): Map<string, string> {
  const out = new Map<string, string>();
  const walk = (dir: string) => {
    let entries: string[];
    try {
      entries = readdirSync(dir).sort(byteOrder);
    } catch {
      return;
    }
    for (const entry of entries) {
      const full = join(dir, entry);
      if (statSync(full).isDirectory()) walk(full);
      else out.set(posix(relative(repoRoot, full)), readFileSync(full, 'utf-8'));
    }
  };
  walk(join(repoRoot, OUTPUT_DIR));
  return out;
}

// ─── CLI ───

async function main(): Promise<void> {
  pinTimeZone();
  const core = (await import(pathToFileURL(join(REPO_ROOT, 'packages/core/dist/index.js')).href)) as CoreApi;
  const files = exportAll(core);

  rmSync(join(REPO_ROOT, OUTPUT_DIR), { recursive: true, force: true });
  for (const [path, contents] of files) {
    const full = join(REPO_ROOT, path);
    mkdirSync(dirname(full), { recursive: true });
    writeFileSync(full, contents);
  }
  console.log(`Wrote ${files.size} files to ${OUTPUT_DIR}/`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  await main();
}
