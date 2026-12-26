use yuos_window::{Window, open, tell};

fn main() {
    open(Window {
        program: "yuos-scanner",
        name: "Scanner",
        id: "com.yuos.Scanner",
        page: "products/scanner/native/yuos-scanner/web",
        size: (860, 680),
        smallest: (560, 460),
        answer: |name, args| scanner::in_window(name, args, tell).map(Into::into),
    })
}
