//! What takes up space, and the drives it is on.

mod drives;
mod usage;

use serde_json::{Value, json};
use yuos_tools::Result;

pub use drives::Say;

pub const TOOLS: &[&str] = &["disks.usage"];

/// The tools for Yu. The drives themselves are Storage Manager's.
pub fn answer(name: &str, args: Value) -> Result<Value> {
    match name {
        "disks.usage" => usage::summary(args["path"].as_str().unwrap_or_default(), args["limit"].as_u64().unwrap_or(20) as usize),
        _ => Err(format!("There is no {name}.")),
    }
}

/// What the window can do besides. `say` tells it how far something is.
pub fn in_window(name: &str, args: Value, say: Say) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "home" => Ok(json!(yuos_sdk::gui::owner_home().ok_or("The owner's home is not known.")?)),
        "drives" => drives::list(),
        "scan" => usage::scan(said("path"), say),
        "level" => usage::level(said("path")),
        "discard" => usage::discard(said("path")),
        "mount" => drives::mount(said("block")),
        "unlock" => drives::unlock(said("block"), said("password")),
        "eject" => drives::eject(said("block")),
        "format" => drives::format(said("block"), said("kind"), said("label"), args["whole"] == true),
        "attach" => drives::attach(said("path")),
        "write" => drives::write(said("path"), said("block"), say),
        _ => answer(name, args),
    }
}
