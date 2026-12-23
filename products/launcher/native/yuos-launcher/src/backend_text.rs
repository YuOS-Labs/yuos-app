// SPDX-License-Identifier: GPL-3.0-only

//! The launcher backend is an OS service that writes its labels in English.
//! The known ones are translated here; file names, window titles and all other
//! text is shown as received.

use pop_launcher::{ContextOption, SearchResult};

use crate::fl;

pub fn localize_result(result: &mut SearchResult) {
    // The text about an App starts with where it is installed. For a window it
    // is in `name`, because `description` is the window's title.
    let about = if result.window.is_some() {
        &mut result.name
    } else {
        &mut result.description
    };
    if let Some(text) = app_text(about) {
        *about = text;
        return;
    }

    let (name, description) = match result.description.as_str() {
        "Silence and unsilence the default audio sink" => {
            (fl!("volume-mute"), fl!("volume-mute", "desc"))
        }
        "Raise volume 5%" => (fl!("volume-up"), fl!("volume-up", "desc")),
        "Lower volume 5%" => (fl!("volume-down"), fl!("volume-down", "desc")),
        "Suspend the system" => (fl!("session-suspend"), fl!("session-suspend", "desc")),
        "Shut down the system" => (fl!("session-power-off"), fl!("session-power-off", "desc")),
        "Lock the screen" => (fl!("session-lock"), fl!("session-lock", "desc")),
        "Log out to the login screen" => (fl!("session-log-out"), fl!("session-log-out", "desc")),
        "Reboot into BIOS" => (fl!("session-bios"), fl!("session-bios", "desc")),
        "Reboot the system" => (fl!("session-restart"), fl!("session-restart", "desc")),
        "Use NVIDIA GPU for display and applications" => {
            (fl!("graphics-nvidia"), fl!("graphics-nvidia", "desc"))
        }
        "Use integrated GPU for display; discrete for CUDA / OpenCL" => {
            (fl!("graphics-compute"), fl!("graphics-compute", "desc"))
        }
        "Use integrated GPU for display and applications" => (
            fl!("graphics-integrated"),
            fl!("graphics-integrated", "desc"),
        ),
        "Use integrated GPU for display; applications may request discrete" => {
            (fl!("graphics-hybrid"), fl!("graphics-hybrid", "desc"))
        }
        "Syntax: docs <query>\nExample: docs season report 2025" => {
            (fl!("help-documents"), fl!("help-documents", "desc"))
        }
        "Syntax: recent <filename>\nExample: recent my-document.odt" => {
            (fl!("help-recent"), fl!("help-recent", "desc"))
        }
        "Syntax: find <filename>\nExample: find my-document.odt" => {
            (fl!("help-find"), fl!("help-find", "desc"))
        }
        "Syntax: { / | ~/ }\nExample: ~/Documents" => {
            (fl!("help-files"), fl!("help-files", "desc"))
        }
        "Syntax: { run | t: | : } <command>\nExample: run sudo apt update" => {
            (fl!("help-terminal"), fl!("help-terminal", "desc"))
        }
        "Syntax: { ddg | google | ... } <keywords>\nExample: ddg how to install YuOS" => {
            (fl!("help-web"), fl!("help-web", "desc"))
        }
        "Syntax: = <expression>\nExample: = 10 J / (196x^2) = 4 kW/s" => {
            (fl!("help-calculator"), fl!("help-calculator", "desc"))
        }
        "run command in terminal" => (result.name.clone(), fl!("run-in-terminal")),
        "No matches" => (fl!("documents-no-results"), fl!("documents-no-matches")),
        description => {
            let name = match result.name.as_str() {
                "docs: no results" => fl!("documents-no-results"),
                "docs: error" => fl!("documents-error"),
                "qalc command is not installed" => fl!("calculator-missing"),
                "fdfind command is not installed" => fl!("find-missing"),
                name if description.starts_with("http") => web_text(name),
                _ => return,
            };
            (name, description.to_owned())
        }
    };
    result.name = name;
    result.description = description;
}

pub fn localize_option(option: &mut ContextOption) {
    option.name = match option.name.as_str() {
        "Qalculate! Manual" => fl!("calculator-manual"),
        "Launch Using Integrated Graphics Card" => fl!("launch-integrated-gpu"),
        "Launch Using Discrete Graphics Card" => fl!("launch-discrete-gpu"),
        name => match name.strip_prefix("Launch using ") {
            Some(gpu) => match gpu.strip_suffix(" (default)") {
                Some(gpu) => fl!("launch-default-gpu", gpu = gpu),
                None => fl!("launch-gpu", gpu = gpu),
            },
            None => return,
        },
    };
}

fn app_text(text: &str) -> Option<String> {
    let (source, comment) = match text.split_once(" - ") {
        Some((source, comment)) => (source, Some(comment)),
        None => (text, None),
    };
    let source = match source {
        "Local" => fl!("source-local"),
        "System" => fl!("source-system"),
        "Local (System)" => fl!("source-system-wide", name = fl!("source-local")),
        "Nix (System)" => fl!("source-system-wide", name = "Nix"),
        "Flatpak (System)" => fl!("source-system-wide", name = "Flatpak"),
        "Snap (System)" => fl!("source-system-wide", name = "Snap"),
        _ => return None,
    };
    Some(match comment {
        Some(comment) => format!("{source} - {comment}"),
        None => source,
    })
}

/// `Images: cats` for a web search.
fn web_text(name: &str) -> String {
    let Some((site, query)) = name.split_once(": ") else {
        return name.to_owned();
    };
    let site = match site {
        "Search" => fl!("web-search"),
        "Images" => fl!("web-images"),
        "Maps" => fl!("web-maps"),
        "News" => fl!("web-news"),
        "Open Website" => fl!("web-open"),
        _ => site.to_owned(),
    };
    fl!("web-query", site = site, query = query)
}
