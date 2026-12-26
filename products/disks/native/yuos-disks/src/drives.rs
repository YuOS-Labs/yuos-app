//! Drives and what is on them, through UDisks. It asks the owner for the password where one is needed.

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    os::fd::OwnedFd,
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value as Json, json};
use yuos_tools::{Result, text};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{Fd, ObjectPath, OwnedFd as BusFd, OwnedObjectPath, OwnedValue, Value},
};

/// Tells the window something by itself.
pub type Say = fn(&str, &Json);

type Interfaces = HashMap<String, HashMap<String, OwnedValue>>;
type Objects = HashMap<OwnedObjectPath, Interfaces>;
type Options<'a> = HashMap<&'a str, Value<'a>>;

const NAME: &str = "org.freedesktop.UDisks2";
/// Partitions that only the computer itself uses, by the type that says so.
const HIDDEN: [&str; 5] = [
    "c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
    "e3c9e316-0b5c-4db8-817d-f92df00215ae",
    "de94bba4-06d1-4d40-a16a-bfd50179d6ac",
    "21686148-6449-6e6f-744e-656564454649",
    "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f",
];

fn bus() -> Result<Connection> {
    Connection::system().map_err(text)
}

fn proxy<'a>(bus: &Connection, path: &'a str, interface: &str) -> Result<Proxy<'a>> {
    let interface = if interface.contains("DBus") { interface.to_owned() } else { format!("{NAME}.{interface}") };
    Proxy::new(bus, NAME, path, interface).map_err(text)
}

/// What UDisks says went wrong, without the name of the error.
fn trouble(error: zbus::Error) -> String {
    match &error {
        zbus::Error::MethodError(name, _, _) if name.contains("NotAuthorizedDismissed") => "stopped".into(),
        zbus::Error::MethodError(name, _, _) if name.contains("DeviceBusy") => "It is still in use.".into(),
        zbus::Error::MethodError(_, Some(said), _) => said.clone(),
        _ => error.to_string(),
    }
}

fn objects(bus: &Connection) -> Result<Objects> {
    proxy(bus, "/org/freedesktop/UDisks2", "org.freedesktop.DBus.ObjectManager")?.call("GetManagedObjects", &()).map_err(text)
}

struct About<'a>(&'a Interfaces);

impl About<'_> {
    fn get<T: TryFrom<OwnedValue>>(&self, interface: &str, name: &str) -> Option<T> {
        self.0.get(&format!("{NAME}.{interface}"))?.get(name)?.try_clone().ok()?.try_into().ok()
    }
    fn has(&self, interface: &str) -> bool {
        self.0.contains_key(&format!("{NAME}.{interface}"))
    }
    fn text(&self, interface: &str, name: &str) -> String {
        self.get(interface, name).unwrap_or_default()
    }
    fn yes(&self, interface: &str, name: &str) -> bool {
        self.get(interface, name).unwrap_or_default()
    }
    fn path(&self, interface: &str, name: &str) -> String {
        self.get::<OwnedObjectPath>(interface, name).map(|path| path.to_string()).unwrap_or_default()
    }
    fn mounts(&self) -> Vec<String> {
        let mounts: Vec<Vec<u8>> = self.get("Filesystem", "MountPoints").unwrap_or_default();
        mounts.iter().map(|path| String::from_utf8_lossy(path).trim_end_matches('\0').to_owned()).collect()
    }
}

fn of_system(mounts: &[String]) -> bool {
    mounts.iter().any(|mount| mount == "/" || ["/boot", "/efi", "/usr", "/var", "/home"].iter().any(|own| mount.starts_with(own)))
}

pub fn list() -> Result<Json> {
    let all = objects(&bus()?)?;
    let find = |path: &str| all.iter().find(|(own, _)| own.as_str() == path).map(|(_, about)| About(about));
    let mut found: Vec<(String, Json)> = Vec::new();
    for (path, about) in &all {
        let own = About(about);
        if !own.has("Block") || own.yes("Block", "HintIgnore") || own.has("Swapspace") || own.has("PartitionTable") {
            continue;
        }
        let kind = own.text("Partition", "Type").to_lowercase();
        let size: u64 = own.get("Block", "Size").unwrap_or_default();
        let mounts = own.mounts();
        let locked = own.has("Encrypted") && own.path("Encrypted", "CleartextDevice") == "/";
        let usable = own.has("Filesystem") || locked;
        let backing = own.path("Block", "CryptoBackingDevice");
        let holder = find(&backing).filter(|_| backing.len() > 1);
        let drive = holder.as_ref().unwrap_or(&own).path("Block", "Drive");
        let drive = find(&drive);
        let outside = drive.as_ref().is_some_and(|drive| drive.yes("Drive", "Removable") || ["usb", "sdio"].contains(&drive.text("Drive", "ConnectionBus").as_str()));
        let empty = outside && !own.has("Partition");
        if HIDDEN.contains(&kind.as_str()) || size == 0 || own.yes("Partition", "IsContainer") || !(usable || empty) || mounts.iter().any(|mount| mount.starts_with("/boot")) {
            continue;
        }
        // What is unlocked is shown instead of its lock.
        if own.has("Encrypted") && !locked {
            continue;
        }
        let space = mounts.first().and_then(|mount| rustix::fs::statvfs(mount.as_str()).ok());
        let drive_about = drive.map(|drive| about_drive(&drive));
        let label = own.text("Block", "IdLabel");
        let order = format!("{}{path}", if of_system(&mounts) { 0 } else if outside { 2 } else { 1 });
        found.push((order, json!({
            "block": path.as_str(), "label": label, "size": size, "kind": own.text("Block", "IdType"), "mount": mounts.first(),
            "total": space.as_ref().map(|space| space.f_blocks * space.f_frsize), "free": space.as_ref().map(|space| space.f_bavail * space.f_frsize),
            "used": space.as_ref().map(|space| (space.f_blocks - space.f_bfree) * space.f_frsize),
            "system": of_system(&mounts), "locked": locked, "outside": outside, "image": own.has("Loop"), "drive": drive_about,
        })));
    }
    found.sort_by(|(a, _), (b, _)| a.cmp(b));
    Ok(found.into_iter().map(|(_, volume)| volume).collect())
}

fn about_drive(drive: &About) -> Json {
    let name = format!("{} {}", drive.text("Drive", "Vendor"), drive.text("Drive", "Model")).trim().to_owned();
    let (nvme, ata) = (drive.has("NVMe.Controller"), drive.has("Drive.Ata"));
    let failing = if nvme {
        !drive.get::<Vec<String>>("NVMe.Controller", "SmartCriticalWarning").unwrap_or_default().is_empty()
    } else {
        drive.yes("Drive.Ata", "SmartFailing")
    };
    let warm = if nvme { drive.get::<u16>("NVMe.Controller", "SmartTemperature").map(f64::from) } else { drive.get::<f64>("Drive.Ata", "SmartTemperature") };
    let hours = drive.get::<u64>("NVMe.Controller", "SmartPowerOnHours").or_else(|| Some(drive.get::<u64>("Drive.Ata", "SmartPowerOnSeconds")? / 3600));
    json!({
        "name": name, "healthy": (nvme || ata).then_some(!failing), "hours": hours.filter(|hours| *hours > 0),
        "celsius": warm.filter(|warm| *warm > 0.0).map(|warm| (warm - 273.15).round()),
    })
}

// ---- What can be done with them

fn drive_of(bus: &Connection, block: &str) -> Result<String> {
    let drive: OwnedObjectPath = proxy(bus, block, "Block")?.get_property("Drive").map_err(trouble)?;
    Ok(drive.to_string())
}

pub fn mount(block: &str) -> Result<Json> {
    let mount: String = proxy(&bus()?, block, "Filesystem")?.call("Mount", &(Options::new(),)).map_err(trouble)?;
    Ok(json!({ "mount": mount }))
}

pub fn unlock(block: &str, password: &str) -> Result<Json> {
    let opened: OwnedObjectPath = proxy(&bus()?, block, "Encrypted")?.call("Unlock", &(password, Options::new())).map_err(trouble)?;
    mount(opened.as_str())
}

/// Everything on the same drive that is mounted, or unlocked, is let go of.
fn release(bus: &Connection, drive: &str) -> Result<()> {
    let all = objects(bus)?;
    let blocks = || all.iter().map(|(path, about)| (path.as_str(), About(about)));
    let on_drive: Vec<_> = blocks().filter(|(_, about)| about.path("Block", "Drive") == drive).map(|(path, _)| path).collect();
    for (path, about) in blocks() {
        let own = on_drive.contains(&path) || on_drive.contains(&about.path("Block", "CryptoBackingDevice").as_str());
        if own && !about.mounts().is_empty() {
            proxy(bus, path, "Filesystem")?.call::<_, _, ()>("Unmount", &(Options::new(),)).map_err(trouble)?;
        }
    }
    for path in on_drive {
        if all.iter().any(|(own, about)| own.as_str() == path && About(about).path("Encrypted", "CleartextDevice").len() > 1) {
            proxy(bus, path, "Encrypted")?.call::<_, _, ()>("Lock", &(Options::new(),)).map_err(trouble)?;
        }
    }
    Ok(())
}

pub fn eject(block: &str) -> Result<Json> {
    let bus = bus()?;
    let all = objects(&bus)?;
    let own = all.iter().find(|(path, _)| path.as_str() == block).map(|(_, about)| About(about)).ok_or("The drive is gone.")?;
    if own.has("Loop") {
        if !own.mounts().is_empty() {
            proxy(&bus, block, "Filesystem")?.call::<_, _, ()>("Unmount", &(Options::new(),)).map_err(trouble)?;
        }
        // It is gone by itself when it was set up to be.
        let _ = proxy(&bus, block, "Loop")?.call::<_, _, ()>("Delete", &(Options::new(),));
        return Ok(Json::Null);
    }
    let mut drive = drive_of(&bus, block)?;
    if drive == "/" {
        drive = drive_of(&bus, &own.path("Block", "CryptoBackingDevice"))?;
    }
    release(&bus, &drive)?;
    let drive = proxy(&bus, &drive, "Drive")?;
    if drive.get_property("CanPowerOff").unwrap_or(false) {
        drive.call::<_, _, ()>("PowerOff", &(Options::new(),)).map_err(trouble)?;
    } else if drive.get_property("Ejectable").unwrap_or(false) {
        drive.call::<_, _, ()>("Eject", &(Options::new(),)).map_err(trouble)?;
    }
    Ok(Json::Null)
}

/// The block that is the whole drive.
fn whole(bus: &Connection, block: &str) -> Result<String> {
    let all = objects(bus)?;
    let own = all.iter().find(|(path, _)| path.as_str() == block).map(|(_, about)| About(about)).ok_or("The drive is gone.")?;
    let table = own.path("Partition", "Table");
    Ok(if table.len() > 1 { table } else { block.to_owned() })
}

/// Nothing the system runs from is ever erased.
fn guard(bus: &Connection, block: &str) -> Result<()> {
    let all = objects(bus)?;
    let drive = drive_of(bus, block)?;
    let on_it = all.values().map(About).filter(|about| about.path("Block", "Drive") == drive);
    let own = all.iter().find(|(path, _)| path.as_str() == block).map(|(_, about)| About(about));
    let part = own.as_ref().is_some_and(|own| own.has("Partition"));
    let system = if part { own.is_some_and(|own| of_system(&own.mounts())) } else { on_it.into_iter().any(|about| of_system(&about.mounts())) };
    if system { Err("Yu OS runs from this drive.".into()) } else { Ok(()) }
}

pub fn format(block: &str, kind: &str, label: &str, all: bool) -> Result<Json> {
    if !["exfat", "ext4", "ntfs", "vfat"].contains(&kind) {
        return Err("That format is not known.".into());
    }
    let bus = bus()?;
    let block = if all { whole(&bus, block)? } else { block.to_owned() };
    guard(&bus, &block)?;
    let named = || Options::from([("label", Value::from(label)), ("tear-down", true.into()), ("update-partition-type", true.into())]);
    if !all {
        proxy(&bus, &block, "Block")?.call::<_, _, ()>("Format", &(kind, named())).map_err(trouble)?;
        return mount(&block);
    }
    release(&bus, &drive_of(&bus, &block)?)?;
    proxy(&bus, &block, "Block")?.call::<_, _, ()>("Format", &("gpt", Options::from([("tear-down", true.into())]))).map_err(trouble)?;
    let made: OwnedObjectPath = proxy(&bus, &block, "PartitionTable")?
        .call("CreatePartitionAndFormat", &(1u64 << 20, 0u64, "", label, Options::new(), kind, named()))
        .map_err(trouble)?;
    mount(made.as_str())
}

/// Opens an image such as an ISO like a disc.
pub fn attach(path: &str) -> Result<Json> {
    let bus = bus()?;
    let file: OwnedFd = File::open(path).map_err(text)?.into();
    let options = Options::from([("read-only", Value::from(true))]);
    let block: OwnedObjectPath = proxy(&bus, "/org/freedesktop/UDisks2/Manager", "Manager")?.call("LoopSetup", &(Fd::from(&file), options)).map_err(trouble)?;
    // Its partitions, if there are any, are found a moment later.
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        let all = objects(&bus)?;
        let own = |about: &About, path: &ObjectPath| path.as_str() == block.as_str() || about.path("Partition", "Table") == block.as_str();
        let found = all.iter().find(|(path, about)| own(&About(about), path) && About(about).has("Filesystem"));
        if let Some((path, about)) = found {
            let mount = match About(about).mounts().first() {
                Some(mount) => json!({ "mount": mount }),
                None => mount(path.as_str())?,
            };
            proxy(&bus, block.as_str(), "Loop")?.call::<_, _, ()>("SetAutoclear", &(true, Options::new())).map_err(trouble)?;
            return Ok(json!({ "block": path.as_str(), "mount": mount["mount"] }));
        }
        if Instant::now() > until {
            return Err("There is nothing to open in this image.".into());
        }
        thread::sleep(Duration::from_millis(150));
    }
}

/// Copies an image onto a drive, byte for byte, so that a computer can start from it.
pub fn write(path: &str, block: &str, say: Say) -> Result<Json> {
    let bus = bus()?;
    let block = whole(&bus, block)?;
    guard(&bus, &block)?;
    let mut image = File::open(path).map_err(text)?;
    let size = image.metadata().map_err(text)?.len();
    let room: u64 = proxy(&bus, &block, "Block")?.get_property("Size").map_err(trouble)?;
    if size > room {
        return Err("The image is larger than the drive.".into());
    }
    release(&bus, &drive_of(&bus, &block)?)?;
    let opened: BusFd = proxy(&bus, &block, "Block")?.call("OpenDevice", &("w", Options::new())).map_err(trouble)?;
    let mut drive = File::from(OwnedFd::from(opened));
    let (mut buffer, mut done) = (vec![0; 4 << 20], 0u64);
    loop {
        let read = image.read(&mut buffer).map_err(text)?;
        if read == 0 {
            break;
        }
        drive.write_all(&buffer[..read]).map_err(text)?;
        done += read as u64;
        // Without this the end would come all at once, minutes after the last step.
        if done % (64 << 20) < read as u64 {
            drive.sync_data().map_err(text)?;
        }
        say("writing", &json!({ "done": done, "size": size }));
    }
    drive.sync_all().map_err(text)?;
    Ok(Json::Null)
}
