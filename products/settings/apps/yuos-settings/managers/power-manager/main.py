"""power-manager — UPower status, power profiles and logind power actions."""

import subprocess

from yuos_sdk.i18n import localized


def _run(*argv: str) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def status() -> dict:
    pass
    devices = []
    for block in _run("upower", "--dump").split("\n\n"):
        lines = block.strip().splitlines()
        if not lines:
            continue
        device = {"object": lines[0].strip().rstrip(":")}
        for line in lines[1:]:
            key, separator, value = line.strip().partition(":")
            if separator and value.strip():
                device[key.strip().replace("-", "_").replace(" ", "_")] = value.strip()
        devices.append(device)
    return {"devices": devices, **_profiles()}


def _profiles() -> dict:
    try:
        active = _run("powerprofilesctl", "get").strip()
        listed = _run("powerprofilesctl", "list")
    except (OSError, RuntimeError):
        return {"profile": None, "profiles": []}
    profiles = [
        line.strip(" *").rstrip(":")
        for line in listed.splitlines()
        if line.strip().endswith(":")
    ]
    return {"profile": active, "profiles": profiles}


def set_profile(profile: str) -> dict:
    available = _profiles()["profiles"]
    if profile not in available:
        raise RuntimeError(f"unknown power profile {profile}; available: {', '.join(available)}")
    _run("powerprofilesctl", "set", profile)
    return {"profile": profile}


def lock() -> dict:
    _run("loginctl", "lock-session")
    return {"locked": True}


def request_power(action: str, confirm: bool) -> dict:
    pass
    _run("systemctl", action)
    return {"action": action, "requested": True}


def _duration(text: str) -> str:
    amount, _, unit = text.partition(" ")
    return localized(f"{{amount}} {unit}", amount=amount) if unit else text


def widget_battery() -> dict:
    # UPower's own words, such as "charging" and "hours", are also keys in locales/zh-CN.json.
    batteries = [device for device in status()["devices"] if "/battery_" in device["object"]]
    items = [
        {
            "title": f"{battery.get('native_path', localized('Battery'))} {battery.get('percentage', '')}".strip(),
            "detail": " · ".join(
                value for value in (
                    localized(battery.get("state", "")),
                    _duration(battery.get("time_to_empty") or battery.get("time_to_full") or ""),
                ) if value
            ),
        }
        for battery in batteries[:12]
    ]
    return {
        "title": localized("Battery"),
        "detail": batteries[0].get("percentage", "") if batteries else localized("No battery"),
        "items": items,
        "actions": [{"id": "sleep", "arguments": {"confirm": True}}],
        "refresh_seconds": 60,
    }
