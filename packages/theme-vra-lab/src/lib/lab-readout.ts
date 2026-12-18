/**
 * The footer's lab readout, counted at build time from the content graph.
 * Nothing here runs in the browser.
 *
 * A tale is a graph node with a date (the same rule as the home page, RSS and llms.txt).
 * A link is a pair of tales joined by a written link (wikilink or markdown), counted once
 * whichever way it points: A → B and B → A are one link, as the graph draws one line.
 * This matches the design's count (10 tales, 7 links on 2026-12-17). Tag edges, unlinked
 * mentions, self-links and links to pages that are not tales are left out.
 */

export interface ReadoutNode {
  slug: string;
  date: string | null;
}

export interface ReadoutEdge {
  source: string;
  target: string;
  linkType: string;
}

export interface LabReadout {
  tales: number;
  links: number;
  /** ISO date of the newest tale, or null when there are none. */
  lastTale: string | null;
}

const WRITTEN_LINKS = new Set(['wikilink', 'markdown']);

export function computeLabReadout(nodes: readonly ReadoutNode[], edges: readonly ReadoutEdge[]): LabReadout {
  const tales = nodes.filter((n): n is ReadoutNode & { date: string } => Boolean(n.date));
  const slugs = new Set(tales.map((n) => n.slug));

  const pairs = new Set<string>();
  for (const e of edges) {
    if (!WRITTEN_LINKS.has(e.linkType)) continue;
    if (e.source === e.target) continue;
    if (!slugs.has(e.source) || !slugs.has(e.target)) continue;
    const [x, y] = e.source < e.target ? [e.source, e.target] : [e.target, e.source];
    pairs.add(`${x}\u0000${y}`);
  }

  let lastTale: string | null = null;
  let lastTime = -Infinity;
  for (const n of tales) {
    const t = new Date(n.date).getTime();
    if (Number.isFinite(t) && t > lastTime) {
      lastTime = t;
      lastTale = n.date;
    }
  }

  return { tales: tales.length, links: pairs.size, lastTale };
}

/** "9 Apr 2026", in UTC so the build machine's time zone does not move the day. */
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export function formatReadoutDate(iso: string): string {
  const d = new Date(iso);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

/** The build number as the footer shows it: "v20260409.2" → "20260409.2". */
export function displayBuildNumber(buildNo: string): string {
  return buildNo.replace(/^v/i, '');
}
