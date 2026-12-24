"""Notes: folders of Markdown notes, their images, and the OS Workspaces they belong to."""

from __future__ import annotations

import base64
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
import html
import json
from pathlib import Path
import re
import sqlite3
import sys
import threading
import uuid

from yuos_sdk import workspaces as os_workspaces
from yuos_sdk.app import data_dir
from yuos_sdk.gui import owner_home
from yuos_sdk.i18n import localized
from yuos_sdk.objects import format_reference

APP_ID = "yuos-notes"
KEEP_DELETED = timedelta(days=30)
MAX_NOTE_BYTES = 512 * 1024

_DB_PATH = data_dir() / "notes.db"
_SUMMARY = "id, folder, title, snippet, image, pinned, created, updated, deleted, revision"


def _now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


@contextmanager
def _db(write: bool = False):
    connection = sqlite3.connect(_DB_PATH, timeout=10)
    connection.row_factory = sqlite3.Row
    try:
        connection.executescript("""
            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, created TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY,
                folder TEXT NOT NULL,
                title TEXT NOT NULL,
                snippet TEXT NOT NULL,
                image TEXT,
                body TEXT NOT NULL,
                pinned INTEGER NOT NULL DEFAULT 0,
                created TEXT NOT NULL,
                updated TEXT NOT NULL,
                deleted TEXT,
                revision INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS images (
                id TEXT PRIMARY KEY, data BLOB NOT NULL, thumb BLOB NOT NULL, created TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS state (
                id INTEGER PRIMARY KEY CHECK(id = 1), version INTEGER NOT NULL, imported INTEGER NOT NULL
            );
            INSERT OR IGNORE INTO state VALUES (1, 1, 0);
        """)
        if write:
            connection.execute("BEGIN IMMEDIATE")
            connection.execute("UPDATE state SET version = version + 1")
        yield connection
        connection.commit()
    finally:
        connection.close()


def _plain(line: str) -> str:
    """One Markdown line as the text a reader sees."""
    if re.fullmatch(r"\s*(`{3,}.*|[|\s:-]+)", line):
        return ""
    line = re.sub(r"\\([!-/:-@\[-`{-~])", lambda m: chr(0xE000 + ord(m[1])), line)
    line = re.sub(r"^\s*((#{1,6}|>|[-*+]|\d{1,9}[.)])\s+)*(\[[ xX]\]\s+)?", "", line)
    line = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", line)
    line = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", line)
    line = re.sub(r"<(https?://[^>]*)>", r"\1", line)
    line = re.sub(r"<br\s*/?>|\|", " ", line)
    line = re.sub(r"\*+|~~|\+\+|`+|(?<!\w)_+|_+(?!\w)", "", line)
    line = html.unescape(line)
    line = re.sub("[\ue000-\ue07f]", lambda m: chr(ord(m[0]) - 0xE000), line)
    return " ".join(line.split())


def _describe(body: str) -> tuple[str, str, str | None]:
    lines = [text for text in map(_plain, body.splitlines()) if text]
    image = re.search(r"!\[[^\]]*\]\(image:([\w-]+)\)", body)
    return (lines[0] if lines else "")[:200], " ".join(lines[1:4])[:160], image and image[1]


def _summary(row: sqlite3.Row) -> dict:
    return {**dict(row), "pinned": bool(row["pinned"])}


def _note(connection: sqlite3.Connection, id: str) -> dict:
    row = connection.execute(f"SELECT {_SUMMARY}, body FROM notes WHERE id = ?", (id,)).fetchone()
    if row is None:
        raise ValueError(localized("This note no longer exists."))
    note = _summary(row)
    note["content"] = note.pop("body")
    return note


def _folder(connection: sqlite3.Connection, folder: str) -> str:
    """The id of a folder given by id or name; "" is the default Notes folder."""
    if folder:
        row = connection.execute("SELECT id FROM folders WHERE id = ?1 OR name = ?1", (folder,)).fetchone()
        if row is None:
            raise ValueError(localized("This folder no longer exists."))
        return row["id"]
    return ""


def _checked(content: str) -> str:
    if len(content.encode("utf-8")) > MAX_NOTE_BYTES:
        raise ValueError(localized("A note can hold up to 512 KB of text."))
    return content


def _insert(connection, content: str, folder: str, pinned: bool = False, updated: str | None = None) -> str:
    id, now = str(uuid.uuid4()), updated or _now()
    title, snippet, image = _describe(_checked(content))
    connection.execute(
        "INSERT INTO notes (id, folder, title, snippet, image, body, pinned, created, updated)"
        " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        (id, folder, title, snippet, image, content, pinned, now, now),
    )
    return id


def _erase(ids: list[str]) -> None:
    """Deletes notes for good, with their Workspace links and images."""
    with _db(write=True) as connection:
        connection.executemany("DELETE FROM notes WHERE id = ?", [(id,) for id in ids])
        # A new image may still be on its way into a note.
        connection.execute(
            "DELETE FROM images WHERE created < ? AND NOT EXISTS"
            " (SELECT 1 FROM notes WHERE instr(body, 'image:' || images.id))",
            ((datetime.now(timezone.utc) - timedelta(days=1)).isoformat(),),
        )
    for view in _views():
        for member in view["objects"]:
            if member["object"]["app_id"] == APP_ID and member["object"]["object_id"] in ids:
                os_workspaces.unshare_object(view["workspace"]["id"], member["id"])


def list_notes(version: int | None = None) -> dict:
    expired = (datetime.now(timezone.utc) - KEEP_DELETED).isoformat()
    with _db() as connection:
        current = connection.execute("SELECT version FROM state").fetchone()["version"]
        old = [row["id"] for row in connection.execute("SELECT id FROM notes WHERE deleted < ?", (expired,))]
        if version == current and not old:
            return {"version": current, "unchanged": True}
    if old:
        _erase(old)
    with _db() as connection:
        return {
            "version": connection.execute("SELECT version FROM state").fetchone()["version"],
            "folders": [dict(row) for row in connection.execute("SELECT id, name FROM folders ORDER BY name COLLATE NOCASE")],
            "notes": [
                _summary(row)
                for row in connection.execute(f"SELECT {_SUMMARY} FROM notes ORDER BY pinned DESC, updated DESC")
            ],
        }


def widget_recent() -> dict:
    live = "FROM notes WHERE deleted IS NULL"
    with _db() as connection:
        count = connection.execute(f"SELECT COUNT(*) {live}").fetchone()[0]
        rows = connection.execute(f"SELECT {_SUMMARY} {live} ORDER BY pinned DESC, updated DESC LIMIT 8").fetchall()
    return {
        "title": localized("Notes"),
        "detail": localized("1 note") if count == 1 else localized("{count} notes", count=count),
        "symbol": "sticky_note_2",
        "tint": "#f5a800",
        "items": [
            {
                "title": (row["title"] or localized("New Note"))[:120],
                "detail": row["snippet"],
                "time": int(datetime.fromisoformat(row["updated"]).timestamp()),
                "symbol": "keep" if row["pinned"] else "image" if row["image"] else "notes",
                "link": format_reference({"app_id": APP_ID, "object_type": "note", "object_id": row["id"]}),
            }
            for row in rows
        ],
        "actions": [{"id": "new-note", "arguments": {}}],
        "refresh_seconds": 60,
    }


def read(id: str) -> dict:
    with _db() as connection:
        return {"note": _note(connection, id)}


def search(query: str, limit: int = 50) -> dict:
    words = query.split()
    if not words:
        raise ValueError(localized("Enter something to search for."))
    matches = " AND ".join("body LIKE ? ESCAPE '\\'" for _ in words)
    patterns = ["%" + re.sub(r"([\\%_])", r"\\\1", word) + "%" for word in words]
    with _db() as connection:
        rows = connection.execute(
            f"SELECT {_SUMMARY}, body FROM notes WHERE deleted IS NULL AND {matches} ORDER BY updated DESC LIMIT ?",
            (*patterns, limit),
        ).fetchall()
    notes = []
    for row in rows:
        note = _summary(row)
        # Show the first line that matches when the title and preview don't.
        if words[0].lower() not in f"{note['title']} {note['snippet']}".lower():
            lines = map(_plain, note["body"].splitlines())
            note["snippet"] = next((line for line in lines if words[0].lower() in line.lower()), note["snippet"])[:160]
        del note["body"]
        notes.append(note)
    return {"notes": notes}


def create(content: str = "", folder: str = "", pinned: bool = False) -> dict:
    with _db(write=True) as connection:
        return {"note": _note(connection, _insert(connection, content, _folder(connection, folder), pinned))}


def update(
    id: str, content: str | None = None, folder: str | None = None,
    pinned: bool | None = None, revision: int | None = None,
) -> dict:
    with _db(write=True) as connection:
        note = _note(connection, id)
        if folder is not None:
            connection.execute("UPDATE notes SET folder = ? WHERE id = ?", (_folder(connection, folder), id))
        if pinned is not None:
            connection.execute("UPDATE notes SET pinned = ? WHERE id = ?", (pinned, id))
        if content is not None and content != note["content"]:
            if revision is not None and revision != note["revision"]:
                # Edited in two places at once: both versions are kept.
                copy = _insert(connection, content, note["folder"])
                return {"note": _note(connection, copy), "conflict": True}
            title, snippet, image = _describe(_checked(content))
            connection.execute(
                "UPDATE notes SET title = ?, snippet = ?, image = ?, body = ?, updated = ?, revision = revision + 1"
                " WHERE id = ?",
                (title, snippet, image, content, _now(), id),
            )
        return {"note": _note(connection, id)}


def delete(id: str, permanent: bool = False) -> dict:
    with _db(write=not permanent) as connection:
        _note(connection, id)
        if not permanent:
            connection.execute("UPDATE notes SET deleted = ?, pinned = 0 WHERE id = ?", (_now(), id))
    if permanent:
        _erase([id])
    return {"id": id, "deleted": True}


def restore(id: str) -> dict:
    with _db(write=True) as connection:
        connection.execute("UPDATE notes SET deleted = NULL WHERE id = ?", (id,))
        return {"note": _note(connection, id)}


def folder_save(name: str, id: str = "") -> dict:
    name = name.strip()
    if not name or len(name) > 100:
        raise ValueError(localized("A folder name has 1 to 100 characters."))
    with _db(write=True) as connection:
        if connection.execute("SELECT 1 FROM folders WHERE name = ? AND id != ?", (name, id)).fetchone():
            raise ValueError(localized("A folder with this name already exists."))
        if id:
            connection.execute("UPDATE folders SET name = ? WHERE id = ?", (name, _folder(connection, id)))
        else:
            id = str(uuid.uuid4())
            connection.execute("INSERT INTO folders VALUES (?, ?, ?)", (id, name, _now()))
    return {"folder": {"id": id, "name": name}}


def folder_delete(id: str) -> dict:
    """Its notes move to Recently Deleted, and back to the Notes folder if restored."""
    with _db(write=True) as connection:
        folder = _folder(connection, id)
        if not folder:
            raise ValueError(localized("The Notes folder can't be deleted."))
        connection.execute(
            "UPDATE notes SET folder = '', deleted = COALESCE(deleted, ?), pinned = 0 WHERE folder = ?", (_now(), folder),
        )
        connection.execute("DELETE FROM folders WHERE id = ?", (folder,))
    return {"id": folder, "deleted": True}


def image_add(data: str, thumb: str) -> dict:
    """Stores a base64 JPEG; a note shows it as ``![](image:ID)``."""
    id = str(uuid.uuid4())
    pictures = [base64.b64decode(value, validate=True) for value in (data, thumb)]
    if not all(picture.startswith(b"\xff\xd8\xff") for picture in pictures):
        raise ValueError("Images are stored as JPEG.")
    with _db() as connection:
        connection.execute("INSERT INTO images VALUES (?, ?, ?, ?)", (id, *pictures, _now()))
    return {"id": id}


def image(id: str, thumb: bool = False) -> dict:
    with _db() as connection:
        row = connection.execute("SELECT data, thumb FROM images WHERE id = ?", (id,)).fetchone()
    if row is None:
        raise ValueError("This image no longer exists.")
    return {"data": base64.b64encode(row["thumb" if thumb else "data"]).decode("ascii")}


def _views() -> list[dict]:
    active = [space["id"] for space in os_workspaces.list_workspaces() if space["state"] == "active"]
    with ThreadPoolExecutor(8) as pool:
        return list(pool.map(os_workspaces.get, active))


def _space(view: dict) -> dict:
    return {
        "id": view["workspace"]["id"],
        "name": view["workspace"]["name"],
        "notes": [
            member["object"]["object_id"] for member in view["objects"] if member["object"]["app_id"] == APP_ID
        ],
    }


def workspaces() -> dict:
    return {"workspaces": sorted(map(_space, _views()), key=lambda space: space["name"].lower())}


def workspace_create(name: str) -> dict:
    return {"workspace": _space(os_workspaces.create(name.strip()))}


def workspace_set(id: str, workspace: str, linked: bool = True) -> dict:
    """Adds a note to an OS Workspace or takes it out; the OS keeps the membership."""
    read(id)
    view = os_workspaces.get(workspace)
    members = [
        member["id"] for member in view["objects"]
        if member["object"]["app_id"] == APP_ID and member["object"]["object_id"] == id
    ]
    if linked and not members:
        view = os_workspaces.share_object(workspace, {"app_id": APP_ID, "object_type": "note", "object_id": id})
    elif not linked:
        for member in members:
            view = os_workspaces.unshare_object(workspace, member)
    return {"workspace": _space(view)}


def import_markdown(root: Path) -> None:
    """Brings in the Markdown files the first version of Notes kept, once."""
    with _db() as connection:
        if connection.execute("SELECT imported FROM state").fetchone()["imported"]:
            return
    with _db(write=True) as connection:
        for path in sorted(root.glob("*/*.md")):
            text = path.read_text(encoding="utf-8", errors="replace")
            body = text.removeprefix("<!-- pinned -->").strip()
            if body in ("", "# New Note", "# 新备忘录"):
                continue
            folder = ""
            if path.parent.name not in ("Notes", "备忘录"):
                row = connection.execute("SELECT id FROM folders WHERE name = ?", (path.parent.name,)).fetchone()
                folder = row["id"] if row else str(uuid.uuid4())
                if row is None:
                    connection.execute("INSERT INTO folders VALUES (?, ?, ?)", (folder, path.parent.name, _now()))
            updated = datetime.fromtimestamp(path.stat().st_mtime, timezone.utc)
            _insert(
                connection, body, folder, text.startswith("<!-- pinned -->"),
                updated.isoformat(timespec="milliseconds").replace("+00:00", "Z"),
            )
        connection.execute("UPDATE state SET imported = 1")


TOOLS = {
    "list": list_notes,
    "widget_recent": widget_recent,
    "read": read,
    "search": search,
    "create": create,
    "update": update,
    "delete": delete,
    "restore": restore,
    "folder_save": folder_save,
    "folder_delete": folder_delete,
    "image_add": image_add,
    "image": image,
    "workspaces": workspaces,
    "workspace_create": workspace_create,
    "workspace_set": workspace_set,
}


def _serve_window() -> None:
    """Answers the native window: one JSON request and reply per line."""
    import_markdown(Path(owner_home() or Path.home()) / ".local/share/yuos/notes")
    lock = threading.Lock()

    def answer(line: str) -> None:
        request = json.loads(line)
        try:
            result = TOOLS[request["name"].removeprefix(f"{APP_ID}.")](**request["args"])
            reply = {"id": request["id"], "ok": True, "result": result}
        except Exception as error:
            reply = {"id": request["id"], "ok": False, "error": str(error)}
        with lock:
            sys.stdout.write(json.dumps(reply, ensure_ascii=False) + "\n")
            sys.stdout.flush()

    with ThreadPoolExecutor(4) as pool:
        for line in sys.stdin:
            pool.submit(answer, line)


if __name__ == "__main__":
    _serve_window()
