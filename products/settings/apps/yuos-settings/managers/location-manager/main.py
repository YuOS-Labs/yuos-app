"""location-manager — GeoClue2 and IP geolocation fixes with timezone suggestions."""

import json
import math
import os
import subprocess
import urllib.request


# GeoClue2 accuracy levels (GClueAccuracyLevel).
LEVELS = {"country": 1, "city": 4, "neighborhood": 5, "street": 6, "exact": 8}
WHERE_AM_I = "/usr/libexec/geoclue-2.0/demos/where-am-i"
ZONES = "/usr/share/zoneinfo/zone1970.tab"
USER_AGENT = "yuos-location-manager/0.1"


def _geoclue_locate(accuracy: str) -> dict | None:
    if not os.path.isfile(WHERE_AM_I) or not os.access(WHERE_AM_I, os.X_OK):
        return None
    try:
        process = subprocess.Popen(
            [WHERE_AM_I, "--accuracy-level", str(LEVELS[accuracy]), "--timeout", "10"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env={**os.environ, "LC_ALL": "C.UTF-8"},
        )
        fix = {}
        for line in process.stdout:
            key, _, value = line.partition(":")
            if key.strip() in {"Latitude", "Longitude", "Accuracy"}:
                fix[key.strip().lower()] = float(value.split()[0].rstrip("°"))
            if len(fix) == 3:
                break
        process.kill()
        process.communicate()
        if len(fix) == 3:
            return {"accuracy_level": accuracy, "source": "geoclue", **fix}
    except OSError:
        return None
    return None


def _http_json(url: str) -> dict:
    req = urllib.request.Request(
        url,
        headers={"User-Agent": USER_AGENT, "Accept": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=8) as resp:
        return json.loads(resp.read(32768).decode("utf-8"))


def _ip_locate(accuracy: str) -> dict:
    errors = []
    try:
        data = _http_json("https://ipinfo.io/json")
        loc = str(data.get("loc") or "").split(",")
        if len(loc) == 2:
            out = {
                "accuracy_level": accuracy,
                "latitude": float(loc[0]),
                "longitude": float(loc[1]),
                "accuracy": 10000.0,
                "source": "ip",
            }
            for field in ("city", "region", "country", "timezone"):
                val = data.get(field)
                if isinstance(val, str) and val.strip():
                    out[field] = val.strip()
            return out
    except Exception as exc:
        errors.append(f"ipinfo: {exc}")

    try:
        data = _http_json("https://ipwho.is/")
        if data.get("success") and data.get("latitude") is not None and data.get("longitude") is not None:
            out = {
                "accuracy_level": accuracy,
                "latitude": float(data["latitude"]),
                "longitude": float(data["longitude"]),
                "accuracy": 10000.0,
                "source": "ip",
            }
            for field in ("city", "region", "country"):
                val = data.get(field)
                if isinstance(val, str) and val.strip():
                    out[field] = val.strip()
            tz = data.get("timezone")
            if isinstance(tz, dict) and isinstance(tz.get("id"), str) and tz["id"].strip():
                out["timezone"] = tz["id"].strip()
            return out
    except Exception as exc:
        errors.append(f"ipwho: {exc}")

    raise RuntimeError("location lookup failed: " + "; ".join(errors))


def _locate(accuracy: str) -> dict:
    return _geoclue_locate(accuracy) or _ip_locate(accuracy)


def _degrees(value: str, width: int) -> float:
    """Parse one ISO 6709 coordinate (±DDMM[SS] or ±DDDMM[SS])."""
    digits = value[1:]
    degrees = int(digits[:width]) + int(digits[width : width + 2]) / 60
    degrees += int(digits[width + 2 :] or 0) / 3600
    return -degrees if value[0] == "-" else degrees


def _nearest_timezone(latitude: float, longitude: float) -> str:
    best, closest = "", -2.0
    lat, lon = math.radians(latitude), math.radians(longitude)
    with open(ZONES, encoding="utf-8") as table:
        for line in table:
            if line.startswith("#"):
                continue
            _, coordinates, zone = line.split("\t")[:3]
            split = max(coordinates.rfind("+"), coordinates.rfind("-"))
            zone_lat = math.radians(_degrees(coordinates[:split], 2))
            zone_lon = math.radians(_degrees(coordinates[split:], 3))
            # Cosine of the great-circle angle: larger means closer.
            similarity = math.sin(lat) * math.sin(zone_lat) + math.cos(lat) * math.cos(
                zone_lat
            ) * math.cos(lon - zone_lon)
            if similarity > closest:
                best, closest = zone.strip(), similarity
    return best


def query(action, accuracy="city"):
    fix = _locate(accuracy)
    if action == "timezone":
        tz = fix.get("timezone") or _nearest_timezone(fix["latitude"], fix["longitude"])
        return {**fix, "timezone": tz}
    return fix
