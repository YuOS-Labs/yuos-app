use std::env;

/// Builds the window's frame. Only `yuos-calendar-window` is linked to it and to Qt.
fn main() {
    println!("cargo:rerun-if-changed=window");
    let qt = |name| pkg_config::get_variable("Qt6Core", name).expect("Calendar needs the development files of Qt");
    let (include, libraries) = (qt("includedir"), qt("libdir"));
    const MODULES: [&str; 5] = ["WebEngineWidgets", "WebEngineCore", "Widgets", "Gui", "Core"];
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include(&include)
        .includes(MODULES.map(|module| format!("{include}/Qt{module}")))
        .file("window/window.cpp")
        .cargo_metadata(false)
        .compile("calendar_window");
    let own = env::var("OUT_DIR").expect("cargo sets it");
    let mut arguments = vec![format!("-L{own}"), "-lcalendar_window".into(), format!("-L{libraries}")];
    arguments.extend(MODULES.map(|module| format!("-lQt6{module}")));
    // aarch64 GCC emits atomics as libgcc helpers, which `-lstdc++` alone does not pull in.
    arguments.extend(["-lstdc++".into(), "-lgcc".into()]);
    for argument in arguments {
        println!("cargo:rustc-link-arg-bin=yuos-calendar-window={argument}");
    }
}
