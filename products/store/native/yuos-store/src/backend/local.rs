//! Installers opened from a file: `.run` programs and AppImages.
//!
//! A `.run` is a program that can put anything anywhere, so the Store runs it
//! and records the Apps that appeared meanwhile. An AppImage is a single file;
//! the Store keeps a copy and describes it with the same `X-YuOS-AppImage`
//! desktop entry the desktop shell writes for a running AppImage.

use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::{self, Read},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, SystemTime},
};

use freedesktop_desktop_entry as fde;
use serde::{Deserialize, Serialize};

use super::{Backend, Package};
use crate::app_info::{AppIcon, AppInfo, AppProvide};
use crate::{AppId, AppstreamCache, Operation, OperationKind, fl};

const SOURCE_ID: &str = "local";
const APPIMAGE_KEY: &str = "X-YuOS-AppImage";
/// Provided by an App whose installer left an uninstaller behind.
const UNINSTALLER: &str = "com.yuos.Store.Uninstaller";

/// Directories many Apps share, so nothing in them belongs to one App.
const SHARED_DIRS: [&str; 7] =
    ["/", "/opt", "/usr", "/usr/bin", "/usr/lib", "/usr/local", "/usr/local/bin"];
const SHARED_HOME_DIRS: [&str; 5] = ["", ".config", ".local", ".local/bin", ".local/share"];

/// `$0` receives the exit code: the terminal does not report it.
const TERMINAL_SCRIPT: &str = r#""$@"; code=$?; echo "$code" >"$0"; exit "$code""#;

/// One at a time, so that new Apps belong to the installer that is running.
static OPERATION: Mutex<()> = Mutex::new(());
static RUNS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    Run,
    AppImage,
}

/// What one `.run` installed.
#[derive(Clone, Debug, Deserialize, Serialize)]
struct Record {
    id: String,
    name: String,
    desktop_files: Vec<PathBuf>,
    uninstaller: Vec<String>,
    /// The folder the installer made for the App in the user's home.
    directory: Option<PathBuf>,
}

impl Record {
    fn uninstaller(&self) -> Option<&[String]> {
        let program = Path::new(self.uninstaller.first()?);
        (program.is_relative() || program.exists()).then_some(&self.uninstaller)
    }
}

#[derive(Debug)]
pub struct Local {
    caches: Vec<AppstreamCache>,
}

impl Local {
    pub fn new(locale: &str) -> Self {
        Self {
            // No catalog; it only resolves icons.
            caches: vec![AppstreamCache::new(
                SOURCE_ID.to_string(),
                fl!("source-local"),
                Vec::new(),
                Vec::new(),
                locale,
            )],
        }
    }

    fn package(&self, id: AppId, info: AppInfo) -> Package {
        Package {
            id,
            icon: self.caches[0].icon(&info),
            info: Arc::new(info),
            version: String::new(),
            extra: HashMap::new(),
        }
    }

    fn installed_run(&self, record: Record) -> Option<Package> {
        let entries: Vec<_> = record
            .desktop_files
            .iter()
            .filter_map(|file| Some((file, read_entry(file)?)))
            .collect();
        if entries.is_empty() && !record.desktop_files.is_empty() {
            return None; // Removed outside the Store.
        }
        let mut info = new_info(record.name.clone());
        match entries.first() {
            Some((_, entry)) => describe(&mut info, entry),
            None => info.summary = fl!("local-no-apps"),
        }
        info.desktop_ids = entries.iter().map(|(file, _)| file_name(file)).collect();
        if record.uninstaller().is_some() {
            info.provides.push(AppProvide::Id(UNINSTALLER.to_string()));
        } else if let Some(directory) = record.directory.filter(|directory| directory.is_dir()) {
            info.package_paths.push(directory.to_string_lossy().into_owned());
        }
        Some(self.package(AppId::new(&record.id), info))
    }

    fn installed_appimage(&self, image: &Path, desktop_files: &[PathBuf]) -> Option<Package> {
        let (desktop_file, entry) = desktop_files
            .iter()
            .filter_map(|file| Some((file, read_entry(file)?)))
            .max_by_key(|(_, entry)| entry.icon().is_some())?;
        let mut info = new_info(short_name(image));
        describe(&mut info, &entry);
        let icon = icon_files(desktop_file).into_iter().find(|icon| icon.is_file());
        if let Some(icon) = icon {
            info.icons = vec![AppIcon::Local(icon.to_string_lossy().into_owned(), None, None, None)];
        }
        info.desktop_ids.push(file_name(desktop_file));
        info.package_paths.push(image.to_string_lossy().into_owned());
        Some(self.package(file_id(image).ok()?, info))
    }
}

impl Backend for Local {
    fn load_caches(&mut self, _refresh: bool) -> Result<(), Box<dyn Error>> {
        Ok(())
    }

    fn info_caches(&self) -> &[AppstreamCache] {
        &self.caches
    }

    fn installed(&self) -> Result<Vec<Package>, Box<dyn Error>> {
        let mut packages: Vec<_> = load_records()?
            .into_iter()
            .filter_map(|record| self.installed_run(record))
            .collect();
        packages.extend(
            appimages()
                .iter()
                .filter_map(|(image, desktop_files)| self.installed_appimage(image, desktop_files)),
        );
        Ok(packages)
    }

    fn updates(&self) -> Result<Vec<Package>, Box<dyn Error>> {
        Ok(Vec::new())
    }

    fn file_packages(&self, path: &str) -> Result<Vec<Package>, Box<dyn Error>> {
        let file = Path::new(path);
        let kind = kind(file).ok_or("not a .run or AppImage file")?;
        if kind == Kind::AppImage && appimage_type(file)?.is_none() {
            return Err("not an AppImage".into());
        }
        let id = file_id(file)?;
        if let Some(package) = self.installed()?.into_iter().find(|package| package.id == id) {
            return Ok(vec![package]);
        }
        let mut info = new_info(match kind {
            Kind::Run => makeself_label(file).unwrap_or_else(|| short_name(file)),
            Kind::AppImage => short_name(file),
        });
        info.summary = file_name(file);
        info.description = match kind {
            Kind::Run => fl!("local-run-about"),
            Kind::AppImage => fl!("local-appimage-about"),
        };
        info.package_paths.push(path.to_string());
        Ok(vec![self.package(id, info)])
    }

    fn operation(
        &self,
        op: &Operation,
        _f: Box<dyn FnMut(f32) + 'static>,
    ) -> Result<(), Box<dyn Error>> {
        let _guard = OPERATION.lock().unwrap_or_else(PoisonError::into_inner);
        for (id, info) in op.package_ids.iter().zip(&op.infos) {
            let file = info.package_paths.first().map(Path::new);
            match (&op.kind, file, file.and_then(kind)) {
                (OperationKind::Install, Some(file), Some(Kind::Run)) => {
                    install_run(file, id, &info.name, false)?;
                }
                (OperationKind::InstallAsAdmin, Some(file), Some(Kind::Run)) => {
                    install_run(file, id, &info.name, true)?;
                }
                (OperationKind::Install, Some(file), Some(Kind::AppImage)) => {
                    install_appimage(file)?;
                }
                (OperationKind::Uninstall { .. }, _, Some(Kind::AppImage)) => {
                    uninstall_appimage(id)?;
                }
                (OperationKind::Uninstall { .. }, _, _) => uninstall_run(id)?,
                _ => return Err(format!("unsupported local operation {:?}", op.kind).into()),
            }
        }
        Ok(())
    }
}

/// Whether the Store should offer to run this installer as administrator.
pub fn is_run_installer(info: &AppInfo) -> bool {
    info.package_paths.first().and_then(|path| kind(Path::new(path))) == Some(Kind::Run)
}

/// What uninstalling this App will do.
pub fn uninstall_warning(info: &AppInfo) -> String {
    let name = info.name.as_str();
    match info.package_paths.first() {
        Some(path) if kind(Path::new(path)) == Some(Kind::AppImage) => {
            fl!("uninstall-local-appimage")
        }
        Some(directory) => fl!("uninstall-local-directory", directory = directory.as_str()),
        None if info.provides.contains(&AppProvide::Id(UNINSTALLER.to_string())) => {
            fl!("uninstall-local-run", name = name)
        }
        None => fl!("uninstall-local-leftovers", name = name),
    }
}

// .run installers

fn install_run(file: &Path, id: &AppId, name: &str, admin: bool) -> Result<(), Box<dyn Error>> {
    let mode = fs::metadata(file)?.permissions().mode();
    if mode & 0o100 == 0 {
        fs::set_permissions(file, fs::Permissions::from_mode(mode | 0o100))?;
    }

    let started = SystemTime::now();
    let before = desktop_files();
    let command = [file.to_string_lossy().into_owned()];
    // Many installers start their App and stay until it closes.
    let finished = || changed_since(&before).iter().any(|file| is_running(file));
    let result = run(&command, admin || !is_elf(file), admin, finished);

    let mut changed = changed_since(&before);
    // Debian packages and AppImages have their own place in the Store.
    let packaged = yuos_sdk::packages::owners(&changed);
    changed.retain(|file| {
        !packaged.contains_key(file)
            && read_entry(file).is_some_and(|entry| entry.desktop_entry(APPIMAGE_KEY).is_none())
    });
    let (uninstallers, apps): (Vec<_>, Vec<_>) =
        changed.into_iter().partition(|file| is_uninstaller_name(file));
    // The exit code may be that of the App it started.
    if apps.is_empty() {
        result?;
    }
    let uninstaller = uninstallers
        .first()
        .and_then(|file| read_entry(file))
        .map(|entry| exec_arguments(&entry))
        .filter(|command| !command.is_empty())
        .or_else(|| Some(vec![find_uninstaller(&apps)?.to_string_lossy().into_owned()]))
        .unwrap_or_default();

    // The same App installed again, perhaps by a newer installer.
    let (replaced, mut records): (Vec<_>, Vec<_>) =
        load_records()?.into_iter().partition(|record| {
            record.id == id.raw() || record.desktop_files.iter().any(|file| apps.contains(file))
        });
    let directory = app_directories(&apps)
        .into_iter()
        .filter(|directory| is_own_directory(directory, started))
        .last()
        .or_else(|| replaced.into_iter().find_map(|record| record.directory));
    records.push(Record {
        id: id.raw().to_string(),
        name: name.to_string(),
        desktop_files: apps,
        uninstaller,
        directory,
    });
    save_records(&records)?;
    Ok(())
}

fn uninstall_run(id: &AppId) -> Result<(), Box<dyn Error>> {
    let mut records = load_records()?;
    let index = records
        .iter()
        .position(|record| record.id == id.raw())
        .ok_or_else(|| fl!("local-not-installed"))?;
    let record = &records[index];
    if let Some(command) = record.uninstaller() {
        let program = Path::new(&command[0]);
        let graphical = is_elf(program);
        let admin = !graphical && fs::metadata(program).is_ok_and(|meta| meta.uid() == 0);
        run(command, !graphical, admin, || false)?;
        // Closing an uninstaller without removing anything also ends well.
        let installed = |file: &PathBuf| {
            read_entry(file).is_some_and(|entry| program_of(&entry).is_none_or(|path| path.exists()))
        };
        if record.desktop_files.iter().any(installed) {
            return Err(fl!("local-uninstall-incomplete").into());
        }
    } else if let Some(directory) = &record.directory {
        match fs::remove_dir_all(directory) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        remove_commands(directory);
    }
    remove_files(&record.desktop_files)?;
    records.remove(index);
    save_records(&records)?;
    Ok(())
}

/// Removes the commands in `~/.local/bin` that led into a removed App.
fn remove_commands(directory: &Path) {
    let commands = dirs::home_dir().and_then(|home| fs::read_dir(home.join(".local/bin")).ok());
    for command in commands.into_iter().flatten().flatten() {
        if fs::read_link(command.path()).is_ok_and(|target| target.starts_with(directory)) {
            let _ = fs::remove_file(command.path());
        }
    }
}

/// The program's folder and the one above it, unless Apps share them.
fn app_directories(apps: &[PathBuf]) -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    let shared = |directory: &Path| {
        SHARED_DIRS.iter().any(|shared| directory == Path::new(shared))
            || SHARED_HOME_DIRS.iter().any(|shared| directory == home.join(shared))
    };
    apps.iter()
        .filter_map(|file| read_entry(file))
        .filter_map(|entry| fs::canonicalize(program_of(&entry)?).ok())
        .flat_map(|program| {
            program
                .ancestors()
                .skip(1)
                .take(2)
                .take_while(|directory| !shared(directory))
                .map(Path::to_path_buf)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A folder in the user's home that did not exist before `started`.
fn is_own_directory(directory: &Path, started: SystemTime) -> bool {
    dirs::home_dir().is_some_and(|home| directory.starts_with(home))
        && fs::metadata(directory)
            .and_then(|meta| meta.created())
            .is_ok_and(|created| created >= started)
}

fn find_uninstaller(apps: &[PathBuf]) -> Option<PathBuf> {
    app_directories(apps)
        .iter()
        .filter_map(|directory| fs::read_dir(directory).ok())
        .flat_map(|directory| directory.flatten().map(|item| item.path()))
        .find(|path| {
            is_uninstaller_name(path)
                && fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.mode() & 0o111 != 0)
        })
}

fn is_uninstaller_name(path: &Path) -> bool {
    let name = file_name(path).to_lowercase();
    // Qt installers call theirs a maintenance tool.
    name.contains("uninstall") || name.starts_with("maintenancetool")
}

/// Runs `command` until it ends or `finished` says so. A terminal shows and
/// answers programs that have no window of their own.
fn run(
    command: &[String],
    terminal: bool,
    admin: bool,
    finished: impl Fn() -> bool,
) -> Result<(), Box<dyn Error>> {
    let directory = Path::new(&command[0])
        .parent()
        .filter(|directory| directory.is_absolute())
        .unwrap_or(Path::new("/"));
    let result = data_dir()?
        .join(format!("installer-exit-code-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
    let mut process = if terminal {
        let _ = fs::remove_file(&result);
        let mut process = Command::new("/usr/local/bin/yu");
        process
            .args(["app", "yuos-term", "--gui", "-w"])
            .arg(directory)
            .args(["-e", "/bin/sh", "-c", TERMINAL_SCRIPT])
            .arg(&result);
        if admin {
            process.arg("/usr/bin/pkexec");
        }
        process.args(command);
        process
    } else {
        let mut process = Command::new(&command[0]);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("YUOS_") {
                process.env_remove(name);
            }
        }
        process.args(&command[1..]).current_dir(directory);
        process
    };
    let mut child =
        process.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if finished() {
            std::thread::spawn(move || {
                let _ = child.wait();
                let _ = fs::remove_file(result);
            });
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let code = if terminal {
        let code = fs::read_to_string(&result).ok().and_then(|code| code.trim().parse().ok());
        let _ = fs::remove_file(&result);
        code
    } else {
        status.code()
    };
    match code {
        Some(0) => Ok(()),
        Some(code) => Err(fl!("local-exit-code", code = code).into()),
        None => Err(fl!("local-not-finished").into()),
    }
}

/// Whether the program of a desktop entry is running.
fn is_running(desktop_file: &Path) -> bool {
    let Some(program) = read_entry(desktop_file).and_then(|entry| program_of(&entry)) else {
        return false;
    };
    let executable = fs::canonicalize(&program).unwrap_or_else(|_| program.clone());
    fs::read_dir("/proc").into_iter().flatten().flatten().any(|process| {
        let process = process.path();
        fs::read_link(process.join("exe")).is_ok_and(|exe| exe == executable)
            // A script is its interpreter's first argument.
            || fs::read(process.join("cmdline")).is_ok_and(|line| {
                line.split(|byte| *byte == 0).nth(1) == Some(program.as_os_str().as_encoded_bytes())
            })
    })
}

/// The name makeself gives an installer: `label="…"` in the script header.
fn makeself_label(file: &Path) -> Option<String> {
    let mut head = Vec::new();
    fs::File::open(file).ok()?.take(32 * 1024).read_to_end(&mut head).ok()?;
    String::from_utf8_lossy(&head).lines().find_map(|line| {
        let label = line.trim().strip_prefix("label=\"")?.strip_suffix('"')?;
        (!label.is_empty()).then(|| label.to_string())
    })
}

fn is_elf(file: &Path) -> bool {
    let mut magic = [0; 4];
    fs::File::open(file).is_ok_and(|mut file| file.read_exact(&mut magic).is_ok())
        && magic == *b"\x7fELF"
}

// AppImages

fn install_appimage(file: &Path) -> Result<(), Box<dyn Error>> {
    let directory = data_dir()?.join("appimages");
    fs::create_dir_all(&directory)?;
    let image = directory.join(file.file_name().ok_or("AppImage has no file name")?);
    let partial = directory.join(".partial");
    fs::copy(file, &partial)?;
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))?;
    fs::rename(&partial, &image)?;

    let unpacked = data_dir()?.join("appimage-contents");
    let _ = fs::remove_dir_all(&unpacked);
    let result = fs::create_dir_all(&unpacked)
        .and_then(|()| unpack_metadata(&image, &unpacked))
        .and_then(|root| add_appimage(&image, &root));
    let _ = fs::remove_dir_all(&unpacked);
    let old = match result {
        Ok(old) => old.filter(|old| *old != image),
        Err(error) => {
            let _ = fs::remove_file(&image);
            return Err(error.into());
        }
    };
    // The version this one replaces.
    if let Some(old) = old {
        remove_entries(&appimages().remove(&old).unwrap_or_default());
        if old.starts_with(&directory) {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

fn uninstall_appimage(id: &AppId) -> Result<(), Box<dyn Error>> {
    let (image, desktop_files) = appimages()
        .into_iter()
        .find(|(image, _)| file_id(image).is_ok_and(|image| image == *id))
        .ok_or_else(|| fl!("local-not-installed"))?;
    fs::remove_file(image)?;
    remove_entries(&desktop_files);
    Ok(())
}

fn remove_entries(desktop_files: &[PathBuf]) {
    for desktop_file in desktop_files {
        let _ = fs::remove_file(desktop_file);
        for icon in icon_files(desktop_file) {
            let _ = fs::remove_file(icon);
        }
    }
}

/// AppImages in the App list, each with its desktop entries.
fn appimages() -> BTreeMap<PathBuf, Vec<PathBuf>> {
    let mut images: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let applications = dirs::data_dir().map(|data| data.join("applications"));
    for file in fde::Iter::new(applications.into_iter()) {
        let image = read_entry(&file)
            .and_then(|entry| entry.desktop_entry(APPIMAGE_KEY).map(PathBuf::from))
            .filter(|image| image.is_file());
        if let Some(image) = image {
            images.entry(image).or_default().push(file);
        }
    }
    images
}

/// The AppImage format version, from the marker in its ELF header.
fn appimage_type(file: &Path) -> io::Result<Option<u8>> {
    let mut head = [0; 11];
    fs::File::open(file)?.read_exact(&mut head)?;
    Ok((head[8..10] == *b"AI" && matches!(head[10], 1 | 2)).then_some(head[10]))
}

/// Unpacks only the desktop entry and icons, following the layout the
/// AppImage runtime gives them. Type 1 has no such command.
fn unpack_metadata(image: &Path, directory: &Path) -> io::Result<PathBuf> {
    if appimage_type(image)? == Some(2) {
        for pattern in [
            "*.desktop", "usr/share/applications", ".DirIcon", "*.svg", "*.png",
            "usr/share/icons", "usr/share/pixmaps",
        ] {
            Command::new(image)
                .args(["--appimage-extract", pattern])
                .current_dir(directory)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?;
        }
    }
    Ok(directory.join("squashfs-root"))
}

/// Writes the desktop entry and icon, with the names and contents that
/// `runtime_icons.py` in the desktop shell uses. Returns the image the entry
/// pointed to before.
fn add_appimage(image: &Path, root: &Path) -> io::Result<Option<PathBuf>> {
    let mut desktop_files: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flat_map(|dir| dir.flatten().map(|item| item.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "desktop"))
        .collect();
    desktop_files.sort();
    let entry = desktop_files.first().and_then(|file| read_entry(file));
    let value = |key: &str| {
        entry
            .as_ref()
            .and_then(|entry| entry.desktop_entry(key))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };

    let stem = short_name(image);
    let wm_class = value("StartupWMClass")
        .or_else(|| value("Exec").and_then(|exec| exec_name(&exec)))
        .or_else(|| value("Name"))
        .unwrap_or_else(|| stem.clone());
    let slug = Some(slug(&wm_class)).filter(|slug| !slug.is_empty()).unwrap_or_else(|| slug(&stem));
    let id = format!("yuos-appimage-{slug}");

    let data = dirs::data_dir().ok_or_else(|| io::Error::other("no user data directory"))?;
    let desktop_file = data.join("applications").join(format!("{id}.desktop"));
    let mut lines = vec![
        "[Desktop Entry]".to_string(),
        "Version=1.0".to_string(),
        "Type=Application".to_string(),
        format!("Name={}", value("Name").unwrap_or(stem)),
    ];
    if let Some(comment) = value("Comment") {
        lines.push(format!("Comment={comment}"));
    }
    lines.push(format!("Exec={} %U", quote_exec(&image.to_string_lossy())));
    if let Some(icon) = find_icon(root, value("Icon").as_deref()) {
        let bytes = fs::read(icon)?;
        let [svg, png] = icon_files(&desktop_file);
        let target = if bytes.starts_with(b"\x89PNG") { png } else { svg };
        fs::create_dir_all(target.parent().expect("icon directory"))?;
        fs::write(target, bytes)?;
        lines.push(format!("Icon={id}"));
    }
    lines.push(format!("StartupWMClass={wm_class}"));
    if let Some(categories) = value("Categories") {
        lines.push(format!("Categories={categories}"));
    }
    let terminal = value("Terminal").is_some_and(|value| value.eq_ignore_ascii_case("true"));
    lines.extend([
        format!("Terminal={terminal}"),
        "NoDisplay=false".to_string(),
        format!("{APPIMAGE_KEY}={}", image.display()),
        String::new(),
    ]);

    let old = read_entry(&desktop_file)
        .and_then(|entry| entry.desktop_entry(APPIMAGE_KEY).map(PathBuf::from));
    fs::create_dir_all(desktop_file.parent().expect("applications directory"))?;
    fs::write(&desktop_file, lines.join("\n"))?;
    Ok(old)
}

fn find_icon(root: &Path, name: Option<&str>) -> Option<PathBuf> {
    let mut candidates = vec![root.join(".DirIcon")];
    if let Some(name) = name {
        let name = file_name(Path::new(name));
        let stem = name.trim_end_matches(".svg").trim_end_matches(".png");
        candidates.extend([root.join(format!("{stem}.svg")), root.join(format!("{stem}.png"))]);
        for size in ["scalable", "512x512", "256x256", "128x128", "64x64"] {
            let icons = root.join("usr/share/icons/hicolor").join(size).join("apps");
            candidates
                .extend([icons.join(format!("{stem}.svg")), icons.join(format!("{stem}.png"))]);
        }
    }
    candidates
        .into_iter()
        .find(|icon| fs::metadata(icon).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
}

/// Where the icon of an AppImage's desktop entry may be, as `[svg, png]`.
fn icon_files(desktop_file: &Path) -> [PathBuf; 2] {
    let name = desktop_file.file_stem().unwrap_or_default().to_string_lossy();
    let icons = dirs::data_dir().unwrap_or_default().join("icons/hicolor");
    [
        icons.join("scalable/apps").join(format!("{name}.svg")),
        icons.join("256x256/apps").join(format!("{name}.png")),
    ]
}

fn slug(value: &str) -> String {
    let mut slug = String::new();
    for character in value.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() || "._-".contains(character) {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches(|character| "._-".contains(character)).chars().take(80).collect()
}

/// The program name in an `Exec` line, without `env` and its assignments.
fn exec_name(exec: &str) -> Option<String> {
    exec.split_whitespace()
        .map(|token| token.trim_matches(|character| "\"'".contains(character)))
        .find(|token| {
            !token.is_empty() && *token != "env" && !token.contains('=') && !token.starts_with('%')
        })
        .map(|token| file_name(Path::new(token)))
}

fn quote_exec(path: &str) -> String {
    let mut quoted = String::from("\"");
    for character in path.chars() {
        match character {
            '\\' | '"' | '`' | '$' => quoted.extend(['\\', character]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

// Shared

fn kind(file: &Path) -> Option<Kind> {
    let extension = file.extension()?;
    if extension.eq_ignore_ascii_case("run") {
        Some(Kind::Run)
    } else if extension.eq_ignore_ascii_case("appimage") {
        Some(Kind::AppImage)
    } else {
        None
    }
}

/// Name and size: the same for a file and the Store's copy of it, and
/// different for another version with the same name.
fn file_id(file: &Path) -> io::Result<AppId> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    Ok(AppId::new(&format!("{stem}-{}", fs::metadata(file)?.len())))
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The file name without its version and architecture.
fn short_name(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let suffix = regex::Regex::new(r"(?i)[-_](?:v?\d[\w.+~-]*|x86_64|amd64|aarch64|arm64).*$")
        .expect("static version pattern");
    match suffix.replace(&stem, "") {
        name if name.is_empty() => stem.into_owned(),
        name => name.into_owned(),
    }
}

fn new_info(name: String) -> AppInfo {
    AppInfo {
        source_id: SOURCE_ID.to_string(),
        source_name: fl!("source-local"),
        name,
        developer_name: fl!("unknown-developer"),
        ..Default::default()
    }
}

fn describe(info: &mut AppInfo, entry: &fde::DesktopEntry) {
    let locales = crate::localize::desktop_languages();
    if let Some(name) = entry.name(&locales) {
        info.name = name.into_owned();
    }
    info.summary = entry.comment(&locales).unwrap_or_default().into_owned();
    if let Some(icon) = entry.icon() {
        info.icons.push(if icon.starts_with('/') {
            AppIcon::Local(icon.to_string(), None, None, None)
        } else {
            AppIcon::Stock(icon.to_string())
        });
    }
}

fn read_entry(file: &Path) -> Option<fde::DesktopEntry> {
    fde::DesktopEntry::from_path(file, Some(&crate::localize::desktop_languages())).ok()
}

fn exec_arguments(entry: &fde::DesktopEntry) -> Vec<String> {
    entry
        .exec()
        .and_then(shlex::split)
        .unwrap_or_default()
        .into_iter()
        .filter(|argument| !argument.starts_with('%'))
        .collect()
}

/// The first absolute path in an `Exec` line.
fn program_of(entry: &fde::DesktopEntry) -> Option<PathBuf> {
    exec_arguments(entry).into_iter().map(PathBuf::from).find(|argument| argument.is_absolute())
}

fn changed_since(before: &HashMap<PathBuf, (i64, i64)>) -> Vec<PathBuf> {
    let mut changed: Vec<_> = desktop_files()
        .into_iter()
        .filter(|(file, stamp)| before.get(file) != Some(stamp))
        .map(|(file, _)| file)
        .collect();
    changed.sort();
    changed
}

/// Every App entry an installer can add, with the time it last changed.
fn desktop_files() -> HashMap<PathBuf, (i64, i64)> {
    let directories = dirs::data_dir()
        .map(|data| data.join("applications"))
        .into_iter()
        .chain(["/usr/local/share/applications".into(), "/usr/share/applications".into()]);
    fde::Iter::new(directories)
        .filter_map(|file| {
            let meta = fs::metadata(&file).ok()?;
            Some((file, (meta.ctime(), meta.ctime_nsec())))
        })
        .collect()
}

fn remove_files(files: &[PathBuf]) -> Result<(), Box<dyn Error>> {
    let mut protected = Vec::new();
    for file in files {
        match fs::remove_file(file) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => protected.push(file),
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    if !protected.is_empty() {
        let status = Command::new("/usr/bin/pkexec")
            .args(["--disable-internal-agent", "/usr/bin/rm", "-f", "--"])
            .args(protected)
            .status()?;
        if !status.success() {
            return Err(fl!("local-not-finished").into());
        }
    }
    Ok(())
}

fn data_dir() -> io::Result<PathBuf> {
    std::env::var_os("YUOS_DATA_DIR")
        .map(PathBuf::from)
        .filter(|directory| directory.is_absolute())
        .ok_or_else(|| io::Error::other("the Store has no data directory"))
}

fn load_records() -> io::Result<Vec<Record>> {
    match fs::read(data_dir()?.join("local-installs.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn save_records(records: &[Record]) -> io::Result<()> {
    let file = data_dir()?.join("local-installs.json");
    let partial = file.with_extension("partial");
    fs::write(&partial, serde_json::to_vec_pretty(records)?)?;
    fs::rename(partial, file)
}
