use yuos_window::{Window, open};

fn main() {
    open(Window {
        program: "yuos-fonts",
        name: "Fonts",
        id: "com.yuos.Fonts",
        page: "products/fonts/native/yuos-fonts/web",
        size: (1040, 700),
        smallest: (640, 460),
        answer: |name, args| fonts::answer(name, args).map(Into::into),
    })
}
