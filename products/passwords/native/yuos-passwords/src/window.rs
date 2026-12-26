use yuos_window::{Window, open};

fn main() {
    open(Window {
        program: "yuos-passwords",
        name: "Passwords",
        id: "com.yuos.Passwords",
        page: "products/passwords/native/yuos-passwords/web",
        size: (920, 620),
        smallest: (700, 460),
        answer: |name, args| passwords::in_window(name, args).map(Into::into),
    })
}
