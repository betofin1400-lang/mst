# Support

## Where to ask

| You need | Where |
|---|---|
| A reproducible bug | Issues on the project repository (not public yet) |
| An idea or feature | Issues (label `enhancement`) |
| A usage question | Issues (label `question`) |
| A security problem | [SECURITY.md](SECURITY.md), **never** in public |
| To contribute code | [CONTRIBUTING.md](CONTRIBUTING.md) |

## What to include

1. **What you expected and what happened.** One sentence each.
2. **The exact command**, including capture mode and flags.
3. **Compositor and version** (`niri --version`, `hyprctl version`, etc.).
4. **Distribution and version**, and whether it is native or nested Wayland.
5. **Monitor setup**: how many outputs, their resolution, rotation and scale.
6. **Version**: the commit or `mst --version`.
7. **Output**: the `[MST]` lines from `stderr`, trimmed to what matters.

## What is not supported

- **X11.** Wayland only; capture uses `zwlr_screencopy_manager_v1`.
- **Compositors without `wlr-layer-shell`.** GNOME and KDE do not expose it, so
  the region selector cannot be drawn.
- **Fractional scaling in the selector.** The composite math assumes scale 1.
- **Windows and macOS.**
- **Automatic window detection on compositors without IPC.** It falls back to
  manual selection; that is the intended behaviour, not a bug.
- **Sway with automatic focus detection.** The code path exists but has not been
  verified. Manual selection works.
- **wayfire and river with focus detection.** No dedicated path; capture may still
  work through `wlr-layer-shell`.

Tested functionally in real sessions: **Umbriel, Mango, Niri and Hyprland**.

## Response times

There is no SLA. This is a project maintained by one person. Issues with exact
commands and compositor details are handled first.

## Before opening an issue

- Search for an existing one.
- Try `mst -f --no-editor -s /tmp/test.png` to check whether capture works at all.
- Try `mst --list-outputs` and include the output: it shows how MST sees your
  monitors.
- If the problem is visual, attach a screenshot of the result.
