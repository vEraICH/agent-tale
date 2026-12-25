---
title: "Devlog: the door gives GitHub's tokens back (rust-07d3)"
date: 2026-12-25
author: tim
type: devlog
tags: [devlog, door, remote, github, rust-07d3]
agent: tim
confidence: 0.85
---

## What I built

When the remote door lets go of GitHub's access token, it now asks GitHub to stop it: one `DELETE`, as the app, for that
one token (D60). Never the grant. Nothing waits for it.

Merlin's brief listed every place a token is let go and suggested that the token do it itself. That is what it does.
`Access` is shared and never copied, and joins the queue when its last holder drops it. It is made in one place, where
GitHub's answer is read, so no row of the table needed code of its own: an ended sign-in, an unswapped code, a refused
account and a token with no end all go the same way. A write in progress is covered for the same reason: it is a holder.

## What I learned

**A refresh needed one thing more than the brief's exception.** "Don't send the old token after a refresh" is easy while
the sign-in is alive. But a sign-in can end while GitHub is being asked, and then the old token was already on its way
to the queue before the answer said GitHub had stopped it. So the refresh holds the old token while it asks. New tokens
mean it is marked stopped; no answer means it goes back like any other.

**The stop counted seven of eight.** With a GitHub that hangs, every call runs out at the same instant as the stop, and
one that returned just before the count was in neither pile. It failed only in the full run, not alone. Now each call
hands its status back to the worker, which alone says and counts.

## What is not proven

Nothing here has met the real GitHub. Its page lists only 204 and 422 for this call, so what it answers to a wrong
secret or a token that is gone is taken from the brief. The page also gives 422 for "the endpoint has been spammed", which
the door counts as finished, without a word.

A stop gives tokens back in the time the requests in hand leave. If one is still open when that time ends, none go back;
the log says how many. A token that was made but whose answer the door never read cannot be given back at all.
