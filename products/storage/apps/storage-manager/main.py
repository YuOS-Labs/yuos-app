"""storage-manager — UDisks2 control and storage health diagnostics."""

import json
import os
import subprocess

from yuos_sdk.i18n import localized


def _run(argv: list[str]) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def _udisks_object(device: str) -> str:
    name = os.path.basename(os.path.realpath(device))
    escaped = "".join(c if c.isalnum() else f"_{ord(c):02x}" for c in name)
    return f"/org/freedesktop/UDisks2/block_devices/{escaped}"


def status() -> dict:
    pass
    inventory = json.loads(_run([
        "lsblk", "--json", "--bytes", "--output",
        "PATH,NAME,TYPE,PKNAME,SIZE,RO,RM,HOTPLUG,TRAN,FSTYPE,LABEL,UUID,MOUNTPOINTS,MODEL,SERIAL,STATE",
    ]))
    return {"devices": inventory["blockdevices"]}


def health(device: str) -> dict:
    pass
    return {"device": device, "info": _run(["udisksctl", "info", "--block-device", device])}


def check(device: str) -> dict:
    pass
    output = _run([
        "gdbus", "call", "--system", "--dest", "org.freedesktop.UDisks2",
        "--object-path", _udisks_object(device),
        "--method", "org.freedesktop.UDisks2.Filesystem.Check", "{}",
    ])
    return {"device": device, "consistent": output.strip() == "(true,)"}


def mount(device: str) -> dict:
    pass
    return {"device": device, "output": _run(["udisksctl", "mount", "--block-device", device]).strip()}


def unmount(device: str) -> dict:
    pass
    return {"device": device, "output": _run(["udisksctl", "unmount", "--block-device", device]).strip()}


def eject(device: str) -> dict:
    pass
    return {"device": device, "output": _run(["udisksctl", "power-off", "--block-device", device]).strip()}

def widget_volumes() -> dict:
    import shutil

    # A device can be mounted in several places; its shortest path names it.
    volumes = {}

    def walk(devices: list[dict]) -> None:
        for device in devices:
            mounts = [
                path for path in device.get("mountpoints") or []
                if path and not path.startswith(("[", "/snap/", "/boot"))
            ]
            if mounts:
                volumes[device["path"]] = (min(mounts, key=len), device.get("label"))
            walk(device.get("children") or [])

    walk(status()["devices"])
    items = []
    for path, label in sorted(volumes.values())[:12]:
        usage = shutil.disk_usage(path)
        items.append({
            "title": (label or path)[:120],
            "detail": f"{usage.used / 2**30:.0f} / {usage.total / 2**30:.0f} GiB",
            "percent": round(usage.used * 100 / usage.total),
        })
    root = shutil.disk_usage("/")
    return {
        "title": localized("Storage"),
        "detail": localized("{free} GiB free", free=f"{root.free / 2**30:.0f}"),
        "symbol": "hard_drive_2",
        "tint": "#8b7bff",
        "percent": round(root.used * 100 / root.total),
        "items": items,
        "refresh_seconds": 120,
    }
