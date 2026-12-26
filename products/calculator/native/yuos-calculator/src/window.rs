use yuos_window::{Window, open};

fn main() {
    open(Window {
        program: "yuos-calculator",
        name: "Calculator",
        id: "com.yuos.Calculator",
        page: "products/calculator/web",
        size: (352, 640),
        smallest: (330, 540),
        answer: |name, args| calculator::answer(name, args).map(Into::into),
    })
}
