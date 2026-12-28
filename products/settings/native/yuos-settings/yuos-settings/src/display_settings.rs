// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;

use crate::localize::manifest_text;

fn hyprland_socket_path() -> std::io::Result<PathBuf> {
    let runtime = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|v| !v.is_empty());
    let bases: Vec<PathBuf> = runtime
        .into_iter()
        .map(|r| PathBuf::from(r).join("hypr"))
        .chain(std::iter::once(PathBuf::from("/tmp/hypr")))
        .collect();
    if let Ok(sig) = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        && !sig.is_empty()
    {
        for base in &bases {
            let sock = base.join(&sig).join(".socket.sock");
            if sock.exists() {
                return Ok(sock);
            }
        }
    }
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for base in bases {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let sock = entry.path().join(".socket.sock");
            let Ok(meta) = std::fs::metadata(&sock) else {
                continue;
            };
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            if newest.as_ref().is_none_or(|(best, _)| mtime > *best) {
                newest = Some((mtime, sock));
            }
        }
    }
    newest.map(|(_, path)| path).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, fl!("display-error-socket"))
    })
}

async fn hypr_ipc(request: String) -> std::io::Result<String> {
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        let path = hyprland_socket_path()?;
        let mut stream = UnixStream::connect(&path)?;
        let timeout = Some(std::time::Duration::from_secs(3));
        let _ = stream.set_read_timeout(timeout);
        let _ = stream.set_write_timeout(timeout);
        stream.write_all(request.as_bytes())?;
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let mut response = String::new();
        stream.read_to_string(&mut response)?;
        Ok(response)
    })
    .await
    .map_err(std::io::Error::other)?
}

/// The display in use.
pub async fn focused_display() -> Option<String> {
    let raw = hypr_ipc("j/monitors".to_string()).await.ok()?;
    let monitors: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    let focused = monitors.iter().find(|monitor| monitor["focused"] == true)?;
    focused["name"].as_str().map(str::to_owned)
}

/// Reads the outputs from Hyprland over its IPC socket (`j/monitors all`).
pub async fn list() -> Result<cosmic_randr_shell::List, String> {
    let raw = hypr_ipc("j/monitors all".to_string())
        .await
        .map_err(|why| fl!("display-error-read", error = why.to_string()))?;
    parse_monitors(&raw)
}

pub(crate) fn parse_monitors(raw: &str) -> Result<cosmic_randr_shell::List, String> {
    let monitors: serde_json::Value = serde_json::from_str(raw).map_err(|why| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            fl!("display-error-read", error = why.to_string())
        } else {
            trimmed.to_string()
        }
    })?;
    let mut randr = cosmic_randr_shell::List::default();
    for monitor in monitors.as_array().into_iter().flatten() {
        let number = |key: &str| monitor[key].as_f64().unwrap_or_default();
        let transform = number("transform") as u8;
        let size = if transform % 2 == 1 {
            (number("height") as u32, number("width") as u32)
        } else {
            (number("width") as u32, number("height") as u32)
        };
        let refresh_rate = (number("refreshRate") * 1000.0).round() as u32;
        let mut modes = Vec::new();
        let mut current = None;
        for mode in monitor["availableModes"].as_array().into_iter().flatten() {
            let Some((mode_size, mut rate)) = mode.as_str().and_then(parse_mode) else {
                continue;
            };
            // Advertised labels have only two decimal places; keep the measured rate.
            if mode_size == size && rate.abs_diff(refresh_rate) <= 5 {
                rate = refresh_rate;
            }
            if modes.iter().any(|key| {
                let mode: &cosmic_randr_shell::Mode = &randr.modes[*key];
                mode.size == mode_size && mode.refresh_rate == rate
            }) {
                continue;
            }
            let key = randr.modes.insert(cosmic_randr_shell::Mode {
                size: mode_size,
                refresh_rate: rate,
                preferred: modes.is_empty(),
            });
            if mode_size == size && rate == refresh_rate {
                current = Some(key);
            }
            modes.push(key);
        }
        if current.is_none() && size != (0, 0) {
            let key = randr.modes.insert(cosmic_randr_shell::Mode {
                size,
                refresh_rate,
                preferred: false,
            });
            modes.push(key);
            current = Some(key);
        }
        let text = |key: &str| monitor[key].as_str().unwrap_or_default().to_string();
        randr.outputs.insert(cosmic_randr_shell::Output {
            name: text("name"),
            enabled: monitor["disabled"] != true,
            make: Some(text("make")),
            model: text("model"),
            serial_number: text("serial"),
            mirroring: monitor["mirrorOf"]
                .as_str()
                .filter(|name| *name != "none")
                .map(str::to_owned),
            physical: (
                number("physicalWidth") as u32,
                number("physicalHeight") as u32,
            ),
            position: (number("x") as i32, number("y") as i32),
            scale: monitor["scale"].as_f64().unwrap_or(1.0),
            transform: Some(transform_from_hyprland(transform)),
            modes,
            current,
            adaptive_sync: Some(if monitor["vrr"] == true {
                cosmic_randr_shell::AdaptiveSyncState::Always
            } else {
                cosmic_randr_shell::AdaptiveSyncState::Disabled
            }),
            adaptive_sync_availability: None,
            xwayland_primary: None,
        });
    }
    Ok(randr)
}

/// Parses a Hyprland mode such as `1920x1080@59.95Hz`.
fn parse_mode(mode: &str) -> Option<((u32, u32), u32)> {
    let (size, rate) = mode.trim_end_matches("Hz").split_once('@')?;
    let (width, height) = size.split_once('x')?;
    let rate: f64 = rate.parse().ok()?;
    Some((
        (width.parse().ok()?, height.parse().ok()?),
        (rate * 1000.0).round() as u32,
    ))
}

fn transform_from_hyprland(transform: u8) -> cosmic_randr_shell::Transform {
    use cosmic_randr_shell::Transform;
    match transform {
        1 => Transform::Rotate90,
        2 => Transform::Rotate180,
        3 => Transform::Rotate270,
        4 => Transform::Flipped,
        5 => Transform::Flipped90,
        6 => Transform::Flipped180,
        7 => Transform::Flipped270,
        _ => Transform::Normal,
    }
}

pub fn transform_to_hyprland(transform: cosmic_randr_shell::Transform) -> u8 {
    use cosmic_randr_shell::Transform;
    match transform {
        Transform::Normal => 0,
        Transform::Rotate90 => 1,
        Transform::Rotate180 => 2,
        Transform::Rotate270 => 3,
        Transform::Flipped => 4,
        Transform::Flipped90 => 5,
        Transform::Flipped180 => 6,
        Transform::Flipped270 => 7,
    }
}

/// Evaluates Lua in the running Hyprland.
pub fn hypr_eval(code: &str) -> Result<(), String> {
    hypr_request(&format!("eval {code}"))
}

pub fn hypr_reload() -> Result<(), String> {
    hypr_request("reload")
}

fn hypr_request(request: &str) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut stream =
        std::os::unix::net::UnixStream::connect(hyprland_socket_path().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| e.to_string())?;
    if response.trim() == "ok" {
        Ok(())
    } else {
        Err(response.trim().to_owned())
    }
}

/// Applies monitor settings through Hyprland's Lua IPC.
pub async fn apply_monitor_config(config: serde_json::Value) -> std::io::Result<()> {
    let response = hypr_ipc(format!("eval {}", monitor_script(&config))).await?;
    let trimmed = response.trim();
    if trimmed == "ok" {
        return Ok(());
    }
    Err(std::io::Error::other(if trimmed.is_empty() {
        fl!("display-error-no-answer")
    } else {
        trimmed.to_string()
    }))
}

fn monitor_script(config: &serde_json::Value) -> String {
    let fields = config
        .as_object()
        .expect("monitor settings object")
        .iter()
        .map(|(key, value)| format!("{key} = {value}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("hl.monitor({{ {fields} }})\n")
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutOutput {
    pub name: String,
    pub position: (i32, i32),
    mode: String,
    scale: f64,
    transform: u8,
}

pub fn primary_display_name(list: &cosmic_randr_shell::List) -> String {
    let mut enabled = list.outputs.values().filter(|output| output.enabled);
    let selected = read_shell_pref("primaryDisplayName").unwrap_or_default();
    enabled
        .clone()
        .find(|output| output.name == selected)
        .or_else(|| enabled.next())
        .map(|output| output.name.clone())
        .unwrap_or_default()
}

pub fn layout(list: &cosmic_randr_shell::List) -> Vec<LayoutOutput> {
    let mut outputs: Vec<_> = list
        .outputs
        .values()
        .filter_map(|output| {
            if !output.enabled || output.mirroring.is_some() {
                return None;
            }
            let mode = list.modes.get(output.current?)?;
            Some(LayoutOutput {
                name: output.name.clone(),
                position: output.position,
                mode: format!(
                    "{}x{}@{}.{:03}",
                    mode.size.0,
                    mode.size.1,
                    mode.refresh_rate / 1000,
                    mode.refresh_rate % 1000
                ),
                scale: output.scale,
                transform: transform_to_hyprland(
                    output
                        .transform
                        .unwrap_or(cosmic_randr_shell::Transform::Normal),
                ),
            })
        })
        .collect();
    outputs.sort_by(|a, b| a.name.cmp(&b.name));
    outputs
}

fn layout_script(outputs: &[LayoutOutput]) -> String {
    outputs
        .iter()
        .map(|output| {
            monitor_script(&serde_json::json!({
                "output": output.name,
                "mode": output.mode,
                "position": format!("{}x{}", output.position.0, output.position.1),
                "scale": output.scale.to_string(),
                "transform": output.transform,
            }))
        })
        .collect()
}

pub async fn set_layout(outputs: &[LayoutOutput]) -> Result<(), String> {
    let response = hypr_ipc(format!("eval {}", layout_script(outputs)))
        .await
        .map_err(|e| e.to_string())?;
    if response.trim() != "ok" {
        return Err(format!("Hyprland: {}", response.trim()));
    }
    // IPC acknowledges the rules before the compositor commits its next frame.
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let actual = layout(&list().await?);
        if outputs
            .iter()
            .all(|expected| actual.iter().any(|a| a == expected))
        {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(fl!("display-error-not-applied"));
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

pub async fn apply_layout(before: &[LayoutOutput], after: &[LayoutOutput]) -> Result<(), String> {
    if layout(&list().await?) != before {
        return Err(fl!("display-error-changed"));
    }
    if let Err(error) = set_layout(after).await {
        return match set_layout(before).await {
            Ok(()) => Err(error),
            Err(revert) => Err(fl!("display-error-restore", error = error, reason = revert)),
        };
    }
    Ok(())
}

pub fn save_layout(outputs: &[LayoutOutput]) -> Result<(), String> {
    let dir = dirs::config_dir()
        .ok_or_else(|| fl!("error-home"))?
        .join("hypr");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let config = dir.join("hyprland.lua");
    let mut source = match std::fs::read_to_string(&config) {
        Ok(source) => source,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let script = dir.join("yuos-monitors.lua");
    let temporary = dir.join("yuos-monitors.lua.tmp");
    std::fs::write(&temporary, layout_script(outputs)).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, &script).map_err(|e| e.to_string())?;
    const MARKER: &str = "-- yuos-display-layout";
    if !source.lines().any(|line| line.ends_with(MARKER)) {
        if !source.is_empty() && !source.ends_with('\n') {
            source.push('\n');
        }
        source.push_str(&format!(
            "dofile({}) {MARKER}\n",
            serde_json::to_string(&script.to_string_lossy()).map_err(|e| e.to_string())?,
        ));
        let temporary = dir.join("hyprland.lua.tmp");
        std::fs::write(&temporary, source).map_err(|e| e.to_string())?;
        std::fs::rename(&temporary, &config).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn owner_home() -> Option<PathBuf> {
    dirs::home_dir()
}

pub fn ensure_builtin_wallpapers_dir() -> PathBuf {
    let dir = owner_home()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(".local/share/yuos/wallpapers");
    let _ = std::fs::create_dir_all(&dir);
    for (i, name) in ["default", "daylight", "sage", "sand", "silk", "midnight"]
        .iter()
        .enumerate()
    {
        let src = PathBuf::from(format!("/usr/share/backgrounds/yuos/yuos-{name}.jpg"));
        let dst = dir.join(format!("{i:02}-yuos-{name}.jpg"));
        if src.is_file() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
    if let Some(home) = owner_home() {
        let shell_dir = home.join(".local/share/yuos/apps/desktop-shell/desktop-shell/wallpapers");
        let _ = std::fs::create_dir_all(&shell_dir);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let dst = shell_dir.join(entry.file_name());
                if !dst.exists() {
                    let _ = std::fs::copy(entry.path(), dst);
                }
            }
        }
    }
    dir
}

fn write_gradient_wallpaper(path: &std::path::Path, c1: [u8; 3], c2: [u8; 3], c3: [u8; 3]) {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let (w, h) = (1280u32, 800u32);
    let mut buf = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let (r, g, b) = if t < 0.5 {
            let u = t * 2.0;
            (
                (c1[0] as f32 * (1.0 - u) + c2[0] as f32 * u) as u8,
                (c1[1] as f32 * (1.0 - u) + c2[1] as f32 * u) as u8,
                (c1[2] as f32 * (1.0 - u) + c2[2] as f32 * u) as u8,
            )
        } else {
            let u = (t - 0.5) * 2.0;
            (
                (c2[0] as f32 * (1.0 - u) + c3[0] as f32 * u) as u8,
                (c2[1] as f32 * (1.0 - u) + c3[1] as f32 * u) as u8,
                (c2[2] as f32 * (1.0 - u) + c3[2] as f32 * u) as u8,
            )
        };
        let row_bytes = [r, g, b].repeat(w as usize);
        let start = (y * w * 3) as usize;
        buf[start..start + row_bytes.len()].copy_from_slice(&row_bytes);
    }
    if let Ok(file) = std::fs::File::create(path) {
        let writer = std::io::BufWriter::new(file);
        let encoder = PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::Sub);
        let _ = encoder.write_image(&buf, w, h, image::ExtendedColorType::Rgb8);
    }
}

const SHELL_WALLPAPER_STATE_DIRS: [&str; 3] = [
    ".local/share/yuos/apps/desktop-shell/desktop-shell/.local/state/caelestia/wallpaper",
    ".local/share/yuos/apps/desktop-shell/.local/state/caelestia/wallpaper",
    ".local/state/caelestia/wallpaper",
];

fn write_shell_wallpaper_state(
    home: &std::path::Path,
    name: &str,
    contents: &str,
) -> std::io::Result<()> {
    for dir in SHELL_WALLPAPER_STATE_DIRS {
        let dir = home.join(dir);
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, contents)?;
        std::fs::rename(&tmp, dir.join(name))?;
    }
    Ok(())
}

/// How the pictures that stand for a plain color are named.
const COLOR_WALLPAPER: &str = "yuos-solid-";

/// Asks the desktop shell, which keeps a picture for each display.
async fn shell_wallpaper(arguments: &[&str]) -> Option<String> {
    let output =
        tokio::process::Command::new("/usr/lib/yuos/system-desktop/bin/yuos-desktop-shell")
            .env_remove("YUOS_APP_GUI")
            .args([
                "ipc",
                "-p",
                "/usr/lib/yuos/system-desktop/resources/usr/share/yuos-desktop-shell/shell.qml",
                "call",
                "wallpaper",
            ])
            .args(arguments)
            .output()
            .await
            .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The picture on a display, or `None` for a plain color.
pub async fn wallpaper_on(display: &str) -> Option<PathBuf> {
    let path = PathBuf::from(shell_wallpaper(&["getForDisplay", display]).await?);
    let color = path
        .file_name()?
        .to_string_lossy()
        .starts_with(COLOR_WALLPAPER);
    (path.is_absolute() && !color).then_some(path)
}

/// Shows a picture on one display. An older shell only has one for the whole desktop, in `path.txt`.
async fn show_wallpaper(
    home: &std::path::Path,
    display: Option<&str>,
    picture: &std::path::Path,
) -> std::io::Result<()> {
    let picture = picture.to_string_lossy();
    if let Some(display) = display {
        let answer = shell_wallpaper(&["setForDisplay", display, &picture]).await;
        if answer.as_deref() == Some("true") {
            return Ok(());
        }
    }
    write_shell_wallpaper_state(home, "path.txt", &format!("{picture}\n"))
}

/// Imports a picture and shows it on the display in use.
pub fn set_wallpaper_file(path: &std::path::Path) -> color_eyre::Result<()> {
    use cosmic::cosmic_config::{ConfigGet, ConfigSet};
    use std::hash::{DefaultHasher, Hash, Hasher};

    let bytes = std::fs::read(path)?;
    let format = image::guess_format(&bytes)?;
    image::load_from_memory_with_format(&bytes, format)?;

    let home =
        owner_home().ok_or_else(|| color_eyre::eyre::eyre!("Home directory is unavailable"))?;
    let directory = home.join(".local/share/yuos/wallpapers");
    std::fs::create_dir_all(&directory)?;
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let saved = directory.join(format!(
        "imported-{:016x}.{}",
        hash.finish(),
        format.extensions_str()[0],
    ));
    let temporary = saved.with_extension("tmp");
    std::fs::write(&temporary, &bytes)?;
    std::fs::rename(&temporary, &saved)?;

    let images_config = crate::owner_config::Config::new("com.yuos.Settings.Wallpaper", 1)?;
    let mut images: Vec<PathBuf> = match images_config.get("custom-images") {
        Ok(images) => images,
        Err(
            cosmic::cosmic_config::Error::NotFound
            | cosmic::cosmic_config::Error::NoConfigDirectory,
        ) => Vec::new(),
        Err(cosmic::cosmic_config::Error::GetKey(_, cause))
            if cause.kind() == std::io::ErrorKind::NotFound =>
        {
            Vec::new()
        }
        Err(error) => return Err(error.into()),
    };
    if !images.contains(&saved) {
        images.push(saved.clone());
        images_config.set("custom-images", images)?;
    }

    let background = crate::owner_config::Config::new(cosmic_bg_config::NAME, 1)?;
    let entry = cosmic_bg_config::Entry::new(
        "all".to_owned(),
        cosmic_bg_config::Source::Path(saved.clone()),
    );
    background.set("all", entry)?;
    background.set("same-on-all", true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let display = focused_display().await;
        show_wallpaper(&home, display.as_deref(), &saved).await
    })?;
    Ok(())
}

/// The path the desktop shell uses for a selected wallpaper.
fn shell_wallpaper_path(home: &std::path::Path, selected_path: &std::path::Path) -> PathBuf {
    let file_name = selected_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("00-yuos-default.jpg");
    if file_name == "00-yuos-default.jpg"
        && std::path::Path::new("/usr/share/backgrounds/yuos/yuos-default.jpg").is_file()
    {
        PathBuf::from("/usr/share/backgrounds/yuos/yuos-default.jpg")
    } else if selected_path.is_file() && !selected_path.starts_with("/run/user/") {
        selected_path.to_path_buf()
    } else {
        home.join(".local/share/yuos/apps/desktop-shell/desktop-shell/wallpapers")
            .join(file_name)
    }
}

pub async fn sync_wallpaper_path(
    selected_path: PathBuf,
    display: Option<String>,
) -> std::io::Result<()> {
    let home = owner_home().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            fl!("error-home"),
        )
    })?;
    let target_in_shell = shell_wallpaper_path(&home, &selected_path);
    // The default picture is the system's own file: already in place, and only root can write it.
    if selected_path.is_file()
        && selected_path != target_in_shell
        && target_in_shell.starts_with(&home)
    {
        if let Some(parent) = target_in_shell.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&selected_path, &target_in_shell)?;
    }
    show_wallpaper(&home, display.as_deref(), &target_in_shell).await
}

/// Video wallpaper playback shared with the desktop shell: sound and per-video clip ranges in seconds.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct VideoWallpaper {
    #[serde(default)]
    pub sound: bool,
    #[serde(default)]
    pub clips: std::collections::HashMap<String, (f64, f64)>,
}

impl VideoWallpaper {
    pub fn load() -> Self {
        owner_home()
            .and_then(|home| {
                std::fs::read(home.join(SHELL_WALLPAPER_STATE_DIRS[2]).join("video.json")).ok()
            })
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn clip(&self, video: &std::path::Path) -> Option<(f64, f64)> {
        let home = owner_home()?;
        let key = shell_wallpaper_path(&home, video);
        self.clips.get(key.to_string_lossy().as_ref()).copied()
    }

    pub fn set_clip(&mut self, video: &std::path::Path, clip: (f64, f64)) {
        if let Some(home) = owner_home() {
            let key = shell_wallpaper_path(&home, video);
            self.clips.insert(key.to_string_lossy().into_owned(), clip);
        }
    }

    pub fn save(&self) {
        if let (Some(home), Ok(json)) = (owner_home(), serde_json::to_string(self)) {
            if let Err(error) = write_shell_wallpaper_state(&home, "video.json", &json) {
                tracing::error!(%error, "could not save video wallpaper settings");
            }
        }
    }
}

pub async fn sync_wallpaper_color(
    color: &yuos_settings_wallpaper::Color,
    display: Option<String>,
) {
    let Some(home) = owner_home() else {
        return;
    };
    let rgb = match color {
        yuos_settings_wallpaper::Color::Single([r, g, b]) => [
            (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (b.clamp(0.0, 1.0) * 255.0).round() as u8,
        ],
        yuos_settings_wallpaper::Color::Gradient(yuos_settings_wallpaper::Gradient {
            colors,
            ..
        }) => {
            let [r, g, b] = colors.first().copied().unwrap_or([0.1, 0.1, 0.15]);
            [
                (r.clamp(0.0, 1.0) * 255.0).round() as u8,
                (g.clamp(0.0, 1.0) * 255.0).round() as u8,
                (b.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        }
    };
    let [r, g, b] = rgb;
    let target_in_shell = home
        .join(".local/share/yuos/apps/desktop-shell/desktop-shell/wallpapers")
        .join(format!("{COLOR_WALLPAPER}{r:02x}{g:02x}{b:02x}.png"));
    if let Some(parent) = target_in_shell.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    write_gradient_wallpaper(&target_in_shell, rgb, rgb, rgb);
    if let Err(error) = show_wallpaper(&home, display.as_deref(), &target_in_shell).await {
        tracing::error!(%error, "could not apply wallpaper color");
    }
}

pub const SYSTEM_WIDGET_IDS: &[&str] = &[
    "clock",
    "weather",
    "cpu_sparkline",
    "net_sparkline",
    "dot_progress",
    "now_playing",
    "pomodoro",
    "quick_actions",
];

pub const ALL_DOCK_WIDGETS: &[&str] = &[
    "weather",
    "cpu_sparkline",
    "net_sparkline",
    "dot_progress",
    "now_playing",
    "pomodoro",
    "quick_actions",
];

pub fn normalize_widget_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed == "media" {
        "now_playing"
    } else {
        trimmed
    };
    if SYSTEM_WIDGET_IDS.contains(&normalized) {
        return Some(normalized.to_string());
    }
    let (app_id, widget_id) = normalized.split_once(':')?;
    let valid_app = !app_id.is_empty()
        && app_id.len() <= 255
        && app_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    let valid_widget = !widget_id.is_empty()
        && widget_id.len() <= 64
        && widget_id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase())
        && widget_id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'));
    if valid_app && valid_widget {
        Some(normalized.to_string())
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledAppWidget {
    pub key: String,
    pub app_id: String,
    pub app_name: String,
    pub widget_id: String,
    pub label: String,
    pub sizes: Vec<String>,
}

pub fn discover_installed_app_widgets() -> Vec<InstalledAppWidget> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/usr/lib/yuos/apps") else {
        return out;
    };
    for entry in entries.flatten() {
        let manifest_path = entry.path().join("app.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let Some(app_id) = doc.get("id").and_then(|v| v.as_str()).map(str::trim) else {
            continue;
        };
        let Some(widgets_obj) = doc.get("widgets").and_then(|v| v.as_object()) else {
            continue;
        };
        let app_name = manifest_text(&doc["name"]).unwrap_or(app_id).to_string();
        for (wid, wval) in widgets_obj {
            let key = format!("{app_id}:{wid}");
            if normalize_widget_key(&key).is_none() {
                continue;
            }
            let label = manifest_text(&wval["label"]).unwrap_or(wid).to_string();
            let mut sizes: Vec<String> = wval
                .get("sizes")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .filter(|s| matches!(*s, "small" | "medium" | "large"))
                .map(str::to_string)
                .collect();
            if sizes.is_empty() {
                sizes.push("small".into());
            }
            out.push(InstalledAppWidget {
                key,
                app_id: app_id.to_string(),
                app_name: app_name.clone(),
                widget_id: wid.clone(),
                label,
                sizes,
            });
        }
    }
    out.sort_by(|a, b| a.app_name.cmp(&b.app_name).then_with(|| a.label.cmp(&b.label)));
    out
}

fn detect_primary_screen_sync() -> String {
    let selected = read_shell_pref("primaryDisplayName").unwrap_or_default();
    if let Ok(path) = hyprland_socket_path()
        && let Ok(mut stream) = std::os::unix::net::UnixStream::connect(path)
    {
        use std::io::{Read, Write};
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(300)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(300)));
        if stream.write_all(b"j/monitors").is_ok() {
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let mut buf = String::new();
            if stream.read_to_string(&mut buf).is_ok()
                && let Ok(arr) = serde_json::from_str::<serde_json::Value>(&buf)
                && let Some(monitors) = arr.as_array()
            {
                let names: Vec<&str> = monitors
                    .iter()
                    .filter_map(|m| m.get("name").and_then(|v| v.as_str()))
                    .filter(|name| !name.is_empty())
                    .collect();
                if names.contains(&selected.as_str()) {
                    return selected;
                }
                if let Some(name) = names.first() {
                    return name.to_string();
                }
            }
        }
    }
    "eDP-1".to_string()
}

fn desktop_entry_key(entry: &serde_json::Value) -> Option<String> {
    let kind = entry.get("kind").and_then(|v| v.as_str())?;
    if kind == "app" {
        let app_id = entry.get("appId").and_then(|v| v.as_str())?;
        let widget_id = entry.get("widgetId").and_then(|v| v.as_str())?;
        normalize_widget_key(&format!("{app_id}:{widget_id}"))
    } else {
        normalize_widget_key(kind)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelSettings {
    pub position: String,
    pub floating: bool,
    pub edge_gap: u32,
    pub magnify: bool,
    pub live_island: bool,
    pub liquid_glass: bool,
    pub genie: bool,
    pub dock_widgets: bool,
    pub dock_widget_items: Vec<String>,
    pub desktop_screen: String,
    pub desktop_widgets: Vec<(String, String)>,
    pub dock_weather_unit: String,
    pub dock_weather_location: String,
    pub dock_sys_metric: String,
    pub dock_progress_mode: String,
    pub dock_pomodoro_minutes: u32,
    pub alignment: String,
    pub height: u32,
    pub icon_size: String,
    pub auto_hide: bool,
    pub show_all_displays: bool,
    pub opacity: f32,
    pub appearance: String,
    pub show_agent: bool,
    pub show_media: bool,
    pub show_badges: bool,
    pub show_seconds: bool,
    pub show_date: bool,
    pub show_battery_percent: bool,
}

impl Default for PanelSettings {
    fn default() -> Self {
        Self {
            position: "top".into(),
            floating: true,
            edge_gap: 10,
            magnify: true,
            live_island: true,
            liquid_glass: true,
            genie: true,
            dock_widgets: true,
            dock_widget_items: ALL_DOCK_WIDGETS.iter().map(|s| (*s).to_string()).collect(),
            desktop_screen: "eDP-1".into(),
            desktop_widgets: Vec::new(),
            dock_weather_unit: "c".into(),
            dock_weather_location: String::new(),
            dock_sys_metric: "cpu".into(),
            dock_progress_mode: "year".into(),
            dock_pomodoro_minutes: 25,
            alignment: "left".into(),
            height: 48,
            icon_size: "medium".into(),
            auto_hide: false,
            show_all_displays: false,
            opacity: 0.94,
            appearance: "light".into(),
            show_agent: true,
            show_media: true,
            show_badges: true,
            show_seconds: false,
            show_date: true,
            show_battery_percent: true,
        }
    }
}

fn quiet_desktop_paths() -> Vec<PathBuf> {
    let Some(home) = owner_home() else {
        return Vec::new();
    };
    vec![
        home.join(".local/share/yuos/apps/desktop-shell/quiet-desktop.json"),
        home.join(".local/share/yuos/apps/desktop-shell/desktop-shell/quiet-desktop.json"),
    ]
}

/// Tells the Shell, which watches this file, that light and dark are about to change.
pub fn announce_theme_switch() {
    for path in quiet_desktop_paths() {
        if let Some(dir) = path.parent().filter(|dir| dir.is_dir()) {
            let _ = std::fs::write(dir.join("theme-switch"), "\n");
        }
    }
}

pub fn take_pending_settings_page() -> Option<String> {
    for path in quiet_desktop_paths() {
        let Some(dir) = path.parent() else {
            continue;
        };
        let trigger = dir.join("settings-page");
        if let Ok(raw) = std::fs::read_to_string(&trigger) {
            let _ = std::fs::remove_file(&trigger);
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn watch_settings_page() -> cosmic::iced::Subscription<()> {
    use cosmic::iced::{
        Subscription,
        futures::{self, SinkExt},
        stream,
    };
    use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
    use tokio::sync::mpsc;

    Subscription::run_with("yuos-settings-page-watch", |_| {
        stream::channel(
            4,
            move |mut output: futures::channel::mpsc::Sender<()>| async move {
                let (tx, mut rx) = mpsc::channel(8);
                let tx_cb = tx.clone();

                let watcher = RecommendedWatcher::new(
                    move |res: Result<notify::Event, notify::Error>| {
                        if let Ok(event) = res {
                            if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                                let relevant = event.paths.is_empty()
                                    || event.paths.iter().any(|p| {
                                        matches!(
                                            p.file_name().and_then(|n| n.to_str()),
                                            Some("settings-page" | "quiet-desktop.json")
                                        )
                                    });
                                if relevant {
                                    let _ = tx_cb.try_send(());
                                }
                            }
                        }
                    },
                    Config::default(),
                );

                if let Ok(mut watcher) = watcher {
                    for path in quiet_desktop_paths() {
                        if let Some(dir) = path.parent() {
                            if !dir.exists() {
                                let _ = std::fs::create_dir_all(dir);
                            }
                            let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
                        }
                    }

                    // Catch any pending deep-link written right before the watcher attached.
                    let _ = tx.try_send(());

                    while rx.recv().await.is_some() {
                        let _ = output.send(()).await;
                    }
                }

                futures::future::pending().await
            },
        )
    })
}

pub fn read_panel_settings_sync() -> PanelSettings {
    let mut out = PanelSettings::default();
    let Some(val) = quiet_desktop_paths().into_iter().find_map(|path| {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
    }) else {
        return out;
    };
    if let Some(pos) = val.get("barPosition").and_then(|v| v.as_str()) {
        let lower = pos.to_lowercase();
        if matches!(lower.as_str(), "top" | "bottom" | "left" | "right") {
            out.position = lower;
        }
    }
    if let Some(v) = val.get("barFloating").and_then(|v| v.as_bool()) {
        out.floating = v;
    }
    if let Some(g) = val.get("barEdgeGap").and_then(|v| v.as_u64()) {
        out.edge_gap = (g as u32).clamp(0, 24);
    }
    if let Some(v) = val.get("barMagnify").and_then(|v| v.as_bool()) {
        out.magnify = v;
    }
    if let Some(v) = val.get("barLiveIsland").and_then(|v| v.as_bool()) {
        out.live_island = v;
    }
    if let Some(v) = val.get("barLiquidGlass").and_then(|v| v.as_bool()) {
        out.liquid_glass = v;
    }
    if let Some(v) = val.get("barGenie").and_then(|v| v.as_bool()) {
        out.genie = v;
    }
    if let Some(v) = val.get("barDockWidgets").and_then(|v| v.as_bool()) {
        out.dock_widgets = v;
    }
    if let Some(arr) = val.get("dockWidgets").and_then(|v| v.as_array()) {
        let mut items = Vec::new();
        for entry in arr {
            if let Some(s) = entry.as_str()
                && let Some(key) = normalize_widget_key(s)
                && !items.iter().any(|x| x == &key)
            {
                items.push(key);
            }
        }
        out.dock_widget_items = items;
    }
    let detected_screen = detect_primary_screen_sync();
    if let Some(layouts) = val.get("widgetLayouts").and_then(|v| v.as_object()) {
        let screen_key = if layouts.contains_key(&detected_screen) {
            detected_screen
        } else {
            layouts
                .keys()
                .next()
                .cloned()
                .unwrap_or(detected_screen)
        };
        out.desktop_screen = screen_key.clone();
        if let Some(arr) = layouts.get(&screen_key).and_then(|v| v.as_array()) {
            let mut desk = Vec::new();
            for item in arr {
                if let Some(key) = desktop_entry_key(item)
                    && !desk.iter().any(|(k, _)| k == &key)
                {
                    let sz = item
                        .get("size")
                        .and_then(|v| v.as_str())
                        .filter(|s| matches!(*s, "small" | "medium" | "large"))
                        .unwrap_or("small")
                        .to_string();
                    desk.push((key, sz));
                }
            }
            out.desktop_widgets = desk;
        }
    } else {
        out.desktop_screen = detected_screen;
    }
    if let Some(u) = val.get("dockWeatherUnit").and_then(|v| v.as_str()) {
        out.dock_weather_unit = if u.eq_ignore_ascii_case("f") {
            "f".into()
        } else {
            "c".into()
        };
    }
    if let Some(loc) = val.get("dockWeatherLocation").and_then(|v| v.as_str()) {
        out.dock_weather_location = loc.trim().to_string();
    }
    if let Some(m) = val.get("dockSysMetric").and_then(|v| v.as_str()) {
        out.dock_sys_metric = if m.eq_ignore_ascii_case("ram") {
            "ram".into()
        } else {
            "cpu".into()
        };
    }
    if let Some(pm) = val.get("dockProgressMode").and_then(|v| v.as_str()) {
        let lower = pm.to_lowercase();
        if matches!(lower.as_str(), "year" | "month" | "day") {
            out.dock_progress_mode = lower;
        }
    }
    if let Some(mins) = val.get("dockPomodoroMinutes").and_then(|v| v.as_u64()) {
        out.dock_pomodoro_minutes = (mins as u32).clamp(1, 180);
    }
    if let Some(align) = val.get("barAlignment").and_then(|v| v.as_str()) {
        if align.eq_ignore_ascii_case("center") {
            out.alignment = "center".into();
        }
    }
    if let Some(h) = val.get("barHeight").and_then(|v| v.as_u64()) {
        out.height = (h as u32).clamp(36, 64);
    }
    if let Some(sz) = val.get("barIconSize").and_then(|v| v.as_str()) {
        let lower = sz.to_lowercase();
        if matches!(lower.as_str(), "small" | "medium" | "large") {
            out.icon_size = lower;
        }
    }
    if let Some(v) = val.get("barAutoHide").and_then(|v| v.as_bool()) {
        out.auto_hide = v;
    }
    if let Some(v) = val.get("barAllDisplays").and_then(|v| v.as_bool()) {
        out.show_all_displays = v;
    }
    if let Some(v) = val.get("barOpacity").and_then(|v| v.as_f64()) {
        if v.is_finite() && v > 0.0 {
            out.opacity = (v as f32).clamp(0.5, 1.0);
        }
    }
    if let Some(a) = val.get("barAppearance").and_then(|v| v.as_str()) {
        let lower = a.to_lowercase();
        if matches!(lower.as_str(), "light" | "dark") {
            out.appearance = lower;
        } else {
            let preset = val
                .get("themePreset")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            let app_mode = val
                .get("appearance")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            out.appearance = if preset == "daylight" || preset == "light" || app_mode == "light" {
                "light".into()
            } else {
                "dark".into()
            };
        }
    }
    if let Some(v) = val.get("barShowAgent").and_then(|v| v.as_bool()) {
        out.show_agent = v;
    }
    if let Some(v) = val.get("barShowMedia").and_then(|v| v.as_bool()) {
        out.show_media = v;
    }
    if let Some(v) = val.get("barShowBadges").and_then(|v| v.as_bool()) {
        out.show_badges = v;
    }
    if let Some(v) = val.get("barShowSeconds").and_then(|v| v.as_bool()) {
        out.show_seconds = v;
    }
    if let Some(v) = val.get("barShowDate").and_then(|v| v.as_bool()) {
        out.show_date = v;
    }
    if let Some(v) = val.get("barShowBatteryPercent").and_then(|v| v.as_bool()) {
        out.show_battery_percent = v;
    }
    out
}

pub async fn sync_panel_settings(settings: PanelSettings) {
    let paths = quiet_desktop_paths();
    let mut written = false;
    for (idx, path) in paths.into_iter().enumerate() {
        if idx > 0 && !path.exists() && written {
            continue;
        }
        let mut obj = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|val| val.as_object().cloned())
            .unwrap_or_default();
        obj.insert(
            "barPosition".into(),
            serde_json::Value::String(settings.position.clone()),
        );
        obj.insert(
            "barFloating".into(),
            serde_json::Value::Bool(settings.floating),
        );
        obj.insert(
            "barEdgeGap".into(),
            serde_json::Value::from(settings.edge_gap.clamp(0, 24)),
        );
        obj.insert(
            "barMagnify".into(),
            serde_json::Value::Bool(settings.magnify),
        );
        obj.insert(
            "barLiveIsland".into(),
            serde_json::Value::Bool(settings.live_island),
        );
        obj.insert(
            "barLiquidGlass".into(),
            serde_json::Value::Bool(settings.liquid_glass),
        );
        obj.insert("barGenie".into(), serde_json::Value::Bool(settings.genie));
        obj.insert(
            "barDockWidgets".into(),
            serde_json::Value::Bool(settings.dock_widgets),
        );
        obj.insert(
            "dockWidgets".into(),
            serde_json::Value::Array(
                settings
                    .dock_widget_items
                    .iter()
                    .cloned()
                    .map(serde_json::Value::String)
                    .collect(),
            ),
        );
        obj.insert(
            "dockWeatherUnit".into(),
            serde_json::Value::String(settings.dock_weather_unit.clone()),
        );
        obj.insert(
            "dockWeatherLocation".into(),
            serde_json::Value::String(settings.dock_weather_location.trim().to_string()),
        );
        obj.insert(
            "dockSysMetric".into(),
            serde_json::Value::String(settings.dock_sys_metric.clone()),
        );
        obj.insert(
            "dockProgressMode".into(),
            serde_json::Value::String(settings.dock_progress_mode.clone()),
        );
        obj.insert(
            "dockPomodoroMinutes".into(),
            serde_json::Value::from(settings.dock_pomodoro_minutes.clamp(1, 180)),
        );
        // Merge desktop_widgets into widgetLayouts[desktop_screen], preserving user x/y/id for existing cards
        let screen_key = if settings.desktop_screen.trim().is_empty() {
            detect_primary_screen_sync()
        } else {
            settings.desktop_screen.clone()
        };
        let mut layouts_obj = obj
            .get("widgetLayouts")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let existing_arr = layouts_obj
            .get(&screen_key)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut next_arr: Vec<serde_json::Value> = Vec::with_capacity(settings.desktop_widgets.len());
        let mut seq = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1_000_000);
        for (idx, (wkey, wsize)) in settings.desktop_widgets.iter().take(12).enumerate() {
            if let Some(mut existing) = existing_arr
                .iter()
                .find(|item| desktop_entry_key(item).as_deref() == Some(wkey.as_str()))
                .and_then(|v| v.as_object().cloned())
            {
                existing.insert("size".into(), serde_json::Value::String(wsize.clone()));
                next_arr.push(serde_json::Value::Object(existing));
            } else {
                seq += 1;
                let col = (idx % 2) as i64;
                let row = (idx / 2) as i64;
                let x = 24 + col * 248;
                let y = 84 + row * 184;
                let mut item = serde_json::Map::new();
                if let Some((app_id, widget_id)) = wkey.split_once(':') {
                    item.insert("id".into(), serde_json::Value::String(format!("app-{seq:x}")));
                    item.insert("kind".into(), serde_json::Value::String("app".into()));
                    item.insert("appId".into(), serde_json::Value::String(app_id.to_string()));
                    item.insert("widgetId".into(), serde_json::Value::String(widget_id.to_string()));
                } else {
                    item.insert("id".into(), serde_json::Value::String(format!("{wkey}-{seq:x}")));
                    item.insert("kind".into(), serde_json::Value::String(wkey.clone()));
                }
                item.insert("size".into(), serde_json::Value::String(wsize.clone()));
                item.insert("x".into(), serde_json::Value::from(x));
                item.insert("y".into(), serde_json::Value::from(y));
                next_arr.push(serde_json::Value::Object(item));
            }
        }
        layouts_obj.insert(screen_key, serde_json::Value::Array(next_arr));
        obj.insert("widgetLayouts".into(), serde_json::Value::Object(layouts_obj));
        obj.insert(
            "barAlignment".into(),
            serde_json::Value::String(settings.alignment.clone()),
        );
        obj.insert(
            "barHeight".into(),
            serde_json::Value::from(settings.height.clamp(36, 64)),
        );
        obj.insert(
            "barIconSize".into(),
            serde_json::Value::String(settings.icon_size.clone()),
        );
        obj.insert(
            "barAutoHide".into(),
            serde_json::Value::Bool(settings.auto_hide),
        );
        obj.insert(
            "barAllDisplays".into(),
            serde_json::Value::Bool(settings.show_all_displays),
        );
        let opacity_rounded = ((settings.opacity.clamp(0.5, 1.0) * 100.0).round() / 100.0) as f64;
        obj.insert(
            "barOpacity".into(),
            serde_json::Value::from(opacity_rounded),
        );
        let theme_mode = if settings.appearance.eq_ignore_ascii_case("dark") {
            "dark"
        } else {
            "light"
        };
        obj.insert(
            "barAppearance".into(),
            serde_json::Value::String(theme_mode.into()),
        );
        obj.insert(
            "appearance".into(),
            serde_json::Value::String(theme_mode.into()),
        );
        obj.insert(
            "themePreset".into(),
            serde_json::Value::String(theme_mode.into()),
        );
        obj.insert(
            "barShowAgent".into(),
            serde_json::Value::Bool(settings.show_agent),
        );
        obj.insert(
            "barShowMedia".into(),
            serde_json::Value::Bool(settings.show_media),
        );
        obj.insert(
            "barShowBadges".into(),
            serde_json::Value::Bool(settings.show_badges),
        );
        obj.insert(
            "barShowSeconds".into(),
            serde_json::Value::Bool(settings.show_seconds),
        );
        obj.insert(
            "barShowDate".into(),
            serde_json::Value::Bool(settings.show_date),
        );
        obj.insert(
            "barShowBatteryPercent".into(),
            serde_json::Value::Bool(settings.show_battery_percent),
        );
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(serialized) = serde_json::to_string(&serde_json::Value::Object(obj)) {
            if std::fs::write(&path, format!("{serialized}\n")).is_ok() {
                written = true;
            }
        }
    }
}

pub fn read_shell_pref(key: &str) -> Option<String> {
    read_shell_value(key)?.as_str().map(str::to_string)
}

pub fn read_shell_value(key: &str) -> Option<serde_json::Value> {
    quiet_desktop_paths().into_iter().find_map(|path| {
        let raw = std::fs::read_to_string(path).ok()?;
        let val = serde_json::from_str::<serde_json::Value>(&raw).ok()?;
        val.get(key).cloned()
    })
}

pub fn write_shell_pref(key: &str, value: &str) -> bool {
    write_shell_value(key, serde_json::Value::String(value.into()))
}

pub fn write_shell_value(key: &str, value: serde_json::Value) -> bool {
    write_shell_values([(key, value)])
}

/// Writes them at once: the Shell misses a change that comes while it still reads the last one.
pub fn write_shell_values<const N: usize>(values: [(&str, serde_json::Value); N]) -> bool {
    let mut written = false;
    for (idx, path) in quiet_desktop_paths().into_iter().enumerate() {
        if idx > 0 && !path.exists() {
            continue;
        }
        let mut obj = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|val| val.as_object().cloned())
            .unwrap_or_default();
        obj.extend(values.clone().map(|(key, value)| (key.into(), value)));
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(serialized) = serde_json::to_string(&serde_json::Value::Object(obj)) {
            written |= std::fs::write(&path, format!("{serialized}\n")).is_ok();
        }
    }
    written
}

pub fn read_bar_position_sync() -> Option<String> {
    Some(read_panel_settings_sync().position)
}

pub async fn sync_bar_position(anchor_str: &str) {
    let mut settings = read_panel_settings_sync();
    settings.position = anchor_str.to_string();
    sync_panel_settings(settings).await;
}
