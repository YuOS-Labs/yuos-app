"""accessibility-manager — screen reader and visual aids, as the Accessibility pages do."""

import json
import subprocess
from pathlib import Path


A11Y_STATUS = ("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status")
COMP = Path.home() / ".config/cosmic/com.yuos.Comp/v1"
READER_MARKER = Path.home() / ".config/yuos/screen-reader"


def _run(*argv: str) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def _read(key: str) -> str:
    try:
        return (COMP / key).read_text().strip()
    except FileNotFoundError:
        return ""


def _write(key: str, value: str) -> None:
    COMP.mkdir(parents=True, exist_ok=True)
    tmp = COMP / f".{key}.tmp"
    tmp.write_text(value)
    tmp.replace(COMP / key)


def _reload() -> None:
    output = _run("hyprctl", "reload").strip()
    if output != "ok":
        raise RuntimeError(output)


def status():
    screen_reader = _run(
        "busctl", "--user", "--json=short", "get-property", *A11Y_STATUS, "ScreenReaderEnabled"
    )
    active = _read("screen_filter_active") == "true"
    return {
        "screen_reader": json.loads(screen_reader)["data"],
        "magnifier": _read("magnifier_enabled") == "true",
        "invert": _read("screen_inverted") == "true",
        "filter": (_read("screen_filter").strip('"').lower() or "greyscale") if active else "off",
    }


def set_toggle(toggle, state):
    enabled = state == "on"
    if toggle == "screen-reader":
        _run(
            "busctl", "--user", "set-property", *A11Y_STATUS,
            "ScreenReaderEnabled", "b", str(enabled).lower(),
        )
        if enabled:
            READER_MARKER.parent.mkdir(parents=True, exist_ok=True)
            READER_MARKER.touch()
        else:
            READER_MARKER.unlink(missing_ok=True)
        _run("systemctl", "--user", "start" if enabled else "stop", "yuos-screen-reader.service")
        return {toggle: state}
    key = "magnifier_enabled" if toggle == "magnifier" else "screen_inverted"
    _write(key, "true" if enabled else "false")
    _reload()
    return {toggle: state}


def set_filter(value):
    if value != "off":
        _write("screen_filter", f'"{value.capitalize()}"')
    _write("screen_filter_active", "false" if value == "off" else "true")
    _reload()
    return {"filter": value}
