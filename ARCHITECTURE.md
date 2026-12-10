# MST architecture

A Cargo workspace with three crates and one binary. The flow is linear: parse the
CLI, capture, optionally select or edit, then export.

```
mst (bin)
  │
  ├─ mst-cli ──────────────── CLI parsing, mode dispatch, export decisions
  │     │
  │     ├─ mst-core ───────── Wayland capture, output/window detection, selector
  │     │
  │     └─ mst-editor ─────── fullscreen annotation editor (egui + eframe)
  │
  └─ helper ───────────────── `mst --serve-clipboard` keeps the image on the clipboard
```

## Crates

| Crate | Responsibility | Lines |
|---|---|---|
| `mst-cli` | Binary `mst`: flags, locking, mode dispatch, export | ~380 |
| `mst-core` | Capture (`grim-rs`), outputs, compositor IPC, layer-shell selector | ~1,360 |
| `mst-editor` | Fullscreen editor, annotations, crop, PNG result | ~1,880 |

## Capture

`mst-core` uses `grim-rs`, which speaks `zwlr_screencopy_manager_v1`.

- **`capture_fullscreen`** lists the outputs and captures each one on its own,
  pasting it into the canvas by its logical position. It deliberately avoids
  grim-rs's `capture_all`: that path returns the raw buffer without applying the
  output transform, so a rotated monitor came out sideways inside a correctly
  sized slot.
- **`capture_output`** captures a single output.
- **`capture_region`** captures a rectangle of the composited desktop.
- **`crop_image`** crops an already captured canvas, used by the selector and the
  editor's crop tool.

## Output and window detection

`detect_active_output` probes compositors in order:

| Order | Compositor | Mechanism |
|---|---|---|
| 1 | Umbriel | only when `UMBRIEL_SOCKET` is set; `umbriel --json` |
| 2 | Mango | `mmsg` |
| 3 | Niri | `niri msg --json` |
| 4 | Hyprland | `hyprctl` |
| 5 | Sway | `swaymsg` |

Each returns an output name; the caller matches it against `list_outputs`. If no
IPC answers, the CLI uses the largest output, which is the worst case that must
fit.

`detect_active_window` follows the same pattern but returns geometry
(`x, y, width, height`) instead of a name. Niri is special: it captures the
focused window itself through `niri msg action screenshot-window`, so MST does
not need the geometry there. `-w --auto` tries that first and falls back to
geometry, then to manual selection.

## Region selector

`selector.rs` is a native `wlr-layer-shell` client. It opens one overlay surface
per output showing the frozen screenshot, dims the background, and draws the
selection rectangle with crosshair guides on the output under the pointer.

The caller passes the full desktop capture; the selector slices it per output and
returns the selection in **composite pixel coordinates**, so the caller crops from
the same image.

Known limitation: the composite math assumes output scale = 1. Fractional or 2×
outputs would need the offsets reworked.

## Editor

`mst-editor` is an `eframe`/`egui` application with `egui-wgpu`, rendered through
`wayapp`. It opens a borderless fullscreen window with `app_id =
io.github.betofin1400.mst.editor`, sized to the focused output's real dimensions
(the compositor may ignore the fullscreen request).

Tools: rectangle, ellipse, arrow, blur, pen, numbered step, text, crop. Each
annotation stores its geometry in image coordinates, so zoom and pan do not
affect the result. Undo/redo is a stack of annotations; clearing resets the step
counter. Crop re-maps existing annotations to the new origin.

The editor **never writes to disk**. It returns the composited PNG as bytes; the
CLI decides whether to save it, copy it, or both.

## Export

- **Save**: `std::fs::write` to the `--save` path. Existing files are
  overwritten; there is no prompt.
- **Clipboard**: the CLI re-executes its own binary with `--serve-clipboard`,
  pipes the PNG to it, and exits. That helper calls `wl-clipboard-rs` in
  foreground mode and stays alive while the clipboard is owned, so the image
  survives MST closing. It is a small process (measured at ~7 MB of RSS during
  development) and exits when another application takes the clipboard.
- **Fallback**: with neither `-c` nor `-s`, the result is written to
  `mst_YYYYmmdd_HHMMSS.png` in the current directory.

## Single instance

Before capturing, the CLI takes an exclusive lock on
`$XDG_RUNTIME_DIR/mst.lock` (falling back to the temp directory) via `fd-lock`.
If another instance holds it, MST prints a message and exits 0, to avoid two
layer-shell overlays fighting over the compositor.

## Fonts

The editor starts from `egui::FontDefinitions::default()`, which embeds the
default egui fonts (`epaint_default_fonts`: Ubuntu Light, Hack, Noto Emoji and
emoji-icon-font), and then adds three Noto Sans fonts with `include_bytes!`.

Seven font files are therefore compiled into the binary. The three Noto fonts are
under the SIL Open Font License 1.1 (`mst-editor/assets/OFL.txt`); the egui
defaults add Ubuntu Font Licence 1.0, MIT and OFL 1.1. Their texts are in
`third_party/fonts/`.

## Tests

17 unit tests: 3 in `mst-core` (geometry and parsing) and 14 in `mst-editor`
(annotation and crop behavior). They are pure logic; capture, the selector and
the editor require a real Wayland session and are not covered by CI.

## What is not here

- No daemon: the process exits when the capture is done.
- No file picker: the destination is whatever `--save` says.
- No network, telemetry or update check.
- No X11.
