# MecanoPro

> High-performance terminal (TUI) touch typing tutor in Rust, tailored for the Spanish keyboard layout and orthography, with a mastery target of **150 WPM (750 CPM) at $\ge 96\%$ accuracy**.

## Overview

MecanoPro is a lightweight, distraction-free **Terminal User Interface (TUI)** built in Rust. It is engineered specifically around the phonotactics, orthography, and keyboard ergonomics of the Spanish language (dead keys/tildes `á é í ó ú`, diaeresis `ü`, `ñ`, inverted punctuation `¿ ¡`, and high-frequency Spanish bigrams/trigrams).

---

## The Golden Rule of Touch Typing

> **Accuracy & Consistency > Raw Speed**
> 
> Typing speed is a natural byproduct of motor accuracy and rhythm. Typing fast with frequent mistakes collapses net typing speed due to backspacing and disrupts neuromuscular patterning. MecanoPro enforces a strict **$\ge 96\%$ accuracy gate** before unlocking subsequent tiers.

---

## Progressive Difficulty & Curriculum (150 WPM / 750 CPM Target)

| Tier | Target CPM | Target WPM | Focus & Unlocking Criteria |
| :--- | :--- | :--- | :--- |
| **Tier 1: Foundation** | 50 CPM | 10 WPM | Home row basics (`asdf`, `jklñ`). Strict "no looking at keyboard" discipline. $\ge 96\%$ accuracy. |
| **Tier 2: Full Alphabet & Reach** | 100 CPM | 20 WPM | Full alphabet reaches (`q`, `w`, `e`, `r`, `t`, `y`, `u`, `i`, `o`, `p`, `z`, `x`, `c`, `v`, `b`, `n`, `m`). $\ge 96\%$ accuracy. |
| **Tier 3: Spanish Orthography** | 175 CPM | 35 WPM | Dead keys & accents (`´` + vowel), `ñ`, `ü`, punctuation (`¿?`, `¡!`, `;`, `:`), digraphs (`ch`, `ll`, `rr`). $\ge 96\%$ accuracy. |
| **Tier 4: Numbers & Code Symbols** | 275 CPM | 55 WPM | Top number row (1-0), arithmetic operators (`+ - * / = < > %`), syntax delimiters (`{ } [ ] ( ) _ & \| $ # @`). $\ge 96\%$ accuracy. |
| **Tier 5: Speed & Cadence** | 400 CPM | 80 WPM | High-frequency Spanish n-grams, top common words, continuous rhythmic bursts without pauses. $\ge 96\%$ accuracy. |
| **Tier 6: Advanced Fluency & Endurance** | 550 CPM | 110 WPM | Literary prose (Gabriel García Márquez, Jorge Luis Borges), dense philosophical essays, sustained typing endurance. $\ge 96\%$ accuracy. |
| **Tier 7: Grand Master (Hiperespacio)** | **750 CPM** | **150 WPM** | Elite competitive typing speed, classical literature (*Don Quijote*, *Rayuela*), final Grand Master certification at $\ge 96\%$ accuracy. |

---

## Core Pillars & Features

### 1. Terminal UI Experience (Ratatui + Crossterm)
- Ultra-low latency, zero-lag keystroke feedback.
- Real-time CPM/WPM gauges and live accuracy monitors.
- Interactive keyboard map visualizer rendered directly with Unicode/ANSI blocks.
- 100% keyboard-driven workflow with vim-friendly and intuitive keybindings.

### 2. Analytics & Diagnostics Engine
- **Speed**: CPM (Characters Per Minute) and WPM, live during a session and in the end-of-session summary.
- **Precision**: Accuracy percentage and consistency index (standard deviation of keystroke latency).
- **Diagnostics**:
  - Per-key attempt/error/latency statistics, surfaced as a weak-key table.
  - Adaptive drills that review the words you fail most (with real-word fallback while there is no word history yet), fed by typing.

### 3. Persistence (XDG Standard)
- Stored locally at `$XDG_DATA_HOME/mecanopro/progress.json` (or `~/.local/share/mecanopro/`).
- Versioned schema with forward migration; a corrupt file is quarantined, never overwritten.
- Track tier unlocks, personal bests, and weak keys and words over time.
- Per-session history — typing and drills — with older sessions rolled up into daily aggregates so the file stays bounded.

---

## Architecture

Clean/Hexagonal Architecture separating pure domain logic from terminal rendering:

```
src/
├── core/                  # Pure Rust domain (Zero crossterm/ratatui dependency)
│   ├── engine.rs          # Typing session state machine & keystroke evaluator
│   ├── metrics.rs         # CPM, WPM, accuracy, consistency, and progression gate
│   ├── curriculum.rs      # Tiers, lessons, word pools, and adaptive text generators
│   └── model.rs           # Core domain types (KeyStroke, Session, Metrics)
│
├── tui/                   # Presentation & Terminal I/O layer
│   ├── app.rs             # Application state coordinator & event loop
│   ├── event.rs           # Terminal input event stream (Crossterm backend)
│   ├── ui.rs              # Ratatui rendering pipeline
│   ├── components/        # Practice area, stats dashboard
│   └── theme.rs           # Color palettes and styling tokens
│
├── storage/               # XDG filesystem persistence (serde_json)
│   └── repository.rs
│
└── main.rs                # Entrypoint & DI wiring
```

### Key Architectural Invariants
1. **Headless Domain Core**: `src/core/` compiles and runs independently of any terminal backend, making unit testing lightning fast via `cargo test`.
2. **UTF-8 & Unicode Correctness**: Spanish characters (`ñ`, `á`, `¿`) and dead key combinations are handled via Unicode grapheme clusters and proper terminal column display width.
3. **Monotonic Clocks**: All latency and duration calculations use `std::time::Instant`.

---

## Technology Stack

- **Language**: Rust (Edition 2021 / 2024)
- **TUI Framework**: `ratatui` + `crossterm`
- **Unicode Utilities**: `unicode-segmentation`, `unicode-width`
- **Serialization**: `serde`, `serde_json`
- **Directories**: `dirs` (XDG standard compliance)
- **Testing**: Native `cargo test`

---

## Instalación

### Requisitos

| | |
| :--- | :--- |
| **Rust** | 1.85 o superior (el proyecto usa la edición 2024) |
| **Terminal** | Cualquier terminal ANSI/UTF-8. Con 103x39 o más se ve el mapa estelar completo; en terminales más chicas se usa automáticamente un diseño compacto |
| **Teclado** | Pensado para la distribución española (`ñ`, tildes con tecla muerta, `¿ ¡`) |
| **Sistema operativo** | Cualquiera donde funcione Rust |

Si no tienes Rust, instálalo con [rustup](https://rustup.rs):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Si ya lo tienes, comprueba la versión con `rustc --version` y actualízalo con `rustup update` si es anterior a 1.85.

### Opción 1: instalar directo desde GitHub

Un solo comando, sin clonar el repositorio:

```bash
cargo install --git https://github.com/palominodev/mecanopro
```

### Opción 2: instalar desde el código fuente

```bash
git clone https://github.com/palominodev/mecanopro.git
cd mecanopro
./install.sh
```

El script comprueba que tengas Rust, detecta si ya hay una versión instalada (y ofrece actualizarla) y avisa si la carpeta de Cargo no está en tu `PATH`. Habla en español con la temática de la nave: logo, colores y una animación de despegue y aterrizaje. Ejecuta `./install.sh --help` para ver todas las opciones.

Cualquiera de las dos opciones deja el programa `mecanopro` en `~/.cargo/bin`, así que puedes abrirlo desde cualquier carpeta:

```bash
mecanopro
```

Si la terminal dice que no encuentra el comando, agrega la carpeta de Cargo a tu `PATH`:

```bash
export PATH="$HOME/.cargo/bin:$PATH"   # agrega esta línea a ~/.bashrc o ~/.zshrc
```

### Actualizar y desinstalar

Con el instalador, desde la carpeta del repositorio:

```bash
./install.sh --install             # actualizar a la versión del código
./install.sh --uninstall           # desinstalar; conserva tu progreso
./install.sh --uninstall --purge   # desinstalar y borrar también tu progreso
```

Tu progreso se conserva por defecto; en una terminal, el script pregunta antes de borrarlo.

Si instalaste desde GitHub (opción 1):

```bash
cargo install --git https://github.com/palominodev/mecanopro --force   # actualizar a la última versión
cargo uninstall mecanopro                                              # desinstalar
```

Desinstalar no borra tu progreso (ver la sección siguiente).

### Ejecutar sin instalar

Desde la carpeta del repositorio clonado:

```bash
cargo run --release      # compilar y abrir
cargo test               # correr las pruebas
```

La versión de depuración (sin `--release`) tarda bastante más en arrancar; usa `--release` para practicar.

## Your Data

Progress is stored locally, in a single file:

```
~/.local/share/mecanopro/progress.json
```

It holds your tier unlocks, personal bests, per-key statistics and session history. Nothing is sent anywhere. To start over, delete the file — MecanoPro recreates it on the next run. To back it up, copy it.

The file carries a schema version and is migrated forward automatically. An unreadable file is never silently overwritten: it is renamed to `progress.corrupt-<timestamp>.json` beside the original so you can recover it.

---

## Roadmap

Session history records everything these need, but none of them is built yet:

- **Error heatmap** — per-key error frequency rendered as a keyboard heatmap, replacing today's plain weak-key table.
- **Confusion matrix** — which key you actually press when you miss a given key. The data (`expected`, `actual`) is captured per keystroke; only the aggregation is missing.
- **Per-hand / per-finger latency** — finger-zone mapping already exists for keyboard colouring; it is not yet aggregated into timing statistics.
- **JSON export / import** — move your progress between machines.
- **Net WPM display** — computed and persisted today, not shown anywhere in the UI.
