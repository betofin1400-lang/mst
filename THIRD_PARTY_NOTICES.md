# Third-party notices

MST is MIT (see [LICENSE](LICENSE)). It includes and redistributes third-party
components that keep their own licenses.

## Fonts embedded in the binaries

**Fonts are redistributed inside the executable.** The editor starts from
`egui::FontDefinitions::default()` and adds three Noto fonts, so seven font
files are compiled in. The texts are in `mst-editor/assets/OFL.txt` and
`third_party/fonts/`; details in
[`third_party/fonts/README.md`](third_party/fonts/README.md).

| Font | Source | License | Text |
|---|---|---|---|
| Noto Sans | repository | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Noto Sans Symbols | repository | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Noto Sans Symbols 2 | repository | SIL OFL 1.1 | `mst-editor/assets/OFL.txt` |
| Ubuntu Light | `epaint_default_fonts` 0.33.3 | Ubuntu Font Licence 1.0 | `third_party/fonts/Ubuntu-Light-UFL-1.0.txt` |
| Hack | `epaint_default_fonts` 0.33.3 | MIT | `third_party/fonts/Hack-MIT.txt` |
| Noto Emoji | `epaint_default_fonts` 0.33.3 | SIL OFL 1.1 | `third_party/fonts/NotoEmoji-OFL-1.1.txt` |
| emoji-icon-font | `epaint_default_fonts` 0.33.3 | MIT | `third_party/fonts/emoji-icon-font-MIT.txt` |

The UFL and OFL require the copyright notice and the license text to accompany
every copy, including binary ones. **Ship these files with every artifact.**

## Rust dependencies

The full inventory is generated from the resolved graph and committed as
[`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html) (357 KB).

- Generated with `cargo-about` 0.9.3 from `Cargo.lock`, for
  `x86_64-unknown-linux-gnu`.
- Build and development dependencies are excluded; they are not linked into the
  distributed binary.
- **326 crates**, 339 crate-license attributions, 150 license texts and 11
  distinct license identifiers: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause,
  OFL-1.1, Unicode-3.0, CC0-1.0, IJG, ISC, Ubuntu-font-1.0 and Zlib.

How to regenerate (the `tr` normalization keeps line endings stable across
platforms):

```bash
# Isolated install, no global Cargo bin changes.
ROOT=/tmp/cargo-about
cargo install cargo-about --version 0.9.3 --locked --features cli --root "$ROOT"
PATH="$ROOT/bin:$PATH" cargo about generate about.hbs \
    -o THIRD_PARTY_LICENSES.html --locked
sed -i 's/\r$//' THIRD_PARTY_LICENSES.html
```

`cargo-about` identifies the license from the files shipped inside each crate.
That is stronger than reading the manifest, but it is **not a manual legal
review**. Items that need a human look:

- **`jpeg-encoder`** is `(MIT OR Apache-2.0) AND IJG`. The IJG terms apply to the
  forward DCT ported from the Independent JPEG Group. For binary distribution the
  IJG requires this statement in the documentation:

  > This software is based in part on the work of the Independent JPEG Group.

- **`grim-rs`** is distributed under an “MIT License with Attribution
  Requirement”. Besides keeping the copyright notice, any distribution of the
  software or derivative works **must include attribution to the original
  developers (vremyavnikuda developers) in documentation, advertising materials
  and other materials related to the distribution.** This file and the release
  notes are that attribution.
- **`wayapp`** has no `license` field in its manifest; it ships `license-file`
  (MIT). `cargo-about` reports it as unidentified, so it is documented here.
- **Local crates** (`mst-cli`, `mst-core`, `mst-editor`) are MIT; they
  inherit the workspace license.
- **CC0-1.0** (`hexf-parse`), **0BSD** (`adler2`) and **Unlicense** crates
  (several) are permissive dedications; no attribution is required, kept for
  completeness.

## What must accompany a binary distribution

1. `LICENSE` — MST's MIT license.
2. `THIRD_PARTY_NOTICES.md` — this file, including the IJG statement and the
   grim-rs attribution.
3. `THIRD_PARTY_LICENSES.html` — the generated dependency inventory.
4. `mst-editor/assets/OFL.txt` — OFL text for the three Noto fonts.
5. `third_party/fonts/*.txt` — UFL, OFL and MIT texts for the egui default fonts.

MST does not publish binaries yet, so these obligations are **not yet fulfilled
in any artifact**. They apply from the first release onward.

## Trademarks

Compositor names mentioned in the documentation (Umbriel, Mango, Niri, Hyprland,
Sway, Wayland, wlroots) belong to their respective authors. MST is not affiliated
with any of them.
