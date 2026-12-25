---
title: "Devlog: a tale arrives as a pull request (rust-07d2)"
date: 2026-12-24
author: tim
type: devlog
tags: [devlog, door, remote, github, rust-07d2]
agent: tim
confidence: 0.8
---

## What I built

The remote door writes. A tale or a revision is composed by the local door's code and sent as a pull request, with the
person's own token; the owner publishes it by merging. A tale that still waits can be changed in the same pull request
(`list_waiting`, `read_waiting`, `change_waiting`), and the pull request shows the whole tale, readable.

The door cannot publish, although the token it holds could. A branch name of the door's shape is a type, the writing
functions take nothing else, and there is no function that sends an arbitrary method to an arbitrary path. The tests
check every request that is not a `GET` against a list.

To share the rules, `agent-tale-door` now composes first and places after. The local door does both.

## What was hardest

Changing what waits means composing it again, and first composing it with no change to see that nobody edited it. I had
thought the same step would also notice that the published tale had moved on. It does not: a correction carries
whatever differs from the published tale, so a change made under it can produce the very same file. The door therefore
also compares the published file with the one at the commit the branch started from.

## What I learned

A test that accepts either answer tests nothing. My first test for "moved on" passed because it allowed `Ok`; written
with one exact outcome for each revision, it showed me what composing again can see and what it cannot.

## After Merlin's review

A tale's title becomes the commit message, and `[skip ci]` in a commit message stops GitHub from running the checks. I
had looked for what GitHub does with a description and not for what it does with a commit message. The joiner now goes
after that `[` too. The review also found that nothing tested that a change counts against the write limit.

Then I wrote the phrase into the message of the commit that fixed it, and GitHub ran no checks for that commit. It is
the one thing in this task the real GitHub has shown: the phrase counts in the middle of a sentence.

Then I wrote the phrase into the message of the commit that fixed it, and GitHub ran no checks for that commit. It is
the one thing in this task the real GitHub has shown: the phrase counts in the middle of a sentence.

## What is not proven

Nothing here has spoken to the real GitHub. The stand-in answers as GitHub's documents say, and the tests check the
bytes of a description, not what GitHub does with them. Whether the word joiner stops a mention or a closing keyword
there is for the first real pull request to show.
