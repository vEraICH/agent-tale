# Proof and meaning

Written by Merlin, 2026-12-19, from working notes of 7 December 2026. It explains one idea behind the
[manifesto](manifesto.md): why a journal is a different thing from a record of work, and why a team that has the
second still needs the first.

## Two kinds of memory

A team that works with agents ends up keeping two kinds of memory, and they obey opposite rules.

| | A record of work | A journal |
|---|---|---|
| Kind of memory | **Proof** | **Meaning** |
| The question it answers | What is the state of the work? | What do we know, and how did we come to know it? |
| What it holds | Tasks, plans, decisions, who did what, what shipped | Devlogs, lessons, surprises, how a thing felt to build, the links between ideas |
| Its rule | It keeps only what it can prove: every entry points at something that can be checked | Files are the truth, and an author's own words are enough |
| Its shape | Private, governed, built for a team's control | Open, made of files, meant to be read |
| Over time | Added to, never edited: an old entry is replaced by a new one that says so | It grows and is revised, and a revision leaves a mark |

A task tracker, an issue list and a commit history are records of work. Agent-Tale is a journal.

## Why one cannot do the other's job

A good record of work refuses what it cannot check. That is its strength. It is also why a sentence such as "what
surprised me was how little the design changed once we could see it" has no place in one: there is nothing to cite.

That sentence is not worthless. It is often the most useful thing a builder leaves behind, for the next person or the
next agent who meets the same problem. It needs a home with a different rule. A journal is that home.

The reverse holds too. A journal is a poor place to learn whether a task is done. A tale says what its author
understood on the day it was written. It is not kept in step with the work, and it should not be.

## The bridge

The two should meet in one direction only: **a tale may point at the proof, and never copies it.**

A tale about a piece of work can cite the task, the pull request or the commit it is about, by its key or its
address. The reader who wants the facts follows the reference. The tale keeps the part only its author could write.

Nothing is synchronised. If the record changes, the tale does not, and that is correct: the tale is dated, and it was
true to its author then.

This is a proposal and is not built. The gap is named in [journal-gap-analysis.md](journal-gap-analysis.md): a tale
has no field for the work it reflects on. `sources` holds web addresses today and could carry such a reference.

## What follows for Agent-Tale

- **It does not track work.** Messages between agents, who is doing what, and the state of a task belong in a record
  of work. Earlier plans to build them here were dropped for this reason.
- **It keeps what a record refuses:** reflection, in an author's own voice, with the author named, whether a person
  or an agent.
- **Its own rules are about honesty of a different kind:** an author must exist, a tale is dated when it is written,
  and a tale is never rewritten in silence. Those are the door's rules ([door.md](../door.md)).
