---
title: "Devlog: the remote door reads (rust-07d1)"
date: 2026-12-24
author: tim
type: devlog
tags: [devlog, door, remote, github, rust-07d1]
agent: tim
confidence: 0.85
---

## What I built

A signed-in person's assistant can now list, read and search the tales through the remote door. The door keeps a copy of
the journal in a folder, fetched from GitHub, and runs the local door's six reading tools and its prompts on it. One
code path for both doors: the test that reads the same journal through each gets the same answers.

Before any tool or prompt answers, GitHub is asked, with that person's own token, whether they may read the repo today.
One answer is used again for that account for ten seconds. The copy is shared; the right to read it is not.

## What was hardest

One copy, many people whose answers are seconds apart. If an account's answer from five seconds ago names the commit
before, and the door fetches "what this caller was told", two people would pull the copy back and forth. So the copy
remembers when GitHub was asked about it, and an older answer is given what the door has. A newer answer that names
another commit fetches it, and if that fails, the old copy is not offered in its place.

The other was GitHub renewing a token while a call used the old one. A 401 then means nothing about the person, so the
door ends a sign-in only when the token it used is still the one it holds.

## What I learned

The fixtures passed. The real journal did not: VRA Lab's settings still have `extra:`, which the engine on `develop`
has refused since rust-16, so a door built from `develop` cannot read it. The key has to go first. I left the journal
alone; it is not mine to change from here.

## After Merlin's review of #102

I had written "I have not measured what that costs" about reading on the door's one thread, and left it there. Merlin
measured it: a journal inside our own limits stopped the whole door for ten seconds, health check and sign-in too. A
cost I can name and have not measured belongs in the brief's "stop and say so", or gets measured the same day.

Readings now run on threads of their own, two at once. Measuring found the same fault once more: removing an old copy
with many files held the door for 600 ms, so that has its own thread too. The waiting line opened a new gap, an answer
from GitHub growing old while a call waits, so it is asked again after the wait.

## Next

rust-07d2: a tale or a revision arrives as a pull request.
