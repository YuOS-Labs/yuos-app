//! Pages from a scanner, and the documents they become.

mod pdf;

use std::{
    fs,
    io::{BufRead, BufReader, Cursor},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use image::{DynamicImage, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use yuos_sdk::app;
use yuos_tools::{Result, text};

pub const TOOLS: &[&str] = &["scanner.scan"];

/// Tells the window something by itself.
pub type Say = fn(&str, &Value);

pub fn answer(name: &str, _: Value) -> Result<Value> {
    match name {
        // The owner puts the paper in, looks at the page and saves it.
        "scanner.scan" => app::launch_app("com.yuos.Scanner", Some("yuos-app://yuos-scanner/scan")).map_err(text),
        _ => Err(format!("There is no {name}.")),
    }
}

pub fn in_window(name: &str, args: Value, say: Say) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "scanners" => scanners(),
        "abilities" => abilities(said("scanner")),
        "scan" => scan(&args, say),
        "stop" => stop(),
        "turn" => turn(Path::new(said("path"))),
        "save" => save(&args),
        "clear" => fs::remove_dir_all(folder()?).map(|()| Value::Null).map_err(text),
        _ => answer(name, args),
    }
}

fn folder() -> Result<PathBuf> {
    let folder = app::data_dir().map_err(text)?.join("pages");
    fs::create_dir_all(&folder).map_err(text)?;
    Ok(folder)
}

// ---- The scanner, through SANE

fn scanners() -> Result<Value> {
    let done = Command::new("scanimage").args(["-f", "%d\t%v\t%m%n"]).output().map_err(|error| format!("scanimage: {error}"))?;
    let named = |line: &str| {
        let [id, maker, model] = line.split('\t').collect::<Vec<_>>()[..] else { return None };
        // Cameras are listed as well.
        (!id.starts_with("v4l:")).then(|| json!({ "id": id, "name": if model.starts_with(maker) || maker == "Noname" { model.to_owned() } else { format!("{maker} {model}") } }))
    };
    Ok(String::from_utf8_lossy(&done.stdout).lines().filter_map(named).collect())
}

/// The choices of one option, as `scanimage` lists them: `--source Flatbed|ADF [Flatbed]`.
fn choices(help: &str, option: &str) -> Vec<String> {
    let line = help.lines().find_map(|line| line.trim().strip_prefix(option));
    let listed = line.map(|line| line.split(" [").next().unwrap_or_default().trim()).unwrap_or_default();
    listed.split('|').filter(|choice| !choice.is_empty()).map(str::to_owned).collect()
}

fn abilities(scanner: &str) -> Result<Value> {
    let done = Command::new("scanimage").args(["-d", scanner, "-A"]).output().map_err(text)?;
    let help = String::from_utf8_lossy(&done.stdout);
    if help.is_empty() {
        return Err("The scanner doesn't answer.".into());
    }
    Ok(json!({ "sources": choices(&help, "--source "), "modes": choices(&help, "--mode ") }))
}

static RUNNING: Mutex<Option<Child>> = Mutex::new(None);

fn stop() -> Result<Value> {
    if let Some(running) = RUNNING.lock().map_err(text)?.as_mut() {
        running.kill().map_err(text)?;
    }
    Ok(Value::Null)
}

/// One page, or all that are in the feeder.
fn scan(args: &Value, say: Say) -> Result<Value> {
    let said = |name: &str| args[name].as_str().filter(|said| !said.is_empty());
    let feeder = said("source").is_some_and(|source| source.contains("ADF") || source.contains("Feeder") || source.contains("Duplex"));
    let turn = SystemTime::now().duration_since(UNIX_EPOCH).map_err(text)?.as_millis();
    let folder = folder()?;
    let mut command = Command::new("scanimage");
    command.args(["-d", said("scanner").ok_or("Choose a scanner.")?, "--progress", "--format=png"]);
    command.arg(format!("--resolution={}", args["resolution"].as_u64().unwrap_or(300)));
    for (option, value) in [("--mode", said("mode")), ("--source", said("source"))] {
        if let Some(value) = value {
            command.arg(format!("{option}={value}"));
        }
    }
    command.arg(format!("--batch={}/{turn}-%03d.png", folder.display()));
    if !feeder {
        command.arg("--batch-count=1");
    }
    let mut child = command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(text)?;
    let heard = child.stderr.take().ok_or("The scanner doesn't answer.")?;
    *RUNNING.lock().map_err(text)? = Some(child);
    let mut last = String::new();
    for part in BufReader::new(heard).split(b'\r').flatten() {
        let part = String::from_utf8_lossy(&part).into_owned();
        for line in part.lines() {
            match line.trim().strip_prefix("Progress: ").and_then(|now| now.trim_end_matches('%').parse::<f64>().ok()) {
                Some(now) => say("scanning", &json!(now)),
                None if line.starts_with("scanimage:") => last = line.trim_start_matches("scanimage:").trim().to_owned(),
                None => {}
            }
        }
    }
    if let Some(mut child) = RUNNING.lock().map_err(text)?.take() {
        child.wait().map_err(text)?;
    }
    let mut pages: Vec<_> = fs::read_dir(&folder).map_err(text)?.flatten().map(|entry| entry.path()).collect();
    pages.retain(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&turn.to_string())) && path.extension().is_some_and(|kind| kind == "png"));
    pages.sort();
    if pages.is_empty() {
        return Err(if last.is_empty() || last.contains("terminated") { "stopped".into() } else { last });
    }
    pages.iter().map(|path| page(path)).collect()
}

fn page(path: &Path) -> Result<Value> {
    let (width, height) = image::image_dimensions(path).map_err(text)?;
    Ok(json!({ "path": path, "width": width, "height": height, "version": SystemTime::now().duration_since(UNIX_EPOCH).map_err(text)?.as_millis() as u64 }))
}

fn turn(path: &Path) -> Result<Value> {
    ImageReader::open(path).map_err(text)?.decode().map_err(text)?.rotate90().save(path).map_err(text)?;
    page(path)
}

// ---- Saving

fn jpeg(picture: &DynamicImage) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(Cursor::new(&mut bytes), 85);
    if picture.color().has_color() { picture.to_rgb8().write_with_encoder(encoder) } else { picture.to_luma8().write_with_encoder(encoder) }.map_err(text)?;
    Ok(bytes)
}

/// Every page in one PDF, or each as a picture of its own.
fn save(args: &Value) -> Result<Value> {
    let output = Path::new(args["output"].as_str().ok_or("output is missing")?);
    let resolution = args["resolution"].as_u64().unwrap_or(300) as f64;
    let pages: Vec<_> = args["pages"].as_array().ok_or("pages is a list")?.iter().filter_map(Value::as_str).collect();
    let read = |path: &str| ImageReader::open(path).map_err(text)?.decode().map_err(text);
    if output.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("pdf")) {
        let mut document = pdf::Document::default();
        for path in pages {
            let picture = read(path)?;
            document.add(&jpeg(&picture)?, picture.width(), picture.height(), picture.color().has_color(), resolution);
        }
        fs::write(output, document.finish()).map_err(text)?;
        return Ok(Value::Null);
    }
    let format = ImageFormat::from_path(output).map_err(text)?;
    let (stem, kind) = (output.file_stem().unwrap_or_default().to_string_lossy(), output.extension().unwrap_or_default().to_string_lossy());
    let many = pages.len() > 1;
    for (index, path) in pages.into_iter().enumerate() {
        let own = if many { output.with_file_name(format!("{stem} {}.{kind}", index + 1)) } else { output.to_owned() };
        let picture = read(path)?;
        if format == ImageFormat::Jpeg { fs::write(own, jpeg(&picture)?).map_err(text)? } else { picture.save(own).map_err(text)? }
    }
    Ok(Value::Null)
}
