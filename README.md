# MST — Multiscreen Screenshot Tool

> All-in-one screenshot tool for Wayland: select, annotate and export without
> chaining external binaries.

MST freezes the screen, lets you select a region or a window bounds, opens an
editor with annotations, and exports to the clipboard, to a file, or both. It is
a Rust workspace with a CLI entry point and a native Wayland GUI.

- **Three capture modes**: region, window bounds and full desktop (all monitors).
- **Real frozen selection**: the overlay shows the actual screenshot, not a
  transparent rectangle.
- **Built-in editor**: rectangle, ellipse, arrow, blur, pen, numbered steps, text
  and crop, with color, thickness, undo/redo and edge snap.
- **Multi-monitor aware**: detects the active output through the compositor IPC
  when it is available, and falls back to the largest output otherwise.
- **Clipboard that survives exit**: a tiny helper process keeps the image on the
  Wayland clipboard after MST closes.
- **No daemon**: nothing runs when idle. Peak memory for a capture without the
  editor was measured at ~20 MB during development; treat it as an indication,
  not a guarantee.

## Screenshots

![MST editor with a rectangle, an arrow, a numbered step and text annotations over a demo screenshot](assets/screenshots/mst-editor.png)

<p align="center"><sub>The editor: rectangle, arrow, numbered step and text annotations over a frozen capture.</sub></p>

![MST region selection: the selected area stays bright and the rest is dimmed](assets/screenshots/mst-selection.png)

<p align="center"><sub>Region selection on a frozen frame: the selected area stays bright.</sub></p>

![MST full desktop capture across two 4K outputs](assets/screenshots/mst-multi-monitor.png)

<p align="center"><sub>Full desktop capture across two outputs (`mst -f`).</sub></p>

The captures were taken on Umbriel with a neutral demo wallpaper; no personal
data is shown. See [assets/screenshots/README.md](assets/screenshots/README.md)
for how they were produced.

## Documentation

| Document | Contents |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, capture → edit → export flow, compositor IPC |
| [DEVELOPMENT.md](DEVELOPMENT.md) | Build, run, test, troubleshooting |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Branches, commits, PR expectations |
| [ROADMAP.md](ROADMAP.md) | Real status, limitations, where help is needed |
| [SUPPORT.md](SUPPORT.md) | Where to ask and what to include |
| [SECURITY.md](SECURITY.md) | Files, temporary data, overwrites, reporting |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community rules |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Fonts and dependency licenses |
| [GITHUB.md](GITHUB.md) | Planned repository settings, rulesets and release process (not applied yet) |

Spanish README: [README.es.md](README.es.md).

## Capture modes

```bash
mst -r                 # select a region on a frozen screenshot
mst -w                 # select the bounds of a window
mst -w --auto          # ask the compositor for the focused window
mst -f                 # capture every monitor at once
mst --list-outputs     # print outputs and exit
```

Exactly one mode is required. `--region` and `--window` can be limited to one
output with `--output NAME`.

### Output modes

| Flag | Effect |
|---|---|
| `-c`, `--clipboard` | Copy the result to the Wayland clipboard |
| `-s`, `--save PATH` | Write a PNG to `PATH` |
| `--no-editor` | Skip the editor and export the raw capture |

With the editor, if neither `-c` nor `-s` is given, the result is written to
`mst_YYYYmmdd_HHMMSS.png` in the current directory. With `--no-editor` and
neither flag, nothing is written or copied.

`--save` **overwrites an existing file** without asking. Point it at a new path
if you want to keep the previous one.

### Modifiers

| Flag | Effect |
|---|---|
| `-d`, `--delay SECONDS` | Wait before capturing |
| `--output NAME` | Limit region/window capture to one output |
| `--auto` | With `-w`: detect the focused window via compositor IPC |

## Editor

Tools: rectangle, ellipse, arrow, blur (thickness controls intensity), pen,
numbered step, text and crop. Color and thickness are adjustable. `Ctrl+Z` /
`Ctrl+Shift+Z` (or `Ctrl+Y`) undo and redo. `Enter` confirms and exports, `Esc`
cancels. `Shift` fixes proportions, `Alt` draws from the centre, and the
crosshair with edge snap helps reach the exact pixel.

The editor is a borderless fullscreen `egui` window with `app_id =
io.github.betofin1400.mst.editor`. It never writes to disk itself: it returns the
PNG to the CLI, which decides where it goes.

## Install

### From source

```bash
git clone <repository-url>
cd mst
cargo build --release
./scripts/install.sh
```

`scripts/install.sh` builds, runs the tests in release, and installs the binary
in `~/.cargo/bin` (override with `MST_PREFIX`). It warns if another `mst` appears
earlier in `PATH`, which is the classic "I debug one build and run another"
problem.

> The repository is not public yet. The clone URL will be filled in when it is.

### Requirements

- Rust stable **1.85+** (`edition = "2024"`).
- A Wayland compositor with `zwlr_screencopy_manager_v1` for capture and
  `wlr-layer-shell` for the selection overlay.
- **Arch / CachyOS**: `libxkbcommon`, `libwayland`
- **Fedora**: `libxkbcommon-devel`, `libwayland-devel`
- **Debian / Ubuntu**: `libxkbcommon-dev`, `libwayland-dev`

A C compiler is needed by one build dependency; `cmake` is not. The fonts are
embedded at compile time.

### Bind it in your compositor

Do not hardcode `--output`: let MST detect it, so the binding survives topology
changes.

**Niri** (`~/.config/niri/config.kdl`):

```kdl
binds {
    Print { spawn "mst" "-r"; }
}
```

**Sway / Hyprland**: equivalent `exec` / `exec,` lines pointing at `mst`.

## Compatibility

Probed in this order by `detect_active_output`:

| Order | Compositor | Output detection | Focused window | Status |
|---|---|---|---|---|
| 1 | Umbriel | `UMBRIEL_SOCKET` + `umbriel --json` | geometry via IPC | Tested manually |
| 2 | Mango | `mmsg` | geometry via IPC | Tested manually |
| 3 | Niri | `niri msg --json` | native `screenshot-window` | Tested manually |
| 4 | Hyprland | `hyprctl` | geometry via IPC | Tested manually |
| 5 | Sway | `swaymsg` | geometry via IPC | Implemented, unverified |

Capture itself only needs `zwlr_screencopy_manager_v1`, which wlroots-based
compositors provide. What varies is the focused-output and focused-window
detection. If your compositor is not listed, try it and report: "builds and
captures" is useful, "supported" requires real use.

The region selector assumes output scale = 1; fractional scaling is not handled
in the composite math. `mst -f` uses the bounding box of the output layout, so
with outputs of different heights the area below the shorter one is transparent
in the PNG.

## Status

`0.1.0`, in development. The twelve implementation phases are complete and
tested functionally on real Wayland sessions in **Umbriel, Mango, Niri and
Hyprland**. Sway is implemented but not verified. There are no automated
integration tests for compositors; the checks above are manual.

## Contributing

Bug reports, compositor reports and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first; by participating you accept the
[Code of Conduct](CODE_OF_CONDUCT.md). Usage questions go to
[SUPPORT.md](SUPPORT.md), and security issues follow
[SECURITY.md](SECURITY.md).

## License

MIT. Third-party notices, including the fonts embedded through egui and the three
Noto fonts, the IJG statement and the grim-rs attribution, are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The generated dependency
inventory is [THIRD_PARTY_LICENSES.html](THIRD_PARTY_LICENSES.html).

---

## Español

La versión en español del README está en [README.es.md](README.es.md).
