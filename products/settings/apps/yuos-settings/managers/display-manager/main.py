"""display-manager — Hyprland output control through Lua IPC and logind backlight."""

import json
import subprocess
import uuid
from pathlib import Path

from yuos_sdk.app import data_dir


TRANSFORMS = (
    "normal",
    "rotate90",
    "rotate180",
    "rotate270",
    "flipped",
    "flipped90",
    "flipped180",
    "flipped270",
)
ADAPTIVE_SYNC = {"false": 0, "true": 1, "automatic": 2}
BACKLIGHTS = Path("/sys/class/backlight")


def _run(*argv: str) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def _monitors() -> list[dict]:
    return json.loads(_run("hyprctl", "-j", "monitors", "all"))


def _backlights() -> list[dict]:
    return [
        {
            "name": path.name,
            "brightness": int((path / "brightness").read_text()),
            "max_brightness": int((path / "max_brightness").read_text()),
        }
        for path in sorted(BACKLIGHTS.glob("*"))
    ]


def _rule(monitor: dict, monitors: list[dict]) -> str:
    """Render one Hyprland-Lua `hl.monitor` call, as the Settings window does."""
    fields = {"output": monitor["name"], "disabled": bool(monitor["disabled"])}
    if not monitor["disabled"]:
        fields["mode"] = (
            f"{monitor['width']}x{monitor['height']}@{float(monitor['refreshRate'] or 60):.3f}"
            if monitor["width"] else "preferred"
        )
        fields["position"] = f"{monitor['x']}x{monitor['y']}"
        fields["scale"] = f"{float(monitor['scale']):g}"
        fields["transform"] = int(monitor["transform"])
        if not isinstance(monitor["vrr"], bool):
            fields["vrr"] = monitor["vrr"]
        names = {str(item["id"]): item["name"] for item in monitors}
        fields["mirror"] = names.get(str(monitor.get("mirrorOf", "none")), "")
    body = ", ".join(f"{key} = {json.dumps(value)}" for key, value in fields.items())
    return f"hl.monitor({{ {body} }})"


def _eval(script: str) -> None:
    output = _run("hyprctl", "eval", script).strip()
    if output != "ok":
        raise RuntimeError(output)


def _set_brightness(backlight: str, value: int) -> None:
    _run(
        "busctl", "call", "org.freedesktop.login1",
        "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session",
        "SetBrightness", "ssu", "backlight", backlight, str(value),
    )


def _backup() -> str:
    token = uuid.uuid4().hex
    monitors = _monitors()
    state = {
        "rules": [_rule(monitor, monitors) for monitor in monitors],
        "backlights": {item["name"]: item["brightness"] for item in _backlights()},
    }
    (data_dir() / f"display-{token}.json").write_text(json.dumps(state))
    return token


def _apply(rules: list[str]) -> dict:
    token = _backup()
    _eval("\n".join(rules))
    return {"applied": rules, "backup_token": token}


def _monitor(monitors: list[dict], name: str) -> dict:
    for monitor in monitors:
        if monitor["name"] == name:
            return monitor
    raise RuntimeError(f"output {name} not found")


def _change(output: str, **changes) -> dict:
    monitors = _monitors()
    return _apply([_rule({**_monitor(monitors, output), **changes}, monitors)])


def _manage() -> None:
    pass


def status() -> dict:
    pass
    return {"outputs": _monitors(), "backlights": _backlights()}


def enable(output: str) -> dict:
    _manage()
    return _change(output, disabled=False)


def disable(output: str) -> dict:
    _manage()
    return _change(output, disabled=True)


def mirror(output: str, source_output: str) -> dict:
    _manage()
    source = _monitor(_monitors(), source_output)
    return _change(output, mirrorOf=str(source["id"]))


def position(output: str, x: int, y: int) -> dict:
    _manage()
    return _change(output, x=x, y=y)


def mode(
    output: str,
    width: int,
    height: int,
    adaptive_sync: str | None = None,
    refresh: float | None = None,
    scale: float | None = None,
    x: int | None = None,
    y: int | None = None,
    transform: str | None = None,
) -> dict:
    _manage()
    changes = {"width": width, "height": height}
    if refresh is not None:
        changes["refreshRate"] = refresh
    if adaptive_sync is not None:
        changes["vrr"] = ADAPTIVE_SYNC[adaptive_sync]
    if scale is not None:
        changes["scale"] = scale
    if x is not None and y is not None:
        changes.update(x=x, y=y)
    if transform is not None:
        changes["transform"] = TRANSFORMS.index(transform)
    return _change(output, **changes)


def scale(output: str, scale: float) -> dict:
    _manage()
    return _change(output, scale=scale)


def apply_layout(source: str, confirm: bool) -> dict:
    """Apply every `hl.monitor(...)` call from a Hyprland-Lua monitor file."""
    _manage()
    rules = [
        line.strip()
        for line in Path(source).read_text().splitlines()
        if line.strip().startswith("hl.monitor(")
    ]
    if not rules:
        raise RuntimeError("no hl.monitor(...) lines in the layout file")
    return _apply(rules)


def brightness(backlight: str, percent: int) -> dict:
    _manage()
    maximum = int((BACKLIGHTS / backlight / "max_brightness").read_text())
    token = _backup()
    _set_brightness(backlight, round(maximum * percent / 100))
    return {"backlight": backlight, "percent": percent, "backup_token": token}


def restore(backup_token: str, confirm: bool) -> dict:
    _manage()
    state = json.loads((data_dir() / f"display-{backup_token.lower()}.json").read_text())
    _eval("\n".join(state["rules"]))
    for backlight, value in state["backlights"].items():
        _set_brightness(backlight, value)
    return {"restored": backup_token, "applied": state["rules"]}
