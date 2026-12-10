#!/usr/bin/env bash
#
# Collects the licenses that must travel with an MST artifact.
#
# Produces dist/licencias/ with:
#   LICENSE                    project license (MIT)
#   THIRD_PARTY_NOTICES.md     what is redistributed and why
#   THIRD_PARTY_LICENSES.html  Rust dependency inventory (cargo-about)
#   OFL.txt                    SIL OFL 1.1 for the three Noto fonts
#   fonts/*.txt                licenses of the egui default fonts
#   README.txt                 what each file is
#
# Fails if a required file is missing or if the inventory cannot be generated:
# an artifact must never ship without its notices.
#
# Usage: ./scripts/empaquetar-licencias.sh
# Requires cargo-about in PATH: `cargo install cargo-about --locked --features cli`

set -euo pipefail
cd "$(dirname "$0")/.."

DESTINO="dist/licencias"
rm -rf "$DESTINO"
mkdir -p "$DESTINO/fonts"

requerido() {
    [ -f "$1" ] || { echo "error: falta $1" >&2; exit 1; }
}

for f in LICENSE THIRD_PARTY_NOTICES.md mst-editor/assets/OFL.txt about.toml about.hbs; do
    requerido "$f"
done
for f in third_party/fonts/*.txt; do
    requerido "$f"
done

cp LICENSE "$DESTINO/LICENSE"
cp THIRD_PARTY_NOTICES.md "$DESTINO/THIRD_PARTY_NOTICES.md"
cp mst-editor/assets/OFL.txt "$DESTINO/OFL.txt"
cp third_party/fonts/*.txt "$DESTINO/fonts/"

if ! command -v cargo-about >/dev/null 2>&1; then
    echo "error: cargo-about no está instalado; el artefacto quedaría sin inventario." >&2
    echo "       Instálalo con: cargo install cargo-about --locked --features cli" >&2
    exit 1
fi

echo "generando avisos de dependencias con cargo-about..."
cargo about generate about.hbs -o "$DESTINO/THIRD_PARTY_LICENSES.html" --locked
# cargo-about arrastra CRLF de algunos textos de licencia; normalizar deja el
# archivo estable entre plataformas y reproducible byte a byte.
sed -i 's/\r$//' "$DESTINO/THIRD_PARTY_LICENSES.html"

cat > "$DESTINO/README.txt" <<'TXT'
MST — licenses that accompany this artifact

  LICENSE                    MIT license of the project.
  THIRD_PARTY_NOTICES.md     Third-party components and their obligations.
  THIRD_PARTY_LICENSES.html  Licenses of the Rust dependencies linked in.
  OFL.txt                    SIL OFL 1.1 for the three Noto fonts.
  fonts/                     Licenses of the fonts embedded by egui:
                             Ubuntu Font Licence 1.0, OFL 1.1, MIT.

The fonts and the Rust crates are compiled into the executable. Their licenses
require that these notices travel with every copy, including binary copies.
The IJG statement and the grim-rs attribution in THIRD_PARTY_NOTICES.md are
mandatory for binary distribution.
TXT

for f in LICENSE THIRD_PARTY_NOTICES.md THIRD_PARTY_LICENSES.html OFL.txt README.txt; do
    [ -s "$DESTINO/$f" ] || { echo "error: $DESTINO/$f vacío o ausente" >&2; exit 1; }
done

echo "listo: $DESTINO"
find "$DESTINO" -type f | sort
