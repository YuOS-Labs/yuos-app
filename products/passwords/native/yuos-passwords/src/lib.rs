//! The owner's passwords of websites and Apps, kept in the keyring, and SSH keys.
//!
//! The logins are the browser's own (`yuos-passwords-host` in Yu OS), so one that is added here is
//! filled in there. Yu never gets to see a password: its tools only open the window.

use std::{collections::HashMap, fs, path::PathBuf, process::Command, sync::Mutex};

use rand::seq::{IndexedRandom, SliceRandom};
use secret_service::{
    EncryptionType,
    blocking::{Collection, Item, SecretService},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;
use yuos_sdk::{app, gui};
use yuos_tools::{Result, text};

pub const TOOLS: &[&str] = &["passwords.show", "passwords.new"];
const BROWSER: &str = "yuos-browser";

pub fn answer(name: &str, args: Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    let window = |place: &str, asked: &[(&str, &str)]| {
        let address = Url::parse_with_params(&format!("yuos-app://yuos-passwords/{place}"), asked).map_err(text)?;
        app::launch_app("com.yuos.Passwords", Some(address.as_str())).map_err(text)
    };
    match name {
        "passwords.show" => window("show", &[("query", said("query"))]),
        "passwords.new" => window("new", &[("site", said("site")), ("username", said("username"))]),
        _ => Err(format!("There is no {name}.")),
    }
}

/// What the window does for the owner.
pub fn in_window(name: &str, args: Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "items" => with(items),
        "secret" => if owner()? { with(|keyring| find(keyring, said("id"), |item| Ok(json!(secret(item)?)))) } else { Ok(Value::Null) },
        "save" => with(|keyring| save(keyring, &args)),
        "delete" => with(|keyring| find(keyring, said("id"), |item| item.delete().map(|()| Value::Null).map_err(text))),
        "generate" => Ok(json!(generate(args["length"].as_u64().unwrap_or(20) as usize, args["signs"] != false))),
        "strength" => Ok(json!(strength(said("password")))),
        "keys" => keys(),
        "new_key" => new_key(said("name")),
        _ => answer(name, args),
    }
}

/// Has Yu OS ask for the password the owner signs in with, unless they gave it in the last few
/// minutes. False when they cancel.
fn owner() -> Result<bool> {
    // Another click while it asks is not another question.
    static ASKING: Mutex<()> = Mutex::new(());
    let Ok(_asking) = ASKING.try_lock() else { return Ok(false) };
    let window = std::process::id().to_string();
    let asked = Command::new("/usr/bin/pkcheck").args(["--action-id", "org.yuos.desktop.passwords", "--allow-user-interaction", "--process", &window]).output().map_err(text)?;
    match asked.status.code() {
        Some(0) => Ok(true),
        Some(3) => Ok(false),
        _ => Err("Your password could not be checked.".into()),
    }
}

// ---- The keyring

fn with(act: impl FnOnce(&SecretService) -> Result<Value>) -> Result<Value> {
    act(&SecretService::connect(EncryptionType::Dh).map_err(text)?)
}

fn open<'a>(keyring: &'a SecretService) -> Result<Vec<Collection<'a>>> {
    let all = keyring.get_all_collections().map_err(text)?;
    for own in &all {
        if own.is_locked().map_err(text)? {
            own.unlock().map_err(text)?;
        }
    }
    Ok(all)
}

fn secret(item: &Item) -> Result<String> {
    String::from_utf8(item.get_secret().map_err(text)?).map_err(|_| "This isn't text.".into())
}

fn find(keyring: &SecretService, id: &str, act: impl FnOnce(&Item) -> Result<Value>) -> Result<Value> {
    for own in open(keyring)? {
        if let Some(item) = own.get_all_items().map_err(text)?.iter().find(|item| item.item_path.as_str() == id) {
            return act(item);
        }
    }
    Err("It isn't there anymore.".into())
}

fn items(keyring: &SecretService) -> Result<Value> {
    let mut found = Vec::new();
    let mut used: HashMap<String, u32> = HashMap::new();
    for own in open(keyring)? {
        for item in own.get_all_items().map_err(text)? {
            let about = item.get_attributes().map_err(text)?;
            let get = |name: &str| about.get(name).cloned().unwrap_or_default();
            // Only what the owner typed in. What Apps make for themselves, such as a sign-in token or
            // the key to their own files, is of no use to the owner, and deleting it signs them out.
            let (name, user, app) = match (get("application").as_str(), get("xdg:schema").as_str()) {
                (BROWSER, _) => {
                    let host = Url::parse(&get("origin")).ok().and_then(|site| Some(site.host_str()?.trim_start_matches("www.").to_owned()));
                    (host.unwrap_or_default(), get("username"), "")
                }
                ("com.yuos.Term", _) => (get("identifier"), String::new(), "Terminal"),
                (_, "org.gnome.keyring.NetworkPassword") => (get("server"), get("user"), "Files"),
                _ => continue,
            };
            let site = app.is_empty();
            let password = if site { secret(&item).unwrap_or_default() } else { String::new() };
            if site {
                *used.entry(password.clone()).or_default() += 1;
            }
            found.push((password.clone(), json!({
                "id": item.item_path.as_str(), "site": site, "name": name, "origin": get("origin"), "user": user, "app": app,
                "changed": item.get_modified().map_err(text)?, "weak": site && strength(&password) < 2,
            })));
        }
    }
    let all = found.into_iter().map(|(password, mut item)| {
        item["reused"] = json!(item["site"] == true && !password.is_empty() && used.get(&password).is_some_and(|times| *times > 1));
        item
    });
    Ok(all.collect())
}

/// The way the browser names a site: with its scheme and nothing after its host.
fn origin(site: &str) -> Result<String> {
    let whole = if site.contains("://") { site.trim().to_owned() } else { format!("https://{}", site.trim()) };
    let address = Url::parse(&whole).ok().filter(|address| ["http", "https"].contains(&address.scheme()) && address.host_str().is_some_and(|host| !host.is_empty()));
    Ok(address.ok_or("This isn't a website.")?.origin().ascii_serialization())
}

fn save(keyring: &SecretService, args: &Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default().trim();
    let password = args["password"].as_str().unwrap_or_default();
    if password.is_empty() || password.contains(['\n', '\r', '\0']) {
        return Err("Enter a password.".into());
    }
    let (origin, user) = (origin(said("site"))?, said("username"));
    let host = Url::parse(&origin).ok().and_then(|site| Some(site.host_str()?.to_owned())).unwrap_or_default();
    let account = format!("{:x}", Sha256::digest(user.to_lowercase()));
    let about = HashMap::from([("xdg:schema", "org.freedesktop.Secret.Generic"), ("application", BROWSER), ("origin", &origin), ("account", &account), ("username", user)]);
    let usual = keyring.get_default_collection().map_err(text)?;
    usual.ensure_unlocked().map_err(text)?;
    let made = usual.create_item(&format!("Yu OS Browser - {host}"), about, password.as_bytes(), true, "text/plain").map_err(text)?;
    // The site or the name was changed: what it was before goes.
    let id = said("id");
    if !id.is_empty() && id != made.item_path.as_str() {
        find(keyring, id, |item| item.delete().map(|()| Value::Null).map_err(text))?;
    }
    Ok(json!({ "id": made.item_path.as_str() }))
}

// ---- Passwords

/// Without letters and digits that look alike. Every kind is in it at least once.
fn generate(length: usize, signs: bool) -> String {
    let kinds: &[&[u8]] = &[b"abcdefghijkmnpqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!@#$%&*-_=+?"];
    let kinds = if signs { kinds } else { &kinds[..3] };
    let mut random = rand::rng();
    let all = kinds.concat();
    let mut made: Vec<u8> = kinds.iter().filter_map(|kind| kind.choose(&mut random).copied()).collect();
    while made.len() < length.clamp(8, 64) {
        made.extend(all.choose(&mut random));
    }
    made.shuffle(&mut random);
    String::from_utf8_lossy(&made).into_owned()
}

/// From 0, which anyone guesses, to 4.
fn strength(password: &str) -> u8 {
    let has = |kind: fn(char) -> bool| password.chars().any(kind);
    let kinds: [(bool, f64); 4] = [
        (has(|own| own.is_ascii_lowercase()), 26.0),
        (has(|own| own.is_ascii_uppercase()), 26.0),
        (has(|own| own.is_ascii_digit()), 10.0),
        (has(|own| !own.is_ascii_alphanumeric()), 30.0),
    ];
    let choices: f64 = kinds.iter().filter(|(has, _)| *has).map(|(_, many)| many).sum();
    let mut letters: Vec<_> = password.chars().collect();
    letters.sort_unstable();
    letters.dedup();
    // Repeating the same few letters adds little.
    let length = password.chars().count().min(letters.len() * 2) as f64;
    match length * choices.max(1.0).log2() {
        bits if bits < 30.0 => 0,
        bits if bits < 45.0 => 1,
        bits if bits < 65.0 => 2,
        bits if bits < 90.0 => 3,
        _ => 4,
    }
}

// ---- SSH keys

fn ssh() -> Result<PathBuf> {
    Ok(gui::owner_home().ok_or("The owner's home is not known.")?.join(".ssh"))
}

fn keys() -> Result<Value> {
    let mut files: Vec<_> = fs::read_dir(ssh()?).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|kind| kind == "pub")).collect();
    files.sort();
    let about = |path: PathBuf| {
        let whole = fs::read_to_string(&path).ok()?.trim().to_owned();
        let mut parts = whole.splitn(3, ' ');
        let (kind, _, note) = (parts.next()?.trim_start_matches("ssh-").to_uppercase(), parts.next()?, parts.next().unwrap_or_default().to_owned());
        Some(json!({ "name": path.file_stem()?.to_string_lossy(), "kind": kind, "note": note, "public": whole }))
    };
    Ok(files.into_iter().filter_map(about).collect())
}

fn new_key(name: &str) -> Result<Value> {
    if name.is_empty() || name.contains(['/', '\0']) || name.starts_with(['.', '-']) {
        return Err("Choose another name.".into());
    }
    let path = ssh()?.join(name);
    if path.exists() {
        return Err("There is a key of that name.".into());
    }
    fs::create_dir_all(ssh()?).map_err(text)?;
    let done = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"]).arg(path).status().map_err(text)?;
    if done.success() { Ok(Value::Null) } else { Err("The key could not be made.".into()) }
}
