use crate::fl;
use crate::mime_icon::mime_for_path;
use crate::operation::{Controller, OpReader, OperationError, OperationErrorType};
use cosmic::iced::futures;
use jiff::Zoned;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::SystemTime;
use zip::result::ZipError;

pub const SUPPORTED_ARCHIVE_TYPES: &[&str] = &[
    "application/gzip",
    "application/java-archive",
    "application/vnd.android.package-archive",
    "application/vnd.ms-cab-compressed",
    "application/vnd.rar",
    "application/x-7z-compressed",
    "application/x-arj",
    "application/x-bzip",
    "application/x-bzip2",
    "application/x-cpio",
    "application/x-java-archive",
    "application/x-lha",
    "application/x-lzma",
    "application/x-lzma-compressed-tar",
    "application/x-rpm",
    "application/x-xar",
    "application/x-xz",
    "application/x-zstd-compressed-tar",
    "application/zstd",
    "application/x-compressed-tar",
    "application/x-tar",
    "application/zip",
    #[cfg(feature = "bzip2")]
    "application/x-bzip-compressed-tar",
    #[cfg(feature = "bzip2")]
    "application/x-bzip2-compressed-tar",
    #[cfg(feature = "lzma-rust2")]
    "application/x-xz-compressed-tar",
];

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    ".tar.bz2",
    ".tar.gz",
    ".tar.lzma",
    ".tar.xz",
    ".tar.zst",
    ".tgz",
    ".tar",
    ".zip",
    ".7z",
    ".rar",
    ".gz",
    ".bz2",
    ".xz",
    ".zst",
    ".lzma",
    ".cab",
    ".rpm",
    ".jar",
    ".apk",
];

pub fn extract(
    path: &Path,
    new_dir: &Path,
    password: &Option<String>,
    controller: &Controller,
) -> Result<(), OperationError> {
    let mime = mime_for_path(path, None, false);
    let password = password.as_deref();
    // The type may only tell how the tar in it was compressed.
    let within_tar = path.file_stem().is_some_and(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|kind| kind == "tar")
    });
    match mime.essence_str() {
        "application/x-compressed-tar" => {
            OpReader::new(path, controller.clone())
                .map(io::BufReader::new)
                .map(flate2::read::GzDecoder::new)
                .map(tar::Archive::new)
                .and_then(|mut archive| archive.unpack(new_dir))
                .map_err(|e| OperationError::from_err(e, controller))?;
        }
        "application/x-tar" => OpReader::new(path, controller.clone())
            .map(io::BufReader::new)
            .map(tar::Archive::new)
            .and_then(|mut archive| archive.unpack(new_dir))
            .map_err(|e| OperationError::from_err(e, controller))?,
        "application/zip" => fs::File::open(path)
            .map(io::BufReader::new)
            .map(zip::ZipArchive::new)
            .map_err(|e| OperationError::from_err(e, controller))?
            .and_then(move |mut archive| {
                zip_extract(&mut archive, new_dir, password, controller.clone())
            })
            .map_err(|e| match e {
                ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED)
                | ZipError::InvalidPassword => {
                    OperationError::from_kind(OperationErrorType::PasswordRequired, controller)
                }
                _ => OperationError::from_err(e, controller),
            })?,
        #[cfg(feature = "bzip2")]
        "application/x-bzip-compressed-tar" | "application/x-bzip2-compressed-tar" => {
            OpReader::new(path, controller.clone())
                .map(io::BufReader::new)
                .map(bzip2::read::BzDecoder::new)
                .map(tar::Archive::new)
                .and_then(|mut archive| archive.unpack(new_dir))
                .map_err(|e| OperationError::from_err(e, controller))?
        }
        #[cfg(feature = "lzma-rust2")]
        "application/x-xz-compressed-tar" => {
            OpReader::new(path, controller.clone())
                .map(io::BufReader::new)
                .map(|reader| lzma_rust2::XzReader::new(reader, true))
                .map(tar::Archive::new)
                .and_then(|mut archive| archive.unpack(new_dir))
                .map_err(|e| OperationError::from_err(e, controller))?;
        }
        kind if within_tar && SUPPORTED_ARCHIVE_TYPES.contains(&kind) => {
            fs::create_dir_all(new_dir).map_err(|e| OperationError::from_err(e, controller))?;
            let mut tar = Command::new("tar");
            unpack(tar.arg("-xaf").arg(path).arg("-C").arg(new_dir), controller)?;
        }
        // 7-Zip comes without RAR, whose code isn't free.
        "application/vnd.rar" => {
            let mut unar = Command::new("unar");
            unar.args(["-quiet", "-no-directory", "-output-directory"]);
            unar.arg(new_dir);
            if let Some(password) = password {
                unar.args(["-password", password]);
            }
            unpack(unar.arg(path), controller).map_err(|e| match (password, e.kind) {
                // A wrong password looks like a broken archive to it.
                (Some(_), OperationErrorType::Generic(_)) => {
                    OperationError::from_kind(OperationErrorType::PasswordRequired, controller)
                }
                (_, kind) => OperationError { kind },
            })?;
        }
        kind if SUPPORTED_ARCHIVE_TYPES.contains(&kind) => {
            let mut output = OsString::from("-o");
            output.push(new_dir);
            // Even an empty password keeps it from asking for one.
            let password = format!("-p{}", password.unwrap_or_default());
            let mut seven = Command::new("7z");
            seven
                .args(["x", "-y", "-bd", "-bsp1", &password])
                .arg(output);
            unpack(seven.arg("--").arg(path), controller)?;
        }
        _ => Err(OperationError::from_err(
            fl!("error-archive-type", kind = mime.essence_str()),
            controller,
        ))?,
    }
    Ok(())
}

/// Runs a program that unpacks, follows the percentage it prints and stops it when asked to.
fn unpack(command: &mut Command, controller: &Controller) -> Result<(), OperationError> {
    let failed = |e: io::Error| OperationError::from_err(e, controller);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(failed)?;
    let errors = child.stderr.take().map(|mut errors| {
        thread::spawn(move || {
            let mut said = Vec::new();
            let _ = errors.read_to_end(&mut said);
            said
        })
    });
    let mut said = Vec::new();
    if let Some(mut output) = child.stdout.take() {
        let mut part = [0; 4096];
        while let Ok(count @ 1..) = output.read(&mut part) {
            if let Err(state) = futures::executor::block_on(controller.check()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(OperationError::from_state(state, controller));
            }
            said.extend_from_slice(&part[..count]);
            let now = String::from_utf8_lossy(&part[..count]);
            let percent = now.rfind('%').and_then(|at| {
                let digits = now[..at].rsplit(|c: char| !c.is_ascii_digit()).next()?;
                digits.parse::<f32>().ok()
            });
            if let Some(percent) = percent {
                controller.set_progress(percent / 100.0);
            }
        }
    }
    if child.wait().map_err(failed)?.success() {
        return Ok(());
    }
    said.extend(
        errors
            .and_then(|errors| errors.join().ok())
            .unwrap_or_default(),
    );
    let said = String::from_utf8_lossy(&said);
    if said.to_lowercase().contains("password") {
        return Err(OperationError::from_kind(
            OperationErrorType::PasswordRequired,
            controller,
        ));
    }
    let last = said
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty());
    Err(OperationError::from_err(
        last.unwrap_or_default(),
        controller,
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ZipTarget {
    Ancestor,
    NewDirectory,
    Directory,
    NewFile,
}

// Descend one component at a time and keep the output directory pinned.
struct ZipDir {
    file: fs::File,
    #[cfg(not(unix))]
    path: PathBuf,
    #[cfg(not(unix))]
    parents: Vec<fs::File>,
}

#[cfg(unix)]
impl ZipDir {
    fn start(path: &Path) -> io::Result<Self> {
        let file = fs::File::open(if path.is_absolute() { "/" } else { "." })?;
        Ok(Self { file })
    }

    fn open_child(&self, name: &OsStr, target: ZipTarget) -> io::Result<fs::File> {
        use std::ffi::CString;
        use std::os::fd::{AsRawFd, FromRawFd};
        use std::os::unix::ffi::OsStrExt;

        let name = CString::new(name.as_bytes())?;
        if target == ZipTarget::NewDirectory {
            // SAFETY: both the parent handle and the component are live for mkdirat.
            if unsafe { libc::mkdirat(self.file.as_raw_fd(), name.as_ptr(), 0o700) } < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        let flags = match target {
            ZipTarget::NewFile => libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            #[cfg(target_os = "linux")]
            ZipTarget::Ancestor => libc::O_PATH | libc::O_DIRECTORY,
            _ => libc::O_RDONLY | libc::O_DIRECTORY,
        };
        let flags = flags | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: the directory and NUL-terminated component live through the call.
        let fd = unsafe { libc::openat(self.file.as_raw_fd(), name.as_ptr(), flags, 0o600u32) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: openat returned a new descriptor owned by this File.
        Ok(unsafe { fs::File::from_raw_fd(fd) })
    }
}

#[cfg(not(unix))]
impl ZipDir {
    fn start(path: &Path) -> io::Result<Self> {
        let path = path
            .ancestors()
            .last()
            .filter(|base| !base.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        Ok(Self {
            file: Self::open_dir(path, false)?,
            path: path.to_owned(),
            parents: Vec::new(),
        })
    }

    fn open_dir(path: &Path, writable: bool) -> io::Result<fs::File> {
        let mut options = fs::File::options();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
            const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
            const FILE_READ_ATTRIBUTES: u32 = 0x80;
            const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
            // Deny write/delete sharing while descendants are in use.
            let write = if writable { FILE_WRITE_ATTRIBUTES } else { 0 };
            options
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .share_mode(1)
                .access_mode(FILE_READ_ATTRIBUTES | write);
        }
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        if !metadata.is_dir() || fs::symlink_metadata(path)?.is_symlink() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(file)
    }

    fn open_child(&self, name: &OsStr, target: ZipTarget) -> io::Result<fs::File> {
        #[cfg(windows)]
        if name.as_encoded_bytes().contains(&b':')
            || name.as_encoded_bytes().ends_with(b" ")
            || name.as_encoded_bytes().ends_with(b".")
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let path = self.path.join(name);
        match target {
            ZipTarget::NewFile => return fs::File::create_new(path),
            ZipTarget::NewDirectory => fs::create_dir(&path)?,
            _ => {}
        }
        Self::open_dir(&path, target != ZipTarget::Ancestor)
    }
}

impl ZipDir {
    fn descend(&mut self, name: &OsStr, target: ZipTarget) -> io::Result<()> {
        let child = self.open_child(name, target)?;
        #[cfg(not(unix))]
        {
            self.path.push(name);
            self.parents.push(std::mem::replace(&mut self.file, child));
        }
        #[cfg(unix)]
        {
            self.file = child;
        }
        Ok(())
    }

    fn create_root(path: &Path) -> io::Result<Self> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let mut dir = Self::start(parent)?;
        for component in parent.components() {
            match component {
                Component::Normal(name) => dir.descend(name, ZipTarget::Ancestor)?,
                Component::ParentDir => return Err(io::ErrorKind::InvalidInput.into()),
                _ => {}
            }
        }
        // The operation selected a fresh directory. Never merge with an existing tree.
        dir.descend(name, ZipTarget::NewDirectory)?;
        Ok(dir)
    }

    fn walk(&self, path: &Path, mut target: impl FnMut(&Path) -> ZipTarget) -> io::Result<Self> {
        let mut dir = Self {
            file: self.file.try_clone()?,
            #[cfg(not(unix))]
            path: self.path.clone(),
            #[cfg(not(unix))]
            parents: Vec::new(),
        };
        let mut relative = PathBuf::new();
        for component in path.components() {
            let Component::Normal(name) = component else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            relative.push(name);
            dir.descend(name, target(&relative))?;
        }
        Ok(dir)
    }
}

fn finish_zip_entry(file: &fs::File, mode: u32, modified: Option<SystemTime>) -> io::Result<()> {
    if let Some(modified) = modified {
        file.set_modified(modified)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode & 0o755))?;
    }
    let _ = file.sync_all();
    Ok(())
}

// Adapted from https://docs.rs/zip/latest/zip/read/struct.ZipArchive.html#method.extract
fn zip_extract<R: io::Read + io::Seek, P: AsRef<Path>>(
    archive: &mut zip::ZipArchive<R>,
    directory: P,
    password: Option<&str>,
    controller: Controller,
) -> zip::result::ZipResult<()> {
    let root = ZipDir::create_root(directory.as_ref())?;
    let mut buffer = vec![0; 4 * 1024 * 1024];
    let total_files = archive.len();
    let mut directories = BTreeMap::from([(PathBuf::new(), (0o700, None))]);

    for i in 0..total_files {
        futures::executor::block_on(async {
            controller
                .check()
                .await
                .map_err(|s| io::Error::other(OperationError::from_state(s, &controller)))
        })?;

        controller.set_progress(i as f32 / total_files as f32);

        let mut file = match password {
            None => archive.by_index(i),
            Some(pwd) => archive.by_index_decrypt(i, pwd.as_bytes()),
        }?;

        let is_dir = file.is_dir();
        let mode = file
            .unix_mode()
            .unwrap_or(if is_dir { 0o700 } else { 0o600 });
        let kind = mode & 0o170000;
        // Some archives store permissions without Unix type bits.
        let expected = if is_dir { 0o040000 } else { 0o100000 };
        if file.is_symlink() || (kind != 0 && kind != expected) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                fl!("error-open-writing", path = file.name().to_owned()),
            )
            .into());
        }

        let invalid_path = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                fl!("name-invalid", filename = file.name().to_owned()),
            )
        };
        let filepath = file.enclosed_name().ok_or_else(invalid_path)?;
        let relative = filepath.strip_prefix(".").unwrap_or(&filepath);

        let modified = file.last_modified().and_then(zip_date_time_to_system_time);
        let parent = if is_dir {
            relative
        } else {
            relative.parent().ok_or_else(invalid_path)?
        };
        let dir = root.walk(parent, |path| {
            if directories.contains_key(path) {
                ZipTarget::Directory
            } else {
                directories.insert(path.to_owned(), (0o700, None));
                ZipTarget::NewDirectory
            }
        })?;
        if is_dir {
            directories.insert(relative.to_owned(), (mode, modified));
            continue;
        }

        let total = file.size();
        let name = relative.file_name().ok_or_else(invalid_path)?;
        let mut outfile = dir.open_child(name, ZipTarget::NewFile)?;
        let mut current = 0;
        loop {
            futures::executor::block_on(async {
                controller
                    .check()
                    .await
                    .map_err(|s| io::Error::other(OperationError::from_state(s, &controller)))
            })?;

            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            outfile.write_all(&buffer[..count])?;
            current += count as u64;

            if current < total {
                let file_progress = current as f32 / total as f32;
                let total_progress = (i as f32 + file_progress) / total_files as f32;
                controller.set_progress(total_progress);
            }
        }

        finish_zip_entry(&outfile, mode, modified)?;
    }

    // A path sorts before its descendants. Finish children while parents are still writable.
    for (path, (mode, modified)) in directories.into_iter().rev() {
        let dir = root.walk(&path, |_| ZipTarget::Directory)?;
        finish_zip_entry(&dir.file, mode, modified)?;
    }

    Ok(())
}

fn zip_date_time_to_system_time(date_time: zip::DateTime) -> Option<SystemTime> {
    let dt = DateTime::new(
        date_time.year() as i16,
        date_time.month() as i8,
        date_time.day() as i8,
        date_time.hour() as i8,
        date_time.minute() as i8,
        date_time.second() as i8,
        0,
    )
    .ok()?;
    TimeZone::system()
        .to_ambiguous_zoned(dt)
        .later()
        .ok()
        .map(SystemTime::from)
}

pub fn system_time_to_zip_date_time(system_time: SystemTime) -> Option<zip::DateTime> {
    let date_time = Zoned::try_from(system_time).ok()?;

    zip::DateTime::from_date_and_time(
        date_time.year() as u16,
        date_time.month() as u8,
        date_time.day() as u8,
        date_time.hour() as u8,
        date_time.minute() as u8,
        date_time.second() as u8,
    )
    .ok()
}
