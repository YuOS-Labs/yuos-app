//! Changes to a picture: it is made upright, then turned, flipped, cropped, and at last resized.

use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    io::{BufWriter, Cursor, Write},
    path::{Path, PathBuf},
};

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader,
    codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder},
    imageops::FilterType,
    metadata::Orientation,
};
use serde_json::{Value, json};
use yuos_sdk::app;
use yuos_tools::{Result, text};

struct Picture {
    pixels: DynamicImage,
    exif: Option<Vec<u8>>,
    colours: Option<Vec<u8>>,
}

fn open(path: &Path) -> Result<Picture> {
    let file = ImageReader::open(path).and_then(|file| file.with_guessed_format()).map_err(text)?;
    let mut decoder = file.into_decoder().map_err(text)?;
    let way = decoder.orientation().map_err(text)?;
    let mut exif = decoder.exif_metadata().ok().flatten();
    let colours = decoder.icc_profile().ok().flatten();
    let mut pixels = DynamicImage::from_decoder(decoder).map_err(text)?;
    pixels.apply_orientation(way);
    // It is upright now, and must not be turned again.
    if let Some(exif) = &mut exif {
        let _ = Orientation::remove_from_exif_chunk(exif);
    }
    Ok(Picture { pixels, exif, colours })
}

fn changed(mut picture: Picture, args: &Value) -> Result<Picture> {
    let pixels = &mut picture.pixels;
    *pixels = match args["turn"].as_i64().unwrap_or(0).rem_euclid(360) {
        0 => std::mem::take(pixels),
        90 => pixels.rotate90(),
        180 => pixels.rotate180(),
        270 => pixels.rotate270(),
        _ => return Err("turn is 90, 180 or 270 degrees.".into()),
    };
    *pixels = match args["flip"].as_str() {
        Some("horizontal") => pixels.fliph(),
        Some("vertical") => pixels.flipv(),
        _ => std::mem::take(pixels),
    };
    if let Some(area) = args["crop"].as_object() {
        let side = |name: &str| area.get(name).and_then(Value::as_f64).map(|side| side.max(0.0).round() as u32);
        let (Some(x), Some(y), Some(width), Some(height)) = (side("x"), side("y"), side("width"), side("height")) else {
            return Err("crop has x, y, width and height in pixels.".into());
        };
        if width == 0 || height == 0 || x >= pixels.width() || y >= pixels.height() {
            return Err("crop lies outside the picture.".into());
        }
        *pixels = pixels.crop_imm(x, y, width, height);
    }
    let limit = |name: &str| args[name].as_u64().map(|side| side.clamp(1, 30_000) as u32);
    if let (width, height) = (limit("width"), limit("height"))
        && (width.is_some() || height.is_some())
    {
        *pixels = pixels.resize(width.unwrap_or(u32::MAX), height.unwrap_or(u32::MAX), FilterType::Lanczos3);
    }
    Ok(picture)
}

fn save(picture: &Picture, path: &Path, quality: u8) -> Result<()> {
    let format = ImageFormat::from_path(path).map_err(text)?;
    let mut bytes = Vec::new();
    match format {
        ImageFormat::Jpeg => encode(picture, JpegEncoder::new_with_quality(&mut bytes, quality), true)?,
        ImageFormat::Png => encode(picture, PngEncoder::new(&mut bytes), false)?,
        ImageFormat::WebP => encode(picture, WebPEncoder::new_lossless(&mut bytes), false)?,
        _ => picture.pixels.write_to(&mut Cursor::new(&mut bytes), format).map_err(text)?,
    }
    // Whole or not at all: the picture that is there is only replaced by a finished one.
    let part = path.with_file_name(format!(".{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
    let mut file = BufWriter::new(fs::File::create(&part).map_err(text)?);
    file.write_all(&bytes).and_then(|()| file.flush()).and_then(|()| fs::rename(&part, path)).map_err(text)
}

fn encode(picture: &Picture, mut encoder: impl ImageEncoder, plain: bool) -> Result<()> {
    if let Some(exif) = &picture.exif {
        let _ = encoder.set_exif_metadata(exif.clone());
    }
    if let Some(colours) = &picture.colours {
        let _ = encoder.set_icc_profile(colours.clone());
    }
    let whole = if plain { DynamicImage::from(picture.pixels.to_rgb8()) } else { picture.pixels.clone() };
    whole.write_with_encoder(encoder).map_err(text)
}

fn quality(args: &Value) -> u8 {
    args["quality"].as_u64().map_or(92, |quality| quality.clamp(1, 100) as u8)
}

/// Leaves the picture as it is.
pub fn to_new(path: &Path, args: &Value) -> Result<Value> {
    let output = args["output"].as_str().map(Path::new).ok_or("output is missing")?;
    if output.exists() {
        return Err(format!("{} is already there.", output.display()));
    }
    let picture = changed(open(path)?, args)?;
    save(&picture, output, quality(args))?;
    let size = fs::metadata(output).map_err(text)?.len();
    Ok(json!({ "path": output, "width": picture.pixels.width(), "height": picture.pixels.height(), "size": size }))
}

fn kept(path: &Path) -> Result<PathBuf> {
    let folder = app::data_dir().map_err(text)?.join("before");
    fs::create_dir_all(&folder).map_err(text)?;
    Ok(folder.join(hashed(&path)))
}

/// The picture as it was stays aside, so that this can be undone.
pub fn in_place(path: &Path, args: &Value) -> Result<Value> {
    let picture = changed(open(path)?, args)?;
    fs::copy(path, kept(path)?).map_err(text)?;
    save(&picture, path, quality(args))?;
    Ok(Value::Null)
}

pub fn undo(path: &Path) -> Result<Value> {
    let before = kept(path)?;
    fs::copy(&before, path).map_err(text)?;
    fs::remove_file(before).map_err(text)?;
    Ok(Value::Null)
}

fn hashed(what: &impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A small JPEG, or PNG where it has to be see-through. `changed` is part of its name.
pub fn thumbnail(path: &Path, side: u32, changed: u64) -> Result<(&'static str, Vec<u8>)> {
    let folder = app::data_dir().map_err(text)?.join("small");
    fs::create_dir_all(&folder).map_err(text)?;
    let kept = folder.join(hashed(&(path, side, changed)));
    let kind = |bytes: &[u8]| if bytes.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" };
    if let Ok(bytes) = fs::read(&kept) {
        return Ok((kind(&bytes), bytes));
    }
    let small = open(path)?.pixels.thumbnail(side, side);
    let mut bytes = Vec::new();
    if small.color().has_alpha() {
        small.write_with_encoder(PngEncoder::new(&mut bytes)).map_err(text)?;
    } else {
        small.to_rgb8().write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 84)).map_err(text)?;
    }
    let _ = fs::write(kept, &bytes);
    Ok((kind(&bytes), bytes))
}
