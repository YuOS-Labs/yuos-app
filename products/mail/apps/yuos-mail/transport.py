"""IMAP, SMTP, Gmail, Outlook and Himalaya transport for Yu Mail.

``connect(account)`` opens one mailbox behind the same small interface for
every service: folders, ids, messages, flags, moves, drafts and search.
"""

from __future__ import annotations

import base64
from contextlib import contextmanager
import copy
from datetime import datetime, timezone
import email
from email.message import EmailMessage
import email.policy
from email.utils import formataddr, formatdate, getaddresses, make_msgid, parseaddr, parsedate_to_datetime
import hashlib
import imaplib
import json
import os
import re
import secrets
import shutil
import smtplib
import ssl
import subprocess
import time
from typing import Any, Iterator, NamedTuple
import urllib.error
import urllib.parse
import urllib.request

import html_mail
import pgp
from yuos_sdk.credentials import load_credential
from yuos_sdk.env_scrub import scrub_env
from yuos_sdk.i18n import localized

_TIMEOUT_S = 30.0
# Seven-bit lines pass every server unchanged, which a signature depends on.
_WIRE = email.policy.SMTP.clone(cte_type="7bit")
_GMAIL_API = "https://gmail.googleapis.com/gmail/v1/users/me"
_GRAPH_API = "https://graph.microsoft.com/v1.0/me"

_OAUTH_PROVIDER_MAP = {
    "gmail": ("google", "GOOGLE_ACCESS_TOKEN"),
    "google": ("google", "GOOGLE_ACCESS_TOKEN"),
    "outlook": ("microsoft", "MICROSOFT_ACCESS_TOKEN"),
    "microsoft": ("microsoft", "MICROSOFT_ACCESS_TOKEN"),
}

# Mail gives every service's special folders the same ids.
SPECIAL_FOLDERS = {
    "inbox": ("INBOX", "Inbox"),
    "drafts": ("Drafts", "Drafts"),
    "sent": ("Sent", "Sent"),
    "archives": ("Archive", "Archive"),
    "junk": ("Junk", "Junk"),
    "trash": ("Trash", "Trash"),
}
# Folders that only Mail itself has.
LOCAL_FOLDERS = ("Outbox", "Snoozed")
_FOLDER_FLAGS = {
    r"\inbox": "inbox",
    r"\drafts": "drafts",
    r"\sent": "sent",
    r"\archive": "archives",
    r"\all": "archives",
    r"\trash": "trash",
    r"\junk": "junk",
    r"\spam": "junk",
}
_FOLDER_NAMES = {
    "drafts": ("drafts", "draft", "草稿", "草稿箱"),
    "sent": ("sent", "sent messages", "sent items", "sent mail", "已发送", "已发送邮件", "寄件備份"),
    "archives": ("archive", "archives", "存档", "归档"),
    "junk": ("junk", "junk e-mail", "junk email", "spam", "bulk mail", "垃圾邮件", "垃圾箱"),
    "trash": ("trash", "deleted messages", "deleted items", "bin", "已删除", "已删除邮件"),
}

# The default line limit is too short for the id list of a large mailbox.
imaplib._MAXLINE = max(imaplib._MAXLINE, 50_000_000)


class MailServerError(OSError):
    """A failure at the mail server, already in the user's language."""


class TryAgain(MailServerError):
    """The service took nothing yet, so sending the same letter later is safe."""


class Listing(NamedTuple):
    """The message ids of one folder, newest first."""

    ids: list[str]
    unread: set[str]
    starred: set[str]
    complete: bool = True
    validity: str = "-"


@contextmanager
def _mail_server(host: str, *, connecting: bool = False):
    """Turn IMAP and SMTP library errors into a message in the user's language."""
    try:
        yield
    except MailServerError:
        raise
    except smtplib.SMTPAuthenticationError as error:
        raise (TryAgain if _temporary(error) else MailServerError)(localized("could not sign in to {host}: {error}", host=host, error=_reason(error))) from error
    except smtplib.SMTPException as error:
        kind = TryAgain if connecting or _temporary(error) else MailServerError
        raise kind(localized("could not send through {host}: {error}", host=host, error=_reason(error))) from error
    except imaplib.IMAP4.error as error:
        raise MailServerError(localized("{host} refused the request: {error}", host=host, error=_reason(error))) from error
    except OSError as error:
        raise (TryAgain if connecting else MailServerError)(localized("could not connect to {host}: {error}", host=host, error=error.strerror or error)) from error


def _temporary(error: smtplib.SMTPException) -> bool:
    if isinstance(error, smtplib.SMTPRecipientsRefused):
        codes = [code for code, _ in error.recipients.values()]
    else:
        codes = [getattr(error, "smtp_code", 0)]
    return all(400 <= code < 500 for code in codes)


def _reason(error: Exception) -> str:
    if isinstance(error, smtplib.SMTPRecipientsRefused):
        return "; ".join(f"{address}: {text.decode('utf-8', 'replace')}" for address, (_, text) in error.recipients.items())
    detail = getattr(error, "smtp_error", None) or (error.args[0] if error.args else error)
    return detail.decode("utf-8", "replace") if isinstance(detail, bytes) else str(detail)


def parse_endpoint(endpoint: str, default_port: int) -> tuple[str, int]:
    raw = (endpoint or "").strip()
    if not raw or any(ch in raw for ch in " \r\n\t/@"):
        raise ValueError(localized("mail endpoint must be host or host:port"))
    if ":" in raw:
        host, _, port_text = raw.rpartition(":")
        try:
            port = int(port_text)
        except ValueError as error:
            raise ValueError(localized("mail endpoint port must be an integer")) from error
    else:
        host, port = raw, default_port
    host = host.strip().strip("[]")
    if not host or not 1 <= port <= 65535:
        raise ValueError(localized("mail endpoint host or port is out of range"))
    return host, port


# ---------------------------------------------------------------------------
# Messages
# ---------------------------------------------------------------------------


def _text_content(part) -> str:
    try:
        return part.get_content()
    except (LookupError, UnicodeError):
        # The sender named a character set that does not exist.
        return (part.get_payload(decode=True) or b"").decode("utf-8", "replace")


def read_message(raw: bytes):
    return email.message_from_bytes(raw, policy=email.policy.default)


def parse_mime_bytes(raw_bytes: bytes) -> dict[str, Any]:
    msg = read_message(raw_bytes)
    # A message without an id gets one from its content, equal in every folder.
    rfc_id = str(msg.get("Message-ID") or "").strip() or (
        f"<{hashlib.sha256(raw_bytes).hexdigest()[:40]}@yuos.local>"
    )
    dt = datetime.now(timezone.utc)
    try:
        parsed_dt = parsedate_to_datetime(str(msg.get("Date") or "").strip())
        dt = parsed_dt.replace(tzinfo=parsed_dt.tzinfo or timezone.utc).astimezone(timezone.utc)
    except (ValueError, TypeError, OverflowError):
        pass

    sender = str(msg.get("From") or "").strip()
    address = parseaddr(sender)[1]
    if msg.get("Autocrypt") and address:
        pgp.learn(address, str(msg["Autocrypt"]))
    return {
        "rfc_message_id": rfc_id,
        "in_reply_to": str(msg.get("In-Reply-To") or "").strip(),
        "references": " ".join(str(msg.get("References") or "").split()),
        "sender": sender,
        "reply_to": str(msg.get("Reply-To") or "").strip(),
        "recipients": str(msg.get("To") or "").strip(),
        "cc": str(msg.get("Cc") or "").strip(),
        "bcc": str(msg.get("Bcc") or "").strip(),
        "subject": " ".join(str(msg.get("Subject") or "").split()),
        "unsubscribe": _unsubscribe_link(msg),
        **parse_content(msg, raw_bytes, address),
        "date_iso": dt.isoformat().replace("+00:00", "Z"),
        "date_ms": int(dt.timestamp() * 1000),
    }


def _unsubscribe_link(msg) -> str:
    """How to leave a mailing list: ``post https:…`` works at once, ``https:…`` opens a page."""
    links = re.findall(r"<\s*([^>\s]+)\s*>", str(msg.get("List-Unsubscribe") or ""))
    page = next((link for link in links if link.lower().startswith("https://")), "")
    address = next((link for link in links if link.lower().startswith("mailto:")), "")
    if page and "one-click" in str(msg.get("List-Unsubscribe-Post") or "").lower():
        return f"post {page}"
    return address or page


def parse_content(msg, raw: bytes, sender: str) -> dict[str, Any]:
    """Text, HTML and files of a message, opened and checked when it is protected with PGP."""
    kind, protocol = msg.get_content_type(), str(msg.get_param("protocol") or "")
    if kind == "multipart/encrypted" and "pgp" in protocol:
        plain, seals = pgp.decrypt(list(msg.iter_parts())[-1].get_payload(decode=True) or b"", sender)
        if plain is not None:
            found = parse_content(read_message(plain), plain, sender)
            return {**found, "security": " ".join(sorted({"encrypted", *seals, *found["security"].split()}))}
        text = localized("This message is encrypted, and no key on this computer opens it.")
        files = [item for item in _parts(msg)["attachments"] if item["content_type"] != "application/pgp-encrypted"]
        return {"body": text, "html": "", "attachments": files, "security": "locked"}
    if kind == "multipart/signed" and "pgp" in protocol:
        content, signature = [*msg.iter_parts(), None][:2]
        signed = _first_part(raw, msg.get_boundary() or "")
        if signature is not None and signed:
            seals = pgp.verify(signed, signature.get_payload(decode=True) or b"", sender)
            return {**_parts(content), "security": " ".join(sorted(seals))}
    found = _parts(msg)
    if "-----BEGIN PGP MESSAGE-----" in found["body"]:
        plain, seals = pgp.decrypt(found["body"].encode("utf-8"), sender)
        if plain is None:
            return {**found, "security": "locked"}
        return {
            **found, "body": plain.decode("utf-8", "replace").strip(), "html": "",
            "security": " ".join(sorted({"encrypted", *seals})),
        }
    return {**found, "security": ""}


def _first_part(raw: bytes, boundary: str) -> bytes:
    """The first part of a multipart message, byte for byte."""
    raw, mark = re.sub(rb"\r?\n", b"\r\n", raw), b"\r\n--" + boundary.encode("ascii", "replace")
    start = raw.find(b"\r\n", raw.find(mark) + len(mark)) + 2
    end = raw.find(mark, start)
    return raw[start:end] if 1 < start < end else b""


def _parts(msg) -> dict[str, Any]:
    plain_parts: list[str] = []
    html_parts: list[str] = []
    attachments: list[dict[str, Any]] = []
    leaves = [part for part in msg.walk() if not part.is_multipart()]
    for part_index, part in enumerate(leaves, start=1):
        ctype = (part.get_content_type() or "application/octet-stream").lower()
        filename = part.get_filename()
        is_file = part.get_content_disposition() == "attachment" or filename
        if ctype in ("text/plain", "text/html") and not is_file:
            (html_parts if ctype == "text/html" else plain_parts).append(_text_content(part))
            continue
        payload = part.get_payload(decode=True) or b""
        attachments.append({
            "part_id": f"1.{part_index}",
            "name": filename or ("invite.ics" if ctype == "text/calendar" else f"attachment-{part_index}.bin"),
            "content_type": ctype,
            "size": len(payload),
            "sha256": hashlib.sha256(payload).hexdigest(),
            "content": payload,
            "content_id": str(part.get("Content-ID") or "").strip().strip("<>"),
        })

    body, html = ("\n".join(parts).replace("\r\n", "\n").strip("\r\n ") for parts in (plain_parts, html_parts))
    if not body and html:
        body = html_mail.to_text(html)
    return {"body": body, "html": html, "attachments": attachments}


def build_rfc822_message(
    *,
    sender: str,
    to: str,
    subject: str,
    body: str,
    cc: str | None = None,
    bcc: str | None = None,
    html: str = "",
    attachments: list[dict[str, Any]] | None = None,
    calendar_reply: str = "",
    rfc_message_id: str | None = None,
    in_reply_to: str | None = None,
    references: str | None = None,
) -> tuple[str, EmailMessage]:
    msg = EmailMessage(policy=_WIRE)
    domain = getaddresses([sender])[0][1].rpartition("@")[2] or "yuos.local"
    msg_id = rfc_message_id or make_msgid(domain=domain)
    msg["From"] = sender
    if to.strip():
        msg["To"] = to
    for name, value in (("Cc", cc), ("Bcc", bcc)):
        if value and value.strip():
            msg[name] = value.strip()
    msg["Subject"] = subject
    msg["Date"] = formatdate(localtime=True)
    msg["Message-ID"] = msg_id
    for name, value in (("In-Reply-To", in_reply_to), ("References", references)):
        if value and value.strip():
            msg[name] = value.strip()
    msg.set_content(body)
    if html:
        msg.add_alternative(html, subtype="html")
    if calendar_reply:
        msg.add_alternative(calendar_reply, subtype="calendar", params={"method": "REPLY"})
    shown = {html_mail.content_id(url) for url in html_mail.image_urls(html)} if html else set()
    for item in attachments or []:
        maintype, _, subtype = item["content_type"].partition("/")
        if maintype in ("message", "multipart") or not subtype:
            maintype, subtype = "application", "octet-stream"
        if item.get("content_id") and item["content_id"] in shown:
            msg.get_body(("html",)).add_related(
                item["content"], maintype, subtype, cid=f"<{item['content_id']}>", filename=item["name"],
            )
        else:
            msg.add_attachment(item["content"], maintype, subtype, filename=item["name"])
    return msg_id, msg


def addresses(*headers: str | None) -> list[str]:
    """Every address in some header fields, each once. An empty field would make ``getaddresses`` find none."""
    found = getaddresses([str(item) for item in headers if item])
    return list(dict.fromkeys(address for _, address in found if "@" in address))


def to_wire(message: EmailMessage) -> bytes:
    return message.as_bytes(policy=_WIRE)


def protect(message: EmailMessage, *, sign: bool, encrypt: bool, draft: bool = False) -> bytes:
    """A finished message whose content is signed, encrypted or both (RFC 3156)."""
    sender = addresses(message["From"])[0]
    content, outer = copy.deepcopy(message), EmailMessage(policy=_WIRE)
    for name, value in message.items():
        if not name.lower().startswith("content-"):
            del content[name]
            outer[name] = value
    inner, boundary = content.as_bytes(policy=_WIRE), f"pgp-{secrets.token_hex(16)}"
    if encrypt:
        people = [] if draft else addresses(message["To"], message["Cc"])
        hidden = [] if draft else addresses(message["Bcc"])
        kind = 'multipart/encrypted; protocol="application/pgp-encrypted"'
        parts = [
            b"Content-Type: application/pgp-encrypted\n\nVersion: 1\n",
            b'Content-Type: application/octet-stream; name="encrypted.asc"\n'
            b'Content-Disposition: inline; filename="encrypted.asc"\n\n'
            + pgp.encrypt(inner, sender, people, hidden, signed=sign),
        ]
    else:
        kind = 'multipart/signed; micalg=pgp-sha256; protocol="application/pgp-signature"'
        parts = [
            inner,
            b'Content-Type: application/pgp-signature; name="signature.asc"\n\n' + pgp.sign(inner, sender),
        ]
    head = outer.as_bytes(policy=_WIRE).rstrip(b"\r\n")
    mark = f"\r\n--{boundary}".encode("ascii")
    body = b"".join(mark + b"\r\n" + re.sub(rb"\r?\n", b"\r\n", part) for part in parts)
    return head + f'\r\nContent-Type: {kind}; boundary="{boundary}"\r\n'.encode("ascii") + body + mark + b"--\r\n"


def sender_header(account: dict[str, Any]) -> str:
    address = account.get("email") or account["id"]
    name = account.get("name") or ""
    return formataddr((name, address)) if name and name != address else address


def send_remote(account: dict[str, Any], raw: bytes) -> list[str]:
    """Hand a finished message to the account's service. Returns the recipients it refused."""
    backend = account.get("backend") or "local"
    if backend == "gmail":
        _oauth_json("gmail", "POST", f"{_GMAIL_API}/messages/send", {"raw": _urlsafe(raw)})
    elif backend == "outlook":
        _oauth_bytes("outlook", "POST", f"{_GRAPH_API}/sendMail", base64.b64encode(raw))
    elif backend == "himalaya":
        _himalaya("send", account, "message", "send", stdin=raw)
    elif backend == "imap":
        if not account.get("smtp_endpoint"):
            raise ValueError(localized("SMTP endpoint is required for remote IMAP/SMTP sending"))
        host, port = parse_endpoint(account["smtp_endpoint"], 587)
        head, blank, content = raw.partition(b"\r\n\r\n")
        headers = read_message(head + blank)
        people = addresses(headers["To"], headers["Cc"], headers["Bcc"])
        head = re.sub(rb"(?im)^Bcc:.*\r\n(?:[ \t].*\r\n)*", b"", head + b"\r\n")
        with _smtp(account, host, port) as client, _mail_server(host):
            return list(client.sendmail(addresses(headers["From"])[0], people, head + b"\r\n" + content))
    return []


@contextmanager
def _smtp(account: dict[str, Any], host: str, port: int):
    context = ssl.create_default_context()
    with _mail_server(host, connecting=True):
        if port == 465:
            client: smtplib.SMTP = smtplib.SMTP_SSL(host, port, timeout=_TIMEOUT_S, context=context)
        else:
            client = smtplib.SMTP(host, port, timeout=_TIMEOUT_S)
    try:
        with _mail_server(host, connecting=True):
            if port != 465:
                client.starttls(context=context)
            if account.get("password"):
                client.login(account.get("username") or account["email"], account["password"])
        yield client
    finally:
        # A server that is slow to say goodbye has still taken the letter.
        try:
            client.quit()
        except (smtplib.SMTPException, OSError):
            client.close()


def verify_sign_in(account: dict[str, Any]) -> None:
    """Fail before an account with a wrong password or server is saved."""
    if account.get("imap_endpoint"):
        with connect(account):
            pass
    if account.get("smtp_endpoint"):
        with _smtp(account, *parse_endpoint(account["smtp_endpoint"], 587)):
            pass


# ---------------------------------------------------------------------------
# Mailboxes
# ---------------------------------------------------------------------------


def has_remote(account: dict[str, Any]) -> bool:
    backend = account.get("backend") or "local"
    return backend in ("gmail", "outlook", "himalaya") or (
        backend == "imap" and bool(account.get("imap_endpoint"))
    )


def saves_sent_mail(account: dict[str, Any]) -> bool:
    """Whether the service files sent messages by itself."""
    return account.get("backend") != "imap"


@contextmanager
def connect(account: dict[str, Any]):
    """Open the account's mailbox."""
    backend = account["backend"]
    if backend == "gmail":
        yield _Gmail()
    elif backend == "outlook":
        yield _Outlook()
    elif backend == "himalaya":
        yield _Himalaya(account)
    else:
        host, port = parse_endpoint(account["imap_endpoint"], 993)
        with _mail_server(host):
            mailbox = _Imap(account, host, port)
        try:
            with _mail_server(host):
                yield mailbox
        finally:
            mailbox.close()


def _special_use(name: str) -> str | None:
    short = re.split(r"[/.]", name)[-1].strip().casefold()
    if name.upper() == "INBOX":
        return "inbox"
    return next((use for use, names in _FOLDER_NAMES.items() if short in names), None)


def _folders(found: list[tuple[str, str, str | None]]) -> list[dict[str, Any]]:
    """Folder records from ``(remote, name, special use)``, each special use once."""
    records, taken = [], set()
    for remote, name, use in sorted(found, key=lambda item: item[2] is None):
        use = use or _special_use(name)
        if use and use not in taken:
            taken.add(use)
            folder_id, title = SPECIAL_FOLDERS[use]
            records.append({"id": folder_id, "name": title, "special_use": [use], "remote": remote})
        elif name not in LOCAL_FOLDERS:
            records.append({"id": name, "name": name, "special_use": [], "remote": remote})
    return records


def _encode_folder(name: str) -> str:
    def encode(match: re.Match) -> str:
        coded = base64.b64encode(match[0].encode("utf-16-be")).decode("ascii")
        return "&" + coded.rstrip("=").replace("/", ",") + "-"
    return re.sub(r"[^\x20-\x7e]+", encode, name.replace("&", "&-"))


def _decode_folder(name: str) -> str:
    """Folder names use IMAP's own UTF-7."""
    def decode(match: re.Match) -> str:
        coded = match[1].replace(",", "/")
        return base64.b64decode(coded + "=" * (-len(coded) % 4)).decode("utf-16-be", "replace") if coded else "&"
    return re.sub(r"&([A-Za-z0-9+,]*)-", decode, name)


def _quoted(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


class _Imap:
    def __init__(self, account: dict[str, Any], host: str, port: int) -> None:
        context = ssl.create_default_context()
        if port == 143:
            self.client: imaplib.IMAP4 = imaplib.IMAP4(host, port, timeout=_TIMEOUT_S)
            self.client.starttls(ssl_context=context)
        else:
            self.client = imaplib.IMAP4_SSL(host, port, ssl_context=context, timeout=_TIMEOUT_S)
        username = account.get("username") or account.get("email") or ""
        try:
            self.client.login(username, account.get("password") or "")
        except imaplib.IMAP4.error as error:
            self.close()
            raise MailServerError(
                localized("could not sign in to {host}: {error}", host=host, error=_reason(error))
            ) from error
        status, data = self.client.capability()
        self.prefix = ""
        self.containers: list[str] = []
        self.capabilities = set(data[0].decode("ascii", "replace").upper().split()) if status == "OK" else set()
        if "ID" in self.capabilities:
            # NetEase opens no folder for a client that does not say who it is.
            self.client.xatom("ID", '("name" "Yu Mail" "version" "1" "vendor" "Yu OS")')

    def close(self) -> None:
        try:
            self.client.logout()
        except (imaplib.IMAP4.error, OSError):
            pass

    def _uid(self, *command: str) -> list:
        status, data = self.client.uid(*command)
        if status != "OK":
            raise self.client.error(str(data[0], "utf-8", "replace") if data and data[0] else command[0])
        return data

    def _select(self, folder: str, readonly: bool = False) -> None:
        status, _ = self.client.select(_quoted(folder), readonly)
        if status != "OK":
            raise ValueError(
                localized("IMAP folder could not be selected: {folder}", folder=_decode_folder(folder))
            )

    def _search(self, *criteria: str) -> list[str]:
        data = self._uid("SEARCH", *criteria)
        return data[0].decode("ascii").split() if data and data[0] else []

    def folders(self) -> list[dict[str, Any]]:
        status, lines = self.client.list()
        if status != "OK":
            raise self.client.error("LIST")
        found = []
        for line in lines:
            if isinstance(line, tuple):
                line = re.sub(rb"\{\d+\}$", b"", line[0]) + _quoted(line[1].decode("utf-8", "replace")).encode()
            match = re.match(
                r'\((?P<flags>[^)]*)\) (?:"(?P<mark>(?:\\.|[^"\\])*)"|NIL) (?P<name>.+)$',
                (line or b"").decode("utf-8", "replace"),
            )
            if not match:
                continue
            flags = match["flags"].lower().split()
            if r"\noselect" in flags:
                self.containers.append(match["name"].strip().strip('"') + match["mark"])
            # Starred and important mail is also in the folders it came from.
            if {r"\noselect", r"\nonexistent", r"\flagged", r"\important"} & set(flags):
                continue
            remote = match["name"].strip()
            if remote.startswith('"'):
                remote = re.sub(r"\\(.)", r"\1", remote[1:-1])
            use = next((_FOLDER_FLAGS[flag] for flag in flags if flag in _FOLDER_FLAGS), None)
            found.append((remote, _decode_folder(remote), use))
        return _folders(found)

    def create(self, name: str) -> str:
        if "NAMESPACE" in self.capabilities:
            personal = re.match(rb'\(\("([^"]*)"', self.client.namespace()[1][0] or b"")
            self.prefix = personal[1].decode("ascii", "replace") if personal else ""
        # Some services keep the owner's folders inside a folder of their own.
        for place in (self.prefix, *self.containers):
            folder = place + _encode_folder(name)
            if self.client.create(_quoted(folder))[0] == "OK":
                self.client.subscribe(_quoted(folder))
                return folder
        raise ValueError(localized("could not create the folder {folder}", folder=name))

    def rename(self, folder: str, name: str) -> None:
        self._folder_change("RENAME", folder, re.sub(r"[^/.]*$", "", folder) + _encode_folder(name))

    def remove_folder(self, folder: str) -> None:
        self._folder_change("DELETE", folder)

    def _folder_change(self, action: str, *folders: str) -> None:
        status, data = getattr(self.client, action.lower())(*map(_quoted, folders))
        if status != "OK":
            raise self.client.error(str(data[0], "utf-8", "replace") if data and data[0] else action)

    def empty(self, folder: str) -> None:
        self._select(folder)
        if self._search("ALL"):
            self._uid("STORE", "1:*", "+FLAGS.SILENT", r"(\Deleted)")
            self.client.expunge()

    def listing(self, folder: str) -> Listing:
        self._select(folder, readonly=True)
        validity = self.client.response("UIDVALIDITY")[1]
        return Listing(
            sorted(self._search("UNDELETED"), key=int, reverse=True),
            set(self._search("UNSEEN")),
            set(self._search("FLAGGED")),
            validity=validity[0].decode("ascii") if validity and validity[0] else "-",
        )

    def fetch(self, folder: str, ids: list[str]) -> Iterator[dict[str, Any]]:
        self._select(folder, readonly=True)
        for start in range(0, len(ids), 10):
            data = self._uid("FETCH", ",".join(ids[start:start + 10]), "(UID BODY.PEEK[])")
            for index, part in enumerate(data):
                if not isinstance(part, tuple):
                    continue
                after = data[index + 1] if index + 1 < len(data) and isinstance(data[index + 1], bytes) else b""
                uid = re.search(rb"UID (\d+)", part[0] + b" " + after)
                if uid and part[1]:
                    yield {**parse_mime_bytes(part[1]), "remote_id": uid[1].decode("ascii")}

    def find(self, folder: str, rfc_message_id: str) -> str:
        self._select(folder, readonly=True)
        found = self._search("HEADER", "Message-ID", _quoted(rfc_message_id))
        return found[-1] if found else ""

    def search(self, folder: str, terms: list[str]) -> list[str]:
        self._select(folder, readonly=True)
        found: set[str] | None = None
        for term in terms:
            self.client.literal = term.encode("utf-8")
            matches = set(self._search("CHARSET", "UTF-8", "UNDELETED", "TEXT"))
            found = matches if found is None else found & matches
        return sorted(found or (), key=int, reverse=True)

    def mark(self, folder: str, ids: list[str], *, unread: bool | None = None, starred: bool | None = None) -> None:
        self._select(folder)
        for flag, wanted in ((r"(\Seen)", None if unread is None else not unread), (r"(\Flagged)", starred)):
            if wanted is not None:
                self._uid("STORE", ",".join(ids), ("+" if wanted else "-") + "FLAGS.SILENT", flag)

    def move(self, folder: str, ids: list[str], target: str) -> None:
        self._select(folder)
        if "MOVE" in self.capabilities:
            self._uid("MOVE", ",".join(ids), _quoted(target))
        else:
            self._uid("COPY", ",".join(ids), _quoted(target))
            self._remove(ids)

    def delete(self, folder: str, ids: list[str]) -> None:
        self._select(folder)
        self._remove(ids)

    def _remove(self, ids: list[str]) -> None:
        self._uid("STORE", ",".join(ids), "+FLAGS.SILENT", r"(\Deleted)")
        # Without UIDPLUS an expunge would also remove what other clients marked.
        if "UIDPLUS" in self.capabilities:
            self._uid("EXPUNGE", ",".join(ids))

    def add(self, folder: str, raw: bytes, rfc_message_id: str, *, draft: bool = False) -> str:
        status, data = self.client.append(
            _quoted(folder), r"(\Draft \Seen)" if draft else r"(\Seen)", None, raw,
        )
        if status != "OK":
            raise self.client.error(_reason(ValueError(data[0] if data else "APPEND")))
        placed = re.search(rb"APPENDUID \d+ (\d+)", data[0] or b"")
        return placed[1].decode("ascii") if placed else self.find(folder, rfc_message_id)

    def listen(self, folder: str) -> None:
        """Ask the server to report changes of a folder from now on."""
        self._select(folder, readonly=True)
        if "IDLE" in self.capabilities:
            self.client.send(self.client._new_tag() + b" IDLE\r\n")

    def wait(self, seconds: float) -> None:
        """Return when the folder changed after ``listen``, or after ``seconds``."""
        if "IDLE" not in self.capabilities:
            time.sleep(min(seconds, 120))
            return
        until = time.monotonic() + seconds
        try:
            while (left := until - time.monotonic()) > 0:
                self.client.sock.settimeout(left)
                line = self.client.readline()
                if not line or re.match(rb"\* \d+ (EXISTS|EXPUNGE|FETCH)", line):
                    break
            self.client.send(b"DONE\r\n")
        except TimeoutError:
            return
        finally:
            self.client.sock.settimeout(10)


class _Gmail:
    _LABELS = {"INBOX": "inbox", "DRAFT": "drafts", "SENT": "sent", "SPAM": "junk", "TRASH": "trash"}
    # Gmail has no archive: archived mail only lacks the inbox label.
    _ARCHIVE = "archive"
    _ARCHIVED = "-in:inbox -in:sent -in:drafts -in:spam -in:trash"

    def folders(self) -> list[dict[str, Any]]:
        labels = _oauth_json("gmail", "GET", f"{_GMAIL_API}/labels").get("labels") or []
        found = [(self._ARCHIVE, "Archive", "archives")]
        for label in labels:
            label_id, name = str(label.get("id") or ""), str(label.get("name") or "")
            if label_id in self._LABELS:
                found.append((label_id, name, self._LABELS[label_id]))
            elif label.get("type") == "user" and name:
                found.append((label_id, name, None))
        return _folders(found)

    def create(self, name: str) -> str:
        return str(_oauth_json("gmail", "POST", f"{_GMAIL_API}/labels", {"name": name})["id"])

    def _ids(self, folder: str, *labels: str, q: str = "", limit: int = 500) -> tuple[list[str], bool]:
        query = [("maxResults", str(limit))] + [("labelIds", label) for label in labels]
        if folder == self._ARCHIVE:
            q = f"{self._ARCHIVED} {q}".strip()
        else:
            query.append(("labelIds", folder))
        if folder in ("SPAM", "TRASH"):
            query.append(("includeSpamTrash", "true"))
        if q:
            query.append(("q", q))
        found = _oauth_json("gmail", "GET", f"{_GMAIL_API}/messages?{urllib.parse.urlencode(query)}")
        return [str(item["id"]) for item in found.get("messages") or []], not found.get("nextPageToken")

    def listing(self, folder: str) -> Listing:
        ids, complete = self._ids(folder)
        return Listing(ids, set(self._ids(folder, "UNREAD")[0]), set(self._ids(folder, "STARRED")[0]), complete)

    def fetch(self, folder: str, ids: list[str]) -> Iterator[dict[str, Any]]:
        for message_id in ids:
            detail = _oauth_json("gmail", "GET", f"{_GMAIL_API}/messages/{message_id}?format=raw")
            raw = str(detail.get("raw") or "")
            yield {
                **parse_mime_bytes(base64.urlsafe_b64decode(raw + "=" * (-len(raw) % 4))),
                "remote_id": message_id,
            }

    def has(self, folder: str, message_id: str) -> bool:
        try:
            detail = _oauth_json("gmail", "GET", f"{_GMAIL_API}/messages/{message_id}?format=minimal")
        except FileNotFoundError:
            return False
        labels = set(detail.get("labelIds") or [])
        return not labels & set(self._LABELS) if folder == self._ARCHIVE else folder in labels

    def find(self, folder: str, rfc_message_id: str) -> str:
        found, _ = self._ids(folder, q=f"rfc822msgid:{rfc_message_id.strip('<>')}", limit=1)
        return found[0] if found else ""

    def search(self, folder: str, terms: list[str]) -> list[str]:
        return self._ids(folder, q=" ".join(terms), limit=50)[0]

    def rename(self, folder: str, name: str) -> None:
        _oauth_json("gmail", "PATCH", f"{_GMAIL_API}/labels/{urllib.parse.quote(folder)}", {"name": name})

    def remove_folder(self, folder: str) -> None:
        _oauth_json("gmail", "DELETE", f"{_GMAIL_API}/labels/{urllib.parse.quote(folder)}")

    def empty(self, folder: str) -> None:
        raise ValueError(localized("Gmail deletes messages in Trash by itself after 30 days"))

    def _modify(self, ids: list[str], add: list[str], remove: list[str]) -> None:
        change: dict[str, Any] = {"addLabelIds": add, "removeLabelIds": remove}
        if len(ids) == 1:
            _oauth_json("gmail", "POST", f"{_GMAIL_API}/messages/{urllib.parse.quote(ids[0])}/modify", change)
        else:
            _oauth_json("gmail", "POST", f"{_GMAIL_API}/messages/batchModify", {"ids": ids, **change})

    def mark(self, folder: str, ids: list[str], *, unread: bool | None = None, starred: bool | None = None) -> None:
        changes = [("UNREAD", unread), ("STARRED", starred)]
        self._modify(
            ids,
            [label for label, wanted in changes if wanted is True],
            [label for label, wanted in changes if wanted is False],
        )

    def move(self, folder: str, ids: list[str], target: str) -> None:
        self._modify(
            ids,
            [target] if target != self._ARCHIVE else [],
            [folder] if folder != self._ARCHIVE else [],
        )

    def delete(self, folder: str, ids: list[str]) -> None:
        if folder != "DRAFT":
            raise ValueError(localized("Gmail deletes messages in Trash by itself after 30 days"))
        drafts = _oauth_json("gmail", "GET", f"{_GMAIL_API}/drafts?maxResults=500").get("drafts") or []
        for item in drafts:
            if item["message"]["id"] in ids:
                _oauth_json("gmail", "DELETE", f"{_GMAIL_API}/drafts/{item['id']}")

    def add(self, folder: str, raw: bytes, rfc_message_id: str, *, draft: bool = False) -> str:
        message = {"raw": _urlsafe(raw)}
        return str(_oauth_json("gmail", "POST", f"{_GMAIL_API}/drafts", {"message": message})["message"]["id"])

    def listen(self, folder: str) -> None:
        pass

    def wait(self, seconds: float) -> None:
        time.sleep(min(seconds, 120))


class _Outlook:
    _WELL_KNOWN = {
        "inbox": "inbox",
        "drafts": "drafts",
        "sentitems": "sent",
        "archive": "archives",
        "junkemail": "junk",
        "deleteditems": "trash",
    }

    def folders(self) -> list[dict[str, Any]]:
        special = {}
        for name, use in self._WELL_KNOWN.items():
            try:
                special[_oauth_json("outlook", "GET", f"{_GRAPH_API}/mailFolders/{name}?$select=id")["id"]] = use
            except FileNotFoundError:
                continue
        entries = _oauth_json("outlook", "GET", f"{_GRAPH_API}/mailFolders?$top=100").get("value") or []
        return _folders([
            (entry["id"], str(entry.get("displayName") or ""), special.get(entry["id"]))
            for entry in entries if entry.get("displayName")
        ])

    def create(self, name: str) -> str:
        return str(_oauth_json("outlook", "POST", f"{_GRAPH_API}/mailFolders", {"displayName": name})["id"])

    def rename(self, folder: str, name: str) -> None:
        _oauth_json("outlook", "PATCH", f"{_GRAPH_API}/mailFolders/{urllib.parse.quote(folder)}", {"displayName": name})

    def remove_folder(self, folder: str) -> None:
        _oauth_bytes("outlook", "DELETE", f"{_GRAPH_API}/mailFolders/{urllib.parse.quote(folder)}")

    def empty(self, folder: str) -> None:
        while ids := self.listing(folder).ids:
            self.delete(folder, ids)

    def _messages(self, folder: str, **query: str) -> dict[str, Any]:
        options = urllib.parse.urlencode({f"${key}": value for key, value in query.items()})
        return _oauth_json("outlook", "GET", f"{_GRAPH_API}/mailFolders/{urllib.parse.quote(folder)}/messages?{options}")

    def listing(self, folder: str) -> Listing:
        found = self._messages(folder, select="id,isRead,flag", orderby="receivedDateTime desc", top="500")
        items = found.get("value") or []
        return Listing(
            [item["id"] for item in items],
            {item["id"] for item in items if not item.get("isRead", True)},
            {item["id"] for item in items if (item.get("flag") or {}).get("flagStatus") == "flagged"},
            "@odata.nextLink" not in found,
        )

    def fetch(self, folder: str, ids: list[str]) -> Iterator[dict[str, Any]]:
        for message_id in ids:
            raw = _oauth_bytes("outlook", "GET", f"{_GRAPH_API}/messages/{urllib.parse.quote(message_id)}/$value")
            yield {**parse_mime_bytes(raw), "remote_id": message_id}

    def has(self, folder: str, message_id: str) -> bool:
        url = f"{_GRAPH_API}/messages/{urllib.parse.quote(message_id)}?$select=parentFolderId"
        try:
            return _oauth_json("outlook", "GET", url).get("parentFolderId") == folder
        except FileNotFoundError:
            return False

    def find(self, folder: str, rfc_message_id: str) -> str:
        escaped = rfc_message_id.replace("'", "''")
        found = self._messages(folder, filter=f"internetMessageId eq '{escaped}'", select="id").get("value")
        return found[0]["id"] if found else ""

    def search(self, folder: str, terms: list[str]) -> list[str]:
        phrase = " ".join(terms).replace('"', " ")
        found = self._messages(folder, search=f'"{phrase}"', select="id", top="50")
        return [item["id"] for item in found.get("value") or []]

    def mark(self, folder: str, ids: list[str], *, unread: bool | None = None, starred: bool | None = None) -> None:
        change: dict[str, Any] = {}
        if unread is not None:
            change["isRead"] = not unread
        if starred is not None:
            change["flag"] = {"flagStatus": "flagged" if starred else "notFlagged"}
        for message_id in ids:
            _oauth_json("outlook", "PATCH", f"{_GRAPH_API}/messages/{urllib.parse.quote(message_id)}", change)

    def move(self, folder: str, ids: list[str], target: str) -> None:
        for message_id in ids:
            url = f"{_GRAPH_API}/messages/{urllib.parse.quote(message_id)}/move"
            _oauth_json("outlook", "POST", url, {"destinationId": target})

    def delete(self, folder: str, ids: list[str]) -> None:
        for message_id in ids:
            _oauth_bytes("outlook", "DELETE", f"{_GRAPH_API}/messages/{urllib.parse.quote(message_id)}")

    def add(self, folder: str, raw: bytes, rfc_message_id: str, *, draft: bool = False) -> str:
        return str(json.loads(_oauth_bytes("outlook", "POST", f"{_GRAPH_API}/messages", base64.b64encode(raw)))["id"])

    def listen(self, folder: str) -> None:
        pass

    def wait(self, seconds: float) -> None:
        time.sleep(min(seconds, 120))


def _himalaya(action: str, account: dict[str, Any], *command: str, stdin: bytes | None = None) -> bytes:
    binary = shutil.which("himalaya")
    if not binary:
        raise ValueError(localized("himalaya CLI is not installed on PATH"))
    name = account.get("username") or account.get("name") or "default"
    result = subprocess.run(
        [binary, *command, "--account", name],
        input=stdin, capture_output=True, timeout=_TIMEOUT_S, env=scrub_env(),
    )
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip() or localized("exit {code}", code=result.returncode)
        raise RuntimeError(localized("himalaya {action} failed: {error}", action=action, error=detail))
    return result.stdout


class _Himalaya:
    """Accounts that the owner configured in the ``himalaya`` command-line client."""

    _PAGE = 100

    def __init__(self, account: dict[str, Any]) -> None:
        self.account = account
        self.envelopes: dict[str, dict[str, Any]] = {}

    def _json(self, action: str, *command: str) -> list[dict[str, Any]]:
        return json.loads(_himalaya(action, self.account, *command, "--output", "json") or b"[]")

    def folders(self) -> list[dict[str, Any]]:
        names = [str(item.get("name") or "") for item in self._json("folder list", "folder", "list")]
        return _folders([(name, name, None) for name in names if name])

    def create(self, name: str) -> str:
        _himalaya("folder add", self.account, "folder", "add", name)
        return name

    def rename(self, folder: str, name: str) -> None:
        raise ValueError(localized("manage the folders of this account with himalaya"))

    def remove_folder(self, folder: str) -> None:
        self.rename(folder, "")

    def empty(self, folder: str) -> None:
        self.delete(folder, self.listing(folder).ids)

    def listing(self, folder: str) -> Listing:
        found = self._json("list", "envelope", "list", "--folder", folder, "--page-size", str(self._PAGE))
        self.envelopes = {str(item["id"]): item for item in found if item.get("id")}
        flags = {key: {str(flag).lower() for flag in item.get("flags") or []} for key, item in self.envelopes.items()}
        return Listing(
            list(self.envelopes),
            {key for key, value in flags.items() if "seen" not in value},
            {key for key, value in flags.items() if "flagged" in value},
            len(found) < self._PAGE,
        )

    def fetch(self, folder: str, ids: list[str]) -> Iterator[dict[str, Any]]:
        def person(value) -> str:
            if not isinstance(value, dict):
                return str(value or "")
            return formataddr((value.get("name") or "", value.get("addr") or ""))

        for message_id in ids:
            item = self.envelopes[message_id]
            text = _himalaya(
                "read", self.account, "message", "read", "--preview", "--folder", folder, message_id,
            ).decode("utf-8", "replace").strip()
            try:
                date = datetime.fromisoformat(str(item.get("date"))).astimezone(timezone.utc)
            except ValueError:
                date = datetime.now(timezone.utc)
            name = self.account.get("username") or self.account.get("name") or "default"
            yield {
                "remote_id": message_id,
                "rfc_message_id": f"<himalaya-{name}-{folder}-{message_id}@yuos.local>",
                "in_reply_to": "", "references": "",
                "sender": person(item.get("from")), "recipients": person(item.get("to")), "cc": "", "bcc": "",
                "subject": str(item.get("subject") or ""), "body": text, "html": "",
                "date_iso": date.isoformat().replace("+00:00", "Z"), "date_ms": int(date.timestamp() * 1000),
                "attachments": [],
            }

    def has(self, folder: str, message_id: str) -> bool:
        return True

    def find(self, folder: str, rfc_message_id: str) -> str:
        return ""

    def search(self, folder: str, terms: list[str]) -> list[str]:
        return []

    def mark(self, folder: str, ids: list[str], *, unread: bool | None = None, starred: bool | None = None) -> None:
        for flag, wanted in (("seen", None if unread is None else not unread), ("flagged", starred)):
            if wanted is not None:
                _himalaya("flag", self.account, "flag", "add" if wanted else "remove", "--folder", folder, *ids, flag)

    def move(self, folder: str, ids: list[str], target: str) -> None:
        _himalaya("move", self.account, "message", "move", "--folder", folder, target, *ids)

    def delete(self, folder: str, ids: list[str]) -> None:
        if ids:
            _himalaya("delete", self.account, "message", "delete", "--folder", folder, *ids)

    def add(self, folder: str, raw: bytes, rfc_message_id: str, *, draft: bool = False) -> str:
        _himalaya("save", self.account, "message", "save", "--folder", folder, stdin=raw)
        return ""

    def listen(self, folder: str) -> None:
        pass

    def wait(self, seconds: float) -> None:
        time.sleep(min(seconds, 120))


def unsubscribe(account: dict[str, Any], link: str) -> None:
    """Leave a mailing list the way its sender offers."""
    if link.startswith("post "):
        html_mail.post_form(link.removeprefix("post "), {"List-Unsubscribe": "One-Click"})
        return
    parts = urllib.parse.urlsplit(link)
    fields = dict(urllib.parse.parse_qsl(parts.query))
    subject = fields.get("subject") or "unsubscribe"
    _, message = build_rfc822_message(
        sender=sender_header(account), to=urllib.parse.unquote(parts.path), subject=" ".join(subject.split()),
        body=fields.get("body") or subject,
    )
    send_remote(account, to_wire(message))


# ---------------------------------------------------------------------------
# System accounts (Google and Microsoft)
# ---------------------------------------------------------------------------


def _urlsafe(raw: bytes) -> str:
    return base64.urlsafe_b64encode(raw).decode("ascii")


def _yu_bin() -> str:
    return (
        os.environ.get("YUOS_BIN")
        or os.environ.get("YUOS_KERNEL_BIN")
        or shutil.which("yu")
        or "/usr/local/bin/yu"
    )


def _refresh_oauth_token(provider: str, namespace: str = "default") -> bool:
    result = subprocess.run(
        [_yu_bin(), "credential", "oauth-refresh", provider, "--namespace", namespace],
        check=False,
        capture_output=True,
        text=True,
        timeout=20,
        env=scrub_env(),
    )
    return result.returncode == 0


def _oauth_access_token(backend: str, *, allow_refresh: bool = True) -> str:
    provider, cred_name = _OAUTH_PROVIDER_MAP[backend]
    token, err = load_credential(cred_name, namespace="default")
    if token:
        return token
    if allow_refresh and _refresh_oauth_token(provider):
        token, err = load_credential(cred_name, namespace="default")
        if token:
            return token
    raise RuntimeError(localized(
        "{provider} account is not signed in ({reason})",
        provider=provider.title(), reason=err or localized("missing OAuth token"),
    ))


def oauth_status(provider: str) -> dict[str, bool]:
    norm = "google" if provider in ("google", "gmail") else "microsoft"
    token_name = "GOOGLE_ACCESS_TOKEN" if norm == "google" else "MICROSOFT_ACCESS_TOKEN"
    client_name = "GOOGLE_CLIENT_ID" if norm == "google" else "MICROSOFT_CLIENT_ID"
    token, _ = load_credential(token_name, namespace="default")
    client_id, _ = load_credential(client_name, namespace="default")
    env_client = os.environ.get(
        "YUOS_GOOGLE_OAUTH_CLIENT_ID" if norm == "google" else "YUOS_MICROSOFT_OAUTH_CLIENT_ID"
    )
    return {
        "signed_in": bool(token),
        "client_configured": bool(client_id or env_client),
    }


def store_oauth_client_config(
    provider: str,
    *,
    client_id: str,
    client_secret: str = "",
    tenant_id: str = "",
) -> None:
    norm = "google" if provider in ("google", "gmail") else "microsoft"
    items: list[tuple[str, str]] = []
    if norm == "google":
        if client_id.strip():
            items.append(("GOOGLE_CLIENT_ID", client_id.strip()))
        if client_secret.strip():
            items.append(("GOOGLE_CLIENT_SECRET", client_secret.strip()))
    else:
        if client_id.strip():
            items.append(("MICROSOFT_CLIENT_ID", client_id.strip()))
        if tenant_id.strip():
            items.append(("MICROSOFT_TENANT_ID", tenant_id.strip()))
    env = scrub_env()
    for name, value in items:
        proc = subprocess.run(
            [_yu_bin(), "credential", "store", name, "--namespace", "default", "--value", value],
            check=False,
            capture_output=True,
            text=True,
            timeout=15,
            env=env,
        )
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout or "").strip() or f"exit {proc.returncode}"
            raise RuntimeError(f"Failed to store {name}: {detail}")


def run_oauth_login(provider: str, *, on_output: Any = None) -> dict[str, Any]:
    norm = "google" if provider in ("google", "gmail") else "microsoft"
    env = scrub_env()
    # Strip App context so `yu credential oauth-login` runs as the logged-in user's CLI session.
    for key in list(env):
        if key.startswith("YUOS_APP_") or key in ("YUOS_SESSION", "YUOS_COMMAND"):
            env.pop(key, None)
    for key in ("WAYLAND_DISPLAY", "DISPLAY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "BROWSER"):
        if os.environ.get(key):
            env[key] = os.environ[key]
    proc = subprocess.Popen(
        [_yu_bin(), "credential", "oauth-login", norm, "--namespace", "default", "--timeout", "180"],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    stderr_lines: list[str] = []
    if proc.stderr is not None:
        for line in proc.stderr:
            stripped = line.strip()
            if stripped:
                stderr_lines.append(stripped)
                if on_output is not None:
                    on_output(stripped)
    stdout = proc.stdout.read() if proc.stdout is not None else ""
    code = proc.wait()
    if code != 0:
        detail = ""
        for raw in (stdout.strip(), "\n".join(stderr_lines)):
            if not raw:
                continue
            try:
                parsed = json.loads(raw)
                if isinstance(parsed, dict) and parsed.get("error"):
                    detail = str(parsed["error"])
                    break
            except ValueError:
                detail = raw.splitlines()[-1]
                break
        raise RuntimeError(localized(
            "{provider} OAuth login failed: {error}",
            provider=norm.title(), error=detail or localized("exit {code}", code=code),
        ))
    try:
        return json.loads(stdout) if stdout.strip() else {"authorized": True}
    except ValueError:
        return {"authorized": True}


def _oauth_json(
    backend: str,
    method: str,
    url: str,
    body: dict[str, Any] | None = None,
) -> dict[str, Any]:
    data = _oauth_bytes(backend, method, url, body)
    return json.loads(data.decode("utf-8")) if data else {}


def _oauth_bytes(
    backend: str,
    method: str,
    url: str,
    body: dict[str, Any] | bytes | None = None,
) -> bytes:
    """Call the service. ``bytes`` are a base64 message in the form Microsoft Graph takes."""
    provider, _ = _OAUTH_PROVIDER_MAP[backend]
    raw_body = json.dumps(body).encode("utf-8") if isinstance(body, dict) else body
    last_error: Exception | None = None

    for attempt in range(2):
        token = _oauth_access_token(backend, allow_refresh=(attempt == 0))
        headers = {
            "Authorization": f"Bearer {token}",
            "Accept": "application/json",
        }
        if raw_body is not None:
            headers["Content-Type"] = "application/json" if isinstance(body, dict) else "text/plain"
        req = urllib.request.Request(url, data=raw_body, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=_TIMEOUT_S) as resp:
                return resp.read()
        except urllib.error.HTTPError as err:
            if err.code == 401 and attempt == 0 and _refresh_oauth_token(provider):
                continue
            detail = err.read().decode("utf-8", errors="replace").strip()[:300]
            if err.code == 404:
                raise FileNotFoundError(localized("the message or folder no longer exists on the server")) from err
            if err.code == 403 and "insufficient" in detail.lower():
                raise PermissionError(localized(
                    "This sign-in can only read and send. Add the account with an app password to organize its mail."
                )) from err
            if err.code in (429, 503):
                raise TryAgain(f"{backend} API HTTP {err.code}: {detail}") from err
            last_error = RuntimeError(f"{backend} API HTTP {err.code}: {detail}")
            break
        except urllib.error.URLError as err:
            raise TryAgain(
                localized("{backend} API request failed: {error}", backend=backend.title(), error=err.reason)
            ) from err
        except Exception as err:
            last_error = RuntimeError(
                localized("{backend} API request failed: {error}", backend=backend.title(), error=err)
            )
            break

    raise last_error or RuntimeError(f"{backend} API request failed")


def fetch_oauth_profile(backend: str) -> tuple[str, str]:
    if backend in ("gmail", "google"):
        data = _oauth_json("gmail", "GET", f"{_GMAIL_API}/profile")
        addr = str(data.get("emailAddress") or "").strip()
        if not addr:
            raise RuntimeError(localized("Could not read Gmail address from Google profile"))
        return addr, addr.split("@", 1)[0]
    data = _oauth_json("outlook", "GET", _GRAPH_API)
    addr = str(data.get("mail") or data.get("userPrincipalName") or "").strip()
    name = str(data.get("displayName") or "").strip() or addr.split("@", 1)[0]
    if not addr:
        raise RuntimeError(localized("Could not read email address from Microsoft profile"))
    return addr, name
