"""display-manager — Hyprland output control through Lua IPC and logind backlight."""

import json
import math
import re
import subprocess
import time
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

# The only monitor fields this manager writes or accepts, in rendering order.
FIELDS = ("output", "disabled", "mode", "position", "scale", "transform", "vrr", "mirror")
MAX_LAYOUT_BYTES = 64 * 1024
MAX_RULES = 32
CONFIRM_SECONDS = 3.0
# Mode labels and the reported scale carry two decimal places, so a setting
# that was taken still reads back up to half a hundredth away from its target.
READ_TOLERANCE = 0.006
_NAME = re.compile(r"[A-Za-z0-9_.:-]{1,64}")
_MODE = re.compile(
    r"preferred|highres|highrr|maxwidth|[0-9]{1,5}x[0-9]{1,5}(@[0-9]{1,4}(\.[0-9]{1,6})?)?"
)
_SIZE = re.compile(r"([0-9]+)x([0-9]+)(?:@([0-9]+(?:\.[0-9]+)?))?")
_POSITION = re.compile(r"-?[0-9]{1,6}x-?[0-9]{1,6}|auto(-(left|right|up|down))?")
_SCALE = re.compile(r"auto|[0-9]{1,2}(\.[0-9]{1,20})?")
_TOKEN = re.compile(r"[0-9a-f]{32}")
_KEY = re.compile(r"[a-z_]+")
_VALUE = re.compile(r'"[^"\\]*"|true|false|-?[0-9]+(\.[0-9]+)?')
_SPACE = re.compile(r"[ \t]*")
_LONG_COMMENT = re.compile(r"--\[=*\[")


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


def _fields(fields: dict) -> dict:
    """Check one monitor rule against the accepted fields and value types."""
    unknown = sorted(set(fields) - set(FIELDS))
    if unknown:
        raise ValueError(f"unsupported monitor field {unknown[0]}")
    checked = {}
    for key in FIELDS:
        if key not in fields:
            continue
        value = fields[key]
        if key in ("output", "mirror"):
            valid = isinstance(value, str) and (
                _NAME.fullmatch(value) or (key == "mirror" and value == "")
            )
        elif key == "disabled":
            valid = isinstance(value, bool)
        elif key == "mode":
            valid = isinstance(value, str) and _MODE.fullmatch(value)
        elif key == "position":
            valid = isinstance(value, str) and _POSITION.fullmatch(value)
        elif key == "scale":
            if type(value) in (int, float) and math.isfinite(value):
                value = f"{float(value):g}"
            valid = (
                isinstance(value, str)
                and _SCALE.fullmatch(value)
                and (value == "auto" or 0 < float(value) <= 16)
            )
        else:
            valid = type(value) is int and 0 <= value <= (7 if key == "transform" else 3)
        if not valid:
            raise ValueError(f"invalid monitor {key}")
        checked[key] = value
    if "output" not in checked:
        raise ValueError("monitor rule has no output")
    return checked


def _render(fields: dict) -> str:
    """Render one checked rule as a Hyprland-Lua `hl.monitor` call."""
    # Checked strings hold no quote, backslash or control character, so their
    # JSON form is the same Lua string literal.
    body = ", ".join(f"{key} = {json.dumps(value)}" for key, value in fields.items())
    return f"hl.monitor({{ {body} }})"


def _parse_rule(line: str) -> dict:
    """Read the fields of one `hl.monitor({ key = value, ... })` line as data."""
    fields = {}

    def skip(at: int) -> int:
        return _SPACE.match(line, at).end()

    def expect(text: str, at: int) -> int:
        if not line.startswith(text, at):
            raise ValueError("malformed hl.monitor(...) rule")
        return skip(at + len(text))

    at = expect("{", expect("hl.monitor(", 0))
    while not line.startswith("}", at):
        key = _KEY.match(line, at)
        if not key or key.group() in fields:
            raise ValueError("malformed hl.monitor(...) rule")
        at = expect("=", skip(key.end()))
        value = _VALUE.match(line, at)
        if not value:
            raise ValueError("malformed hl.monitor(...) rule")
        fields[key.group()] = json.loads(value.group())
        at = skip(value.end())
        if line.startswith(",", at):
            at = skip(at + 1)
        elif not line.startswith("}", at):
            raise ValueError("malformed hl.monitor(...) rule")
    at = expect(")", expect("}", at))
    if line.startswith(";", at):
        at = skip(at + 1)
    rest = line[at:]
    if rest and (not rest.startswith("--") or _LONG_COMMENT.match(rest)):
        raise ValueError("unexpected text after hl.monitor(...) rule")
    return fields


def _parse_rules(lines: list) -> list[dict]:
    """Parse and check every line of the batch into monitor rule fields.

    Blank lines and `--` line comments are skipped. Anything else that is not
    a well-formed monitor rule rejects the whole batch.
    """
    rules = []
    for line in lines:
        if not isinstance(line, str):
            raise ValueError("monitor rule is not text")
        line = line.strip()
        if not line:
            continue
        if line.startswith("--"):
            if _LONG_COMMENT.match(line):
                raise ValueError("block comments are not supported in a layout")
            continue
        if any(char != "\t" and (ord(char) < 32 or ord(char) == 127) for char in line):
            raise ValueError("malformed hl.monitor(...) rule")
        rules.append(_fields(_parse_rule(line)))
        if len(rules) > MAX_RULES:
            raise ValueError("too many monitor rules")
    return rules


def _outputs() -> list[dict]:
    """Monitors with the mode's own width and height.

    Hyprland reports the size of a quarter-turned output already swapped;
    the Settings window swaps it back before writing a mode, and so do we.
    """
    return [
        {**monitor, "width": monitor["height"], "height": monitor["width"]}
        if int(monitor["transform"]) % 2 else monitor
        for monitor in _monitors()
    ]


def _rule(monitor: dict, monitors: list[dict]) -> dict:
    """The fields of one `hl.monitor` call, as the Settings window writes them."""
    fields = {"output": monitor["name"], "disabled": bool(monitor["disabled"])}
    if not monitor["disabled"]:
        fields["mode"] = (
            f"{int(monitor['width'])}x{int(monitor['height'])}"
            f"@{float(monitor['refreshRate'] or 60):.3f}"
            if monitor["width"] else "preferred"
        )
        fields["position"] = f"{int(monitor['x'])}x{int(monitor['y'])}"
        fields["scale"] = f"{float(monitor['scale']):g}"
        fields["transform"] = int(monitor["transform"])
        if not isinstance(monitor["vrr"], bool):
            fields["vrr"] = monitor["vrr"]
        names = {str(item["id"]): item["name"] for item in monitors}
        fields["mirror"] = names.get(str(monitor.get("mirrorOf", "none")), "")
    return _fields(fields)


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


def _current_rules() -> list[dict]:
    monitors = _outputs()
    return [_rule(monitor, monitors) for monitor in monitors]


def _brightness() -> dict:
    return {item["name"]: item["brightness"] for item in _backlights()}


def _backup(rules: list[dict] | None = None) -> str:
    token = uuid.uuid4().hex
    state = {
        "rules": [_render(rule) for rule in (_current_rules() if rules is None else rules)],
        "backlights": _brightness(),
    }
    (data_dir() / f"display-{token}.json").write_text(json.dumps(state))
    return token


def _refresh_target(monitor: dict, size: tuple, rate: float) -> float:
    """The advertised rate of this size nearest to the requested one."""
    rates = [
        float(mode[3])
        for mode in (
            _SIZE.fullmatch(str(label).removesuffix("Hz"))
            for label in monitor.get("availableModes") or []
        )
        if mode and mode[3] and (int(mode[1]), int(mode[2])) == size
    ]
    return min(rates, key=lambda advertised: abs(advertised - rate), default=rate)


def _scale_target(scale: float, width: int, height: int) -> float:
    """The scale Hyprland settles on: the nearest 1/120 step that divides the
    mode evenly, as `clean_scale` of the Settings window works it out."""
    if not width or not height:
        return scale
    base = round(scale * 120)
    for steps in [base] + [base + sign * i for i in range(1, 90) for sign in (1, -1)]:
        if steps > 0 and (width * 120) % steps == 0 and (height * 120) % steps == 0:
            return steps / 120
    return scale


def _taken(rule: dict, monitor: dict, monitors: list[dict]) -> bool:
    """Whether an output shows every explicit setting a rule asked for."""
    actual = _rule(monitor, monitors)
    if rule.get("disabled", False) != actual["disabled"]:
        return False
    if actual["disabled"]:
        return True
    mode = _SIZE.fullmatch(rule.get("mode", ""))
    size = (int(monitor["width"]), int(monitor["height"]))
    if mode:
        if (int(mode[1]), int(mode[2])) != size:
            return False
        if mode[3]:
            target = _refresh_target(monitor, size, float(mode[3]))
            if abs(target - float(monitor["refreshRate"])) > READ_TOLERANCE:
                return False
    scale = rule.get("scale", "auto")
    if scale != "auto":
        target = _scale_target(float(scale), *size)
        if abs(target - float(monitor["scale"])) > READ_TOLERANCE:
            return False
    # Hyprland reports whether adaptive sync is on, which only tells the
    # always-off and always-on settings apart.
    if rule.get("vrr") in (0, 1) and isinstance(monitor["vrr"], bool):
        if bool(rule["vrr"]) != monitor["vrr"]:
            return False
    mirror = rule.get("mirror", actual["mirror"])
    if mirror != actual["mirror"]:
        return False
    if not mirror and not rule.get("position", "auto").startswith("auto"):
        if rule["position"] != actual["position"]:
            return False
    return rule.get("transform", actual["transform"]) == actual["transform"]


def _commit(rules: list[dict], backlights: dict) -> None:
    """Apply a checked batch and wait until the system shows it."""
    if rules:
        wanted = {rule["output"]: rule for rule in rules}
        _eval("\n".join(_render(rule) for rule in rules))
        # IPC answers before the compositor commits its next frame.
        deadline = time.monotonic() + CONFIRM_SECONDS
        while True:
            monitors = _outputs()
            shown = {monitor["name"]: monitor for monitor in monitors}
            late = [
                name for name, rule in wanted.items()
                if name not in shown or not _taken(rule, shown[name], monitors)
            ]
            if not late:
                break
            if time.monotonic() >= deadline:
                raise RuntimeError(f"output {late[0]} did not take the requested settings")
            time.sleep(0.05)
    actual = _brightness()
    for backlight, value in backlights.items():
        if actual.get(backlight) != value:
            _set_brightness(backlight, value)
    actual = _brightness()
    for backlight, value in backlights.items():
        if actual.get(backlight) != value:
            raise RuntimeError(f"backlight {backlight} did not take the requested brightness")


def _previous(rules: list[dict]) -> list[dict]:
    """The current rules, once every output the batch names is connected.

    Hyprland would keep a rule for an absent output until it is plugged in,
    where no read-back can confirm it and no recorded state can undo it.
    """
    previous = _current_rules()
    connected = {rule["output"] for rule in previous}
    for rule in rules:
        for name in (rule["output"], rule.get("mirror")):
            if name and name not in connected:
                raise ValueError(f"output {name} is not connected")
    return previous


def _transact(rules: list[dict], backlights: dict, previous: list[dict]) -> None:
    """Apply a checked batch, or put the previous state back and say how far."""
    lights = {name: value for name, value in _brightness().items() if name in backlights}
    # Hyprland reports only whether adaptive sync is on, not the policy behind
    # it. Where the batch sets it, going back can only return that on or off.
    synced = sorted({rule["output"] for rule in rules if "vrr" in rule})
    was_on = {monitor["name"]: monitor["vrr"] for monitor in _monitors()} if synced else {}
    try:
        _commit(rules, backlights)
    except Exception as error:
        back = [
            {**rule, "vrr": int(was_on[rule["output"]])}
            if rule["output"] in synced
            and "vrr" not in rule
            and not rule["disabled"]
            and isinstance(was_on.get(rule["output"]), bool)
            else rule
            for rule in previous
        ]
        try:
            _commit(back, lights)
        except Exception as revert:
            raise RuntimeError(
                f"display change failed ({error}) and the previous state "
                f"could not be restored ({revert})"
            ) from error
        if synced:
            raise RuntimeError(
                f"display change failed ({error}); the previous state was restored, "
                f"except that the adaptive sync policy of {', '.join(synced)} is not "
                "known and was at most set back to on or off as it was"
            ) from error
        raise RuntimeError(
            f"display change failed, the previous state was restored: {error}"
        ) from error


def _apply(rules: list[dict]) -> dict:
    previous = _previous(rules)
    token = _backup(previous)
    _transact(rules, {}, previous)
    return {"applied": [_render(rule) for rule in rules], "backup_token": token}


def _monitor(monitors: list[dict], name: str) -> dict:
    for monitor in monitors:
        if monitor["name"] == name:
            return monitor
    raise RuntimeError(f"output {name} not found")


def _change(output: str, **changes) -> dict:
    monitors = _outputs()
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
    with Path(source).open("rb") as file:
        raw = file.read(MAX_LAYOUT_BYTES + 1)
    if len(raw) > MAX_LAYOUT_BYTES:
        raise ValueError("the layout file is too large")
    # The file is read as data: only checked monitor rules reach Hyprland.
    rules = _parse_rules(raw.decode("utf-8-sig").splitlines())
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
    token = backup_token.lower() if isinstance(backup_token, str) else ""
    if not _TOKEN.fullmatch(token):
        raise ValueError("invalid backup token")
    state = json.loads((data_dir() / f"display-{token}.json").read_text())
    # A backup is data too: check all of it before anything is applied.
    if (
        not isinstance(state, dict)
        or not isinstance(state.get("rules"), list)
        or not isinstance(state.get("backlights"), dict)
    ):
        raise ValueError("malformed display backup")
    rules = _parse_rules(state["rules"])
    previous = _previous(rules)
    limits = {item["name"]: item["max_brightness"] for item in _backlights()}
    for backlight, value in state["backlights"].items():
        if not isinstance(backlight, str) or not _NAME.fullmatch(backlight) or type(value) is not int:
            raise ValueError("malformed display backup")
        if backlight not in limits:
            raise ValueError(f"backlight {backlight} of the backup is not present")
        if not 0 <= value <= limits[backlight]:
            raise ValueError(f"brightness of {backlight} in the backup is out of range")
    _transact(rules, state["backlights"], previous)
    return {"restored": backup_token, "applied": [_render(rule) for rule in rules]}
