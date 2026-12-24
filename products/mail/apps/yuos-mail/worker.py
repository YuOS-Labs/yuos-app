"""Background mail: keeps every account in sync while the owner is signed in."""

from __future__ import annotations

import fcntl
import os
from pathlib import Path
import sys
import threading
import time

import main
import transport

FULL_SYNC_S = 15 * 60
IDLE_S = 10 * 60
RETRY_S = 60

_LOGIN_ITEM = """[Desktop Entry]
Type=Application
Name=Email
Name[zh_CN]=邮件
Icon=com.yuos.Mail
Exec=yuos-mail --background
Terminal=false
"""


def _remote_accounts() -> list[dict]:
    with main._mailbox_ro() as conn:
        rows = [dict(row) for row in conn.execute("SELECT * FROM accounts")]
    return [row for row in rows if transport.has_remote(row)]


def _watch(account_id: str) -> None:
    full_at = 0.0
    while True:
        account = next((item for item in _remote_accounts() if item["id"] == account_id), None)
        if account is None:
            return
        full = not full_at or time.monotonic() - full_at > FULL_SYNC_S
        scope = [] if full else ["--folder", "INBOX"]
        try:
            with main.open_mailbox(account) as (mailbox, remotes):
                # Listening starts first, so mail that arrives during the sync is noticed.
                mailbox.listen(remotes["INBOX"])
                if "error" in main.run("sync", ["--account", account_id, *scope]):
                    time.sleep(RETRY_S)
                    continue
                full_at = time.monotonic() if full else full_at
                mailbox.wait(IDLE_S)
        except Exception as error:
            main._note_sync(account_id, str(error))
            time.sleep(RETRY_S)


def _keep_time() -> None:
    """Send letters and bring back messages at their time, and at once when that time changes."""
    mailbox = os.path.join(main._private_directory("mail"), "mailbox.db")
    seen, due = None, None
    while True:
        changed = os.stat(mailbox).st_mtime_ns
        if changed != seen or (due is not None and time.time() * 1000 >= due):
            seen = changed
            try:
                main.send_due()
                main.remind()
                due = main.next_due()
            except Exception as error:
                print(error, file=sys.stderr)
                due = time.time() * 1000 + RETRY_S * 1000
        time.sleep(1)


def run() -> None:
    """Watch every account until none is left. Only one of these runs per owner."""
    lock = os.open(
        os.path.join(main._private_directory("mail-sync"), "worker.lock"), os.O_CREAT | os.O_RDWR, 0o600,
    )
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return
    engine = os.stat(main.__file__).st_mtime_ns
    watched: dict[str, threading.Thread] = {}
    if _remote_accounts():
        threading.Thread(target=_keep_time, daemon=True).start()
    while accounts := _remote_accounts():
        for account in accounts:
            thread = watched.get(account["id"])
            if thread is None or not thread.is_alive():
                watched[account["id"]] = threading.Thread(target=_watch, args=(account["id"],), daemon=True)
                watched[account["id"]].start()
        time.sleep(20)
        if not os.path.exists(main.__file__) or os.stat(main.__file__).st_mtime_ns != engine:
            # An update replaced the program: continue as the new one.
            os.execv(sys.executable, sys.orig_argv)


def set_login_item(enabled: bool) -> None:
    """Start at sign-in once an account exists. The owner can turn it off in Settings."""
    home = os.environ.get("YUOS_OWNER_HOME") or os.path.expanduser("~")
    entry = Path(home, ".config/autostart/com.yuos.Mail.desktop")
    offered = Path(main._private_directory("mail"), "login-item")
    if not enabled:
        entry.unlink(missing_ok=True)
        offered.unlink(missing_ok=True)
    elif not offered.exists():
        entry.parent.mkdir(parents=True, exist_ok=True)
        entry.write_text(_LOGIN_ITEM, encoding="utf-8")
        offered.touch(mode=0o600)
