//! Giving GitHub's access tokens back (rust-07d3, D60). When the door lets go of one, it asks
//! GitHub to stop it: a best effort, as a token that is not given back runs out by itself.
//!
//! **No path has to remember it.** An [`Access`] is shared and never copied, and puts itself in the
//! queue when its last holder drops it. So a sign-in that ends, a code nobody swapped and a token
//! GitHub gave to an account that is not on the list all go the same way, and a call that still
//! holds one keeps it working until it is done.
//!
//! One worker sends them, one at a time, apart from every other call to GitHub. Nothing waits for
//! it, and no answer to anyone depends on it.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinError, JoinSet};

use super::Log;
use crate::github::GitHub;
use crate::seal::Secret;

/// How many calls at once while the door stops, when the time is short.
const AT_ONCE_STOPPING: usize = 8;

/// A token on its way back.
struct Item {
    token: Secret,
    ends: Option<Instant>,
}

impl Item {
    /// Would GitHub still take it for a token?
    fn works(&self) -> bool {
        self.ends.is_none_or(|ends| Instant::now() < ends)
    }
}

#[derive(Default)]
struct Count {
    /// Tokens that are held and will want giving back.
    held: AtomicUsize,
    /// Tokens the full queue did not take.
    dropped: AtomicUsize,
}

/// Where tokens wait to be given back. It holds only so many: one more is left to run out.
#[derive(Clone)]
pub struct Queue {
    to: mpsc::Sender<Item>,
    count: Arc<Count>,
    log: Log,
}

impl Queue {
    /// Never waits: it is called wherever a token happens to be let go.
    fn push(&self, item: Item) {
        if let Err(mpsc::error::TrySendError::Full(_)) = self.to.try_send(item) {
            self.count.dropped.fetch_add(1, Ordering::Relaxed);
            self.log.say(
                "agent-tale-mcp: the queue of tokens to give back is full: one was not given back",
            );
        }
    }

    /// How many the full queue has turned away, ever.
    pub fn dropped(&self) -> usize {
        self.count.dropped.load(Ordering::Relaxed)
    }
}

/// GitHub's access token for one person. A clone is the same token: it goes back once, when the
/// last clone is dropped.
#[derive(Clone)]
pub struct Access(Arc<Held>);

struct Held {
    token: Secret,
    /// When it stops working by itself; never, for one GitHub gave with no end.
    ends: Option<Instant>,
    /// GitHub has stopped it already.
    stopped: AtomicBool,
    back: Option<Queue>,
}

impl Access {
    /// `back` is where it goes when it is let go; the running door's GitHub always names one.
    pub fn new(token: Secret, ends: Option<Instant>, back: Option<Queue>) -> Self {
        if let Some(queue) = &back {
            queue.count.held.fetch_add(1, Ordering::Relaxed);
        }
        Self(Arc::new(Held {
            token,
            ends,
            stopped: AtomicBool::new(false),
            back,
        }))
    }

    /// The token, to send to GitHub with a call made while this is held.
    pub fn secret(&self) -> &Secret {
        &self.0.token
    }

    /// GitHub has stopped it, as it does to the old token when it gives new ones: it is not to
    /// be given back.
    pub fn stopped_by_github(&self) {
        if !self.0.stopped.swap(true, Ordering::Relaxed)
            && let Some(queue) = &self.0.back
        {
            queue.count.held.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

// Without the token: it is never printed.
impl fmt::Debug for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let Some(queue) = &self.back else {
            return;
        };
        if *self.stopped.get_mut() {
            return;
        }
        queue.count.held.fetch_sub(1, Ordering::Relaxed);
        let item = Item {
            token: self.token.clone(),
            ends: self.ends,
        };
        if item.works() {
            queue.push(item);
        }
    }
}

/// The door stops: by when, and how many the queue had turned away before.
pub struct Stopping {
    pub by: tokio::time::Instant,
    pub dropped_before: usize,
}

/// What GitHub is told the door is, to take a token back.
pub struct Client {
    pub id: String,
    pub secret: Secret,
}

/// The queue's other end.
pub struct Worker {
    from: mpsc::Receiver<Item>,
    queue: Queue,
}

/// A queue that holds `most` tokens, and the worker that empties it.
pub fn queue(most: usize, log: Log) -> (Queue, Worker) {
    let (to, from) = mpsc::channel(most);
    let queue = Queue {
        to,
        count: Arc::default(),
        log,
    };
    (queue.clone(), Worker { from, queue })
}

impl Worker {
    /// Give tokens back, one at a time, until the door stops; then use what is left of its time,
    /// several at once, and say how many were not given back.
    pub async fn run(
        mut self,
        github: Arc<GitHub>,
        client: Client,
        each: Duration,
        mut stop: oneshot::Receiver<Stopping>,
    ) {
        let client = Arc::new(client);
        let log = self.queue.log.clone();
        // Each call gives GitHub's status back to the worker, which alone says and counts: a
        // call that runs out just as the door stops is in the count.
        let mut calls: JoinSet<Result<(), Option<u16>>> = JoinSet::new();
        let send = |calls: &mut JoinSet<_>, item: Item, by: Instant| {
            if !item.works() {
                return;
            }
            let (github, client) = (Arc::clone(&github), Arc::clone(&client));
            calls.spawn_blocking(move || {
                let by = by.min(Instant::now() + each);
                github.give_back((&client.id, &client.secret), &item.token, by)
            });
        };
        // Whether it went back; if not, the log is told why.
        let went = |done: Result<Result<(), Option<u16>>, JoinError>| match done {
            Ok(Ok(())) => true,
            Ok(Err(status)) => {
                log.say(&not_taken(status));
                false
            }
            Err(_) => false,
        };
        let stopping = loop {
            tokio::select! {
                biased;
                stopping = &mut stop => break stopping,
                Some(done) = calls.join_next(), if !calls.is_empty() => {
                    went(done);
                }
                Some(item) = self.from.recv(), if calls.is_empty() => {
                    send(&mut calls, item, Instant::now() + each);
                }
            }
        };
        // The door is gone without saying: there is no time to use.
        let Ok(Stopping { by, dropped_before }) = stopping else {
            return;
        };
        let mut refused = 0;
        loop {
            while calls.len() < AT_ONCE_STOPPING
                && tokio::time::Instant::now() < by
                && let Ok(item) = self.from.try_recv()
            {
                send(&mut calls, item, by.into_std());
            }
            if calls.is_empty() {
                break;
            }
            match tokio::time::timeout_at(by, calls.join_next()).await {
                Ok(Some(done)) => refused += usize::from(!went(done)),
                Ok(None) => {}
                Err(_) => break,
            }
        }
        // Not taken, not sent, sent with no answer yet, still held by a call that has not ended,
        // or turned away by the full queue since the stop began.
        let mut left = refused
            + calls.len()
            + self.queue.count.held.load(Ordering::Relaxed)
            + self.queue.dropped().saturating_sub(dropped_before);
        while let Ok(item) = self.from.try_recv() {
            left += usize::from(item.works());
        }
        match left {
            0 => {}
            1 => log.say("agent-tale-mcp: 1 token was not given back"),
            n => log.say(&format!("agent-tale-mcp: {n} tokens were not given back")),
        }
    }
}

/// What the log says when GitHub did not take a token back: the status, and nothing else.
fn not_taken(status: Option<u16>) -> String {
    let said = match status {
        Some(401) => "401: the app's client secret is wrong".to_owned(),
        Some(status) => status.to_string(),
        None => "no answer".to_owned(),
    };
    format!("agent-tale-mcp: GitHub did not take a token back: {said}")
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn kept() -> (Log, Arc<Mutex<Vec<String>>>) {
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        let into = Arc::clone(&lines);
        let log = Log(Arc::new(move |line| {
            into.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(line.to_owned());
        }));
        (log, lines)
    }

    fn token(queue: &Queue, text: &str, lasts: Option<Duration>) -> Access {
        let ends = lasts.map(|l| Instant::now() + l);
        Access::new(Secret::new(text.into()), ends, Some(queue.clone()))
    }

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn a_token_goes_back_once_when_its_last_holder_lets_go() {
        let (log, _) = kept();
        let (queue, mut worker) = queue(8, log);
        let first = token(&queue, "ghu_a", Some(HOUR));
        let second = first.clone();
        drop(first);
        assert!(worker.from.try_recv().is_err(), "it is still held");
        assert_eq!(queue.count.held.load(Ordering::Relaxed), 1);
        drop(second);
        let back = worker.from.try_recv().unwrap_or_else(|_| panic!("none"));
        assert_eq!(back.token.expose(), "ghu_a");
        assert!(worker.from.try_recv().is_err());
        assert_eq!(queue.count.held.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn what_github_stopped_or_time_ended_is_not_sent() {
        let (log, _) = kept();
        let (queue, mut worker) = queue(8, log);
        let stopped = token(&queue, "ghu_a", Some(HOUR));
        let held = stopped.clone();
        stopped.stopped_by_github();
        held.stopped_by_github();
        drop((stopped, held));
        drop(token(&queue, "ghu_b", Some(Duration::ZERO)));
        assert!(worker.from.try_recv().is_err());
        assert_eq!(queue.count.held.load(Ordering::Relaxed), 0);
        // One with no end never stops working by itself.
        drop(token(&queue, "ghu_c", None));
        assert!(worker.from.try_recv().is_ok_and(|item| item.works()));
    }

    #[test]
    fn a_full_queue_turns_the_next_away_and_does_not_wait() {
        let (log, lines) = kept();
        let (queue, mut worker) = queue(2, log);
        for text in ["ghu_a", "ghu_b", "ghu_c"] {
            drop(token(&queue, text, Some(HOUR)));
        }
        let got: Vec<String> = std::iter::from_fn(|| worker.from.try_recv().ok())
            .map(|i| i.token.expose().to_owned())
            .collect();
        assert_eq!(got, ["ghu_a", "ghu_b"]);
        assert_eq!(queue.dropped(), 1);
        let lines = lines.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            *lines,
            ["agent-tale-mcp: the queue of tokens to give back is full: one was not given back"]
        );
    }

    #[test]
    fn what_a_call_still_holds_at_the_stop_is_counted() {
        let (log, lines) = kept();
        let (queue, worker) = queue(8, log);
        let held = token(&queue, "ghu_a", Some(HOUR));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap_or_else(|e| panic!("{e}"));
        runtime.block_on(async move {
            let (tell, told) = oneshot::channel();
            let _ = tell.send(Stopping {
                by: tokio::time::Instant::now() + Duration::from_millis(100),
                dropped_before: 0,
            });
            let client = Client {
                id: "id".into(),
                secret: Secret::new("secret".into()),
            };
            let github = Arc::new(GitHub::stand_in("http://127.0.0.1:9", 1));
            worker.run(github, client, HOUR, told).await;
        });
        drop(held);
        let lines = lines.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(*lines, ["agent-tale-mcp: 1 token was not given back"]);
    }

    #[test]
    fn nothing_prints_a_token_and_the_log_gets_the_status_alone() {
        let (log, _) = kept();
        let (queue, _worker) = queue(1, log);
        let held = token(&queue, "ghu_secret", None);
        assert_eq!(format!("{held:?}"), "[secret]");
        assert_eq!(
            not_taken(Some(401)),
            "agent-tale-mcp: GitHub did not take a token back: 401: the app's client secret is wrong"
        );
        assert!(not_taken(Some(503)).ends_with(": 503"));
        assert!(not_taken(None).ends_with(": no answer"));
    }
}
