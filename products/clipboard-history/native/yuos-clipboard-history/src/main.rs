use std::{env, process::exit};

fn main() {
    let done = match env::args().nth(1).as_deref() {
        Some("--watch") => clipboard_history::watch(),
        Some("--remember") => clipboard_history::remember(),
        _ => return yuos_tools::main("yuos-clipboard-history", clipboard_history::TOOLS, clipboard_history::answer),
    };
    if let Err(error) = done {
        eprintln!("yuos-clipboard-history: {error}");
        exit(1);
    }
}
