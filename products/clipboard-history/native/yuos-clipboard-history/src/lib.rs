//! What was copied. Each thing is a file that is named by what is in it and dated by when it was last copied.

use std::{
    cmp::Reverse,
    env,
    fs::{self, DirBuilder, File},
    io,
    os::unix::{fs::DirBuilderExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use yuos_tools::{Result, decoded, text};

pub const TOOLS: &[&str] = &["clipboard.history"];

/// How many things are kept, how large all of them may be, and one of them.
const KEPT: usize = 300;
const ROOM: u64 = 300 << 20;
const LARGEST: usize = 20 << 20;
/// How much of a text is shown.
const SHOWN: usize = 2000;

const PICTURES: [(&str, &str); 6] =
    [("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp"), ("image/gif", "gif"), ("image/svg+xml", "svg"), ("image/bmp", "bmp")];

pub fn answer(name: &str, args: Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "clipboard.history" => history(&said("query").to_lowercase(), args["limit"].as_u64().unwrap_or(20) as usize),
        // Only the window does these.
        "clips" => Ok(clips()?.iter().map(Clip::about).collect()),
        "use" => clip(said("id"))?.copy(),
        "remove" => fs::remove_file(clip(said("id"))?.file).map(|()| Value::Null).map_err(text),
        "clear" => clips()?.iter().try_for_each(|clip| fs::remove_file(&clip.file)).map(|()| Value::Null).map_err(text),
        _ => Err(format!("There is no {name}.")),
    }
}

struct Clip {
    file: PathBuf,
    /// How the file's name ends: `txt`, `uris` for files, or that of a picture.
    kind: String,
    size: u64,
    at: SystemTime,
}

fn folder() -> Result<PathBuf> {
    // What watches the clipboard isn't started as an App, so nothing tells it where the App keeps things.
    let own = env::var_os("YUOS_DATA_DIR").map(PathBuf::from);
    let own = own.or_else(|| Some(Path::new(&env::var_os("HOME")?).join(".local/share/yuos/apps/yuos-clipboard-history")));
    let folder = own.ok_or("The owner's home is not known.")?.join("copied");
    DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(text)?;
    Ok(folder)
}

/// When something was last copied or removed.
pub fn changed() -> Option<SystemTime> {
    fs::metadata(folder().ok()?).ok()?.modified().ok()
}

/// Newest first.
fn clips() -> Result<Vec<Clip>> {
    let read = |entry: fs::DirEntry| {
        let (file, about) = (entry.path(), entry.metadata().ok()?);
        let kind = file.extension()?.to_str()?.to_owned();
        Some(Clip { kind, size: about.len(), at: about.modified().ok()?, file })
    };
    let mut clips: Vec<_> = fs::read_dir(folder()?).map_err(text)?.flatten().filter_map(read).filter(|clip| clip.kind != "new").collect();
    clips.sort_by_key(|clip| Reverse(clip.at));
    Ok(clips)
}

fn clip(id: &str) -> Result<Clip> {
    clips()?.into_iter().find(|clip| clip.id() == id).ok_or_else(|| "This is no longer in the history.".into())
}

impl Clip {
    fn id(&self) -> &str {
        self.file.file_name().and_then(|name| name.to_str()).unwrap_or_default()
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&fs::read(&self.file).unwrap_or_default()).into_owned()
    }

    fn files(&self) -> Vec<String> {
        self.text().lines().filter_map(|line| line.strip_prefix("file://")).map(decoded).collect()
    }

    fn about(&self) -> Value {
        let at = self.at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64);
        let mut about = json!({ "id": self.id(), "at": at });
        match self.kind.as_str() {
            "txt" => about["text"] = self.text().chars().take(SHOWN).collect::<String>().into(),
            "uris" => about["files"] = json!(self.files()),
            _ => about["picture"] = json!(self.file),
        }
        about
    }

    /// Puts it back on the clipboard. The watcher sees that and dates it anew.
    fn copy(&self) -> Result<Value> {
        let kind = match self.kind.as_str() {
            "txt" => "text/plain",
            "uris" => "text/uri-list",
            kind => PICTURES.iter().find(|(_, own)| *own == kind).map_or("image/png", |(kind, _)| kind),
        };
        let file = File::open(&self.file).map_err(text)?;
        let done = Command::new("wl-copy").args(["--type", kind]).stdin(file).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if done.map_err(text)?.success() { Ok(Value::Null) } else { Err("The clipboard could not be reached.".into()) }
    }
}

/// For Yu: texts and the names of files, by a part of them.
fn history(query: &str, limit: usize) -> Result<Value> {
    let entry = |clip: &Clip| {
        let (kind, said) = match clip.kind.as_str() {
            "txt" => ("text", clip.text()),
            "uris" => ("files", clip.files().join("\n")),
            _ => return None,
        };
        let minutes = clip.at.elapsed().unwrap_or_default().as_secs() / 60;
        let shown = || said.chars().take(SHOWN).collect::<String>();
        said.to_lowercase().contains(query).then(|| json!({ "kind": kind, "minutes_ago": minutes, "text": shown() }))
    };
    Ok(json!({ "entries": clips()?.iter().filter_map(entry).take(limit).collect::<Vec<_>>() }))
}

// ---- What watches the clipboard

/// Remembers everything that is copied from now on.
pub fn watch() -> Result<()> {
    let own = env::current_exe().map_err(text)?;
    Err(text(Command::new("wl-paste").arg("--watch").arg(own).arg("--remember").exec()))
}

fn paste(args: &[&str]) -> Result<Vec<u8>> {
    let done = Command::new("wl-paste").args(args).stdin(Stdio::null()).output().map_err(text)?;
    if done.status.success() { Ok(done.stdout) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()) }
}

/// Remembers what is on the clipboard now.
pub fn remember() -> Result<()> {
    // The watcher hands over a copy of its own. `wl-copy` answers nobody else before that is read.
    io::copy(&mut io::stdin(), &mut io::sink()).map_err(text)?;
    // An empty clipboard is no mistake.
    let Ok(offered) = paste(&["--list-types"]) else { return Ok(()) };
    let offered = String::from_utf8_lossy(&offered);
    let has = |kind: &str| offered.lines().any(|own| own == kind);
    // Passwords ask not to be remembered.
    if has("x-kde-passwordManagerHint") {
        return Ok(());
    }
    let (kind, ending) = if has("text/uri-list") {
        ("text/uri-list", "uris")
    } else if ["text/plain", "text/plain;charset=utf-8", "UTF8_STRING", "STRING"].into_iter().any(has) {
        ("text", "txt")
    } else if let Some(picture) = PICTURES.into_iter().find(|(kind, _)| has(kind)) {
        picture
    } else {
        return Ok(());
    };
    let copied = paste(&["--no-newline", "--type", kind])?;
    if copied.trim_ascii().is_empty() || copied.len() > LARGEST {
        return Ok(());
    }
    let ending = if ending == "uris" && !copied.starts_with(b"file://") { "txt" } else { ending };
    let named = folder()?.join(format!("{:x}", Sha256::digest(&copied)));
    let new = named.with_extension("new");
    fs::write(&new, copied).and_then(|()| fs::rename(&new, named.with_extension(ending))).map_err(text)?;

    let mut room = ROOM;
    for (at, clip) in clips()?.iter().enumerate() {
        match room.checked_sub(clip.size).filter(|_| at < KEPT) {
            Some(left) => room = left,
            None => fs::remove_file(&clip.file).map_err(text)?,
        }
    }
    Ok(())
}
