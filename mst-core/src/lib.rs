//! MST Core - Wayland capture module

mod selector;
pub use selector::select_region;

use anyhow::{Context, Result};
use image::{ImageBuffer, ImageEncoder, Rgba};

type RgbaPixel = Rgba<u8>;
type PixelVec = Vec<u8>;
pub type Canvas = ImageBuffer<RgbaPixel, PixelVec>;

#[derive(Debug, Clone)]
pub struct OutputInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: i32,
    pub description: Option<String>,
}

/// Capture all active outputs and return a single composited image.
/// Uses `zwlr_screencopy_manager_v1` via grim-rs.
///
/// Each output is captured on its own and pasted into the canvas by its logical
/// position, instead of letting grim-rs composite with `capture_all`: that path
/// (`composite_region` → `capture_output_raw`) hands back the raw buffer without
/// applying the output transform, so a rotated monitor came out sideways inside a
/// correctly sized slot. `capture_output` does apply it (grim-rs 0.2).
pub fn capture_fullscreen() -> Result<Canvas> {
    println!("[mst-core] Capturing fullscreen via grim-rs...");

    let outputs = list_outputs()?;
    if outputs.is_empty() {
        anyhow::bail!("No Wayland outputs found");
    }

    // The logical layout: where each monitor sits, rotation already accounted for.
    let min_x = outputs.iter().map(|o| o.x).min().unwrap_or(0);
    let min_y = outputs.iter().map(|o| o.y).min().unwrap_or(0);
    let max_x = outputs.iter().map(|o| o.x + o.width).max().unwrap_or(0);
    let max_y = outputs.iter().map(|o| o.y + o.height).max().unwrap_or(0);
    let (width, height) = ((max_x - min_x) as u32, (max_y - min_y) as u32);
    if width == 0 || height == 0 {
        anyhow::bail!("Outputs report an empty layout ({}x{})", width, height);
    }

    let mut canvas: Canvas = ImageBuffer::new(width, height);
    for output in &outputs {
        let piece = capture_output(&output.name)?;
        let (at_x, at_y) = ((output.x - min_x) as i64, (output.y - min_y) as i64);
        image::imageops::replace(&mut canvas, &piece, at_x, at_y);
        println!(
            "[mst-core]   {} {}x{} at {},{}",
            output.name,
            piece.width(),
            piece.height(),
            at_x,
            at_y
        );
    }

    println!("[mst-core] Captured {}x{}", width, height);
    Ok(canvas)
}

/// List connected Wayland outputs.
pub fn list_outputs() -> Result<Vec<OutputInfo>> {
    let mut grim = grim_rs::Grim::new().context("Failed to connect to Wayland")?;
    let outputs = grim.get_outputs().context("Failed to list outputs")?;
    Ok(outputs
        .into_iter()
        .map(|output| {
            let geometry = output.geometry();
            OutputInfo {
                name: output.name().to_owned(),
                x: geometry.x(),
                y: geometry.y(),
                width: geometry.width(),
                height: geometry.height(),
                scale: output.scale(),
                description: output.description().map(ToOwned::to_owned),
            }
        })
        .collect())
}

/// Capture a specific output by name.
pub fn capture_output(output_name: &str) -> Result<Canvas> {
    println!("[mst-core] Capturing output {} via grim-rs...", output_name);

    let mut grim = grim_rs::Grim::new().context("Failed to connect to Wayland for capture")?;
    let result = grim
        .capture_output(output_name)
        .with_context(|| format!("Failed to capture output {}", output_name))?;

    let width = result.width();
    let height = result.height();
    let raw = result.into_data();
    let img = ImageBuffer::from_raw(width, height, raw)
        .context("Captured output dimensions do not match raw buffer length")?;

    println!("[mst-core] Output captured {}x{}", width, height);
    Ok(img)
}

/// Capture the first output reported by Wayland.
pub fn capture_default_output() -> Result<Canvas> {
    let output = list_outputs()?
        .into_iter()
        .next()
        .context("No Wayland outputs found")?;
    capture_output(&output.name)
}

/// Try to detect the output where the user is currently working,
/// using compositor-specific IPC. Returns None if no supported IPC is available.
pub fn detect_active_output() -> Option<String> {
    if let Some(name) = try_umbriel() {
        return Some(name);
    }
    if let Some(name) = try_mango() {
        return Some(name);
    }
    if let Some(name) = try_niri() {
        return Some(name);
    }
    if let Some(name) = try_hyprland() {
        return Some(name);
    }
    if let Some(name) = try_sway() {
        return Some(name);
    }
    None
}

fn try_umbriel() -> Option<String> {
    // Only ask Umbriel when this process is actually in an Umbriel session;
    // a nested niri session can inherit NIRI_SOCKET and would otherwise win.
    if std::env::var_os("UMBRIEL_SOCKET").is_none() {
        return None;
    }

    let output = std::process::Command::new("umbriel")
        .args(["outputs", "--json"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    focused_output_from_umbriel(&json)
}

fn focused_output_from_umbriel(json: &serde_json::Value) -> Option<String> {
    json.as_array()?
        .iter()
        .find(|output| output.get("focused").and_then(serde_json::Value::as_bool) == Some(true))
        .and_then(|output| output.get("name"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn try_niri() -> Option<String> {
    let output = std::process::Command::new("niri")
        .args(["msg", "--json", "focused-output"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    extract_json_string(&stdout, "name")
}

fn try_hyprland() -> Option<String> {
    let output = std::process::Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    extract_focused_monitor_name(&stdout)
}

fn try_sway() -> Option<String> {
    let output = std::process::Command::new("swaymsg")
        .args(["-t", "get_outputs"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    extract_focused_monitor_name(&stdout)
}

fn try_mango() -> Option<String> {
    let output = std::process::Command::new("mmsg")
        .args(["-g", "-o"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    extract_mango_focused_output(&stdout)
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":\"", key);
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn extract_focused_monitor_name(json: &str) -> Option<String> {
    for chunk in json.split('}') {
        if chunk.contains("\"focused\":true") {
            if let Some(name) = extract_json_string(chunk, "name") {
                return Some(name);
            }
        }
    }
    None
}

/// Geometry of the active (focused) window in absolute screen coordinates.
#[derive(Debug, Clone, Copy)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Capture the focused window through niri's own `screenshot-window` action.
///
/// niri does not report where a tiled window sits on screen
/// (`tile_pos_in_workspace_view` comes back null), so the region-based path used
/// for the other compositors cannot work there. niri renders the window itself,
/// which is also exact for windows scrolled partly off-screen or covered by
/// others. The action only delivers to the clipboard, so the image is read back
/// from it. Returns `Ok(None)` when niri is not running.
pub fn capture_niri_focused_window() -> Result<Option<Canvas>> {
    // An Umbriel session can inherit NIRI_SOCKET when it is nested; prefer the
    // geometry-based Umbriel path in that case.
    if std::env::var_os("UMBRIEL_SOCKET").is_some() {
        return Ok(None);
    }
    if std::env::var_os("NIRI_SOCKET").is_none() {
        return Ok(None);
    }

    let before = read_clipboard_png();
    let status = std::process::Command::new("niri")
        .args([
            "msg",
            "action",
            "screenshot-window",
            "--write-to-disk",
            "false",
        ])
        .status()
        .context("could not run `niri msg action screenshot-window`")?;
    if !status.success() {
        anyhow::bail!("niri screenshot-window failed");
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut latest = None;
    while std::time::Instant::now() < deadline {
        latest = read_clipboard_png();
        if latest.is_some() && latest != before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // An unchanged clipboard after the deadline means the window looks exactly
    // like the previous screenshot, so that image is still the right one.
    let png = latest.context("niri did not put the window screenshot on the clipboard")?;
    let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .context("could not decode niri's window screenshot")?
        .to_rgba8();
    Ok(Some(img))
}

fn read_clipboard_png() -> Option<Vec<u8>> {
    use std::io::Read;
    use wl_clipboard_rs::paste::{ClipboardType, MimeType, Seat, get_contents};

    let (mut pipe, _) = get_contents(
        ClipboardType::Regular,
        Seat::Unspecified,
        MimeType::Specific("image/png"),
    )
    .ok()?;
    let mut buf = Vec::new();
    pipe.read_to_end(&mut buf).ok()?;
    (!buf.is_empty()).then_some(buf)
}

/// Try to detect the focused window's bounding box via compositor IPC.
pub fn detect_active_window(output_name: Option<&str>) -> Option<WindowGeometry> {
    let detected_output = output_name
        .map(ToOwned::to_owned)
        .or_else(detect_active_output);
    if let Some(g) = try_umbriel_window(output_name) {
        return Some(g);
    }
    if let Some(g) = try_mango_window(detected_output.as_deref()) {
        return Some(g);
    }
    if let Some(g) = try_hyprland_window() {
        return Some(g);
    }
    if let Some(g) = try_sway_window() {
        return Some(g);
    }
    None
}

fn try_hyprland_window() -> Option<WindowGeometry> {
    let output = std::process::Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let at = extract_json_pair(&stdout, "at")?;
    let size = extract_json_pair(&stdout, "size")?;
    Some(WindowGeometry {
        x: at.0,
        y: at.1,
        width: size.0.max(0) as u32,
        height: size.1.max(0) as u32,
    })
}

fn try_umbriel_window(output_name: Option<&str>) -> Option<WindowGeometry> {
    if std::env::var_os("UMBRIEL_SOCKET").is_none() {
        return None;
    }

    let output = std::process::Command::new("umbriel")
        .args(["windows", "--json"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    focused_window_from_umbriel(&json, output_name)
}

fn focused_window_from_umbriel(
    json: &serde_json::Value,
    output_name: Option<&str>,
) -> Option<WindowGeometry> {
    let window = json.as_array()?.iter().find(|window| {
        window.get("active").and_then(serde_json::Value::as_bool) == Some(true)
            && output_name.is_none_or(|name| {
                window.get("output").and_then(serde_json::Value::as_str) == Some(name)
            })
    })?;

    let number = |key: &str| window.get(key).and_then(serde_json::Value::as_f64);
    let (x, y, width, height) = (number("x")?, number("y")?, number("w")?, number("h")?);

    (width > 0.0 && height > 0.0).then(|| WindowGeometry {
        x: x.round() as i32,
        y: y.round() as i32,
        width: width.round() as u32,
        height: height.round() as u32,
    })
}

fn try_sway_window() -> Option<WindowGeometry> {
    let output = std::process::Command::new("swaymsg")
        .args(["-t", "get_tree"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let chunk = stdout.split('}').find(|c| c.contains("\"focused\":true"))?;
    let rect = extract_json_object(chunk, "rect")?;
    let x: i32 = extract_json_int(&rect, "x")?;
    let y: i32 = extract_json_int(&rect, "y")?;
    let w: i32 = extract_json_int(&rect, "width")?;
    let h: i32 = extract_json_int(&rect, "height")?;
    Some(WindowGeometry {
        x,
        y,
        width: w.max(0) as u32,
        height: h.max(0) as u32,
    })
}

fn try_mango_window(output_name: Option<&str>) -> Option<WindowGeometry> {
    let mut command = std::process::Command::new("mmsg");
    if let Some(output_name) = output_name {
        command.args(["-o", output_name]);
    }
    let output = command.args(["-g", "-x"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let values = extract_trailing_ints(&stdout, 4)?;
    if values.len() < 4 {
        return None;
    }
    Some(WindowGeometry {
        x: values[0],
        y: values[1],
        width: values[2].max(0) as u32,
        height: values[3].max(0) as u32,
    })
}

fn extract_json_pair(json: &str, key: &str) -> Option<(i32, i32)> {
    let needle = format!("\"{}\":[", key);
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find(']')?;
    let parts: Vec<&str> = rest[..end].split(',').collect();
    if parts.len() < 2 {
        return None;
    }
    let a = parts[0].trim().parse::<f64>().ok()? as i32;
    let b = parts[1].trim().parse::<f64>().ok()? as i32;
    Some((a, b))
}

fn extract_json_object(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":{{", key);
    let start = json.find(&needle)? + needle.len() - 1;
    let rest = &json[start..];
    let mut depth = 0;
    for (idx, ch) in rest.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(rest[..=idx].to_owned());
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_json_int(json: &str, key: &str) -> Option<i32> {
    let needle = format!("\"{}\":", key);
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start();
    let end = rest
        .find(|c: char| c == ',' || c == '}' || c == ']')
        .unwrap_or(rest.len());
    rest[..end].trim().parse::<f64>().ok().map(|v| v as i32)
}

fn extract_mango_focused_output(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "selmon" && parts[2] == "1" {
            return Some(parts[0].to_owned());
        }
    }

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(first) = trimmed.split_whitespace().next() {
            return Some(first.to_owned());
        }
    }

    None
}

fn extract_trailing_ints(text: &str, count: usize) -> Option<Vec<i32>> {
    for line in text.lines() {
        let values: Vec<i32> = line
            .split_whitespace()
            .filter_map(|part| part.parse::<i32>().ok())
            .collect();
        if values.len() >= count {
            return Some(values[values.len() - count..].to_vec());
        }
    }

    let values: Vec<i32> = text
        .split_whitespace()
        .filter_map(|part| part.parse::<i32>().ok())
        .collect();
    (values.len() >= count).then(|| values[values.len() - count..].to_vec())
}

/// Decide what to capture for an interactive selection (-r / -w):
/// 1) explicit --output: capture that output;
/// 2) auto-detect via compositor IPC: capture that output;
/// 3) fallback: composite of all outputs (selector covers the whole virtual desktop).
pub fn capture_for_selection(output_name: Option<&str>) -> Result<Canvas> {
    if let Some(name) = output_name {
        return capture_output(name);
    }
    if let Some(detected) = detect_active_output() {
        println!("[mst-core] Active output detected via IPC: {}", detected);
        return capture_output(&detected);
    }
    println!("[mst-core] No IPC support detected, falling back to composite of all outputs");
    capture_fullscreen()
}

/// Save image to disk
pub fn save_image(img: &Canvas, path: &std::path::Path) -> Result<()> {
    img.save(path)
        .with_context(|| format!("Failed to save image to {:?}", path))?;
    println!("[mst-core] Image saved to {:?}", path);
    Ok(())
}

/// Load image from disk
pub fn load_image(path: &std::path::Path) -> Result<Canvas> {
    let img = image::open(path)
        .context("Failed to open image")?
        .to_rgba8();
    Ok(img)
}

/// Capture a specific region of the screen.
/// Uses grim-rs `capture_region` internally.
pub fn capture_region(x: u32, y: u32, width: u32, height: u32) -> Result<Canvas> {
    println!(
        "[mst-core] Capturing region {}x{}+{}+{} via grim-rs...",
        width, height, x, y
    );

    let mut grim = grim_rs::Grim::new().context("Failed to connect to Wayland for capture")?;
    // grim-rs 0.2 renombró `Box` a `Region` (misma firma).
    let region = grim_rs::Region::new(x as i32, y as i32, width as i32, height as i32);
    let result = grim
        .capture_region(region)
        .context("Failed to capture region")?;

    let w = result.width();
    let h = result.height();
    let raw = result.into_data();

    let img = ImageBuffer::from_raw(w, h, raw)
        .context("Captured region dimensions do not match raw buffer length")?;

    println!("[mst-core] Region captured {}x{}", w, h);
    Ok(img)
}

/// Crop an already captured image.
pub fn crop_image(img: &Canvas, x: u32, y: u32, width: u32, height: u32) -> Result<Canvas> {
    if width == 0 || height == 0 {
        anyhow::bail!("Selected region is empty");
    }

    let x = x.min(img.width());
    let y = y.min(img.height());
    let width = width.min(img.width().saturating_sub(x));
    let height = height.min(img.height().saturating_sub(y));

    if width == 0 || height == 0 {
        anyhow::bail!("Selected region is outside the captured image");
    }

    Ok(image::imageops::crop_imm(img, x, y, width, height).to_image())
}

/// Encode image to PNG bytes.
pub fn encode_png(img: &Canvas) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    image::codecs::png::PngEncoder::new(&mut buf)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .context("PNG encoding failed")?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umbriel_focused_output_is_read_from_the_snapshot() {
        let json = serde_json::json!([
            {"name": "DP-1", "focused": false},
            {"name": "DP-3", "focused": true}
        ]);

        assert_eq!(focused_output_from_umbriel(&json).as_deref(), Some("DP-3"));
    }

    #[test]
    fn umbriel_focused_window_uses_the_active_flag_and_geometry() {
        let json = serde_json::json!([
            {"id": "a", "active": false, "output": "DP-1", "x": 0, "y": 0, "w": 10, "h": 10},
            {"id": "b", "active": true, "output": "DP-3", "x": 1924, "y": 10, "w": 1902, "h": 2136}
        ]);

        let geometry = focused_window_from_umbriel(&json, None).expect("active window");
        assert_eq!(
            (geometry.x, geometry.y, geometry.width, geometry.height),
            (1924, 10, 1902, 2136)
        );
        assert_eq!(
            focused_window_from_umbriel(&json, Some("DP-3")).map(|g| (g.x, g.y, g.width, g.height)),
            Some((1924, 10, 1902, 2136))
        );
        assert!(focused_window_from_umbriel(&json, Some("DP-1")).is_none());
    }

    #[test]
    fn umbriel_does_not_report_a_zero_sized_window() {
        let json = serde_json::json!([
            {"active": true, "output": "DP-1", "x": 0, "y": 0, "w": 0, "h": 10}
        ]);

        assert!(focused_window_from_umbriel(&json, None).is_none());
    }
}
