/// Builds the frame. Only a program that opens the window is linked to it and to Qt.
fn main() {
    println!("cargo:rerun-if-changed=src/window.cpp");
    let qt = |name| pkg_config::get_variable("Qt6Core", name).expect("The window needs the development files of Qt");
    let (include, libraries) = (qt("includedir"), qt("libdir"));
    const MODULES: [&str; 5] = ["WebEngineWidgets", "WebEngineCore", "Widgets", "Gui", "Core"];
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include(&include)
        .includes(MODULES.map(|module| format!("{include}/Qt{module}")))
        .file("src/window.cpp")
        .compile("yuos_window");
    println!("cargo:rustc-link-search=native={libraries}");
    for module in MODULES {
        println!("cargo:rustc-link-lib=Qt6{module}");
    }
    // aarch64 GCC emits atomics as libgcc helpers, which libstdc++ alone does not pull in.
    println!("cargo:rustc-link-lib=gcc");
}
