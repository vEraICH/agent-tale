//! The release's scripts (rust-08a and rust-08b, D31), run as `.github/workflows/release.yml`
//! runs them, so they are tested without GitHub, on the Mac and on Linux:
//! - `tools/release/check.sh`, which refuses a release that should not be made, against a
//!   repository made here, for a release and for a rehearsal;
//! - `tools/release/pack.sh`, with two stand-in programs that only say their version;
//! - `tools/release/gather.sh`, which puts the systems' archives together under one SHA256SUMS;
//! - `tools/release/try.sh`, which tries an archive of the real programs as a person would.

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
    pack_for(t, version, "x86_64-unknown-linux-musl", "dist")
}

fn pack_for(t: &Temp, version: &str, target: &str, out: &str) -> (i32, String) {
    let out = Command::new("bash")
        .arg(script())
        .arg(version)
        .arg(t.0.join("programs"))
        .arg(target)
        .arg(t.0.join(out))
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
    let name = "agent-tale-1.2.3-x86_64-unknown-linux-musl";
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
    assert!(
        readme.contains("  sha256sum -c --ignore-missing SHA256SUMS\n"),
        "{readme}"
    );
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

/// With GNU tar (the Linux runner) and with bsdtar (macOS's, the Mac runner), the same programs
/// and commit make the same bytes, though the files' own times differ. Another tar is not used
/// by the release, so this is checked only where one of these two is.
#[test]
fn with_gnu_tar_or_bsdtar_the_archive_is_the_same_bytes_every_time() {
    let tar = Command::new("tar")
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    if !tar.contains("GNU tar") && !tar.contains("bsdtar") {
        return;
    }
    let t = Temp::new("same");
    t.program("agent-tale", "agent-tale 0.1.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    let archive =
        t.0.join("dist/agent-tale-0.1.0-x86_64-unknown-linux-musl.tar.gz");
    assert_eq!(pack(&t, "0.1.0").0, 0);
    let first = fs::read(&archive).unwrap_or_else(|e| panic!("{e}"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    // A program's own time changes: the archive does not.
    t.program("agent-tale", "agent-tale 0.1.0");
    assert_eq!(pack(&t, "0.1.0").0, 0);
    assert_eq!(first, fs::read(&archive).unwrap_or_else(|e| panic!("{e}")));
    // Every entry is owned by root, in the same order.
    let listed = run(
        &t.0.join("dist"),
        "tar",
        &["-tvzf", "agent-tale-0.1.0-x86_64-unknown-linux-musl.tar.gz"],
    );
    let names: Vec<&str> = listed
        .lines()
        .filter_map(|l| l.split_whitespace().last())
        .collect();
    assert_eq!(
        names,
        [
            "agent-tale-0.1.0-x86_64-unknown-linux-musl/",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl/LICENSE",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl/README",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl/agent-tale",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl/agent-tale-mcp",
        ],
        "{listed}"
    );
    // bsdtar shows the owner as root, GNU tar (with --numeric-owner) as 0/0.
    assert!(
        listed
            .lines()
            .all(|l| l.contains(" root ") || l.contains(" 0/0 ")),
        "{listed}"
    );
}

#[test]
fn a_mac_archive_is_named_for_its_target_and_says_how_a_mac_checks_it() {
    let t = Temp::new("mac");
    t.program("agent-tale", "agent-tale 0.1.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    let (code, err) = pack_for(&t, "0.1.0", "aarch64-apple-darwin", "dist");
    assert_eq!(code, 0, "{err}");
    let name = "agent-tale-0.1.0-aarch64-apple-darwin";
    let sums = fs::read_to_string(t.0.join("dist/SHA256SUMS")).unwrap_or_else(|e| panic!("{e}"));
    assert!(sums.ends_with(&format!("  {name}.tar.gz\n")), "{sums}");
    run(
        &t.0.join("dist"),
        "tar",
        &["-xzf", &format!("{name}.tar.gz")],
    );
    let readme = fs::read_to_string(t.0.join("dist").join(name).join("README"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(readme.starts_with("Agent-Tale 0.1.0, for aarch64-apple-darwin."));
    assert!(
        readme.contains("  shasum -a 256 -c --ignore-missing SHA256SUMS\n"),
        "{readme}"
    );
}

// ─── gather.sh ───

/// The release's three targets (rust-08c): Linux on x86-64 and on ARM, static, and the Mac.
const LINUX: &str = "x86_64-unknown-linux-musl";
const ARM: &str = "aarch64-unknown-linux-musl";
const MAC: &str = "aarch64-apple-darwin";
const ALL: [&str; 3] = [LINUX, ARM, MAC];

/// The three systems' builds, as the workflow hands them to `gather`: `builds/build-<target>/`.
fn builds(t: &Temp) -> PathBuf {
    t.program("agent-tale", "agent-tale 0.1.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    for target in ALL {
        let (code, err) = pack_for(t, "0.1.0", target, &format!("builds/build-{target}"));
        assert_eq!(code, 0, "{err}");
    }
    t.0.join("builds")
}

fn gather(t: &Temp, out: &str, targets: &[&str]) -> (i32, String) {
    let out = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/gather.sh"))
        .arg("0.1.0")
        .arg(t.0.join("builds"))
        .arg(t.0.join(out))
        .args(targets)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn gather_makes_one_sha256sums_for_the_three_systems_archives() {
    let t = Temp::new("gather");
    builds(&t);
    let (code, err) = gather(&t, "release", &ALL);
    assert_eq!(code, 0, "{err}");
    let release = t.0.join("release");
    let mut held: Vec<String> = fs::read_dir(&release)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    held.sort();
    assert_eq!(
        held,
        [
            "SHA256SUMS",
            "agent-tale-0.1.0-aarch64-apple-darwin.tar.gz",
            "agent-tale-0.1.0-aarch64-unknown-linux-musl.tar.gz",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl.tar.gz",
        ]
    );
    let sums = fs::read_to_string(release.join("SHA256SUMS")).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<&str> = sums.lines().filter_map(|l| l.split("  ").nth(1)).collect();
    assert_eq!(
        names,
        [
            "agent-tale-0.1.0-aarch64-apple-darwin.tar.gz",
            "agent-tale-0.1.0-aarch64-unknown-linux-musl.tar.gz",
            "agent-tale-0.1.0-x86_64-unknown-linux-musl.tar.gz",
        ]
    );
    // Each line is the archive's own checksum, as its build gave it.
    for target in ALL {
        let own = fs::read_to_string(t.0.join(format!("builds/build-{target}/SHA256SUMS")))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(sums.contains(&own), "{target}: {own} not in {sums}");
    }
    let checker = if Command::new("sha256sum").arg("--version").output().is_ok() {
        ("sha256sum", vec!["-c", "SHA256SUMS"])
    } else {
        ("shasum", vec!["-a", "256", "-c", "SHA256SUMS"])
    };
    assert_eq!(
        run(&release, checker.0, &checker.1).matches(": OK").count(),
        3
    );
}

#[test]
fn gather_refuses_a_missing_or_extra_build_a_changed_archive_and_a_stray_file() {
    let t = Temp::new("gather-bad");
    let builds = builds(&t);
    // One build missing from what is named, or one more than is named.
    let (code, err) = gather(&t, "out", &[LINUX, ARM, MAC, "x86_64-apple-darwin"]);
    assert_eq!(code, 1);
    assert!(err.contains("not build-x86_64-unknown-linux-musl build-aarch64-unknown-linux-musl build-aarch64-apple-darwin build-x86_64-apple-darwin"), "{err}");
    let (code, err) = gather(&t, "out", &[LINUX, MAC]);
    assert_eq!(code, 1);
    assert!(
        err.contains("not build-x86_64-unknown-linux-musl build-aarch64-apple-darwin"),
        "{err}"
    );
    // An archive that does not match its own checksum.
    let mac = builds.join(format!("build-{MAC}/agent-tale-0.1.0-{MAC}.tar.gz"));
    let good = fs::read(&mac).unwrap_or_else(|e| panic!("{e}"));
    let mut changed = good.clone();
    changed.push(0);
    fs::write(&mac, &changed).unwrap_or_else(|e| panic!("{e}"));
    let (code, err) = gather(&t, "out", &ALL);
    assert_eq!(code, 1);
    assert!(err.contains("does not match its SHA256SUMS"), "{err}");
    fs::write(&mac, &good).unwrap_or_else(|e| panic!("{e}"));
    // A file more than the archive and its SHA256SUMS.
    let stray = builds.join(format!("build-{LINUX}/extra"));
    fs::write(&stray, "x").unwrap_or_else(|e| panic!("{e}"));
    let (code, err) = gather(&t, "out", &ALL);
    assert_eq!(code, 1);
    assert!(
        err.contains("not agent-tale-0.1.0-x86_64-unknown-linux-musl.tar.gz and SHA256SUMS"),
        "{err}"
    );
    fs::remove_file(&stray).unwrap_or_else(|e| panic!("{e}"));
    assert!(!t.0.join("out").exists(), "nothing written on a refusal");
    // It never writes over a folder that is there.
    fs::create_dir_all(t.0.join("out")).unwrap_or_else(|e| panic!("{e}"));
    let (code, err) = gather(&t, "out", &ALL);
    assert_eq!(code, 1);
    assert!(err.contains("exists already"), "{err}");
}

// ─── try.sh ───

/// The target this test was built for, where the release has one or try.sh knows it. On Linux
/// that is musl when the tests run with `--target <arch>-unknown-linux-musl`, as the release
/// workflow runs them, and the glibc target in a plain `cargo test`.
fn host_target() -> Option<&'static str> {
    let musl = cfg!(target_env = "musl");
    match (std::env::consts::OS, std::env::consts::ARCH, musl) {
        ("macos", "aarch64", _) => Some(MAC),
        ("linux", "x86_64", true) => Some(LINUX),
        ("linux", "x86_64", false) => Some("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64", true) => Some(ARM),
        ("linux", "aarch64", false) => Some("aarch64-unknown-linux-gnu"),
        _ => None,
    }
}

fn try_archive(archive: &Path, version: &str, target: &str) -> (i32, String) {
    let out = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/try.sh"))
        .arg(archive)
        .arg(version)
        .arg(target)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn try_runs_an_archive_of_the_real_programs_as_a_person_would() {
    let Some(target) = host_target() else {
        return;
    };
    // The two programs, built beside this test by `cargo test --workspace`.
    let programs = Path::new(env!("CARGO_BIN_EXE_agent-tale"))
        .parent()
        .unwrap_or_else(|| panic!("no folder"))
        .to_path_buf();
    assert!(
        programs.join("agent-tale-mcp").is_file(),
        "agent-tale-mcp is not built: run the tests with --workspace"
    );
    let t = Temp::new("try");
    let version = env!("CARGO_PKG_VERSION");
    let out = Command::new("bash")
        .arg(script())
        .arg(version)
        .arg(&programs)
        .arg(target)
        .arg(t.0.join("dist"))
        .env("RELEASE_COMMIT", COMMIT)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let archive =
        t.0.join(format!("dist/agent-tale-{version}-{target}.tar.gz"));
    let (code, said) = try_archive(&archive, version, target);
    assert_eq!(code, 0, "{said}");
    for line in [
        format!("try.sh: in a fresh folder: agent-tale {version}"),
        "try.sh: in a fresh folder: agent-tale new try made a journal".to_owned(),
        "try.sh: in a fresh folder: agent-tale build try: Built 1 tale".to_owned(),
        "try.sh: in a fresh folder: agent-tale-mcp try --as assistant answered initialize"
            .to_owned(),
        format!(
            "works on {}.",
            if target == MAC {
                "Darwin arm64".to_owned()
            } else {
                format!("Linux {}", std::env::consts::ARCH)
            }
        ),
    ] {
        assert!(said.contains(&line), "{line:?} missing:\n{said}");
    }
    // The remote door's check (rust-07b, rust-07c1): it passed, the made-up account's line
    // included, or, where GitHub cannot be asked, a loud skip.
    assert!(
        (said.contains("agent-tale-mcp --remote-check: ok     GitHub answered: 200")
            && said
                .contains("agent-tale-mcp --remote-check: ok     ghost is GitHub account 10137"))
            || said.contains("try.sh: SKIPPED: agent-tale-mcp --remote-check did not pass"),
        "{said}"
    );
    if target.ends_with("-linux-musl") {
        for program in ["agent-tale", "agent-tale-mcp"] {
            assert!(
                said.contains(&format!(
                    "try.sh: {program}: static (readelf: no INTERP header, no NEEDED library)"
                )),
                "{said}"
            );
        }
        // Run in an empty root where this may use chroot; skipped, and saying so, where not.
        let ran = said.contains(
            "in an empty root: agent-tale-mcp /work/try --as assistant answered initialize",
        ) && said.contains("nothing else was needed, and nothing else appeared.");
        assert!(
            ran || said.contains("try.sh: SKIPPED: the empty-root check needs root"),
            "{said}"
        );
    }
    if target == MAC {
        assert!(
            said.contains("agent-tale: codesign -v passes; lipo -archs says arm64; it needs macOS 11.0 or later"),
            "{said}"
        );
        assert!(
            said.contains("agent-tale-mcp: codesign -v passes; lipo -archs says arm64; it needs macOS 11.0 or later"),
            "{said}"
        );
    }
    // The same archive, said to be for another system, is refused before it is run.
    let other = if target == MAC { LINUX } else { MAC };
    let renamed =
        t.0.join(format!("dist/agent-tale-{version}-{other}.tar.gz"));
    fs::copy(&archive, &renamed).unwrap_or_else(|e| panic!("{e}"));
    let (code, said) = try_archive(&renamed, version, other);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains(&format!("an archive for {other} is tried on")),
        "{said}"
    );
}

/// A program that loads shared libraries, under a static target's name, is refused before it is
/// run: here, the system's own `/bin/sh` (dynamically linked on the Linux this runs on).
#[test]
fn try_refuses_a_musl_archive_whose_programs_are_not_static() {
    let target = match host_target() {
        Some(t) if t.contains("-linux-") => t.replace("-gnu", "-musl"),
        _ => return,
    };
    let sh = Path::new("/bin/sh");
    let headers = Command::new("readelf")
        .args(["-lW", "/bin/sh"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    if !headers.contains("INTERP") {
        // No dynamic /bin/sh to stand in: nothing to try here.
        eprintln!("skipped: /bin/sh is not dynamically linked here");
        return;
    }
    let t = Temp::new("try-dynamic");
    let name = format!("agent-tale-0.1.0-{target}");
    let folder = t.0.join("stage").join(&name);
    fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
    for program in ["agent-tale", "agent-tale-mcp"] {
        fs::copy(sh, folder.join(program)).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(folder.join("LICENSE"), "MIT").unwrap_or_else(|e| panic!("{e}"));
    fs::write(folder.join("README"), "Agent-Tale").unwrap_or_else(|e| panic!("{e}"));
    let archive = t.0.join(format!("{name}.tar.gz"));
    run(
        &t.0.join("stage"),
        "tar",
        &["-czf", &archive.to_string_lossy(), &name],
    );
    let (code, said) = try_archive(&archive, "0.1.0", &target);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("try.sh: agent-tale is not static: it names a program interpreter"),
        "{said}"
    );
}

#[test]
fn try_refuses_an_archive_whose_programs_are_not_real_programs() {
    let Some(target) = host_target() else {
        return;
    };
    let t = Temp::new("try-fake");
    t.program("agent-tale", "agent-tale 0.1.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.1.0");
    assert_eq!(pack_for(&t, "0.1.0", target, "dist").0, 0);
    let archive = t.0.join(format!("dist/agent-tale-0.1.0-{target}.tar.gz"));
    let (code, said) = try_archive(&archive, "0.1.0", target);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("the archive did not work"), "{said}");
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
    check_with(repo, version, git_ref, None)
}

/// The same, with REHEARSAL set to this, or unset.
fn check_with(repo: &Path, version: &str, git_ref: &str, rehearsal: Option<&str>) -> (i32, String) {
    let mut command = Command::new("bash");
    command
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/check.sh"))
        .arg(repo)
        .env("VERSION", version)
        .env("GITHUB_REF", git_ref)
        .env_remove("REHEARSAL");
    if let Some(r) = rehearsal {
        command.env("REHEARSAL", r);
    }
    let out = command.output().unwrap_or_else(|e| panic!("{e}"));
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

#[test]
fn a_rehearsal_may_run_from_develop_and_on_a_tagged_version_and_nothing_else_is_relaxed() {
    let t = Temp::new("check-rehearsal");
    let repo = repository(&t, &[&format!("v{VERSION}")]);
    for git_ref in [MAIN, "refs/heads/develop"] {
        let (code, err) = check_with(&repo, VERSION, git_ref, Some("true"));
        assert_eq!(code, 0, "{git_ref}: {err}");
    }
    // Another ref is refused, in a rehearsal too.
    for git_ref in [
        "refs/heads/develop-2",
        "refs/heads/feat/x",
        "refs/tags/v0.1.0",
        "refs/pull/1/merge",
        "",
    ] {
        let (code, err) = check_with(&repo, VERSION, git_ref, Some("true"));
        assert_eq!(code, 1, "{git_ref}");
        assert!(
            err.contains(&format!(
                "a rehearsal runs from main or develop only; this run is from '{git_ref}'"
            )),
            "{err}"
        );
    }
    // The version must still be three numbers, and the crates' own.
    let (code, err) = check_with(&repo, "0.1", "refs/heads/develop", Some("true"));
    assert_eq!(code, 1);
    assert!(err.contains("three numbers with dots"), "{err}");
    let (code, err) = check_with(&repo, "9.9.9", "refs/heads/develop", Some("true"));
    assert_eq!(code, 1);
    assert!(err.contains("not '9.9.9'"), "{err}");
    // Off, or unset, nothing changes: develop is refused and a tag is refused.
    for off in [Some("false"), None] {
        let (code, err) = check_with(&repo, VERSION, "refs/heads/develop", off);
        assert_eq!(code, 1, "{off:?}");
        assert!(err.contains("a release is made from main only"), "{err}");
        let (code, err) = check_with(&repo, VERSION, MAIN, off);
        assert_eq!(code, 1, "{off:?}");
        assert!(err.contains("exists already"), "{err}");
    }
    // Anything else is refused, never read as on or off.
    for bad in ["yes", "True", "1", "", "true "] {
        let (code, err) = check_with(&repo, VERSION, MAIN, Some(bad));
        assert_eq!(code, 1, "{bad:?}");
        assert!(
            err.contains("REHEARSAL must be true or false"),
            "{bad:?}: {err}"
        );
    }
}

// ─── verify-published.sh (rust-08e): its verdicts, with a folder standing in for GitHub ───

const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// A complete release of 0.2.0, as `verify-published.sh` would find it: the release published, its
/// tag on main, the three archives and SHA256SUMS (made by pack.sh and gather.sh, with stand-in
/// programs), and the image at 0.2.0 and latest, for both chips.
fn stand_in(t: &Temp) -> PathBuf {
    let root = t.0.join("stand-in");
    let put = |path: &str, text: &str| {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap_or(&root)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(file, text).unwrap_or_else(|e| panic!("{e}"));
    };
    let api = "api.github.com/repos/vEraICH/agent-tale";
    put(
        &format!("{api}/releases/tags/v0.2.0"),
        r#"{"draft":false,"prerelease":false}"#,
    );
    put(
        &format!("{api}/commits/v0.2.0"),
        &format!(r#"{{"sha":"{COMMIT}"}}"#),
    );
    put(
        &format!("{api}/compare/{COMMIT}...main"),
        r#"{"status":"ahead"}"#,
    );
    put(
        &format!("{api}/releases?per_page=100"),
        r#"[{"tag_name":"v0.2.0","draft":false},{"tag_name":"v0.1.0","draft":false},{"tag_name":"v9.9.9","draft":true}]"#,
    );
    // The three archives and one SHA256SUMS, as a release holds them.
    t.program("agent-tale", "agent-tale 0.2.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.2.0");
    for target in ALL {
        let (code, err) = pack_for(t, "0.2.0", target, &format!("builds/build-{target}"));
        assert_eq!(code, 0, "{err}");
    }
    let out = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/gather.sh"))
        .arg("0.2.0")
        .arg(t.0.join("builds"))
        .arg(t.0.join("release"))
        .args(ALL)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let download = root.join("github.com/vEraICH/agent-tale/releases/download/v0.2.0");
    fs::create_dir_all(&download).unwrap_or_else(|e| panic!("{e}"));
    for f in fs::read_dir(t.0.join("release"))
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
    {
        fs::copy(f.path(), download.join(f.file_name())).unwrap_or_else(|e| panic!("{e}"));
    }
    // The registry: a pull token for anyone (a public package), and the image list.
    put(
        "ghcr.io/token?scope=repository:veraich/agent-tale:pull&service=ghcr.io",
        r#"{"token":"anyone"}"#,
    );
    let index = r#"{"manifests":[{"platform":{"os":"linux","architecture":"amd64"}},{"platform":{"os":"linux","architecture":"arm64"}}]}"#;
    for tag in ["0.2.0", "latest"] {
        let m = format!("ghcr.io/v2/veraich/agent-tale/manifests/{tag}");
        put(&m, index);
        put(
            &format!("{m}.headers"),
            &format!("HTTP/2 200\r\ndocker-content-digest: {DIGEST}\r\n"),
        );
    }
    root
}

fn verify(root: &Path, version: &str) -> (i32, String) {
    let out = Command::new("bash")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/release/verify-published.sh"))
        .arg(version)
        .env("VERIFY_STAND_IN", root)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn verify_published_says_ok_for_a_complete_release_and_never_ok_for_what_it_did_not_check() {
    let t = Temp::new("verify-good");
    let root = stand_in(&t);
    let (code, said) = verify(&root, "0.2.0");
    assert_eq!(code, 0, "{said}");
    for line in [
        "ok           release v0.2.0 is published (pre-release: no)".to_owned(),
        format!("ok           its tag v0.2.0 is on commit {COMMIT}, which is on main"),
        "ok           SHA256SUMS downloads, with three lines".to_owned(),
        "ok           agent-tale-0.2.0-x86_64-unknown-linux-musl.tar.gz downloads and matches SHA256SUMS".to_owned(),
        "ok           agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz downloads and matches SHA256SUMS".to_owned(),
        "ok           agent-tale-0.2.0-aarch64-apple-darwin.tar.gz downloads and matches SHA256SUMS".to_owned(),
        format!("ok           the image ghcr.io/veraich/agent-tale:0.2.0 answers without sign-in, for both chips (linux/amd64, linux/arm64), digest {DIGEST}"),
        "ok           ghcr.io/veraich/agent-tale:latest is the same image as 0.2.0, the highest published release".to_owned(),
        "not checked  the image's agent-tale --version: a stand-in has no image to run".to_owned(),
        "not checked  GitHub's attestations: a stand-in has none".to_owned(),
        "Agent-Tale 0.2.0: nothing missing, but 2 not checked (above): that is not the same as ok.".to_owned(),
    ] {
        assert!(said.contains(&line), "{line:?} missing:\n{said}");
    }
    // This machine's archive is tried where the release has one for it.
    let mine = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some(MAC),
        ("linux", "x86_64") => Some(LINUX),
        ("linux", "aarch64") => Some(ARM),
        _ => None,
    };
    if let Some(target) = mine {
        assert!(
            said.contains(&format!("ok           this machine's archive (agent-tale-0.2.0-{target}.tar.gz) unpacks, and agent-tale says 'agent-tale 0.2.0'")),
            "{said}"
        );
    }
}

#[test]
fn verify_published_names_what_is_missing_and_exits_1() {
    let api = "api.github.com/repos/vEraICH/agent-tale";
    type Change = Box<dyn Fn(&Path)>;
    let write = |path: String, text: &'static str| -> Change {
        Box::new(move |root: &Path| {
            fs::write(root.join(&path), text).unwrap_or_else(|e| panic!("{e}"))
        })
    };
    let cases: Vec<(&str, Change, &str)> = vec![
        (
            "not published",
            Box::new(move |root: &Path| {
                fs::remove_file(root.join(format!("{api}/releases/tags/v0.2.0"))).unwrap_or_else(|e| panic!("{e}"))
            }),
            "MISSING      release v0.2.0 is not published: there is no such release, or it is still a draft",
        ),
        (
            "not on main",
            write(format!("{api}/compare/{COMMIT}...main"), r#"{"status":"diverged"}"#),
            "which is not on main (diverged)",
        ),
        (
            "changed archive",
            write(
                "github.com/vEraICH/agent-tale/releases/download/v0.2.0/agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz".to_owned(),
                "not the archive",
            ),
            "MISSING      agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz downloads, but does not match SHA256SUMS",
        ),
        (
            "private",
            write(
                "ghcr.io/token?scope=repository:veraich/agent-tale:pull&service=ghcr.io.status".to_owned(),
                "403",
            ),
            "the registry says denied (HTTP 403). Most likely the package is still private, or the image was never pushed",
        ),
        (
            "one chip",
            write(
                "ghcr.io/v2/veraich/agent-tale/manifests/0.2.0".to_owned(),
                r#"{"manifests":[{"platform":{"os":"linux","architecture":"amd64"}}]}"#,
            ),
            "holds 'amd64', not linux/amd64 and linux/arm64",
        ),
        (
            "latest elsewhere",
            write(
                "ghcr.io/v2/veraich/agent-tale/manifests/latest.headers".to_owned(),
                "docker-content-digest: sha256:bbbb\r\n",
            ),
            "MISSING      ghcr.io/veraich/agent-tale:latest is sha256:bbbb, not 0.2.0's image",
        ),
    ];
    for (n, (what, change, line)) in cases.into_iter().enumerate() {
        let t = Temp::new(&format!("verify-bad-{n}"));
        let root = stand_in(&t);
        change(&root);
        let (code, said) = verify(&root, "0.2.0");
        assert_eq!(code, 1, "{what}: {said}");
        assert!(said.contains(line), "{what}: {line:?} missing:\n{said}");
        assert!(
            said.contains("Agent-Tale 0.2.0 is not complete: "),
            "{what}: {said}"
        );
    }
}

#[test]
fn verify_published_leaves_latest_alone_below_the_highest_release() {
    let t = Temp::new("verify-latest");
    let root = stand_in(&t);
    // A higher release is published; latest is its image, not 0.2.0's.
    fs::write(
        root.join("api.github.com/repos/vEraICH/agent-tale/releases?per_page=100"),
        r#"[{"tag_name":"v0.10.0","draft":false},{"tag_name":"v0.2.0","draft":false}]"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        root.join("ghcr.io/v2/veraich/agent-tale/manifests/latest.headers"),
        "docker-content-digest: sha256:bbbb\r\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let (code, said) = verify(&root, "0.2.0");
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("ok           ghcr.io/veraich/agent-tale:latest is left alone: 0.2.0 is not the highest published release (0.10.0)"),
        "{said}"
    );
}

#[test]
fn latest_moves_only_to_the_highest_published_release_by_its_numbers() {
    let latest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/image/latest.sh");
    for (version, published, said) in [
        ("0.2.0", "v0.1.0\n", "move"),
        ("0.2.1", "v0.1.0\nv0.3.0\nv0.2.0\n", "keep 0.3.0"),
        ("0.10.0", "v0.9.0\nv0.2.0\n", "move"),
        ("0.9.0", "v0.10.0\n", "keep 0.10.0"),
        ("0.2.0", "", "move"),
        ("0.2.0", "v0.2.0\nv0.3.0-rc.1\nnot-a-tag\n", "move"),
    ] {
        let mut child = Command::new("bash")
            .arg(&latest)
            .arg(version)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin
                .write_all(published.as_bytes())
                .unwrap_or_else(|e| panic!("{e}"));
        }
        let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{version}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            said,
            "{version} among {published:?}"
        );
    }
    let out = Command::new("bash")
        .arg(&latest)
        .arg("0.2")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status.code(), Some(1));
}
