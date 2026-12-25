//! The window: Calendar's Web page in a frame of its own, answered by the same functions as the tools.

use std::{
    env,
    ffi::{CStr, CString, c_char, c_int},
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::exit,
    sync::{Mutex, RwLock},
    thread,
};

use calendar::{Result, api, background, store::Store};
use serde_json::{Value, json};
use yuos_sdk::{
    ai, app, gui,
    i18n::{self, localized},
};

type Call = extern "C" fn(u64, *const c_char, *const c_char);

/// Held by every call, so that none is cut off when the window closes.
static CALLS: RwLock<()> = RwLock::new(());
/// A deletion that can still be undone; closing the window ends that.
static LATER: Mutex<Option<(String, Value)>> = Mutex::new(None);

// `window/window.cpp`
unsafe extern "C" {
    fn calendar_window(
        program: *mut c_char,
        web: *const c_char,
        shared: *const c_char,
        client: *const c_char,
        settings: *const c_char,
        call: Call,
    ) -> c_int;
    fn calendar_reply(id: u64, payload: *const c_char);
    fn calendar_open(link: *const c_char, token: *const c_char);
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn c(text: impl AsRef<str>) -> CString {
    CString::new(text.as_ref().replace('\0', "")).unwrap_or_default()
}

fn main() {
    let link = env::args().skip(1).find(|argument| !argument.starts_with("--")).unwrap_or_default();
    exit(run(&link).unwrap_or_else(|error| {
        eprintln!("yuos-calendar: {error}");
        1
    }));
}

fn run(link: &str) -> Result<i32> {
    let folder = app::data_dir().map_err(text)?;
    let socket = folder.join("window.sock");
    if let Ok(mut open) = UnixStream::connect(&socket) {
        let token = env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
        writeln!(open, "{}", json!([link, token])).map_err(text)?;
        return Ok(0);
    }
    let _ = fs::remove_file(&socket);
    let links = UnixListener::bind(&socket).map_err(text)?;
    thread::spawn(move || {
        for open in links.incoming().flatten() {
            let mut line = String::new();
            let read = BufReader::new(open).read_line(&mut line);
            if let (Ok(_), Ok([link, token])) = (read, serde_json::from_str::<[String; 2]>(&line)) {
                unsafe { calendar_open(c(link).as_ptr(), c(token).as_ptr()) };
            }
        }
    });
    background::start();

    let (web, shared) = pages()?;
    let client = client(&web, link)?;
    // Yu OS already confines the App, and its sandbox doesn't allow another inside.
    unsafe { env::set_var("QTWEBENGINE_DISABLE_SANDBOX", "1") };
    let code = unsafe {
        calendar_window(
            c("yuos-calendar").into_raw(),
            c(web.to_string_lossy()).as_ptr(),
            c(shared.to_string_lossy()).as_ptr(),
            c(client).as_ptr(),
            c(folder.join("window.ini").to_string_lossy()).as_ptr(),
            call,
        )
    };
    let _ = fs::remove_file(socket);
    let _calls = CALLS.write().map_err(text)?;
    if let Some((name, args)) = LATER.lock().map_err(text)?.take() {
        api::call(&name, args)?;
    }
    Ok(code)
}

/// Where the page is: in the installed package, or in the source tree when it runs from there.
fn pages() -> Result<(PathBuf, PathBuf)> {
    if let Some(source) = env::var_os("YUOS_CALENDAR_SOURCE") {
        let source = Path::new(&source);
        return Ok((source.join("products/calendar/web"), source.join("shared/web")));
    }
    let own = env::current_exe().map_err(text)?;
    let package = own.ancestors().find(|folder| folder.join("app.json").exists());
    let web = package.ok_or("The program isn't in its package.")?.join("web");
    Ok((web.clone(), web.join("shared")))
}

/// The page's side of the window, with what it needs to look right from its first frame.
fn client(web: &Path, link: &str) -> Result<String> {
    let table = fs::read_to_string(web.join(format!("locales/{}.json", i18n::language()))).unwrap_or("{}".into());
    let layout: Value = Store::open()?.state("layout")?.unwrap_or_default();
    Ok(format!(
        "{}\nYuOsLocale.localize({}, {table});\nYuOsWindow({layout}, {});\n",
        include_str!("../window/client.js"),
        json!(i18n::language()),
        json!(link),
    ))
}

extern "C" fn call(id: u64, name: *const c_char, args: *const c_char) {
    let read = |text: *const c_char| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    let (name, args) = (read(name), read(args));
    thread::spawn(move || {
        let _call = CALLS.read();
        let reply = match serde_json::from_str(&args).map_err(text).and_then(|args| answer(&name, args)) {
            Ok(result) => json!({ "result": result }),
            Err(error) => json!({ "error": error }),
        };
        unsafe { calendar_reply(id, c(reply.to_string()).as_ptr()) };
    });
}

/// The tools, and what only a window can do.
fn answer(name: &str, args: Value) -> Result<Value> {
    let said = |name: &str| args[name].as_str().unwrap_or_default();
    match name {
        "window.keep" => Store::open()?.set_state("layout", &args).map(|()| Value::Null),
        "window.later" => {
            *LATER.lock().map_err(text)? = args["name"].as_str().map(|name| (name.into(), args["arguments"].clone()));
            Ok(Value::Null)
        }
        "window.pick" => Ok(json!({ "path": gui::open_file(localized("Add a calendar file"))? })),
        "window.save" => Ok(json!({ "path": gui::save_file(said("name"), localized("Export"))? })),
        "window.open" if said("url").starts_with("mailto:") => {
            app::launch_app("com.yuos.Mail", Some(said("url"))).map_err(text)
        }
        "window.open" => app::open_url(said("url")).map_err(text),
        "window.launch" => app::launch_app(said("app"), Some(said("uri"))).map_err(text),
        "window.yu" => {
            gui::Context::from_env()?.open_agent_overlay(Some(said("about"))).map(|()| Value::Null).map_err(text)
        }
        "window.allow_ai" => ai::open_permission_settings().map(|()| Value::Null).map_err(text),
        _ => api::call(name, args),
    }
}
