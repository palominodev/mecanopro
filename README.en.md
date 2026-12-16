[Español](README.md) | English

# MecanoPro

[![CI](https://github.com/palominodev/mecanopro/actions/workflows/ci.yml/badge.svg)](https://github.com/palominodev/mecanopro/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/palominodev/mecanopro)](https://github.com/palominodev/mecanopro/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.87+](https://img.shields.io/badge/rust-1.87%2B-orange.svg)](https://www.rust-lang.org)

> **Touch typing for real Spanish, right in your terminal.**
> A distraction-free, 100% local terminal (TUI) touch-typing tutor written in Rust, built for Spanish-speaking developers and terminal users. Practice `ñ`, dead-key accents (`á é í ó ú`), diaeresis (`ü`) and inverted punctuation (`¿ ¡`). You only advance at **≥ 96% accuracy**, across 7 planetary tiers up to **150 WPM (750 CPM)**: *Hiperespacio*.

<p align="center"><img src="docs/media/demo.gif" alt="MecanoPro demo: the ship travels the galaxy map, lands on a planet and a Spanish sentence is typed live" width="900"></p>
<p align="center"><sub>The app and its lessons are in Spanish.</sub></p>

## Quick install (no Rust needed)

**Linux / macOS**

```bash
curl -fsSL https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.ps1 | iex
```

The installers download the latest release binary, verify its SHA-256 checksum against `SHA256SUMS.txt`, and install nothing on a mismatch. On Linux and macOS the binary goes to `~/.local/bin`; on Windows, to `%LOCALAPPDATA%\mecanopro\bin` (added to your user `PATH`). Then open a terminal and run:

```bash
mecanopro
```

### Other ways to install

These options compile the program, so you need [Rust](https://rustup.rs) 1.87 or later.

**With Cargo, straight from GitHub:**

```bash
cargo install --git https://github.com/palominodev/mecanopro
```

**From source**, using the repository installer ([`install.sh`](install.sh)):

```bash
git clone https://github.com/palominodev/mecanopro.git
cd mecanopro
./install.sh
```

**Update or uninstall** (from the repository folder):

```bash
./install.sh --install             # update to the source version
./install.sh --uninstall           # uninstall; keeps your progress
./install.sh --uninstall --purge   # uninstall and delete your progress too
```

**Run without installing:**

```bash
cargo run --release
```

### Requirements

| | |
| :--- | :--- |
| **Rust** | 1.87 or later, only when compiling from source |
| **Terminal** | Any ANSI/UTF-8 terminal. At 103×39 or larger you get the full star map; smaller terminals switch to a compact layout automatically |
| **Keyboard** | Spanish layout (`ñ`, dead-key accents, `¿ ¡`) |

## The golden rule

> **Accuracy and consistency over raw speed.**

Speed follows when your fingers hit the right keys with a steady rhythm. Typing fast with frequent mistakes sinks your net speed (every backspace costs you) and trains bad movements. That is why MecanoPro never unlocks the next tier below **96% accuracy**, no matter how fast you type.

## The 7 tiers (star map up to 150 WPM / 750 CPM)

Each tier is a planet on the star map. To unlock the next one you need **≥ 96% accuracy** and the tier's minimum speed.

| # | Planet | Target | Focus |
| :-: | :--- | :--- | :--- |
| 1 | Foundation | 50 CPM · 10 WPM | Home row (`asdf`, `jklñ`) without looking at the keyboard |
| 2 | Full Alphabet | 100 CPM · 20 WPM | Full alphabet and every finger's reach |
| 3 | Spanish Orthography | 175 CPM · 35 WPM | Dead-key accents, `ñ`, `ü`, `¿? ¡!`, `ch`, `ll`, `rr` |
| 4 | Numbers & Symbols | 275 CPM · 55 WPM | Number row, operators and code symbols (`{ } [ ] ( ) _ & \| $ # @`) |
| 5 | Speed & Cadence | 400 CPM · 80 WPM | Most frequent Spanish letter clusters and words, continuous rhythm |
| 6 | Fluency & Endurance | 550 CPM · 110 WPM | Literary prose and long-text endurance |
| 7 | Grand Master (*Hiperespacio*) | **750 CPM · 150 WPM** | Elite speed with classic literature |

## Screenshots

<table>
<tr><td width="50%"><img src="docs/media/mapa.png" alt="Galaxy map with your progress per planet"><br><sub>Galaxy map with your progress per planet</sub></td><td width="50%"><img src="docs/media/observatorio.png" alt="Orbital observatory of the current planet"><br><sub>Orbital observatory of the current planet</sub></td></tr>
<tr><td width="50%"><img src="docs/media/practica.png" alt="Practice: a mistake is flagged and you only advance once it is fixed"><br><sub>Practice: a mistake is flagged and you only advance once it is fixed</sub></td><td width="50%"><img src="docs/media/resumen.png" alt="Summary: you only pass at ≥ 96% accuracy"><br><sub>Summary: you only pass at ≥ 96% accuracy</sub></td></tr>
</table>

## Features

**Terminal UI**
- Instant keystroke feedback, built on Ratatui and Crossterm.
- Live CPM, WPM and accuracy while you type.
- Interactive on-screen keyboard that highlights the next key and each finger's zone.
- Fully keyboard-driven, with vim-style shortcuts (`h j k l`, `g G`).

**Analytics and adaptive practice**
- End-of-session summary: speed, accuracy and consistency (variation between keystrokes).
- Weak-key table with attempts, errors and latency per key.
- Adaptive drill that has you practice the words you miss most.
- Session history and personal bests per lesson.

**Privacy**
- Works offline. Your progress lives in a file on your machine and is never sent anywhere.

## Controls

| Screen | Key | Action |
| :--- | :--- | :--- |
| Star map | `←` `→` / `h` `l` | Move between planets |
| | `Home` `End` / `g` `G` | First / last planet |
| | `Enter` | Land on the planet; once docked, open the observatory |
| | `d` | Adaptive drill |
| | `e` | Statistics |
| | `b` | Session history |
| | `q` | Quit |
| Observatory | `Enter` / `Esc` | Open lessons / back to the map |
| Lessons | `↑` `↓` / `k` `j` | Select a lesson |
| | `PgUp` `PgDn` / `Ctrl+b` `Ctrl+f` / `Ctrl+u` `Ctrl+d` | Scroll by page |
| | `Home` `End` / `g` `G` | First / last lesson |
| | `Enter` | Start the lesson |
| | `Esc` / `←` / `h` / `q` / `Backspace` | Back to the map |
| Practice | `Tab` | Restart the session |
| | `Esc` | Abandon the session |
| Summary | `Enter` / `s` | Next lesson |
| | `r` | Retry |
| | `Esc` / `m` | Back to the menu |
| Statistics | `1` / `2` / `3` | Tabs: keyboard, evolution, table |
| | `Tab` / `Shift+Tab` | Next / previous tab |
| | `d` | Adaptive drill |
| Statistics / History | `Esc` / `Enter` / `q` | Back to the map |
| Any screen | `Ctrl+C` | Quit |

The mouse works too: the wheel scrolls planets and lessons, and a click selects (clicking the current selection again opens it).

## Your data

All your progress is stored in a single local file:

| System | Path |
| :--- | :--- |
| Linux | `~/.local/share/mecanopro/progress.json` (or `$XDG_DATA_HOME/mecanopro/progress.json`) |
| macOS | `~/Library/Application Support/mecanopro/progress.json` |
| Windows | `%APPDATA%\mecanopro\progress.json` |

It holds your unlocked tiers, personal bests, per-key statistics and session history; older sessions are rolled up into daily totals so the file stays bounded. To start over, delete the file; to back it up, copy it.

The file carries a schema version and is migrated forward automatically when you update. If it ever becomes unreadable, it is never overwritten: it is renamed to `progress.corrupt-<timestamp>.json` in the same folder so you can recover it. No telemetry, no accounts, no network.

## Architecture

Hexagonal architecture: the typing logic does not depend on the terminal.

```
src/
├── core/      # Pure domain: typing engine, metrics, curriculum, word pools (no crossterm/ratatui)
├── tui/       # Presentation: keyboard and mouse events, Ratatui rendering, components
├── storage/   # Local JSON persistence (serde_json + dirs)
└── main.rs    # Entry point and terminal setup
```

- `src/core/` is tested headless with `cargo test`.
- Spanish characters (`ñ`, `á`, `¿`) are handled as Unicode grapheme clusters with their real column width.
- All timing uses monotonic clocks (`std::time::Instant`).

To contribute: `cargo test` and `cargo clippy -- -D warnings` must pass cleanly. The full rules live in [`AGENTS.md`](AGENTS.md).

### Recording the demo

The GIF and screenshots in `docs/media/` come from a script. To regenerate them (requires [`vhs`](https://github.com/charmbracelet/vhs) and `ttyd`):

```bash
demo/record.sh
```

It uses demo progress in a temporary folder, so your real progress is never touched. The `MECANOPRO_DEMO_TEXT` variable replaces any lesson's text with the one you give and saves no result; it exists only for recording demos.

## Roadmap

Session history already records the data these need, but they are not built yet:

- **Error heatmap** on the keyboard, replacing the weak-key table.
- **Confusion matrix**: which key you press when you miss a given key.
- **Per-hand and per-finger latency.**
- **JSON export and import** to move your progress between machines.
- **Net WPM on screen**: already computed and saved, not shown yet.

## License

[MIT](LICENSE) © 2026 palominodev
