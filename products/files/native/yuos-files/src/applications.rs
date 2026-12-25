// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashSet;
use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::{env, fs};
use walkdir::WalkDir;

fn data_home() -> PathBuf {
    crate::gui_user_path(dirs::data_dir()).unwrap_or_else(|| crate::home_dir().join(".local/share"))
}

fn flatpak_exports(home: &Path) -> [PathBuf; 2] {
    [
        home.join("flatpak/exports/share"),
        PathBuf::from("/var/lib/flatpak/exports/share"),
    ]
}

/// Flatpak exports can be absent from the GUI process's XDG icon search path.
/// Check the same roots as Applications, including installs made after startup.
pub(crate) fn flatpak_icon(name: &str, size: u16) -> Option<PathBuf> {
    exported_icon(&flatpak_exports(&data_home()), name, size)
}

fn exported_icon(roots: &[PathBuf], name: &str, size: u16) -> Option<PathBuf> {
    if Path::new(name).file_name() != Some(OsStr::new(name)) {
        return None;
    }
    // Prefer a PNG large enough to downscale, then the largest smaller size.
    let mut sizes = [16_u16, 22, 24, 32, 48, 64, 96, 128, 256, 512];
    sizes.sort_unstable_by_key(|&n| (n < size, n.abs_diff(size)));
    roots.iter().find_map(|root| {
        let theme = root.join("icons/hicolor");
        let svg = theme.join("scalable/apps").join(format!("{name}.svg"));
        std::iter::once(svg)
            .chain(
                sizes
                    .iter()
                    .map(|n| theme.join(format!("{n}x{n}/apps/{name}.png"))),
            )
            .find(|path| path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
    })
}

pub(crate) fn prepare_directory() -> io::Result<PathBuf> {
    let data_home = data_home();
    let [user_flatpak_exports, system_flatpak_exports] = flatpak_exports(&data_home);
    let mut data_dirs = vec![data_home, user_flatpak_exports];
    let configured_data_dirs = env::var_os("XDG_DATA_DIRS")
        .map(|paths| {
            env::split_paths(&paths)
                .filter(|path| !path.as_os_str().is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|paths| !paths.is_empty());
    data_dirs.extend(configured_data_dirs.unwrap_or_else(|| {
        vec![
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ]
    }));
    if !data_dirs.contains(&system_flatpak_exports) {
        let insert_at = data_dirs
            .iter()
            .position(|path| path == Path::new("/usr/share"))
            .unwrap_or(data_dirs.len());
        data_dirs.insert(insert_at, system_flatpak_exports);
    }

    let cache_home =
        crate::gui_user_path(dirs::cache_dir()).unwrap_or_else(|| crate::home_dir().join(".cache"));
    let directory = cache_home.join("yuos-files/applications");
    fs::create_dir_all(&directory)?;

    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink()
            && entry.path().extension() == Some(OsStr::new("desktop"))
        {
            fs::remove_file(entry.path())?;
        }
    }

    let mut seen = HashSet::new();
    for data_dir in data_dirs {
        let source_root = data_dir.join("applications");
        if !source_root.is_dir() {
            continue;
        }

        for result in WalkDir::new(&source_root).min_depth(1) {
            let entry = match result {
                Ok(entry) => entry,
                Err(error) => {
                    log::warn!(
                        "failed to scan applications in {}: {error}",
                        source_root.display()
                    );
                    continue;
                }
            };
            if !entry.file_type().is_file() && !entry.file_type().is_symlink() {
                continue;
            }

            let path = entry.path();
            if !path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|extension| extension.eq_ignore_ascii_case("desktop"))
            {
                continue;
            }

            let Ok(relative) = path.strip_prefix(&source_root) else {
                continue;
            };
            let Some(id) = desktop_id(relative) else {
                log::warn!("skipping non-UTF-8 desktop entry {}", path.display());
                continue;
            };
            if seen.contains(&id) {
                continue;
            }

            let desktop_entry =
                match cosmic::desktop::fde::DesktopEntry::from_path::<&str>(path, None) {
                    Ok(entry) => entry,
                    Err(error) => {
                        log::warn!("failed to parse desktop entry {}: {error}", path.display());
                        continue;
                    }
                };
            if desktop_entry
                .desktop_entry("Hidden")
                .is_some_and(|value| value.eq_ignore_ascii_case("true"))
            {
                seen.insert(id);
                continue;
            }
            if ["NoDisplay", "Terminal"].into_iter().any(|key| {
                desktop_entry
                    .desktop_entry(key)
                    .is_some_and(|value| value.eq_ignore_ascii_case("true"))
            }) || desktop_entry.exec().is_none()
            {
                seen.insert(id);
                continue;
            }

            seen.insert(id.clone());
            let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            if let Err(error) = create_symlink(&target, &directory.join(id)) {
                log::warn!("failed to add {} to Applications: {error}", path.display());
            }
        }
    }

    Ok(directory)
}

fn desktop_id(path: &Path) -> Option<String> {
    let mut id = String::new();
    for component in path.components() {
        let Component::Normal(component) = component else {
            return None;
        };
        let component = component.to_str()?;
        if !id.is_empty() {
            id.push('-');
        }
        id.push_str(component);
    }
    Some(id)
}

#[cfg(unix)]
fn create_symlink(source: &Path, destination: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, destination)
}

#[cfg(windows)]
fn create_symlink(source: &Path, destination: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(source, destination)
}

#[cfg(test)]
mod tests {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/test/unit/applications.rs"
    ));
}
