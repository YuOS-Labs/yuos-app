use std::path::Path;

use serde_json::Value;
use yuos_tools::Result;
use yuos_window::{Reply, Window, open};

fn main() {
    open(Window {
        program: "yuos-photos",
        name: "Photos",
        id: "com.yuos.Photos",
        page: "products/photos/native/yuos-photos/web",
        size: (1120, 740),
        smallest: (520, 420),
        answer,
    })
}

fn answer(name: &str, args: Value) -> Result<Reply> {
    if name != "small" {
        return photos::answer(name, args).map(Into::into);
    }
    let path = args["path"].as_str().unwrap_or_default();
    let (kind, bytes) = photos::thumbnail(Path::new(path), args["side"].as_u64().unwrap_or(400) as u32, args["changed"].as_u64().unwrap_or(0))?;
    Ok(Reply::Bytes(kind, bytes))
}
