"""apps-manager — list, find, install and uninstall apps (Debian packages and Flatpak)."""

import configparser
import json
import os
import re
import subprocess
from pathlib import Path

HOME = Path.home()
FLATPAK_EXPORTS = {
    "user": HOME / ".local/share/flatpak/exports/share/applications",
    "system": Path("/var/lib/flatpak/exports/share/applications"),
}
YUOS_APPS = Path("/usr/lib/yuos/apps")
# Packages the OS itself needs; kept in sync with yuos_sdk::packages::CORE.
CORE = {
    "yuos-core", "yuos-app-activity-monitor", "yuos-app-browser", "yuos-app-capture",
    "yuos-app-settings", "yuos-app-files", "yuos-app-store", "yuos-app-launcher",
    "yuos-app-notifications", "yuos-apps-agent", "quickshell", "xwayland",
}
PACKAGE = re.compile(r"^[a-z0-9][a-z0-9+.-]+$")
FLATPAK_ID = re.compile(r"^[A-Za-z0-9_-]+(\.[A-Za-z0-9_-]+){2,}$")


def _run(*argv: str, env: dict | None = None) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, env=env, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def _desktop_dirs() -> list[Path]:
    data_dirs = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    dirs = [HOME / ".local/share/applications"]
    dirs += [Path(item) / "applications" for item in data_dirs.split(":") if item]
    dirs += FLATPAK_EXPORTS.values()
    return list(dict.fromkeys(dirs))


def _entry(path: Path) -> dict | None:
    parser = configparser.ConfigParser(interpolation=None, strict=False)
    parser.optionxform = str
    try:
        parser.read(path, encoding="utf-8")
        entry = parser["Desktop Entry"]
    except (configparser.Error, KeyError, UnicodeDecodeError):
        return None
    if (
        entry.get("Type", "Application") != "Application"
        or entry.get("NoDisplay") == "true"
        or entry.get("Hidden") == "true"
        or not entry.get("Exec")
        or not entry.get("Name")
    ):
        return None
    return {"name": entry["Name"], "flatpak": entry.get("X-Flatpak")}


def _owners(paths: list[Path]) -> dict[str, str]:
    if not paths:
        return {}
    result = subprocess.run(
        ["dpkg-query", "-S", *map(str, paths)], capture_output=True, text=True, check=False
    )
    owners = {}
    for line in result.stdout.splitlines():
        packages, _, path = line.partition(": ")
        package = packages.split(", ")[0].split(":")[0].strip()
        if package and not packages.startswith("diversion"):
            owners[path] = package
    return owners


def _removable(packages: set[str]) -> set[str]:
    if not packages:
        return set()
    result = subprocess.run(
        ["dpkg-query", "-W", "-f=${Package} ${Essential}\\n", *sorted(packages)],
        capture_output=True, text=True, check=False,
    )
    return {
        package
        for package, _, essential in (line.partition(" ") for line in result.stdout.splitlines())
        if essential != "yes" and package not in CORE
    }


def installed() -> dict:
    apps, seen, packaged = [], set(), {}
    for directory in _desktop_dirs():
        if not directory.is_dir():
            continue
        scope = next((name for name, path in FLATPAK_EXPORTS.items() if path == directory), None)
        for path in sorted(directory.glob("*.desktop")):
            if path.name in seen or not (entry := _entry(path)):
                continue
            seen.add(path.name)
            if scope:
                apps.append({
                    "name": entry["name"], "source": "flatpak", "scope": scope,
                    "id": entry["flatpak"] or path.stem, "removable": True,
                })
            else:
                packaged[str(path)] = entry["name"]
    if YUOS_APPS.is_dir():
        for directory in sorted(YUOS_APPS.iterdir()):
            try:
                name = json.loads((directory / "app.json").read_text()).get("name")
            except (OSError, json.JSONDecodeError):
                continue
            if isinstance(name, dict):
                name = name.get("en")
            packaged[str(directory)] = name or directory.name
    owners = _owners([Path(path) for path in packaged])
    removable = _removable(set(owners.values()))
    by_package: dict[str, dict] = {}
    for path, name in packaged.items():
        package = owners.get(path)
        if not package:
            continue
        app = by_package.setdefault(package, {
            "name": name, "source": "apt", "id": package, "removable": package in removable,
        })
        if path.startswith(str(YUOS_APPS)):
            app["name"] = name
    apps += sorted(by_package.values(), key=lambda app: app["name"].lower())
    return {"apps": apps}


def search(query: str, limit: int = 10) -> dict:
    limit = max(1, min(int(limit), 30))
    flatpak = []
    result = subprocess.run(
        ["flatpak", "search", "--columns=application,name,description,remotes", query],
        capture_output=True, text=True, check=False,
    )
    for line in result.stdout.splitlines()[:limit]:
        fields = line.split("\t")
        if len(fields) == 4 and FLATPAK_ID.match(fields[0]):
            flatpak.append({
                "source": "flatpak", "id": fields[0], "name": fields[1],
                "description": fields[2], "remote": fields[3].split(",")[0],
            })
    apt = []
    result = subprocess.run(
        ["apt-cache", "search", "--names-only", query], capture_output=True, text=True, check=False
    )
    for line in result.stdout.splitlines()[:limit]:
        package, _, description = line.partition(" - ")
        apt.append({"source": "apt", "id": package, "description": description})
    return {"results": flatpak + apt}


def _check(source: str, app_id: str, scope: str) -> None:
    if source == "flatpak":
        if not FLATPAK_ID.match(app_id):
            raise RuntimeError(f"invalid Flatpak app id {app_id}")
        if scope not in FLATPAK_EXPORTS:
            raise RuntimeError("scope must be system or user")
    elif source == "apt":
        if not PACKAGE.match(app_id):
            raise RuntimeError(f"invalid package name {app_id}")
    else:
        raise RuntimeError("source must be apt or flatpak")


def _apt(*argv: str) -> None:
    _run("pkexec", "env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "-y", *argv)


def install(source: str, id: str, scope: str = "system", remote: str = "flathub") -> dict:
    _check(source, id, scope)
    if source == "flatpak":
        _run("flatpak", "install", "--noninteractive", f"--{scope}", remote, id)
    else:
        _apt("install", id)
    return {"installed": id, "source": source}


def uninstall(source: str, id: str, scope: str = "system") -> dict:
    _check(source, id, scope)
    if source == "flatpak":
        _run("flatpak", "uninstall", "--noninteractive", f"--{scope}", id)
        return {"uninstalled": id, "source": source}
    if id not in _removable({id}):
        raise RuntimeError(f"{id} is part of the system and cannot be uninstalled")
    plan = _run("apt-get", "-s", "remove", id)
    others = sorted({
        line.split()[1] for line in plan.splitlines() if line.startswith("Remv ")
    } - {id})
    if others:
        raise RuntimeError(
            f"uninstalling {id} would also remove {', '.join(others)}; not removed"
        )
    _apt("remove", id)
    return {"uninstalled": id, "source": source}
