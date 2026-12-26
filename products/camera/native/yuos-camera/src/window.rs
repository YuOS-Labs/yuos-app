use yuos_window::{Reply, Window, open};

fn main() {
    open(Window {
        program: "yuos-camera",
        name: "Camera",
        id: "com.yuos.Camera",
        page: "products/camera/native/yuos-camera/web",
        size: (860, 620),
        smallest: (460, 400),
        answer: |name, args| match name {
            "see" => Ok(Reply::Bytes("image/jpeg", camera::see()?)),
            _ => camera::answer(name, args).map(Into::into),
        },
    })
}
