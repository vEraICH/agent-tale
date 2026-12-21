//! `agent-tale`: build a journal into a website, or check it, or make a new one. The program is
//! thin: it reads its
//! arguments, calls the library (`agent_tale_render::journal`), prints what happened to standard
//! error and sets the exit code: 0 done, 1 the journal has problems, 2 the command was used
//! wrongly. It holds no journal's words.

#![forbid(unsafe_code)]

mod new;

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use agent_tale_render::dev::{self, Dev, Event, StartError};
use agent_tale_render::journal::{self, Failure, Options, Problem, Summary};

const HELP: &str = "agent-tale: build a journal into a website, or check it, or make a new one.

Usage:
  agent-tale new   <folder> [--title <text>] [--author <name>] [--style modern|news|diary]
                   [--language en|th]
  agent-tale build [journal folder] [--theme <folder>] [--out <folder>] [--strict]
  agent-tale check [journal folder] [--theme <folder>] [--strict]
  agent-tale dev   [journal folder] [--theme <folder>] [--port <number>]
  agent-tale --help | --version

Commands:
  new      Make a journal in a folder that is missing or empty: its settings, you and an
           assistant as authors, and a welcome tale. It never writes over anything.
  build    Check the journal, then write its site (into _site/, unless --out says where).
  check    Check the journal and report its problems. Writes nothing.
  dev      Show the journal on this machine, drafts included, at http://127.0.0.1:4321/,
           and refresh it when a file changes. Writes nothing. Ctrl-C stops it.

Options:
  --title <text>     The new journal's title (new only; the folder's name, made readable, unless given).
  --author <name>    Your name, as the new journal's first author (new only; \"Your Name\" unless given).
  --style <word>     The built-in theme's style: modern (the default), news or diary (new only).
  --language <word>  The journal's language: en (the default) or th (new only).
  --theme <folder>   Use this theme instead of the journal's own (theme/).
  --out <folder>     Write the site into this folder instead of _site/ (build only).
  --strict           Treat every warning as an error, for CI (build and check).
  --port <number>    The port dev listens on, on this machine only (4321 unless given).
  --help             Show this help.
  --version          Show the version.

The journal folder is the current folder unless one is given; it must hold agent-tale.yaml.
Exit codes: 0 done, 1 the journal has problems, 2 the command was used wrongly.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Build,
    Check,
    Dev,
}

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Help,
    Version,
    Run(Command, PathBuf, Options),
    Dev(PathBuf, Options, u16),
    New(new::Request),
}

/// Read the arguments, by hand. `Err` is what was used wrongly, in one line.
fn parse(args: &[String]) -> Result<Parsed, String> {
    let Some(first) = args.first() else {
        return Err("no command given".to_owned());
    };
    let command = match first.as_str() {
        "build" => Command::Build,
        "check" => Command::Check,
        "dev" => Command::Dev,
        "new" => {
            if args[1..].iter().any(|a| a == "--help" || a == "-h") {
                return Ok(Parsed::Help);
            }
            return new::parse(&args[1..]).map(Parsed::New);
        }
        "--help" | "-h" | "help" => return Ok(Parsed::Help),
        "--version" | "-V" => return Ok(Parsed::Version),
        other if other.starts_with('-') => return Err(format!("unknown option {other}")),
        other => return Err(format!("unknown command {other:?}")),
    };
    let mut folder: Option<PathBuf> = None;
    let mut options = Options::default();
    let mut port = dev::DEFAULT_PORT;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_owned())),
            _ => (arg.as_str(), None),
        };
        let mut value = |name: &str| -> Result<PathBuf, String> {
            let v = inline.clone().or_else(|| rest.next().cloned());
            match v {
                Some(v) if !v.is_empty() && !v.starts_with("--") => Ok(PathBuf::from(v)),
                _ => Err(format!("{name} needs a folder after it")),
            }
        };
        match name {
            "--help" | "-h" => return Ok(Parsed::Help),
            "--theme" => options.theme = Some(value("--theme")?),
            "--out" if command == Command::Build => options.out = Some(value("--out")?),
            "--out" => return Err("--out is for build only".to_owned()),
            "--strict" if inline.is_none() && command != Command::Dev => options.strict = true,
            "--port" if command == Command::Dev => {
                let v = inline
                    .clone()
                    .or_else(|| rest.next().cloned())
                    .unwrap_or_default();
                port =
                    v.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| {
                        format!("--port needs a number from 1 to 65535, not {v:?}")
                    })?;
            }
            other if other.starts_with('-') => return Err(format!("unknown option {arg}")),
            _ if folder.is_some() => {
                return Err(format!("more than one journal folder given ({arg})"));
            }
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    Ok(match command {
        Command::Dev => Parsed::Dev(folder, options, port),
        _ => Parsed::Run(command, folder, options),
    })
}

/// How messages look: with colour only when standard error is a terminal and `NO_COLOR` is not
/// set.
struct Out {
    colour: bool,
}

impl Out {
    fn new() -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Self {
            colour: std::io::stderr().is_terminal() && !no_color,
        }
    }

    fn label(&self, word: &str, code: &str) -> String {
        if self.colour {
            format!("\u{1b}[{code}m{word}\u{1b}[0m")
        } else {
            word.to_owned()
        }
    }

    fn problems(&self, kind: &str, problems: &[Problem]) {
        let label = if kind == "error" {
            self.label("error", "1;31")
        } else {
            self.label("warning", "1;33")
        };
        for p in problems {
            eprintln!("{label}: {p}");
        }
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, folder, options) = match parse(&args) {
        Ok(Parsed::Help) => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Version) => {
            println!("agent-tale {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Run(command, folder, options)) => (command, folder, options),
        Ok(Parsed::Dev(folder, options, port)) => return run_dev(&folder, options, port),
        Ok(Parsed::New(request)) => return run_new(&request),
        Err(wrong) => {
            eprintln!("agent-tale: {wrong} (see agent-tale --help)");
            return ExitCode::from(2);
        }
    };
    let out = Out::new();
    // The clock's one use: saying how long the build took. Nothing from it goes into a file.
    let started = Instant::now();
    let result = match command {
        Command::Build | Command::Dev => journal::build(&folder, &options),
        Command::Check => journal::check(&folder, &options),
    };
    match result {
        Ok(summary) => {
            out.problems("warning", &summary.warnings);
            done(command, &summary, started);
            ExitCode::SUCCESS
        }
        Err(Failure::NotAJournal(why)) => {
            eprintln!("agent-tale: {why}");
            ExitCode::from(2)
        }
        Err(Failure::Problems(report)) => {
            out.problems("error", &report.errors);
            out.problems("warning", &report.warnings);
            let counts = format!(
                "{} and {}",
                plural(report.errors.len(), "error", "errors"),
                plural(report.warnings.len(), "warning", "warnings")
            );
            match command {
                Command::Check => eprintln!("The check found {counts}."),
                _ => eprintln!("The build stopped: {counts}. Nothing was written."),
            }
            ExitCode::from(1)
        }
    }
}

fn done(command: Command, s: &Summary, started: Instant) {
    let warnings = match s.warnings.len() {
        0 => "no warnings".to_owned(),
        n => plural(n, "warning", "warnings"),
    };
    let tales = plural(s.tales, "tale", "tales");
    let pages = pages_and_redirects(s);
    if let Some(line) = own_pages_line(s) {
        eprintln!("{line}");
    }
    if command == Command::Check {
        eprintln!("{}", theme_line(s));
    }
    match command {
        // "Checked 10 tales, 42 pages and 31 redirects".
        Command::Check if s.redirects > 0 => eprintln!("Checked {tales}, {pages}: {warnings}."),
        Command::Check => eprintln!("Checked {tales} and {pages}: {warnings}."),
        _ => eprintln!(
            "Built {tales} into {pages} ({}) in {}, with {warnings}, in {:.2} s.",
            plural(s.files, "file", "files"),
            s.out.display(),
            started.elapsed().as_secs_f64()
        ),
    }
}

/// "2 of the journal's own pages in public/ go out without the security header: a.html,
/// b/c.html." None when there are none. Not a warning: the files are the owner's own.
fn own_pages_line(s: &Summary) -> Option<String> {
    let (n, pages) = (s.own_pages.len(), s.own_pages.join(", "));
    match n {
        0 => None,
        1 => Some(format!(
            "1 of the journal's own pages in public/ goes out as it is, without the security header: {pages}."
        )),
        _ => Some(format!(
            "{n} of the journal's own pages in public/ go out as they are, without the security header: {pages}."
        )),
    }
}

/// "Theme: front-desk 1.0.0, which runs 4 script files."
fn theme_line(s: &Summary) -> String {
    let scripts = match s.theme.scripts {
        0 => "no script files".to_owned(),
        n => plural(n, "script file", "script files"),
    };
    format!(
        "Theme: {} {}, which runs {scripts}.",
        s.theme.name, s.theme.version
    )
}

/// "42 pages", or "42 pages and 31 redirects" when there are redirects.
fn pages_and_redirects(s: &Summary) -> String {
    let pages = plural(s.pages, "page", "pages");
    match s.redirects {
        0 => pages,
        n => format!("{pages} and {}", plural(n, "redirect", "redirects")),
    }
}

/// `agent-tale new`: make the journal, then say what was made and what to do next.
fn run_new(request: &new::Request) -> ExitCode {
    match new::make(request) {
        Ok(made) => {
            let folder = made.folder.display().to_string();
            let shown = if folder.contains([' ', '\'', '"']) {
                format!("\"{folder}\"")
            } else {
                folder.clone()
            };
            eprintln!("Made a journal in {folder}:");
            for file in &made.files {
                eprintln!("  {file}");
            }
            eprintln!();
            eprintln!("Next:");
            eprintln!("  cd {shown}");
            eprintln!("  agent-tale dev");
            eprintln!();
            eprintln!(
                "It has no address yet, so the build will say so. When you publish it, put its address in the address line of agent-tale.yaml."
            );
            eprintln!(
                "To let an assistant write through the door: agent-tale-mcp {shown} --as assistant (see docs/door.md)."
            );
            if !made.author_given {
                eprintln!("Put your own name in {}.", made.author_file);
            }
            ExitCode::SUCCESS
        }
        Err(new::Refused::Usage(why)) => {
            eprintln!("agent-tale: {why} (see agent-tale --help)");
            ExitCode::from(2)
        }
        Err(new::Refused::Failed { written, why }) => {
            eprintln!("agent-tale: {why}");
            if written.is_empty() {
                eprintln!("No file was written.");
            } else {
                eprintln!(
                    "Written before it stopped, in {}: {}. Nothing was deleted.",
                    request.folder.display(),
                    written.join(", ")
                );
            }
            ExitCode::from(1)
        }
    }
}

/// `agent-tale dev`: start, say where, then one line per rebuild until Ctrl-C.
fn run_dev(folder: &std::path::Path, options: Options, port: u16) -> ExitCode {
    let out = Out::new();
    let on_event = move |event: Event| match event {
        Event::Built {
            number,
            summary,
            changed,
            took,
        } => {
            let warnings = match summary.warnings.len() {
                0 => "no warnings".to_owned(),
                n => plural(n, "warning", "warnings"),
            };
            match changed {
                None => {
                    out.problems("warning", &summary.warnings);
                    eprintln!(
                        "Built {} into {}, drafts included (build {number}), with {warnings}, in {:.2} s.",
                        plural(summary.tales, "tale", "tales"),
                        pages_and_redirects(&summary),
                        took.as_secs_f64()
                    );
                }
                Some(changed) => eprintln!(
                    "{changed} changed: rebuilt (build {number}) in {:.2} s, with {warnings}.",
                    took.as_secs_f64()
                ),
            }
        }
        Event::Failed {
            report,
            changed,
            took: _,
            serving,
        } => {
            out.problems("error", &report.errors);
            let count = plural(report.errors.len(), "error", "errors");
            let still = match serving {
                Some(n) => format!("still showing build {n}"),
                None => "showing the problems until they are fixed".to_owned(),
            };
            match changed {
                Some(changed) => eprintln!("{changed} changed: the journal has {count}; {still}."),
                None => eprintln!("The journal has {count}; {still}."),
            }
        }
    };
    let dev = match Dev::start(folder, options, port, on_event) {
        Ok(dev) => dev,
        Err(StartError::NotAJournal(why)) => {
            eprintln!("agent-tale: {why}");
            return ExitCode::from(2);
        }
        Err(StartError::PortInUse(port)) => {
            eprintln!(
                "agent-tale: port {port} is already in use on this machine; choose another with --port, such as --port {}",
                port.wrapping_add(1).max(1024)
            );
            return ExitCode::from(2);
        }
        Err(StartError::Io(e)) => {
            eprintln!("agent-tale: could not listen on this machine: {e}");
            return ExitCode::from(1);
        }
    };
    eprintln!(
        "Open http://{}/ to see the journal. Press Ctrl-C to stop.",
        dev.address()
    );
    match dev.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("agent-tale: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_arguments_are_read_by_hand() {
        let run = |cmd, folder: &str, theme: Option<&str>, out: Option<&str>, strict| {
            Ok(Parsed::Run(
                cmd,
                PathBuf::from(folder),
                Options {
                    theme: theme.map(PathBuf::from),
                    out: out.map(PathBuf::from),
                    strict,
                    drafts: false,
                },
            ))
        };
        assert_eq!(
            parse(&args("build")),
            run(Command::Build, ".", None, None, false)
        );
        assert_eq!(
            parse(&args("build j --theme t --out=o --strict")),
            run(Command::Build, "j", Some("t"), Some("o"), true)
        );
        assert_eq!(
            parse(&args("check --strict j")),
            run(Command::Check, "j", None, None, true)
        );
        assert_eq!(
            parse(&args("dev j --port 8080 --theme t")),
            Ok(Parsed::Dev(
                PathBuf::from("j"),
                Options {
                    theme: Some(PathBuf::from("t")),
                    ..Options::default()
                },
                8080
            ))
        );
        assert_eq!(
            parse(&args("dev")),
            Ok(Parsed::Dev(PathBuf::from("."), Options::default(), 4321))
        );
        assert_eq!(parse(&args("--help")), Ok(Parsed::Help));
        assert_eq!(parse(&args("build --help")), Ok(Parsed::Help));
        assert_eq!(parse(&args("--version")), Ok(Parsed::Version));
    }

    #[test]
    fn wrong_use_is_one_line() {
        for (line, why) in [
            ("", "no command given"),
            ("serve", "unknown command \"serve\""),
            ("--verbose", "unknown option --verbose"),
            ("build --fast", "unknown option --fast"),
            ("build --theme", "--theme needs a folder after it"),
            ("build --theme --strict", "--theme needs a folder after it"),
            ("check --out x", "--out is for build only"),
            ("dev --out x", "--out is for build only"),
            ("dev --strict", "unknown option --strict"),
            (
                "dev --port 99999",
                "--port needs a number from 1 to 65535, not \"99999\"",
            ),
            (
                "dev --port",
                "--port needs a number from 1 to 65535, not \"\"",
            ),
            ("build a b", "more than one journal folder given (b)"),
            ("build --strict=yes", "unknown option --strict=yes"),
        ] {
            assert_eq!(parse(&args(line)), Err(why.to_owned()), "{line}");
        }
    }
}
