//! What the system wrote down, from the journal.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use yuos_tools::{Result, text};

/// Tells the window something by itself.
pub type Say = fn(&str, &Value);

const FIELDS: &str = "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM,_SYSTEMD_UNIT,_SYSTEMD_USER_UNIT,_PID,_TRANSPORT";
const MOST: usize = 1000;
const HOURS: u64 = 24;

pub fn answer(name: &str, args: Value, say: Say) -> Result<Value> {
    match name {
        "read" => read(&args),
        "day" => day(),
        "follow" => {
            thread::spawn(move || follow(say));
            Ok(Value::Null)
        }
        _ => Err(format!("There is no {name}.")),
    }
}

fn journal(args: &[String]) -> Result<Vec<Value>> {
    let done = Command::new("journalctl").args(["--no-pager", "-q", "-o", "json"]).args(args).output().map_err(|error| format!("journalctl: {error}"))?;
    // Nothing found counts as a failure when it searches, but it says nothing about it.
    if !done.status.success() && !done.stderr.is_empty() {
        return Err(String::from_utf8_lossy(&done.stderr).trim().to_owned());
    }
    Ok(done.stdout.split(|byte| *byte == b'\n').filter_map(|line| serde_json::from_slice(line).ok()).collect())
}

fn number(entry: &Value, name: &str) -> u64 {
    entry[name].as_str().and_then(|number| number.parse().ok()).unwrap_or(0)
}

/// A message that isn't text comes as its bytes.
fn message(entry: &Value) -> String {
    let whole = match &entry["MESSAGE"] {
        Value::String(message) => message.clone(),
        Value::Array(bytes) => String::from_utf8_lossy(&bytes.iter().filter_map(|byte| Some(byte.as_u64()? as u8)).collect::<Vec<_>>()).into_owned(),
        _ => String::new(),
    };
    // Without the colours that programs put in for a terminal.
    let mut plain = String::with_capacity(whole.len());
    let mut letters = whole.chars();
    while let Some(letter) = letters.next() {
        if letter == '\u{1b}' {
            letters.by_ref().find(char::is_ascii_alphabetic);
        } else {
            plain.push(letter);
        }
    }
    plain
}

fn shown(entry: &Value) -> Value {
    let said = |name: &str| entry[name].as_str().unwrap_or_default();
    let source = ["SYSLOG_IDENTIFIER", "_COMM"].map(said).into_iter().find(|name| !name.is_empty()).unwrap_or("system");
    let unit = ["_SYSTEMD_USER_UNIT", "_SYSTEMD_UNIT"].map(said).into_iter().find(|name| !name.is_empty()).unwrap_or_default();
    json!({
        "id": said("__CURSOR"), "at": number(entry, "__REALTIME_TIMESTAMP") / 1000, "level": entry["PRIORITY"].as_str().and_then(|level| level.parse::<u8>().ok()).unwrap_or(6),
        "source": source, "unit": unit, "pid": said("_PID"), "message": message(entry), "kernel": entry["_TRANSPORT"] == "kernel",
    })
}

/// The newest first: up to `level`, with `find` in them, and from between two times in milliseconds.
fn read(args: &Value) -> Result<Value> {
    let mut asked = vec![FIELDS.to_owned(), "-r".into(), "-n".into(), MOST.to_string()];
    if let Some(level) = args["level"].as_u64() {
        asked.push(format!("--priority={level}"));
    }
    for (option, name) in [("--since", "from"), ("--until", "to")] {
        if let Some(at) = args[name].as_u64() {
            asked.push(format!("{option}=@{}", at / 1000));
        }
    }
    if let Some(find) = args["find"].as_str().filter(|find| !find.is_empty()) {
        let plain: String = find.chars().flat_map(|letter| if letter.is_alphanumeric() || letter == ' ' { vec![letter] } else { vec!['\\', letter] }).collect();
        asked.extend([format!("--grep={plain}"), "--case-sensitive=false".into()]);
    }
    if let Some(source) = args["source"].as_str().filter(|source| !source.is_empty()) {
        asked.push(format!("--identifier={source}"));
    }
    Ok(journal(&asked)?.iter().map(shown).collect())
}

/// How many warnings and errors there were in each half hour of the last day, and who wrote most of them.
fn day() -> Result<Value> {
    let found = journal(&["--priority=4".into(), format!("--since=-{HOURS}h"), "--output-fields=PRIORITY,SYSLOG_IDENTIFIER,_COMM".into()])?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(text)?.as_millis() as u64;
    let step = 30 * 60 * 1000;
    let first = now / step * step + step - HOURS * 60 * 60 * 1000;
    let mut parts = vec![[0u32; 2]; (HOURS * 2) as usize];
    let mut sources = std::collections::HashMap::<String, u32>::new();
    for entry in &found {
        let entry = shown(entry);
        let at = entry["at"].as_u64().unwrap_or(0);
        if let Some(part) = at.checked_sub(first).and_then(|since| parts.get_mut((since / step) as usize)) {
            part[usize::from(entry["level"].as_u64() == Some(4))] += 1;
        }
        *sources.entry(entry["source"].as_str().unwrap_or_default().to_owned()).or_default() += 1;
    }
    let mut sources: Vec<_> = sources.into_iter().collect();
    sources.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    sources.truncate(12);
    Ok(json!({ "from": first, "step": step, "parts": parts, "sources": sources }))
}

/// New lines as they are written, a few at a time.
fn follow(say: Say) {
    let started = Command::new("journalctl").args(["-f", "-n", "0", "-q", "-o", "json", FIELDS]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else { return };
    let Some(lines) = child.stdout.take() else { return };
    let (send, take) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(lines).lines().map_while(std::result::Result::ok) {
            if let Ok(entry) = serde_json::from_str::<Value>(&line)
                && send.send(shown(&entry)).is_err()
            {
                break;
            }
        }
    });
    while let Ok(first) = take.recv() {
        thread::sleep(Duration::from_millis(250));
        say("lines", &std::iter::once(first).chain(take.try_iter()).collect());
    }
}
