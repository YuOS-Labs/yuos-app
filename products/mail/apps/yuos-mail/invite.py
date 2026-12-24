"""Calendar invitations inside messages: what they ask and the answer to send."""

from __future__ import annotations

from datetime import date, datetime, timedelta, timezone
import re
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

RESPONSES = {"accept": "ACCEPTED", "tentative": "TENTATIVE", "decline": "DECLINED"}

# Outlook names time zones its own way.
_WINDOWS_ZONES = {
    "UTC": "UTC",
    "China Standard Time": "Asia/Shanghai",
    "Taipei Standard Time": "Asia/Taipei",
    "Singapore Standard Time": "Asia/Singapore",
    "Tokyo Standard Time": "Asia/Tokyo",
    "Korea Standard Time": "Asia/Seoul",
    "India Standard Time": "Asia/Kolkata",
    "AUS Eastern Standard Time": "Australia/Sydney",
    "GMT Standard Time": "Europe/London",
    "W. Europe Standard Time": "Europe/Berlin",
    "Central Europe Standard Time": "Europe/Budapest",
    "Central European Standard Time": "Europe/Warsaw",
    "Romance Standard Time": "Europe/Paris",
    "Pacific Standard Time": "America/Los_Angeles",
    "Mountain Standard Time": "America/Denver",
    "Central Standard Time": "America/Chicago",
    "Eastern Standard Time": "America/New_York",
}


def _lines(ics: str) -> list[tuple[str, dict[str, str], str]]:
    found = []
    for line in re.sub(r"\r?\n[ \t]", "", ics).splitlines():
        match = re.match(r'([A-Za-z0-9-]+)((?:;[A-Za-z0-9-]+=(?:"[^"]*"|[^;:"]*))*):(.*)$', line)
        if match:
            params = {
                key.upper(): value.strip('"')
                for key, value in re.findall(r';([A-Za-z0-9-]+)=("[^"]*"|[^;:"]*)', match[2])
            }
            found.append((match[1].upper(), params, match[3]))
    return found


def _event(lines: list) -> dict[str, tuple[dict[str, str], str]]:
    """The first event's properties. Properties of its alarms do not count."""
    event, inside, nested = {}, False, 0
    for name, params, value in lines:
        if name == "BEGIN" and value.upper() == "VEVENT":
            inside = True
        elif name == "END" and value.upper() == "VEVENT":
            break
        elif inside and name in ("BEGIN", "END"):
            nested += 1 if name == "BEGIN" else -1
        elif inside and not nested:
            event.setdefault(name, (params, value))
    return event


def _text(value: str) -> str:
    return re.sub(r"\\([\\;,nN])", lambda match: "\n" if match[1] in "nN" else match[1], value).strip()


def _address(value: str) -> str:
    return re.sub(r"^mailto:", "", value.strip(), flags=re.IGNORECASE)


def _time(params: dict[str, str], value: str, lines: list) -> date | datetime:
    if params.get("VALUE", "").upper() == "DATE" or re.fullmatch(r"\d{8}", value):
        return datetime.strptime(value, "%Y%m%d").date()
    moment = datetime.strptime(value.rstrip("Z"), "%Y%m%dT%H%M%S")
    if value.endswith("Z"):
        return moment.replace(tzinfo=timezone.utc)
    zone = params.get("TZID", "")
    if not zone:
        return moment.astimezone()
    try:
        return moment.replace(tzinfo=ZoneInfo(_WINDOWS_ZONES.get(zone, zone)))
    except (ZoneInfoNotFoundError, ValueError):
        offset = next((text for name, _, text in lines if name == "TZOFFSETTO"), "+0000")
        shift = timedelta(hours=int(offset[1:3]), minutes=int(offset[3:5]))
        return moment.replace(tzinfo=timezone(-shift if offset.startswith("-") else shift))


def _iso(moment: date | datetime) -> str:
    if isinstance(moment, datetime):
        return moment.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    return moment.isoformat()


def parse(ics: str) -> dict | None:
    """What an invitation says, or ``None`` when the text holds no event."""
    lines = _lines(ics)
    event = _event(lines)
    if "DTSTART" not in event or "UID" not in event:
        return None
    try:
        start = _time(*event["DTSTART"], lines)
        if "DTEND" in event:
            end = _time(*event["DTEND"], lines)
        else:
            end = start + (timedelta(hours=1) if isinstance(start, datetime) else timedelta(days=1))
    except ValueError:
        return None
    text = lambda name: _text(event[name][1]) if name in event else ""  # noqa: E731
    return {
        "method": next((value.upper() for name, _, value in lines if name == "METHOD"), "PUBLISH"),
        "uid": event["UID"][1].strip(),
        "title": text("SUMMARY"),
        "start": _iso(start),
        "end": _iso(end),
        "all_day": not isinstance(start, datetime),
        "repeats": "RRULE" in event,
        "location": text("LOCATION"),
        "description": text("DESCRIPTION"),
        "organizer": _address(event["ORGANIZER"][1]) if "ORGANIZER" in event else "",
    }


def answer(ics: str, address: str, response: str) -> str:
    """The iCalendar reply that tells the organizer how ``address`` answered."""
    event = _event(_lines(ics))
    kept = []
    for name in ("UID", "DTSTART", "DTEND", "RECURRENCE-ID", "SUMMARY", "ORGANIZER", "SEQUENCE"):
        if name in event:
            params, value = event[name]
            # The reply names no time zone of its own, so times go out in UTC.
            if name in ("DTSTART", "DTEND", "RECURRENCE-ID"):
                moment = _time(params, value, _lines(ics))
                timed = isinstance(moment, datetime)
                stamp = moment.astimezone(timezone.utc).strftime("%Y%m%dT%H%M%SZ") if timed else value
                kept.append(f"{name}:{stamp}" if timed else f"{name};VALUE=DATE:{stamp}")
            else:
                kept.append(f"{name}:{value}")
    return "\r\n".join([
        "BEGIN:VCALENDAR", "PRODID:-//Yu OS//Mail//EN", "VERSION:2.0", "METHOD:REPLY",
        "BEGIN:VEVENT", *kept,
        f"DTSTAMP:{datetime.now(timezone.utc):%Y%m%dT%H%M%SZ}",
        f"ATTENDEE;PARTSTAT={RESPONSES[response]}:mailto:{address}",
        "END:VEVENT", "END:VCALENDAR", "",
    ])
