use yuos_window::{Window, open, tell};

fn main() {
    open(Window {
        program: "yuos-disks",
        name: "Disks",
        id: "com.yuos.Disks",
        page: "products/disks/native/yuos-disks/web",
        size: (980, 660),
        smallest: (640, 480),
        answer: |name, args| disks::in_window(name, args, tell).map(Into::into),
    })
}
