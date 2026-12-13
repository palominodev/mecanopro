//! Integration tests for `scripts/install.sh`, the prebuilt-binary installer.
//! Releases are served from a temporary directory through `file://` URLs,
//! so nothing is downloaded from the network or installed outside the temp dir.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

const VERSION: &str = "v0.1.0";
const STUB_OUTPUT: &str = "mecanopro stub listo";
const SYSTEM_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

fn has_command(name: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {name}"))
        .env("PATH", SYSTEM_PATH)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// SHA-256 hex digest of `file`, using `sha256sum` or `shasum -a 256`.
fn sha256(file: &Path) -> String {
    let out = if has_command("sha256sum") {
        Command::new("sha256sum").arg(file).output()
    } else {
        Command::new("shasum").args(["-a", "256"]).arg(file).output()
    }
    .expect("run checksum tool");
    assert!(out.status.success(), "checksum tool failed");
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .next()
        .expect("checksum output")
        .to_string()
}

struct Env {
    _tmp: TempDir,
    home: PathBuf,
    release: PathBuf,
}

impl Env {
    /// Builds a fake release for `target`. Returns None (test skipped) when
    /// `curl`, `tar` or a SHA-256 tool is unavailable.
    fn new(target: &str) -> Option<Env> {
        if !has_command("curl")
            || !has_command("tar")
            || !(has_command("sha256sum") || has_command("shasum"))
        {
            eprintln!("skipping release installer test: curl/tar/sha256 tool missing");
            return None;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();
        let home = root.join("home");
        let release = root.join("release");
        let stage = root.join("stage");
        for dir in [&home, &release, &stage] {
            fs::create_dir_all(dir).expect("create dir");
        }
        let stub = stage.join("mecanopro");
        fs::write(&stub, format!("#!/bin/sh\necho \"{STUB_OUTPUT}\"\n")).expect("write stub");
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");
        fs::write(stage.join("LICENSE"), "MIT\n").expect("write license");

        let archive_name = format!("mecanopro-{VERSION}-{target}.tar.gz");
        let archive = release.join(&archive_name);
        let status = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&stage)
            .args(["mecanopro", "LICENSE"])
            .status()
            .expect("run tar");
        assert!(status.success(), "tar failed");
        let sums = format!("{}  {archive_name}\n", sha256(&archive));
        fs::write(release.join("SHA256SUMS.txt"), sums).expect("write sums");
        Some(Env {
            _tmp: tmp,
            home,
            release,
        })
    }

    fn install_dir(&self) -> PathBuf {
        self.home.join("bin-dest")
    }

    fn bin(&self) -> PathBuf {
        self.install_dir().join("mecanopro")
    }

    fn run(&self, path: &str, os: &str, arch: &str, args: &[&str]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/install.sh");
        Command::new("sh")
            .arg(script)
            .args(args)
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", path)
            .env("MECANOPRO_VERSION", VERSION)
            .env(
                "MECANOPRO_RELEASE_BASE_URL",
                format!("file://{}", self.release.display()),
            )
            .env("MECANOPRO_INSTALL_DIR", self.install_dir())
            .env("MECANOPRO_OS", os)
            .env("MECANOPRO_ARCH", arch)
            .stdin(Stdio::null())
            .output()
            .expect("run scripts/install.sh")
    }

    fn run_linux(&self, args: &[&str]) -> Output {
        self.run(SYSTEM_PATH, "Linux", "x86_64", args)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn runs_stub(bin: &Path) -> bool {
    Command::new(bin)
        .env("PATH", SYSTEM_PATH)
        .output()
        .map(|out| out.status.success() && text(&out.stdout).trim() == STUB_OUTPUT)
        .unwrap_or(false)
}

#[test]
fn linux_x86_64_installs_binary_and_warns_about_path() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    let out = env.run_linux(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(is_executable(&env.bin()));
    assert!(runs_stub(&env.bin()));
    let stdout = text(&out.stdout);
    assert!(stdout.contains("MECANOPRO :: INSTALADOR"), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "export PATH=\"{}:$PATH\"",
            env.install_dir().display()
        )),
        "{stdout}"
    );
}

#[test]
fn install_dir_already_in_path_skips_warning() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    let path = format!("{}:{SYSTEM_PATH}", env.install_dir().display());
    let out = env.run(&path, "Linux", "x86_64", &[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(is_executable(&env.bin()));
    let stdout = text(&out.stdout);
    assert!(!stdout.contains("export PATH="), "{stdout}");
}

#[test]
fn macos_arm64_installs_aarch64_archive() {
    let Some(env) = Env::new("aarch64-apple-darwin") else {
        return;
    };
    let out = env.run(SYSTEM_PATH, "Darwin", "arm64", &[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(runs_stub(&env.bin()));
    assert!(
        text(&out.stdout).contains("mecanopro-v0.1.0-aarch64-apple-darwin.tar.gz"),
        "{}",
        text(&out.stdout)
    );
}

#[test]
fn checksum_mismatch_aborts_without_installing() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    let tampered = format!(
        "{}  mecanopro-{VERSION}-x86_64-unknown-linux-musl.tar.gz\n",
        "0".repeat(64)
    );
    fs::write(env.release.join("SHA256SUMS.txt"), tampered).expect("tamper sums");
    let out = env.run_linux(&[]);
    assert_ne!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("checksum"), "{stderr}");
    assert!(stderr.contains("verificación"), "{stderr}");
    assert!(!env.bin().exists());
    assert!(!env.install_dir().exists());
}

#[test]
fn unsupported_platform_suggests_cargo_install() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    let out = env.run(SYSTEM_PATH, "FreeBSD", "riscv64", &[]);
    assert_ne!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("FreeBSD"), "{stderr}");
    assert!(stderr.contains("riscv64"), "{stderr}");
    assert!(
        stderr.contains("cargo install --git https://github.com/palominodev/mecanopro"),
        "{stderr}"
    );
    assert!(!env.install_dir().exists());
}

#[test]
fn invalid_flags_exit_2_with_usage() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    for args in [&["--bogus"][..], &["--version"][..], &["--dir"][..]] {
        let out = env.run_linux(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let stderr = text(&out.stderr);
        assert!(stderr.contains("Uso:"), "{args:?}: {stderr}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert!(!env.install_dir().exists(), "{args:?}");
    }
    let stderr = text(&env.run_linux(&["--bogus"]).stderr);
    assert!(stderr.contains("Opción desconocida: --bogus"), "{stderr}");
}

#[test]
fn help_prints_spanish_usage() {
    let Some(env) = Env::new("x86_64-unknown-linux-musl") else {
        return;
    };
    let out = env.run_linux(&["--help"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = text(&out.stdout);
    for needle in ["Uso:", "--version", "--dir", "--help", "MECANOPRO_INSTALL_DIR"] {
        assert!(stdout.contains(needle), "missing {needle}: {stdout}");
    }
    assert_eq!(text(&out.stderr), "");
    assert!(!env.install_dir().exists());
}
