#!/bin/sh
# MecanoPro: instalador de binarios precompilados para Linux y macOS.
#
#   curl -fsSL https://raw.githubusercontent.com/palominodev/mecanopro/master/scripts/install.sh | sh
#   sh scripts/install.sh [--version <tag>] [--dir <ruta>]
set -eu

REPO_URL="https://github.com/palominodev/mecanopro"

usage() {
  cat <<'EOF'
Uso: install.sh [opciones]

Instala el binario precompilado de MecanoPro verificando su checksum SHA-256.

Opciones:
  --version <tag>   Versión a instalar (por ejemplo v0.1.0). Por defecto: la última publicada.
  --dir <ruta>      Carpeta de instalación. Por defecto: $HOME/.local/bin
  -h, --help        Muestra esta ayuda.

Variables de entorno:
  MECANOPRO_VERSION       Igual que --version.
  MECANOPRO_INSTALL_DIR   Igual que --dir.
EOF
}

info() { printf '  ▸ %s\n' "$1"; }
ok() { printf '  ✔ %s\n' "$1"; }
warn() { printf '  ⚠ %s\n' "$1"; }
fail() {
  printf '  ✖ %s\n' "$1" >&2
  exit 1
}
usage_error() {
  printf '  ✖ %s\n\n' "$1" >&2
  usage >&2
  exit 2
}

VERSION="${MECANOPRO_VERSION:-}"
INSTALL_DIR="${MECANOPRO_INSTALL_DIR:-${HOME}/.local/bin}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --version)
      [ "$#" -ge 2 ] || usage_error "Falta el valor para --version"
      VERSION="$2"
      shift 2
      ;;
    --dir)
      [ "$#" -ge 2 ] || usage_error "Falta el valor para --dir"
      INSTALL_DIR="$2"
      shift 2
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage_error "Opción desconocida: $1"
      ;;
  esac
done

printf '\n  MECANOPRO :: INSTALADOR\n\n'

OS="${MECANOPRO_OS:-$(uname -s)}"
ARCH="${MECANOPRO_ARCH:-$(uname -m)}"
case "$OS/$ARCH" in
  Linux/x86_64 | Linux/amd64) TARGET="x86_64-unknown-linux-musl" ;;
  Darwin/arm64 | Darwin/aarch64) TARGET="aarch64-apple-darwin" ;;
  Darwin/x86_64 | Darwin/amd64) TARGET="x86_64-apple-darwin" ;;
  *)
    fail "No hay binario precompilado para tu plataforma ($OS/$ARCH). Compílalo desde el código fuente con: cargo install --git $REPO_URL"
    ;;
esac

for cmd in curl tar; do
  command -v "$cmd" >/dev/null 2>&1 || fail "Falta el comando requerido: $cmd"
done
if command -v sha256sum >/dev/null 2>&1; then
  SHA_CMD="sha256sum"
elif command -v shasum >/dev/null 2>&1; then
  SHA_CMD="shasum -a 256"
else
  fail "Falta el comando requerido: sha256sum o shasum"
fi

if [ -z "$VERSION" ]; then
  API_URL="${MECANOPRO_API_URL:-https://api.github.com/repos/palominodev/mecanopro/releases/latest}"
  info "Consultando la última versión publicada…"
  VERSION=$(curl -fsSL "$API_URL" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
  [ -n "$VERSION" ] || fail "No se pudo determinar la última versión. Usa --version <tag>."
fi

BASE_URL="${MECANOPRO_RELEASE_BASE_URL:-${REPO_URL}/releases/download/${VERSION}}"
ARCHIVE="mecanopro-${VERSION}-${TARGET}.tar.gz"

TMP_DIR=$(mktemp -d)
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

info "Descargando $ARCHIVE…"
curl -fsSL "$BASE_URL/$ARCHIVE" -o "$TMP_DIR/$ARCHIVE" || fail "No se pudo descargar $BASE_URL/$ARCHIVE"
curl -fsSL "$BASE_URL/SHA256SUMS.txt" -o "$TMP_DIR/SHA256SUMS.txt" || fail "No se pudo descargar $BASE_URL/SHA256SUMS.txt"

info "Verificando checksum SHA-256…"
EXPECTED=$(awk -v name="$ARCHIVE" '{ file = $2; sub(/^\*/, "", file) } file == name { print $1; exit }' "$TMP_DIR/SHA256SUMS.txt")
[ -n "$EXPECTED" ] || fail "Error de verificación: SHA256SUMS.txt no tiene un checksum para $ARCHIVE. No se instaló nada."
ACTUAL=$(cd "$TMP_DIR" && $SHA_CMD "$ARCHIVE" | awk '{ print $1 }')
[ "$EXPECTED" = "$ACTUAL" ] || fail "Error de verificación: el checksum de $ARCHIVE no coincide (esperado $EXPECTED, obtenido $ACTUAL). No se instaló nada."
ok "Checksum verificado"

mkdir "$TMP_DIR/extract"
tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR/extract"
[ -f "$TMP_DIR/extract/mecanopro" ] || fail "El archivo $ARCHIVE no contiene el binario mecanopro."

mkdir -p "$INSTALL_DIR"
mv "$TMP_DIR/extract/mecanopro" "$INSTALL_DIR/mecanopro"
chmod 755 "$INSTALL_DIR/mecanopro"
ok "Despegue completo. MecanoPro $VERSION quedó en $INSTALL_DIR/mecanopro"

case ":${PATH:-}:" in
  *":$INSTALL_DIR:"*)
    info "Lánzala con: mecanopro"
    ;;
  *)
    warn "$INSTALL_DIR no está en tu PATH. Agrégalo con:"
    printf '\n    export PATH="%s:$PATH"\n\n' "$INSTALL_DIR"
    ;;
esac
