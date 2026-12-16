Español | [English](README.en.md)

# MecanoPro

[![CI](https://github.com/palominodev/mecanopro/actions/workflows/ci.yml/badge.svg)](https://github.com/palominodev/mecanopro/actions/workflows/ci.yml)
[![Última versión](https://img.shields.io/github/v/release/palominodev/mecanopro)](https://github.com/palominodev/mecanopro/releases/latest)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue.svg)](LICENSE)
[![Rust 1.87+](https://img.shields.io/badge/rust-1.87%2B-orange.svg)](https://www.rust-lang.org)

> **Mecanografía en español de verdad, directo en tu terminal.**
> Un tutor de mecanografía para la terminal (TUI), escrito en Rust, sin distracciones y 100 % local, pensado para quienes programan y viven en la terminal en español. Practica con `ñ`, tildes con tecla muerta (`á é í ó ú`), diéresis (`ü`) y signos de apertura (`¿ ¡`). Solo avanzas con **≥ 96 % de precisión**, a lo largo de 7 niveles planetarios hasta **150 WPM (750 CPM)**: el *Hiperespacio*.

<p align="center"><img src="docs/media/demo.gif" alt="Demo de MecanoPro: la nave recorre el mapa galáctico, aterriza en un planeta y se escribe una frase en español en vivo" width="900"></p>

## Instalación rápida (sin Rust)

**Linux / macOS**

```bash
curl -fsSL https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.ps1 | iex
```

Los instaladores descargan el binario de la última versión publicada, comprueban su suma SHA-256 contra `SHA256SUMS.txt` y no instalan nada si no coincide. En Linux y macOS el programa queda en `~/.local/bin`; en Windows, en `%LOCALAPPDATA%\mecanopro\bin` (que se agrega al `PATH` del usuario). Después, abre una terminal y escribe:

```bash
mecanopro
```

### Otras formas de instalar

Estas opciones compilan el programa, así que necesitas [Rust](https://rustup.rs) 1.87 o superior.

**Con Cargo, directo desde GitHub:**

```bash
cargo install --git https://github.com/palominodev/mecanopro
```

**Desde el código fuente**, con el instalador del repositorio ([`install.sh`](install.sh)):

```bash
git clone https://github.com/palominodev/mecanopro.git
cd mecanopro
./install.sh
```

**Actualizar o desinstalar** (desde la carpeta del repositorio):

```bash
./install.sh --install             # actualizar a la versión del código
./install.sh --uninstall           # desinstalar; conserva tu progreso
./install.sh --uninstall --purge   # desinstalar y borrar también tu progreso
```

**Ejecutar sin instalar:**

```bash
cargo run --release
```

### Requisitos

| | |
| :--- | :--- |
| **Rust** | 1.87 o superior, solo si compilas desde el código fuente |
| **Terminal** | Cualquier terminal ANSI/UTF-8. Con 103×39 o más ves el mapa estelar completo; en terminales más pequeñas se usa automáticamente un diseño compacto |
| **Teclado** | Distribución española (`ñ`, tildes con tecla muerta, `¿ ¡`) |

## La regla de oro

> **Precisión y constancia antes que velocidad.**

La velocidad llega sola cuando los dedos aciertan con ritmo. Escribir rápido y equivocarse a menudo hunde tu velocidad neta (por cada retroceso) y entrena malos movimientos. Por eso MecanoPro no desbloquea el siguiente nivel si tu precisión es menor a **96 %**, sin importar lo rápido que escribas.

## Los 7 niveles (mapa estelar hasta 150 WPM / 750 CPM)

Cada nivel es un planeta del mapa estelar. Para desbloquear el siguiente necesitas **≥ 96 % de precisión** y la velocidad mínima del nivel.

| # | Planeta | Meta | Enfoque |
| :-: | :--- | :--- | :--- |
| 1 | Cimientos | 50 CPM · 10 WPM | Fila guía (`asdf`, `jklñ`) sin mirar el teclado |
| 2 | Alfabeto | 100 CPM · 20 WPM | Alfabeto completo y alcance de cada dedo |
| 3 | Ortografía | 175 CPM · 35 WPM | Tildes con tecla muerta, `ñ`, `ü`, `¿? ¡!`, `ch`, `ll`, `rr` |
| 4 | Símbolos | 275 CPM · 55 WPM | Fila numérica, operadores y símbolos de código (`{ } [ ] ( ) _ & \| $ # @`) |
| 5 | Cadencia | 400 CPM · 80 WPM | Combinaciones y palabras más frecuentes del español, ritmo continuo |
| 6 | Fluidez | 550 CPM · 110 WPM | Prosa literaria y resistencia en textos largos |
| 7 | Maestría (*Hiperespacio*) | **750 CPM · 150 WPM** | Velocidad de élite con literatura clásica |

## Capturas

<table>
<tr><td width="50%"><img src="docs/media/mapa.png" alt="Mapa galáctico con tu progreso por planeta"><br><sub>Mapa galáctico con tu progreso por planeta</sub></td><td width="50%"><img src="docs/media/observatorio.png" alt="Observatorio orbital del planeta actual"><br><sub>Observatorio orbital del planeta actual</sub></td></tr>
<tr><td width="50%"><img src="docs/media/practica.png" alt="Práctica: el error queda marcado y no avanzas hasta corregirlo"><br><sub>Práctica: el error queda marcado y no avanzas hasta corregirlo</sub></td><td width="50%"><img src="docs/media/resumen.png" alt="Resumen: solo pasas con ≥ 96 % de precisión"><br><sub>Resumen: solo pasas con ≥ 96 % de precisión</sub></td></tr>
</table>

## Qué incluye

**Interfaz de terminal**
- Respuesta inmediata a cada tecla, construida con Ratatui y Crossterm.
- CPM, WPM y precisión en vivo mientras escribes.
- Teclado interactivo en pantalla que marca la tecla siguiente y la zona de cada dedo.
- Todo se maneja con el teclado, con atajos estilo vim (`h j k l`, `g G`).

**Análisis y práctica adaptativa**
- Resumen al terminar cada sesión: velocidad, precisión y constancia (variación entre pulsaciones).
- Tabla de teclas débiles con intentos, errores y latencia por tecla.
- Repaso adaptativo que te hace practicar las palabras que más fallas.
- Historial de sesiones y mejores marcas por lección.

**Privacidad**
- Funciona sin conexión. Tu progreso vive en un archivo de tu equipo y nunca se envía a ningún sitio.

## Controles

| Pantalla | Tecla | Acción |
| :--- | :--- | :--- |
| Mapa estelar | `←` `→` / `h` `l` | Moverse entre planetas |
| | `Inicio` `Fin` / `g` `G` | Primer / último planeta |
| | `Enter` | Aterrizar en el planeta; con la nave ya posada, abrir el observatorio |
| | `d` | Repaso adaptativo |
| | `e` | Estadísticas |
| | `b` | Historial de sesiones |
| | `q` | Salir |
| Observatorio | `Enter` / `Esc` | Ver las lecciones / volver al mapa |
| Lecciones | `↑` `↓` / `k` `j` | Elegir lección |
| | `RePág` `AvPág` / `Ctrl+b` `Ctrl+f` / `Ctrl+u` `Ctrl+d` | Desplazarse por página |
| | `Inicio` `Fin` / `g` `G` | Primera / última lección |
| | `Enter` | Empezar la lección |
| | `Esc` / `←` / `h` / `q` / `Retroceso` | Volver al mapa |
| Práctica | `Tab` | Reiniciar la sesión |
| | `Esc` | Abandonar la sesión |
| Resumen | `Enter` / `s` | Siguiente lección |
| | `r` | Repetir |
| | `Esc` / `m` | Volver al menú |
| Estadísticas | `1` / `2` / `3` | Pestañas: teclado, evolución, tabla |
| | `Tab` / `Shift+Tab` | Pestaña siguiente / anterior |
| | `d` | Repaso adaptativo |
| Estadísticas / Historial | `Esc` / `Enter` / `q` | Volver al mapa |
| En cualquier pantalla | `Ctrl+C` | Salir |

También puedes usar el ratón: la rueda recorre los planetas y las lecciones, y un clic selecciona (un segundo clic sobre lo ya seleccionado lo abre).

## Tus datos

Todo tu progreso se guarda en un único archivo local:

| Sistema | Ruta |
| :--- | :--- |
| Linux | `~/.local/share/mecanopro/progress.json` (o `$XDG_DATA_HOME/mecanopro/progress.json`) |
| macOS | `~/Library/Application Support/mecanopro/progress.json` |
| Windows | `%APPDATA%\mecanopro\progress.json` |

Contiene tus niveles desbloqueados, mejores marcas, estadísticas por tecla e historial de sesiones; las sesiones antiguas se resumen por día para que el archivo no crezca sin límite. Para empezar de cero, borra el archivo; para hacer una copia de seguridad, cópialo.

El archivo lleva una versión de esquema y se migra solo cuando actualizas. Si alguna vez no se puede leer, nunca se sobrescribe: se renombra a `progress.corrupt-<timestamp>.json` en la misma carpeta para que puedas recuperarlo. Sin telemetría, sin cuentas, sin red.

## Arquitectura

Arquitectura hexagonal: la lógica de mecanografía no depende de la terminal.

```
src/
├── core/      # Dominio puro: motor de escritura, métricas, currículo, palabras (sin crossterm/ratatui)
├── tui/       # Presentación: eventos de teclado y ratón, renderizado con Ratatui, componentes
├── storage/   # Persistencia local en JSON (serde_json + dirs)
└── main.rs    # Arranque y configuración de la terminal
```

- `src/core/` se prueba sin terminal con `cargo test`.
- Los caracteres del español (`ñ`, `á`, `¿`) se manejan como grafemas Unicode con su ancho real en columnas.
- Todos los tiempos se miden con relojes monotónicos (`std::time::Instant`).

Para contribuir: `cargo test` y `cargo clippy -- -D warnings` deben pasar sin errores. Las reglas completas están en [`AGENTS.md`](AGENTS.md).

### Grabar la demo

Los GIF y las capturas de `docs/media/` salen de un guion. Para regenerarlos (requiere [`vhs`](https://github.com/charmbracelet/vhs) y `ttyd`):

```bash
demo/record.sh
```

Usa un progreso de demostración en una carpeta temporal, así que tu progreso real no se toca. La variable `MECANOPRO_DEMO_TEXT` reemplaza el texto de cualquier lección por el que indiques y no guarda ningún resultado; existe solo para grabar demos.

## Hoja de ruta

El historial ya guarda los datos necesarios para estas funciones, pero aún no están construidas:

- **Mapa de calor de errores** sobre el teclado, en lugar de la tabla de teclas débiles.
- **Matriz de confusión**: qué tecla pulsas cuando fallas una tecla concreta.
- **Latencia por mano y por dedo.**
- **Exportar e importar** tu progreso en JSON para moverlo entre equipos.
- **WPM neto en pantalla**: ya se calcula y se guarda, pero todavía no se muestra.

## Licencia

[MIT](LICENSE) © 2026 palominodev
