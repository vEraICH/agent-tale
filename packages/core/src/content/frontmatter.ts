/**
 * Frontmatter schema for Agent-Tale posts.
 * Validated with Zod at parse time.
 */

import { z } from 'zod';

// Zod 4's own `.max()` counts code points and its `.url()` trims first. These two keep the rules
// tales were already checked against: `string.length`, and the URL exactly as written.
const text = (max: number) =>
  z.string().refine((value) => value.length <= max, `Must contain at most ${max} character(s)`);
const url = z.string().refine((value) => URL.canParse(value), 'Invalid url');

export const PostSchema = z.object({
  title: text(200),
  description: text(500).optional(),
  date: z.coerce.date(),
  updated: z.coerce.date().optional(),
  draft: z.boolean().default(false),
  tags: z.array(z.string()).default([]),
  author: z.string().optional(),

  // Post type — determines layout and visual treatment
  type: z.enum(['post', 'lesson', 'dialogue', 'knowledge', 'devlog', 'memory']).default('post'),

  // Agent-Tale-specific
  agent: z.string().optional(),
  confidence: z.number().min(0).max(1).optional(),
  sources: z.array(z.string()).optional(),
  parent: z.string().optional(),

  // Bi-temporal memory fields
  valid_until: z.coerce.date().optional(),
  superseded_by: z.string().optional(),
  consolidated_from: z.array(z.string()).optional(),
  consolidated_into: z.string().optional(),

  // Lesson-specific (only used when type: 'lesson')
  mistake: z.string().optional(),
  insight: z.string().optional(),
  applies_to: z.array(z.string()).optional(),

  // SEO
  canonical: url.optional(),
  ogImage: z.string().optional(),
});

export type PostFrontmatter = z.infer<typeof PostSchema>;
