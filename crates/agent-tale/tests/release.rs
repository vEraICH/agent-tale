//! The release's two scripts (rust-08a, D31), run as `.github/workflows/release.yml` runs them,
//! so they are tested without GitHub: `tools/release/check.sh`, which refuses a release that
//! should not be made, against a repository made here; and `tools/release/pack.sh`, with two
//! stand-in programs that only say their version.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("agent-tale-pack-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("programs")).unwrap_or_else(|e| panic!("{e}"));
        Self(dir)
    }
    /// A stand-in program that prints `said` for `--version`, the MCP one on standard error.
    fn program(&self, name: &str, said: &str) {
        let path = self.0.join("programs").join(name);
        let stream = if name == "agent-tale-mcp" { " >&2" } else { "" };
        fs::write(&path, format!("#!/bin/sh\necho '{said}'{stream}\n"))
            .unwrap_or_else(|e| panic!("{e}"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/pack.sh")
}

/// Run the script: its exit code and standard error.
fn pack(t: &Temp, version: &str) -> (i32, String) {
    let out = Command::new("bash")
        .arg(script())
        .arg(version)
        .arg(t.0.join("programs"))
        .arg("x86_64-unknown-linux-gnu")
        .arg(t.0.join("dist"))
        .env("RELEASE_COMMIT", COMMIT)
        .env_remove("GITHUB_ACTIONS")
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn run(dir: &Path, program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.status.success(),
        "{program} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn it_packs_the_two_programs_the_licence_and_a_readme_with_their_checksum() {
    let t = Temp::new("good");
    t.program("agent-tale", "agent-tale 1.2.3");
    t.program("agent-tale-mcp", "agent-tale-mcp 1.2.3");
    let (code, err) = pack(&t, "1.2.3");
    assert_eq!(code, 0, "{err}");
    let dist = t.0.join("dist");
    let name = "agent-tale-1.2.3-x86_64-unknown-linux-gnu";
    let sums = fs::read_to_string(dist.join("SHA256SUMS")).unwrap_or_else(|e| panic!("{e}"));
    let line = format!("  {name}.tar.gz\n");
    assert!(
        sums.ends_with(&line) && sums.len() == 64 + line.len(),
        "{sums:?}"
    );
    // The checksum file checks, the way a reader checks it.
    let checker = if Command::new("sha256sum").arg("--version").output().is_ok() {
        ("sha256sum", vec!["-c", "SHA256SUMS"])
    } else {
        ("shasum", vec!["-a", "256", "-c", "SHA256SUMS"])
    };
    assert!(run(&dist, checker.0, &checker.1).contains(": OK"));
    let mut listed: Vec<String> = run(&dist, "tar", &["-tzf", &format!("{name}.tar.gz")])
        .lines()
        .map(str::to_owned)
        .collect();
    listed.sort();
    assert_eq!(
        listed,
        [
            format!("{name}/"),
            format!("{name}/LICENSE"),
            format!("{name}/README"),
            format!("{name}/agent-tale"),
            format!("{name}/agent-tale-mcp"),
        ]
    );
    run(&dist, "tar", &["-xzf", &format!("{name}.tar.gz")]);
    let readme =
        fs::read_to_string(dist.join(name).join("README")).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        readme.contains(&format!(
            "Packed by hand, not by the release workflow, from commit {COMMIT}"
        )),
        "{readme}"
    );
    assert!(readme.contains(&format!(
        "gh attestation verify {name}.tar.gz --repo vEraICH/agent-tale"
    )));
    let program = dist.join(name).join("agent-tale");
    let mode = fs::metadata(&program)
        .map(|m| m.permissions().mode())
        .unwrap_or_default();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn it_refuses_a_missing_program_a_bad_version_and_a_version_the_programs_do_not_say() {
    let t = Temp::new("bad");
    t.program("agent-tale", "agent-tale 0.1.0");
    let (code, err) = pack(&t, "0.1.0");
    assert_eq!(code, 1);
    assert!(
        err.contains("agent-tale-mcp is missing (or cannot be run): build both programs first"),
        "{err}"
    );
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    for bad in [
        "0.1",
        "v0.1.0",
        "0.1.0-rc.1",
        "0.1.0\n",
        "",
        "1.2.3.4",
        "0.1.0; rm -rf /",
    ] {
        let (code, err) = pack(&t, bad);
        assert_eq!(code, 1, "{bad:?}");
        assert!(
            err.contains("the version must be three numbers with dots"),
            "{bad:?}: {err}"
        );
    }
    let (code, err) = pack(&t, "0.2.0");
    assert_eq!(code, 1);
    assert!(
        err.contains("says 'agent-tale 0.1.0', not 'agent-tale 0.2.0'"),
        "{err}"
    );
    t.program("agent-tale-mcp", "agent-tale-mcp 0.0.9");
    let (code, err) = pack(&t, "0.1.0");
    assert_eq!(code, 1);
    assert!(
        err.contains("says 'agent-tale-mcp 0.0.9', not 'agent-tale-mcp 0.1.0'"),
        "{err}"
    );
    assert!(!t.0.join("dist").exists(), "nothing written on a refusal");
}

/// With GNU tar (the release's runner), the same programs and commit make the same bytes. Other
/// tars keep each file's time, so this is checked only where GNU tar is.
#[test]
fn with_gnu_tar_the_archive_is_the_same_bytes_every_time() {
    let gnu = Command::new("tar")
        .arg("--version")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("GNU tar"));
    if !gnu {
        return;
    }
    let t = Temp::new("same");
    t.program("agent-tale", "agent-tale 0.1.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    let archive =
        t.0.join("dist/agent-tale-0.1.0-x86_64-unknown-linux-gnu.tar.gz");
    assert_eq!(pack(&t, "0.1.0").0, 0);
    let first = fs::read(&archive).unwrap_or_else(|e| panic!("{e}"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert_eq!(pack(&t, "0.1.0").0, 0);
    assert_eq!(first, fs::read(&archive).unwrap_or_else(|e| panic!("{e}")));
}

// ─── check.sh ───

/// A repository with one commit and these tags, for `check.sh` to look at.
fn repository(t: &Temp, tags: &[&str]) -> PathBuf {
    let repo = t.0.join("repo");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args([
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
            ])
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    fs::create_dir_all(&repo).unwrap_or_else(|e| panic!("{e}"));
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "one"]);
    for tag in tags {
        git(&["tag", tag]);
    }
    repo
}

/// Run `check.sh` with this version and ref: its exit code and standard error.
fn check(repo: &Path, version: &str, git_ref: &str) -> (i32, String) {
    let out = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/check.sh"))
        .arg(repo)
        .env("VERSION", version)
        .env("GITHUB_REF", git_ref)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

const MAIN: &str = "refs/heads/main";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn check_passes_a_new_version_from_main_that_the_crates_have() {
    let t = Temp::new("check-good");
    let repo = repository(&t, &["v0.0.1", &format!("v{VERSION}-rc"), "other"]);
    let (code, err) = check(&repo, VERSION, MAIN);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn check_refuses_another_ref_a_bad_version_another_version_and_a_tag_that_exists() {
    let t = Temp::new("check-bad");
    let repo = repository(&t, &[&format!("v{VERSION}")]);
    for git_ref in [
        "refs/heads/develop",
        "refs/heads/main-2",
        "refs/tags/v0.1.0",
        "refs/pull/1/merge",
        "",
    ] {
        let (code, err) = check(&repo, VERSION, git_ref);
        assert_eq!(code, 1, "{git_ref}");
        assert!(
            err.contains(&format!(
                "a release is made from main only; this run is from '{git_ref}'"
            )),
            "{err}"
        );
    }
    for bad in [
        "0.1",
        "v0.1.0",
        "0.1.0-rc.1",
        "0.1.0 ",
        "",
        "1.2.3.4",
        "$(id)",
        "0.1.0\nx",
    ] {
        let (code, err) = check(&repo, bad, MAIN);
        assert_eq!(code, 1, "{bad:?}");
        assert!(
            err.contains("the version must be three numbers with dots"),
            "{bad:?}: {err}"
        );
    }
    let (code, err) = check(&repo, "9.9.9", MAIN);
    assert_eq!(code, 1);
    assert!(
        err.contains(&format!(
            "crates/agent-tale/Cargo.toml is at '{VERSION}', not '9.9.9'"
        )),
        "{err}"
    );
    let (code, err) = check(&repo, VERSION, MAIN);
    assert_eq!(code, 1);
    assert!(
        err.contains(&format!("the tag v{VERSION} exists already")),
        "{err}"
    );
    // A repository that cannot be reached stops it too: never read as "no such tag".
    let (code, _) = check(&t.0.join("no-such-repo"), VERSION, MAIN);
    assert_ne!(code, 0);
}
