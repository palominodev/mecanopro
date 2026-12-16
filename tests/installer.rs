//! Integration tests for `install.sh`, run against a fake `cargo` stub
//! in a temporary HOME so nothing real is installed or removed.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

/// Version the fake `cargo install --list` reports as installed.
const FAKE_INSTALLED: &str = "0.0.9";
const TOOLS: &[&str] = &[
    "bash", "dirname", "uname", "cat", "rm", "mkdir", "chmod", "sleep",
];

fn find_tool(name: &str) -> Option<PathBuf> {
    ["/usr/bin", "/bin", "/usr/local/bin"]
        .iter()
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
}

struct Env {
    _tmp: TempDir,
    home: PathBuf,
    tools: PathBuf,
    stub: PathBuf,
    data: PathBuf,
    log: PathBuf,
}

impl Env {
    /// Returns None (test skipped) when bash or a basic tool is unavailable.
    fn new() -> Option<Env> {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path().to_path_buf();
        let home = root.join("home");
        let tools = root.join("tools");
        let stub = root.join("stub");
        let data = root.join("xdg-data");
        for dir in [&home, &tools, &stub, &data] {
            fs::create_dir_all(dir).expect("create dir");
        }
        for tool in TOOLS {
            let Some(path) = find_tool(tool) else {
                eprintln!("skipping installer test: `{tool}` not found");
                return None;
            };
            symlink(path, tools.join(tool)).expect("symlink tool");
        }
        let log = root.join("cargo.log");
        let bash = tools.join("bash");
        let script = format!(
            r#"#!{bash}
echo "$*" >> "$CARGO_LOG"
bin="${{CARGO_HOME:-$HOME/.cargo}}/bin/mecanopro"
case "$1" in
  install)
    if [ "${{2:-}}" = "--list" ]; then
      [ -n "${{FAKE_LIST_FAIL:-}}" ] && exit 1
      if [ -x "$bin" ] && [ -n "${{FAKE_REGISTRY:-}}" ]; then
        echo "mecanopro v{FAKE_INSTALLED}:"
        echo "    mecanopro"
      elif [ -x "$bin" ]; then
        echo "mecanopro v{FAKE_INSTALLED} (/src/mecanopro):"
        echo "    mecanopro"
      fi
      exit 0
    fi
    mkdir -p "$(dirname "$bin")"
    printf '#!/bin/sh\n' > "$bin"
    chmod +x "$bin"
    ;;
  uninstall)
    rm -f "$bin"
    ;;
esac
"#,
            bash = bash.display()
        );
        let cargo = stub.join("cargo");
        fs::write(&cargo, script).expect("write stub");
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).expect("chmod stub");
        Some(Env {
            _tmp: tmp,
            home,
            tools,
            stub,
            data,
            log,
        })
    }

    fn bin(&self) -> PathBuf {
        self.home.join(".cargo/bin/mecanopro")
    }

    /// Mirrors install.sh: macOS ignores XDG_DATA_HOME.
    fn progress_dir(&self) -> PathBuf {
        if cfg!(target_os = "macos") {
            return self.home.join("Library/Application Support/mecanopro");
        }
        self.data.join("mecanopro")
    }

    fn cargo_calls(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn default_path(&self) -> String {
        format!("{}:{}", self.stub.display(), self.tools.display())
    }

    fn run_with_path(&self, path: &str, args: &[&str]) -> Output {
        self.run_with_env(path, args, &[])
    }

    fn run_with_env(&self, path: &str, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh");
        Command::new(self.tools.join("bash"))
            .arg(script)
            .args(args)
            .env_clear()
            .env("HOME", &self.home)
            .env("XDG_DATA_HOME", &self.data)
            .env("PATH", path)
            .env("CARGO_LOG", &self.log)
            .envs(extra.iter().copied())
            .stdin(Stdio::null())
            .output()
            .expect("run install.sh")
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with_path(&self.default_path(), args)
    }

    /// Installs once through the script so the fake binary exists.
    fn preinstall(&self) {
        let out = self.run(&["--install"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        fs::write(&self.log, "").expect("reset log");
    }
}

/// Output as plain text: ANSI escape sequences (`ESC [ ... final`) and `\r` removed.
fn text(bytes: &[u8]) -> String {
    let raw = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' if chars.peek() == Some(&'[') => {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn raw(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[test]
fn fresh_install_without_tty_runs_cargo_install() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let repo = env!("CARGO_MANIFEST_DIR");
    assert_eq!(
        env.cargo_calls(),
        format!("install --list\ninstall --path {repo} --locked\n")
    );
    assert!(is_executable(&env.bin()));
    let stdout = text(&out.stdout);
    assert!(stdout.contains(&format!(
        "Ensamblando la nave MecanoPro v{}",
        env!("CARGO_PKG_VERSION")
    )));
    assert!(stdout.contains(&format!(
        "Despegue completo. La nave quedó en {}",
        env.bin().display()
    )));
}

#[test]
fn reinstall_with_yes_uses_force_and_shows_versions() {
    let Some(env) = Env::new() else { return };
    env.preinstall();
    let out = env.run(&["--install", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let repo = env!("CARGO_MANIFEST_DIR");
    assert_eq!(
        env.cargo_calls(),
        format!("install --list\ninstall --path {repo} --locked --force\n")
    );
    assert!(text(&out.stdout).contains(&format!(
        "La nave MecanoPro v{FAKE_INSTALLED} ya está en el hangar (versión del código fuente: v{}).",
        env!("CARGO_PKG_VERSION")
    )));
    assert!(is_executable(&env.bin()));
}

#[test]
fn missing_cargo_prints_rustup_instructions_and_fails() {
    let Some(env) = Env::new() else { return };
    let path = env.tools.display().to_string();
    let out = env.run_with_path(&path, &["--install", "--yes"]);
    assert_ne!(out.status.code(), Some(0));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("No se encontró cargo"), "{stderr}");
    assert!(stderr.contains("curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"));
    assert_eq!(env.cargo_calls(), "");
    assert!(!env.bin().exists());
}

#[test]
fn path_warning_only_when_cargo_bin_not_in_path() {
    let Some(env) = Env::new() else { return };
    let bin_dir = env.home.join(".cargo/bin");
    let out = env.run(&[]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = text(&out.stdout);
    assert!(stdout.contains(&format!(
        "⚠ {} no está en tu PATH",
        bin_dir.display()
    )));
    assert!(stdout.contains(&format!("export PATH=\"{}:$PATH\"", bin_dir.display())));

    let in_path = format!("{}:{}", bin_dir.display(), env.default_path());
    let out = env.run_with_path(&in_path, &["--install", "--yes"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = text(&out.stdout);
    assert!(!stdout.contains("no está en tu PATH"), "{stdout}");
    assert!(stdout.contains("Lánzala con: mecanopro"), "{stdout}");
    assert!(!stdout.contains("export PATH="));
}

#[test]
fn uninstall_with_yes_removes_binary_and_keeps_progress() {
    let Some(env) = Env::new() else { return };
    env.preinstall();
    fs::create_dir_all(env.progress_dir()).expect("progress dir");
    fs::write(env.progress_dir().join("progress.json"), "{}").expect("progress file");
    let out = env.run(&["--uninstall", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(env.cargo_calls(), "install --list\nuninstall mecanopro\n");
    assert!(!env.bin().exists());
    assert!(env.progress_dir().join("progress.json").exists());
    let stdout = text(&out.stdout);
    assert!(stdout.contains("Aterrizaje completo. La nave volvió al hangar"), "{stdout}");
    assert!(stdout.contains("Progreso guardado conservado en"), "{stdout}");
}

#[test]
fn uninstall_with_purge_deletes_progress() {
    let Some(env) = Env::new() else { return };
    env.preinstall();
    fs::create_dir_all(env.progress_dir()).expect("progress dir");
    fs::write(env.progress_dir().join("progress.json"), "{}").expect("progress file");
    let out = env.run(&["--uninstall", "--purge"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(!env.bin().exists());
    assert!(!env.progress_dir().exists());
    assert!(text(&out.stdout).contains("Progreso guardado eliminado"));
}

#[test]
fn uninstall_when_not_installed_is_a_no_op() {
    let Some(env) = Env::new() else { return };
    fs::create_dir_all(env.progress_dir()).expect("progress dir");
    let out = env.run(&["--uninstall", "--purge"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        text(&out.stdout)
            .contains("La nave MecanoPro no está en el hangar: no hay nada que desinstalar.")
    );
    assert_eq!(env.cargo_calls(), "install --list\n");
    assert!(env.progress_dir().exists());
}

#[test]
fn unknown_flag_prints_usage_and_exits_2() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--bogus"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = text(&out.stderr);
    assert!(stderr.contains("Opción desconocida: --bogus"));
    assert!(stderr.contains("Uso: ./install.sh"));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(env.cargo_calls(), "");
}

#[test]
fn help_lists_every_flag() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--help"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = text(&out.stdout);
    for flag in [
        "Uso:",
        "--install",
        "--uninstall",
        "--purge",
        "--yes",
        "-y",
        "--help",
        "-h",
    ] {
        assert!(stdout.contains(flag), "missing {flag}: {stdout}");
    }
    assert_eq!(env.cargo_calls(), "");
}

#[test]
fn purge_without_uninstall_is_rejected() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--purge"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("--purge solo funciona con --uninstall"));
    assert!(text(&out.stderr).contains("Uso: ./install.sh"));
    assert_eq!(env.cargo_calls(), "");
    assert!(!env.bin().exists());
}

#[test]
fn conflicting_actions_are_rejected() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--install", "--uninstall"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("Elige solo una opción: --install o --uninstall"));
    assert_eq!(env.cargo_calls(), "");
    assert!(!env.bin().exists());
}

#[test]
fn uninstall_detects_registry_install_without_source_path() {
    let Some(env) = Env::new() else { return };
    env.preinstall();
    let out = env.run_with_env(
        &env.default_path(),
        &["--uninstall", "--yes"],
        &[("FAKE_REGISTRY", "1")],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(env.cargo_calls().contains("uninstall mecanopro"));
    assert!(!env.bin().exists());
}

#[test]
fn install_without_tty_prints_colored_banner() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--install"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let stdout = raw(&out.stdout);
    assert!(stdout.contains("\x1b[38;2;"), "{stdout}");
    assert!(stdout.contains("MECANOPRO"), "{stdout}");
    assert!(text(&out.stdout).contains(":: COMANDO CENTRAL ::"));
}

#[test]
fn help_starts_with_usage_and_has_no_banner() {
    let Some(env) = Env::new() else { return };
    let out = env.run(&["--help"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = raw(&out.stdout);
    assert!(stdout.starts_with("Uso: ./install.sh"), "{stdout}");
    assert!(!stdout.contains("MECANOPRO"), "{stdout}");
    assert!(!stdout.contains("COMANDO CENTRAL ::"), "{stdout}");
    assert!(!stdout.contains('\x1b'), "{stdout}");
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn failing_install_list_aborts_uninstall() {
    let Some(env) = Env::new() else { return };
    env.preinstall();
    let out = env.run_with_env(
        &env.default_path(),
        &["--uninstall", "--yes"],
        &[("FAKE_LIST_FAIL", "1")],
    );
    assert_ne!(out.status.code(), Some(0));
    assert!(!env.cargo_calls().contains("uninstall mecanopro"));
    assert!(env.bin().exists());
}
