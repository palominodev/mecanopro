#!/usr/bin/env bash
# Install or uninstall MecanoPro from this source checkout.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${CARGO_HOME:-$HOME/.cargo}/bin"
BIN_PATH="$BIN_DIR/mecanopro"
RUSTUP_CMD="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"

if [ "$(uname -s)" = "Darwin" ]; then
    DATA_DIR="$HOME/Library/Application Support/mecanopro"
else
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/mecanopro"
fi

# Game palette (24-bit ANSI). Always emitted, with or without a TTY (S7).
BLUE=$'\033[38;2;122;162;247m'   # Laser Blue
PURPLE=$'\033[38;2;187;154;247m' # Nebula Purple
CYAN=$'\033[38;2;0;240;255m'     # Hyper Cyan
GREEN=$'\033[38;2;57;255;20m'    # Plasma Green
GOLD=$'\033[38;2;255;215;0m'     # Solar Gold
RED=$'\033[38;2;255;85;85m'
BOLD=$'\033[1m'
RESET=$'\033[0m'

usage() {
    cat <<EOF
Uso: ./install.sh [OPCIONES]

Instala o desinstala la nave MecanoPro (el binario va a $BIN_DIR).
Sin opción de acción, en una terminal muestra el menú de COMANDO CENTRAL;
si no hay terminal, instala.

Opciones:
  --install     Instalar MecanoPro (reinstala/actualiza si ya está instalada)
  --uninstall   Desinstalar MecanoPro (el progreso guardado se conserva por defecto)
  --purge       Con --uninstall: borra también el progreso guardado sin preguntar
  -y, --yes     Responder sí a las confirmaciones (reinstala; conserva el progreso)
  -h, --help    Mostrar esta ayuda y salir
EOF
}

banner() {
    printf '%s\n' \
        "" \
        "${BLUE}        ▄▄███▄▄${RESET}" \
        "${BLUE}      ▄█${CYAN}▀▀${BLUE}███${CYAN}▀▀${BLUE}█▄${RESET}" \
        "${BLUE}      ▀▀▀${PURPLE}▄█▄${BLUE}▀▀▀${RESET}" \
        "${GOLD}        ▀ ▀ ▀${RESET}" \
        "${BOLD}${PURPLE}      MECANOPRO${RESET}" \
        "${CYAN}  :: COMANDO CENTRAL ::${RESET}" \
        ""
}

step() { printf '%s▸%s %s\n' "$CYAN" "$RESET" "$1"; }
ok() { printf '  %s✔%s %s\n' "$GREEN" "$RESET" "$1"; }
warn() { printf '  %s⚠%s %s\n' "$GOLD" "$RESET" "$1"; }
fail() { printf '%s✖%s %s\n' "$RED" "$RESET" "$1" >&2; }

# fly "pad1 pad2 ..." -> draws the rocket at each padding on one line (≤ 0.6 s).
fly() {
    local pad
    for pad in $1; do
        printf '\r%s%*s🚀%s%*s' "$GOLD" "$pad" "" "$RESET" 12 ""
        sleep 0.1 2>/dev/null || true
    done
    printf '\n'
}

takeoff() { fly "0 4 8 12 16"; }
landing() { fly "16 12 8 4 0"; }

ACTION=""
PURGE=0
YES=0
for arg in "$@"; do
    case "$arg" in
        --install | --uninstall)
            if [ -n "$ACTION" ] && [ "$ACTION" != "${arg#--}" ]; then
                fail "Elige solo una opción: --install o --uninstall"
                usage >&2
                exit 2
            fi
            ACTION="${arg#--}"
            ;;
        --purge) PURGE=1 ;;
        -y | --yes) YES=1 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            fail "Opción desconocida: $arg"
            usage >&2
            exit 2
            ;;
    esac
done

if [ "$PURGE" -eq 1 ] && [ "$ACTION" != "uninstall" ]; then
    fail "--purge solo funciona con --uninstall"
    usage >&2
    exit 2
fi

INTERACTIVE=0
if [ -t 0 ]; then
    INTERACTIVE=1
fi

# ask "question" -> 0 for yes, 1 for no (default No). Only call when interactive.
ask() {
    local answer=""
    printf '%s?%s %s [s/N] ' "$PURPLE" "$RESET" "$1"
    read -r answer </dev/tty || answer=""
    case "$answer" in
        s | S | si | SI | Si | sí | Sí | SÍ | y | Y | yes | YES | Yes) return 0 ;;
        *) return 1 ;;
    esac
}

print_rustup_help() {
    fail "No se encontró cargo. La nave MecanoPro necesita el motor Rust (1.85 o más reciente)."
    echo "  Instala Rust con rustup:" >&2
    echo "  $RUSTUP_CMD" >&2
    echo "  Luego abre una terminal nueva (o ejecuta: . \"\$HOME/.cargo/env\") y vuelve a ejecutar ./install.sh." >&2
}

installed_version() {
    local line list
    list="$(cargo install --list)" || return 1
    while IFS= read -r line; do
        if [[ "$line" =~ ^mecanopro\ v([^ :]+)[\ :] ]]; then
            echo "${BASH_REMATCH[1]}"
            return 0
        fi
    done <<<"$list"
    return 0
}

source_version() {
    local line
    while IFS= read -r line; do
        if [[ "$line" =~ ^version\ *=\ *\"([^\"]+)\" ]]; then
            echo "${BASH_REMATCH[1]}"
            return 0
        fi
    done <"$REPO_DIR/Cargo.toml"
    echo "desconocida"
}

do_install() {
    step "Escaneando sistemas de la nave…"
    if ! command -v cargo >/dev/null 2>&1; then
        print_rustup_help
        if [ "$INTERACTIVE" -eq 1 ] && ask "¿Ejecutar ahora el instalador de rustup?"; then
            bash -c "$RUSTUP_CMD"
            export PATH="$BIN_DIR:$PATH"
        fi
        if ! command -v cargo >/dev/null 2>&1; then
            exit 1
        fi
    fi
    ok "Motor Rust detectado"

    local installed src
    installed="$(installed_version)"
    src="$(source_version)"
    local force=()
    if [ -n "$installed" ]; then
        warn "La nave MecanoPro v$installed ya está en el hangar (versión del código fuente: v$src)."
        if [ "$YES" -eq 1 ]; then
            step "Reensamblando la nave MecanoPro v$src… 🚀"
        elif [ "$INTERACTIVE" -eq 1 ]; then
            if ! ask "¿Actualizar/reinstalar desde el código fuente?"; then
                ok "Misión cancelada. No se cambió nada."
                exit 0
            fi
            step "Reensamblando la nave MecanoPro v$src… 🚀"
        else
            ok "No se cambió nada. Ejecuta ./install.sh --install --yes para reinstalar."
            exit 0
        fi
        force=(--force)
    else
        step "Ensamblando la nave MecanoPro v$src… 🚀"
    fi

    cargo install --path "$REPO_DIR" --locked ${force[@]+"${force[@]}"}

    if [ ! -x "$BIN_PATH" ]; then
        fail "La instalación terminó, pero $BIN_PATH no existe o no es ejecutable."
        exit 1
    fi
    takeoff
    ok "Despegue completo. La nave quedó en $BIN_PATH"

    case ":$PATH:" in
        *":$BIN_DIR:"*)
            ok "Lánzala con: mecanopro"
            ;;
        *)
            warn "$BIN_DIR no está en tu PATH. Agrega esta línea a ~/.bashrc o ~/.zshrc:"
            echo "    export PATH=\"$BIN_DIR:\$PATH\""
            ;;
    esac
}

do_uninstall() {
    step "Escaneando sistemas de la nave…"
    if ! command -v cargo >/dev/null 2>&1; then
        print_rustup_help
        exit 1
    fi

    local installed
    installed="$(installed_version)"
    if [ -z "$installed" ]; then
        ok "La nave MecanoPro no está en el hangar: no hay nada que desinstalar."
        exit 0
    fi

    step "Iniciando descenso de la nave MecanoPro v$installed…"
    cargo uninstall mecanopro
    ok "Nave MecanoPro v$installed desmontada."

    if [ -d "$DATA_DIR" ]; then
        if [ "$PURGE" -eq 1 ]; then
            rm -rf -- "$DATA_DIR"
            ok "Progreso guardado eliminado: $DATA_DIR"
        elif [ "$INTERACTIVE" -eq 1 ] && [ "$YES" -eq 0 ] && ask "¿Borrar el progreso guardado en $DATA_DIR?"; then
            rm -rf -- "$DATA_DIR"
            ok "Progreso guardado eliminado: $DATA_DIR"
        else
            ok "Progreso guardado conservado en $DATA_DIR"
        fi
    fi

    landing
    ok "Aterrizaje completo. La nave volvió al hangar"
}

banner

if [ -z "$ACTION" ]; then
    if [ "$INTERACTIVE" -eq 1 ]; then
        echo "  ${CYAN}1)${RESET} Instalar (despegar)"
        echo "  ${CYAN}2)${RESET} Desinstalar (aterrizar)"
        echo "  ${CYAN}3)${RESET} Salir"
        printf '%s▸%s Elige [1-3]: ' "$CYAN" "$RESET"
        choice=""
        read -r choice </dev/tty || choice=""
        case "$choice" in
            1) ACTION="install" ;;
            2) ACTION="uninstall" ;;
            *)
                ok "Fin de la transmisión. ¡Hasta pronto, piloto!"
                exit 0
                ;;
        esac
    else
        ACTION="install"
    fi
fi

case "$ACTION" in
    install) do_install ;;
    uninstall) do_uninstall ;;
esac
