//! The fonts that are installed, and characters by their names.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};
use yuos_sdk::gui;
use yuos_tools::{Result, text};

pub const TOOLS: &[&str] = &["fonts.list"];

pub fn answer(name: &str, args: Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "fonts.list" => list(said("query"), said("text")),
        // Only the window does these.
        "families" => Ok(families(&[])?.into_values().map(|family| family.about()).collect()),
        "characters" => characters(said("path")),
        "names" => names(said("text")),
        "read" => read(said("path")),
        "install" => install(Path::new(said("path"))),
        "remove" => remove(args["paths"].as_array().ok_or("paths is a list")?),
        _ => Err(format!("There is no {name}.")),
    }
}

struct Family {
    name: String,
    /// What it is called in its own language.
    own: String,
    languages: BTreeSet<String>,
    even: bool,
    styles: Vec<Style>,
}

struct Style {
    name: String,
    file: PathBuf,
    weight: u32,
    slanted: bool,
    variable: bool,
}

impl Family {
    fn about(&self) -> Value {
        let own = own_folder();
        let styles: Vec<_> = self
            .styles
            .iter()
            .map(|style| json!({ "name": style.name, "file": style.file, "weight": style.weight, "slanted": style.slanted }))
            .collect();
        json!({
            "name": self.name, "own": self.own, "languages": self.languages, "even": self.even, "styles": styles,
            "variable": self.styles.iter().any(|style| style.variable),
            "mine": self.styles.iter().all(|style| own.as_ref().is_some_and(|own| style.file.starts_with(own))),
        })
    }
}

fn own_folder() -> Option<PathBuf> {
    Some(gui::owner_home()?.join(".local/share/fonts"))
}

fn run(program: &str, args: &[&str]) -> Result<String> {
    let done = Command::new(program).args(args).output().map_err(|error| format!("{program}: {error}"))?;
    if done.status.success() { Ok(String::from_utf8_lossy(&done.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()) }
}

const FIELDS: &str = "%{family}\t%{familylang}\t%{style[0]}\t%{file}\t%{weight}\t%{slant}\t%{variable}\t%{spacing}\t%{lang}\n";

/// Fontconfig counts weights from 0 to 210, everyone else from 100 to 900.
fn weight(counted: f64) -> u32 {
    const STEPS: [(f64, f64); 9] =
        [(0.0, 100.0), (40.0, 200.0), (50.0, 300.0), (80.0, 400.0), (100.0, 500.0), (180.0, 600.0), (200.0, 700.0), (205.0, 800.0), (210.0, 900.0)];
    let at = STEPS.iter().position(|(own, _)| counted <= *own).unwrap_or(STEPS.len() - 1);
    let (Some(before), after) = (at.checked_sub(1).map(|before| STEPS[before]), STEPS[at]) else { return 100 };
    let share = (counted - before.0) / (after.0 - before.0);
    (before.1 + share.min(1.0) * (after.1 - before.1)).round() as u32
}

fn families(which: &[&str]) -> Result<BTreeMap<String, Family>> {
    let mut found: BTreeMap<String, Family> = BTreeMap::new();
    for line in run("fc-list", &[&["--format", FIELDS], which].concat())?.lines() {
        let [names, languages, style, file, heavy, slant, variable, spacing, speaks] = line.split('\t').collect::<Vec<_>>()[..] else { continue };
        let names: Vec<_> = names.split(',').collect();
        let name = names[0].to_owned();
        if name.starts_with('.') || name.is_empty() {
            continue;
        }
        let spoken = names.iter().zip(languages.split(',')).find(|(_, language)| *language != "en").map_or(names[0], |(name, _)| name);
        let family = found.entry(name.to_lowercase()).or_insert_with(|| Family {
            own: spoken.to_owned(),
            languages: BTreeSet::new(),
            even: spacing.parse::<u32>().is_ok_and(|spacing| spacing >= 90),
            styles: Vec::new(),
            name,
        });
        family.languages.extend(speaks.split('|').filter(|language| !language.is_empty()).map(str::to_owned));
        // The entry of a variable font itself has a range where the others have a weight.
        if variable == "True" {
            family.styles.iter_mut().for_each(|style| style.variable = true);
            continue;
        }
        let known = found.get_mut(&names[0].to_lowercase()).ok_or("The fonts could not be read.")?;
        if !known.styles.iter().any(|own| own.name == style && own.file == Path::new(file)) {
            let variable = known.styles.iter().any(|own| own.file == Path::new(file));
            known.styles.push(Style { name: style.into(), file: file.into(), weight: weight(heavy.parse().unwrap_or(80.0)), slanted: slant != "0", variable });
        }
    }
    found.retain(|_, family| !family.styles.is_empty());
    for family in found.values_mut() {
        family.styles.sort_by_key(|style| (style.slanted, style.weight));
    }
    Ok(found)
}

/// For Yu: by a part of the name, and only those that can show all of `text`.
fn list(query: &str, shown: &str) -> Result<Value> {
    let set: BTreeSet<_> = shown.chars().filter(|letter| !letter.is_whitespace()).map(|letter| format!("{:x}", letter as u32)).collect();
    let pattern = format!(":charset={}", set.into_iter().collect::<Vec<_>>().join(" "));
    let found = families(if shown.is_empty() { &[] } else { std::slice::from_ref(&pattern) }.iter().map(String::as_str).collect::<Vec<_>>().as_slice())?;
    let query = query.to_lowercase();
    let fits = |family: &&Family| query.is_empty() || family.name.to_lowercase().contains(&query) || family.own.to_lowercase().contains(&query);
    let short = |family: &Family| {
        let styles: Vec<_> = family.styles.iter().map(|style| &style.name).collect();
        json!({ "name": family.name, "own_name": family.own, "styles": styles, "monospaced": family.even })
    };
    Ok(json!({ "families": found.values().filter(fits).map(short).collect::<Vec<_>>() }))
}

/// The characters a font has, as ranges.
fn characters(path: &str) -> Result<Value> {
    let set = run("fc-query", &["--format", "%{charset}\n", path])?;
    let range = |part: &str| {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        Some([u32::from_str_radix(from, 16).ok()?, u32::from_str_radix(to, 16).ok()?])
    };
    Ok(json!(set.lines().next().unwrap_or_default().split(' ').filter_map(range).collect::<Vec<_>>()))
}

fn names(characters: &str) -> Result<Value> {
    Ok(characters.chars().map(|letter| unicode_names2::name(letter).map(|name| name.to_string().to_lowercase()).unwrap_or_default()).collect())
}

/// What is in a font file, whether it is installed or not.
fn read(path: &str) -> Result<Value> {
    let about = run("fc-query", &["--format", "%{family[0]}\t%{style[0]}\t%{weight}\t%{slant}\n", path])?;
    let [name, style, heavy, slant] = about.lines().next().unwrap_or_default().split('\t').collect::<Vec<_>>()[..] else {
        return Err("This is not a font.".into());
    };
    let there = families(&[])?.get(&name.to_lowercase()).is_some_and(|family| family.styles.iter().any(|own| own.name == style));
    Ok(json!({ "path": path, "name": name, "style": style, "weight": weight(heavy.parse().unwrap_or(80.0)), "slanted": slant != "0", "installed": there }))
}

fn install(path: &Path) -> Result<Value> {
    let folder = own_folder().ok_or("The owner's home is not known.")?;
    fs::create_dir_all(&folder).map_err(text)?;
    fs::copy(path, folder.join(path.file_name().ok_or("This is not a font.")?)).map_err(text)?;
    run("fc-cache", &[&folder.to_string_lossy()])?;
    Ok(Value::Null)
}

fn remove(paths: &[Value]) -> Result<Value> {
    let folder = own_folder().ok_or("The owner's home is not known.")?;
    for path in paths.iter().filter_map(Value::as_str) {
        if !Path::new(path).starts_with(&folder) {
            return Err("This font belongs to the system.".into());
        }
        run("gio", &["trash", "--", path])?;
    }
    run("fc-cache", &[&folder.to_string_lossy()])?;
    Ok(Value::Null)
}
