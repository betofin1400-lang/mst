#!/usr/bin/env bash
# Compila mst e instala el binario donde lo buscan los atajos del compositor.
#
# Existe porque compilar no basta: `cargo build` deja el binario en
# target/release/, mientras que los atajos de niri ejecutan una ruta absoluta
# en ~/.cargo/bin. Sin este paso se depura una versión y se ejecuta otra.
set -euo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DESTINO="${MST_PREFIX:-$HOME/.cargo/bin}"

cd "$RAIZ"

echo "==> Compilando (release)"
cargo build --release

echo "==> Comprobando"
cargo test --release --quiet

BIN="$RAIZ/target/release/mst"
[ -x "$BIN" ] || { echo "error: no se encontró $BIN" >&2; exit 1; }

mkdir -p "$DESTINO"
if [ -f "$DESTINO/mst" ]; then
    RESPALDO="$DESTINO/mst.bak-$(date +%Y%m%d-%H%M%S)"
    cp "$DESTINO/mst" "$RESPALDO"
    echo "==> Copia del anterior: $RESPALDO"
fi

install -m 0755 "$BIN" "$DESTINO/mst"
echo "==> Instalado en $DESTINO/mst"

# Avisar si hay otra copia por delante en el PATH: es justo el fallo que este
# script viene a evitar.
ENCONTRADO="$(command -v mst || true)"
if [ -n "$ENCONTRADO" ] && [ "$ENCONTRADO" != "$DESTINO/mst" ]; then
    echo
    echo "AVISO: en el PATH manda otra copia:"
    echo "  $ENCONTRADO"
    echo "  (acabas de instalar en $DESTINO/mst)"
fi

echo
echo "Atajos que lo usan:"
grep -n "mst" "$HOME/.config/niri/config.kdl" 2>/dev/null | grep -i "spawn" | sed 's/^/  /' || true
