//! Pictures in the owner's folders, and small changes to them.

mod edit;

use std::{
    collections::HashMap,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use exif::{Exif, In, Tag, Value as Field};
use image::ImageReader;
use serde_json::{Value, json};
use yuos_sdk::{app, gui};
use yuos_tools::{Result, text};

pub use edit::thumbnail;

pub const TOOLS: &[&str] = &["photos.list", "photos.info", "photos.edit", "photos.show"];

const KINDS: [&str; 16] =
    ["jpg", "jpeg", "png", "gif", "webp", "avif", "bmp", "svg", "tif", "tiff", "ico", "pbm", "pgm", "ppm", "tga", "jfif"];

pub fn answer(name: &str, args: Value) -> Result<Value> {
    let path = || args["path"].as_str().filter(|path| !path.is_empty()).map(Path::new).ok_or("path is missing");
    match name {
        "photos.list" => list(path()?),
        "photos.info" => info(path()?),
        "photos.edit" => edit::to_new(path()?, &args),
        "photos.show" => app::launch_app("com.yuos.Photos", args["path"].as_str()).map_err(text),
        // Only the window does these.
        "places" => Ok(places()),
        "save" => edit::in_place(path()?, &args),
        "undo" => edit::undo(path()?),
        "trash" => trash::delete(path()?).map(|()| Value::Null).map_err(text),
        "restore" => restore(path()?),
        _ => Err(format!("There is no {name}.")),
    }
}

pub fn is_picture(path: &Path) -> bool {
    path.extension().and_then(|kind| kind.to_str()).is_some_and(|kind| KINDS.contains(&kind.to_lowercase().as_str()))
}

fn seconds(at: std::io::Result<SystemTime>) -> u64 {
    at.ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_secs())
}

fn named(path: &Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

/// The folders pictures are usually in, and those inside them that hold some.
fn places() -> Value {
    let home = gui::owner_home().unwrap_or_default();
    let own = |line: &str, name: &str| {
        let folder = line.strip_prefix(name)?.trim_matches('"').replace("$HOME", &home.to_string_lossy());
        Some(PathBuf::from(folder)).filter(|folder| folder.is_dir() && *folder != home)
    };
    let dirs = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let mut found = Vec::new();
    for kind in ["XDG_PICTURES_DIR=", "XDG_DOWNLOAD_DIR=", "XDG_DESKTOP_DIR="] {
        let Some(folder) = dirs.lines().find_map(|line| own(line, kind)) else { continue };
        let inside = if kind == "XDG_PICTURES_DIR=" { folders(&folder) } else { Vec::new() };
        found.push(json!({ "path": folder, "name": named(&folder), "kind": kind[4..kind.len() - 5].to_lowercase() }));
        found.extend(inside.into_iter().map(|path| json!({ "path": path, "name": named(&path), "kind": "folder" })));
    }
    json!(found)
}

fn folders(folder: &Path) -> Vec<PathBuf> {
    let mut inside: Vec<_> = entries(folder).into_iter().filter(|path| path.is_dir() && entries(path).iter().any(|path| is_picture(path))).collect();
    inside.sort();
    inside
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let read = fs::read_dir(folder).into_iter().flatten().flatten();
    read.map(|entry| entry.path()).filter(|path| !named(path).starts_with('.')).collect()
}

fn list(folder: &Path) -> Result<Value> {
    if !folder.is_dir() {
        return Err(format!("{} is not a folder.", folder.display()));
    }
    let pictures: Vec<_> = entries(folder).into_iter().filter(|path| path.is_file() && is_picture(path)).collect();
    let part = pictures.len().div_ceil(8).max(1);
    let mut items: Vec<Value> = thread::scope(|scope| {
        let parts: Vec<_> = pictures.chunks(part).map(|part| scope.spawn(|| part.iter().map(|path| item(path)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|part| part.join().unwrap_or_default()).collect()
    });
    items.sort_by_key(|item| std::cmp::Reverse(item["at"].as_u64()));
    Ok(json!({ "path": folder, "name": named(folder), "items": items }))
}

/// What a wall of pictures has to know about one, remembered until it changes.
fn item(path: &Path) -> Value {
    static KNOWN: Mutex<Option<HashMap<(PathBuf, u64), Value>>> = Mutex::new(None);
    let file = fs::metadata(path);
    let changed = file.as_ref().map_or(0, |file| seconds(file.modified()));
    let key = (path.to_owned(), changed);
    if let Some(known) = KNOWN.lock().ok().and_then(|known| known.as_ref()?.get(&key).cloned()) {
        return known;
    }
    let exif = exif(path);
    let (width, height) = size(path, exif.as_ref());
    let taken = exif.as_ref().and_then(taken).and_then(|taken| at(&taken));
    let item = json!({
        "path": path, "name": named(path), "width": width, "height": height,
        "size": file.map_or(0, |file| file.len()), "changed": changed, "at": taken.unwrap_or(changed),
    });
    if let Ok(mut known) = KNOWN.lock() {
        known.get_or_insert_default().insert(key, item.clone());
    }
    item
}

fn exif(path: &Path) -> Option<Exif> {
    exif::Reader::new().read_from_container(&mut BufReader::new(fs::File::open(path).ok()?)).ok()
}

/// How large it is when it is upright.
fn size(path: &Path, exif: Option<&Exif>) -> (u32, u32) {
    let read = ImageReader::open(path).and_then(|file| file.with_guessed_format()).ok();
    let (width, height) = read.and_then(|file| file.into_dimensions().ok()).unwrap_or((0, 0));
    let turned = exif.and_then(|exif| exif.get_field(Tag::Orientation, In::PRIMARY)?.value.get_uint(0)).is_some_and(|way| way >= 5);
    if turned { (height, width) } else { (width, height) }
}

fn taken(exif: &Exif) -> Option<String> {
    let field = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY).or_else(|| exif.get_field(Tag::DateTime, In::PRIMARY))?;
    Some(field.display_value().to_string())
}

/// Seconds since 1970 of `2026-12-25 20:15:00`, which cameras write without a time zone.
fn at(taken: &str) -> Option<u64> {
    let mut parts = taken.split(['-', ' ', ':']).map(|part| part.parse::<i64>().ok());
    let mut next = || parts.next().flatten();
    let (year, month, day, hour, minute, second) = (next()?, next()?, next()?, next()?, next()?, next()?);
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    u64::try_from(days * 86_400 + hour * 3600 + minute * 60 + second).ok()
}

fn info(path: &Path) -> Result<Value> {
    let file = fs::metadata(path).map_err(text)?;
    let exif = exif(path);
    let (width, height) = size(path, exif.as_ref());
    let said = |tag| {
        let field = exif.as_ref()?.get_field(tag, In::PRIMARY)?;
        Some(field.display_value().with_unit(exif.as_ref()?).to_string().replace('"', "")).filter(|said| !said.trim().is_empty())
    };
    let camera = said(Tag::Model).map(|model| match said(Tag::Make) {
        Some(make) if !model.starts_with(make.split(' ').next().unwrap_or_default()) => format!("{make} {model}"),
        _ => model,
    });
    let mut about = json!({
        "path": path, "name": named(path), "width": width, "height": height, "size": file.len(), "changed": seconds(file.modified()),
        "taken": exif.as_ref().and_then(taken), "camera": camera, "lens": said(Tag::LensModel), "exposure": said(Tag::ExposureTime),
        "aperture": said(Tag::FNumber), "iso": said(Tag::PhotographicSensitivity), "focal_length": said(Tag::FocalLength),
        "place": exif.as_ref().and_then(place),
    });
    if let Some(about) = about.as_object_mut() {
        about.retain(|_, value| !value.is_null());
    }
    Ok(about)
}

/// Where it was taken, as latitude and longitude.
fn place(exif: &Exif) -> Option<[f64; 2]> {
    let degrees = |tag, way, minus: &str| {
        let Field::Rational(parts) = &exif.get_field(tag, In::PRIMARY)?.value else { return None };
        let whole = parts.iter().zip([1.0, 60.0, 3600.0]).map(|(part, of)| part.to_f64() / of).sum::<f64>();
        let south = exif.get_field(way, In::PRIMARY)?.display_value().to_string().contains(minus);
        Some(if south { -whole } else { whole })
    };
    Some([degrees(Tag::GPSLatitude, Tag::GPSLatitudeRef, "S")?, degrees(Tag::GPSLongitude, Tag::GPSLongitudeRef, "W")?])
}

/// Takes the one that was deleted last back out of the trash.
fn restore(path: &Path) -> Result<Value> {
    let all = trash::os_limited::list().map_err(text)?;
    let last = all.into_iter().filter(|item| item.original_path() == path).max_by_key(|item| item.time_deleted);
    trash::os_limited::restore_all([last.ok_or("It is not in the trash anymore.")?]).map_err(text)?;
    Ok(Value::Null)
}
