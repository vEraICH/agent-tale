//! `agent-tale`: build a journal into a website, or check it. The program is thin: it reads its
//! arguments, calls the library (`agent_tale_render::journal`), prints what happened to standard
//! error and sets the exit code: 0 done, 1 the journal has problems, 2 the command was used
//! wrongly. It holds no journal's words.

#![forbid(unsafe_code)]

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use agent_tale_render::journal::{self, Failure, Options, Problem, Summary};

const HELP: &str = "agent-tale: build a journal into a website, or check it.

Usage:
  agent-tale build [journal folder] [--theme <folder>] [--out <folder>] [--strict]
  agent-tale check [journal folder] [--theme <folder>] [--strict]
  agent-tale --help | --version

Commands:
  build    Check the journal, then write its site (into _site/, unless --out says where).
  check    Check the journal and report its problems. Writes nothing.

Options:
  --theme <folder>   Use this theme instead of the journal's own (theme/).
  --out <folder>     Write the site into this folder instead of _site/ (build only).
  --strict           Treat every warning as an error, for CI.
  --help             Show this help.
  --version          Show the version.

The journal folder is the current folder unless one is given; it must hold agent-tale.yaml.
Exit codes: 0 done, 1 the journal has problems, 2 the command was used wrongly.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Build,
    Check,
}

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Help,
    Version,
    Run(Command, PathBuf, Options),
}

/// Read the arguments, by hand. `Err` is what was used wrongly, in one line.
fn parse(args: &[String]) -> Result<Parsed, String> {
    let Some(first) = args.first() else {
        return Err("no command given".to_owned());
    };
    let command = match first.as_str() {
        "build" => Command::Build,
        "check" => Command::Check,
        "--help" | "-h" | "help" => return Ok(Parsed::Help),
        "--version" | "-V" => return Ok(Parsed::Version),
        other if other.starts_with('-') => return Err(format!("unknown option {other}")),
        other => return Err(format!("unknown command {other:?}")),
    };
    let mut folder: Option<PathBuf> = None;
    let mut options = Options::default();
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
            "--out" => return Err("--out is for build only: check writes nothing".to_owned()),
            "--strict" if inline.is_none() => options.strict = true,
            other if other.starts_with('-') => return Err(format!("unknown option {arg}")),
            _ if folder.is_some() => {
                return Err(format!("more than one journal folder given ({arg})"));
            }
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    Ok(Parsed::Run(
        command,
        folder.unwrap_or_else(|| PathBuf::from(".")),
        options,
    ))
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
        Err(wrong) => {
            eprintln!("agent-tale: {wrong} (see agent-tale --help)");
            return ExitCode::from(2);
        }
    };
    let out = Out::new();
    // The clock's one use: saying how long the build took. Nothing from it goes into a file.
    let started = Instant::now();
    let result = match command {
        Command::Build => journal::build(&folder, &options),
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
                Command::Build => eprintln!("The build stopped: {counts}. Nothing was written."),
                Command::Check => eprintln!("The check found {counts}."),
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
    let pages = plural(s.pages, "page", "pages");
    match command {
        Command::Build => eprintln!(
            "Built {tales} into {pages} ({}) in {}, with {warnings}, in {:.2} s.",
            plural(s.files, "file", "files"),
            s.out.display(),
            started.elapsed().as_secs_f64()
        ),
        Command::Check => eprintln!("Checked {tales} and {pages}: {warnings}."),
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
            (
                "check --out x",
                "--out is for build only: check writes nothing",
            ),
            ("build a b", "more than one journal folder given (b)"),
            ("build --strict=yes", "unknown option --strict=yes"),
        ] {
            assert_eq!(parse(&args(line)), Err(why.to_owned()), "{line}");
        }
    }
}
