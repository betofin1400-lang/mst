//! Native per-output region selector (wlr-layer-shell).
//!
//! Shows a frozen screenshot on EVERY monitor at once (one layer-shell overlay
//! surface per output), with a dimmed background, a live selection rectangle and
//! crosshair guides drawn across whichever output the pointer is on. This replaces
//! the old single-window egui selector, which could only render its overlay on the
//! monitor that hosted the window.
//!
//! The caller passes the full virtual-desktop screenshot (`capture_fullscreen`).
//! We slice it per output for each surface's frozen background and return the
//! selected region in **composite pixel coordinates** (0,0 = top-left of the
//! composite), so the caller can `crop_image` straight from the same screenshot.
//!
//! NOTE: coordinates assume output scale = 1 (the only configuration in use). The
//! buffer scale is still forwarded to the compositor via `set_buffer_scale`, but
//! the composite-slicing math does not multiply by scale, so fractional/2x outputs
//! would need the offsets reworked.

use anyhow::{Context, Result};
use image::RgbaImage;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};

const BTN_LEFT: u32 = 0x110;
const DIM: u32 = 102; // background brightness numerator over 255 (~0.4)
const ACCENT: [u8; 3] = [0, 220, 120]; // RGB green accent

/// Per-output overlay surface plus the geometry needed to map it into the composite.
struct Surf {
    layer: LayerSurface,
    /// Top-left of this output within the composite, in pixels.
    off_x: i32,
    off_y: i32,
    width: u32,
    height: u32,
    scale: i32,
    /// Pre-darkened frozen background (BGRA, `width * height * 4`).
    dimmed: Vec<u8>,
    /// Full-brightness frozen background (BGRA), used to "un-dim" the selection
    /// via cheap per-row `copy_from_slice` instead of per-pixel sampling.
    bright: Vec<u8>,
    configured: bool,
}

struct Selector {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,

    composite: RgbaImage,
    surfaces: Vec<Surf>,

    // Selection state, in composite pixel coordinates.
    start: Option<(f64, f64)>,
    current: (f64, f64),
    dragging: bool,

    // Which surface currently holds the pointer, and where (surface-local px).
    cursor_surface: Option<usize>,
    cursor_local: (f64, f64),

    result: Option<(u32, u32, u32, u32)>,
    exit: bool,

    /// Throttle for motion-driven redraws (~120 fps).
    last_redraw: std::time::Instant,

    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
}

/// Interactively select a region across all outputs, drawing a frozen overlay.
/// Returns the region in composite pixel coordinates, or `None` if cancelled.
pub fn select_region(
    composite: RgbaImage,
    only_output: Option<&str>,
) -> Result<Option<(u32, u32, u32, u32)>> {
    let conn = Connection::connect_to_env().context("Wayland connection failed")?;
    let (globals, mut event_queue) =
        registry_queue_init(&conn).context("Wayland registry init failed")?;
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).context("wl_compositor unavailable")?;
    let layer_shell = LayerShell::bind(&globals, &qh).context("wlr-layer-shell unavailable")?;
    let shm = Shm::bind(&globals, &qh).context("wl_shm unavailable")?;
    let pool = SlotPool::new((composite.width() * composite.height() * 4) as usize, &shm)
        .context("Failed to create shm pool")?;

    let mut state = Selector {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        composite,
        surfaces: Vec::new(),
        start: None,
        current: (0.0, 0.0),
        dragging: false,
        cursor_surface: None,
        cursor_local: (0.0, 0.0),
        result: None,
        exit: false,
        last_redraw: std::time::Instant::now(),
        keyboard: None,
        pointer: None,
    };

    // Discover outputs (and their geometry) before creating surfaces.
    event_queue
        .roundtrip(&mut state)
        .context("Wayland roundtrip failed")?;

    // Collect the outputs we will cover, plus the composite origin.
    let mut chosen: Vec<(wl_output::WlOutput, (i32, i32), (i32, i32), i32)> = Vec::new();
    for output in state.output_state.outputs() {
        let Some(info) = state.output_state.info(&output) else {
            continue;
        };
        if let Some(name) = only_output {
            if info.name.as_deref() != Some(name) {
                continue;
            }
        }
        let pos = info.logical_position.unwrap_or(info.location);
        let size = info.logical_size.or_else(|| {
            info.modes.iter().find(|m| m.current).map(|m| {
                (
                    m.dimensions.0 / info.scale_factor.max(1),
                    m.dimensions.1 / info.scale_factor.max(1),
                )
            })
        });
        let Some(size) = size else {
            continue;
        };
        chosen.push((output, pos, size, info.scale_factor.max(1)));
    }

    if chosen.is_empty() {
        anyhow::bail!("No Wayland outputs available for selection");
    }

    let min_x = chosen.iter().map(|c| c.1.0).min().unwrap_or(0);
    let min_y = chosen.iter().map(|c| c.1.1).min().unwrap_or(0);

    for (output, (lx, ly), (lw, lh), scale) in chosen {
        let off_x = lx - min_x;
        let off_y = ly - min_y;
        let width = lw.max(1) as u32;
        let height = lh.max(1) as u32;

        let (dimmed, bright) = precompute_layers(&state.composite, off_x, off_y, width, height);

        let surface = compositor.create_surface(&qh);
        let layer = layer_shell.create_layer_surface(
            &qh,
            surface,
            Layer::Overlay,
            Some("mst-selector"),
            Some(&output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(width, height);
        layer.wl_surface().set_buffer_scale(scale);
        layer.commit();

        state.surfaces.push(Surf {
            layer,
            off_x,
            off_y,
            width,
            height,
            scale,
            dimmed,
            bright,
            configured: false,
        });
    }

    while !state.exit {
        event_queue
            .blocking_dispatch(&mut state)
            .context("Wayland dispatch failed")?;
    }

    Ok(state.result)
}

/// Build both the dimmed and full-brightness BGRA backgrounds for one output from
/// the composite slice, in a single pass. Done once per surface (not per frame).
fn precompute_layers(
    composite: &RgbaImage,
    off_x: i32,
    off_y: i32,
    w: u32,
    h: u32,
) -> (Vec<u8>, Vec<u8>) {
    let cw = composite.width() as i32;
    let ch = composite.height() as i32;
    let raw = composite.as_raw(); // RGBA, row-major
    let mut dimmed = vec![0u8; (w * h * 4) as usize];
    let mut bright = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let cx = off_x + x as i32;
            let cy = off_y + y as i32;
            let idx = ((y * w + x) * 4) as usize;
            if cx >= 0 && cx < cw && cy >= 0 && cy < ch {
                let s = ((cy * cw + cx) * 4) as usize;
                let (r, g, b) = (raw[s], raw[s + 1], raw[s + 2]);
                // Argb8888 little-endian => bytes [B, G, R, A].
                bright[idx] = b;
                bright[idx + 1] = g;
                bright[idx + 2] = r;
                bright[idx + 3] = 255;
                dimmed[idx] = (b as u32 * DIM / 255) as u8;
                dimmed[idx + 1] = (g as u32 * DIM / 255) as u8;
                dimmed[idx + 2] = (r as u32 * DIM / 255) as u8;
                dimmed[idx + 3] = 255;
            } else {
                bright[idx + 3] = 255;
                dimmed[idx + 3] = 255;
            }
        }
    }
    (dimmed, bright)
}

impl Selector {
    /// Selection rectangle in composite pixels: (x0, y0, x1, y1), normalized.
    fn selection_rect(&self) -> Option<(i32, i32, i32, i32)> {
        let start = self.start?;
        let (sx, sy) = start;
        let (cx, cy) = self.current;
        let x0 = sx.min(cx).round() as i32;
        let y0 = sy.min(cy).round() as i32;
        let x1 = sx.max(cx).round() as i32;
        let y1 = sy.max(cy).round() as i32;
        Some((x0, y0, x1, y1))
    }

    fn surface_index(&self, surface: &wl_surface::WlSurface) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|s| s.layer.wl_surface() == surface)
    }

    fn redraw_all(&mut self, qh: &QueueHandle<Self>) {
        for idx in 0..self.surfaces.len() {
            if self.surfaces[idx].configured {
                self.draw(idx, qh);
            }
        }
    }

    /// Render one surface straight into its shm buffer: dimmed bg (memcpy) +
    /// bright selection (per-row memcpy) + border + crosshair. No per-pixel
    /// sampling and no intermediate Vec, so it stays fast enough for live drag.
    fn draw(&mut self, idx: usize, qh: &QueueHandle<Self>) {
        // Gather everything that needs an immutable borrow of `self` up front, so
        // it does not clash with the mutable `self.pool` borrow below.
        let sel = self.selection_rect();
        let cursor = (self.cursor_surface == Some(idx)).then_some(self.cursor_local);
        let (w, h, scale) = {
            let s = &self.surfaces[idx];
            (s.width as i32, s.height as i32, s.scale)
        };
        let stride = w * 4;

        let (buffer, canvas) = match self
            .pool
            .create_buffer(w, h, stride, wl_shm::Format::Argb8888)
        {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[mst-selector] buffer alloc failed: {e}");
                return;
            }
        };

        let s = &self.surfaces[idx];
        // Base: dimmed frozen background (single memcpy).
        let n = canvas.len().min(s.dimmed.len());
        canvas[..n].copy_from_slice(&s.dimmed[..n]);

        // Bright (un-dimmed) selection, copied row by row from the precomputed layer.
        if let Some((x0, y0, x1, y1)) = sel {
            let lx0 = (x0 - s.off_x).clamp(0, w);
            let ly0 = (y0 - s.off_y).clamp(0, h);
            let lx1 = (x1 - s.off_x).clamp(0, w);
            let ly1 = (y1 - s.off_y).clamp(0, h);
            if lx1 > lx0 && ly1 > ly0 {
                let row_bytes = ((lx1 - lx0) * 4) as usize;
                for ly in ly0..ly1 {
                    let start = ((ly * w + lx0) * 4) as usize;
                    canvas[start..start + row_bytes]
                        .copy_from_slice(&s.bright[start..start + row_bytes]);
                }
                draw_rect_border(canvas, w, h, lx0, ly0, lx1, ly1, 2, ACCENT);
            }
        }

        // Crosshair guides spanning the output the pointer is on.
        if let Some((cxl, cyl)) = cursor {
            draw_vline(canvas, w, h, cxl.round() as i32, ACCENT, 110);
            draw_hline(canvas, w, h, cyl.round() as i32, ACCENT, 110);
        }

        let surface = s.layer.wl_surface();
        surface.set_buffer_scale(scale);
        surface.damage_buffer(0, 0, w, h);
        surface.frame(qh, surface.clone());
        if let Err(e) = buffer.attach_to(surface) {
            eprintln!("[mst-selector] attach failed: {e}");
            return;
        }
        s.layer.commit();
    }

    fn finish(&mut self) {
        if let Some((x0, y0, x1, y1)) = self.selection_rect() {
            let w = (x1 - x0).max(0) as u32;
            let h = (y1 - y0).max(0) as u32;
            if w > 2 && h > 2 {
                self.result = Some((x0.max(0) as u32, y0.max(0) as u32, w, h));
            }
        }
        self.exit = true;
    }
}

// --- tiny BGRA drawing helpers (alpha = blend amount over existing pixel) ---

fn blend_px(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, rgb: [u8; 3], a: u32) {
    if x < 0 || x >= w || y < 0 || y >= h {
        return;
    }
    let i = ((y * w + x) * 4) as usize;
    let ia = 255 - a;
    buf[i] = ((buf[i] as u32 * ia + rgb[2] as u32 * a) / 255) as u8;
    buf[i + 1] = ((buf[i + 1] as u32 * ia + rgb[1] as u32 * a) / 255) as u8;
    buf[i + 2] = ((buf[i + 2] as u32 * ia + rgb[0] as u32 * a) / 255) as u8;
    buf[i + 3] = 255;
}

fn draw_vline(buf: &mut [u8], w: i32, h: i32, x: i32, rgb: [u8; 3], a: u32) {
    for y in 0..h {
        blend_px(buf, w, h, x, y, rgb, a);
    }
}

fn draw_hline(buf: &mut [u8], w: i32, h: i32, y: i32, rgb: [u8; 3], a: u32) {
    for x in 0..w {
        blend_px(buf, w, h, x, y, rgb, a);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_rect_border(
    buf: &mut [u8],
    w: i32,
    h: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    t: i32,
    rgb: [u8; 3],
) {
    for k in 0..t {
        // top & bottom
        for x in x0..x1 {
            blend_px(buf, w, h, x, y0 + k, rgb, 255);
            blend_px(buf, w, h, x, y1 - 1 - k, rgb, 255);
        }
        // left & right
        for y in y0..y1 {
            blend_px(buf, w, h, x0 + k, y, rgb, 255);
            blend_px(buf, w, h, x1 - 1 - k, y, rgb, 255);
        }
    }
}

// --- Wayland handlers ---

impl CompositorHandler for Selector {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(
        &mut self,
        _: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        // Frame callbacks are requested per draw; nothing extra needed here since
        // we redraw eagerly on pointer motion.
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for Selector {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for Selector {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if let Some(idx) = self
            .surfaces
            .iter()
            .position(|s| s.layer.wl_surface() == layer.wl_surface())
        {
            self.surfaces[idx].configured = true;
            self.draw(idx, qh);
        }
    }
}

impl SeatHandler for Selector {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            if let Ok(kb) = self.seat_state.get_keyboard(qh, &seat, None) {
                self.keyboard = Some(kb);
            }
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            if let Ok(ptr) = self.seat_state.get_pointer(qh, &seat) {
                self.pointer = Some(ptr);
            }
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(kb) = self.keyboard.take() {
                kb.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(ptr) = self.pointer.take() {
                ptr.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for Selector {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        match event.keysym {
            Keysym::Escape => {
                self.result = None;
                self.exit = true;
            }
            Keysym::Return | Keysym::KP_Enter => self.finish(),
            _ => {}
        }
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
}

impl PointerHandler for Selector {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let mut motion_only = true; // false once a press/enter/leave needs an instant repaint
        let mut touched: Vec<usize> = Vec::new(); // surfaces to repaint when not a full redraw
        for event in events {
            let Some(idx) = self.surface_index(&event.surface) else {
                continue;
            };
            let (off_x, off_y) = (self.surfaces[idx].off_x, self.surfaces[idx].off_y);
            let global = (
                event.position.0 + off_x as f64,
                event.position.1 + off_y as f64,
            );
            match event.kind {
                PointerEventKind::Motion { .. } => {
                    self.cursor_surface = Some(idx);
                    self.cursor_local = event.position;
                    self.current = global;
                    touched.push(idx);
                }
                PointerEventKind::Enter { .. } => {
                    self.cursor_surface = Some(idx);
                    self.cursor_local = event.position;
                    self.current = global;
                    touched.push(idx);
                    motion_only = false;
                }
                PointerEventKind::Leave { .. } => {
                    if self.cursor_surface == Some(idx) {
                        self.cursor_surface = None;
                    }
                    touched.push(idx); // repaint to clear its crosshair
                    motion_only = false;
                }
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => {
                    self.start = Some(global);
                    self.current = global;
                    self.dragging = true;
                    motion_only = false;
                }
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => {
                    self.current = global;
                    self.dragging = false;
                    self.finish();
                    return;
                }
                _ => {}
            }
        }

        if touched.is_empty() && !self.dragging {
            return;
        }
        // Motion is throttled to ~120 fps; press/enter/leave bypass the throttle.
        if motion_only && self.last_redraw.elapsed() < std::time::Duration::from_millis(8) {
            return;
        }

        // While dragging, the selection rectangle can span several outputs, so all
        // must be repainted. While merely hovering, only the cursor's output changes
        // (its crosshair) — repaint just the touched surfaces.
        if self.dragging {
            self.redraw_all(qh);
        } else {
            touched.sort_unstable();
            touched.dedup();
            for idx in touched {
                if self.surfaces[idx].configured {
                    self.draw(idx, qh);
                }
            }
        }
        self.last_redraw = std::time::Instant::now();
    }
}

impl ShmHandler for Selector {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(Selector);
delegate_output!(Selector);
delegate_shm!(Selector);
delegate_seat!(Selector);
delegate_keyboard!(Selector);
delegate_pointer!(Selector);
delegate_layer!(Selector);
delegate_registry!(Selector);

impl ProvidesRegistryState for Selector {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}
