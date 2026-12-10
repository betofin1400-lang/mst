# Embedded fonts — provenance and licenses

MST compiles fonts into its binaries. This directory keeps the license texts for
the fonts that come indirectly through the GUI stack; the three Noto fonts that
MST adds on purpose live in `mst-editor/assets/` with their own `OFL.txt`.

## How they are embedded

`mst-editor/src/lib.rs` starts from `egui::FontDefinitions::default()` and adds
three Noto fonts with `include_bytes!`. The default definitions pull in
`epaint_default_fonts` 0.33.3 through `eframe`/`egui`, so the binary embeds both
groups:

| Font | File | Source | Copyright | License | Text |
|---|---|---|---|---|---|
| Noto Sans | `mst-editor/assets/NotoSans-Regular.ttf` | repository | 2022 The Noto Project Authors | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Noto Sans Symbols | `mst-editor/assets/NotoSansSymbols-Regular.ttf` | repository | 2022 The Noto Project Authors | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Noto Sans Symbols 2 | `mst-editor/assets/NotoSansSymbols2-Regular.ttf` | repository | 2022 The Noto Project Authors | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Ubuntu Light | `epaint_default_fonts` 0.33.3 | crates.io | 2011 Canonical Ltd. | Ubuntu Font Licence 1.0 | `Ubuntu-Light-UFL-1.0.txt` |
| Hack | `epaint_default_fonts` 0.33.3 | crates.io | 2018 Source Foundry Authors; 2003 Bitstream, Inc. | MIT | `Hack-MIT.txt` |
| Noto Emoji | `epaint_default_fonts` 0.33.3 | crates.io | 2013 Google Inc. | SIL OFL 1.1 | `NotoEmoji-OFL-1.1.txt` |
| emoji-icon-font | `epaint_default_fonts` 0.33.3 | crates.io | 2014 John Slegers | MIT | `emoji-icon-font-MIT.txt` |

## Provenance of the texts

- `Ubuntu-Light-UFL-1.0.txt`, `Hack-MIT.txt`, `NotoEmoji-OFL-1.1.txt` and
  `emoji-icon-font-MIT.txt` are verbatim copies of the files shipped inside the
  `epaint_default_fonts` 0.33.3 crate as downloaded from crates.io:
  `fonts/UFL.txt`, `fonts/Hack-Regular.txt`, `fonts/OFL.txt` and
  `fonts/emoji-icon-font-mit-license.txt`.
- The three Noto texts are the `OFL.txt` already present in `mst-editor/assets/`.

## Obligations

The UFL and OFL require the copyright notice and the license text to accompany
every copy of the software, including binary copies. All of these files must be
shipped with any distribution artifact, together with `LICENSE` and
`THIRD_PARTY_NOTICES.md`.

The fonts are unmodified. No Reserved Font Name is claimed.

## Verification

Copyright lines for the egui default fonts were extracted from the `nameID 0`
record of each TTF with `fontTools` (the emoji-icon-font TTF has no such record;
its copyright comes from the license text). Crate versions come from the
`Cargo.lock` used for the build.
