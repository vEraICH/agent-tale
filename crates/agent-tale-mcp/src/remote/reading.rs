//! What a signed-in person's assistant may read (rust-07d1, D57): the local door's six reading
//! tools and its prompts, on a copy of the journal fetched from GitHub.
//!
//! Before any tool or prompt answers, **GitHub says whether this person may read the repo**, asked
//! with their own token: the head commit of the branch. The answer is used again for that account
//! for a few seconds, and no longer. The copy is shared; the right to read it is not.
//!
//! When the commit is not the copy's, the commit is fetched into a new folder beside the old one
//! (`fetch.rs`), one fetch at a time, and swapped in. A failure leaves the old copy, and the caller
//! is told: it is never given in place of the new one.
//!
//! No answer and no log line names the repo, the branch, a path on the door's disk, a login or a
//! token.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rmcp::handler::server::common::reject_cursor;
use rmcp::handler::server::router::prompt::PromptRouter;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    GetPromptRequestParams, GetPromptResponse, Implementation, ListPromptsResult, ListToolsResult,
    PaginatedRequestParams, ProtocolVersion, ResultType, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::json;
use tokio::runtime::Handle;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};

use super::fetch::{self, Copy, Source, Why};
use super::giveback::Access;
use super::writing::Writing;
use super::{Limits, Log};
use crate::github::{GitHub, Said};
use crate::seal;
use crate::server::{REMOTE_INSTRUCTIONS, Server};
use crate::signin::SignIns;

/// Who is asking `/mcp`, put on the request by the sign-in check.
#[derive(Clone)]
pub struct Asking {
    pub account: u64,
    pub sign_in: u64,
    /// Set when GitHub says this sign-in is over: the request is then answered 401.
    pub signed_out: Arc<AtomicBool>,
}

/// Why a call gets nothing from the journal.
#[derive(Debug, Clone, std::marker::Copy, PartialEq, Eq)]
pub(super) enum Stop {
    SignedOut,
    /// GitHub's token was being renewed under the call.
    Renewing,
    StillFetching,
    /// No turn to ask GitHub came free.
    Busy,
    /// No turn to read the journal came free.
    Reading,
    /// The reading itself broke.
    Broken,
    GitHub(Said),
    Journal(Why),
}

impl From<Why> for Stop {
    fn from(why: Why) -> Self {
        match why {
            Why::GitHub(Said::SignedOut) | Why::Gone => Self::SignedOut,
            Why::GitHub(no) => Self::GitHub(no),
            why => Self::Journal(why),
        }
    }
}

impl Stop {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::SignedOut => "signed-out",
            Self::Renewing | Self::StillFetching | Self::Busy | Self::Reading | Self::Broken => {
                "try-again"
            }
            Self::GitHub(Said::NotAllowed(_) | Said::SignedOut) => "cannot-open",
            Self::GitHub(Said::Wait(..)) => "github-says-wait",
            Self::GitHub(Said::Silent(_)) => "github-silent",
            Self::GitHub(Said::Moved(_) | Said::Rejected(_)) | Self::Journal(_) => {
                "journal-not-read"
            }
        }
    }

    /// In plain words. No tale, no title, no name of the repo, no path.
    pub(super) fn sentence(self) -> String {
        let why = match self {
            Self::SignedOut => {
                return "GitHub no longer lets this door act for you: sign in again.".to_owned();
            }
            Self::Renewing => {
                return "Your sign-in was being renewed: try again in a moment.".to_owned();
            }
            Self::StillFetching => {
                return "The door is still fetching the journal from GitHub: try again in a \
                        moment."
                    .to_owned();
            }
            Self::Busy => {
                return "The door is busy asking GitHub: try again in a moment.".to_owned();
            }
            Self::Reading => {
                return "The door is busy reading the journal: try again in a moment.".to_owned();
            }
            Self::Broken => {
                return "The door could not read the journal: try again in a moment.".to_owned();
            }
            Self::GitHub(Said::NotAllowed(_) | Said::SignedOut) => {
                return "This account cannot open the journal's repository on GitHub, or the \
                        door's GitHub App is not installed on it."
                    .to_owned();
            }
            Self::GitHub(Said::Wait(_, wait)) => {
                let seconds = wait.as_secs_f64().ceil();
                return format!("GitHub asks the door to wait: try again in {seconds} seconds.");
            }
            Self::GitHub(Said::Silent(_)) => {
                return "GitHub did not answer: try again in a moment.".to_owned();
            }
            Self::GitHub(Said::Moved(_)) => {
                return "GitHub says the journal's repository goes by another name now: the \
                        door's owner has to change its setting."
                    .to_owned();
            }
            Self::GitHub(Said::Rejected(_)) => {
                return "GitHub has no such branch of the journal's repository, or the repository \
                        is empty: the door's owner has to look."
                    .to_owned();
            }
            Self::Journal(why) => reason(why),
        };
        format!("The door could not fetch the journal as it is now: {why}.")
    }

    fn result(self) -> CallToolResult {
        let message = self.sentence();
        let mut result = CallToolResult::error(vec![ContentBlock::text(format!(
            "Refused ({}): {message}",
            self.code()
        ))]);
        result.structured_content = Some(json!({
            "refused": { "code": self.code(), "message": message }
        }));
        result
    }
}

/// What is wrong with a journal, or with fetching it: for a caller and for the log.
fn reason(why: Why) -> &'static str {
    match why {
        Why::Truncated => "GitHub will not list all of the repository at once",
        Why::TooManyEntries => "its repository holds more files and folders than 20,000",
        Why::TooManyFiles => "it has more than 800 text files",
        Why::FileTooBig => "one of its text files is over 1 MB",
        Why::TooMuchText => "its text is over 32 MB",
        Why::NotAJournal => "there is no agent-tale.yaml at the top of its repository",
        Why::BadJournal => {
            "its settings have problems, which `agent-tale check` on the journal names"
        }
        Why::BadTree => "GitHub's list of its files could not be read",
        Why::Clash => "two of its files differ only in the case of their letters",
        Why::Disk | Why::Gone | Why::GitHub(_) => "the door could not write its copy",
    }
}

/// What GitHub last said of one account.
struct Checked {
    answer: Result<Arc<str>, Said>,
    /// When the question was asked, and when the answer came.
    asked: Instant,
    answered: Instant,
}

/// A fetch in hand.
#[derive(Clone)]
struct Fetching {
    commit: Arc<str>,
    account: u64,
    sign_in: u64,
    /// `None` until it ends.
    result: watch::Receiver<Option<Result<(), Why>>>,
}

#[derive(Default)]
struct Copies {
    /// The copy, and when GitHub was last asked and said it is the head.
    current: Option<(Arc<Copy>, Instant)>,
    fetching: Option<Fetching>,
    /// A commit that does not read as a journal: it is not fetched again.
    bad: Option<(Arc<str>, Why)>,
    /// Folders made.
    made: u64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The journal behind the remote door: who may read it, and the copy they read.
pub struct Library {
    github: Arc<GitHub>,
    sign_ins: Arc<Mutex<SignIns>>,
    repo: String,
    branch: String,
    /// The door's own folder, which holds the copies.
    folder: PathBuf,
    limits: Limits,
    log: Log,
    /// By account, so that a burst of one account's calls asks once. Only listed accounts sign in,
    /// so there are never more than these.
    checked: Mutex<HashMap<u64, Arc<tokio::sync::Mutex<Option<Checked>>>>>,
    /// Questions about who may read, at once.
    check_turns: Arc<Semaphore>,
    /// Calls that fetch, at once.
    fetch_turns: Arc<Semaphore>,
    /// Readings of a copy, at once.
    reading_turns: Arc<Semaphore>,
    copies: Mutex<Copies>,
    /// Seconds the tests say have passed besides.
    #[cfg(test)]
    pub skew: std::sync::atomic::AtomicU64,
}

/// The name of the door's own folder in the one it may write in. The port is in it, so that two
/// doors on one machine do not clear each other's.
fn folder_name(port: u16) -> String {
    format!("agent-tale-door-copy-{port}")
}

/// A new folder that only this user can read.
fn private_folder(path: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// Make the door's own folder in `copy`, empty: what was in it is cleared. Nothing else in `copy`
/// is touched, and a link or a file of that name is refused.
pub fn own_folder(copy: &Path, port: u16) -> Result<PathBuf, &'static str> {
    const NOT_OURS: &str = "it holds something with the door's folder's name that is not a folder";
    const NO_WRITE: &str = "the door cannot write there";
    let own = copy.join(folder_name(port));
    match std::fs::symlink_metadata(&own) {
        Ok(found) if found.is_dir() => std::fs::remove_dir_all(&own).map_err(|_| NO_WRITE)?,
        Ok(_) => return Err(NOT_OURS),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(NO_WRITE),
    }
    private_folder(&own).map_err(|_| NO_WRITE)?;
    Ok(own)
}

/// For `--remote-check`: can a folder be made in `copy`? Nothing of a running door's is touched.
pub fn can_write(copy: &Path) -> bool {
    let probe = copy.join(format!("agent-tale-door-check-{}", std::process::id()));
    private_folder(&probe).is_ok() && std::fs::remove_dir(&probe).is_ok()
}

impl Library {
    pub fn new(
        github: Arc<GitHub>,
        sign_ins: Arc<Mutex<SignIns>>,
        repo: String,
        branch: String,
        folder: PathBuf,
        limits: Limits,
        log: Log,
    ) -> Self {
        Self {
            github,
            sign_ins,
            repo,
            branch,
            folder,
            limits,
            log,
            checked: Mutex::default(),
            check_turns: Arc::new(Semaphore::new(limits.checks_at_once)),
            fetch_turns: Arc::new(Semaphore::new(limits.fetches_at_once)),
            reading_turns: Arc::new(Semaphore::new(limits.readings_at_once)),
            copies: Mutex::default(),
            #[cfg(test)]
            skew: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// The copy in hand, if there is one.
    #[cfg(test)]
    pub fn current(&self) -> Option<Arc<Copy>> {
        lock(&self.copies)
            .current
            .as_ref()
            .map(|(c, _)| Arc::clone(c))
    }

    fn now(&self) -> Instant {
        #[cfg(test)]
        let skew = Duration::from_millis(self.skew.load(Ordering::Relaxed));
        #[cfg(not(test))]
        let skew = Duration::ZERO;
        Instant::now() + skew
    }

    pub(super) fn token(&self, sign_in: u64) -> Option<Access> {
        lock(&self.sign_ins).github_access(sign_in).map(|(t, _)| t)
    }

    fn cell(&self, account: u64) -> Arc<tokio::sync::Mutex<Option<Checked>>> {
        Arc::clone(lock(&self.checked).entry(account).or_default())
    }

    /// The authors a sign-in writes as.
    pub(super) fn authors(&self, sign_in: u64) -> Option<Vec<String>> {
        lock(&self.sign_ins).authors(sign_in)
    }

    pub(super) fn github(&self) -> Arc<GitHub> {
        Arc::clone(&self.github)
    }

    /// The journal's repo and branch.
    pub(super) fn journal(&self) -> (String, String) {
        (self.repo.clone(), self.branch.clone())
    }

    pub(super) fn log(&self) -> Log {
        self.log.clone()
    }

    /// GitHub said 401 to `used`. The sign-in ends, unless its token has been renewed since.
    pub(super) fn refused_token(&self, sign_in: u64, used: &Access) {
        let mut sign_ins = lock(&self.sign_ins);
        if let Some((current, renewing)) = sign_ins.github_access(sign_in)
            && !renewing
            && seal::same(current.secret().expose(), used.secret().expose())
        {
            sign_ins.end(sign_in);
            self.log
                .say("agent-tale-mcp: GitHub refused the journal: 401; signed out");
        }
    }

    /// What a call whose token GitHub refused is told: 401 if its sign-in has ended.
    pub(super) fn after_refusal(&self, who: &Asking) -> Stop {
        if self.token(who.sign_in).is_some() {
            return Stop::Renewing;
        }
        who.signed_out.store(true, Ordering::Relaxed);
        Stop::SignedOut
    }

    /// The status, and nothing else of what GitHub said.
    fn say_refused(&self, no: Said) {
        self.log.say(&match (no, no.status()) {
            (Said::Silent(_), None) => {
                "agent-tale-mcp: GitHub did not answer about the journal".to_owned()
            }
            (Said::Silent(_), Some(status)) => {
                format!("agent-tale-mcp: GitHub did not answer about the journal: {status}")
            }
            (_, status) => format!(
                "agent-tale-mcp: GitHub refused the journal: {}",
                status.unwrap_or_default()
            ),
        });
    }

    /// May this person read the repo today? The head commit of the branch, and when GitHub was
    /// asked for it. `anew`: a commit named a moment ago will not do, and GitHub is asked.
    pub(super) async fn may_read(
        &self,
        who: &Asking,
        anew: bool,
    ) -> Result<(Arc<str>, Instant), Stop> {
        let arrived = self.now();
        let cell = self.cell(who.account);
        // One question at a time for one account: the others wait, and take its answer.
        let mut held = cell.lock().await;
        if let Some(last) = &*held {
            let now = self.now();
            let fresh = !anew && now.saturating_duration_since(last.asked) < self.limits.fresh;
            let waited_for_it = last.answered >= arrived;
            let kept = |answer: &Result<Arc<str>, Said>| {
                answer
                    .clone()
                    .map(|commit| (commit, last.asked))
                    .map_err(Stop::GitHub)
            };
            match &last.answer {
                Err(Said::Wait(status, wait)) => {
                    let left = (last.answered + *wait).saturating_duration_since(now);
                    if !left.is_zero() {
                        return Err(Stop::GitHub(Said::Wait(*status, left)));
                    }
                }
                // An outage is shared with those who waited for it, and kept for nobody else.
                Err(Said::Silent(_)) if !waited_for_it => {}
                answer if fresh || waited_for_it => return kept(answer),
                _ => {}
            }
        }
        let Some(token) = self.token(who.sign_in) else {
            return Err(self.after_refusal(who));
        };
        let turn = Arc::clone(&self.check_turns).acquire_owned();
        let Ok(Ok(turn)) = tokio::time::timeout(self.limits.github_time, turn).await else {
            return Err(Stop::Busy);
        };
        let asked = self.now();
        let (github, repo, branch) = (
            Arc::clone(&self.github),
            self.repo.clone(),
            self.branch.clone(),
        );
        let (used, time) = (token.clone(), self.limits.github_time);
        let answer = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            github
                .head(token.secret(), &repo, &branch, Instant::now() + time)
                .map(Arc::<str>::from)
        })
        .await
        .unwrap_or(Err(Said::Silent(None)));
        if answer == Err(Said::SignedOut) {
            self.refused_token(who.sign_in, &used);
            return Err(self.after_refusal(who));
        }
        if let Err(no) = answer {
            self.say_refused(no);
        }
        let given = answer
            .clone()
            .map(|commit| (commit, asked))
            .map_err(Stop::GitHub);
        *held = Some(Checked {
            answer,
            asked,
            answered: self.now(),
        });
        given
    }

    /// The copy of `commit`, which GitHub named when asked at `asked`: the one in hand, or the
    /// one being fetched, or a new fetch.
    pub(super) async fn copy(
        self: &Arc<Self>,
        who: &Asking,
        commit: Arc<str>,
        asked: Instant,
        until: tokio::time::Instant,
    ) -> Result<Arc<Copy>, Stop> {
        loop {
            let (mut result, by_account, by_sign_in, same) = {
                let mut copies = lock(&self.copies);
                if let Some((copy, seen)) = &mut copies.current {
                    if *copy.commit == *commit {
                        *seen = (*seen).max(asked);
                        return Ok(Arc::clone(copy));
                    }
                    // GitHub was asked since, and named what the door now has.
                    if *seen > asked {
                        return Ok(Arc::clone(copy));
                    }
                }
                if let Some((bad, why)) = &copies.bad
                    && *bad == commit
                {
                    return Err(Stop::Journal(*why));
                }
                let fetching = match &copies.fetching {
                    Some(fetching) => fetching.clone(),
                    None => self.start(&mut copies, who, Arc::clone(&commit), asked),
                };
                let same = fetching.commit == commit;
                (fetching.result, fetching.account, fetching.sign_in, same)
            };
            let ended = tokio::time::timeout_at(until, result.wait_for(Option::is_some)).await;
            let Ok(ended) = ended else {
                return Err(Stop::StillFetching);
            };
            let Ok(outcome) = ended.map(|o| *o) else {
                // The task ended without saying: it broke. The next call may fetch again.
                lock(&self.copies)
                    .fetching
                    .take_if(|f| f.result.has_changed().is_err());
                return Err(Stop::Journal(Why::Disk));
            };
            let Some(Err(why)) = outcome else {
                continue;
            };
            if !same {
                continue;
            }
            if matches!(why, Why::Gone | Why::GitHub(Said::SignedOut)) {
                if by_sign_in == who.sign_in {
                    return Err(self.after_refusal(who));
                }
                continue;
            }
            // What GitHub said of someone else is not said of this one: they fetch for
            // themselves.
            if by_account == who.account || !why.is_the_fetcher_s() {
                return Err(why.into());
            }
        }
    }

    /// A turn to read a copy, or none before `until`.
    pub(super) async fn reading_turn(
        &self,
        until: tokio::time::Instant,
    ) -> Result<OwnedSemaphorePermit, Stop> {
        let turn = Arc::clone(&self.reading_turns).acquire_owned();
        match tokio::time::timeout_at(until, turn).await {
            Ok(Ok(turn)) => Ok(turn),
            _ => Err(Stop::Reading),
        }
    }

    #[cfg(test)]
    pub fn reading_turns(&self) -> Arc<Semaphore> {
        Arc::clone(&self.reading_turns)
    }

    /// Fetch `commit` with this person's token, on a task of its own: it goes on though the
    /// request that began it is answered.
    fn start(
        self: &Arc<Self>,
        copies: &mut Copies,
        who: &Asking,
        commit: Arc<str>,
        asked: Instant,
    ) -> Fetching {
        let (tell, result) = watch::channel(None);
        copies.made += 1;
        let dir = self.folder.join(copies.made.to_string());
        let old = copies.current.as_ref().map(|(copy, _)| Arc::clone(copy));
        let fetching = Fetching {
            commit: Arc::clone(&commit),
            account: who.account,
            sign_in: who.sign_in,
            result,
        };
        copies.fetching = Some(fetching.clone());
        let library = Arc::clone(self);
        let who = who.clone();
        tokio::spawn(async move {
            let outcome = library.fetch(&who, commit, old, dir, asked).await;
            tell.send_replace(Some(outcome));
        });
        fetching
    }

    async fn fetch(
        self: Arc<Self>,
        who: &Asking,
        commit: Arc<str>,
        old: Option<Arc<Copy>>,
        dir: PathBuf,
        asked: Instant,
    ) -> Result<(), Why> {
        let started = Instant::now();
        let first = self.token(who.sign_in);
        let (library, sign_in) = (Arc::clone(&self), who.sign_in);
        let source = Arc::new(Source {
            github: Arc::clone(&self.github),
            repo: self.repo.clone(),
            turns: Arc::clone(&self.fetch_turns),
            time: self.limits.github_time,
            token: Box::new(move || library.token(sign_in)),
        });
        let bounds = self.limits.bounds;
        match fetch::fetch(source, commit.to_string(), old, dir, bounds).await {
            Ok((copy, done)) => {
                let left_out = match done.left_out {
                    0 => String::new(),
                    n => format!(", {n} left out"),
                };
                self.log.say(&format!(
                    "agent-tale-mcp: fetched the journal: {} files, {} bytes, {} asked of \
                     GitHub{left_out}, {} ms",
                    done.files,
                    done.bytes,
                    done.asked,
                    started.elapsed().as_millis()
                ));
                let mut copies = lock(&self.copies);
                copies.current = Some((Arc::new(copy), asked));
                copies.bad = None;
                copies.fetching = None;
                Ok(())
            }
            Err(why) => {
                match why {
                    Why::GitHub(Said::SignedOut) => {
                        if let Some(first) = &first {
                            self.refused_token(who.sign_in, first);
                        }
                    }
                    Why::GitHub(no) => {
                        self.say_refused(no);
                        // It was said of this account: keep it, as a check's answer is kept.
                        if why.is_the_fetcher_s() {
                            let now = self.now();
                            *self.cell(who.account).lock().await = Some(Checked {
                                answer: Err(no),
                                asked: now,
                                answered: now,
                            });
                        }
                    }
                    why => self.log.say(&format!(
                        "agent-tale-mcp: the journal was not fetched: {}",
                        reason(why)
                    )),
                }
                let mut copies = lock(&self.copies);
                if why.is_the_journal_s() {
                    copies.bad = Some((commit, why));
                }
                copies.fetching = None;
                Err(why)
            }
        }
    }
}

/// Run `work` on a thread of its own: a big journal takes seconds to read, and the door answers
/// everyone on one. `turn` goes with the work, not with the caller, so a caller who goes away does
/// not free it.
pub(super) async fn apart<T: Send + 'static>(
    turn: OwnedSemaphorePermit,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Stop> {
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        work()
    })
    .await
    .map_err(|_| Stop::Broken)
}

/// The prompts that end in sending a tale, as this door describes them: the local door's words say
/// it publishes, and this one does not.
const REMOTE_PROMPTS: [(&str, &str); 3] = [
    (
        "new-tale",
        "Write a new tale with your assistant's help: it asks what the tale is about and who it \
         is for, shows related tales, offers questions, checks your text and sends it when you \
         say so, to wait for the journal's owner. Your words stay yours.",
    ),
    (
        "assist-tale",
        "Have your assistant draft a tale from what you tell it: it asks first, drafts the whole \
         tale without inventing anything about you, changes what you ask, and sends it when you \
         approve, to wait for the journal's owner, ending with a line that tells readers an \
         assistant drafted it and you approved it.",
    ),
    (
        "tell-a-tale",
        "Experimental. Tell a tale by speaking: the assistant tidies what you said \
         (punctuation, paragraphs, fillers) without changing your words, reads it back, and \
         sends it when you approve, to wait for the journal's owner, marked as spoken by you and \
         transcribed by an assistant.",
    ),
];

/// The MCP server behind sign-in: the reading tools and the prompts, and the tools that send a
/// tale to wait for the journal's owner; each after GitHub has said this person may read.
#[derive(Clone)]
pub struct Reading {
    library: Arc<Library>,
    tools: Arc<ToolRouter<Server>>,
    prompts: Arc<PromptRouter<Server>>,
    writing: Arc<Writing>,
    writes: Arc<ToolRouter<Writing>>,
}

impl Reading {
    pub fn new(library: Arc<Library>, writing: Writing) -> Self {
        Self {
            library,
            tools: Arc::new(Server::read_tools()),
            prompts: Arc::new(Server::prompt_router()),
            writing: Arc::new(writing),
            writes: Arc::new(Writing::router()),
        }
    }

    /// The copy this request may read, and its turn to read it.
    async fn open(
        &self,
        context: &RequestContext<RoleServer>,
    ) -> Result<(Arc<Copy>, OwnedSemaphorePermit), Stop> {
        let who = context
            .extensions
            .get::<hyper::http::request::Parts>()
            .and_then(|parts| parts.extensions.get::<Asking>())
            .cloned()
            .ok_or(Stop::SignedOut)?;
        // The whole of the wait, the question to GitHub included, is within the request time.
        let until = tokio::time::Instant::now() + self.library.limits.fetch_wait;
        let (commit, asked) = self.library.may_read(&who, false).await?;
        let copy = self.library.copy(&who, commit, asked, until).await?;
        let turn = self.library.reading_turn(until).await?;
        // The waiting may have outlasted GitHub's answer: it is asked again if so.
        self.library.may_read(&who, false).await?;
        Ok((copy, turn))
    }
}

fn cache_hints(context: &RequestContext<RoleServer>) -> bool {
    context
        .protocol_version()
        .is_some_and(|v| v >= ProtocolVersion::V_2026_07_28)
}

impl ServerHandler for Reading {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .build(),
        )
        .with_server_info(Implementation::new("agent-tale", env!("CARGO_PKG_VERSION")))
        .with_instructions(REMOTE_INSTRUCTIONS)
    }

    // The lists are the same for everyone and hold nothing of the journal's, so they ask GitHub
    // nothing.
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let hints = cache_hints(&context);
        let mut tools = self.tools.list_all();
        tools.extend(self.writes.list_all());
        tools.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(ListToolsResult {
            result_type: Some(ResultType::COMPLETE),
            tools,
            meta: None,
            next_cursor: None,
            ttl_ms: hints.then_some(0),
            cache_scope: hints.then_some(CacheScope::Public),
        })
    }

    async fn list_prompts(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let hints = cache_hints(&context);
        let mut prompts = self.prompts.list_all();
        for prompt in &mut prompts {
            if let Some((_, words)) = REMOTE_PROMPTS.iter().find(|(n, _)| *n == prompt.name) {
                prompt.description = Some((*words).to_owned());
            }
        }
        Ok(ListPromptsResult {
            result_type: Some(ResultType::COMPLETE),
            prompts,
            meta: None,
            next_cursor: None,
            ttl_ms: hints.then_some(0),
            cache_scope: hints.then_some(CacheScope::Public),
        })
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools
            .get(name)
            .or_else(|| self.writes.get(name))
            .cloned()
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // What sends and what waits has a way of its own: it takes its turns itself.
        if self.writes.get(&request.name).is_some() {
            let call = ToolCallContext::new(self.writing.as_ref(), request, context);
            return self.writes.call(call).await;
        }
        let answered = match self.open(&context).await {
            Ok((copy, turn)) => {
                let runtime = Handle::current();
                apart(turn, move || {
                    runtime.block_on(copy.server.call_tool(request, context))
                })
                .await
            }
            Err(stop) => Err(stop),
        };
        answered.unwrap_or_else(|stop| Ok(stop.result().into()))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        let answered = match self.open(&context).await {
            Ok((copy, turn)) => {
                let runtime = Handle::current();
                apart(turn, move || {
                    runtime.block_on(copy.server.get_prompt(request, context))
                })
                .await
            }
            Err(stop) => Err(stop),
        };
        answered.unwrap_or_else(|stop| {
            Err(ErrorData::invalid_request(
                stop.sentence(),
                Some(json!({ "code": stop.code() })),
            ))
        })
    }
}
