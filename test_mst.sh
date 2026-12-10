#!/usr/bin/env bash
#
# Prueba de humo de MST. Solo cubre lo que se puede ejecutar sin interacción.
# Los modos `-r` (región) y `-w` (ventana) abren una GUI y piden seleccionar:
# no se automatizan aquí, hay que probarlos a mano.
#
# Uso: ./test_mst.sh [directorio-de-salida]
set -euo pipefail

cd "$(dirname "$0")"

SALIDA="${1:-$PWD/target/pruebas}"
mkdir -p "$SALIDA"

fallos=0

paso() { printf '\n=== %s ===\n' "$1"; }
ok()   { printf '  ok  %s\n' "$1"; }
mal()  { printf '  FALLO  %s\n' "$1"; fallos=$((fallos + 1)); }

paso "Compilación"
if cargo build; then ok "cargo build"; else mal "cargo build"; exit 1; fi

BIN=./target/debug/mst

paso "CLI"
if "$BIN" --help > /dev/null; then ok "--help"; else mal "--help"; fi
if "$BIN" --list-outputs; then ok "--list-outputs"; else mal "--list-outputs"; fi

paso "Captura de pantalla completa sin editor"
ARCHIVO="$SALIDA/captura_$(date +%Y%m%d_%H%M%S).png"
if "$BIN" -f --no-editor -s "$ARCHIVO"; then
  if [ -s "$ARCHIVO" ]; then
    ok "captura guardada en $ARCHIVO ($(stat -c%s "$ARCHIVO") bytes)"
  else
    mal "el archivo existe pero está vacío"
  fi
else
  mal "la captura falló"
fi

paso "Modos interactivos (manual)"
printf '  Sin automatizar: ejecuta a mano y comprueba que el editor abre y guarda.\n'
printf '    %s -r -c\n' "$BIN"
printf '    %s -w -c\n' "$BIN"
printf '    %s -f -c\n' "$BIN"

paso "Resultado"
if [ "$fallos" -eq 0 ]; then
  echo "Todo lo automatizable pasó. Quedan los modos interactivos."
else
  echo "$fallos comprobación(es) fallaron."
  exit 1
fi
