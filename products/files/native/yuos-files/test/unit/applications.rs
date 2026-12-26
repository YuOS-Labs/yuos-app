use super::*;

fn export(root: &Path, icon: &str) -> PathBuf {
    let path = root.join("icons/hicolor").join(icon);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"fixture").unwrap();
    path
}

#[test]
fn flatpak_icon_appears_after_install_and_follows_export_precedence() {
    let dir = tempfile::tempdir().unwrap();
    let roots = [dir.path().join("user"), dir.path().join("system")];
    let icon = "scalable/apps/org.gnome.Papers.svg";
    let resolve = |size| exported_icon(&roots, "org.gnome.Papers", size);
    assert_eq!(resolve(16), None);
    let system = export(&roots[1], icon);
    for size in [16, 24, 64] {
        assert_eq!(resolve(size).as_ref(), Some(&system));
    }

    let user = export(&roots[0], icon);
    assert_eq!(resolve(16).as_ref(), Some(&user));
    fs::remove_file(user).unwrap();
    assert_eq!(resolve(16), Some(system));
}

#[test]
fn png_fallback_uses_closest_sufficient_size() {
    let dir = tempfile::tempdir().unwrap();
    let roots = [dir.path().to_path_buf()];
    let small = export(&roots[0], "32x32/apps/example.png");
    let large = export(&roots[0], "128x128/apps/example.png");
    assert_eq!(exported_icon(&roots, "example", 16), Some(small));
    assert_eq!(exported_icon(&roots, "example", 64).as_ref(), Some(&large));
    assert_eq!(exported_icon(&roots, "example", 512), Some(large));
}

#[test]
fn flatpak_icon_rejects_paths_and_empty_exports() {
    let dir = tempfile::tempdir().unwrap();
    let roots = [dir.path().to_path_buf()];
    let file = export(&roots[0], "scalable/apps/example.svg");
    export(&roots[0], "scalable/outside.svg");
    assert_eq!(exported_icon(&roots, "../outside", 16), None);
    assert_eq!(exported_icon(&roots, file.to_str().unwrap(), 16), None);
    fs::write(file, b"").unwrap();
    assert_eq!(exported_icon(&roots, "example", 16), None);
}
