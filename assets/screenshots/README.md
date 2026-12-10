# Screenshots

Real captures of MST running on Wayland (Umbriel), used by `README.md` and
`README.es.md`. They show a neutral geometric wallpaper created for the session,
not the user's desktop. No personal data, credentials or real files are visible.

| File | What it shows | How it was taken |
|---|---|---|
| `mst-selection.png` | The region selector over a frozen frame: the selected area stays bright, the rest is dimmed, with the crosshair guides. | `mst -r --output VIRTUAL-1` on a 1920×1080 output. A temporary `zwlr_virtual_pointer_v1` client held a drag while `grim` captured the output. |
| `mst-editor.png` | The editor with a rectangle, an arrow, a numbered step and a text annotation, toolbar visible. | The same capture opened in the editor; the annotations were drawn with the temporary pointer and `wtype`, then `grim` captured the window. |
| `mst-multi-monitor.png` | A full desktop capture across two 4K outputs (`mst -f`). | Captured at 7680×2160 and downscaled to 2400×675 for the README. |

The editor and selection screenshots are 1920×1080. The compositor was Umbriel
with two outputs: the physical DP-1 and a temporary 4K virtual output. The
wallpaper is a flat gradient generated with ImageMagick for this session.

These are functional captures, not automated test artifacts. They do not add
integration coverage: the compositor status is documented in
[`SUPPORT.md`](../../SUPPORT.md) and [`ROADMAP.md`](../../ROADMAP.md).
