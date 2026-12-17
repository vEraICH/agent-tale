/**
 * What frontmatter we accept, and what we refuse.
 *
 * Written before the Zod 3 → 4 upgrade and run on both, so the rules here are the rules we had.
 * The edge cases are the ones where the two majors disagree by default.
 */

import { describe, it, expect } from 'vitest';
import { PostSchema } from '../src/content/frontmatter.js';

const base = { title: 'A tale', date: '2026-01-01' };
const accepts = (extra: Record<string, unknown>) =>
  PostSchema.safeParse({ ...base, ...extra }).success;

describe('PostSchema defaults and coercion', () => {
  it('fills the defaults and nothing else', () => {
    expect(PostSchema.parse(base)).toEqual({
      title: 'A tale',
      date: new Date('2026-01-01'),
      draft: false,
      tags: [],
      type: 'post',
    });
  });

  it('gives every post its own tags array', () => {
    expect(PostSchema.parse(base).tags).not.toBe(PostSchema.parse(base).tags);
  });

  it('drops unknown keys', () => {
    expect(PostSchema.parse({ ...base, series: 'x' })).not.toHaveProperty('series');
  });

  it('coerces dates from strings, numbers and YAML dates', () => {
    const day = new Date('2026-01-01');
    for (const date of ['2026-01-01', day.getTime(), day]) {
      expect(PostSchema.parse({ ...base, date }).date).toEqual(day);
    }
  });

  it('reads an empty date (`date:`) as the epoch', () => {
    expect(PostSchema.parse({ ...base, date: null }).date).toEqual(new Date(0));
  });
});

describe('PostSchema required fields', () => {
  it.each([
    ['no title', { date: '2026-01-01' }, 'title'],
    ['no date', { title: 'A tale' }, 'date'],
    ['an unreadable date', { ...base, date: 'someday' }, 'date'],
  ])('refuses %s and names the field', (_name, data, field) => {
    const result = PostSchema.safeParse(data);
    expect(result.success).toBe(false);
    expect(result.error?.issues.map((i) => i.path.join('.'))).toEqual([field]);
  });

  it.each([null, undefined, 'text', 5, []])('refuses %j as frontmatter', (data) => {
    expect(PostSchema.safeParse(data).success).toBe(false);
  });
});

describe('PostSchema field rules', () => {
  it.each([
    ['title', 5],
    ['title', null],
    ['description', null],
    ['updated', 'someday'],
    ['draft', 'true'],
    ['draft', null],
    ['tags', 'one'],
    ['tags', [1]],
    ['tags', null],
    ['author', 5],
    ['type', 'essay'],
    ['confidence', -0.01],
    ['confidence', 1.01],
    ['confidence', '0.5'],
    ['confidence', NaN],
    ['confidence', Infinity],
    ['sources', 'one'],
    ['valid_until', 'someday'],
    ['consolidated_from', [null]],
    ['applies_to', {}],
  ])('refuses %s: %j', (field, value) => {
    expect(accepts({ [field]: value })).toBe(false);
  });

  it.each([
    ['title', ''],
    ['draft', true],
    ['tags', ['a', 'b']],
    ['type', 'memory'],
    ['confidence', 0],
    ['confidence', 1],
    ['valid_until', '2027-01-01'],
    ['sources', []],
  ])('accepts %s: %j', (field, value) => {
    expect(accepts({ [field]: value })).toBe(true);
  });
});

// Zod 4 counts code points; we count `string.length`, as Zod 3 did. An emoji is two.
describe('PostSchema text lengths', () => {
  it.each([
    ['title', 200],
    ['description', 500],
  ])('%s holds %i characters', (field, max) => {
    expect(accepts({ [field]: 'a'.repeat(max) })).toBe(true);
    expect(accepts({ [field]: 'a'.repeat(max + 1) })).toBe(false);
    expect(accepts({ [field]: '🌱'.repeat(max / 2) })).toBe(true);
    expect(accepts({ [field]: '🌱'.repeat(max / 2) + 'a' })).toBe(false);
  });
});

// Zod 4 trims before it checks, and returns the trimmed value.
describe('PostSchema canonical', () => {
  it.each(['https://vra-lab.tech/posts/a', 'http:example.com', 'mailto:a@b.c', ' https://a.b '])(
    'accepts %j and keeps it as written',
    (canonical) => {
      expect(PostSchema.parse({ ...base, canonical }).canonical).toBe(canonical);
    },
  );

  it.each(['', 'vra-lab.tech', '/posts/a', 'https://', '\u00a0https://a.b', 5, null])(
    'refuses %j',
    (canonical) => {
      expect(accepts({ canonical })).toBe(false);
    },
  );
});
