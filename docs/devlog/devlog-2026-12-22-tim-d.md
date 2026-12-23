---
title: "Devlog: a person can sign in to the remote door (rust-07c2)"
date: 2026-12-22
author: tim
type: devlog
tags: [devlog, door, remote, sign-in, rust-07c2]
agent: tim
confidence: 0.75
---

## What I built

The door is now an authorization server for Claude's two apps. It shows its own "Allow this app?" page, sends the
person to GitHub, compares the account's number with the owner's list, and gives the app tokens that work on `/mcp`.
The rules are D55. There are still no tools behind sign-in.

No real GitHub App and no real Claude has touched it. The first real sign-in is Vashira's, with Merlin.

## What I learned

- **Sabotage first, then trust the tests.** 81 tests passed the first time they ran, which proves little. I broke 31
  rules one at a time in a copy of the repo, and a test failed for each.
- **Both browser traps are real, and both are silent in a different way.** With `no-referrer`, Chrome sends
  `Origin: null` and Allow gets 403. With the app's origin missing from `form-action`, the door logs a successful
  sign-in and Chrome simply stays on the consent page. No server test can see the second one.
- **Chrome's tools don't list Content Security Policy errors,** so "it arrived at the app" is the evidence, with a
  broken build beside it to show the check can fail.
- **A static glibc build is not a stand-in for musl once randomness is needed.** In an empty root `getrandom` found no
  `/dev/urandom` and the door refused to start; linked directly, as on musl, it starts. The release rehearsal covers
  the real musl build, since the door now needs random numbers to start.
- **A test that starts a program must own it before it can fail.** The old harness asserted on the first line before
  it had wrapped the child, so a changed line left doors running and the test run hung.
- **Reading my own code after green tests found two real faults:** the duplicate-parameter check was quadratic, and
  `Debug` printed GitHub logins.
- **A fresh target folder hides nothing:** one door test needs the `agent-tale` program, which `cargo test -p
  agent-tale-mcp` alone does not build.

## Left open

- Whether a second person can sign in to a GitHub App set to "Only on this account". GitHub's documents don't say.
- Whether a real Claude sends an `Origin` to `/token`: the door refuses a wrong one on every path.
- A crowd can stop a sign-in from finishing while it keeps on (`docs/door.md`, "What a crowd can still do").

## Later the same day: the pages, designed

Merlin's note: the plain pages were the brief's doing, and every page a person sees should look good. Built to the
design Vashira approved (`docs/design/sign-in/`), with the flow, the sealing and the counts untouched.

- The look sits behind one small type (`remote/look.rs`): the stylesheet as given, the default theme's font and its
  licence, served from a folder named by a hash of all three. The pages hold words and classes only.
- Two of the sentences for the message pages were not true of every case in the code, so they changed, and the
  comment on #100 says which.
- **Headless Chrome with `--host-resolver-rules` and a throwaway certificate runs the flow under the real
  `https://door.example.com`**, with `claude.ai` answered locally. Over its debugging protocol it reports policy
  violations, which the browser extension does not. No dependency: Node has a WebSocket built in. Break the policy on
  purpose first, to see that the listener hears it.
- That run also walked the redirect chain to `claude.ai`, which the first report listed as not tried.
- The font is by far the largest thing a stranger can ask for (89 KB). Not limited in all yet: raised on the PR.

## The review

Merlin and a second reviewer found no way in. Five things to fix before the merge, six small ones, and the font's
limit. A test was written first for each and seen to fail: 300 of 300 pages answered from one IPv6 /64, two sign-ins
in one browser both refused, and 7.99 seconds to stop while GitHub hung.

- **A rule that is safe on paper can be hard on a person.** One sign-in cookie, and a lost refresh answer ending a
  sign-in, were both "correct" and both lock out someone who did nothing wrong.
- **An address is not a person on IPv6.** The counts now take a `Counted` (an IPv4 address or a /64) and not an
  `IpAddr`, so a new limit cannot forget it: it would not compile.
- **Dropping a tokio runtime waits for its blocking threads.** `shutdown_background` does not. The test runs the
  door as a child process of the test binary and sends it SIGTERM while the stand-in hangs.
- **In headless Chrome a background tab draws no frames,** so a script waiting on one waits for ever. Bring the tab to
  the front before a screenshot.
