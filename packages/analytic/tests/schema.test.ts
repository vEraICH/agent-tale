import { describe, it, expect } from 'vitest';
import { AnalyticEventSchema } from '../src/schema.js';

describe('AnalyticEventSchema', () => {
  it('parses a valid post.read event', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: '2026-04-09T12:00:00.000Z',
      event_type: 'post.read',
      species: 'human',
      session_id: 'abc123',
      content_node: 'my-post',
      metadata: {},
    });
    expect(result.success).toBe(true);
  });

  it('parses a wikilink.followed event with optional fields', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: '2026-04-09T12:00:00.000Z',
      event_type: 'wikilink.followed',
      species: 'agent',
      session_id: 'session-42',
      content_node: 'target-post',
      source_node: 'source-post',
      edge_id: 'source-post->target-post',
      metadata: { tool: 'read_post' },
    });
    expect(result.success).toBe(true);
  });

  it('defaults metadata to empty object when omitted', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: '2026-04-09T12:00:00.000Z',
      event_type: 'crawler.visit',
      species: 'crawler',
      session_id: 'gptbot-1',
      content_node: 'some-post',
    });
    expect(result.success).toBe(true);
    if (result.success) {
      expect(result.data.metadata).toEqual({});
    }
  });

  it('rejects an unknown event_type', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: '2026-04-09T12:00:00.000Z',
      event_type: 'unknown.event',
      species: 'human',
      session_id: 'abc',
      content_node: 'post',
    });
    expect(result.success).toBe(false);
  });

  it('rejects an invalid timestamp', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: 'not-a-date',
      event_type: 'post.read',
      species: 'human',
      session_id: 'abc',
      content_node: 'post',
    });
    expect(result.success).toBe(false);
  });

  it('rejects missing content_node', () => {
    const result = AnalyticEventSchema.safeParse({
      timestamp: '2026-04-09T12:00:00.000Z',
      event_type: 'post.read',
      species: 'human',
      session_id: 'abc',
    });
    expect(result.success).toBe(false);
  });

  // The same answers on Zod 3 and Zod 4.
  const event = {
    timestamp: '2026-04-09T12:00:00.000Z',
    event_type: 'post.read',
    species: 'human',
    session_id: 'abc',
    content_node: 'post',
  };

  it.each(['2026-04-09T12:00:00Z', '2026-04-09T12:00:00.123456Z', '2026-04-09T12:00Z'])(
    'accepts timestamp %s and keeps it as written',
    (timestamp) => {
      expect(AnalyticEventSchema.parse({ ...event, timestamp }).timestamp).toBe(timestamp);
    },
  );

  it.each([
    ['timestamp', '2026-04-09'],
    ['timestamp', '2026-04-09T12:00:00'],
    ['timestamp', '2026-04-09T12:00:00+07:00'],
    ['timestamp', '2026-02-30T12:00:00Z'],
    ['timestamp', 1775736000000],
    ['species', 'robot'],
    ['session_id', ''],
    ['content_node', ''],
    ['source_node', null],
    ['metadata', null],
    ['metadata', []],
    ['metadata', 'text'],
  ])('rejects %s: %j', (field, value) => {
    expect(AnalyticEventSchema.safeParse({ ...event, [field]: value }).success).toBe(false);
  });

  it('keeps any metadata values', () => {
    const metadata = { tool: 'read_post', depth: 2, nested: { a: [1, null] } };
    expect(AnalyticEventSchema.parse({ ...event, metadata }).metadata).toEqual(metadata);
  });
});
