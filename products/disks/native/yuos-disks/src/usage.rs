//! How much every folder holds.

use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
    time::Duration,
};

use rayon::prelude::*;
use serde_json::{Value, json};
use yuos_tools::{Result, text};

use crate::Say;

/// Files smaller than this only count towards their folder.
const NOTED: u64 = 1 << 20;

struct Node {
    name: String,
    size: u64,
    folder: bool,
    inside: Vec<Node>,
}

/// How far the scan is, and whether a newer one has taken its place.
#[derive(Default)]
struct Progress {
    files: AtomicU64,
    size: AtomicU64,
    old: AtomicBool,
}

static TREE: Mutex<Option<(PathBuf, Node)>> = Mutex::new(None);
static RUNNING: Mutex<Option<std::sync::Arc<Progress>>> = Mutex::new(None);

fn measure(folder: &Path, name: String, device: u64, progress: &Progress) -> Node {
    let (mut size, mut inside, mut folders) = (0, Vec::new(), Vec::new());
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        // A link holds nothing itself.
        let Ok(about) = entry.metadata() else { continue };
        if progress.old.load(Relaxed) || about.dev() != device {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if about.is_dir() {
            folders.push((entry.path(), name));
            continue;
        }
        // One file with several names is shared between them.
        let own = about.blocks() * 512 / about.nlink().max(1);
        size += own;
        progress.files.fetch_add(1, Relaxed);
        progress.size.fetch_add(own, Relaxed);
        if own >= NOTED {
            inside.push(Node { name, size: own, folder: false, inside: Vec::new() });
        }
    }
    let folders: Vec<_> = folders.into_par_iter().map(|(path, name)| measure(&path, name, device, progress)).collect();
    size += folders.iter().map(|node| node.size).sum::<u64>();
    inside.extend(folders.into_iter().filter(|node| node.size > 0));
    inside.sort_by_key(|node| std::cmp::Reverse(node.size));
    Node { name, size, folder: true, inside }
}

fn whole(path: &str, progress: &Progress) -> Result<(PathBuf, Node)> {
    let root = fs::canonicalize(path).map_err(text)?;
    let device = fs::metadata(&root).map_err(text)?.dev();
    let name = root.file_name().map_or_else(|| "/".into(), |name| name.to_string_lossy().into_owned());
    let node = measure(&root, name, device, progress);
    Ok((root, node))
}

pub fn scan(path: &str, say: Say) -> Result<Value> {
    let progress = std::sync::Arc::new(Progress::default());
    if let Some(before) = RUNNING.lock().map_err(text)?.replace(progress.clone()) {
        before.old.store(true, Relaxed);
    }
    let done = AtomicBool::new(false);
    let found = thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Relaxed) && !progress.old.load(Relaxed) {
                say("scanning", &json!({ "path": path, "files": progress.files.load(Relaxed), "size": progress.size.load(Relaxed) }));
                thread::sleep(Duration::from_millis(100));
            }
        });
        let found = whole(path, &progress);
        done.store(true, Relaxed);
        found
    })?;
    if progress.old.load(Relaxed) {
        return Err("stopped".into());
    }
    *TREE.lock().map_err(text)? = Some(found);
    level(path)
}

fn find<'a>(node: &'a Node, way: &Path) -> Option<&'a Node> {
    way.iter().try_fold(node, |node, name| node.inside.iter().find(|inside| name == inside.name.as_str()))
}

/// A folder and what is in it, five deep, without what is too small to see.
pub fn level(path: &str) -> Result<Value> {
    fn shown(node: &Node, path: &Path, least: u64, deep: u8) -> Value {
        let inside: Vec<_> = match deep {
            0 => Vec::new(),
            _ => node.inside.iter().take_while(|inside| inside.size >= least).map(|inside| shown(inside, &path.join(&inside.name), least, deep - 1)).collect(),
        };
        json!({ "name": node.name, "path": path, "size": node.size, "folder": node.folder, "inside": inside })
    }
    let tree = TREE.lock().map_err(text)?;
    let (root, node) = tree.as_ref().ok_or("Nothing was measured yet.")?;
    let path = fs::canonicalize(path).map_err(text)?;
    let way = path.strip_prefix(root).map_err(|_| "That was not measured.")?;
    let node = find(node, way).ok_or("That was not measured.")?;
    Ok(shown(node, &path, (node.size / 400).max(1), 5))
}

/// Moves it to the trash, and takes it off everything it was in.
pub fn discard(path: &str) -> Result<Value> {
    fn take(node: &mut Node, way: &[&std::ffi::OsStr]) -> u64 {
        let [first, rest @ ..] = way else { return 0 };
        let Some(at) = node.inside.iter().position(|inside| *first == inside.name.as_str()) else { return 0 };
        let size = if rest.is_empty() { node.inside.remove(at).size } else { take(&mut node.inside[at], rest) };
        node.size -= size;
        size
    }
    trash::delete(path).map_err(text)?;
    if let Some((root, node)) = TREE.lock().map_err(text)?.as_mut()
        && let Ok(way) = Path::new(path).strip_prefix(root)
    {
        take(node, &way.iter().collect::<Vec<_>>());
    }
    Ok(Value::Null)
}

/// The same for Yu, in one answer.
pub fn summary(path: &str, limit: usize) -> Result<Value> {
    fn files<'a>(node: &'a Node, path: PathBuf, found: &mut Vec<(u64, PathBuf)>) {
        for inside in &node.inside {
            let path = path.join(&inside.name);
            if inside.folder { files(inside, path, found) } else { found.push((inside.size, path)) }
        }
    }
    let limit = limit.clamp(1, 100);
    let (root, node) = whole(path, &Progress::default())?;
    let mut largest = Vec::new();
    files(&node, root.clone(), &mut largest);
    largest.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    let inside: Vec<_> = node.inside.iter().take(limit).map(|inside| json!({ "path": root.join(&inside.name), "size": inside.size, "folder": inside.folder })).collect();
    let largest: Vec<_> = largest.into_iter().take(limit).map(|(size, path)| json!({ "path": path, "size": size })).collect();
    Ok(json!({ "path": root, "size": node.size, "inside": inside, "largest_files": largest }))
}
