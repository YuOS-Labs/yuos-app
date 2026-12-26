use yuos_window::{Window, open, tell};

fn main() {
    open(Window {
        program: "yuos-logs",
        name: "Logs",
        id: "com.yuos.Logs",
        page: "products/logs/native/yuos-logs/web",
        size: (1000, 680),
        smallest: (660, 440),
        answer: |name, args| logs::answer(name, args, tell).map(Into::into),
    })
}
