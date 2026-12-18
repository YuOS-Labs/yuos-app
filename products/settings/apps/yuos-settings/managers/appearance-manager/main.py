"""appearance-manager — light/dark mode and wallpaper, as the Appearance and Wallpaper pages do."""

import os
import subprocess
from pathlib import Path

MODE = Path.home() / ".config/cosmic/com.yuos.Theme.Mode/v1"


def _read(key: str) -> bool:
    try:
        return (MODE / key).read_text().strip() == "true"
    except FileNotFoundError:
        return False


def _write(key: str, value: bool) -> None:
    MODE.mkdir(parents=True, exist_ok=True)
    tmp = MODE / f".{key}.tmp"
    tmp.write_text("true" if value else "false")
    tmp.replace(MODE / key)


def status() -> dict:
    auto = _read("auto_switch")
    return {"mode": "auto" if auto else "dark" if _read("is_dark") else "light"}


def set_mode(mode: str) -> dict:
    if mode not in ("light", "dark", "auto"):
        raise RuntimeError("mode must be light, dark or auto")
    _write("auto_switch", mode == "auto")
    if mode != "auto":
        _write("is_dark", mode == "dark")
    return status()


def set_wallpaper(path: str) -> dict:
    image = Path(path).expanduser()
    if not image.is_file():
        raise RuntimeError(f"no such image: {image}")
    env = {key: value for key, value in os.environ.items() if key != "YUOS_MCP_SERVER"}
    result = subprocess.run(
        ["/usr/bin/yuos-settings", "--set-wallpaper", str(image)],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "wallpaper was not set")
    return {"wallpaper": str(image)}
