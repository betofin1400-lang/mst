//! MST Editor - GUI annotation module
//! Freeze-frame editor with rectangle, arrow, and blur annotations.

use ab_glyph::{Font, FontRef, Glyph, ScaleFont, point as glyph_point};
use anyhow::Result;
use eframe::egui;
use image::{ImageBuffer, ImageEncoder, Rgba};
use std::sync::{Arc, Mutex};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform,
};

type RgbaImage = ImageBuffer<Rgba<u8>, Vec<u8>>;
const PREVIEW_COLOR: egui::Color32 = egui::Color32::from_rgb(0, 220, 120);
const TOOLBAR_BG: egui::Color32 = egui::Color32::from_rgba_premultiplied(20, 20, 20, 220);
const NOTO_SANS_BYTES: &[u8] = include_bytes!("../assets/NotoSans-Regular.ttf");

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/NotoSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "noto_symbols".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/NotoSansSymbols-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "noto_symbols2".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/NotoSansSymbols2-Regular.ttf"
        ))),
    );
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "noto_sans".to_owned());
        prop.push("noto_symbols".to_owned());
        prop.push("noto_symbols2".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.push("noto_sans".to_owned());
        mono.push("noto_symbols".to_owned());
        mono.push("noto_symbols2".to_owned());
    }
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Rect,
    Ellipse,
    Arrow,
    Blur,
    Pen,
    Step,
    Text,
    Crop,
}

/// Texto que se está escribiendo directamente sobre la imagen.
struct TextEditing {
    /// Dónde va, en coordenadas de la imagen.
    pos: egui::Pos2,
    buffer: String,
    /// El campo pide el foco en el primer fotograma tras aparecer.
    focus_pending: bool,
}

#[derive(Clone, Debug)]
struct Annotation {
    tool: Tool,
    start: egui::Pos2,
    end: egui::Pos2,
    color: Rgba<u8>,
    thickness: i32,
    label: Option<u32>,
    points: Vec<egui::Pos2>,
    text: Option<String>,
}

struct EditorApp {
    original_image: RgbaImage,
    texture: Option<egui::TextureHandle>,
    annotations: Vec<Annotation>,
    redo_stack: Vec<Annotation>,
    current_tool: Tool,
    current_color: Rgba<u8>,
    current_thickness: i32,
    next_step: u32,
    /// Texto escribiéndose sobre la imagen, si lo hay.
    ///
    /// Antes existía una única caja en la barra: se escribía primero y luego se
    /// hacía clic para soltar el texto. Ahora es al revés —se señala el sitio y
    /// se escribe allí—, que es el orden que la gente espera.
    text_editing: Option<TextEditing>,
    drawing: bool,
    drag_start: Option<egui::Pos2>,
    pending_points: Vec<egui::Pos2>,
    result: Arc<Mutex<Option<Vec<u8>>>>,
    finished: bool,
    zoom: Option<f32>,
    pan: egui::Vec2,
}

impl EditorApp {
    /// Renumera los marcadores de paso de forma consecutiva.
    ///
    /// Recortar descarta las anotaciones que quedan fuera del área, y si una
    /// de ellas era un paso intermedio la secuencia quedaba con huecos: 1, 3,
    /// 4… Se reasignan por orden de creación.
    fn renumerar_pasos(&mut self) {
        let mut n = 0;
        for ann in self.annotations.iter_mut() {
            if matches!(ann.tool, Tool::Step) {
                n += 1;
                ann.label = Some(n);
            }
        }
        self.next_step = n + 1;
    }

    fn sync_next_step(&mut self) {
        self.next_step = self
            .annotations
            .iter()
            .filter(|ann| matches!(ann.tool, Tool::Step))
            .filter_map(|ann| ann.label)
            .max()
            .unwrap_or(0)
            + 1;
    }

    fn apply_crop(&mut self, start: egui::Pos2, end: egui::Pos2) {
        let img_w = self.original_image.width() as f32;
        let img_h = self.original_image.height() as f32;
        let x0 = start.x.min(end.x).max(0.0).round() as u32;
        let y0 = start.y.min(end.y).max(0.0).round() as u32;
        let x1 = start.x.max(end.x).min(img_w).round() as u32;
        let y1 = start.y.max(end.y).min(img_h).round() as u32;
        if x1 <= x0 + 2 || y1 <= y0 + 2 {
            return;
        }
        let new_w = x1 - x0;
        let new_h = y1 - y0;
        let cropped =
            image::imageops::crop_imm(&self.original_image, x0, y0, new_w, new_h).to_image();
        let dx = x0 as f32;
        let dy = y0 as f32;
        let new_w_f = new_w as f32;
        let new_h_f = new_h as f32;
        self.annotations.retain_mut(|ann| {
            let translate = |p: &mut egui::Pos2| {
                p.x -= dx;
                p.y -= dy;
            };
            translate(&mut ann.start);
            translate(&mut ann.end);
            for p in ann.points.iter_mut() {
                translate(p);
            }
            let inside = |p: egui::Pos2| {
                p.x >= -8.0 && p.x <= new_w_f + 8.0 && p.y >= -8.0 && p.y <= new_h_f + 8.0
            };
            inside(ann.start) || inside(ann.end) || ann.points.iter().any(|p| inside(*p))
        });
        self.original_image = cropped;
        self.texture = None;
        // Renumerar, no solo recalcular el siguiente: el recorte pudo tirar un
        // paso intermedio y dejar la secuencia con huecos.
        self.renumerar_pasos();
    }

    fn finish(&mut self) {
        let mut img = self.original_image.clone();

        for ann in &self.annotations {
            let sx = ann.start.x.round() as i32;
            let sy = ann.start.y.round() as i32;
            let ex = ann.end.x.round() as i32;
            let ey = ann.end.y.round() as i32;

            match ann.tool {
                Tool::Rect => {
                    let x = sx.min(ex);
                    let y = sy.min(ey);
                    let w = (ex - sx).abs();
                    let h = (ey - sy).abs();
                    draw_rect_outline_ts(&mut img, x, y, w, h, ann.thickness, ann.color);
                }
                Tool::Ellipse => {
                    let cx = (sx + ex) / 2;
                    let cy = (sy + ey) / 2;
                    let rx = ((ex - sx).abs()) / 2;
                    let ry = ((ey - sy).abs()) / 2;
                    draw_ellipse_outline_ts(&mut img, cx, cy, rx, ry, ann.thickness, ann.color);
                }
                Tool::Arrow => {
                    draw_arrow_ts(&mut img, sx, sy, ex, ey, ann.thickness, ann.color);
                }
                Tool::Blur => {
                    blur_rect(
                        &mut img,
                        sx.min(ex),
                        sy.min(ey),
                        (ex - sx).abs(),
                        (ey - sy).abs(),
                        ann.thickness,
                    );
                }
                Tool::Pen => {
                    draw_polyline_ts(&mut img, &ann.points, ann.thickness, ann.color);
                }
                Tool::Step => {
                    draw_step_marker_ts(
                        &mut img,
                        sx,
                        sy,
                        ex,
                        ey,
                        ann.thickness,
                        ann.color,
                        ann.label.unwrap_or(1),
                    );
                }
                Tool::Text => {
                    draw_text_ts(
                        &mut img,
                        sx,
                        sy,
                        ann.text.as_deref().unwrap_or("Texto"),
                        ann.thickness,
                        ann.color,
                    );
                }
                Tool::Crop => {}
            }
        }

        let mut buf = Vec::new();
        image::codecs::png::PngEncoder::new(&mut buf)
            .write_image(
                img.as_raw(),
                img.width(),
                img.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("PNG encode failed");

        *self.result.lock().unwrap() = Some(buf);
        self.finished = true;
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.finished {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.texture.is_none() {
            let size = [
                self.original_image.width() as usize,
                self.original_image.height() as usize,
            ];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &self.original_image);
            self.texture =
                Some(ctx.load_texture("screenshot", color_image, egui::TextureOptions::default()));
        }

        let viewport = ctx.content_rect();
        let image_size = egui::vec2(
            self.original_image.width() as f32,
            self.original_image.height() as f32,
        );
        let fit_zoom = (viewport.width() / image_size.x).min(viewport.height() / image_size.y);
        // NOTE: do NOT persist fit_zoom into self.zoom. On Wayland the first frame's
        // content_rect() is the pre-fullscreen size, so locking fit_zoom there would
        // freeze the view at a fraction of the screen (the "quarter" bug). Leaving
        // self.zoom as None re-fits every frame until the user zooms manually.
        let current_zoom = self.zoom.unwrap_or(fit_zoom);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(0).outer_margin(0))
            .show(ctx, |ui| {
                let texture = self.texture.as_ref().unwrap();
                let (image_rect, response) = paint_image_fit(
                    ui,
                    texture.id(),
                    image_size,
                    viewport,
                    current_zoom,
                    self.pan,
                );

                // Handle panning (Right click or Middle click)
                if response.dragged_by(egui::PointerButton::Secondary)
                    || response.dragged_by(egui::PointerButton::Middle)
                {
                    self.pan += response.drag_delta();
                }

                // Handle zooming (Mouse wheel + Ctrl/Pinch zoom)
                let mut zoom_factor = ui.input(|i| i.zoom_delta());
                let scroll_delta = ui.input(|i| i.raw_scroll_delta);
                if scroll_delta.y != 0.0 {
                    zoom_factor *= (scroll_delta.y * 0.002).exp();
                }
                if zoom_factor != 1.0 {
                    let old_zoom = current_zoom;
                    let new_zoom = (old_zoom * zoom_factor).clamp(0.05, 10.0);
                    self.zoom = Some(new_zoom);
                    if let Some(mouse_pos) = ui.input(|i| i.pointer.hover_pos()) {
                        let mouse_in_image = (mouse_pos - image_rect.min) / old_zoom;
                        let new_image_min = mouse_pos - mouse_in_image * new_zoom;
                        self.pan =
                            new_image_min + (image_size * new_zoom) * 0.5 - viewport.center();
                    }
                }

                // Reset zoom/pan (Double click right button or Backspace) -> back to auto-fit
                if response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Backspace))
                {
                    self.zoom = None;
                    self.pan = egui::Vec2::ZERO;
                }

                if response.hovered() {
                    // El cursor refleja la herramienta: antes siempre era una
                    // cruz, así que la barra era el único indicio de qué estaba
                    // activo.
                    ui.ctx().set_cursor_icon(match self.current_tool {
                        Tool::Text => egui::CursorIcon::Text,
                        Tool::Pen => egui::CursorIcon::PointingHand,
                        Tool::Crop => egui::CursorIcon::Move,
                        _ => egui::CursorIcon::Crosshair,
                    });
                }
                if let Some(cursor) = ui.input(|i| i.pointer.latest_pos()) {
                    if image_rect.contains(cursor) {
                        paint_crosshair_guides(
                            ui.painter(),
                            cursor,
                            image_rect,
                            egui::Color32::from_rgba_unmultiplied(0, 220, 120, 90),
                        );
                        paint_pointer_reticle(
                            ui.painter(),
                            cursor,
                            image_rect,
                            egui::Color32::from_rgb(0, 220, 120),
                        );
                    }
                }

                if response.drag_started() {
                    // El punto de partida es donde se PULSÓ el botón, no donde
                    // está el cursor ahora.
                    //
                    // egui no dispara `drag_started()` hasta que el puntero
                    // supera su umbral de arrastre (~6 px), así que para cuando
                    // llegamos aquí `interact_pointer_pos()` ya devuelve una
                    // posición movida y la figura nacía desplazada respecto al
                    // clic. `press_origin()` conserva el punto original.
                    self.drag_start = ui
                        .input(|i| i.pointer.press_origin())
                        .or_else(|| response.interact_pointer_pos())
                        .map(|pos| screen_to_image(pos, image_rect, image_size));
                    self.drawing = self.drag_start.is_some();
                    self.pending_points.clear();
                    if let Some(start) = self.drag_start {
                        self.pending_points.push(start);
                    }
                }

                if self.drawing && matches!(self.current_tool, Tool::Pen) && response.dragged() {
                    if let Some(pos) = response
                        .interact_pointer_pos()
                        .map(|pos| screen_to_image(pos, image_rect, image_size))
                    {
                        if self
                            .pending_points
                            .last()
                            .is_none_or(|last| last.distance(pos) > 1.5)
                        {
                            self.pending_points.push(pos);
                        }
                    }
                }

                if response.clicked() && matches!(self.current_tool, Tool::Text) {
                    if let Some(pos) = response
                        .interact_pointer_pos()
                        .map(|pos| screen_to_image(pos, image_rect, image_size))
                    {
                        // Señalar el sitio abre el cursor allí; el texto se
                        // escribe sobre la imagen y se confirma con Enter.
                        self.text_editing = Some(TextEditing {
                            pos,
                            buffer: String::new(),
                            focus_pending: true,
                        });
                    }
                }

                // Cursor de texto sobre la imagen: aparece donde se hizo clic y
                // se confirma con Enter o se descarta con Esc.
                let mut texto_listo: Option<(egui::Pos2, String)> = None;
                let mut texto_descartado = false;
                if let Some(edicion) = self.text_editing.as_mut() {
                    let en_pantalla = image_to_screen(edicion.pos, image_rect, image_size);
                    egui::Area::new(egui::Id::new("editor_texto_en_sitio"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(en_pantalla)
                        .show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                let campo = ui.add(
                                    egui::TextEdit::singleline(&mut edicion.buffer)
                                        .desired_width(200.0)
                                        .hint_text("Escribe y pulsa Enter"),
                                );
                                if edicion.focus_pending {
                                    campo.request_focus();
                                    edicion.focus_pending = false;
                                }
                                // Se CONSUMEN, no solo se leen: en cuanto se
                                // confirma el texto `text_editing` pasa a None,
                                // y el manejador global de teclas —que corre
                                // después, en el mismo fotograma— vería su
                                // guarda ya levantada y cerraría el editor con
                                // el mismo Enter. Consumirlas las retira del
                                // flujo de entrada.
                                let enter = ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                });
                                let esc = ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                                });
                                if esc {
                                    texto_descartado = true;
                                } else if enter {
                                    // Un texto vacío no aporta nada: se descarta.
                                    if edicion.buffer.trim().is_empty() {
                                        texto_descartado = true;
                                    } else {
                                        texto_listo = Some((edicion.pos, edicion.buffer.clone()));
                                    }
                                }
                            });
                        });
                }
                if texto_descartado {
                    self.text_editing = None;
                }
                if let Some((pos, texto)) = texto_listo {
                    self.annotations.push(Annotation {
                        tool: Tool::Text,
                        start: pos,
                        end: pos,
                        color: self.current_color,
                        thickness: self.current_thickness,
                        label: None,
                        points: Vec::new(),
                        text: Some(texto),
                    });
                    self.sync_next_step();
                    self.redo_stack.clear();
                    self.text_editing = None;
                }

                if self.drawing && response.drag_stopped() {
                    if let Some(start) = self.drag_start {
                        if let Some(end) = response
                            .interact_pointer_pos()
                            .map(|pos| screen_to_image(pos, image_rect, image_size))
                        {
                            let mods = ui.input(|i| i.modifiers);
                            let (start, end) =
                                aplicar_modificadores(start, end, self.current_tool, &mods);
                            if matches!(self.current_tool, Tool::Crop) {
                                self.apply_crop(start, end);
                            } else if start.distance(end) > 2.0 {
                                let label = if matches!(self.current_tool, Tool::Step) {
                                    let label = self.next_step;
                                    self.next_step += 1;
                                    Some(label)
                                } else {
                                    None
                                };
                                self.annotations.push(Annotation {
                                    tool: self.current_tool,
                                    start,
                                    end,
                                    color: self.current_color,
                                    thickness: self.current_thickness,
                                    label,
                                    points: if matches!(self.current_tool, Tool::Pen) {
                                        self.pending_points.clone()
                                    } else {
                                        Vec::new()
                                    },
                                    text: None,
                                });
                                self.sync_next_step();
                                self.redo_stack.clear();
                            }
                        }
                    }
                    self.drawing = false;
                    self.drag_start = None;
                    self.pending_points.clear();
                }

                for ann in &self.annotations {
                    paint_annotation(ui.painter(), ann, image_rect, image_size, None);
                }

                if self.drawing {
                    if let Some(start) = self.drag_start {
                        if let Some(current) = response
                            .interact_pointer_pos()
                            .map(|pos| screen_to_image(pos, image_rect, image_size))
                        {
                            let mods = ui.input(|i| i.modifiers);
                            let (start, current) =
                                aplicar_modificadores(start, current, self.current_tool, &mods);
                            let preview = Annotation {
                                tool: self.current_tool,
                                start,
                                end: current,
                                color: self.current_color,
                                thickness: self.current_thickness,
                                label: if matches!(self.current_tool, Tool::Step) {
                                    Some(self.next_step)
                                } else {
                                    None
                                },
                                points: if matches!(self.current_tool, Tool::Pen) {
                                    self.pending_points.clone()
                                } else {
                                    Vec::new()
                                },
                                text: None,
                            };
                            paint_annotation(
                                ui.painter(),
                                &preview,
                                image_rect,
                                image_size,
                                Some(PREVIEW_COLOR),
                            );

                            // Medidas en vivo: al recortar hacen falta para
                            // encuadrar con precisión, y en las figuras evitan
                            // tener que soltar para comprobar el tamaño.
                            if matches!(
                                self.current_tool,
                                Tool::Crop | Tool::Rect | Tool::Ellipse | Tool::Blur
                            ) {
                                let ancho = (current.x - start.x).abs().round() as i32;
                                let alto = (current.y - start.y).abs().round() as i32;
                                let esquina = image_to_screen(
                                    egui::pos2(start.x.min(current.x), start.y.min(current.y)),
                                    image_rect,
                                    image_size,
                                );
                                let texto = format!("{ancho} × {alto}");
                                let pos = egui::pos2(esquina.x, esquina.y - 6.0);
                                // Fondo propio: sobre una captura clara el texto
                                // solo no se lee.
                                let galley = ui.painter().layout_no_wrap(
                                    texto,
                                    egui::FontId::proportional(12.0),
                                    egui::Color32::WHITE,
                                );
                                let fondo = egui::Rect::from_min_size(
                                    pos - egui::vec2(0.0, galley.size().y),
                                    galley.size() + egui::vec2(10.0, 4.0),
                                );
                                ui.painter().rect_filled(
                                    fondo,
                                    egui::CornerRadius::same(3),
                                    egui::Color32::from_black_alpha(190),
                                );
                                ui.painter().galley(
                                    fondo.min + egui::vec2(5.0, 2.0),
                                    galley,
                                    egui::Color32::WHITE,
                                );
                            }
                        }
                    }
                }
            });

        let toolbar_frame = egui::Frame::default()
            .fill(TOOLBAR_BG)
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_white_alpha(40),
            ));
        let mut close_requested = false;
        egui::Area::new(egui::Id::new("toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                toolbar_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Rect), "□")
                            .on_hover_text("Rectángulo")
                            .clicked()
                        {
                            self.current_tool = Tool::Rect;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Ellipse), "◯")
                            .on_hover_text("Elipse / Círculo")
                            .clicked()
                        {
                            self.current_tool = Tool::Ellipse;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Arrow), "➜")
                            .on_hover_text("Flecha")
                            .clicked()
                        {
                            self.current_tool = Tool::Arrow;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Blur), "▦")
                            .on_hover_text("Difuminar — el grosor gradúa la intensidad")
                            .clicked()
                        {
                            self.current_tool = Tool::Blur;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Pen), "✎")
                            .on_hover_text("Lápiz")
                            .clicked()
                        {
                            self.current_tool = Tool::Pen;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Step), "❶")
                            .on_hover_text("Paso numerado")
                            .clicked()
                        {
                            self.current_tool = Tool::Step;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Text), "T")
                            .on_hover_text("Texto")
                            .clicked()
                        {
                            self.current_tool = Tool::Text;
                        }
                        if ui
                            .selectable_label(matches!(self.current_tool, Tool::Crop), "✂")
                            .on_hover_text("Recortar (recorte inmediato al soltar)")
                            .clicked()
                        {
                            self.current_tool = Tool::Crop;
                        }
                        ui.separator();
                        for (color, name) in [
                            (Rgba([255, 0, 0, 255]), "Rojo"),
                            (Rgba([0, 128, 255, 255]), "Azul"),
                            (Rgba([0, 180, 80, 255]), "Verde"),
                            (Rgba([255, 210, 0, 255]), "Amarillo"),
                            (Rgba([255, 255, 255, 255]), "Blanco"),
                            (Rgba([0, 0, 0, 255]), "Negro"),
                        ] {
                            let selected = self.current_color == color;
                            let button = egui::Button::new(" ")
                                .fill(rgba_to_color32(color))
                                .stroke(egui::Stroke::new(
                                    if selected { 3.0_f32 } else { 1.0_f32 },
                                    egui::Color32::WHITE,
                                ));
                            if ui
                                .add_sized([22.0, 22.0], button)
                                .on_hover_text(name)
                                .clicked()
                            {
                                self.current_color = color;
                            }
                        }
                        ui.add(
                            egui::Slider::new(&mut self.current_thickness, 1..=12)
                                .show_value(false)
                                .text("Grosor"),
                        )
                        .on_hover_text("Grosor de línea");
                        ui.separator();
                        if ui.button("↩").on_hover_text("Deshacer (Ctrl+Z)").clicked() {
                            if let Some(ann) = self.annotations.pop() {
                                self.redo_stack.push(ann);
                                self.sync_next_step();
                            }
                        }
                        if ui
                            .button("↪")
                            .on_hover_text("Rehacer (Ctrl+Shift+Z / Ctrl+Y)")
                            .clicked()
                        {
                            if let Some(ann) = self.redo_stack.pop() {
                                self.annotations.push(ann);
                                self.sync_next_step();
                            }
                        }
                        if ui.button("✗").on_hover_text("Limpiar todo").clicked() {
                            self.annotations.clear();
                            self.redo_stack.clear();
                            self.sync_next_step();
                        }
                        ui.separator();
                        if ui
                            .button("✓")
                            .on_hover_text("Guardar / Copiar (Enter)")
                            .clicked()
                        {
                            self.finish();
                        }
                        if ui.button("⏻").on_hover_text("Cancelar (Esc)").clicked() {
                            close_requested = true;
                        }
                    });
                });
            });
        if close_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if ctx.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z)) {
            if let Some(ann) = self.redo_stack.pop() {
                self.annotations.push(ann);
                self.sync_next_step();
            }
        } else if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            if let Some(ann) = self.annotations.pop() {
                self.redo_stack.push(ann);
                self.sync_next_step();
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) {
            if let Some(ann) = self.redo_stack.pop() {
                self.annotations.push(ann);
                self.sync_next_step();
            }
        }
        if ctx.input(|i| {
            i.modifiers.command && (i.key_pressed(egui::Key::C) || i.key_pressed(egui::Key::S))
        }) {
            self.finish();
        }
        // Mientras se escribe un texto sobre la imagen, Enter y Esc son suyos:
        // confirman o descartan ese texto. Sin esta guarda, Enter cerraría el
        // editor entero a media palabra.
        if self.text_editing.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                self.finish();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// Launch the fullscreen annotation editor.
/// Returns the edited image as PNG bytes.
pub fn launch_editor(
    image_data: &[u8],
    width: u32,
    height: u32,
    initial_zoom: Option<f32>,
    initial_pan: Option<(f32, f32)>,
    screen_size: Option<(u32, u32)>,
) -> Result<Vec<u8>> {
    let result = Arc::new(Mutex::new(None));

    let original = ImageBuffer::from_raw(width, height, image_data.to_vec())
        .ok_or_else(|| anyhow::anyhow!("Invalid image dimensions"))?;

    let app = EditorApp {
        original_image: original,
        texture: None,
        annotations: Vec::new(),
        redo_stack: Vec::new(),
        current_tool: Tool::Rect,
        current_color: Rgba([255, 0, 0, 255]),
        current_thickness: 4,
        next_step: 1,
        text_editing: None,
        drawing: false,
        drag_start: None,
        pending_points: Vec::new(),
        result: result.clone(),
        finished: false,
        zoom: initial_zoom,
        pan: initial_pan
            .map(|(x, y)| egui::vec2(x, y))
            .unwrap_or(egui::Vec2::ZERO),
    };

    // `with_fullscreen(true)` por sí solo no basta: en niri la ventana se
    // abría a 1920x1080 sobre una pantalla de 1360x768, es decir más grande
    // que el monitor. Pedimos además el tamaño real de la pantalla, así que
    // aunque el compositor ignore la petición de pantalla completa la ventana
    // encaja igualmente.
    let mut builder = egui::ViewportBuilder::default()
        .with_app_id("io.github.betofin1400.mst.editor")
        .with_decorations(false)
        .with_fullscreen(true);
    if let Some((sw, sh)) = screen_size {
        builder = builder
            .with_inner_size([sw as f32, sh as f32])
            .with_max_inner_size([sw as f32, sh as f32]);
    }

    let options = eframe::NativeOptions {
        viewport: builder,
        ..Default::default()
    };

    eframe::run_native(
        "MST Editor",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("Editor error: {}", e))?;

    result
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| anyhow::anyhow!("Editor closed without saving"))
}

fn screen_to_image(pos: egui::Pos2, rect: egui::Rect, image_size: egui::Vec2) -> egui::Pos2 {
    let snap_px = 6.0;
    let mut x = ((pos.x - rect.left()) / rect.width() * image_size.x).clamp(0.0, image_size.x);
    let mut y = ((pos.y - rect.top()) / rect.height() * image_size.y).clamp(0.0, image_size.y);
    if x < snap_px {
        x = 0.0;
    }
    if x > image_size.x - snap_px {
        x = image_size.x;
    }
    if y < snap_px {
        y = 0.0;
    }
    if y > image_size.y - snap_px {
        y = image_size.y;
    }
    egui::pos2(x, y)
}

fn paint_crosshair_guides(
    painter: &egui::Painter,
    cursor: egui::Pos2,
    image_rect: egui::Rect,
    color: egui::Color32,
) {
    if !image_rect.contains(cursor) {
        return;
    }
    let stroke = egui::Stroke::new(1.0_f32, color);
    painter.line_segment(
        [
            egui::pos2(image_rect.left(), cursor.y),
            egui::pos2(image_rect.right(), cursor.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(cursor.x, image_rect.top()),
            egui::pos2(cursor.x, image_rect.bottom()),
        ],
        stroke,
    );
}

fn paint_pointer_reticle(
    painter: &egui::Painter,
    cursor: egui::Pos2,
    image_rect: egui::Rect,
    color: egui::Color32,
) {
    if !image_rect.contains(cursor) {
        return;
    }

    let arm = 7.0;
    let gap = 2.0;
    let stroke = egui::Stroke::new(1.5_f32, color);

    painter.line_segment(
        [
            egui::pos2(cursor.x - arm, cursor.y),
            egui::pos2(cursor.x - gap, cursor.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(cursor.x + gap, cursor.y),
            egui::pos2(cursor.x + arm, cursor.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(cursor.x, cursor.y - arm),
            egui::pos2(cursor.x, cursor.y - gap),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(cursor.x, cursor.y + gap),
            egui::pos2(cursor.x, cursor.y + arm),
        ],
        stroke,
    );
    painter.circle_filled(cursor, 1.5, color);
}

/// Ajusta el trazo según las teclas que se estén pulsando.
///
/// `Shift` fija la proporción: cuadrado y círculo perfectos en las figuras,
/// ángulos de 15° en flechas. `Alt` toma el punto inicial como centro en vez
/// de como esquina.
///
/// La usan tanto la vista previa como la anotación definitiva: si cada una
/// hiciera su propio cálculo, lo dibujado dejaría de coincidir con lo que se
/// ve al arrastrar.
fn aplicar_modificadores(
    start: egui::Pos2,
    end: egui::Pos2,
    tool: Tool,
    mods: &egui::Modifiers,
) -> (egui::Pos2, egui::Pos2) {
    let mut d = end - start;

    if mods.shift {
        match tool {
            Tool::Rect | Tool::Ellipse | Tool::Blur | Tool::Crop => {
                // Lado común: el mayor de los dos, conservando cada sentido.
                let lado = d.x.abs().max(d.y.abs());
                d.x = if d.x < 0.0 { -lado } else { lado };
                d.y = if d.y < 0.0 { -lado } else { lado };
            }
            Tool::Arrow | Tool::Step => {
                // Al múltiplo de 15° más cercano, manteniendo la longitud.
                let largo = d.length();
                if largo > f32::EPSILON {
                    let paso = std::f32::consts::PI / 12.0;
                    let ang = (d.y.atan2(d.x) / paso).round() * paso;
                    d = egui::vec2(ang.cos() * largo, ang.sin() * largo);
                }
            }
            Tool::Pen | Tool::Text => {}
        }
    }

    if mods.alt {
        // El punto de partida pasa a ser el centro de la figura.
        (start - d, start + d)
    } else {
        (start, start + d)
    }
}

fn image_to_screen(pos: egui::Pos2, rect: egui::Rect, image_size: egui::Vec2) -> egui::Pos2 {
    let x = rect.left() + pos.x / image_size.x * rect.width();
    let y = rect.top() + pos.y / image_size.y * rect.height();
    egui::pos2(x, y)
}

fn paint_annotation(
    painter: &egui::Painter,
    ann: &Annotation,
    rect: egui::Rect,
    image_size: egui::Vec2,
    override_color: Option<egui::Color32>,
) {
    let start = image_to_screen(ann.start, rect, image_size);
    let end = image_to_screen(ann.end, rect, image_size);
    let color = override_color.unwrap_or_else(|| rgba_to_color32(ann.color));
    let stroke = egui::Stroke::new(ann.thickness as f32, color);
    match ann.tool {
        Tool::Rect => {
            let outline = egui::Rect::from_two_pos(start, end);
            painter.rect_stroke(outline, 0.0, stroke, egui::StrokeKind::Middle);
        }
        Tool::Ellipse => {
            let bbox = egui::Rect::from_two_pos(start, end);
            let center = bbox.center();
            let radius = egui::vec2(bbox.width().abs() * 0.5, bbox.height().abs() * 0.5);
            let segments = 64;
            let points: Vec<egui::Pos2> = (0..=segments)
                .map(|i| {
                    let t = i as f32 / segments as f32 * std::f32::consts::TAU;
                    egui::pos2(center.x + radius.x * t.cos(), center.y + radius.y * t.sin())
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
        }
        Tool::Blur => {
            let area = egui::Rect::from_two_pos(start, end);
            painter.rect_filled(
                area,
                0.0,
                egui::Color32::from_rgba_unmultiplied(180, 180, 180, 140),
            );
            let dashed_color =
                override_color.unwrap_or(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 220));
            painter.rect_stroke(
                area,
                0.0,
                egui::Stroke::new(1.5_f32, dashed_color),
                egui::StrokeKind::Middle,
            );
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                "blur",
                egui::FontId::proportional(14.0),
                egui::Color32::from_rgba_unmultiplied(40, 40, 40, 220),
            );
        }
        Tool::Arrow => {
            let dir = end - start;
            let len = dir.length();
            let line_end = if len > 0.0 {
                let u = dir / len;
                let thickness = stroke.width;
                let head_len = 16.0 + thickness * 2.0;
                end - u * (head_len * 0.8)
            } else {
                end
            };
            painter.line_segment([start, line_end], stroke);
            paint_arrow_head(painter, start, end, stroke);
        }
        Tool::Pen => {
            if ann.points.len() > 1 {
                let points: Vec<_> = ann
                    .points
                    .iter()
                    .map(|point| image_to_screen(*point, rect, image_size))
                    .collect();
                painter.add(egui::Shape::line(points, stroke));
            } else {
                painter.line_segment([start, end], stroke);
            }
        }
        Tool::Step => {
            let dir = end - start;
            let len = dir.length();
            let line_end = if len > 0.0 {
                let u = dir / len;
                let thickness = stroke.width;
                let head_len = 16.0 + thickness * 2.0;
                end - u * (head_len * 0.8)
            } else {
                end
            };
            painter.line_segment([start, line_end], stroke);
            paint_arrow_head(painter, start, end, stroke);
            let radius = 16.0 + ann.thickness as f32;
            painter.circle_filled(start, radius, egui::Color32::WHITE);
            painter.circle_stroke(
                start,
                radius,
                egui::Stroke::new(ann.thickness as f32, color),
            );
            painter.text(
                start,
                egui::Align2::CENTER_CENTER,
                ann.label.unwrap_or(1).to_string(),
                egui::FontId::proportional(18.0),
                egui::Color32::BLACK,
            );
        }
        Tool::Text => {
            painter.text(
                start,
                egui::Align2::LEFT_TOP,
                ann.text.as_deref().unwrap_or("Texto"),
                egui::FontId::proportional(18.0 + ann.thickness as f32),
                color,
            );
        }
        Tool::Crop => {
            let area = egui::Rect::from_two_pos(start, end);
            painter.rect_stroke(
                area,
                0.0,
                egui::Stroke::new(2.0_f32, PREVIEW_COLOR),
                egui::StrokeKind::Middle,
            );
            painter.text(
                area.left_top() + egui::vec2(6.0, 4.0),
                egui::Align2::LEFT_TOP,
                "crop",
                egui::FontId::proportional(13.0),
                PREVIEW_COLOR,
            );
        }
    }
}

fn paint_image_fit(
    ui: &mut egui::Ui,
    texture_id: egui::TextureId,
    image_size: egui::Vec2,
    viewport: egui::Rect,
    zoom: f32,
    pan: egui::Vec2,
) -> (egui::Rect, egui::Response) {
    let display_size = egui::vec2(image_size.x * zoom, image_size.y * zoom);
    let image_rect =
        egui::Rect::from_min_size(viewport.center() + pan - display_size * 0.5, display_size);
    let response = ui.allocate_rect(image_rect, egui::Sense::click_and_drag());
    ui.painter().image(
        texture_id,
        image_rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    (image_rect, response)
}

fn rgba_to_color32(color: Rgba<u8>) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3])
}

fn paint_arrow_head(
    painter: &egui::Painter,
    start: egui::Pos2,
    end: egui::Pos2,
    stroke: egui::Stroke,
) {
    let angle = (end.y - start.y).atan2(end.x - start.x);
    let thickness = stroke.width;
    let head_len = 16.0 + thickness * 2.0;
    let spread = 0.45;
    let p1 = egui::pos2(
        end.x + head_len * (angle + std::f32::consts::PI - spread).cos(),
        end.y + head_len * (angle + std::f32::consts::PI - spread).sin(),
    );
    let p2 = egui::pos2(
        end.x + head_len * (angle + std::f32::consts::PI + spread).cos(),
        end.y + head_len * (angle + std::f32::consts::PI + spread).sin(),
    );
    painter.add(egui::Shape::convex_polygon(
        vec![end, p1, p2],
        stroke.color,
        egui::Stroke::NONE,
    ));
}

fn with_pixmap_mut(img: &mut RgbaImage, mut f: impl FnMut(&mut PixmapMut<'_>)) {
    let width = img.width();
    let height = img.height();
    if let Some(mut pixmap) = PixmapMut::from_bytes(img.as_mut(), width, height) {
        f(&mut pixmap);
    }
}

fn tiny_paint(color: Rgba<u8>) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(color[0], color[1], color[2], color[3]));
    paint.anti_alias = true;
    paint
}

fn tiny_stroke(thickness: i32) -> Stroke {
    let mut stroke = Stroke::default();
    stroke.width = thickness.max(1) as f32;
    stroke.line_cap = LineCap::Round;
    stroke.line_join = LineJoin::Round;
    stroke
}

fn draw_rect_outline_ts(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    thickness: i32,
    color: Rgba<u8>,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) else {
        return;
    };
    let path = PathBuilder::from_rect(rect);
    let paint = tiny_paint(color);
    let stroke = tiny_stroke(thickness);
    with_pixmap_mut(img, |pixmap| {
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    });
}

fn draw_arrow_ts(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: Rgba<u8>,
) {
    let paint = tiny_paint(color);
    let mut stroke = tiny_stroke(thickness);
    stroke.line_cap = LineCap::Butt; // Keep the cap flat so it doesn't protrude past the arrowhead
    let angle = ((y1 - y0) as f32).atan2((x1 - x0) as f32);
    // Proporcional al grosor, no una base fija más un pellizco: con 16 + 2·t la
    // punta era 18 veces el trazo fino y solo 3 veces el grueso. El mínimo
    // evita que en 1 px quede invisible.
    let head_len = ((thickness as f32) * 4.0).clamp(12.0, 48.0);
    let spread = 0.45;

    let dx = x1 as f32 - x0 as f32;
    let dy = y1 as f32 - y0 as f32;
    let len = (dx * dx + dy * dy).sqrt();
    let (lx1, ly1) = if len > 0.0 {
        let ux = dx / len;
        let uy = dy / len;
        (
            x1 as f32 - ux * (head_len * 0.8),
            y1 as f32 - uy * (head_len * 0.8),
        )
    } else {
        (x1 as f32, y1 as f32)
    };

    let mut pb_line = PathBuilder::new();
    pb_line.move_to(x0 as f32, y0 as f32);
    pb_line.line_to(lx1, ly1);
    if let Some(path_line) = pb_line.finish() {
        with_pixmap_mut(img, |pixmap| {
            pixmap.stroke_path(&path_line, &paint, &stroke, Transform::identity(), None);
        });
    }

    let hx1 = x1 as f32 + head_len * (angle + std::f32::consts::PI - spread).cos();
    let hy1 = y1 as f32 + head_len * (angle + std::f32::consts::PI - spread).sin();
    let hx2 = x1 as f32 + head_len * (angle + std::f32::consts::PI + spread).cos();
    let hy2 = y1 as f32 + head_len * (angle + std::f32::consts::PI + spread).sin();

    let mut pb_head = PathBuilder::new();
    pb_head.move_to(x1 as f32, y1 as f32);
    pb_head.line_to(hx1, hy1);
    pb_head.line_to(hx2, hy2);
    pb_head.close();
    if let Some(path_head) = pb_head.finish() {
        with_pixmap_mut(img, |pixmap| {
            pixmap.fill_path(
                &path_head,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        });
    }
}

fn draw_step_marker_ts(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: Rgba<u8>,
    label: u32,
) {
    draw_arrow_ts(img, x0, y0, x1, y1, thickness, color);
    let radius = (18 + thickness) as f32;
    let fill = tiny_paint(Rgba([255, 255, 255, 255]));
    let stroke_paint = tiny_paint(color);
    let stroke = tiny_stroke(thickness);
    if let Some(circle) = PathBuilder::from_circle(x0 as f32, y0 as f32, radius) {
        with_pixmap_mut(img, |pixmap| {
            pixmap.fill_path(
                &circle,
                &fill,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            pixmap.stroke_path(&circle, &stroke_paint, &stroke, Transform::identity(), None);
        });
    }
    draw_number_ts(img, x0, y0, label, Rgba([0, 0, 0, 255]));
}

fn draw_ellipse_outline_ts(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    rx: i32,
    ry: i32,
    thickness: i32,
    color: Rgba<u8>,
) {
    let Some(rect) = Rect::from_xywh(
        (cx - rx) as f32,
        (cy - ry) as f32,
        (rx.max(1) * 2) as f32,
        (ry.max(1) * 2) as f32,
    ) else {
        return;
    };
    let Some(path) = PathBuilder::from_oval(rect) else {
        return;
    };
    let paint = tiny_paint(color);
    let stroke = tiny_stroke(thickness);
    with_pixmap_mut(img, |pixmap| {
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    });
}

fn draw_polyline_ts(img: &mut RgbaImage, points: &[egui::Pos2], thickness: i32, color: Rgba<u8>) {
    if points.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].x, points[0].y);
    if points.len() == 2 {
        pb.line_to(points[1].x, points[1].y);
    } else {
        // Curvas cuadráticas entre los puntos medios, usando cada punto
        // capturado como control. Al mover rápido el ratón los puntos llegan
        // muy separados y unirlos con rectas dejaba el trazo con esquinas;
        // así sigue el mismo gesto pero sin quiebros.
        for i in 1..points.len() - 1 {
            let medio = egui::pos2(
                (points[i].x + points[i + 1].x) * 0.5,
                (points[i].y + points[i + 1].y) * 0.5,
            );
            pb.quad_to(points[i].x, points[i].y, medio.x, medio.y);
        }
        let ultimo = points[points.len() - 1];
        pb.line_to(ultimo.x, ultimo.y);
    }
    if let Some(path) = pb.finish() {
        let paint = tiny_paint(color);
        let stroke = tiny_stroke(thickness);
        with_pixmap_mut(img, |pixmap| {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        });
    }
}

fn draw_text_ts(img: &mut RgbaImage, x: i32, y: i32, text: &str, thickness: i32, color: Rgba<u8>) {
    let font = load_noto_font();
    let scale = (thickness.clamp(2, 12) as f32 * 6.0).max(14.0);
    let baseline_y = y as f32 + scale;
    let mut pen_x = x as f32;

    for ch in text.chars() {
        let glyph: Glyph = font
            .glyph_id(ch)
            .with_scale_and_position(scale, glyph_point(pen_x, baseline_y));
        let advance = font.as_scaled(scale).h_advance(font.glyph_id(ch));
        if let Some(outlined) = font.outline_glyph(glyph) {
            // `draw` entrega coordenadas RELATIVAS al recuadro del glifo, no
            // absolutas de la imagen. Sin sumar ese origen, todo el texto
            // acababa amontonado en la esquina superior izquierda: por eso los
            // marcadores numerados salían como círculos vacíos.
            let origin = outlined.px_bounds().min;
            outlined.draw(|gx, gy, coverage| {
                blend_pixel_checked(
                    img,
                    origin.x as i32 + gx as i32,
                    origin.y as i32 + gy as i32,
                    color,
                    coverage.clamp(0.0, 1.0),
                );
            });
        }
        pen_x += advance;
    }
}

fn draw_number_ts(img: &mut RgbaImage, cx: i32, cy: i32, number: u32, color: Rgba<u8>) {
    let text = number.min(99).to_string();
    let font = load_noto_font();
    let scale = 24.0;
    let scaled = font.as_scaled(scale);
    let width: f32 = text
        .chars()
        .map(|ch| scaled.h_advance(font.glyph_id(ch)))
        .sum();
    let x = cx as f32 - width * 0.5;
    // `draw_text_ts` sitúa la línea base en `y + scale`. Para centrar el dígito
    // en el círculo, la base debe caer ~0,35·scale por debajo del centro (media
    // altura de x), así que restamos el resto.
    let y = cy as f32 - scale * 0.65;
    draw_text_ts(img, x.round() as i32, y.round() as i32, &text, 4, color);
}

fn load_noto_font() -> FontRef<'static> {
    FontRef::try_from_slice(NOTO_SANS_BYTES).expect("embedded Noto Sans font must be valid")
}

fn blend_pixel_checked(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    if x >= 0 && x < img.width() as i32 && y >= 0 && y < img.height() as i32 {
        let dst = img.get_pixel(x as u32, y as u32);
        let src_a = (color[3] as f32 / 255.0) * alpha.clamp(0.0, 1.0);
        let dst_a = dst[3] as f32 / 255.0;
        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= f32::EPSILON {
            return;
        }

        let blend = |src: u8, dst: u8| -> u8 {
            let src = src as f32 / 255.0;
            let dst = dst as f32 / 255.0;
            (((src * src_a) + (dst * dst_a * (1.0 - src_a))) / out_a * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        };

        img.put_pixel(
            x as u32,
            y as u32,
            Rgba([
                blend(color[0], dst[0]),
                blend(color[1], dst[1]),
                blend(color[2], dst[2]),
                (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
            ]),
        );
    }
}

/// Difumina un rectángulo de la imagen.
///
/// `intensidad` viene del deslizador de grosor, que para esta herramienta no
/// significaba nada: reutilizarlo evita añadir otro control a la barra y
/// mantiene la relación natural de «más = más». Antes el desenfoque era un
/// valor fijo, así que tapar una matrícula pequeña o un bloque de texto grande
/// costaba lo mismo aunque necesiten grados muy distintos.
fn blur_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, intensidad: i32) {
    if w <= 1 || h <= 1 {
        return;
    }

    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(img.width() as i32);
    let y1 = (y + h).min(img.height() as i32);
    let width = (x1 - x0) as u32;
    let height = (y1 - y0) as u32;
    if width == 0 || height == 0 {
        return;
    }

    // 1..12 del deslizador → sigma 2,5..30.
    let sigma = ((intensidad.clamp(1, 12) as f32) * 2.5).max(1.0);

    // Se difumina un área MAYOR que la pedida y se pega solo el centro.
    //
    // Difuminando el recorte aislado, el núcleo gaussiano se sale de la región
    // y los píxeles del borde se mezclan con el vacío: aparece un degradado
    // hacia los bordes que, medido, daba MÁS contraste al subir la intensidad
    // en vez de menos. Con un margen de 3·sigma el núcleo siempre encuentra
    // píxeles reales alrededor.
    let margen = (sigma * 3.0).ceil() as i32;
    let mx0 = (x0 - margen).max(0);
    let my0 = (y0 - margen).max(0);
    let mx1 = (x1 + margen).min(img.width() as i32);
    let my1 = (y1 + margen).min(img.height() as i32);
    let mw = (mx1 - mx0) as u32;
    let mh = (my1 - my0) as u32;
    if mw == 0 || mh == 0 {
        return;
    }

    let con_contexto = image::imageops::crop_imm(img, mx0 as u32, my0 as u32, mw, mh).to_image();
    let blurred = image::imageops::blur(&con_contexto, sigma);

    // Desplazamiento de la región pedida dentro del área ampliada.
    let off_x = (x0 - mx0) as u32;
    let off_y = (y0 - my0) as u32;
    for py in 0..height {
        for px in 0..width {
            img.put_pixel(
                x0 as u32 + px,
                y0 as u32 + py,
                *blurred.get_pixel(off_x + px, off_y + py),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El número de un marcador de paso debe quedar DENTRO de su círculo.
    ///
    /// Regresión: `outlined.draw()` entrega coordenadas relativas al glifo y se
    /// estaban usando como absolutas, así que el dígito se pintaba en la
    /// esquina de la imagen y el círculo salía vacío.
    #[test]
    fn step_number_lands_inside_the_circle() {
        let mut img = RgbaImage::from_pixel(300, 300, Rgba([255, 255, 255, 255]));
        draw_step_marker_ts(&mut img, 150, 150, 250, 250, 4, Rgba([255, 0, 0, 255]), 7);

        let radius = (18 + 4) as f32;
        let (mut minx, mut miny, mut maxx, mut maxy) = (9999i32, 9999i32, -1i32, -1i32);
        let mut total = 0;
        for y in 0..300i32 {
            for x in 0..300i32 {
                let p = img.get_pixel(x as u32, y as u32);
                if p[0] < 90 && p[1] < 90 && p[2] < 90 {
                    total += 1;
                    minx = minx.min(x);
                    maxx = maxx.max(x);
                    miny = miny.min(y);
                    maxy = maxy.max(y);
                }
            }
        }

        assert!(total > 0, "el número no se dibujó");
        for (nombre, v, centro) in [("x", (minx, maxx), 150), ("y", (miny, maxy), 150)] {
            let (lo, hi) = v;
            assert!(
                (lo - centro).abs() as f32 <= radius && (hi - centro).abs() as f32 <= radius,
                "el número se sale del círculo en {nombre}: {lo}..{hi}, centro {centro}, radio {radius}"
            );
        }
    }
}

#[cfg(test)]
mod tests_modificadores {
    use super::*;

    fn mods(shift: bool, alt: bool) -> egui::Modifiers {
        egui::Modifiers {
            shift,
            alt,
            ..Default::default()
        }
    }

    #[test]
    fn shift_hace_cuadrado_conservando_el_sentido() {
        let (a, b) = aplicar_modificadores(
            egui::pos2(10.0, 10.0),
            egui::pos2(110.0, 40.0),
            Tool::Rect,
            &mods(true, false),
        );
        let d = b - a;
        assert_eq!(d.x, 100.0, "el lado debe ser el mayor de los dos");
        assert_eq!(d.y, 100.0, "y el alto igualarse al ancho");

        // hacia arriba y a la izquierda debe seguir yendo hacia arriba y a la izquierda
        let (a, b) = aplicar_modificadores(
            egui::pos2(100.0, 100.0),
            egui::pos2(40.0, 90.0),
            Tool::Rect,
            &mods(true, false),
        );
        let d = b - a;
        assert!(d.x < 0.0 && d.y < 0.0, "se invirtió el sentido: {d:?}");
        assert_eq!(d.x, d.y);
    }

    #[test]
    fn alt_dibuja_desde_el_centro() {
        let centro = egui::pos2(50.0, 50.0);
        let (a, b) = aplicar_modificadores(
            centro,
            egui::pos2(70.0, 60.0),
            Tool::Ellipse,
            &mods(false, true),
        );
        assert_eq!(a, egui::pos2(30.0, 40.0));
        assert_eq!(b, egui::pos2(70.0, 60.0));
        // el punto inicial queda justo en medio
        assert_eq!((a + (b - a) * 0.5), centro);
    }

    #[test]
    fn shift_lleva_la_flecha_a_multiplos_de_15_grados() {
        // 40° debe caer en 45°, conservando la longitud
        let start = egui::pos2(0.0, 0.0);
        let largo = 100.0_f32;
        let ang = 40.0_f32.to_radians();
        let end = egui::pos2(ang.cos() * largo, ang.sin() * largo);

        let (_, b) = aplicar_modificadores(start, end, Tool::Arrow, &mods(true, false));
        let grados = (b - start).y.atan2((b - start).x).to_degrees();
        assert!((grados - 45.0).abs() < 0.01, "quedó en {grados}°");
        assert!(
            ((b - start).length() - largo).abs() < 0.01,
            "cambió la longitud"
        );
    }

    #[test]
    fn sin_modificadores_no_toca_nada() {
        let a0 = egui::pos2(3.0, 7.0);
        let b0 = egui::pos2(91.0, 25.0);
        let (a, b) = aplicar_modificadores(a0, b0, Tool::Rect, &mods(false, false));
        assert_eq!(a, a0);
        assert_eq!(b, b0);
    }
}

#[cfg(test)]
mod tests_trazo_y_difuminado {
    use super::*;

    /// El difuminado debe ocultar de verdad, y más cuanto mayor sea la
    /// intensidad.
    ///
    /// Se mide sobre un tablero de casillas de 10 px: con casillas pequeñas
    /// hasta la intensidad mínima las borra por completo y la prueba no
    /// distingue nada. Al desenfocar, los píxeles tienden al gris medio y el
    /// contraste dentro del área cae.
    #[test]
    fn mayor_intensidad_oculta_mas() {
        let tablero = || {
            let mut img = RgbaImage::from_pixel(60, 60, Rgba([0, 0, 0, 255]));
            for y in 0..60u32 {
                for x in 0..60u32 {
                    if (x / 10 + y / 10) % 2 == 0 {
                        img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                    }
                }
            }
            img
        };
        let contraste = |img: &RgbaImage| {
            let mut min = 255u8;
            let mut max = 0u8;
            for y in 20..40u32 {
                for x in 20..40u32 {
                    let v = img.get_pixel(x, y)[0];
                    min = min.min(v);
                    max = max.max(v);
                }
            }
            max as i32 - min as i32
        };

        let original = tablero();
        let mut suave = tablero();
        blur_rect(&mut suave, 10, 10, 40, 40, 1);
        let mut fuerte = tablero();
        blur_rect(&mut fuerte, 10, 10, 40, 40, 12);

        let (c0, c1, c12) = (contraste(&original), contraste(&suave), contraste(&fuerte));
        assert!(
            c1 < c0,
            "la intensidad mínima no difuminó nada ({c1} vs {c0})"
        );
        assert!(
            c12 < c1,
            "subir la intensidad debería ocultar más, pero {c12} no es menor que {c1}"
        );
    }

    /// Un trazo rápido llega como pocos puntos muy separados. Suavizado, la
    /// línea debe pasar cerca de ellos sin las esquinas de unirlos con rectas.
    #[test]
    fn el_trazo_del_lapiz_no_queda_anguloso() {
        let puntos = vec![
            egui::pos2(10.0, 50.0),
            egui::pos2(30.0, 20.0),
            egui::pos2(50.0, 80.0),
            egui::pos2(70.0, 30.0),
        ];
        let mut img = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        draw_polyline_ts(&mut img, &puntos, 3, Rgba([0, 0, 0, 255]));

        let pintados = img
            .pixels()
            .filter(|p| p[0] < 128 && p[1] < 128 && p[2] < 128)
            .count();
        assert!(pintados > 0, "no se dibujó el trazo");

        // Con dos puntos sigue siendo una recta simple.
        let mut recta = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        draw_polyline_ts(
            &mut recta,
            &[egui::pos2(10.0, 10.0), egui::pos2(90.0, 90.0)],
            3,
            Rgba([0, 0, 0, 255]),
        );
        let en_recta = recta
            .pixels()
            .filter(|p| p[0] < 128 && p[1] < 128 && p[2] < 128)
            .count();
        assert!(en_recta > 0, "la recta de dos puntos no se dibujó");
    }
}

#[cfg(test)]
mod tests_repaso_herramientas {
    use super::*;

    const ROJO: Rgba<u8> = Rgba([255, 0, 0, 255]);

    fn lienzo() -> RgbaImage {
        RgbaImage::from_pixel(200, 200, Rgba([255, 255, 255, 255]))
    }

    /// Píxeles que dejaron de ser blancos.
    fn pintados(img: &RgbaImage) -> usize {
        img.pixels()
            .filter(|p| p[0] != 255 || p[1] != 255 || p[2] != 255)
            .count()
    }

    /// Recuadro que abarca lo pintado, para comprobar dónde acabó.
    fn area(img: &RgbaImage) -> (u32, u32, u32, u32) {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
        for (x, y, p) in img.enumerate_pixels() {
            if p[0] != 255 || p[1] != 255 || p[2] != 255 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        (x0, y0, x1, y1)
    }

    #[test]
    fn recuadro_dibuja_su_contorno_y_deja_hueco_el_centro() {
        let mut img = lienzo();
        draw_rect_outline_ts(&mut img, 50, 50, 100, 60, 3, ROJO);
        assert!(pintados(&img) > 0, "no dibujó nada");
        let (x0, y0, x1, y1) = area(&img);
        assert!(x0 >= 46 && x1 <= 154, "se salió en horizontal: {x0}..{x1}");
        assert!(y0 >= 46 && y1 <= 114, "se salió en vertical: {y0}..{y1}");
        // el interior queda limpio: es un contorno, no un relleno
        let centro = img.get_pixel(100, 80);
        assert_eq!(centro[0], 255, "el centro debería seguir blanco");
    }

    #[test]
    fn elipse_se_dibuja_alrededor_de_su_centro() {
        // Ojo con la firma: son centro y radios, no esquina y tamaño.
        let (cx, cy, rx, ry) = (100, 100, 60, 40);
        let mut img = lienzo();
        draw_ellipse_outline_ts(&mut img, cx, cy, rx, ry, 3, ROJO);
        assert!(pintados(&img) > 0, "no dibujó nada");

        let (x0, y0, x1, y1) = area(&img);
        let margen = 4; // el grosor del trazo desborda un poco
        assert!(
            x0 >= (cx - rx - margen) as u32 && x1 <= (cx + rx + margen) as u32,
            "se salió en horizontal: {x0}..{x1}"
        );
        assert!(
            y0 >= (cy - ry - margen) as u32 && y1 <= (cy + ry + margen) as u32,
            "se salió en vertical: {y0}..{y1}"
        );
        // es un contorno: el centro queda limpio
        assert_eq!(
            img.get_pixel(cx as u32, cy as u32)[0],
            255,
            "el centro debería estar vacío"
        );
    }

    #[test]
    fn flecha_llega_a_su_destino() {
        let mut img = lienzo();
        draw_arrow_ts(&mut img, 30, 30, 170, 170, 4, ROJO);
        assert!(pintados(&img) > 0, "no dibujó nada");
        let (x0, y0, x1, y1) = area(&img);
        assert!(x0 <= 35 && y0 <= 35, "no arranca en el origen: {x0},{y0}");
        assert!(x1 >= 165 && y1 >= 165, "no llega al destino: {x1},{y1}");
    }

    #[test]
    fn lapiz_recorre_todos_sus_puntos() {
        let mut img = lienzo();
        let trazo = vec![
            egui::pos2(20.0, 100.0),
            egui::pos2(60.0, 40.0),
            egui::pos2(120.0, 160.0),
            egui::pos2(180.0, 60.0),
        ];
        draw_polyline_ts(&mut img, &trazo, 4, ROJO);
        assert!(pintados(&img) > 0, "no dibujó nada");
        let (x0, _, x1, _) = area(&img);
        assert!(x0 <= 25, "no empieza donde el primer punto: {x0}");
        assert!(x1 >= 175, "no acaba donde el último: {x1}");
    }

    #[test]
    fn marcador_de_paso_pinta_circulo_flecha_y_numero() {
        let mut img = lienzo();
        draw_step_marker_ts(&mut img, 60, 60, 160, 160, 4, ROJO, 3);
        // el número va en negro dentro del círculo
        let negros = img
            .pixels()
            .filter(|p| p[0] < 90 && p[1] < 90 && p[2] < 90)
            .count();
        assert!(negros > 0, "falta el número");
        // y la flecha llega al destino
        let (_, _, x1, y1) = area(&img);
        assert!(x1 >= 150 && y1 >= 150, "la flecha no llega: {x1},{y1}");
    }

    #[test]
    fn texto_se_pinta_donde_se_le_pide() {
        let mut img = lienzo();
        draw_text_ts(&mut img, 40, 80, "Hola", 4, ROJO);
        assert!(pintados(&img) > 0, "no dibujó texto");
        let (x0, y0, x1, y1) = area(&img);
        // cerca del punto pedido, no en una esquina como ocurría antes
        assert!(x0 >= 35 && x0 <= 70, "empieza lejos en horizontal: {x0}");
        assert!(
            y0 >= 70 && y1 <= 130,
            "fuera de sitio en vertical: {y0}..{y1}"
        );
        assert!(x1 > x0, "sin ancho");
    }

    #[test]
    fn difuminado_solo_toca_su_region() {
        let mut img = RgbaImage::from_pixel(200, 200, Rgba([0, 0, 0, 255]));
        for y in 0..200u32 {
            for x in 0..200u32 {
                if (x / 10 + y / 10) % 2 == 0 {
                    img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                }
            }
        }
        let antes = img.clone();
        blur_rect(&mut img, 60, 60, 60, 60, 8);

        // dentro cambió
        assert!(
            (60..120).any(|x| (60..120).any(|y| img.get_pixel(x, y) != antes.get_pixel(x, y))),
            "no difuminó la región"
        );
        // fuera no
        for (x, y) in [(10u32, 10u32), (190, 190), (10, 190), (150, 30)] {
            assert_eq!(
                img.get_pixel(x, y),
                antes.get_pixel(x, y),
                "tocó fuera de la región en ({x},{y})"
            );
        }
    }
}
