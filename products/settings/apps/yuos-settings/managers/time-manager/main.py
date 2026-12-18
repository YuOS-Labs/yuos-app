"""time-manager — time zone, network time and clock state through timedated."""

import subprocess
from datetime import datetime


def _run(*argv: str) -> str:
    result = subprocess.run(argv, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout


def status() -> dict:
    state = dict(
        line.split("=", 1)
        for line in _run("timedatectl", "show").splitlines()
        if "=" in line
    )
    return {
        "local_time": datetime.now().astimezone().isoformat(timespec="seconds"),
        "timezone": state.get("Timezone"),
        "ntp": state.get("NTP") == "yes",
        "synchronized": state.get("NTPSynchronized") == "yes",
        "rtc_in_local_tz": state.get("LocalRTC") == "yes",
    }


def set_timezone(timezone: str) -> dict:
    if timezone not in _run("timedatectl", "list-timezones").split():
        raise RuntimeError(f"unknown time zone {timezone}")
    _run("timedatectl", "set-timezone", timezone)
    return status()


def set_ntp(state: str) -> dict:
    if state not in ("on", "off"):
        raise RuntimeError("state must be on or off")
    _run("timedatectl", "set-ntp", "true" if state == "on" else "false")
    return status()
