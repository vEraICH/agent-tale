//! The image's two scripts (rust-08d), run as `.github/workflows/image.yml` runs them:
//! `tools/image/build.sh`, which builds an image FROM scratch from a release's Linux archive, and
//! `tools/image/try.sh`, which tries it.
//!
//! What needs no Docker (the archive's checks) always runs. What needs Docker runs where Docker
//! is, and elsewhere says so on its own line, "SKIPPED: …", never silently. The whole of trying an
//! image, programs and all, needs the static Linux programs, so it runs where these tests were
//! built for musl (as the release workflow builds them) and Docker runs on the same chip.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

struct Temp(PathBuf);

impl Temp {
    /// Under the target folder: Docker on a Mac shares only the home folder with its VM.
    fn new(name: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("agent-tale-image-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("programs")).unwrap_or_else(|e| panic!("{e}"));
        Self(dir)
    }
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

/// An image made here, removed when the test ends.
struct Image(String);

impl Drop for Image {
    fn drop(&mut self) {
        let _ = Command::new("docker").args(["rmi", "-f", &self.0]).output();
    }
}

fn tools(script: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools")
        .join(script)
}

/// Run a script: its exit code, and what it said on both streams.
fn script(path: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
    let mut command = Command::new("bash");
    command
        .arg(path)
        .args(args)
        .env("IMAGE_TRY_TMP", env!("CARGO_TARGET_TMPDIR"))
        .env_remove("IMAGE_REQUIRE_DOCKER")
        .env_remove("GITHUB_ACTIONS");
    for (k, v) in env {
        command.env(k, v);
    }
    let out = command.output().unwrap_or_else(|e| panic!("{e}"));
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// Pack these programs as a release's Linux archive, with its SHA256SUMS, into `<t>/dist`.
fn pack(t: &Temp, programs: &Path, version: &str, target: &str) {
    let out = Command::new("bash")
        .arg(tools("release/pack.sh"))
        .arg(version)
        .arg(programs)
        .arg(target)
        .arg(t.0.join("dist"))
        .env("RELEASE_COMMIT", COMMIT)
        .env_remove("GITHUB_ACTIONS")
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The chip Docker runs on, as an image's arch, or None (and why) where there is no Docker.
fn docker_arch() -> Result<&'static str, String> {
    let out = Command::new("docker")
        .args(["info", "--format", "{{.Architecture}}"])
        .output()
        .map_err(|e| format!("no docker program ({e})"))?;
    if !out.status.success() {
        return Err("docker is not running".to_owned());
    }
    match String::from_utf8_lossy(&out.stdout).trim() {
        "x86_64" => Ok("amd64"),
        "aarch64" => Ok("arm64"),
        other => Err(format!("Docker runs on '{other}', which has no image")),
    }
}

fn target_of(arch: &str) -> &'static str {
    if arch == "amd64" {
        "x86_64-unknown-linux-musl"
    } else {
        "aarch64-unknown-linux-musl"
    }
}

macro_rules! needs_docker {
    ($test:expr) => {
        match docker_arch() {
            Ok(arch) => arch,
            Err(why) => {
                eprintln!("SKIPPED: {}: it needs Docker, and {why}.", $test);
                return;
            }
        }
    };
}

// ─── build.sh: the archive's checks, before anything is unpacked (no Docker) ───

#[test]
fn build_refuses_an_archive_that_does_not_match_its_checksum_before_unpacking_it() {
    let t = Temp::new("build-bad");
    t.program("agent-tale", "agent-tale 0.2.0");
    t.program("agent-tale-mcp", "agent-tale-mcp 0.2.0");
    pack(
        &t,
        &t.0.join("programs"),
        "0.2.0",
        "aarch64-unknown-linux-musl",
    );
    let dist = t.0.join("dist");
    let dist_s = dist.to_string_lossy().into_owned();
    let out = t.0.join("image.tar").to_string_lossy().into_owned();
    let build = tools("image/build.sh");
    let args = |version: &'static str, arch: &'static str| {
        vec![
            dist_s.clone(),
            version.to_owned(),
            arch.to_owned(),
            "agent-tale:never".to_owned(),
            out.clone(),
        ]
    };
    let run = |a: Vec<String>| {
        let a: Vec<&str> = a.iter().map(String::as_str).collect();
        script(&build, &a, &[])
    };
    // Bad inputs.
    let (code, said) = run(args("0.2", "arm64"));
    assert_eq!(code, 1);
    assert!(said.contains("three numbers with dots"), "{said}");
    let (code, said) = run(args("0.2.0", "riscv"));
    assert_eq!(code, 1);
    assert!(said.contains("the arch must be amd64 or arm64"), "{said}");
    // The x86-64 archive is not here.
    let (code, said) = run(args("0.2.0", "amd64"));
    assert_eq!(code, 1);
    assert!(
        said.contains("agent-tale-0.2.0-x86_64-unknown-linux-musl.tar.gz is missing"),
        "{said}"
    );
    // A SHA256SUMS that does not list the archive.
    let sums = dist.join("SHA256SUMS");
    let good = fs::read_to_string(&sums).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&sums, "").unwrap_or_else(|e| panic!("{e}"));
    let (code, said) = run(args("0.2.0", "arm64"));
    assert_eq!(code, 1);
    assert!(said.contains("SHA256SUMS has no line for"), "{said}");
    // An archive changed after it was listed: refused, and nothing was unpacked or built.
    fs::write(&sums, &good).unwrap_or_else(|e| panic!("{e}"));
    let archive = dist.join("agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz");
    let mut bytes = fs::read(&archive).unwrap_or_else(|e| panic!("{e}"));
    bytes.push(0);
    fs::write(&archive, &bytes).unwrap_or_else(|e| panic!("{e}"));
    let (code, said) = run(args("0.2.0", "arm64"));
    assert_eq!(code, 1);
    assert!(said.contains("does not match SHA256SUMS"), "{said}");
    assert!(!said.contains("building"), "{said}");
    assert!(!t.0.join("image.tar").exists());
}

// ─── try.sh without Docker ───

#[test]
fn try_skips_loudly_without_docker_and_fails_where_docker_is_required() {
    let try_sh = tools("image/try.sh");
    let none = [("DOCKER_HOST", "unix:///nonexistent/docker.sock")];
    let (code, said) = script(&try_sh, &["agent-tale:never", "0.2.0", "arm64"], &none);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(
            "try.sh: SKIPPED: Docker is not here (or not running), so the image cannot be tried."
        ),
        "{said}"
    );
    let required = [none[0], ("IMAGE_REQUIRE_DOCKER", "true")];
    let (code, said) = script(&try_sh, &["agent-tale:never", "0.2.0", "arm64"], &required);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("IMAGE_REQUIRE_DOCKER is true, so it may not be skipped"),
        "{said}"
    );
}

// ─── With Docker: what try.sh refuses in an image ───

/// The time every test image's entries carry, and its `created` (SOURCE_DATE_EPOCH):
/// 2023-11-14T22:13:20Z.
const EPOCH: i64 = 1_700_000_000;

/// Build an image FROM scratch, here, laid out as build.sh lays it out: `rootfs/` with these
/// files (paths inside the image), and `journal/journal`, the working folder. Every entry is at
/// EPOCH but those in `late`, which are 100 seconds later. Each file holds the tag's name, so no
/// two cases share a layer in the builder's cache. Nothing is pulled.
fn image_of(t: &Temp, tag: &str, arch: &str, lines: &str, files: &[&str], late: &[&str]) -> Image {
    let context = t.0.join(format!("context-{tag}"));
    let rootfs = context.join("rootfs");
    fs::create_dir_all(context.join("journal/journal")).unwrap_or_else(|e| panic!("{e}"));
    for f in files {
        let path = rootfs.join(f);
        fs::create_dir_all(path.parent().unwrap_or(&rootfs)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, tag).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(
        context.join("Dockerfile"),
        format!("FROM scratch\n{lines}\n"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // Every folder and file at EPOCH, the late ones after.
    let stamp = |when: i64, path: &Path| {
        // GNU touch takes `-d @<seconds>`; macOS's takes `-t`, read in TZ.
        let ok = Command::new("touch")
            .args(["-h", "-d"])
            .arg(format!("@{when}"))
            .arg(path)
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
            || Command::new("touch")
                .args(["-h", "-t"])
                .arg(if when == EPOCH {
                    "202311142213.20"
                } else {
                    "202311142215.00"
                })
                .arg(path)
                .env("TZ", "UTC")
                .status()
                .is_ok_and(|s| s.success());
        assert!(ok, "could not set the time of {}", path.display());
    };
    let mut all = vec![
        context.join("journal"),
        context.join("journal/journal"),
        rootfs.clone(),
    ];
    let mut i = 0;
    while i < all.len() {
        if all[i].is_dir() && all[i] != context.join("journal") {
            for e in fs::read_dir(&all[i])
                .unwrap_or_else(|e| panic!("{e}"))
                .flatten()
            {
                if !all.contains(&e.path()) {
                    all.push(e.path());
                }
            }
        }
        i += 1;
    }
    // Deepest first, so a folder's time is set after its contents are.
    all.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for path in &all {
        let inside = path
            .strip_prefix(&rootfs)
            .map(|p| p.to_string_lossy().into_owned());
        let when = match inside {
            Ok(p) if late.contains(&p.as_str()) => EPOCH + 100,
            _ => EPOCH,
        };
        stamp(when, path);
    }
    let name = format!("agent-tale-test-{}:{tag}", std::process::id());
    let out = Command::new("docker")
        .args([
            "build",
            "--quiet",
            "--network",
            "none",
            "--provenance=false",
        ])
        .arg(format!("--platform=linux/{arch}"))
        .arg(format!("--build-arg=SOURCE_DATE_EPOCH={EPOCH}"))
        .args(["-t", &name])
        .arg(&context)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Image(name)
}

/// The image as build.sh's Dockerfile makes it, in short.
const GOOD: &str = "COPY rootfs/ /\nCOPY --chown=65532:65532 journal/ /\nUSER 65532:65532\nWORKDIR /journal\nCMD [\"agent-tale\", \"--help\"]";
const FILES: [&str; 3] = [
    "usr/local/bin/agent-tale",
    "usr/local/bin/agent-tale-mcp",
    "LICENSE",
];

/// A case: its tag, its Dockerfile lines, its files, its late files, and the refusal expected.
type Case<'a> = (&'a str, String, Vec<&'a str>, Vec<&'a str>, &'a str);

#[test]
fn try_refuses_an_image_with_more_files_a_root_user_a_port_or_another_command() {
    let arch =
        needs_docker!("try_refuses_an_image_with_more_files_a_root_user_a_port_or_another_command");
    let t = Temp::new("try-refuses");
    let try_sh = tools("image/try.sh");
    let cases: [Case; 8] = [
        (
            "extra",
            GOOD.to_owned(),
            vec![
                "usr/local/bin/agent-tale",
                "usr/local/bin/agent-tale-mcp",
                "LICENSE",
                "bin/sh",
            ],
            vec![],
            "holds 'LICENSE bin/sh usr/local/bin/agent-tale usr/local/bin/agent-tale-mcp ', not exactly",
        ),
        (
            "root",
            GOOD.replace("USER 65532:65532", "USER 0:0"),
            FILES.to_vec(),
            vec![],
            "runs as root",
        ),
        (
            "named",
            GOOD.replace("USER 65532:65532", "USER nobody"),
            FILES.to_vec(),
            vec![],
            "runs as 'nobody', not a user by number",
        ),
        (
            "port",
            format!("{GOOD}\nEXPOSE 8080"),
            FILES.to_vec(),
            vec![],
            "exposes a port",
        ),
        (
            "volume",
            format!("{GOOD}\nVOLUME /journal"),
            FILES.to_vec(),
            vec![],
            "names a volume",
        ),
        (
            "entrypoint",
            format!("{GOOD}\nENTRYPOINT [\"agent-tale\"]"),
            FILES.to_vec(),
            vec![],
            "has an ENTRYPOINT",
        ),
        // rust-08f: an entry at another time than the image's own, named with both times.
        (
            "time",
            GOOD.to_owned(),
            FILES.to_vec(),
            vec!["LICENSE"],
            "so the same archive would not make the same image: /LICENSE is at 2023-11-14T22:15:00Z, not the image's time 2023-11-14T22:13:20Z",
        ),
        // rust-08f: /journal not the image's user's.
        (
            "journal",
            GOOD.replace("COPY --chown=65532:65532 journal/ /", "COPY journal/ /"),
            FILES.to_vec(),
            vec![],
            "/journal is 'dir 0:0 755', not a folder owned by 65532:65532, mode 755",
        ),
    ];
    for (tag, lines, files, late, refusal) in cases {
        let image = image_of(&t, tag, arch, &lines, &files, &late);
        let (code, said) = script(&try_sh, &[&image.0, "0.2.0", arch], &[]);
        assert_eq!(code, 1, "{tag}: {said}");
        assert!(
            said.contains(refusal),
            "{tag}: {refusal:?} missing:\n{said}"
        );
    }
    // The right shape with programs that cannot run in an empty image (they are not programs):
    // its shape and its times pass, and running it fails.
    let image = image_of(&t, "shape", arch, GOOD, &FILES, &[]);
    let (code, said) = script(&try_sh, &[&image.0, "0.2.0", arch], &[]);
    assert_eq!(code, 1, "{said}");
    for line in [
        "runs as 65532:65532, has no port, no volume, no ENTRYPOINT",
        "holds exactly /LICENSE, /usr/local/bin/agent-tale and /usr/local/bin/agent-tale-mcp",
        "layers is at the image's own time, 2023-11-14T22:13:20Z",
        "/journal is a folder owned by 65532:65532, mode 755",
        "with no command, it did not exit 0",
    ] {
        assert!(said.contains(line), "{line:?} missing:\n{said}");
    }
    // An image for the other chip is refused before anything runs.
    let other = if arch == "amd64" { "arm64" } else { "amd64" };
    let (code, said) = script(&try_sh, &[&image.0, "0.2.0", other], &[]);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains(&format!("is for linux/{arch}, not linux/{other}")),
        "{said}"
    );
}

// ─── With Docker and the static programs: the whole of it ───

/// Also: try.sh exits 0 on a good image and leaves no folder behind, whoever owns what the
/// container wrote. It runs where the static programs and Docker on the same chip are (the
/// release workflow's Linux rows), and says SKIPPED elsewhere.
#[test]
fn an_image_of_the_real_programs_is_built_the_same_twice_and_works_as_a_person_would() {
    let arch = needs_docker!(
        "an_image_of_the_real_programs_is_built_the_same_twice_and_works_as_a_person_would"
    );
    let static_here = cfg!(all(target_os = "linux", target_env = "musl"))
        && matches!(
            (std::env::consts::ARCH, arch),
            ("x86_64", "amd64") | ("aarch64", "arm64")
        );
    if !static_here {
        eprintln!(
            "SKIPPED: an_image_of_the_real_programs_…: it needs these tests built for musl on Linux, on Docker's own chip ({arch}); this is {} {} {}.",
            std::env::consts::OS,
            std::env::consts::ARCH,
            if cfg!(target_env = "musl") {
                "musl"
            } else {
                "not musl"
            }
        );
        return;
    }
    let programs = Path::new(env!("CARGO_BIN_EXE_agent-tale"))
        .parent()
        .unwrap_or_else(|| panic!("no folder"))
        .to_path_buf();
    assert!(
        programs.join("agent-tale-mcp").is_file(),
        "agent-tale-mcp is not built: run the tests with --workspace"
    );
    let t = Temp::new("whole");
    let version = env!("CARGO_PKG_VERSION");
    pack(&t, &programs, version, target_of(arch));
    let dist = t.0.join("dist").to_string_lossy().into_owned();
    let mut ids = Vec::new();
    let mut images = Vec::new();
    for n in ["one", "two"] {
        let tag = format!("agent-tale-test-{}:{n}", std::process::id());
        let out = t.0.join(format!("{n}.tar")).to_string_lossy().into_owned();
        let (code, said) = script(
            &tools("image/build.sh"),
            &[&dist, version, arch, &tag, &out],
            &[],
        );
        assert_eq!(code, 0, "{said}");
        let id = Command::new("docker")
            .args(["image", "inspect", "--format", "{{.Id}}", &tag])
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        ids.push(String::from_utf8_lossy(&id.stdout).trim().to_owned());
        images.push(Image(tag));
    }
    assert_eq!(ids[0], ids[1], "two builds of the same archive differ");
    // Its own scratch place, to see that nothing is left behind (rust-08d, after the first
    // rehearsal: on Linux the container's files belong to user 65532).
    let scratch = t.0.join("scratch");
    fs::create_dir_all(&scratch).unwrap_or_else(|e| panic!("{e}"));
    let scratch_s = scratch.to_string_lossy().into_owned();
    let (code, said) = script(
        &tools("image/try.sh"),
        &[&images[0].0, version, arch],
        &[("IMAGE_TRY_TMP", &scratch_s)],
    );
    assert_eq!(code, 0, "{said}");
    let me = Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    for line in [
        "with no command it prints agent-tale's help and exits 0".to_owned(),
        format!("try.sh: agent-tale {version}"),
        "as the image's user: agent-tale new and build in a mounted folder: Built 1 tale"
            .to_owned(),
        format!("the site is owned by user {me}"),
        "agent-tale-mcp /journal/try --as assistant answered initialize".to_owned(),
        format!("works on linux/{arch}."),
    ] {
        assert!(said.contains(&line), "{line:?} missing:\n{said}");
    }
    assert!(!said.contains("left behind"), "{said}");
    let left: Vec<_> = fs::read_dir(&scratch)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(left.is_empty(), "try.sh left {left:?} in its scratch place");
}
