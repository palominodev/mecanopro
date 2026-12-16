#!/bin/sh
# Regenerate the README demo GIF and screenshots into docs/media/.
# Requires: cargo, python3, vhs (and ttyd, which vhs uses).
# Uses a throwaway data dir, so your real progress.json is never touched.
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT="$ROOT/docs/media"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

for tool in cargo python3 vhs ttyd; do
  command -v "$tool" >/dev/null 2>&1 || { echo "missing: $tool" >&2; exit 1; }
done

cargo build --release --manifest-path "$ROOT/Cargo.toml"
cp "$ROOT/target/release/mecanopro" "$WORK/"
python3 "$ROOT/demo/seed-progress.py" "$WORK/data/mecanopro/progress.json"
cp "$ROOT/demo/demo.tape" "$WORK/"

cd "$WORK"
XDG_DATA_HOME="$WORK/data" \
MECANOPRO_DEMO_TEXT='Quierez mehorar tu mevanogradia¡?' \
  vhs demo.tape

mkdir -p "$OUT"
cp demo.gif mapa.png observatorio.png practica.png resumen.png "$OUT/"
echo "demo assets written to $OUT"
