"""Yu Mail's engine: one SQLite mailbox kept in step with the owner's mail services."""

from __future__ import annotations

import argparse
import base64
from contextlib import contextmanager
from datetime import datetime, timezone
from email.utils import formatdate, getaddresses, make_msgid, parseaddr
import hashlib
from html import escape
import inspect
import json
import mimetypes
import os
from pathlib import Path
import re
import shutil
import sqlite3
import stat
import subprocess
import fcntl
import sys
import time
import uuid

_HERE = Path(__file__).resolve().parent
if str(_HERE) not in sys.path:
    sys.path.insert(0, str(_HERE))

from yuos_sdk.atomic import atomic_create_bytes, atomic_write_json, _fsync_dir  # noqa: E402
from yuos_sdk.paths import safe_realpath  # noqa: E402
import html_mail  # noqa: E402
import invite  # noqa: E402
import pgp  # noqa: E402
import sorting  # noqa: E402
import transport  # noqa: E402
from yuos_sdk import ai, app, calendar, events, kernel  # noqa: E402
from yuos_sdk.i18n import localized  # noqa: E402
from yuos_sdk.objects import format_reference  # noqa: E402

_IS_POSIX = os.name != "nt" and hasattr(os, "geteuid")
_O_NOFOLLOW = getattr(os, "O_NOFOLLOW", 0)

MAX_ATTACHMENT_BYTES = 64 * 1024 * 1024
MAX_OUTGOING_BYTES = 25 * 1024 * 1024
MAX_BODY_BYTES = 256 * 1024
MAX_HTML_BYTES = 1024 * 1024
FOLDER_PAGE = 50
DEFAULT_PROFILE = "00000000-0000-4000-8000-000000000001"
DEFAULT_ACCOUNT_ID = f"{DEFAULT_PROFILE}:local"
STANDARD_FOLDERS = (
    ("INBOX", "Inbox", ["inbox"], 0),
    ("Drafts", "Drafts", ["drafts"], 1),
    ("Outbox", "Outbox", ["outbox"], 2),
    ("Sent", "Sent", ["sent"], 2),
    ("Archive", "Archive", ["archives"], 3),
    ("Junk", "Junk", ["junk"], 4),
    ("Trash", "Trash", ["trash"], 5),
)
# A letter in the Outbox whose service is taking it right now.
SENDING = "sending"
# Values of ``announced``: the owner still has to hear of a message, has heard
# of it, or wants to be reminded once its time comes.
NEW, KNOWN, REMIND = 0, 1, 2


def _account(value: str) -> str:
    profile, separator, native = (value or "").partition(":")
    if (
        not separator
        or str(uuid.UUID(profile)) != profile
        or not 1 <= len(native) <= 64
        or not all(ch.isascii() and (ch.isalnum() or ch in "_-") for ch in native)
    ):
        raise ValueError("use a Yu Mail account id returned by email.accounts")
    return value


def encode_message_id(account: str, folder: str, rfc_message_id: str) -> str:
    raw = json.dumps([account, folder, rfc_message_id], separators=(",", ":")).encode("utf-8")
    return base64.urlsafe_b64encode(raw).decode("ascii").rstrip("=")


def decode_message_id(value: str) -> tuple[str, str, str]:
    if not isinstance(value, str) or not 1 <= len(value) <= 8192:
        raise ValueError("invalid Yu Mail message reference")
    try:
        raw = base64.b64decode(value + "=" * (-len(value) % 4), altchars=b"-_", validate=True)
        parts = json.loads(raw)
    except Exception as error:
        raise ValueError("invalid Yu Mail message reference") from error
    if (
        not isinstance(parts, list)
        or len(parts) != 3
        or any(not isinstance(part, str) or not 1 <= len(part) <= 4096 for part in parts)
    ):
        raise ValueError("invalid Yu Mail message reference")
    return _account(parts[0]), parts[1], parts[2]


def _message_account(value: str) -> str:
    return decode_message_id(value)[0]


def _reference(kind: str, value: str) -> str:
    return format_reference({"app_id": "yuos-mail", "object_type": kind, "object_id": value})


def _private_directory(name: str) -> str:
    root = os.environ.get("YUOS_DATA_DIR")
    if not root or not os.path.isabs(root):
        raise ValueError("Mail storage requires the authenticated App data partition")
    os.makedirs(root, mode=0o700, exist_ok=True)
    directory = os.path.join(root, name)
    try:
        os.mkdir(directory, 0o700)
        _fsync_dir(root, strict=_IS_POSIX)
    except FileExistsError:
        pass
    metadata = os.stat(directory, follow_symlinks=False)
    if not stat.S_ISDIR(metadata.st_mode):
        raise ValueError("Mail storage must be a directory")
    if _IS_POSIX and (metadata.st_uid != os.geteuid() or metadata.st_mode & 0o077):
        raise ValueError("Mail storage must be a private owner-owned directory")
    return directory


def _read_record(path: str, limit: int = 65536):
    try:
        descriptor = os.open(path, os.O_RDONLY | _O_NOFOLLOW)
    except FileNotFoundError:
        return None
    with os.fdopen(descriptor, "rb") as source:
        metadata = os.fstat(source.fileno())
        if not stat.S_ISREG(metadata.st_mode):
            raise ValueError("Mail storage record must be a regular file")
        if _IS_POSIX and (
            metadata.st_nlink != 1 or metadata.st_uid != os.geteuid() or metadata.st_mode & 0o077
        ):
            raise ValueError("Mail storage record must be a private regular file")
        encoded = source.read(limit + 1)
    if len(encoded) > limit:
        raise ValueError("Mail storage record exceeds its bound")
    return json.loads(encoded)


def _lock(path: str) -> int:
    descriptor = os.open(path, os.O_CREAT | os.O_RDWR | _O_NOFOLLOW, 0o600)
    metadata = os.fstat(descriptor)
    if not stat.S_ISREG(metadata.st_mode) or (
        _IS_POSIX
        and (metadata.st_nlink != 1 or metadata.st_uid != os.geteuid() or metadata.st_mode & 0o077)
    ):
        os.close(descriptor)
        raise ValueError("Mail storage lock must be a private regular file")
    fcntl.flock(descriptor, fcntl.LOCK_EX)
    return descriptor


_ADDED_COLUMNS = {
    "accounts": {
        "signature": "TEXT NOT NULL DEFAULT ''",
        "aliases": "TEXT NOT NULL DEFAULT '[]'",
        "sync_error": "TEXT NOT NULL DEFAULT ''",
    },
    # ``remote`` is the service's own name for the folder, ``depth`` how many
    # of its newest messages Mail keeps, ``validity`` the lifetime of its ids.
    "folders": {
        "remote": "TEXT NOT NULL DEFAULT ''",
        "depth": f"INTEGER NOT NULL DEFAULT {FOLDER_PAGE}",
        "validity": "TEXT NOT NULL DEFAULT ''",
    },
    # An empty ``remote_id`` means the message exists only on this computer.
    # ``due_ms`` is when a letter in the Outbox goes out, and otherwise until
    # when the inbox hides a message. ``problem`` keeps a letter in the Outbox.
    # ``category`` and ``code`` are what ``sorting`` found out.
    "messages": {
        "in_reply_to": "TEXT NOT NULL DEFAULT ''",
        "references_header": "TEXT NOT NULL DEFAULT ''",
        "remote_id": "TEXT NOT NULL DEFAULT ''",
        "starred": "INTEGER NOT NULL DEFAULT 0",
        "announced": "INTEGER NOT NULL DEFAULT 1",
        "reply_to": "TEXT NOT NULL DEFAULT ''",
        "unsubscribe": "TEXT NOT NULL DEFAULT ''",
        "security": "TEXT NOT NULL DEFAULT ''",
        "due_ms": "INTEGER NOT NULL DEFAULT 0",
        "attempts": "INTEGER NOT NULL DEFAULT 0",
        "problem": "TEXT NOT NULL DEFAULT ''",
        "category": "TEXT NOT NULL DEFAULT ''",
        "code": "TEXT NOT NULL DEFAULT ''",
        # The owner decided that this message needs no reply.
        "settled": "INTEGER NOT NULL DEFAULT 0",
    },
    "attachments": {"content_id": "TEXT NOT NULL DEFAULT ''"},
}


def _missing_columns(conn: sqlite3.Connection) -> list[tuple[str, str, str]]:
    return [
        (table, name, kind)
        for table, columns in _ADDED_COLUMNS.items()
        for name, kind in columns.items()
        if name not in {row["name"] for row in conn.execute(f"PRAGMA table_info({table})")}
    ]


def _init_tables(conn: sqlite3.Connection) -> None:
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            backend TEXT NOT NULL DEFAULT 'local',
            imap_endpoint TEXT NOT NULL DEFAULT '',
            smtp_endpoint TEXT NOT NULL DEFAULT '',
            username TEXT NOT NULL DEFAULT '',
            password TEXT NOT NULL DEFAULT '',
            can_send INTEGER NOT NULL DEFAULT 1,
            is_default INTEGER NOT NULL DEFAULT 0,
            created_ms INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS folders (
            account_id TEXT NOT NULL,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            special_use TEXT NOT NULL,
            sort_order INTEGER NOT NULL,
            PRIMARY KEY (account_id, id)
        );
        CREATE TABLE IF NOT EXISTS messages (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id TEXT NOT NULL,
            folder_id TEXT NOT NULL,
            rfc_message_id TEXT NOT NULL,
            sender TEXT NOT NULL,
            recipients TEXT NOT NULL,
            cc TEXT NOT NULL DEFAULT '',
            bcc TEXT NOT NULL DEFAULT '',
            subject TEXT NOT NULL,
            body TEXT NOT NULL,
            html TEXT NOT NULL DEFAULT '',
            snippet TEXT NOT NULL,
            date_iso TEXT NOT NULL,
            date_ms INTEGER NOT NULL,
            unread INTEGER NOT NULL DEFAULT 1,
            UNIQUE (account_id, folder_id, rfc_message_id)
        );
        CREATE TABLE IF NOT EXISTS attachments (
            account_id TEXT NOT NULL,
            folder_id TEXT NOT NULL,
            rfc_message_id TEXT NOT NULL,
            part_id TEXT NOT NULL,
            name TEXT NOT NULL,
            content_type TEXT NOT NULL,
            size INTEGER NOT NULL,
            sha256 TEXT NOT NULL,
            content BLOB NOT NULL,
            PRIMARY KEY (account_id, folder_id, rfc_message_id, part_id)
        );
        -- Further server copies of a message that Mail shows once.
        CREATE TABLE IF NOT EXISTS copies (
            account_id TEXT NOT NULL,
            folder_id TEXT NOT NULL,
            remote_id TEXT NOT NULL,
            rfc_message_id TEXT NOT NULL,
            PRIMARY KEY (account_id, folder_id, remote_id)
        );
        CREATE TABLE IF NOT EXISTS invite_answers (
            account_id TEXT NOT NULL,
            uid TEXT NOT NULL,
            response TEXT NOT NULL,
            PRIMARY KEY (account_id, uid)
        );
        CREATE TABLE IF NOT EXISTS image_senders (address TEXT PRIMARY KEY);
        -- Categories the owner chose for all mail of a sender.
        CREATE TABLE IF NOT EXISTS sorted_senders (address TEXT PRIMARY KEY, category TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS translations (
            rfc_message_id TEXT NOT NULL,
            language TEXT NOT NULL,
            subject TEXT NOT NULL,
            body TEXT NOT NULL,
            html TEXT NOT NULL,
            made_ms INTEGER NOT NULL,
            PRIMARY KEY (rfc_message_id, language)
        );
        -- What happens to arriving mail. The account ``*`` stands for every account.
        CREATE TABLE IF NOT EXISTS rules (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id TEXT NOT NULL,
            sender TEXT NOT NULL,
            recipient TEXT NOT NULL,
            subject TEXT NOT NULL,
            folder TEXT NOT NULL,
            mark_read INTEGER NOT NULL,
            star INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS messages_by_date ON messages (account_id, folder_id, date_ms);
        CREATE INDEX IF NOT EXISTS messages_by_rfc_id ON messages (account_id, rfc_message_id);
        DROP TRIGGER IF EXISTS messages_fts_insert;
        DROP TRIGGER IF EXISTS messages_fts_delete;
        DROP TRIGGER IF EXISTS messages_fts_update;
        DROP TABLE IF EXISTS messages_fts;
        """
    )
    missing = _missing_columns(conn)
    for table, name, kind in missing:
        conn.execute(f"ALTER TABLE {table} ADD COLUMN {name} {kind}")
    if any(name == "content_id" for _, name, _ in missing):
        _rewrite_markup_bodies(conn)
    if any(name == "category" for _, name, _ in missing):
        for row in conn.execute("SELECT * FROM messages WHERE folder_id NOT IN ('Sent', 'Drafts', 'Outbox')").fetchall():
            conn.execute("UPDATE messages SET category = ?, code = ? WHERE seq = ?", (*_sorted(conn, dict(row)), row["seq"]))
    if any(name == "due_ms" for _, name, _ in missing):
        for row in conn.execute("SELECT id FROM accounts").fetchall():
            _seed_standard_folders(conn, row["id"])


def _rewrite_markup_bodies(conn: sqlite3.Connection) -> None:
    """Replace text that earlier versions took from HTML together with its style sheets."""
    rows = conn.execute("SELECT seq, body, html FROM messages WHERE html != ''").fetchall()
    for row in rows:
        stripped = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", row["html"])).strip()
        if row["body"] == stripped:
            body = html_mail.to_text(row["html"])
            conn.execute(
                "UPDATE messages SET body = ?, snippet = ? WHERE seq = ?",
                (body, _snippet(body), row["seq"]),
            )


def _sorted(conn: sqlite3.Connection, row: dict) -> tuple[str, str]:
    """The category of a message and the code it brings."""
    address = _sender_address(row["sender"])
    code = sorting.code(row["subject"], row["body"] or html_mail.to_text(row["html"]))
    chosen = conn.execute("SELECT category FROM sorted_senders WHERE address = ?", (address,)).fetchone()
    if chosen:
        return chosen["category"], code
    known = address and conn.execute(
        "SELECT 1 FROM messages WHERE folder_id = 'Sent' AND instr(lower(recipients || ' ' || cc), ?) LIMIT 1", (address,)
    ).fetchone()
    invitation = conn.execute(
        "SELECT 1 FROM attachments WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ? AND content_type = 'text/calendar'",
        (row["account_id"], row["folder_id"], row["rfc_message_id"]),
    ).fetchone()
    return sorting.category(
        address, known=bool(known), answers=bool(row["in_reply_to"]), invitation=bool(invitation),
        unsubscribe=bool(row["unsubscribe"]), has_code=bool(code),
    ), code


# Where a reply stops and its signature or the message it answers begins.
_QUOTED = re.compile(
    r"^(?:>|-- ?$|\s*-{4,}[^-\n]+-{4,}\s*$|On [^\n]{8,200}(?:\n[^\n]{1,100})? wrote:\s*$|[^\n]{4,200}写道[:\uff1a]\s*$)", re.MULTILINE
)


def _snippet(body: str) -> str:
    body = body or ""
    return " ".join((_QUOTED.split(body, maxsplit=1)[0].strip() or body).split())[:200]


def _seed_standard_folders(conn: sqlite3.Connection, account_id: str) -> None:
    for folder_id, folder_name, special_use, order in STANDARD_FOLDERS:
        conn.execute(
            """
            INSERT OR IGNORE INTO folders (account_id, id, name, special_use, sort_order)
            VALUES (?, ?, ?, ?, ?)
            """,
            (account_id, folder_id, folder_name, json.dumps(special_use), order),
        )


def _ensure_default_account(conn: sqlite3.Connection) -> None:
    count = conn.execute("SELECT COUNT(*) FROM accounts").fetchone()[0]
    if count == 0:
        now_ms = int(time.time() * 1000)
        conn.execute(
            """
            INSERT INTO accounts (id, name, email, backend, can_send, is_default, created_ms)
            VALUES (?, ?, ?, 'local', 1, 1, ?)
            """,
            (DEFAULT_ACCOUNT_ID, "Local Mailbox", "local@yuos.local", now_ms),
        )
        _seed_standard_folders(conn, DEFAULT_ACCOUNT_ID)


def _adopt_earlier_mailbox() -> None:
    """Take over the mailbox Mail kept while its App id was ``email``."""
    root = Path(os.environ.get("YUOS_DATA_DIR") or "")
    earlier = root.parent / "email"
    if root.name != "yuos-mail" or not (earlier / "mail/mailbox.db").is_file():
        return
    lock = _lock(str(root / "adopt.lock"))
    try:
        current = root / "mail/mailbox.db"
        if current.exists():
            conn = sqlite3.connect(current)
            try:
                if conn.execute("SELECT 1 FROM accounts WHERE backend != 'local'").fetchone():
                    return
            except sqlite3.OperationalError:
                pass
            finally:
                conn.close()
        for name in ("mail", "mail-sync", "mail-requests"):
            if (earlier / name).is_dir():
                shutil.rmtree(root / name, ignore_errors=True)
                os.rename(earlier / name, root / name)
    finally:
        os.close(lock)


@contextmanager
def _mailbox_rw():
    directory = _private_directory("mail")
    _adopt_earlier_mailbox()
    db_path = os.path.join(directory, "mailbox.db")
    lock_fd = _lock(db_path + ".lock")
    try:
        creating = not os.path.exists(db_path)
        conn = sqlite3.connect(db_path)
        conn.row_factory = sqlite3.Row
        if creating and _IS_POSIX:
            os.chmod(db_path, 0o600)
        try:
            _init_tables(conn)
            _ensure_default_account(conn)
            yield conn
            conn.commit()
        finally:
            conn.close()
    finally:
        os.close(lock_fd)


@contextmanager
def _mailbox_ro():
    directory = _private_directory("mail")
    _adopt_earlier_mailbox()
    db_path = os.path.join(directory, "mailbox.db")
    if not os.path.exists(db_path):
        with _mailbox_rw():
            pass
    conn = sqlite3.connect(f"file:{Path(db_path).as_posix()}?mode=ro", uri=True, timeout=30)
    conn.row_factory = sqlite3.Row
    try:
        if _missing_columns(conn):
            with _mailbox_rw():
                pass
        yield conn
    finally:
        conn.close()


def _account_row_or_raise(conn: sqlite3.Connection, account_id: str) -> dict:
    row = conn.execute("SELECT * FROM accounts WHERE id = ?", (account_id,)).fetchone()
    if row is None:
        raise ValueError(f"unknown Yu Mail account: {account_id}")
    return dict(row)


def _public_account(row: sqlite3.Row | dict) -> dict:
    item = dict(row)
    return {
        "id": item["id"],
        # The built-in account is the only one Mail names itself.
        "name": localized(item["name"]) if item["id"] == DEFAULT_ACCOUNT_ID else item["name"],
        "email": item["email"],
        "backend": item["backend"],
        "imap_endpoint": item["imap_endpoint"],
        "smtp_endpoint": item["smtp_endpoint"],
        "can_send": bool(item["can_send"]),
        "default": bool(item["is_default"]),
        "signature": item["signature"],
        "aliases": json.loads(item["aliases"]),
        "sync_error": item["sync_error"],
    }


def _secret_name(account_id: str) -> str:
    return "MAIL_PASSWORD_" + hashlib.sha256(account_id.encode("utf-8")).hexdigest()[:16].upper()


def _with_password(account: dict) -> dict:
    """The account with its password from the system credential store."""
    if account["backend"] != "imap":
        return account
    if account["password"]:
        # Earlier versions kept the password in the mailbox file.
        app.store_secret(_secret_name(account["id"]), account["password"])
        with _mailbox_rw() as conn:
            conn.execute("PRAGMA secure_delete = ON")
            conn.execute("UPDATE accounts SET password = '' WHERE id = ?", (account["id"],))
        return account
    try:
        password = app.secret(_secret_name(account["id"]), namespace=os.environ["YUOS_APP_ID"])
    except (RuntimeError, kernel.KernelDenied, kernel.KernelUnavailable) as error:
        raise ValueError(
            localized("The password of {email} is not available. Enter it again.", email=account["email"])
        ) from error
    return {**account, "password": password}


@contextmanager
def open_mailbox(account: dict):
    """The account's mailbox on its service, and the service's names of its folders."""
    with _mailbox_ro() as conn:
        remotes = {
            row["id"]: row["remote"]
            for row in conn.execute(
                "SELECT id, remote FROM folders WHERE account_id = ? AND remote != ''", (account["id"],)
            )
        }
    with transport.connect(_with_password(account)) as mailbox:
        if not remotes:
            remotes = {folder["id"]: folder["remote"] for folder in mailbox.folders()}
        yield mailbox, remotes


def _remote_folder(mailbox, remotes: dict[str, str], account_id: str, folder_id: str) -> str:
    """The service's folder, created when the service has none for this purpose yet."""
    if folder_id not in remotes:
        remotes[folder_id] = mailbox.create(folder_id)
        with _mailbox_rw() as conn:
            conn.execute(
                "UPDATE folders SET remote = ? WHERE account_id = ? AND id = ?",
                (remotes[folder_id], account_id, folder_id),
            )
    return remotes[folder_id]


def _remote_ids(mailbox, remotes: dict[str, str], row: dict) -> list[str]:
    """Every copy of a stored message on its service. Empty for local mail."""
    folder = remotes.get(row["folder_id"])
    if folder is None:
        return []
    with _mailbox_ro() as conn:
        copies = [
            item["remote_id"]
            for item in conn.execute(
                "SELECT remote_id FROM copies WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
                (row["account_id"], row["folder_id"], row["rfc_message_id"]),
            )
        ]
    first = row["remote_id"] or mailbox.find(folder, row["rfc_message_id"])
    return [first, *copies] if first else copies


@contextmanager
def _using(account: dict, opened=None):
    """An open mailbox of the account, or a new one."""
    if opened:
        yield opened
    else:
        with open_mailbox(account) as fresh:
            yield fresh


def _moment(value: str) -> int:
    """A date and time in milliseconds; without a zone it is the owner's own time."""
    try:
        return int(datetime.fromisoformat(value).timestamp() * 1000)
    except ValueError as error:
        raise ValueError(localized("give the time as YYYY-MM-DDTHH:MM")) from error


def _now() -> int:
    return int(time.time() * 1000)


def _iso(ms: int) -> str:
    return datetime.fromtimestamp(ms / 1000, timezone.utc).isoformat(timespec="seconds").replace("+00:00", "Z")


def _row(conn: sqlite3.Connection, account_id: str, folder_id: str, rfc_id: str) -> dict:
    found = conn.execute(
        "SELECT * FROM messages WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
        (account_id, folder_id, rfc_id),
    ).fetchone()
    if found is None:
        raise ValueError(localized("message not found in the selected mailbox"))
    return dict(found)


def _referenced(account_id: str, reference: str) -> tuple[dict, dict]:
    """The account and stored message behind a message reference."""
    ref_account, folder_id, rfc_id = decode_message_id(reference)
    if ref_account != account_id:
        raise ValueError("message reference belongs to a different Yu Mail account")
    with _mailbox_ro() as conn:
        return _account_row_or_raise(conn, account_id), _row(conn, account_id, folder_id, rfc_id)


def _forget(conn: sqlite3.Connection, account_id: str, folder_id: str, rfc_id: str) -> None:
    for table in ("messages", "attachments", "copies"):
        conn.execute(
            f"DELETE FROM {table} WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
            (account_id, folder_id, rfc_id),
        )


def _address_list(raw: str) -> list[str]:
    if not raw or not raw.strip():
        return []
    parsed = [
        f"{name} <{addr}>".strip() if name else addr
        for name, addr in getaddresses([raw])
        if addr
    ]
    return parsed or [part.strip() for part in raw.split(",") if part.strip()]


def _attachments_for(
    conn: sqlite3.Connection, account_id: str, folder_id: str, rfc_id: str, html: str
) -> list[dict]:
    rows = conn.execute(
        """
        SELECT part_id, name, content_type, size, sha256, content_id
        FROM attachments
        WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?
        ORDER BY part_id
        """,
        (account_id, folder_id, rfc_id),
    ).fetchall()
    shown = set()
    if any(row["content_id"] for row in rows):
        shown = {html_mail.content_id(url) for url in html_mail.image_urls(html)}
    return [
        {
            "id": row["part_id"],
            "name": row["name"],
            "content_type": row["content_type"],
            "size": row["size"],
            "sha256": f"sha256:{row['sha256']}",
            # An invitation is part of the message too: the reader shows what it asks.
            "inline": (bool(row["content_id"]) and row["content_id"] in shown)
            or row["content_type"] == "text/calendar",
        }
        for row in rows
    ]


def _sender_address(sender: str) -> str:
    return next((address for _, address in getaddresses([sender])), "").lower()


def _format_message(conn: sqlite3.Connection, row: sqlite3.Row | dict, *, full: bool = False, alone: bool = False) -> dict:
    item = dict(row)
    msg_id = encode_message_id(item["account_id"], item["folder_id"], item["rfc_message_id"])
    atts = _attachments_for(
        conn, item["account_id"], item["folder_id"], item["rfc_message_id"], item["html"]
    )
    files = sum(not att["inline"] for att in atts)
    payload: dict = {
        "id": msg_id,
        "account": item["account_id"],
        "folder": item["folder_id"],
        "rfc_message_id": item["rfc_message_id"],
        "sequence": item["seq"],
        "from": item["sender"],
        "to": _address_list(item["recipients"]),
        "cc": _address_list(item["cc"]),
        "subject": item["subject"],
        "snippet": item["snippet"],
        "date": item["date_iso"],
        "unread": bool(item["unread"]),
        "starred": bool(item["starred"]),
        "in_reply_to": item.get("in_reply_to", ""),
        "references": item.get("references_header", ""),
        "due": _iso(item["due_ms"]) if item["due_ms"] else "",
        "category": item["category"] or "personal",
        "code": item["code"],
        "has_attachments": bool(files),
        "attachment_count": files,
        "object": _reference("mail-message", msg_id),
    }
    if full:
        body = item["body"]
        truncated = len(body.encode("utf-8")) > MAX_BODY_BYTES
        if truncated:
            body = body.encode("utf-8")[:MAX_BODY_BYTES].decode("utf-8", errors="ignore")
        payload.update({
            "bcc": _address_list(item["bcc"]),
            "body": body,
            "html": item["html"],
            "truncated": truncated,
            "attachments": atts,
            "remote_images": sum(
                html_mail.content_id(url) is None for url in html_mail.image_urls(item["html"])
            ),
            "images_allowed": conn.execute(
                "SELECT 1 FROM image_senders WHERE address = ?", (_sender_address(item["sender"]),)
            ).fetchone() is not None,
            "reply_to": item["reply_to"],
            # A web page the owner has to open, or ``direct`` when Mail can do it.
            "unsubscribe": item["unsubscribe"] if item["unsubscribe"].startswith("https:") else item["unsubscribe"] and "direct",
            "security": item["security"].split(),
            "problem": _problem(item),
            "waiting": bool(item["attempts"]),
            "invitation": _invitation(conn, item),
            "conversation": [] if alone else [_format_message(conn, other) for other in _conversation(conn, item)],
        })
        if not payload["invitation"]:
            for att in atts:
                att["inline"] = att["inline"] and att["content_type"] != "text/calendar"
    return payload


def _problem(item: dict) -> str:
    """Why a letter stays in the Outbox."""
    if item["problem"] != SENDING:
        return item["problem"]
    # Mail stopped between handing the letter over and hearing back.
    return localized("It is not known whether this message was sent.") if _now() - item["due_ms"] > 120_000 else ""


def _calendar_part(conn: sqlite3.Connection, item: dict) -> str | None:
    part = conn.execute(
        """
        SELECT content FROM attachments
        WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?
          AND (content_type = 'text/calendar' OR lower(name) LIKE '%.ics')
        ORDER BY part_id LIMIT 1
        """,
        (item["account_id"], item["folder_id"], item["rfc_message_id"]),
    ).fetchone()
    return bytes(part["content"]).decode("utf-8", "replace") if part else None


def _invitation(conn: sqlite3.Connection, item: dict) -> dict | None:
    ics = _calendar_part(conn, item)
    found = invite.parse(ics) if ics else None
    if found is None:
        return None
    answer = conn.execute(
        "SELECT response FROM invite_answers WHERE account_id = ? AND uid = ?",
        (item["account_id"], found["uid"]),
    ).fetchone()
    return {**found, "response": answer["response"] if answer else None}


def _conversation(conn: sqlite3.Connection, item: dict) -> list[sqlite3.Row]:
    """The other messages of the same conversation, oldest first."""
    own = item["rfc_message_id"]
    earlier = list(dict.fromkeys(f"{item['references_header']} {item['in_reply_to']}".split()))[-50:]
    root = earlier[0] if earlier else own
    marks = ",".join("?" for _ in earlier) or "''"
    return conn.execute(
        f"""
        SELECT * FROM messages WHERE account_id = ? AND rfc_message_id != ?
          AND folder_id NOT IN ('Drafts', 'Outbox', 'Trash', 'Junk')
          AND (rfc_message_id IN ({marks}) OR in_reply_to = ? OR instr(references_header, ?))
        GROUP BY rfc_message_id ORDER BY date_ms LIMIT 50
        """,
        (item["account_id"], own, *earlier, own, root),
    ).fetchall()


def quoted(message: dict) -> dict:
    """A message with the places where it starts to repeat an earlier one."""
    body = _QUOTED.search(message["body"])
    return {
        **message,
        "quote": {
            "html": html_mail.quote_at(message["html"]),
            "body": body.start() if body and message["body"][:body.start()].strip() else None,
        },
    }


def message(reference: str) -> dict:
    """A message with everything its conversation says, for the window."""
    def whole(row) -> dict:
        return quoted(_format_message(conn, row, full=True, alone=True))

    account_id, folder_id, rfc_id = decode_message_id(reference)
    with _mailbox_ro() as conn:
        # Whoever kept the reference may not know that the message moved since.
        row = conn.execute(
            "SELECT * FROM messages WHERE account_id = ? AND rfc_message_id = ? ORDER BY folder_id = ? DESC, seq DESC LIMIT 1",
            (account_id, rfc_id, folder_id),
        ).fetchone()
        if row is None:
            raise ValueError(localized("message not found in the selected mailbox"))
        others = _conversation(conn, row)
        # The newest twenty say enough of a long one.
        return {**whole(row), "conversation": [whole(other) for other in others[-20:]]}


def _draft_review_fingerprint(message: dict) -> str:
    canonical = json.dumps(
        {
            "account": message["account"],
            "from": message["from"],
            "to": message["to"],
            "cc": message["cc"],
            "bcc": message.get("bcc", []),
            "subject": message["subject"],
            "body": message.get("body", ""),
            "html": message.get("html", ""),
            "attachments": [
                {"id": att["id"], "name": att["name"], "size": att["size"], "sha256": att["sha256"]}
                for att in message.get("attachments", [])
            ],
        },
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")
    return "sha256:" + hashlib.sha256(canonical).hexdigest()


def store_incoming_message(
    account_id: str,
    *,
    sender: str,
    to: str,
    subject: str,
    body: str,
    cc: str = "",
    html: str = "",
    folder: str = "INBOX",
    rfc_message_id: str | None = None,
    unread: bool = True,
    attachments: list[dict] | None = None,
) -> dict:
    """Insert a message (and optional MIME attachments) into the local SQLite mailbox."""
    _account(account_id)
    files = []
    for index, att in enumerate(attachments or [], start=1):
        content = att.get("content") or b""
        content = content.encode("utf-8") if isinstance(content, str) else content
        files.append({
            "part_id": str(att.get("part_id") or f"1.{index}"),
            "name": str(att.get("name") or f"attachment-{index}.bin"),
            "content_type": str(att.get("content_type") or "application/octet-stream"),
            "content": content,
            "content_id": str(att.get("content_id") or ""),
        })
    with _mailbox_rw() as conn:
        if conn.execute("SELECT 1 FROM accounts WHERE id = ?", (account_id,)).fetchone() is None:
            local_slug = account_id.partition(":")[2]
            conn.execute(
                """
                INSERT INTO accounts (id, name, email, backend, can_send, is_default, created_ms)
                VALUES (?, ?, ?, 'local', 1, 0, ?)
                """,
                (account_id, local_slug, f"{local_slug}@yuos.local", int(time.time() * 1000)),
            )
        _seed_standard_folders(conn, account_id)
        row = _insert_message_in_tx(
            conn,
            account_id=account_id,
            folder_id=folder,
            rfc_message_id=rfc_message_id or make_msgid(domain="yuos.local"),
            sender=sender,
            recipients=to,
            cc=cc,
            subject=subject,
            body=body,
            html=html,
            unread=unread,
            announced=folder != "INBOX",
            attachments=files,
        )
        return _format_message(conn, row, full=True)


def _insert_message_in_tx(
    conn: sqlite3.Connection,
    *,
    account_id: str,
    folder_id: str,
    rfc_message_id: str,
    sender: str,
    recipients: str,
    subject: str,
    body: str,
    cc: str = "",
    bcc: str = "",
    html: str = "",
    unread: bool = False,
    starred: bool = False,
    announced: bool = True,
    in_reply_to: str = "",
    references_header: str = "",
    remote_id: str = "",
    date_iso: str = "",
    date_ms: int = 0,
    reply_to: str = "",
    unsubscribe: str = "",
    security: str = "",
    due_ms: int = 0,
    attachments: list[dict] | None = None,
) -> sqlite3.Row:
    if not date_ms:
        now = datetime.now(timezone.utc)
        date_iso, date_ms = now.isoformat().replace("+00:00", "Z"), int(now.timestamp() * 1000)
    _forget(conn, account_id, folder_id, rfc_message_id)
    conn.execute(
        """
        INSERT INTO messages (
            account_id, folder_id, rfc_message_id, sender, recipients, cc, bcc,
            subject, body, html, snippet, date_iso, date_ms, unread, starred, announced,
            in_reply_to, references_header, remote_id, reply_to, unsubscribe, security, due_ms
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        (
            account_id, folder_id, rfc_message_id, sender, recipients, cc, bcc,
            subject, body, html, _snippet(html_mail.to_text(html) if html else body), date_iso, date_ms, int(unread), int(starred), int(announced),
            in_reply_to, references_header, remote_id, reply_to, unsubscribe, security, due_ms,
        ),
    )
    conn.executemany(
        """
        INSERT INTO attachments (
            account_id, folder_id, rfc_message_id, part_id, name, content_type, size, sha256,
            content, content_id
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        [
            (
                account_id, folder_id, rfc_message_id, att["part_id"], att["name"], att["content_type"],
                len(att["content"]), hashlib.sha256(att["content"]).hexdigest(),
                att["content"], att.get("content_id", ""),
            )
            for att in attachments or []
        ],
    )
    stored = "SELECT * FROM messages WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?"
    key = (account_id, folder_id, rfc_message_id)
    if folder_id not in ("Sent", "Drafts", "Outbox"):
        row = dict(conn.execute(stored, key).fetchone())
        conn.execute("UPDATE messages SET category = ?, code = ? WHERE seq = ?", (*_sorted(conn, row), row["seq"]))
    return conn.execute(stored, key).fetchone()


def _stored_attachments(conn: sqlite3.Connection, row: dict) -> list[dict]:
    return [
        {**dict(item), "content": bytes(item["content"])}
        for item in conn.execute(
            """
            SELECT part_id, name, content_type, content, content_id FROM attachments
            WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ? ORDER BY part_id
            """,
            (row["account_id"], row["folder_id"], row["rfc_message_id"]),
        )
    ]


def _deliver_local_copies(conn: sqlite3.Connection, sent: dict) -> None:
    """Put a sent message into the inboxes of recipients that live on this computer."""
    addresses = {address.lower() for address in transport.addresses(sent["recipients"], sent["cc"], sent["bcc"])}
    marks = ",".join("?" for _ in addresses)
    for target in conn.execute(
        f"SELECT id FROM accounts WHERE backend = 'local' AND LOWER(email) IN ({marks})", tuple(addresses)
    ).fetchall():
        _insert_message_in_tx(
            conn,
            account_id=target["id"],
            folder_id="INBOX",
            unread=True,
            announced=False,
            attachments=_stored_attachments(conn, sent),
            **{key: sent[key] for key in (
                "rfc_message_id", "sender", "recipients", "cc", "subject", "body", "html",
                "in_reply_to", "references_header", "security",
            )},
        )


def _parser(command: str) -> argparse.ArgumentParser:
    return argparse.ArgumentParser(prog=f"email {command}", add_help=False)


def _account_parser(command: str) -> argparse.ArgumentParser:
    parser = _parser(command)
    parser.add_argument("--account", required=True, type=_account)
    return parser


def _check_outgoing(options, *, draft: bool = False) -> None:
    for value in (options.to, options.subject, options.cc or "", options.bcc or ""):
        if any(ch in value for ch in "\r\n\0") or len(value.encode("utf-8")) > 4096:
            raise ValueError(localized("mail recipient and subject headers must be bounded and contain no newlines"))
    if not draft and not any(value and value.strip() for value in (options.to, options.cc, options.bcc)):
        raise ValueError(localized("mail recipient list cannot be empty"))
    if (
        "\0" in options.body
        or len(options.body.encode("utf-8")) > MAX_BODY_BYTES
        or len((options.html or "").encode("utf-8")) > MAX_HTML_BYTES
    ):
        raise ValueError(localized("mail body exceeds the Yu Mail request limit"))


def _slugify_account(email_addr: str) -> str:
    cleaned = re.sub(r"[^a-zA-Z0-9_-]+", "_", email_addr.strip().lower()).strip("_")
    return (cleaned or "account")[:64]


def cmd_accounts(args: list[str]) -> dict:
    parser = _parser("accounts")
    parser.add_argument("--email")
    parser.add_argument("--name")
    parser.add_argument("--backend", choices=["local", "imap", "himalaya", "gmail", "outlook"])
    parser.add_argument("--imap-endpoint")
    parser.add_argument("--smtp-endpoint")
    parser.add_argument("--username")
    parser.add_argument("--password")
    options = parser.parse_args(args)

    if options.email is not None and options.password:
        candidate = {
            "backend": "imap",
            "email": options.email.strip(),
            "username": (options.username or options.email).strip(),
            "password": options.password,
            "imap_endpoint": (options.imap_endpoint or "").strip(),
            "smtp_endpoint": (options.smtp_endpoint or "").strip(),
        }
        transport.verify_sign_in(candidate)
        app.store_secret(
            _secret_name(f"{DEFAULT_PROFILE}:{_slugify_account(candidate['email'])}"), options.password
        )
    with _mailbox_rw() as conn:
        created = None
        if options.email is not None:
            email_addr = options.email.strip()
            if (
                not email_addr
                or "@" not in email_addr
                or any(ch in email_addr for ch in " \r\n\t\0")
                or len(email_addr) > 320
            ):
                raise ValueError(localized("email must be a valid bounded address"))
            if options.imap_endpoint:
                transport.parse_endpoint(options.imap_endpoint, 993)
            if options.smtp_endpoint:
                transport.parse_endpoint(options.smtp_endpoint, 587)
            inferred_backend = options.backend or (
                "imap" if (options.imap_endpoint or options.smtp_endpoint) else "local"
            )
            slug = _slugify_account(email_addr)
            account_id = f"{DEFAULT_PROFILE}:{slug}"
            display_name = (options.name or email_addr.split("@", 1)[0]).strip()[:128] or email_addr
            now_ms = int(time.time() * 1000)
            conn.execute(
                """
                INSERT INTO accounts (
                    id, name, email, backend, imap_endpoint, smtp_endpoint,
                    username, can_send, is_default, created_ms
                ) VALUES (?, ?, ?, ?, ?, ?, ?, 1, 0, ?)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    email = excluded.email,
                    backend = excluded.backend,
                    imap_endpoint = excluded.imap_endpoint,
                    smtp_endpoint = excluded.smtp_endpoint,
                    username = excluded.username,
                    password = '',
                    sync_error = ''
                """,
                (
                    account_id,
                    display_name,
                    email_addr,
                    inferred_backend,
                    (options.imap_endpoint or "").strip(),
                    (options.smtp_endpoint or "").strip(),
                    (options.username or "").strip(),
                    now_ms,
                ),
            )
            _seed_standard_folders(conn, account_id)
            row = conn.execute("SELECT * FROM accounts WHERE id = ?", (account_id,)).fetchone()
            created = _public_account(row)

        rows = conn.execute(
            "SELECT * FROM accounts ORDER BY is_default DESC, created_ms ASC, id ASC"
        ).fetchall()
        payload = {"accounts": [_public_account(row) for row in rows], "backend": "yuos-mail"}
        if created is not None:
            payload["account"] = created
        return payload


def cmd_account_update(args: list[str]) -> dict:
    parser = _account_parser("account_update")
    parser.add_argument("--name")
    parser.add_argument("--signature")
    parser.add_argument("--aliases", type=json.loads)
    parser.add_argument("--password")
    parser.add_argument("--default", action="store_true")
    options = parser.parse_args(args)
    if options.name is not None and not 1 <= len(options.name.strip()) <= 128:
        raise ValueError(localized("the display name must have between 1 and 128 characters"))
    if options.signature is not None and len(options.signature) > 4096:
        raise ValueError(localized("the signature is too long"))
    if options.aliases is not None and (
        not isinstance(options.aliases, list)
        or len(options.aliases) > 50
        or not all(isinstance(item, str) and len(item) <= 320 and re.fullmatch(r"[^\s@,]+@[^\s@,]+", parseaddr(item)[1])
                   and not re.search(r"[\r\n\0]", item) for item in options.aliases)
    ):
        raise ValueError(localized("email must be a valid bounded address"))
    if options.password:
        with _mailbox_ro() as conn:
            account = _account_row_or_raise(conn, options.account)
        transport.verify_sign_in({**account, "password": options.password})
        app.store_secret(_secret_name(options.account), options.password)
    with _mailbox_rw() as conn:
        _account_row_or_raise(conn, options.account)
        if options.name is not None:
            conn.execute("UPDATE accounts SET name = ? WHERE id = ?", (options.name.strip(), options.account))
        if options.signature is not None:
            conn.execute(
                "UPDATE accounts SET signature = ? WHERE id = ?", (options.signature.strip(), options.account)
            )
        if options.aliases is not None:
            conn.execute("UPDATE accounts SET aliases = ? WHERE id = ?", (json.dumps(options.aliases), options.account))
        if options.password:
            conn.execute("UPDATE accounts SET password = '', sync_error = '' WHERE id = ?", (options.account,))
        if options.default:
            conn.execute("UPDATE accounts SET is_default = (id = ?)", (options.account,))
        return {"account": _public_account(_account_row_or_raise(conn, options.account))}


def cmd_account_remove(args: list[str]) -> dict:
    parser = _account_parser("account_remove")
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)
    with _mailbox_rw() as conn:
        account = _account_row_or_raise(conn, options.account)
        for table in ("messages", "attachments", "copies", "folders", "invite_answers", "rules"):
            conn.execute(f"DELETE FROM {table} WHERE account_id = ?", (options.account,))
        conn.execute("DELETE FROM accounts WHERE id = ?", (options.account,))
    if account["backend"] == "imap":
        try:
            app.revoke_secret(_secret_name(options.account))
        except (RuntimeError, kernel.KernelDenied, kernel.KernelUnavailable):
            pass  # It was never stored.
    return {"account": options.account, "removed": True}


# How long a code is of use.
CODE_MS = 30 * 60_000
# Notices and newsletters, except those that want the owner's attention now.
_ASIDE = "category = ? AND starred = 0 AND due_ms = 0 AND (code = '' OR date_ms <= ?)"
_IN_VIEW = "(category NOT IN ('notice', 'newsletter') OR starred != 0 OR due_ms > 0 OR (code != '' AND date_ms > ?))"


def _aside(conn: sqlite3.Connection, account_id: str) -> list[dict]:
    """The notices and the newsletters of an inbox, each in a few words."""
    found = []
    for category in sorting.CATEGORIES[1:]:
        rows = conn.execute(
            f"SELECT sender, date_iso, unread FROM messages WHERE account_id = ? AND folder_id = 'INBOX' AND {_ASIDE}"
            " ORDER BY date_ms DESC, seq DESC",
            (account_id, category, _now() - CODE_MS),
        ).fetchall()
        names = (parseaddr(row["sender"]) for row in rows[:20])
        found.append({
            "id": category,
            "total_count": len(rows),
            "unread_count": sum(row["unread"] != 0 for row in rows),
            "senders": list(dict.fromkeys(name or address for name, address in names))[:3],
            "date": rows[0]["date_iso"] if rows else "",
        })
    return found


# Messages that left the inbox until a later time.
_SNOOZED = "folder_id = 'INBOX' AND due_ms > ?"


def cmd_folders(args: list[str]) -> dict:
    options = _account_parser("folders").parse_args(args)
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, options.account)
        rows = conn.execute(
            """
            SELECT f.id, f.name, f.special_use,
                   COUNT(m.seq) AS total_count,
                   COALESCE(SUM(m.unread != 0), 0) AS unread_count
            FROM folders f
            LEFT JOIN messages m
              ON m.account_id = f.account_id AND m.folder_id = f.id AND (m.due_ms <= ? OR f.id = 'Outbox')
            WHERE f.account_id = ?
            GROUP BY f.account_id, f.id
            ORDER BY f.sort_order ASC, f.id ASC
            """,
            (_now(), options.account),
        ).fetchall()
        rows = [dict(row) for row in rows if row["id"] != "Outbox" or row["total_count"]]
        aside = _aside(conn, options.account)
        snoozed = conn.execute(
            f"SELECT COUNT(*) FROM messages WHERE account_id = ? AND {_SNOOZED}", (options.account, _now())
        ).fetchone()[0]
        if snoozed:
            after = next((at for at, row in enumerate(rows) if row["id"] == "INBOX"), -1) + 1
            rows.insert(after, {
                "id": "Snoozed", "name": "Snoozed", "special_use": '["snoozed"]', "total_count": snoozed, "unread_count": 0,
            })
    return {
        "account": options.account,
        "folders": [
            {
                "id": row["id"],
                "name": row["name"],
                "special_use": json.loads(row["special_use"]),
                "total_count": int(row["total_count"]),
                "unread_count": int(row["unread_count"]),
                **({"categories": aside} if row["id"] == "INBOX" else {}),
            }
            for row in rows
        ],
        "sync_error": account["sync_error"] or None,
    }


def cmd_list(args: list[str]) -> dict:
    parser = _account_parser("list")
    parser.add_argument("--folder")
    parser.add_argument("--max-results", type=int, default=10)
    parser.add_argument("--offset", type=int, default=0)
    parser.add_argument("--unread", action="store_true")
    parser.add_argument("--starred", action="store_true")
    parser.add_argument("--category", choices=sorting.CATEGORIES)
    options = parser.parse_args(args)
    if not 1 <= options.max_results <= 500 or options.offset < 0:
        raise ValueError("max-results must be between 1 and 500")
    folder_id = (options.folder or "").strip()
    if not folder_id and not options.starred:
        folder_id = "INBOX"
    sql, params = "SELECT * FROM messages WHERE account_id = ?", [options.account]
    order = "date_ms DESC, seq DESC"
    if folder_id == "Snoozed":
        sql += f" AND {_SNOOZED}"
        params.append(_now())
        order = "due_ms, seq"
    elif folder_id == "Outbox":
        sql += " AND folder_id = 'Outbox'"
        order = "due_ms, seq"
    elif folder_id:
        sql += " AND folder_id = ? AND due_ms <= ?"
        params += [folder_id, _now()]
        order = "max(date_ms, due_ms) DESC, seq DESC"
    if options.unread:
        sql += " AND unread != 0"
    if options.starred:
        sql += " AND starred != 0"
    if options.category == "personal":
        sql += f" AND {_IN_VIEW}"
        params.append(_now() - CODE_MS)
    elif options.category:
        sql += f" AND {_ASIDE}"
        params += [options.category, _now() - CODE_MS]
    sql += f" ORDER BY {order} LIMIT ? OFFSET ?"
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        rows = conn.execute(sql, (*params, options.max_results, options.offset)).fetchall()
        return {
            "account": options.account,
            "folder": folder_id,
            "messages": [_format_message(conn, row, full=False) for row in rows],
        }


def _identities(account: dict) -> list[tuple[str, str]]:
    """The addresses an account sends from, each with its full sender header."""
    headers = [transport.sender_header(account), *json.loads(account["aliases"])]
    return [(parseaddr(header)[1].lower(), header) for header in headers]


def _identity(account: dict, wanted: str | None, original: dict | None = None) -> str:
    """The sender header for a letter: as asked, or the address the original was sent to."""
    known = dict(reversed(_identities(account)))
    if wanted:
        header = known.get(parseaddr(wanted)[1].lower())
        if header is None:
            raise ValueError(localized("{address} is not an address of this account", address=wanted))
        return header
    if original:
        for address in transport.addresses(original["recipients"], original["cc"]):
            if address.lower() in known:
                return known[address.lower()]
    return transport.sender_header(account)


def contacts() -> list[dict]:
    """People the owner corresponds with, the most frequent first."""
    found: dict[str, dict] = {}
    with _mailbox_ro() as conn:
        own = {address for row in conn.execute("SELECT * FROM accounts") for address, _ in _identities(dict(row))}
        rows = conn.execute(
            "SELECT sender, recipients, cc, folder_id FROM messages WHERE folder_id NOT IN ('Junk', 'Trash')"
            " ORDER BY date_ms DESC LIMIT 5000"
        ).fetchall()
    for row in rows:
        # Writing to someone says more than receiving their mail.
        sent = row["folder_id"] == "Sent"
        fields = [row["recipients"], row["cc"]] if sent else [row["sender"]]
        for name, address in getaddresses([field for field in fields if field]):
            key = address.lower()
            if "@" not in key or key in own or re.search(r"no-?reply|do-?not-?reply", key):
                continue
            person = found.setdefault(key, {"name": name, "address": address, "count": 0})
            person["name"] = person["name"] or name
            person["count"] += 5 if sent else 1
    return sorted(found.values(), key=lambda person: -person["count"])[:500]


def sort_sender(reference: str, category: str) -> None:
    """Put all mail of a message's sender into one category, also what comes later."""
    if category not in sorting.CATEGORIES:
        raise ValueError("unknown category")
    account_id, folder_id, rfc_id = decode_message_id(reference)
    with _mailbox_rw() as conn:
        address = _sender_address(_row(conn, account_id, folder_id, rfc_id)["sender"])
        conn.execute("INSERT OR REPLACE INTO sorted_senders VALUES (?, ?)", (address, category))
        for row in conn.execute("SELECT seq, sender FROM messages WHERE instr(lower(sender), ?)", (address,)).fetchall():
            if _sender_address(row["sender"]) == address:
                conn.execute("UPDATE messages SET category = ? WHERE seq = ?", (category, row["seq"]))


def settle(reference: str) -> None:
    """Note that a message needs no reply."""
    account_id, folder_id, rfc_id = decode_message_id(reference)
    with _mailbox_rw() as conn:
        conn.execute("UPDATE messages SET settled = 1 WHERE seq = ?", (_row(conn, account_id, folder_id, rfc_id)["seq"],))


def widget_unread() -> dict:
    with _mailbox_ro() as conn:
        unread = f"FROM messages WHERE folder_id = 'INBOX' AND unread != 0 AND due_ms <= {_now()}"
        count = conn.execute(f"SELECT COUNT(*) {unread}").fetchone()[0]
        rows = conn.execute(f"SELECT * {unread} ORDER BY date_ms DESC, seq DESC LIMIT 8").fetchall()
        messages = [{**_format_message(conn, row, full=False), "time": row["date_ms"] // 1000} for row in rows]
    return {
        "title": localized("Unread mail"),
        "detail": localized("{count} unread", count=count) if count else localized("Inbox zero"),
        "symbol": "mail",
        "tint": "#005cfe",
        "items": [
            {
                "title": (message["subject"] or localized("(no subject)"))[:120],
                "detail": (parseaddr(message["from"])[0] or message["from"])[:240],
                "time": message["time"],
                "link": message["object"],
            }
            for message in messages
        ],
        "actions": [{"id": "compose", "arguments": {}}],
        "refresh_seconds": 120,
    }


def cmd_search(args: list[str]) -> dict:
    parser = _account_parser("search")
    parser.add_argument("--query", required=True)
    parser.add_argument("--folder")
    parser.add_argument("--max-results", type=int, default=10)
    parser.add_argument("--remote", action="store_true")
    options = parser.parse_args(args)
    query_text = options.query.strip()
    if not query_text or len(query_text.encode("utf-8")) > 4096:
        raise ValueError(localized("query must be bounded nonempty search text"))
    if not 1 <= options.max_results <= 500:
        raise ValueError("max-results must be between 1 and 500")
    tokens = re.findall(r'(?:[^\s"]+:"[^"]*"|[^\s"]+|".*?")', query_text)
    terms: list[tuple[tuple[str, ...], str]] = []
    filters: list[tuple[str, str | None]] = []
    columns = {"from": "sender", "to": "recipients", "subject": "subject"}
    for token in tokens:
        operator, separator, raw_value = token.partition(":")
        if separator and operator.lower() in columns:
            value = raw_value.strip('"').strip()
            if not value:
                raise ValueError(localized("{operator}: search value cannot be empty", operator=operator))
            terms.append(((columns[operator.lower()],), value))
        elif separator and operator.lower() == "has":
            if raw_value.lower() != "attachment":
                raise ValueError(localized("supported has: filter is attachment"))
            filters.append(("attachment", None))
        elif separator and operator.lower() == "is":
            if raw_value.lower() not in ("unread", "starred"):
                raise ValueError(localized("supported is: filters are unread and starred"))
            filters.append((raw_value.lower(), None))
        elif separator and operator.lower() == "in":
            folder = raw_value.strip('"').strip()
            if not folder:
                raise ValueError(localized("{operator}: search value cannot be empty", operator="in"))
            filters.append(("folder", folder))
        elif separator:
            raise ValueError(localized("unsupported search operator: {operator}", operator=operator))
        else:
            value = token.strip('"').strip()
            if value:
                terms.append((("sender", "recipients", "subject", "body"), value))

    if not terms and not filters:
        raise ValueError(localized("query must contain search text or a supported filter"))
    sync_error = None
    if options.remote and terms:
        folder = options.folder or next((value for kind, value in filters if kind == "folder"), None)
        try:
            _fetch_matches(options.account, [value for _, value in terms], folder)
        except (OSError, RuntimeError, ValueError) as error:
            sync_error = str(error)
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        sql = "SELECT * FROM messages WHERE account_id = ?"
        params: list[object] = [options.account]
        # Chinese has no spaces between words, so text matches anywhere in a field.
        for fields, value in terms:
            sql += " AND (" + " OR ".join(f"instr(lower({field}), lower(?))" for field in fields) + ")"
            params.extend([value] * len(fields))
        if options.folder:
            sql += " AND messages.folder_id = ?"
            params.append(options.folder)
        for kind, value in filters:
            if kind == "attachment":
                sql += (
                    " AND EXISTS (SELECT 1 FROM attachments"
                    " WHERE attachments.account_id = messages.account_id"
                    " AND attachments.folder_id = messages.folder_id"
                    " AND attachments.rfc_message_id = messages.rfc_message_id)"
                )
            elif kind in ("unread", "starred"):
                sql += f" AND messages.{kind} != 0"
            else:
                sql += " AND messages.folder_id = ?"
                params.append(value)
        sql += " ORDER BY date_ms DESC, seq DESC LIMIT ?"
        params.append(options.max_results)
        rows = conn.execute(sql, params).fetchall()
        return {
            "account": options.account,
            "query": query_text,
            "messages": [_format_message(conn, row, full=False) for row in rows],
            "sync_error": sync_error,
        }


def _fetch_matches(account_id: str, terms: list[str], folder_id: str | None) -> None:
    """Bring messages that only the service has into the mailbox."""
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, account_id)
    if not transport.has_remote(account):
        return
    with open_mailbox(account) as (mailbox, remotes):
        for name, remote in remotes.items():
            if name != folder_id and (folder_id or name in ("Trash", "Junk")):
                continue
            with _mailbox_ro() as conn:
                known = _known(conn, account_id, name)
            missing = [item for item in mailbox.search(remote, terms) if item not in known][:25]
            if missing:
                listing = mailbox.listing(remote)
                _store_fetched(mailbox, account, name, remote, missing, listing, announce=set())


def cmd_read(args: list[str]) -> dict:
    parser = _account_parser("read")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    ref_account, folder_id, rfc_id = decode_message_id(options.id)
    if ref_account != options.account:
        raise ValueError("message reference belongs to a different Yu Mail account")
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        row = conn.execute(
            """
            SELECT * FROM messages
            WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?
            """,
            (options.account, folder_id, rfc_id),
        ).fetchone()
        if row is None:
            raise ValueError(localized("message not found in the selected mailbox"))
        return _format_message(conn, row, full=True)


def cmd_message_images(args: list[str]) -> dict:
    parser = _account_parser("message_images")
    parser.add_argument("--id", required=True)
    parser.add_argument("--remote", action="store_true")
    options = parser.parse_args(args)
    ref_account, folder_id, rfc_id = decode_message_id(options.id)
    if ref_account != options.account:
        raise ValueError("message reference belongs to a different Yu Mail account")
    key = (options.account, folder_id, rfc_id)
    with _mailbox_ro() as conn:
        row = conn.execute(
            "SELECT sender, html FROM messages WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
            key,
        ).fetchone()
        if row is None:
            raise ValueError(localized("message not found in the selected mailbox"))
        inline = {
            att["content_id"]: (att["content_type"], att["content"])
            for att in conn.execute(
                """
                SELECT content_id, content_type, content FROM attachments
                WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ? AND content_id != ''
                """,
                key,
            )
        }
    if options.remote:
        with _mailbox_rw() as conn:
            conn.execute(
                "INSERT OR IGNORE INTO image_senders VALUES (?)", (_sender_address(row["sender"]),)
            )
    return {
        "account": options.account,
        "id": options.id,
        "images": html_mail.load_images(row["html"], inline, remote=options.remote),
    }


def cmd_native_message(args: list[str]) -> dict:
    parser = _parser("native_message")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    account = _message_account(options.id)
    return cmd_read([f"--account={account}", f"--id={options.id}"])


def cmd_native_draft(args: list[str]) -> dict:
    parser = _parser("native_draft")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    ref_account, folder_id, rfc_id = decode_message_id(options.id)
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, ref_account)
        row = conn.execute(
            """
            SELECT * FROM messages
            WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?
            """,
            (ref_account, folder_id, rfc_id),
        ).fetchone()
        if row is None or folder_id != "Drafts":
            raise ValueError(localized("draft not found in Drafts"))
        return _draft_result(conn, row)


def _draft_result(conn: sqlite3.Connection, row: sqlite3.Row | dict) -> dict:
    message = _format_message(conn, row, full=True)
    return {
        "account": message["account"],
        "draft": {
            "id": message["id"],
            "account": message["account"],
            "review": _draft_review_fingerprint(message),
            "object": _reference("mail-draft", message["id"]),
            "message": message,
        },
    }


def _outgoing_parser(command: str) -> argparse.ArgumentParser:
    parser = _parser(command)
    parser.add_argument("--account", required=True, type=_account)
    parser.add_argument("--from", dest="sender")
    parser.add_argument("--to", default="")
    parser.add_argument("--subject", required=True)
    parser.add_argument("--body", required=True)
    parser.add_argument("--html")
    parser.add_argument("--cc")
    parser.add_argument("--bcc")
    parser.add_argument("--attachments", type=json.loads, default=[])
    parser.add_argument("--reply-to")
    parser.add_argument("--forward")
    parser.add_argument("--in-reply-to")
    parser.add_argument("--references")
    parser.add_argument("--sign", action="store_true")
    parser.add_argument("--encrypt", action="store_true")
    parser.add_argument("--request-id")
    return parser


def _read_files(paths: list) -> list[dict]:
    """Files to attach, by absolute path."""
    if not isinstance(paths, list) or not all(isinstance(path, str) for path in paths):
        raise ValueError("attachments must be a JSON array of absolute file paths")
    files, total = [], 0
    for path in paths:
        name = os.path.basename(path)
        if not os.path.isabs(path):
            raise ValueError("attachments must be a JSON array of absolute file paths")
        try:
            with open(path, "rb") as source:
                content = source.read(MAX_OUTGOING_BYTES + 1)
        except OSError as error:
            raise ValueError(localized("could not attach {name}: {error}", name=name, error=error.strerror)) from error
        total += len(content)
        if total > MAX_OUTGOING_BYTES:
            raise ValueError(localized("attachments can have at most 25 MB together"))
        files.append({
            "name": name,
            "content_type": mimetypes.guess_type(name)[0] or "application/octet-stream",
            "content": content,
        })
    return files


def _quotation(conn: sqlite3.Connection, original: dict, *, forward: bool) -> tuple[str, str, list[dict]]:
    """The original message as text and as HTML for a reply or forward, with the files it needs."""
    when = datetime.fromtimestamp(original["date_ms"] / 1000).astimezone().strftime("%Y-%m-%d %H:%M")
    files = _stored_attachments(conn, original)
    if original["html"]:
        inner = html_mail.fragment(original["html"])
    else:
        inner = html_mail.from_text(original["body"])
    if forward:
        lines = [
            f"---------- {localized('Forwarded message')} ----------",
            f"{localized('From')}: {original['sender']}",
            f"{localized('Date')}: {when}",
            f"{localized('Subject')}: {original['subject']}",
            f"{localized('To')}: {original['recipients']}",
        ]
        text = "\n".join(lines) + f"\n\n{original['body']}"
    else:
        lines = [localized("On {date}, {sender} wrote:", date=when, sender=original["sender"])]
        text = lines[0] + "\n" + "\n".join(f"> {line}".rstrip() for line in original["body"].splitlines())
        inner = (
            '<blockquote style="margin:0 0 0 .8ex;border-left:1px solid #ccc;padding-left:1ex">'
            f"{inner}</blockquote>"
        )
        shown = {html_mail.content_id(url) for url in html_mail.image_urls(original["html"])}
        files = [item for item in files if item["content_id"] and item["content_id"] in shown]
    return text, "<div>" + "<br>".join(map(escape, lines)) + f"</div><br>{inner}", files


def _outgoing(conn: sqlite3.Connection, account: dict, options) -> dict:
    """A message row, with its files, for what the owner wrote."""
    body, html = options.body, options.html or ""
    in_reply_to, references = options.in_reply_to or "", options.references or ""
    files = _read_files(options.attachments)
    source, original = options.reply_to or options.forward, None
    if options.reply_to and options.forward:
        raise ValueError("a message either replies or forwards")
    if source:
        original = _row(conn, *decode_message_id(source))
        text, quoted, needed = _quotation(conn, original, forward=bool(options.forward))
        if options.reply_to:
            in_reply_to = original["rfc_message_id"]
            known = original["references_header"].split()
            references = " ".join([*(item for item in known if item != in_reply_to), in_reply_to])
        if html or original["html"]:
            html = f"{html or html_mail.from_text(body)}<br>{quoted}"
        body = f"{body.rstrip()}\n\n{text}"
        files = [*needed, *files]
    return {
        "account_id": account["id"],
        "sender": _identity(account, options.sender, original if options.reply_to else None),
        "recipients": options.to.strip(),
        "cc": (options.cc or "").strip(),
        "bcc": (options.bcc or "").strip(),
        "subject": options.subject,
        "body": body,
        "html": html,
        "in_reply_to": in_reply_to,
        "references_header": references,
        "security": " ".join(name for name in ("encrypt", "sign") if getattr(options, name)),
        "attachments": files,
    }


def _numbered(files: list[dict]) -> list[dict]:
    return [{**item, "part_id": f"1.{index}"} for index, item in enumerate(files, start=2)]


def _mime(row: dict, files: list[dict], *, draft: bool = False) -> bytes:
    _, message = transport.build_rfc822_message(
        sender=row["sender"],
        to=row["recipients"],
        cc=row["cc"],
        bcc=row["bcc"],
        subject=row["subject"],
        body=row["body"],
        html=row["html"],
        attachments=files,
        rfc_message_id=row["rfc_message_id"],
        in_reply_to=row["in_reply_to"],
        references=row["references_header"],
    )
    if row.get("date_ms"):
        message.replace_header("Date", formatdate(row["date_ms"] / 1000, localtime=True))
    announced = pgp.announcement(parseaddr(row["sender"])[1])
    if announced:
        message["Autocrypt"] = announced
    sign, encrypt = "sign" in row["security"].split(), "encrypt" in row["security"].split()
    if encrypt or (sign and not draft):
        return transport.protect(message, sign=sign and not draft, encrypt=encrypt, draft=draft)
    return transport.to_wire(message)


def _queue(account: dict, letter: dict, due_ms: int) -> dict:
    """Put a letter into the Outbox and return its row."""
    if not account["can_send"]:
        raise ValueError(localized("selected account is not configured for sending"))
    people = transport.addresses(letter["recipients"], letter["cc"], letter["bcc"])
    chosen = letter["security"].split()
    if chosen:
        pgp.check(parseaddr(letter["sender"])[1], people, sign="sign" in chosen, encrypt="encrypt" in chosen)
    letter = {
        **letter,
        "account_id": account["id"],
        "rfc_message_id": make_msgid(domain=account["email"].rpartition("@")[2] or "yuos.local"),
        "attachments": _numbered(letter["attachments"]),
    }
    with _mailbox_rw() as conn:
        return dict(_insert_message_in_tx(conn, folder_id="Outbox", due_ms=due_ms, **letter))


def _send_queued(row: dict) -> dict | None:
    """Send a letter from the Outbox and file it in Sent. ``None`` when another part of Mail has it."""
    with _mailbox_rw() as conn:
        claimed = conn.execute(
            "UPDATE messages SET problem = ?, due_ms = ? WHERE seq = ? AND folder_id = 'Outbox' AND problem != ?",
            (SENDING, _now(), row["seq"], SENDING),
        ).rowcount
        if not claimed:
            return None
        account = _account_row_or_raise(conn, row["account_id"])
        files = _stored_attachments(conn, row)
    row, refused = {**row, "date_ms": _now()}, []
    try:
        if account["backend"] != "local":
            refused = transport.send_remote(_with_password(account), _mime(row, files))
    except transport.TryAgain:
        with _mailbox_rw() as conn:
            conn.execute(
                "UPDATE messages SET problem = '', attempts = attempts + 1, due_ms = ? WHERE seq = ?",
                (_now() + 1000 * min(1800, 60 * 2 ** row["attempts"]), row["seq"]),
            )
        raise
    except Exception as error:
        with _mailbox_rw() as conn:
            conn.execute("UPDATE messages SET problem = ? WHERE seq = ?", (str(error) or type(error).__name__, row["seq"]))
        raise
    with _mailbox_rw() as conn:
        _refile(conn, row, "Sent", date_iso=_iso(row["date_ms"]), date_ms=row["date_ms"])
        sent = _row(conn, row["account_id"], "Sent", row["rfc_message_id"])
        _deliver_local_copies(conn, sent)
    if transport.has_remote(account) and not transport.saves_sent_mail(account):
        try:
            with open_mailbox(account) as (mailbox, remotes):
                _upload_local(mailbox, remotes, account, "Sent")
        except (OSError, RuntimeError, ValueError):
            pass  # The next sync files it.
    return {**sent, "refused": refused}


def _refile(conn: sqlite3.Connection, row: dict, folder_id: str, **changes) -> None:
    """Put a stored message into another folder, ready for that folder."""
    key = (row["account_id"], row["folder_id"], row["rfc_message_id"])
    _forget(conn, row["account_id"], folder_id, row["rfc_message_id"])
    conn.execute("DELETE FROM copies WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?", key)
    conn.execute(
        "UPDATE attachments SET folder_id = ? WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
        (folder_id, *key),
    )
    changes = {
        "folder_id": folder_id, "remote_id": "", "announced": KNOWN, "due_ms": 0, "attempts": 0, "problem": "", **changes,
    }
    conn.execute(
        f"UPDATE messages SET {', '.join(f'{name} = ?' for name in changes)}"
        " WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
        (*changes.values(), *key),
    )


def _dispatch(account: dict, letter: dict, at: str | None) -> dict:
    """Send a letter now, or leave it in the Outbox until its time."""
    due_ms = _moment(at) if at else _now()
    row = _queue(account, letter, due_ms)
    result = {"account": account["id"], "sent": False, "rfc_message_id": row["rfc_message_id"]}
    if at:
        result["scheduled"] = _iso(due_ms)
    else:
        try:
            row = _send_queued(row) or row
            result["sent"] = row["folder_id"] == "Sent"
            if row.get("refused"):
                result["refused"] = row["refused"]
        except transport.TryAgain as error:
            # The background program tries again until the service answers.
            result.update(queued=True, sync_error=str(error))
        except Exception:
            with _mailbox_rw() as conn:
                _forget(conn, account["id"], "Outbox", row["rfc_message_id"])
            raise
    result["id"] = encode_message_id(row["account_id"], row["folder_id"], row["rfc_message_id"])
    result["object"] = _reference("mail-message", result["id"])
    return result


def send_due() -> None:
    """Send the letters whose time has come."""
    while True:
        with _mailbox_ro() as conn:
            row = conn.execute(
                "SELECT * FROM messages WHERE folder_id = 'Outbox' AND problem = '' AND due_ms <= ? ORDER BY due_ms LIMIT 1",
                (_now(),),
            ).fetchone()
        if row is None:
            return
        try:
            sent = _send_queued(dict(row))
            if sent:
                reference = encode_message_id(sent["account_id"], "Sent", sent["rfc_message_id"])
                _publish("message.sent", {"account": sent["account_id"], "object": _reference("mail-message", reference)}, reference)
                if sent["refused"]:
                    _notify(localized("Some people did not get your message"), ", ".join(sent["refused"]))
        except transport.TryAgain:
            pass
        except Exception as error:
            _notify(localized("Not sent: {subject}", subject=row["subject"]), str(error))


def remind() -> None:
    """Bring back the messages whose time has come."""
    with _mailbox_ro() as conn:
        rows = [
            (_account_row_or_raise(conn, row["account_id"]), dict(row))
            for row in conn.execute(
                "SELECT * FROM messages WHERE announced = ? AND due_ms <= ?", (REMIND, _now())
            ).fetchall()
        ]
    for account, row in rows:
        with _mailbox_rw() as conn:
            conn.execute("UPDATE messages SET announced = ? WHERE seq = ?", (KNOWN, row["seq"]))
        _mark(account, [row], unread=True)
        _notify(parseaddr(row["sender"])[0] or row["sender"], row["subject"])


def next_due() -> int | None:
    """When ``send_due`` or ``remind`` has work again."""
    with _mailbox_ro() as conn:
        return conn.execute(
            "SELECT min(due_ms) FROM messages WHERE (folder_id = 'Outbox' AND problem = '') OR announced = ?", (REMIND,)
        ).fetchone()[0]


def _notify(title: str, text: str, code: str = "") -> bool:
    # Yu OS before 20261227.03 has no Copy button.
    button = {"copy": code} if code and "copy" in inspect.signature(app.notify).parameters else {}
    try:
        app.notify(title, text, **button)
        return True
    except (OSError, RuntimeError, kernel.KernelDenied, kernel.KernelUnavailable):
        return False  # The owner may have turned notifications off.


def _upload_local(mailbox, remotes: dict[str, str], account: dict, folder_id: str) -> None:
    """Give the service the messages of a folder that only this computer has."""
    with _mailbox_ro() as conn:
        rows = [
            (dict(row), _stored_attachments(conn, row))
            for row in conn.execute(
                "SELECT * FROM messages WHERE account_id = ? AND folder_id = ? AND remote_id = ''",
                (account["id"], folder_id),
            )
        ]
    for row, files in rows:
        remote = _remote_folder(mailbox, remotes, account["id"], folder_id)
        remote_id = mailbox.find(remote, row["rfc_message_id"]) or mailbox.add(
            remote, _mime(row, files, draft=folder_id == "Drafts"), row["rfc_message_id"], draft=folder_id == "Drafts"
        )
        with _mailbox_rw() as conn:
            conn.execute("UPDATE messages SET remote_id = ? WHERE seq = ?", (remote_id, row["seq"]))


def cmd_send(args: list[str]) -> dict:
    parser = _outgoing_parser("send")
    parser.add_argument("--at")
    options = parser.parse_args(args)
    _check_outgoing(options)
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, options.account)
        letter = _outgoing(conn, account, options)
    return _dispatch(account, letter, options.at)


def _queued(account_id: str, reference: str) -> dict:
    _, row = _referenced(account_id, reference)
    if row["folder_id"] != "Outbox":
        raise ValueError(localized("this message is no longer in the Outbox"))
    return row


def cmd_outbox_cancel(args: list[str]) -> dict:
    parser = _account_parser("outbox_cancel")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    row = _queued(options.account, options.id)
    with _mailbox_rw() as conn:
        # Whoever changes ``problem`` first wins: this, or the background program that sends.
        if not conn.execute(
            "UPDATE messages SET problem = 'held' WHERE seq = ? AND folder_id = 'Outbox' AND (problem != ? OR due_ms < ?)",
            (row["seq"], SENDING, _now() - 120_000),
        ).rowcount:
            raise ValueError(localized("this message is already being sent"))
        _refile(conn, row, "Drafts")
        return _draft_result(conn, _row(conn, options.account, "Drafts", row["rfc_message_id"]))


def cmd_outbox_send(args: list[str]) -> dict:
    parser = _account_parser("outbox_send")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    row = _queued(options.account, options.id)
    if row["problem"] == SENDING and _now() - row["due_ms"] <= 120_000:
        raise ValueError(localized("this message is already being sent"))
    with _mailbox_rw() as conn:
        conn.execute("UPDATE messages SET problem = '', attempts = 0 WHERE seq = ?", (row["seq"],))
    sent = _send_queued({**row, "attempts": 0})
    if sent is None:
        raise ValueError(localized("this message is already being sent"))
    reference = encode_message_id(options.account, "Sent", sent["rfc_message_id"])
    return {
        "account": options.account, "sent": True, "id": reference, "object": _reference("mail-message", reference),
        **({"refused": sent["refused"]} if sent["refused"] else {}),
    }


def cmd_draft_save(args: list[str]) -> dict:
    parser = _outgoing_parser("draft_save")
    parser.add_argument("--id")
    parser.add_argument("--source-account", type=_account)
    parser.add_argument("--remove-attachments", type=json.loads, default=[])
    options = parser.parse_args(args)
    _check_outgoing(options, draft=True)
    if options.id:
        if not options.source_account or _message_account(options.id) != options.source_account:
            raise ValueError("draft replacement requires its explicit matching source-account")
    elif options.source_account:
        raise ValueError("source-account requires the stored draft id")

    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, options.account)
        letter = _outgoing(conn, account, options)
        earlier = None
        if options.id:
            key = decode_message_id(options.id)
            if key[1] != "Drafts":
                raise ValueError(localized("source draft not found in Drafts"))
            earlier = _row(conn, *key)
            if options.bcc is None:
                letter["bcc"] = earlier["bcc"]
            letter["attachments"] = [
                *(
                    item for item in _stored_attachments(conn, earlier)
                    if item["part_id"] not in options.remove_attachments
                ),
                *letter["attachments"],
            ]
    letter["attachments"] = _numbered(letter["attachments"])
    with _mailbox_rw() as conn:
        row = _insert_message_in_tx(
            conn, folder_id="Drafts", rfc_message_id=make_msgid(domain="yuos.local"), **letter
        )
        if earlier:
            _forget(conn, earlier["account_id"], "Drafts", earlier["rfc_message_id"])
        result = _draft_result(conn, row)
    try:
        if earlier:
            _discard_remote(earlier)
        if transport.has_remote(account) and account["backend"] != "himalaya":
            with open_mailbox(account) as (mailbox, remotes):
                _upload_local(mailbox, remotes, account, "Drafts")
    except (OSError, RuntimeError, ValueError) as error:
        result["sync_error"] = str(error)
    return result


def _discard_remote(row: dict) -> None:
    """Delete a message from its service."""
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, row["account_id"])
    if not transport.has_remote(account):
        return
    with open_mailbox(account) as (mailbox, remotes):
        ids = _remote_ids(mailbox, remotes, row)
        if ids:
            mailbox.delete(remotes[row["folder_id"]], ids)


def cmd_draft_send(args: list[str]) -> dict:
    parser = _account_parser("draft_send")
    parser.add_argument("--id", required=True)
    parser.add_argument("--sender-account", required=True, type=_account)
    parser.add_argument("--review", required=True)
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    parser.add_argument("--at")
    parser.add_argument("--request-id")
    options = parser.parse_args(args)
    if (
        len(options.review) != 71
        or not options.review.startswith("sha256:")
        or any(ch not in "0123456789abcdef" for ch in options.review[7:])
    ):
        raise ValueError("draft send requires its current SHA-256 review fingerprint")
    ref_account, folder_id, rfc_id = decode_message_id(options.id)
    if ref_account != options.account:
        raise ValueError("draft belongs to a different mailbox account")

    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        sender = _account_row_or_raise(conn, options.sender_account)
        try:
            draft = _row(conn, options.account, folder_id, rfc_id) if folder_id == "Drafts" else None
        except ValueError:
            draft = None
        if draft is None:
            return {"account": options.account, "error": localized("draft no longer exists"), "conflicted": True}
        if _draft_review_fingerprint(_format_message(conn, draft, full=True)) != options.review:
            return {"account": options.account, "error": localized("draft changed since review"), "conflicted": True}
        letter = {
            key: draft[key]
            for key in (
                "sender", "recipients", "cc", "bcc", "subject", "body", "html", "in_reply_to", "references_header", "security",
            )
        }
        if parseaddr(draft["sender"])[1].lower() not in dict(_identities(sender)):
            letter["sender"] = transport.sender_header(sender)
        letter["attachments"] = _stored_attachments(conn, draft)
    if not any(letter[key].strip() for key in ("recipients", "cc", "bcc")):
        raise ValueError(localized("mail recipient list cannot be empty"))
    result = {**_dispatch(sender, letter, options.at), "draft_id": options.id, "draft_removed": True}
    try:
        _discard_remote(draft)
    except (OSError, RuntimeError, ValueError) as error:
        result["sync_error"] = str(error)
    with _mailbox_rw() as conn:
        _forget(conn, options.account, folder_id, rfc_id)
    return result


def cmd_move(args: list[str]) -> dict:
    parser = _account_parser("move")
    parser.add_argument("--id", required=True)
    parser.add_argument("--folder", required=True)
    parser.add_argument("--mark-read", action="store_true")
    options = parser.parse_args(args)
    target = options.folder.strip()
    if not target or len(target) > 128:
        raise ValueError("folder must be a valid mailbox folder id")
    account, row = _referenced(options.account, options.id)
    if target == row["folder_id"]:
        return _mark(account, [row], unread=False)[0] if options.mark_read else _stored(row)
    return _move(account, [row], target, mark_read=options.mark_read)[0]


def _grouped(rows: list[dict]) -> dict[str, list[dict]]:
    groups: dict[str, list[dict]] = {}
    for row in rows:
        groups.setdefault(row["folder_id"], []).append(row)
    return groups


def _move(account: dict, rows: list[dict], target: str, *, mark_read: bool = False, opened=None) -> list[dict]:
    """Move messages on the service, then here. Returns them as they are now."""
    if any(row["folder_id"] == "Outbox" for row in rows):
        raise ValueError(localized("take the message back from the Outbox first"))
    with _mailbox_ro() as conn:
        if target in transport.LOCAL_FOLDERS or conn.execute(
            "SELECT 1 FROM folders WHERE account_id = ? AND id = ?", (account["id"], target)
        ).fetchone() is None:
            raise ValueError(localized("unknown folder: {folder}", folder=target))
    moving = [row for row in rows if row["folder_id"] != target]
    if moving and transport.has_remote(account):
        with _using(account, opened) as (mailbox, remotes):
            for folder, group in _grouped(moving).items():
                ids = [remote_id for row in group for remote_id in _remote_ids(mailbox, remotes, row)]
                if not ids:
                    continue
                if mark_read:
                    mailbox.mark(remotes[folder], ids, unread=False)
                mailbox.move(remotes[folder], ids, _remote_folder(mailbox, remotes, account["id"], target))
    with _mailbox_rw() as conn:
        for row in moving:
            _refile(conn, row, target, unread=0 if mark_read else row["unread"])
    return [_stored({**row, "folder_id": target}) for row in rows]


def _stored(row: dict) -> dict:
    with _mailbox_ro() as conn:
        return _format_message(conn, _row(conn, row["account_id"], row["folder_id"], row["rfc_message_id"]))


def _mark(
    account: dict, rows: list[dict], *, unread: bool | None = None, starred: bool | None = None, opened=None
) -> list[dict]:
    """Change the flags of messages here at once, then on their service."""
    changes = {name: value for name, value in (("unread", unread), ("starred", starred)) if value is not None}
    with _mailbox_rw() as conn:
        for name, value in changes.items():
            conn.executemany(
                f"UPDATE messages SET {name} = ? WHERE seq = ?", [(int(value), row["seq"]) for row in rows]
            )
    results = [_stored(row) for row in rows]
    changed = [row for row in rows if any(bool(row[name]) != value for name, value in changes.items())]
    if changed and transport.has_remote(account):
        try:
            with _using(account, opened) as (mailbox, remotes):
                for folder, group in _grouped(changed).items():
                    ids = [remote_id for row in group for remote_id in _remote_ids(mailbox, remotes, row)]
                    if ids:
                        mailbox.mark(remotes[folder], ids, **changes)
        except (OSError, RuntimeError, ValueError) as error:
            results[0]["sync_error"] = str(error)
    return results


def cmd_mark(args: list[str]) -> dict:
    parser = _account_parser("mark")
    parser.add_argument("--id", required=True)
    parser.add_argument("--state", required=True, choices=["read", "unread", "starred", "unstarred"])
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    return _mark(account, [row], **_STATES[options.state])[0]


_STATES = {
    "read": {"unread": False}, "unread": {"unread": True}, "starred": {"starred": True}, "unstarred": {"starred": False},
}


def _delete(account: dict, rows: list[dict]) -> None:
    if any(row["folder_id"] not in ("Drafts", "Junk", "Trash") for row in rows):
        raise ValueError(localized("move the message to Trash before deleting it for good"))
    if transport.has_remote(account):
        with open_mailbox(account) as (mailbox, remotes):
            for folder, group in _grouped(rows).items():
                ids = [remote_id for row in group for remote_id in _remote_ids(mailbox, remotes, row)]
                if ids:
                    mailbox.delete(remotes[folder], ids)
    with _mailbox_rw() as conn:
        for row in rows:
            _forget(conn, account["id"], row["folder_id"], row["rfc_message_id"])


def cmd_delete(args: list[str]) -> dict:
    parser = _account_parser("delete")
    parser.add_argument("--id", required=True)
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    _delete(account, [row])
    return {"account": options.account, "id": options.id, "deleted": True}


def _several(account_id: str, references: list[str]) -> tuple[dict, list[dict]]:
    """The account and the stored messages behind several references."""
    if not isinstance(references, list) or not 1 <= len(references) <= 500:
        raise ValueError("ids must be a JSON array of 1 to 500 message ids")
    found = [_referenced(account_id, reference) for reference in dict.fromkeys(references)]
    return found[0][0], [row for _, row in found]


def cmd_batch_delete(args: list[str]) -> dict:
    parser = _account_parser("batch_delete")
    parser.add_argument("--ids", required=True, type=json.loads)
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)
    _delete(*_several(options.account, options.ids))
    return {"account": options.account, "ids": options.ids, "deleted": True}


def cmd_batch(args: list[str]) -> dict:
    parser = _account_parser("batch")
    parser.add_argument("--ids", required=True, type=json.loads)
    parser.add_argument("--action", required=True, choices=[*_STATES, "move"])
    parser.add_argument("--folder")
    options = parser.parse_args(args)
    account, rows = _several(options.account, options.ids)
    if options.action == "move":
        changed = _move(account, rows, (options.folder or "").strip())
    else:
        changed = _mark(account, rows, **_STATES[options.action])
    problem = next((item["sync_error"] for item in changed if "sync_error" in item), None)
    return {
        "account": options.account, "ids": [item["id"] for item in changed],
        **({"sync_error": problem} if problem else {}),
    }


def cmd_snooze(args: list[str]) -> dict:
    parser = _account_parser("snooze")
    parser.add_argument("--ids", required=True, type=json.loads)
    parser.add_argument("--until")
    options = parser.parse_args(args)
    _, rows = _several(options.account, options.ids)
    if any(row["folder_id"] != "INBOX" for row in rows):
        raise ValueError(localized("only messages in the inbox can come back later"))
    due_ms = _moment(options.until) if options.until else 0
    if options.until and due_ms <= _now():
        raise ValueError(localized("choose a time in the future"))
    with _mailbox_rw() as conn:
        conn.executemany(
            "UPDATE messages SET due_ms = ?, announced = ? WHERE seq = ?",
            [(due_ms, REMIND if due_ms else KNOWN, row["seq"]) for row in rows],
        )
    return {"account": options.account, "ids": options.ids, "until": _iso(due_ms) if due_ms else None}


def cmd_unsubscribe(args: list[str]) -> dict:
    parser = _account_parser("unsubscribe")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    link = row["unsubscribe"]
    if not link:
        raise ValueError(localized("this message offers no way to unsubscribe"))
    if link.startswith("https:"):
        return {"account": options.account, "unsubscribed": False, "page": link}
    transport.unsubscribe(_with_password(account), link)
    with _mailbox_rw() as conn:
        conn.execute("UPDATE messages SET unsubscribe = '' WHERE account_id = ? AND unsubscribe = ?", (options.account, link))
    return {"account": options.account, "unsubscribed": True}


# Rules for arriving mail


def _public_rule(row: sqlite3.Row | dict) -> dict:
    return {
        **{key: row[key] for key in ("id", "sender", "recipient", "subject", "folder")},
        "mark_read": bool(row["mark_read"]), "star": bool(row["star"]), "every_account": row["account_id"] == "*",
    }


def _rules(conn: sqlite3.Connection, account_id: str) -> list[dict]:
    return [
        dict(row) for row in conn.execute("SELECT * FROM rules WHERE account_id IN (?, '*') ORDER BY id", (account_id,))
    ]


def _applies(rule: dict, row: dict) -> bool:
    found = {"sender": row["sender"], "recipient": f"{row['recipients']} {row['cc']}", "subject": row["subject"]}
    return all(rule[field].casefold() in text.casefold() for field, text in found.items())


def _apply_rules(account: dict, rules: list[dict], rows: list[dict], opened=None) -> int:
    """Run rules over inbox messages and return how many they changed."""
    changed = set()
    for rule in rules:
        # The first rule that moves a message decides where it goes.
        hits = [row for row in rows if row["folder_id"] == "INBOX" and _applies(rule, row)]
        if not hits:
            continue
        changed |= {row["seq"] for row in hits}
        if rule["mark_read"] or rule["star"]:
            _mark(
                account, hits, unread=False if rule["mark_read"] else None, starred=True if rule["star"] else None, opened=opened,
            )
        for row in hits:
            row["unread"] = 0 if rule["mark_read"] else row["unread"]
        if rule["folder"]:
            _move(account, hits, rule["folder"], opened=opened)
            for row in hits:
                row["folder_id"] = rule["folder"]
        elif rule["mark_read"]:
            with _mailbox_rw() as conn:
                conn.executemany("UPDATE messages SET announced = ? WHERE seq = ?", [(KNOWN, row["seq"]) for row in hits])
    return len(changed)


def _add_rule(account: dict, **rule) -> dict:
    """Store a rule and run it over the inbox."""
    with _mailbox_rw() as conn:
        cursor = conn.execute(
            f"INSERT INTO rules ({', '.join(rule)}) VALUES ({', '.join('?' for _ in rule)})", tuple(rule.values())
        )
        stored = dict(conn.execute("SELECT * FROM rules WHERE id = ?", (cursor.lastrowid,)).fetchone())
        rows = [
            dict(row) for row in conn.execute(
                "SELECT * FROM messages WHERE account_id = ? AND folder_id = 'INBOX'", (account["id"],)
            )
        ]
    return {"account": account["id"], "rule": _public_rule(stored), "changed": _apply_rules(account, [stored], rows)}


def cmd_rules(args: list[str]) -> dict:
    options = _account_parser("rules").parse_args(args)
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        return {"account": options.account, "rules": [_public_rule(rule) for rule in _rules(conn, options.account)]}


def cmd_rule_add(args: list[str]) -> dict:
    parser = _account_parser("rule_add")
    for field in ("sender", "recipient", "subject", "folder"):
        parser.add_argument(f"--{field}", default="")
    parser.add_argument("--mark-read", action="store_true")
    parser.add_argument("--star", action="store_true")
    options = parser.parse_args(args)
    texts = {field: getattr(options, field).strip()[:512] for field in ("sender", "recipient", "subject", "folder")}
    if not (texts["sender"] or texts["recipient"] or texts["subject"]):
        raise ValueError(localized("say which messages the rule is for"))
    if not (texts["folder"] or options.mark_read or options.star):
        raise ValueError(localized("say what the rule does"))
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, options.account)
        if texts["folder"] and (texts["folder"] in ("INBOX", "Drafts", "Sent", *transport.LOCAL_FOLDERS) or conn.execute(
            "SELECT 1 FROM folders WHERE account_id = ? AND id = ?", (options.account, texts["folder"])
        ).fetchone() is None):
            raise ValueError(localized("unknown folder: {folder}", folder=texts["folder"]))
    return _add_rule(
        account, account_id=options.account, **texts, mark_read=int(options.mark_read), star=int(options.star),
    )


def cmd_rule_remove(args: list[str]) -> dict:
    parser = _account_parser("rule_remove")
    parser.add_argument("--rule", required=True, type=int)
    options = parser.parse_args(args)
    with _mailbox_rw() as conn:
        conn.execute("DELETE FROM rules WHERE id = ? AND account_id IN (?, '*')", (options.rule, options.account))
        return {"account": options.account, "rules": [_public_rule(rule) for rule in _rules(conn, options.account)]}


def cmd_block(args: list[str]) -> dict:
    parser = _account_parser("block")
    parser.add_argument("--id", required=True)
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    address = _sender_address(row["sender"])
    if not address or address in dict(_identities(account)):
        raise ValueError(localized("this sender cannot be blocked"))
    return _add_rule(
        account, account_id="*", sender=address, recipient="", subject="", folder="Junk", mark_read=0, star=0,
    )


# Folders


def _change_folders(account_id: str, change) -> dict:
    """Change folders on the service, then take over its list."""
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, account_id)
    if transport.has_remote(account):
        with open_mailbox(account) as (mailbox, _):
            change(mailbox, {folder["id"]: folder["remote"] for folder in mailbox.folders()})
            _save_folders(account_id, mailbox.folders())
    else:
        change(None, {})
    return cmd_folders([f"--account={account_id}"])


def _folder_name(value: str) -> str:
    name = value.strip()
    if not 1 <= len(name) <= 100 or re.search(r'[\x00-\x1f\x7f"\\*%/]', name) or name in transport.LOCAL_FOLDERS:
        raise ValueError(localized("choose another folder name"))
    return name


def _own_folder(remotes: dict[str, str], folder_id: str) -> str:
    """The service's name of a folder the owner made."""
    if folder_id in {item[0] for item in STANDARD_FOLDERS}:
        raise ValueError(localized("this folder belongs to the mail service"))
    if folder_id not in remotes:
        raise ValueError(localized("unknown folder: {folder}", folder=folder_id))
    return remotes[folder_id]


def cmd_folder_create(args: list[str]) -> dict:
    parser = _account_parser("folder_create")
    parser.add_argument("--name", required=True)
    options = parser.parse_args(args)
    name = _folder_name(options.name)

    def change(mailbox, remotes):
        if mailbox:
            mailbox.create(name)
        else:
            _save_local_folder(options.account, name)
    return _change_folders(options.account, change)


def _save_local_folder(account_id: str, name: str) -> None:
    with _mailbox_rw() as conn:
        conn.execute(
            "INSERT OR IGNORE INTO folders (account_id, id, name, special_use, sort_order) VALUES (?, ?, ?, '[]', 100)",
            (account_id, name, name),
        )


def cmd_folder_rename(args: list[str]) -> dict:
    parser = _account_parser("folder_rename")
    parser.add_argument("--folder", required=True)
    parser.add_argument("--name", required=True)
    options = parser.parse_args(args)
    name = _folder_name(options.name)
    # A folder keeps its place inside another folder.
    renamed = re.sub(r"[^/.]*$", "", options.folder) + name

    def change(mailbox, remotes):
        if mailbox:
            mailbox.rename(_own_folder(remotes, options.folder), name)
        else:
            _own_folder({options.folder: ""}, options.folder)
            _save_local_folder(options.account, renamed)
        with _mailbox_rw() as conn:
            for table in ("messages", "attachments", "copies"):
                conn.execute(
                    f"UPDATE {table} SET folder_id = ? WHERE account_id = ? AND folder_id = ?",
                    (renamed, options.account, options.folder),
                )
            conn.execute(
                "UPDATE rules SET folder = ? WHERE account_id = ? AND folder = ?", (renamed, options.account, options.folder)
            )
            conn.execute("DELETE FROM folders WHERE account_id = ? AND id = ?", (options.account, options.folder))
    return _change_folders(options.account, change)


def cmd_folder_remove(args: list[str]) -> dict:
    parser = _account_parser("folder_remove")
    parser.add_argument("--folder", required=True)
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)

    def change(mailbox, remotes):
        if mailbox:
            mailbox.remove_folder(_own_folder(remotes, options.folder))
        else:
            _own_folder({options.folder: ""}, options.folder)
        with _mailbox_rw() as conn:
            for table, column in _FOLDER_TABLES:
                conn.execute(f"DELETE FROM {table} WHERE account_id = ? AND {column} = ?", (options.account, options.folder))
            conn.execute("DELETE FROM rules WHERE account_id = ? AND folder = ?", (options.account, options.folder))
    return _change_folders(options.account, change)


def cmd_folder_empty(args: list[str]) -> dict:
    parser = _account_parser("folder_empty")
    parser.add_argument("--folder", required=True, choices=["Trash", "Junk"])
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)

    def change(mailbox, remotes):
        if mailbox and options.folder in remotes:
            mailbox.empty(remotes[options.folder])
        with _mailbox_rw() as conn:
            for table, column in _FOLDER_TABLES[:3]:
                conn.execute(f"DELETE FROM {table} WHERE account_id = ? AND {column} = ?", (options.account, options.folder))
    return _change_folders(options.account, change)


_FOLDER_TABLES = (("messages", "folder_id"), ("attachments", "folder_id"), ("copies", "folder_id"), ("folders", "id"))


# PGP keys


def _public_keys(found: list[dict]) -> list[dict]:
    return [
        {
            "fingerprint": key["fingerprint"], "user": key["users"][0] if key["users"] else "",
            "addresses": key["addresses"], "own": key["secret"], "usable": key["usable"],
        }
        for key in found
    ]


def cmd_pgp_keys(args: list[str]) -> dict:
    _parser("pgp_keys").parse_args(args)
    return {"keys": _public_keys(pgp.keys())}


def cmd_pgp_create(args: list[str]) -> dict:
    options = _account_parser("pgp_create").parse_args(args)
    with _mailbox_ro() as conn:
        account = _account_row_or_raise(conn, options.account)
    pgp.create(account["name"], account["email"].lower())
    return {"keys": _public_keys(pgp.keys())}


def cmd_pgp_import(args: list[str]) -> dict:
    parser = _parser("pgp_import")
    parser.add_argument("--path")
    parser.add_argument("--id")
    parser.add_argument("--attachment")
    parser.add_argument("--password", default="")
    options = parser.parse_args(args)
    if options.path:
        with open(options.path, "rb") as source:
            content = source.read(1024 * 1024)
    elif options.id and options.attachment:
        with _mailbox_ro() as conn:
            files = _stored_attachments(conn, _row(conn, *decode_message_id(options.id)))
        content = next((item["content"] for item in files if item["part_id"] == options.attachment), b"")
    else:
        raise ValueError("name a file, or a message and its attachment")
    added = pgp.add(content, options.password)
    if any(key["secret"] for key in added):
        _unlock()
    return {"added": _public_keys(added), "keys": _public_keys(pgp.keys())}


def _unlock() -> None:
    """Open the stored messages that a new key fits."""
    with _mailbox_ro() as conn:
        rows = [
            (dict(row), _stored_attachments(conn, row))
            for row in conn.execute("SELECT * FROM messages WHERE security = 'locked'").fetchall()
        ]
    for row, files in rows:
        locked = next((item["content"] for item in files if b"BEGIN PGP MESSAGE" in item["content"][:200]), None)
        plain, seals = pgp.decrypt(locked or row["body"].encode("utf-8"), _sender_address(row["sender"]))
        if plain is None:
            continue
        if locked:
            found = transport.parse_content(transport.read_message(plain), plain, _sender_address(row["sender"]))
        else:
            found = {"body": plain.decode("utf-8", "replace").strip(), "html": "", "attachments": files, "security": ""}
        columns = {
            key: row[key] for key in (
                "account_id", "folder_id", "rfc_message_id", "sender", "recipients", "subject", "cc", "bcc", "unread", "starred",
                "announced", "in_reply_to", "references_header", "remote_id", "date_iso", "date_ms", "reply_to", "unsubscribe", "due_ms",
            )
        }
        found["security"] = " ".join(sorted({"encrypted", *seals, *found["security"].split()}))
        with _mailbox_rw() as conn:
            _insert_message_in_tx(conn, **columns, **found)


def cmd_pgp_export(args: list[str]) -> dict:
    parser = _parser("pgp_export")
    parser.add_argument("--fingerprint", required=True)
    parser.add_argument("--output", required=True)
    options = parser.parse_args(args)
    if not re.fullmatch(r"[0-9A-F]{40,64}", options.fingerprint):
        raise ValueError("fingerprint must come from pgp_keys")
    try:
        atomic_create_bytes(safe_realpath(options.output), pgp.export(options.fingerprint), mode=0o644)
    except FileExistsError as error:
        raise ValueError(localized("a file already exists at {path}", path=options.output)) from error
    return {"path": options.output, "object": _reference("attachment-file", options.output)}


def cmd_pgp_remove(args: list[str]) -> dict:
    parser = _parser("pgp_remove")
    parser.add_argument("--fingerprint", required=True)
    parser.add_argument("--confirm", nargs="?", const=True, required=True, choices=[True])
    options = parser.parse_args(args)
    if not re.fullmatch(r"[0-9A-F]{40,64}", options.fingerprint):
        raise ValueError("fingerprint must come from pgp_keys")
    pgp.remove(options.fingerprint)
    return {"keys": _public_keys(pgp.keys())}


def cmd_upload(args: list[str]) -> dict:
    """Receive a file in pieces from a page that cannot name files of this computer."""
    parser = _parser("upload")
    parser.add_argument("--name", required=True)
    parser.add_argument("--data", required=True, type=json.loads)
    parser.add_argument("--path")
    options = parser.parse_args(args)
    root = Path(_private_directory("uploads"))
    for earlier in root.iterdir():
        if time.time() - earlier.stat().st_mtime > 86400:
            shutil.rmtree(earlier, ignore_errors=True)
    if options.path:
        path = Path(options.path)
        if path.parent.parent != root or ".." in path.parts or not path.is_file():
            raise ValueError("path must come from an earlier upload")
    else:
        name = os.path.basename(options.name).strip(". ")[:150] or "file"
        path = root / str(uuid.uuid4()) / name
        path.parent.mkdir(mode=0o700)
    content = b"".join(base64.b64decode(piece, validate=True) for piece in options.data)
    size = (path.stat().st_size if path.exists() else 0) + len(content)
    if size > MAX_OUTGOING_BYTES:
        raise ValueError(localized("attachments can have at most 25 MB together"))
    with open(path, "ab") as target:
        target.write(content)
    return {"path": str(path), "size": size}


def cmd_invite_reply(args: list[str]) -> dict:
    parser = _account_parser("invite_reply")
    parser.add_argument("--id", required=True)
    parser.add_argument("--response", required=True, choices=list(invite.RESPONSES))
    parser.add_argument("--request-id")
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    with _mailbox_ro() as conn:
        ics = _calendar_part(conn, row)
        invitation = _invitation(conn, row)
    if not invitation or invitation["method"] != "REQUEST" or not invitation["organizer"]:
        raise ValueError(localized("this message has no invitation to answer"))
    subject = {
        "accept": localized("Accepted: {title}", title=invitation["title"]),
        "tentative": localized("Tentative: {title}", title=invitation["title"]),
        "decline": localized("Declined: {title}", title=invitation["title"]),
    }[options.response]
    _, message = transport.build_rfc822_message(
        sender=transport.sender_header(account),
        to=invitation["organizer"],
        subject=subject,
        body=subject,
        calendar_reply=invite.answer(ics, account["email"], options.response),
        in_reply_to=row["rfc_message_id"],
    )
    transport.send_remote(_with_password(account), transport.to_wire(message))
    with _mailbox_rw() as conn:
        conn.execute(
            "INSERT OR REPLACE INTO invite_answers VALUES (?, ?, ?)",
            (options.account, invitation["uid"], options.response),
        )
    return {
        "account": options.account,
        "id": options.id,
        "sent": True,
        "invitation": {**invitation, "response": options.response},
    }


def cmd_invite_respond(args: list[str]) -> dict:
    parser = _account_parser("invite_respond")
    parser.add_argument("--id", required=True)
    parser.add_argument("--response", choices=["accept", "tentative", "decline"])
    parser.add_argument("--approval-id")
    options = parser.parse_args(args)
    account, row = _referenced(options.account, options.id)
    with _mailbox_ro() as conn:
        ics = _calendar_part(conn, row)
    if ics is None:
        raise ValueError("message has no calendar invitation")
    return calendar.apply_invitation(
        ics,
        source_mailbox=account["email"],
        organizer=getaddresses([row["sender"]])[0][1],
        response=options.response,
        approval_id=options.approval_id,
    )


def cmd_attachment_file(args: list[str]) -> dict:
    parser = _parser("attachment_file")
    parser.add_argument("--path", required=True)
    options = parser.parse_args(args)
    path = safe_realpath(options.path)
    if not os.path.isabs(options.path) or path != options.path:
        raise ValueError("attachment file path must be absolute and canonical")
    metadata = os.stat(path, follow_symlinks=False)
    if not stat.S_ISREG(metadata.st_mode):
        raise ValueError("attachment path is not a regular file")
    return {
        "path": path,
        "size": metadata.st_size,
        "modified_ns": metadata.st_mtime_ns,
        "object": _reference("attachment-file", path),
    }


def cmd_attachment_download(args: list[str]) -> dict:
    parser = _account_parser("attachment_download")
    parser.add_argument("--id", required=True)
    parser.add_argument("--attachment", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--max-bytes", type=int, default=MAX_ATTACHMENT_BYTES)
    options = parser.parse_args(args)
    ref_account, folder_id, rfc_id = decode_message_id(options.id)
    if ref_account != options.account:
        raise ValueError("attachment message belongs to a different account")
    if not options.attachment.split(".") or any(
        not part or not part.isascii() or not part.isdigit()
        for part in options.attachment.split(".")
    ):
        raise ValueError("attachment must be its native MIME part identifier")
    if not 1 <= options.max_bytes <= MAX_ATTACHMENT_BYTES:
        raise ValueError(localized("max-bytes must be between 1 and 67108864"))
    path = safe_realpath(options.output)
    if not os.path.isabs(options.output) or path != options.output:
        raise ValueError(localized("attachment output must be absolute and canonical"))
    parent = os.path.dirname(path)
    if not parent or not os.path.isdir(parent):
        raise ValueError(localized("attachment output parent directory must exist"))
    with _mailbox_ro() as conn:
        _account_row_or_raise(conn, options.account)
        att_row = conn.execute(
            """
            SELECT content, size, sha256
            FROM attachments
            WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ? AND part_id = ?
            """,
            (options.account, folder_id, rfc_id, options.attachment),
        ).fetchone()
        if att_row is None:
            raise ValueError(localized("attachment part not found on message"))
        content = bytes(att_row["content"])
        if len(content) > options.max_bytes:
            raise ValueError(localized("attachment exceeds max-bytes"))
        sha256_hex = att_row["sha256"]
    try:
        atomic_create_bytes(path, content, mode=0o600)
    except FileExistsError as error:
        raise ValueError(localized("a file already exists at {path}", path=path)) from error
    except OSError as error:
        raise ValueError(localized("could not save the attachment: {error}", error=error)) from error
    return {
        "account": options.account,
        "id": options.id,
        "path": path,
        "bytes": len(content),
        "sha256": f"sha256:{sha256_hex}",
        "object": _reference("attachment-file", path),
        "source_message": _reference("mail-message", options.id),
    }


def _known(conn: sqlite3.Connection, account_id: str, folder_id: str) -> dict[str, dict]:
    """Stored messages of a folder by the service's ids."""
    key = (account_id, folder_id)
    known = {
        row["remote_id"]: dict(row)
        for row in conn.execute(
            "SELECT remote_id, rfc_message_id, unread, starred FROM messages"
            " WHERE account_id = ? AND folder_id = ? AND remote_id != ''",
            key,
        )
    }
    for row in conn.execute("SELECT remote_id FROM copies WHERE account_id = ? AND folder_id = ?", key):
        known.setdefault(row["remote_id"], {})
    return known


def _store_fetched(
    mailbox, account: dict, folder_id: str, remote: str, ids: list[str], listing, *, announce: set[str]
) -> None:
    """Download messages and keep them. Every ten become visible at once."""
    def keep(batch: list[dict]) -> None:
        with _mailbox_rw() as conn:
            for incoming in batch:
                remote_id = incoming.pop("remote_id")
                rfc_id = incoming["rfc_message_id"]
                key = (account["id"], folder_id, rfc_id)
                flags = {"unread": remote_id in listing.unread, "starred": remote_id in listing.starred}
                stored = conn.execute(
                    "SELECT remote_id FROM messages WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?",
                    key,
                ).fetchone()
                if stored and stored["remote_id"]:
                    conn.execute("INSERT OR REPLACE INTO copies VALUES (?, ?, ?, ?)", (*key[:2], remote_id, rfc_id))
                    continue
                if stored:
                    conn.execute(
                        """
                        UPDATE messages SET remote_id = ?, unread = ?, starred = ?, date_iso = ?, date_ms = ?
                        WHERE account_id = ? AND folder_id = ? AND rfc_message_id = ?
                        """,
                        (remote_id, *map(int, flags.values()), incoming["date_iso"], incoming["date_ms"], *key),
                    )
                    continue
                if folder_id == "Sent" and account["backend"] == "outlook":
                    # Outlook gives a sent message a new id; its copy replaces Mail's own.
                    for own in conn.execute(
                        """
                        SELECT rfc_message_id FROM messages WHERE account_id = ? AND folder_id = 'Sent'
                          AND remote_id = '' AND subject = ? AND abs(date_ms - ?) < 600000
                        """,
                        (account["id"], incoming["subject"], incoming["date_ms"]),
                    ).fetchall():
                        _forget(conn, account["id"], "Sent", own["rfc_message_id"])
                _insert_message_in_tx(
                    conn,
                    account_id=account["id"],
                    folder_id=folder_id,
                    remote_id=remote_id,
                    references_header=incoming.pop("references"),
                    announced=not (flags["unread"] and remote_id in announce),
                    **flags,
                    **incoming,
                )

    batch: list[dict] = []
    for incoming in mailbox.fetch(remote, ids):
        batch.append(incoming)
        if len(batch) == 10:
            keep(batch)
            batch = []
    if batch:
        keep(batch)


def _sync_folder(mailbox, account: dict, folder_id: str, remote: str, *, older: bool = False) -> None:
    key = (account["id"], folder_id)
    listing = mailbox.listing(remote)
    with _mailbox_rw() as conn:
        state = conn.execute(
            "SELECT depth, validity FROM folders WHERE account_id = ? AND id = ?", key
        ).fetchone()
        if state["validity"] not in ("", listing.validity):
            # The server renumbered the folder, so its earlier ids mean nothing.
            conn.execute("UPDATE messages SET remote_id = '' WHERE account_id = ? AND folder_id = ?", key)
            conn.execute("DELETE FROM copies WHERE account_id = ? AND folder_id = ?", key)
        depth = state["depth"] + (FOLDER_PAGE if older else 0)
        conn.execute(
            "UPDATE folders SET depth = ?, validity = ? WHERE account_id = ? AND id = ?",
            (depth, listing.validity, *key),
        )
        known = _known(conn, *key)

    listed = set(listing.ids)
    gone = [item for item in known if item not in listed]
    if not listing.complete:
        gone = [item for item in gone[:FOLDER_PAGE] if not mailbox.has(remote, item)]
    with _mailbox_rw() as conn:
        for remote_id, row in known.items():
            flags = (int(remote_id in listing.unread), int(remote_id in listing.starred))
            if remote_id in listed and row and flags != (row["unread"], row["starred"]):
                conn.execute(
                    "UPDATE messages SET unread = ?, starred = ? WHERE account_id = ? AND folder_id = ? AND remote_id = ?",
                    (*flags, *key, remote_id),
                )
        for remote_id in gone:
            if known[remote_id]:
                _forget(conn, *key, known[remote_id]["rfc_message_id"])
            conn.execute("DELETE FROM copies WHERE account_id = ? AND folder_id = ? AND remote_id = ?", (*key, remote_id))

    # Everything above the newest known message is new, however much arrived.
    synced = state["validity"] == listing.validity
    fresh = next((index for index, item in enumerate(listing.ids) if item in known), 500) if synced else 0
    missing = [item for item in listing.ids[:max(depth, min(fresh, 500))] if item not in known]
    announce = set(listing.ids[:fresh]) if folder_id == "INBOX" else set()
    _store_fetched(mailbox, account, folder_id, remote, missing, listing, announce=announce)


def _save_folders(account_id: str, folders: list[dict]) -> None:
    order = {folder_id: position for folder_id, _, _, position in STANDARD_FOLDERS}
    with _mailbox_rw() as conn:
        for folder in folders:
            conn.execute(
                """
                INSERT INTO folders (account_id, id, name, special_use, sort_order, remote)
                VALUES (?, ?, ?, ?, ?, ?)
                ON CONFLICT(account_id, id) DO UPDATE SET
                    name = excluded.name, special_use = excluded.special_use,
                    sort_order = excluded.sort_order, remote = excluded.remote
                """,
                (
                    account_id, folder["id"], folder["name"], json.dumps(folder["special_use"]),
                    order.get(folder["id"], 100), folder["remote"],
                ),
            )
        kept = {folder["id"] for folder in folders}
        for row in conn.execute("SELECT id, remote FROM folders WHERE account_id = ?", (account_id,)).fetchall():
            key = (account_id, row["id"])
            if row["id"] in kept:
                continue
            if row["id"] not in order:
                for table, column in _FOLDER_TABLES:
                    conn.execute(f"DELETE FROM {table} WHERE account_id = ? AND {column} = ?", key)
            elif row["remote"]:
                # Its messages went with it. The next one put here creates the folder again.
                for item in conn.execute(
                    "SELECT rfc_message_id FROM messages WHERE account_id = ? AND folder_id = ? AND remote_id != ''", key
                ).fetchall():
                    _forget(conn, *key, item["rfc_message_id"])
                conn.execute("DELETE FROM copies WHERE account_id = ? AND folder_id = ?", key)
                conn.execute("UPDATE folders SET remote = '', validity = '' WHERE account_id = ? AND id = ?", key)


def _announce(account_id: str) -> tuple[int, str | None]:
    """Tell the system and the owner about mail that arrived since the last sync."""
    with _mailbox_rw() as conn:
        arrived = [
            _format_message(conn, row)
            for row in conn.execute(
                "SELECT * FROM messages WHERE account_id = ? AND announced = 0 ORDER BY date_ms", (account_id,)
            ).fetchall()
        ]
        conn.execute("UPDATE messages SET announced = 1 WHERE account_id = ? AND announced = 0", (account_id,))
    published, problem = 0, None
    for message in arrived:
        key = hashlib.sha256(
            json.dumps([account_id, message["sequence"], message["id"]]).encode("utf-8")
        ).hexdigest()
        try:
            events.publish(
                "message.received",
                f"message-{key}",
                payload={"provider": "yuos-mail", "account": account_id, "object": message["object"]},
            )
            published += 1
        except (OSError, RuntimeError, ValueError, kernel.KernelDenied, kernel.KernelUnavailable) as error:
            problem = str(error)
    def sender(message: dict) -> str:
        return next((name or address for name, address in getaddresses([message["from"]])), "") or localized("New message")

    notes = [
        (localized("Code {code}", code=message["code"]), sender(message), message["code"])
        for message in arrived if message["code"]
    ]
    arrived = [message for message in arrived if not message["code"]]
    if len(arrived) > 3:
        notes.append((localized("{count} new messages", count=len(arrived)), arrived[-1]["subject"]))
    else:
        notes += [(sender(message), f"{message['subject']}\n{message['snippet'][:120]}".strip()) for message in arrived]
    for note in notes:
        if not _notify(*note):
            break
    return published, problem


def cmd_sync(args: list[str]) -> dict:
    parser = _account_parser("sync")
    parser.add_argument("--folder")
    parser.add_argument("--older", action="store_true")
    parser.add_argument("--reset", action="store_true")
    options = parser.parse_args(args)
    if options.older and not options.folder:
        raise ValueError("older messages need a folder")
    name = hashlib.sha256(options.account.encode("utf-8")).hexdigest()
    lock_fd = _lock(os.path.join(_private_directory("mail-sync"), f"{name}.lock"))
    try:
        with _mailbox_ro() as conn:
            account = _account_row_or_raise(conn, options.account)
            first = transport.has_remote(account) and conn.execute(
                "SELECT 1 FROM folders WHERE account_id = ? AND id = 'INBOX' AND validity != ''", (options.account,)
            ).fetchone() is None
        if transport.has_remote(account):
            try:
                with open_mailbox(account) as (mailbox, remotes):
                    if options.folder:
                        chosen = {options.folder: remotes[options.folder]} if options.folder in remotes else {}
                    else:
                        folders = mailbox.folders()
                        _save_folders(options.account, folders)
                        remotes = chosen = {folder["id"]: folder["remote"] for folder in folders}
                        if account["backend"] != "himalaya":
                            _upload_local(mailbox, remotes, account, "Drafts")
                        if not transport.saves_sent_mail(account):
                            _upload_local(mailbox, remotes, account, "Sent")
                    for folder_id in sorted(chosen, key=lambda item: item != "INBOX"):
                        _sync_folder(mailbox, account, folder_id, chosen[folder_id], older=options.older)
                    with _mailbox_ro() as conn:
                        rules = _rules(conn, options.account)
                        arrived = conn.execute(
                            "SELECT * FROM messages WHERE account_id = ? AND folder_id = 'INBOX' AND announced = 0", (options.account,)
                        ).fetchall()
                    _apply_rules(account, rules, [dict(row) for row in arrived], opened=(mailbox, remotes))
            except Exception as error:
                _note_sync(options.account, str(error))
                raise
            _note_sync(options.account, "")
        if options.reset:
            with _mailbox_rw() as conn:
                conn.execute("UPDATE messages SET announced = 1 WHERE account_id = ? AND announced = 0", (options.account,))
        published, problem = _announce(options.account)
        return {
            "provider": "yuos-mail",
            "account": options.account,
            "initialised": first or options.reset,
            "events_emitted": published,
            "more": False,
            **({"event_error": problem} if problem else {}),
        }
    finally:
        os.close(lock_fd)


def _note_sync(account_id: str, error: str) -> None:
    with _mailbox_ro() as conn:
        if _account_row_or_raise(conn, account_id)["sync_error"] == error:
            return
    with _mailbox_rw() as conn:
        conn.execute("UPDATE accounts SET sync_error = ? WHERE id = ?", (error, account_id))
        if not error:
            # The service answers again, so letters that waited for it go out now.
            conn.execute(
                "UPDATE messages SET due_ms = ? WHERE account_id = ? AND folder_id = 'Outbox' AND problem = '' AND attempts > 0",
                (_now(), account_id),
            )


OPERATIONS = (
    "accounts", "account_update", "account_remove", "folders", "folder_create", "folder_rename", "folder_remove",
    "folder_empty", "list", "search", "read", "native_message", "native_draft", "send", "outbox_cancel", "outbox_send",
    "draft_save", "draft_send", "move", "mark", "delete", "batch", "batch_delete", "snooze", "unsubscribe", "block", "rules", "rule_add",
    "rule_remove", "pgp_keys", "pgp_create", "pgp_import", "pgp_export", "pgp_remove", "invite_reply", "invite_respond",
    "attachment_download", "attachment_file", "upload", "message_images", "sync", "draft",
)

_DRAFT_SYSTEMS = {
    "formal": (
        "Draft a polite, professional email reply based on the user's context. "
        "Use a courteous tone, complete sentences, and a clear sign-off. "
        "Return only the email body — no preamble, no subject line."
    ),
    "casual": (
        "Draft a friendly, conversational email reply based on the user's context. "
        "Keep it warm and approachable but still clear. "
        "Return only the email body — no preamble, no subject line."
    ),
    "short": (
        "Draft a very short, to-the-point email reply based on the user's context. "
        "Aim for 2-3 sentences maximum. "
        "Return only the email body — no preamble, no subject line."
    ),
}


def cmd_draft(args: list[str]) -> dict:
    parser = _parser("draft")
    parser.add_argument("--context", required=True)
    parser.add_argument("--style", default="formal", choices=["formal", "casual", "short"])
    options = parser.parse_args(args)
    if not options.context.strip():
        raise ValueError("context must be nonempty")
    try:
        response = ai.chat(
            prompt=options.context,
            origin="trusted",
            system=_DRAFT_SYSTEMS[options.style],
            max_units=3000,
        )
    except ai.AiBudgetExceeded as error:
        return {"error": localized("Monthly AI budget exceeded"), "detail": error.payload}
    except ai.AiSafetyViolation as error:
        return {"error": localized("safety violation"), "detail": error.payload}
    except ai.AiDenied as error:
        return {"error": localized("AI call denied"), "detail": error.payload}
    except ai.AiUnavailable as error:
        return {"error": localized("AI unavailable: {error}", error=error)}
    except ai.AiError as error:
        return {"error": str(error)}
    return {
        "draft": response.text,
        "style": options.style,
        "model": response.model,
        "provider": response.provider,
        "usage": {
            "input_tokens": response.usage.input_tokens,
            "output_tokens": response.usage.output_tokens,
            "units": response.usage.units,
        },
        "budget": {
            "period": response.budget.period,
            "units_used": response.budget.units_used,
            "units_cap": response.budget.units_cap,
        },
        "review": {
            "safety": response.review.safety,
            "prompt_redacted": response.review.prompt_redacted,
        },
    }


def _request_guard(command: str, args: list[str], handler) -> dict:
    request_id = None
    filtered: list[str] = []
    index = 0
    while index < len(args):
        token = args[index]
        if token == "--request-id" or token.startswith("--request-id="):
            if request_id is not None:
                raise ValueError("request-id must occur only once")
            if token == "--request-id":
                index += 1
                if index == len(args):
                    raise ValueError("request-id requires a canonical UUID")
                request_id = args[index]
            else:
                request_id = token.partition("=")[2]
        else:
            filtered.append(token)
        index += 1
    if request_id is None:
        return handler(args)
    if str(uuid.UUID(request_id)) != request_id:
        raise ValueError("request-id must be a canonical UUID")
    directory = _private_directory("mail-requests")
    fingerprint = hashlib.sha256(
        json.dumps(
            {"operation": command, "arguments": filtered},
            ensure_ascii=False,
            sort_keys=True,
            separators=(",", ":"),
        ).encode("utf-8")
    ).hexdigest()
    path = os.path.join(directory, request_id + ".json")
    descriptor = _lock(path + ".lock")
    try:
        previous = _read_record(path)
        if previous is not None:
            if not isinstance(previous, dict) or set(previous) != {"fingerprint", "state", "result"}:
                raise ValueError("Mail request record is corrupt")
            if previous["fingerprint"] != fingerprint:
                raise ValueError("request-id is already bound to a different Mail operation")
            if previous["state"] != "returned":
                return {
                    "error": "the previous Mail request outcome is unknown; inspect it before a new request",
                    "indeterminate": True,
                    "retryable": False,
                }
            return previous["result"]
        if sum(name.endswith(".json") for name in os.listdir(directory)) >= 10000:
            raise ValueError(localized("Mail submission history reached its retained request limit"))
        record = {"fingerprint": fingerprint, "state": "in_flight", "result": None}
        atomic_write_json(path, record, mode=0o600, strict=_IS_POSIX)
        result = handler(filtered)
        if isinstance(result, dict) and "error" in result and not result.get("conflicted"):
            result = {**result, "indeterminate": True, "retryable": False}
        record.update(state="returned", result=result)
        try:
            atomic_write_json(path, record, mode=0o600, strict=_IS_POSIX)
        except OSError as error:
            return {
                "error": localized(
                    "Mail result recording failed; do not repeat the request: {error}", error=error,
                ),
                "indeterminate": True,
                "retryable": False,
                "result": result,
            }
        return result
    finally:
        os.close(descriptor)


_EVENTS = {
    "send": "message.sent",
    "draft_send": "message.sent",
    "outbox_send": "message.sent",
    "draft_save": "draft.saved",
    "move": "message.moved",
    "delete": "message.deleted",
    "attachment_download": "attachment.downloaded",
}


def _publish(kind: str, payload: dict, unique: str) -> str | None:
    """Tell the rest of the system what happened. Returns why it could not."""
    payload = {"provider": "yuos-mail", **payload}
    digest = hashlib.sha256(json.dumps([kind, payload, unique], sort_keys=True).encode("utf-8")).hexdigest()
    try:
        events.publish(kind, f"mutation-{digest}", payload=payload)
    except Exception as error:
        return str(error)
    return None


def run(command: str, args: list[str]) -> dict:
    from yuos_sdk.canonical_argv import normalize_argparse_booleans

    args = normalize_argparse_booleans(
        args,
        bool_flags={"unread", "starred", "confirm", "reset", "mark_read", "remote", "older", "default", "sign", "encrypt", "star"},
    )
    handlers = {name: globals()[f"cmd_{name}"] for name in OPERATIONS}
    handler = handlers.get(command)
    if handler is None:
        return {"error": f"unknown command: {command}"}
    try:
        guarded_ops = {"send", "draft_save", "draft_send", "invite_reply"}
        result = _request_guard(command, args, handler) if command in guarded_ops else handler(args)
        if command != "draft" and isinstance(result, dict):
            result = {**result, "provider": "yuos-mail"}
        kind = _EVENTS.get(command)
        # A letter that waits in the Outbox is announced once it is sent.
        if kind and "error" not in result and (kind != "message.sent" or result["sent"]):
            reference = result.get("object") or result.get("draft", {}).get("object")
            request_key = next(
                (token.partition("=")[2] for token in args if token.startswith("--request-id=")),
                None,
            )
            if request_key is None and "--request-id" in args:
                request_key = args[args.index("--request-id") + 1]
            if request_key is None and result.get("id") is None and reference is None:
                request_key = str(uuid.uuid4())
            problem = _publish(
                kind, {"account": result.get("account"), "object": reference},
                json.dumps([command, result.get("id"), result.get("draft_id"), request_key]),
            )
            if problem:
                result = {**result, "event_error": problem, "effects_not_repeated": True}
        return result
    except SystemExit:
        return {"error": "invalid Email arguments; use the declared Yu Mail tool schema"}
    except (ValueError, OSError, sqlite3.Error) as error:
        return {"error": str(error)}
    except RuntimeError as error:
        return {
            "error": str(error),
            "indeterminate": command in {"send", "draft_save", "draft_send", "invite_reply"},
            "retryable": False,
        }
    except PermissionError as error:
        return {"error": str(error)}
    except kernel.KernelDenied as error:
        return {"error": str(error), "denied": True}
    except kernel.KernelUnavailable as error:
        return {
            "error": str(error),
            "indeterminate": command in {"send", "draft_save", "draft_send", "invite_reply"},
            "retryable": False,
        }


from yuos_sdk.app import command as _sdk_command  # noqa: E402

for _operation in OPERATIONS:
    _sdk_command(_operation)(lambda args, _op=_operation: run(_op, args))


from yuos_sdk.app import desktop as _sdk_desktop  # noqa: E402


@_sdk_desktop
def _open_desktop_gui(args=None):
    _ = args
    result = subprocess.run(
        ["gio", "launch", "/usr/share/applications/com.yuos.Mail.desktop"],
        capture_output=True, text=True, check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return {"launched": True, "app_id": "com.yuos.Mail"}
