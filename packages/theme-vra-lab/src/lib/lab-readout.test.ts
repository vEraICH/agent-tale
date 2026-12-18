// Run with Node's own test runner (Node 24 strips the types): pnpm --filter @agent-tale/theme-vra-lab test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { computeLabReadout, formatReadoutDate, displayBuildNumber } from './lab-readout.ts';

const nodes = [
  { slug: 'a', date: '2026-04-01T00:00:00.000Z' },
  { slug: 'b', date: '2026-04-09T00:00:00.000Z' },
  { slug: 'c', date: '2026-03-15T00:00:00.000Z' },
  { slug: 'undated', date: null },
];

test('counts dated tales only', () => {
  assert.equal(computeLabReadout(nodes, []).tales, 3);
});

test('counts a pair of linked tales once, whichever way the links point', () => {
  const edges = [
    { source: 'a', target: 'b', linkType: 'wikilink' },
    { source: 'b', target: 'a', linkType: 'wikilink' },
    { source: 'a', target: 'b', linkType: 'markdown' },
    { source: 'b', target: 'c', linkType: 'markdown' },
  ];
  assert.equal(computeLabReadout(nodes, edges).links, 2);
});

test('leaves out tag edges, mentions, self-links and links to non-tales', () => {
  const edges = [
    { source: 'a', target: 'c', linkType: 'tag' },
    { source: 'a', target: 'c', linkType: 'unlinked_mention' },
    { source: 'a', target: 'a', linkType: 'wikilink' },
    { source: 'a', target: 'missing', linkType: 'wikilink' },
    { source: 'a', target: 'undated', linkType: 'wikilink' },
  ];
  assert.equal(computeLabReadout(nodes, edges).links, 0);
});

test('last tale is the newest date', () => {
  assert.equal(computeLabReadout(nodes, []).lastTale, '2026-04-09T00:00:00.000Z');
  assert.equal(computeLabReadout([], []).lastTale, null);
});

test('formats dates as "9 Apr 2026", in UTC', () => {
  assert.equal(formatReadoutDate('2026-04-09T00:00:00.000Z'), '9 Apr 2026');
  assert.equal(formatReadoutDate('2026-09-30T23:30:00.000Z'), '30 Sep 2026');
});

test('shows the build number without its leading v', () => {
  assert.equal(displayBuildNumber('v20260409.2'), '20260409.2');
  assert.equal(displayBuildNumber('20261217.1'), '20261217.1');
});
