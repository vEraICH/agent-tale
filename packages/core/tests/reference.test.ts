/**
 * The committed reference outputs (reference/outputs/) must match what the core produces now.
 * If the core or a tale changes, this fails until the references are regenerated:
 *
 *   pnpm --filter @agent-tale/core reference
 *
 * See reference/README.md.
 */
import { describe, it, expect } from 'vitest';
import * as core from '../src/index.js';
import { exportAll, readCommitted, stableJson, byteOrder } from '../scripts/export-reference.ts';

describe('reference outputs', () => {
  const generated = exportAll(core);
  const committed = readCommitted();

  it('has the same files as the export', () => {
    expect([...committed.keys()].sort(byteOrder)).toEqual([...generated.keys()].sort(byteOrder));
  });

  it('matches the export, file by file', () => {
    const differ = [...generated.keys()].filter((path) => committed.get(path) !== generated.get(path));
    expect(differ, 'regenerate with: pnpm --filter @agent-tale/core reference').toEqual([]);
  });

  it('writes stable JSON: keys in byte order, dates as ISO strings, a final newline', () => {
    expect(stableJson({ b: 1, a: [new Date(0), { d: undefined, c: 'x' }] })).toBe(
      '{\n  "a": [\n    "1970-01-01T00:00:00.000Z",\n    {\n      "c": "x"\n    }\n  ],\n  "b": 1\n}\n',
    );
  });
});
