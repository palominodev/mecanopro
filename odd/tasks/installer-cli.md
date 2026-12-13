# installer-cli

Smart install/uninstall CLI for MecanoPro: one `install.sh` at the repo root.
Branch `feat/installer-cli`, worktree `.worktree/installer-cli`.

## Specs

- S1 Format (user choice): "Script install.sh" — a single file: `./install.sh` installs, `./install.sh --uninstall` uninstalls. Works before the program is compiled.
- S2 "Detectar Rust/cargo y guiar": if `cargo` is missing, explain how to install Rust (rustup command from README) and, in interactive mode, offer to run rustup; in non-interactive mode print the instructions and exit non-zero without installing anything.
- S3 "Detectar instalación previa": if mecanopro is already installed (`cargo install --list`), show the installed version and the source version (Cargo.toml) and let the user choose update/reinstall or cancel. With `--yes`, proceed with reinstall.
- S4 "Verificar PATH y probar el binario": after install, warn (with the exact `export PATH=...` line) if `~/.cargo/bin` (or `$CARGO_HOME/bin`) is not in PATH, and check that the installed binary exists and is executable. Do NOT launch the TUI.
- S5 "Menú interactivo + modo no interactivo": with no action flag and a TTY on stdin, show a menu (install / uninstall / exit). Flags: `--install`, `--uninstall`, `--purge`, `--yes`/`-y`, `--help`/`-h`. Unknown flag → usage on stderr, exit 2. No TTY and no action flag → install.
- S6 Progress on uninstall (user choice): "Preguntar, conservarlo por defecto": uninstall asks whether to delete saved progress, default No. `--purge` deletes it without asking. `--yes` without `--purge` keeps it. Data dir: `${XDG_DATA_HOME:-$HOME/.local/share}/mecanopro` on Linux, `$HOME/Library/Application Support/mecanopro` on macOS. Uninstall when not installed: say so, exit 0.

## Tasks

- T1 S1-S6 — worker — install.sh + tests/installer.rs (cargo test, fake `cargo` stub in temp PATH/HOME) + README Installation/Uninstall section. Risk: item 5 (installer). Commit: see git log (feat(install)).

## Log

- L1 User: "Vamos a crea un cli inteligente para la instalación y desinstalación"
- L2 User answers: format = Script install.sh; smart = detect Rust/cargo and guide, detect previous install, verify PATH and test binary, interactive menu + non-interactive mode; progress = ask, keep by default (--purge deletes).
- L3 User: "Vamos a trabajarlo en un worktree" → worktree `/home/palominodev/Proyectos/mecanopro-installer` from master.
- L4 User: "el worktree lo quiero trabajar en /mecanopro/.worktree/... (ponlo como regla de proyecto" → worktree moved to `.worktree/installer-cli`; rule added to AGENTS.md §4.4; `.worktree/` git-ignored.
- L5 Verify (item 5): S1-S4, S6 pass; S5 failed (D1: --purge without --uninstall silently installed). Fixed inline with RED-first tests: D1 (--purge requires --uninstall; conflicting actions exit 2), A1 (registry install line `mecanopro vX:` detected), A2 (failing `cargo install --list` aborts). cargo test: 321+13+2 pass; clippy clean. Worktree rule commit: 037fa4e.
- L6 Native review (lineage review-8d679acc846818c7, lenses risk/resilience/reliability): R3-001 (installer tests broke on macOS data dir) fixed in 51afe80; approved and acknowledged. 11 advisory findings left as follow-ups (CARGO_INSTALL_ROOT, --install no-op exit 0 without TTY, relative XDG_DATA_HOME, silent test skip, untested interactive paths). Slice: 3 commits, ~605 authored lines (over ~400; single feature, deliver as one PR).
