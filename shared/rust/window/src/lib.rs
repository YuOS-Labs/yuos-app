//! The window of an App that is made of a Web page and Rust.
//!
//! It is a program of its own, `PROGRAM-window`, that calls [`open`]. The App's first program
//! serves its tools; see `yuos-tools`.

use std::{
    env,
    ffi::{CStr, CString, c_char, c_int},
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::exit,
    sync::RwLock,
    thread,
};

use serde_json::{Map, Value, json};
use yuos_sdk::{ai, app, gui, i18n};
use yuos_tools::{Result, text};

/// What a call of the page gives back: a value, or the bytes of a picture.
pub enum Reply {
    Value(Value),
    Bytes(&'static str, Vec<u8>),
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

type Answer = fn(&str, Value) -> Result<Reply>;

pub struct Window {
    pub program: &'static str,
    pub name: &'static str,
    /// The name of its desktop entry and icon.
    pub id: &'static str,
    /// The folder of its page in the repository.
    pub page: &'static str,
    pub size: (c_int, c_int),
    pub smallest: (c_int, c_int),
    pub answer: Answer,
}

#[repr(C)]
struct Spec {
    program: *const c_char,
    name: *const c_char,
    id: *const c_char,
    page: *const c_char,
    client: *const c_char,
    settings: *const c_char,
    size: [c_int; 4],
}

type Call = extern "C" fn(u64, *const c_char, *const c_char);

unsafe extern "C" {
    fn window_run(spec: *const Spec, call: Call) -> c_int;
    fn window_reply(id: u64, kind: *const c_char, payload: *const c_char, size: usize);
    fn window_open(files: *const c_char, token: *const c_char);
    fn window_tell(what: *const c_char, value: *const c_char);
}

/// Held by every call, so that none is cut off when the window closes.
static CALLS: RwLock<()> = RwLock::new(());
static ANSWER: RwLock<Option<Answer>> = RwLock::new(None);

fn c(text: impl AsRef<str>) -> CString {
    CString::new(text.as_ref().replace('\0', "")).unwrap_or_default()
}

/// Shows the page until it is closed.
pub fn open(window: Window) -> ! {
    exit(run(&window).unwrap_or_else(|error| {
        eprintln!("{}: {error}", window.program);
        1
    }))
}

/// Says something to the page by itself.
pub fn tell(what: &str, value: &Value) {
    unsafe { window_tell(c(what).as_ptr(), c(value.to_string()).as_ptr()) };
}

fn run(window: &Window) -> Result<c_int> {
    let arguments = env::args().skip(1).filter(|argument| !argument.starts_with("--"));
    let files: Vec<String> = arguments.map(|file| absolute(&file)).collect();
    let folder = app::data_dir().map_err(text)?;
    let socket = folder.join("window.sock");
    if let Ok(mut other) = UnixStream::connect(&socket) {
        let token = env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
        writeln!(other, "{}", json!([files, token])).map_err(text)?;
        return Ok(0);
    }
    let _ = fs::remove_file(&socket);
    let others = UnixListener::bind(&socket).map_err(text)?;
    thread::spawn(move || {
        for other in others.incoming().flatten() {
            let mut line = String::new();
            let read = BufReader::new(other).read_line(&mut line);
            if let (Ok(_), Ok((files, token))) = (read, serde_json::from_str::<(Vec<String>, String)>(&line)) {
                unsafe { window_open(c(json!(files).to_string()).as_ptr(), c(token).as_ptr()) };
            }
        }
    });

    *ANSWER.write().map_err(text)? = Some(window.answer);
    let page = page(window)?;
    let client = client(&page, &folder, &files);
    // Yu OS already confines the App, and its sandbox doesn't allow another inside.
    unsafe { env::set_var("QTWEBENGINE_DISABLE_SANDBOX", "1") };
    let (page, settings) = (path(&page), path(&folder.join("window.ini")));
    let held = [window.program, window.name, window.id, &page, &client, &settings].map(c);
    let [program, name, id, page, client, settings] = held.each_ref().map(|text| text.as_ptr());
    let size = [window.size.0, window.size.1, window.smallest.0, window.smallest.1];
    let code = unsafe { window_run(&Spec { program, name, id, page, client, settings, size }, call) };
    let _ = fs::remove_file(socket);
    let _calls = CALLS.write();
    Ok(code)
}

fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Files come as paths or as `file:` addresses. Other addresses stay as they are.
fn absolute(file: &str) -> String {
    let named = match file.strip_prefix("file://") {
        Some(address) => decoded(address),
        None if file.contains(':') && !Path::new(file).exists() => return file.into(),
        None => file.into(),
    };
    std::path::absolute(&named).map_or(named, |full| path(&full))
}

fn decoded(address: &str) -> String {
    let (mut bytes, mut rest) = (Vec::with_capacity(address.len()), address.as_bytes());
    while let [first, after @ ..] = rest {
        let code = after.get(..2).filter(|_| *first == b'%').and_then(|code| std::str::from_utf8(code).ok());
        let byte = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        bytes.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// In the checkout that `YUOS_APPS_SOURCE` names, beside this program, or in the App's package.
fn page(window: &Window) -> Result<PathBuf> {
    if let Some(source) = env::var_os("YUOS_APPS_SOURCE") {
        return Ok(Path::new(&source).join(window.page));
    }
    let own = env::current_exe().map_err(text)?;
    let beside = own.with_file_name("web");
    if beside.exists() {
        return Ok(beside);
    }
    let package = own.ancestors().find(|folder| folder.join("app.json").exists());
    Ok(package.ok_or("The program isn't in its package.")?.join("web"))
}

/// The page's side of the window, with what it needs to look right from its first frame.
fn client(page: &Path, folder: &Path, files: &[String]) -> String {
    let spoken = i18n::preferred_languages();
    let ours = |tag: &String| ["zh-CN", "en"].into_iter().find(|own| tag.get(..2) == own.get(..2));
    let language = spoken.iter().find_map(ours).unwrap_or("en");
    let own = fs::read(page.join(format!("locales/{language}.json"))).unwrap_or_default();
    let mut table = Map::new();
    for source in [if language == "zh-CN" { include_bytes!("../../../web/locales/zh-CN.json") } else { &b"{}"[..] }, &own] {
        table.extend(serde_json::from_slice::<Map<_, _>>(source).unwrap_or_default());
    }
    let kept = fs::read(folder.join("layout.json")).unwrap_or_default();
    let layout = serde_json::from_slice(&kept).unwrap_or_else(|_| json!({}));
    format!(
        "{}\n{}\nYuOsLocale.localize({}, {});\nYuOsWindow({layout}, {});\n",
        include_str!("../../../web/i18n.js"),
        include_str!("client.js"),
        json!(language),
        Value::Object(table),
        json!(files),
    )
}

extern "C" fn call(id: u64, name: *const c_char, args: *const c_char) {
    let read = |text: *const c_char| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    let (name, args) = (read(name), read(args));
    thread::spawn(move || {
        let _call = CALLS.read();
        let args = serde_json::from_str(&args).map_err(text);
        let (kind, bytes) = match args.and_then(|args| answer(&name, args)) {
            Ok(Reply::Bytes(kind, bytes)) => (kind, bytes),
            Ok(Reply::Value(result)) => ("application/json", json!({ "result": result }).to_string().into_bytes()),
            Err(error) => ("application/json", json!({ "error": error }).to_string().into_bytes()),
        };
        unsafe { window_reply(id, c(kind).as_ptr(), bytes.as_ptr().cast(), bytes.len()) };
    });
}

/// The App's own answers, and what every window can do.
fn answer(name: &str, args: Value) -> Result<Reply> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    let value = match name {
        "window.keep" => {
            let folder = app::data_dir().map_err(text)?;
            fs::write(folder.join("layout.json"), args.to_string()).map_err(text)?;
            Value::Null
        }
        "window.pick" => json!(gui::open_file(said("title"))?),
        "window.pick_folder" => json!(gui::select_folder(said("title"))?),
        "window.save" => json!(gui::save_file(said("name"), said("title"))?),
        "window.open" => app::open_url(said("url")).map_err(text)?,
        "window.launch" => app::launch_app(said("app"), args["uri"].as_str()).map_err(text)?,
        "window.yu" => {
            gui::Context::from_env()?.open_agent_overlay(Some(said("about"))).map_err(text)?;
            Value::Null
        }
        "window.allow_ai" => {
            ai::open_permission_settings().map_err(text)?;
            Value::Null
        }
        _ => {
            let own = (*ANSWER.read().map_err(text)?).ok_or("The window isn't ready.")?;
            return own(name, args);
        }
    };
    Ok(value.into())
}
