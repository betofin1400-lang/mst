# Development

How to build, run and test MST locally.

## Requirements

- **Rust stable** 1.85+ (`edition = "2024"`). Install it with
  [rustup](https://rustup.rs).
- **Linux with Wayland** and `zwlr_screencopy_manager_v1`.
- **System libraries:**

  | Distribution | Packages |
  |---|---|
  | Arch / CachyOS | `libxkbcommon`, `libwayland` |
  | Fedora | `libxkbcommon-devel`, `libwayland-devel` |
  | Debian / Ubuntu | `libxkbcommon-dev`, `libwayland-dev` |

  A C compiler is needed by one build dependency (`cc` is in the dependency
  graph). `cmake` is not.

## Build

```bash
cargo build --release
```

The binary lands in `target/release/mst`. A debug build works but the editor is
slower; use release for anything visual.

## Run

MST needs a live Wayland session: capture and the selector talk to the
compositor directly, so there is no headless mode.

```bash
# Capture and open the editor
./target/release/mst -r

# Capture the full desktop and copy it
./target/release/mst -f -c

# List outputs and exit
./target/release/mst --list-outputs
```

`--no-editor` skips the GUI and exports the raw capture, which is the fastest way
to check that capture works before touching the editor.

## Tests

```bash
cargo test --all
```

17 unit tests: 3 in `mst-core` (geometry and JSON/text parsing) and 14 in
`mst-editor` (annotation mapping, crop and step numbering). They do not touch
Wayland: a green run does **not** prove capture or compositor compatibility.

### Smoke script

```bash
./test_mst.sh
```

Builds, checks `--help`, lists outputs, captures the full screen without the
editor into `target/pruebas/`, and prints the commands for the interactive modes.
It cannot automate region or window selection because both need a real pointer.

## Format and lints

```bash
cargo fmt --all
cargo fmt --all --check
cargo clippy --all-targets
```

`clippy` has accumulated warnings (7 at the time of writing), all style except
the ones already fixed. CI runs clippy without `-D warnings` on purpose: visible
debt is better than a CI that fails on style. When you touch a file, leave fewer
warnings than you found if reasonable.

## Licenses

The dependency inventory is generated from `Cargo.lock` and committed:

```bash
# Isolated install: nothing is written to ~/.cargo/bin.
ROOT=/tmp/cargo-about
cargo install cargo-about --version 0.9.3 --locked --features cli --root "$ROOT"
PATH="$ROOT/bin:$PATH" cargo about generate about.hbs \
    -o THIRD_PARTY_LICENSES.html --locked
sed -i 's/\r$//' THIRD_PARTY_LICENSES.html
```

`cargo-about` 0.9.3 is the version used to produce the committed inventory.
The `--root` install keeps the tool out of the global Cargo bin; delete `/tmp/cargo-about`
when finished.

Run it twice and compare the files; they must be identical. The `sed` normalizes
the CRLF that some license texts drag in, so the result is stable across
platforms.

`scripts/empaquetar-licencias.sh` assembles the bundle for a release and fails
if any required file is missing, so an artifact cannot ship without its notices.
The font texts live in `third_party/fonts/` and `mst-editor/assets/OFL.txt`.

## Testing on a compositor

There is no simulator. To validate a change:

1. `mst --list-outputs` must list your monitors with the right size and position.
2. `mst -f --no-editor -s /tmp/out.png` must produce an image with the full
   desktop, rotations included.
3. `mst -r` must show a frozen overlay on every monitor and crop what you select.
4. `mst -w --auto` must detect the focused window if your compositor exposes IPC;
   otherwise it must fall back to manual selection.
5. `mst -f -c` must leave the image on the clipboard after the process exits.

If your compositor is not in the README compatibility table, say so: "builds and
captures" is useful information, but it is not "supported".

## Installing locally

```bash
./scripts/install.sh
```

Builds in release, runs the release tests, installs into `~/.cargo/bin` (override
with `MST_PREFIX`), backs up any previous binary, and warns if another `mst`
appears earlier in `PATH`.

## Packaging (future)

No package is produced yet. A release needs the binary plus the notices:

- `LICENSE`, `THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_LICENSES.html`
- `mst-editor/assets/OFL.txt` and `third_party/fonts/*.txt`
- The generated bundle from `scripts/empaquetar-licencias.sh` (`dist/licencias/`)

Runtime dependencies are the compositor's Wayland interfaces
(`zwlr_screencopy_manager_v1` and `wlr-layer-shell`), `libwayland` and
`libxkbcommon`. The binary is otherwise self-contained: the clipboard helper is
the same executable re-executed with a hidden flag, so no second file is
installed.

A future AUR package (`mst` or `mst-bin`) needs `depends=('wayland'
'libxkbcommon')`, `makedepends=('cargo' 'rust')`, `build()` with
`cargo build --release --locked`, and a `package()` that installs the binary and
the license files. `GITHUB.md` records the full checklist. Do not create the
PKGBUILD or a tag until the repository is published and a release is approved.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| `No Wayland outputs found` | Not in a Wayland session, or `WAYLAND_DISPLAY` is wrong |
| Capture is black or empty | Compositor lacks `zwlr_screencopy_manager_v1` |
| The selector does not appear | No `wlr-layer-shell` support |
| Wrong monitor captured | No IPC for focused output; pass `--output NAME` |
| Clipboard is empty after exit | The helper could not start; check that the binary path is executable |
| Editor opens on the wrong monitor | IPC reported no focused output; the CLI uses the largest output |
| Second invocation exits immediately | Another instance holds `mst.lock` |

## Layout

- `mst-cli`: flags, lock, mode dispatch, save and clipboard decisions.
- `mst-core`: capture, outputs, compositor IPC, layer-shell selector.
- `mst-editor`: fullscreen editor returning PNG bytes.
- `mst-editor/assets`: the three embedded Noto fonts and their OFL license.

See [ARCHITECTURE.md](ARCHITECTURE.md) for details.
