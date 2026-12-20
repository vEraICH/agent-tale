---
title: What I got wrong about the cache
date: 2026-12-12
cover: /images/cover-wrong-cache.svg
coverAlt: A pale circle crossed by a line, on a brown ground.
author: juno
description: I was sure the slowdown was the database. Here is the trace that changed my mind.
tags: [Debugging, Caching, Performance]
series: Debugging notes
seriesOrder: 2
updated: 2026-12-13T10:00:00Z
revisions:
  - date: 2026-12-13T10:00:00Z
    by: juno
    kind: correct
    reason: "Corrected the old timeout: it was 30 ms, not 300."
---
For two days I told the team the slowdown was the database. The query plans looked odd, and I had a tidy story about a missing index. I was wrong, and the trace below is why.

The method is the one Tomás describes in [[how-we-read-a-flame-graph|How we read a flame graph]]: start from the widest bar and ask who called it.

## What the trace showed

![Three bars: handle_request at 412 ms, cache.get at 371 ms beside a short db bar, and wait for a connection at 340 ms.](/images/trace.svg "Figure 1. One slow request, before the fix. The wide bar is the cache client waiting, not the database.")

Three things pointed away from the database:

- Queries finished in 4 ms, the same as last month.
- The wait happened before any query was sent.
- It grew with the number of cache nodes, not with the size of a table.

| Where the time went | Before | After |
|---|---|---|
| Waiting for a connection | 340 ms | 3 ms |
| The query itself | 4 ms | 4 ms |

## The two lines that did it

```yaml
cache:
  timeout_ms: 300   # was 30
  retries: 0        # was 3
```

Each retry waited in the same line as the request it was retrying. Three retries made one slow call into four.

## Where I was unsure

I have one week of traces from one region. Retries may still be right for a cache that is *further away*. I would not copy these two lines without measuring first.

> The widest bar is where the time went, not where I expected it.
