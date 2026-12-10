use clap::Parser;
use mst_core::{
    capture_for_selection, capture_fullscreen, capture_region, crop_image, detect_active_window,
    encode_png, list_outputs, save_image, select_region,
};
use mst_editor::launch_editor;
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Multiscreen Screenshot Tool for Wayland", long_about = None)]
struct Cli {
    /// Select a region on a frozen screenshot
    #[arg(short, long, conflicts_with_all = ["window", "fullscreen"])]
    region: bool,

    /// Capture a window-sized region by selecting its bounds
    #[arg(short, long, conflicts_with_all = ["region", "fullscreen"])]
    window: bool,

    /// With -w: try to auto-detect the focused window via compositor IPC
    /// (niri, Umbriel, Hyprland or Sway). Falls back to manual selection if no
    /// IPC is available.
    #[arg(long, requires = "window")]
    auto: bool,

    /// Capture all active monitors simultaneously
    #[arg(short, long, conflicts_with_all = ["region", "window"])]
    fullscreen: bool,

    /// Skip the editor GUI and process raw capture directly
    #[arg(long)]
    no_editor: bool,

    /// Copy result to Wayland clipboard
    #[arg(short, long)]
    clipboard: bool,

    /// Save result to specified path
    #[arg(short, long, value_name = "PATH")]
    save: Option<PathBuf>,

    /// Delay in seconds before capture
    #[arg(short, long, value_name = "SECONDS")]
    delay: Option<u64>,

    /// Limit region/window selection to one Wayland output name
    #[arg(long, value_name = "OUTPUT")]
    output: Option<String>,

    /// Print available Wayland outputs and exit
    #[arg(long)]
    list_outputs: bool,

    /// Internal helper used to keep Wayland clipboard data alive
    #[arg(long, hide = true)]
    serve_clipboard: bool,
}

/// Tamaño del monitor donde debe encajar la ventana.
///
/// El editor pedía pantalla completa y punto; en niri eso dejaba una ventana
/// de 1920x1080 sobre un monitor de 1360x768. Con la medida real encaja aunque
/// el compositor ignore la petición.
///
/// Con varios monitores se usa el que tiene el FOCO: es donde el compositor
/// abrirá el editor y, al seleccionar la región con el ratón, donde se hizo la
/// captura. Antes se tomaba el de mayor área, y con un monitor horizontal y otro
/// vertical de la misma resolución (1920x1080 y 1080x1920) el empate lo ganaba
/// siempre el horizontal: el editor salía apaisado sobre la pantalla vertical.
/// `list_outputs` da el tamaño lógico con la rotación ya aplicada.
fn screen_size() -> Option<(u32, u32)> {
    let outputs = mst_core::list_outputs().ok()?;
    let validos = || outputs.iter().filter(|o| o.width > 0 && o.height > 0);

    if let Some(activo) = mst_core::detect_active_output() {
        if let Some(o) = validos().find(|o| o.name == activo) {
            return Some((o.width as u32, o.height as u32));
        }
    }

    // Sin IPC del compositor: el mayor, que es el peor caso que debe caber y
    // con un solo monitor es exacto.
    validos()
        .map(|o| (o.width as u32, o.height as u32))
        .max_by_key(|(w, h)| (*w as u64) * (*h as u64))
}

fn main() {
    let cli = Cli::parse();

    if cli.serve_clipboard {
        if let Err(e) = serve_clipboard_stdin() {
            eprintln!("[MST] Clipboard helper error: {}", e);
            std::process::exit(1);
        }
        return;
    }

    if let Some(delay) = cli.delay {
        println!("[MST] Waiting {} seconds...", delay);
        std::thread::sleep(std::time::Duration::from_secs(delay));
    }

    if cli.list_outputs {
        match list_outputs() {
            Ok(outputs) => {
                for output in outputs {
                    let description = output.description.unwrap_or_default();
                    println!(
                        "{}: {}x{}+{}+{} scale={} {}",
                        output.name,
                        output.width,
                        output.height,
                        output.x,
                        output.y,
                        output.scale,
                        description
                    );
                }
            }
            Err(e) => {
                eprintln!("[MST] Could not list outputs: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    // Acquire lock to prevent multiple GUI instances competing for Wayland layer-shell/compositor overlays
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let lock_path = runtime_dir.join("mst.lock");
    let lock_file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path);

    let mut _lock = lock_file.ok().map(fd_lock::RwLock::new);
    let mut _guard = None;
    if let Some(ref mut lock) = _lock {
        match lock.try_write() {
            Ok(g) => {
                _guard = Some(g);
            }
            Err(_) => {
                eprintln!(
                    "[MST] Another instance of the MST editor/selector is already running. Exiting to prevent compositor issues."
                );
                std::process::exit(0);
            }
        }
    }

    let capture_result = if cli.region {
        println!("[MST] Mode: Region capture");
        capture_selected_area(cli.output.as_deref())
    } else if cli.window {
        println!("[MST] Mode: Window capture");
        // On niri the compositor captures the focused window itself; the other
        // compositors report its geometry and the region is captured instead.
        let niri_window = if cli.auto {
            mst_core::capture_niri_focused_window().unwrap_or_else(|e| {
                eprintln!(
                    "[MST] niri window capture failed ({}) — trying other methods",
                    e
                );
                None
            })
        } else {
            None
        };
        if let Some(img) = niri_window {
            println!("[MST] Focused window captured via niri");
            Ok(img)
        } else if cli.auto {
            match detect_active_window(cli.output.as_deref()) {
                Some(g) if g.width > 0 && g.height > 0 => {
                    println!(
                        "[MST] Active window detected: {}x{}+{}+{}",
                        g.width, g.height, g.x, g.y
                    );
                    capture_region(g.x.max(0) as u32, g.y.max(0) as u32, g.width, g.height)
                }
                _ => {
                    eprintln!(
                        "[MST] No compositor IPC reported a focused window — falling back to manual selection"
                    );
                    println!("[MST] Select the target window bounds");
                    capture_selected_area(cli.output.as_deref())
                }
            }
        } else {
            println!("[MST] Select the target window bounds");
            capture_selected_area(cli.output.as_deref())
        }
    } else if cli.fullscreen {
        println!("[MST] Mode: Fullscreen capture");
        capture_fullscreen()
    } else {
        eprintln!("Error: You must specify a capture mode (-r, -w, or -f)");
        std::process::exit(1);
    };

    match capture_result {
        Ok(img) => {
            println!("[MST] Capture successful");

            if cli.no_editor {
                if let Some(path) = &cli.save {
                    if let Err(e) = save_image(&img, path) {
                        eprintln!("[MST] Error saving: {}", e);
                        std::process::exit(1);
                    }
                }
                if cli.clipboard {
                    let png = match encode_png(&img) {
                        Ok(bytes) => bytes,
                        Err(e) => {
                            eprintln!("[MST] PNG encode error: {}", e);
                            std::process::exit(1);
                        }
                    };
                    if let Err(e) = copy_to_clipboard(&png) {
                        eprintln!("[MST] Clipboard error: {}", e);
                        std::process::exit(1);
                    }
                }
            } else {
                println!("[MST] Launching editor...");
                let (w, h) = (img.width(), img.height());
                let raw = img.into_raw();

                let (initial_zoom, initial_pan) = get_multimonitor_params(w, h);
                let png = match launch_editor(&raw, w, h, initial_zoom, initial_pan, screen_size())
                {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        eprintln!("[MST] Editor error: {}", e);
                        std::process::exit(1);
                    }
                };

                if let Some(path) = &cli.save {
                    if let Err(e) = std::fs::write(path, &png) {
                        eprintln!("[MST] Error saving: {}", e);
                        std::process::exit(1);
                    }
                    println!("[MST] Saved to {:?}", path);
                }

                if cli.clipboard {
                    if let Err(e) = copy_to_clipboard(&png) {
                        eprintln!("[MST] Clipboard error: {}", e);
                        std::process::exit(1);
                    }
                }

                if cli.save.is_none() && !cli.clipboard {
                    let name = format!("mst_{}.png", chrono::Local::now().format("%Y%m%d_%H%M%S"));
                    if let Err(e) = std::fs::write(&name, &png) {
                        eprintln!("[MST] Error saving fallback: {}", e);
                    } else {
                        println!("[MST] Saved to {}", name);
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("[MST] Capture failed: {}", e);
            std::process::exit(1);
        }
    }
}

fn get_multimonitor_params(img_w: u32, img_h: u32) -> (Option<f32>, Option<(f32, f32)>) {
    let outputs = list_outputs().unwrap_or_default();
    if outputs.len() <= 1 {
        return (None, None);
    }

    // Calculate total composite physical dimensions from outputs
    let mut total_w = 0;
    let mut total_h = 0;
    for o in &outputs {
        let right = o.x * o.scale + o.width * o.scale;
        let bottom = o.y * o.scale + o.height * o.scale;
        if right > total_w {
            total_w = right;
        }
        if bottom > total_h {
            total_h = bottom;
        }
    }

    // Only apply multimonitor centering/panning if the captured image matches the full composite dimensions.
    if img_w != total_w as u32 || img_h != total_h as u32 {
        return (None, None);
    }

    let active_name = mst_core::detect_active_output();
    let active_output = active_name
        .as_ref()
        .and_then(|name| outputs.iter().find(|o| o.name == *name))
        .or_else(|| outputs.first());

    if let Some(active_output) = active_output {
        let zoom = 1.0 / active_output.scale as f32;
        let center_x_physical = (active_output.x as f32 + active_output.width as f32 / 2.0)
            * active_output.scale as f32;
        let center_y_physical = (active_output.y as f32 + active_output.height as f32 / 2.0)
            * active_output.scale as f32;

        let pan_x = (img_w as f32 / 2.0 - center_x_physical) * zoom;
        let pan_y = (img_h as f32 / 2.0 - center_y_physical) * zoom;

        println!(
            "[MST] Multi-monitor: centering view on output {} (offset: {}, {}) at zoom {}",
            active_output.name, pan_x, pan_y, zoom
        );
        return (Some(zoom), Some((pan_x, pan_y)));
    }

    (None, None)
}

fn capture_selected_area(output_name: Option<&str>) -> anyhow::Result<mst_core::Canvas> {
    // Freeze first, then select. The native layer-shell selector draws a frozen
    // overlay on EVERY output at once, so we capture the whole virtual desktop (or
    // a single output if --output was given) and crop from that same frozen image.
    let composite = match output_name {
        Some(name) => {
            println!("[MST] Capturing output {} for selection...", name);
            capture_for_selection(Some(name))?
        }
        None => {
            println!("[MST] Capturing all outputs for selection...");
            capture_fullscreen()?
        }
    };

    match select_region(composite.clone(), output_name)? {
        Some((x, y, width, height)) => crop_image(&composite, x, y, width, height),
        None => anyhow::bail!("Selection cancelled"),
    }
}

fn copy_to_clipboard(data: &[u8]) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let mut child = std::process::Command::new(exe)
        .arg("--serve-clipboard")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| anyhow::anyhow!("Failed to start clipboard helper: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin.write_all(data)?;
    }

    println!("[MST] Copied to clipboard");
    Ok(())
}

fn serve_clipboard_stdin() -> anyhow::Result<()> {
    use std::io::Read;
    use wl_clipboard_rs::copy::{MimeType, Options, Source};

    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data)?;

    let mut opts = Options::new();
    opts.foreground(true);
    let source = Source::Bytes(data.into());
    wl_clipboard_rs::copy::copy(opts, source, MimeType::Specific("image/png".to_owned()))
        .map_err(|e| anyhow::anyhow!("Clipboard copy failed: {}", e))?;
    Ok(())
}
