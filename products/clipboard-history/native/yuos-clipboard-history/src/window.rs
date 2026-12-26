use std::{thread, time::Duration};

use yuos_window::{Window, open, tell};

fn main() {
    thread::spawn(|| {
        let mut before = clipboard_history::changed();
        loop {
            thread::sleep(Duration::from_millis(400));
            let now = clipboard_history::changed();
            if now != before {
                before = now;
                tell("changed", &().into());
            }
        }
    });
    open(Window {
        program: "yuos-clipboard-history",
        name: "Clipboard",
        id: "com.yuos.ClipboardHistory",
        page: "products/clipboard-history/native/yuos-clipboard-history/web",
        size: (560, 680),
        smallest: (380, 420),
        answer: |name, args| clipboard_history::answer(name, args).map(Into::into),
    })
}
