//! Every place the door lets go of a GitHub token, against the stand-in (rust-07d3): each gives it
//! back, once, and nothing else changes. What a write has to do with it is in `writing_tests`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::Limits;
use super::reading_tests::Rig;
use super::signin_tests::{Harness, Mood, Taking, WEB, needing_github};
use crate::signin::for_tests::age;
use crate::signin::{CODE_TIME, GRACE, PER_ACCOUNT, SIGN_IN_TIME, SignIns};

const PATH: &str = "/applications/Iv1.made-up/token";

fn store(h: &Harness) -> MutexGuard<'_, SignIns> {
    h.door
        .sign_ins
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn end_every_sign_in(h: &Harness) {
    let mut sign_ins = store(h);
    for id in 1..100 {
        sign_ins.end(id);
    }
}

/// The access tokens the stand-in has given, in order.
fn issued(h: &Harness) -> Vec<String> {
    let mut all = Vec::new();
    h.github.set(|g| all = g.issued.clone());
    all
}

fn so_far(h: &Harness) -> usize {
    let mut n = 0;
    h.github.set(|g| n = g.given_back.len());
    n
}

/// Wait up to five seconds for `done`.
fn until(done: impl Fn() -> bool) {
    let by = Instant::now() + Duration::from_secs(5);
    while !done() && Instant::now() < by {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The tokens given back, once `n` have come and no more follow: each asked at the one path, as
/// the app, with the token alone in its body.
pub(super) fn given_back(h: &Harness, n: usize) -> Vec<String> {
    until(|| so_far(h) >= n);
    // Time for one too many, the timer that clears the store included.
    std::thread::sleep(Duration::from_millis(if n == 0 { 1300 } else { 300 }));
    let mut all = Vec::new();
    h.github.set(|g| all = g.given_back.clone());
    let app = format!("Basic {}", STANDARD.encode("Iv1.made-up:made-up-secret-77"));
    all.into_iter()
        .map(|(path, authorization, body)| {
            assert_eq!(path, PATH);
            assert_eq!(authorization, app);
            let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let token = body["access_token"].as_str().unwrap_or_default().to_owned();
            assert_eq!(body, json!({ "access_token": token }));
            token
        })
        .collect()
}

fn swap(h: &Harness, code: &str) -> u16 {
    h.swap(WEB, code).status
}

// ─── Every row ───

#[test]
fn an_old_code_seen_again_gives_the_token_back() {
    let h = Harness::new();
    let code = h.code(WEB);
    assert_eq!(swap(&h, &code), 200);
    assert_eq!(given_back(&h, 0), Vec::<String>::new(), "it is in use");
    assert_eq!(swap(&h, &code), 400);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn an_old_refresh_token_seen_again_gives_the_token_back() {
    let h = Harness::new();
    let first = h.sign_in(WEB);
    assert_eq!(h.refresh(WEB, &first.refresh).status, 200);
    age(&mut store(&h), GRACE + Duration::from_secs(1));
    assert_eq!(h.refresh(WEB, &first.refresh).status, 400);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_ninth_sign_in_gives_the_oldest_s_token_back() {
    let h = Harness::new();
    for _ in 0..PER_ACCOUNT {
        h.sign_in(WEB);
    }
    assert_eq!(so_far(&h), 0);
    h.sign_in(WEB);
    assert_eq!(given_back(&h, 1), [issued(&h)[0].clone()]);
}

#[test]
fn a_401_gives_the_token_back() {
    let rig = Rig::new();
    let token = issued(&rig.h)[0].clone();
    rig.h.github.set(|g| {
        g.tokens.remove(&token);
    });
    let (status, ..) = rig.ask(&rig.ann, "tools/call", json!({ "name": "list_tales" }));
    assert_eq!(status, 401);
    assert_eq!(given_back(&rig.h, 1), [token]);
}

#[test]
fn a_refused_refresh_gives_the_token_back() {
    let (h, first) = needing_github(Limits::DEFAULT);
    h.github.set(|g| g.refresh.clear());
    assert_eq!(h.refresh(WEB, &first.refresh).status, 400);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_sign_in_at_thirty_days_gives_its_token_back() {
    let h = Harness::new();
    h.sign_in(WEB);
    // The door's timer finds it: nobody has to call.
    age(&mut store(&h), SIGN_IN_TIME);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_code_nobody_swapped_gives_its_token_back() {
    let h = Harness::new();
    h.code(WEB);
    age(&mut store(&h), CODE_TIME);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn the_oldest_of_eight_codes_gives_its_token_back() {
    let h = Harness::new();
    for _ in 0..=PER_ACCOUNT {
        h.code(WEB);
    }
    assert_eq!(given_back(&h, 1), [issued(&h)[0].clone()]);
}

#[test]
fn a_cookie_that_has_signed_in_already_gives_the_second_token_back() {
    let h = Harness::new();
    let going = h.allow(WEB);
    // Two of GitHub's codes for one of the door's cookies, back at the same time.
    let paths = [h.at_github(&going.to_github), h.at_github(&going.to_github)];
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_millis(400)));
    let pages: Vec<u16> = std::thread::scope(|s| {
        let calls: Vec<_> = paths
            .iter()
            .map(|path| s.spawn(|| h.callback(path, &going.cookie).status))
            .collect();
        calls.into_iter().filter_map(|c| c.join().ok()).collect()
    });
    let mut statuses = pages.clone();
    statuses.sort_unstable();
    assert_eq!(statuses, [303, 400], "one signs in");
    assert_eq!(issued(&h).len(), 2);
    let back = given_back(&h, 1);
    assert_eq!(back.len(), 1);
    let mut held = Vec::new();
    for id in 1..10 {
        held.extend(store(&h).github_access(id).map(|(t, _)| t));
    }
    // The one that signed in holds a code, not yet a sign-in: the other token went back.
    assert!(held.is_empty() && issued(&h).contains(&back[0]));
}

#[test]
fn a_wrong_try_with_a_code_gives_its_token_back() {
    let h = Harness::new();
    let code = h.code(WEB);
    let wrong = h.token(&[
        ("grant_type", "authorization_code"),
        ("client_id", WEB.0),
        ("redirect_uri", WEB.1),
        (
            "code_verifier",
            "another-verifier-of-at-least-forty-three-chars",
        ),
        ("code", &code),
    ]);
    assert_eq!(wrong.status, 400);
    assert_eq!(given_back(&h, 1), issued(&h));
}

/// A refresh, during which every sign-in ends: what `/token` answered.
fn end_during_a_refresh(h: &Harness, refresh: &str) -> u16 {
    let before = h.github.asked("/login/oauth/access_token");
    std::thread::scope(|s| {
        let call = s.spawn(|| h.refresh(WEB, refresh).status);
        until(|| h.github.asked("/login/oauth/access_token") > before);
        end_every_sign_in(h);
        call.join().unwrap_or_default()
    })
}

#[test]
fn tokens_that_come_after_the_sign_in_has_ended_are_given_back() {
    let (h, first) = needing_github(Limits::DEFAULT);
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_millis(500)));
    assert_eq!(end_during_a_refresh(&h, &first.refresh), 400);
    // The new one only: GitHub stopped the old one when it gave the new, sign-in or none.
    assert_eq!(given_back(&h, 1), [issued(&h)[1].clone()]);
}

#[test]
fn a_sign_in_that_ends_during_a_refresh_github_never_answers_gives_its_token_back() {
    let limits = Limits {
        github_time: Duration::from_millis(500),
        ..Limits::DEFAULT
    };
    let (h, first) = needing_github(limits);
    h.github
        .set(|g| g.mood = Mood::Slow(Duration::from_secs(3)));
    end_during_a_refresh(&h, &first.refresh);
    assert_eq!(given_back(&h, 1), [issued(&h)[0].clone()]);
}

#[test]
fn an_account_not_on_the_list_gives_its_token_back() {
    let h = Harness::new();
    h.github.set(|g| g.number = 999);
    assert_eq!(h.back_from_github(WEB).status, 403);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_token_github_will_name_nobody_for_is_given_back() {
    let h = Harness::new();
    h.github.set(|g| g.nameless = true);
    assert_eq!(h.back_from_github(WEB).status, 503);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_token_that_never_runs_out_is_given_back_at_sign_in() {
    let h = Harness::new();
    h.github.set(|g| g.mood = Mood::NoExpiry);
    assert_eq!(h.back_from_github(WEB).status, 403);
    assert_eq!(given_back(&h, 1), issued(&h));
}

#[test]
fn a_token_that_never_runs_out_is_given_back_at_a_refresh() {
    let (h, first) = needing_github(Limits::DEFAULT);
    h.github.set(|g| g.mood = Mood::NoExpiry);
    assert_eq!(h.refresh(WEB, &first.refresh).status, 400);
    // The new one only: GitHub stopped the old one when it gave the new.
    assert_eq!(given_back(&h, 1), [issued(&h)[1].clone()]);
}

#[test]
fn after_a_refresh_the_old_token_is_not_sent() {
    let (h, first) = needing_github(Limits::DEFAULT);
    assert_eq!(h.refresh(WEB, &first.refresh).status, 200);
    assert_eq!(issued(&h).len(), 2);
    assert_eq!(given_back(&h, 0), Vec::<String>::new());
    end_every_sign_in(&h);
    assert_eq!(given_back(&h, 1), [issued(&h)[1].clone()]);
}

// ─── When GitHub will not take one back ───

#[test]
fn a_github_that_will_not_take_a_token_back_is_said_and_no_more() {
    for (status, said) in [
        (500, "500"),
        (401, "401: the app's client secret is wrong"),
        (403, "403"),
        // Gone already.
        (404, ""),
        (422, ""),
    ] {
        let h = Harness::new();
        h.github.set(|g| g.taking = Taking::Says(status));
        h.sign_in(WEB);
        end_every_sign_in(&h);
        assert_eq!(given_back(&h, 1).len(), 1, "{status}: once, and no more");
        let printed = h.printed();
        let lines: Vec<&str> = printed
            .lines()
            .filter(|l| l.contains("token back"))
            .collect();
        let expected = format!("agent-tale-mcp: GitHub did not take a token back: {said}");
        if said.is_empty() {
            assert!(lines.is_empty(), "{status}: {printed}");
        } else {
            assert_eq!(lines, [expected], "{status}");
        }
    }
}

#[test]
fn a_full_queue_leaves_the_next_token_and_nothing_waits() {
    let limits = Limits {
        give_back_queue: 1,
        stop_time: Duration::from_secs(1),
        ..Limits::DEFAULT
    };
    let h = Harness::with(&[], limits);
    h.github.set(|g| g.taking = Taking::Hangs);
    let codes: Vec<String> = (0..3).map(|_| h.code(WEB)).collect();
    for code in &codes {
        assert_eq!(swap(&h, code), 200);
    }
    for (i, code) in codes.iter().enumerate() {
        let start = Instant::now();
        assert_eq!(swap(&h, code), 400, "seen again");
        assert!(start.elapsed() < Duration::from_secs(1), "{i}");
        // The first is with the worker before the next is let go.
        until(|| so_far(&h) == 1);
    }
    assert!(
        h.printed()
            .contains("the queue of tokens to give back is full: one was not given back"),
        "{}",
        h.printed()
    );
}

// ─── The stop ───

/// Eight tokens held, and the door stopped: how long the stop took, and the log.
fn stop_with_eight(taking: Taking) -> (Duration, Arc<Mutex<Vec<String>>>, Vec<String>, usize) {
    let h = Harness::new();
    h.github.set(|g| g.taking = taking);
    for _ in 0..8 {
        h.sign_in(WEB);
    }
    assert_eq!(so_far(&h), 0);
    let issued = issued(&h);
    let Harness {
        live,
        door,
        github,
        log,
    } = h;
    let start = Instant::now();
    drop(live);
    let took = start.elapsed();
    let mut n = 0;
    github.set(|g| n = g.given_back.len());
    drop(door);
    (took, log, issued, n)
}

#[test]
fn stopping_gives_back_every_token_held() {
    let (took, log, issued, asked) = stop_with_eight(Taking::Well);
    assert_eq!((issued.len(), asked), (8, 8));
    let printed = log
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .join("\n");
    assert!(!printed.contains("not given back"), "{printed}");
    assert!(took < Duration::from_secs(2), "{took:?}");
    eprintln!("MEASURE stop, 8 tokens, a quick GitHub: {took:?}");
}

#[test]
fn stopping_does_not_wait_for_a_github_that_hangs() {
    let (took, log, _, asked) = stop_with_eight(Taking::Hangs);
    assert_eq!(asked, 8, "all at once");
    assert!(took <= Limits::DEFAULT.stop_time, "{took:?}");
    let printed = log
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .join("\n");
    assert!(
        printed.contains("agent-tale-mcp: 8 tokens were not given back"),
        "{printed}"
    );
    eprintln!("MEASURE stop, 8 tokens, a GitHub that hangs: {took:?}");
}

#[test]
fn a_call_in_hand_when_the_door_stops_is_counted_with_the_rest() {
    let limits = Limits {
        stop_time: Duration::from_secs(1),
        ..Limits::DEFAULT
    };
    let h = Harness::with(&[], limits);
    h.github.set(|g| g.taking = Taking::Hangs);
    let code = h.code(WEB);
    assert_eq!(swap(&h, &code), 200);
    for _ in 0..3 {
        h.sign_in(WEB);
    }
    assert_eq!(swap(&h, &code), 400);
    until(|| so_far(&h) == 1);
    let Harness { live, log, .. } = h;
    let start = Instant::now();
    drop(live);
    assert!(start.elapsed() < Duration::from_secs(1));
    let printed = log
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .join("\n");
    assert!(
        printed.contains("agent-tale-mcp: 4 tokens were not given back"),
        "{printed}"
    );
}

// ─── The log ───

#[test]
fn the_log_holds_no_token_secret_login_or_number() {
    let limits = Limits {
        give_back_queue: 1,
        stop_time: Duration::from_secs(1),
        ..Limits::DEFAULT
    };
    let h = Harness::with(
        &[("AGENT_TALE_DOOR_ACCOUNTS", "ann-gh:48151623=ann")],
        limits,
    );
    h.github.set(|g| g.number = 48_151_623);
    for taking in [Taking::Says(500), Taking::Says(401), Taking::Hangs] {
        h.github.set(|g| g.taking = taking);
        for _ in 0..3 {
            h.sign_in(WEB);
        }
        end_every_sign_in(&h);
        std::thread::sleep(Duration::from_millis(200));
    }
    h.sign_in(WEB);
    let Harness { live, log, .. } = h;
    drop(live);
    let printed = log
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .join("\n");
    for expected in [
        "token back: 500",
        "token back: 401",
        "full",
        "not given back",
    ] {
        assert!(printed.contains(expected), "{expected}: {printed}");
    }
    let basic = STANDARD.encode("Iv1.made-up:made-up-secret-77");
    for never in [
        "ghu_",
        "ghr_",
        "made-up-secret-77",
        &basic,
        "ann-gh",
        "48151623",
    ] {
        assert!(!printed.contains(never), "{never}: {printed}");
    }
}
