# Roadmap

This document separates what **exists**, what **is missing**, and what is only an
**idea**. There are no dates: a project maintained by one person cannot promise
them.

## Current status

`0.1.0`, in development. Documentation is English; the UI and code comments are
Spanish.

Tested functionally in real Wayland sessions on **Umbriel**, **Mango**, **Niri**
and **Hyprland**. Sway has its own detection path but has not been verified in
use: it is implemented, not supported.

The repository has not been published yet; it has no remote.

## Implemented

**Capture**
- Region selection on a frozen screenshot, with one overlay per monitor.
- Window capture by selecting its bounds, or `--auto` via compositor IPC.
- Full desktop capture across all monitors, honoring rotation.
- Output listing and per-output restriction.

**Editor**
- Rectangle, ellipse, arrow, blur, pen, numbered step, text and crop.
- Color, thickness, undo/redo, clear, zoom and pan.
- Crosshair, guide lines and edge snap.
- Crop re-maps existing annotations.

**Export**
- Clipboard through a helper process that keeps the image alive after exit.
- Save to a path, or a timestamped fallback name.
- `--no-editor` for raw captures.

**Operation**
- Single-instance lock to avoid two overlays fighting.
- Multi-monitor centering of the editor on the active output.

## Known limitations

Real debt, not a wish list:

1. **The selector assumes output scale = 1.** Fractional-scaled monitors can
   produce a wrong crop.
2. **`--save` overwrites without prompting.** `std::fs::write` truncates an
   existing file.
3. **The fallback filename can collide** if two captures happen in the same
   second.
4. **Saved files use the process umask**, typically `0644`.
5. **No file picker.** The destination is exactly what `--save` says.
6. **7 clippy warnings**, all style after the fixes.
7. **No Wayland tests in CI.** The 17 tests are pure logic; capture, selector and
   editor are verified by hand.
8. **Sway unverified.**
9. **No internationalization.** UI strings are Spanish.
10. **No packaging** (AUR, Flathub) and no prebuilt binaries.
11. **No public repository yet.**
12. **Mixed-height outputs leave a transparent area.** `mst -f` composes a canvas
    of the layout's bounding box; the space below a shorter output is transparent
    in the PNG. Use outputs of the same height or composite the result.

## Next

Reasonable order, no promised deadline:

1. **Decide the `--save` overwrite policy**: refuse, prompt or auto-suffix. Any
   option changes behaviour, so it needs a decision and a changelog entry.
2. **Handle output scale** in the selector's composite math.
3. **Publish the repository** on GitHub, with the documentation, templates and CI
   already in place.
4. **Apply the branch rulesets and labels** after the first push; enable
   Discussions only if issues become a catch-all.
5. **AUR packaging** for Arch, where it is used today.
6. **Internationalize the UI**, once the strings are externalized.
7. **Keep the screenshots current** when the editor or the toolbar changes.

## Ideas, not commitments

None of these is decided or designed:

- OCR on the captured image.
- Automatic upload to a self-hosted endpoint.
- A small tray or indicator for delayed captures.
- Configurable keybindings inside the editor.
- Saving directly from the editor with a file picker.

## Where help is needed

| Area | What is needed | Difficulty |
|---|---|---|
| Documentation | Per-compositor guide, Spanish upkeep | Low |
| Tests | Tests for compositor parsing and geometry | Low |
| Compatibility | Test and report on Sway, river and wayfire | Medium |
| Correctness | Fractional scaling in the selector | Medium |
| Packaging | AUR, Flathub, Nix | Medium |
| Accessibility | Full keyboard control, contrast | Medium |

## How a task gets labelled

- **`good first issue`**: closed scope, identified file, written acceptance
  criteria, no need to understand the whole capture pipeline.
- **`help wanted`**: defined, but requires context or a design decision.

Nothing is labelled `good first issue` just for being small: without acceptance
criteria it is not a good first task.
