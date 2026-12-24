"""OpenPGP for Mail: a key ring of its own, worked by the system's ``gpg``."""

from __future__ import annotations

import base64
from email.utils import getaddresses
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile

from yuos_sdk import app, kernel
from yuos_sdk.i18n import localized

_AGENT = "default-cache-ttl 0\nmax-cache-ttl 0\nallow-loopback-pinentry\n"


def _home() -> Path:
    return Path(os.environ.get("YUOS_DATA_DIR") or "", "pgp")


def _gpg(*command: str, data: bytes = b"", passphrase: str = "") -> tuple[bytes, str, bool]:
    """Output, status lines and success of one ``gpg`` run."""
    home = _home()
    if not shutil.which("gpg"):
        raise ValueError(localized("GnuPG is not installed"))
    if not home.is_dir():
        home.mkdir(mode=0o700, parents=True)
        (home / "gpg-agent.conf").write_text(_AGENT, encoding="ascii")
    source, sink = os.pipe()
    try:
        os.write(sink, passphrase.encode("utf-8") + b"\n")
        os.close(sink)
        result = subprocess.run(
            [
                "gpg", "--homedir", str(home), "--batch", "--no-tty", "--yes", "--status-fd", "2",
                "--trust-model", "always", "--pinentry-mode", "loopback", "--passphrase-fd", str(source), *command,
            ],
            input=data, capture_output=True, timeout=60, pass_fds=(source,),
            env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "LC_ALL": "C.UTF-8", "HOME": str(home)},
        )
    finally:
        os.close(source)
    return result.stdout, result.stderr.decode("utf-8", "replace"), result.returncode == 0


def _status(log: str) -> list[list[str]]:
    return [line.split()[1:] for line in log.splitlines() if line.startswith("[GNUPG:] ")]


def _failure(log: str) -> str:
    lines = [line.removeprefix("gpg: ") for line in log.splitlines() if line.startswith("gpg: ")]
    return lines[-1] if lines else localized("GnuPG failed")


def _listed(listing: bytes) -> list[dict]:
    """Keys in ``gpg --with-colons`` output."""
    found: list[dict] = []
    for line in listing.decode("utf-8", "replace").splitlines():
        fields = line.split(":")
        if fields[0] in ("pub", "sec"):
            found.append({
                "fingerprint": "", "users": [], "addresses": [], "secret": fields[0] == "sec",
                "usable": fields[1] not in ("e", "r", "i") and "e" in fields[11].lower(),
            })
        elif found and fields[0] == "fpr" and not found[-1]["fingerprint"]:
            found[-1]["fingerprint"] = fields[9]
        elif found and fields[0] == "uid":
            user = fields[9].replace(r"\x3a", ":")
            found[-1]["users"].append(user)
            found[-1]["addresses"] += [address.lower() for _, address in getaddresses([user]) if "@" in address]
    return found


def keys() -> list[dict]:
    """Every key Mail has, the owner's own first."""
    if not _home().is_dir():
        return []
    own = _listed(_gpg("--with-colons", "--list-secret-keys")[0])
    known = {key["fingerprint"] for key in own}
    others = _listed(_gpg("--with-colons", "--list-keys")[0])
    return own + [key for key in others if key["fingerprint"] not in known]


def _key(address: str, *, secret: bool = False) -> dict | None:
    return next((
        key for key in keys()
        if address.lower() in key["addresses"] and key["usable"] and (key["secret"] or not secret)
    ), None)


def own_key(address: str) -> str | None:
    """Fingerprint of the key that signs for an address."""
    key = _key(address, secret=True)
    return key["fingerprint"] if key else None


def check(sender: str, recipients: list[str], *, sign: bool, encrypt: bool) -> None:
    """Fail while the owner still writes, not when the letter goes out."""
    if (sign or encrypt) and own_key(sender) is None:
        raise ValueError(localized("create or import a PGP key for {address} first", address=sender))
    missing = [address for address in recipients if _key(address) is None] if encrypt else []
    if missing:
        raise ValueError(localized("no PGP key of {address} is known", address=", ".join(missing)))


def _secret_name(fingerprint: str) -> str:
    return f"MAIL_PGP_{fingerprint[-16:]}"


def _passphrase(fingerprint: str) -> str:
    try:
        return app.secret(_secret_name(fingerprint), namespace=os.environ["YUOS_APP_ID"])
    except (RuntimeError, kernel.KernelDenied, kernel.KernelUnavailable):
        return ""  # Imported keys may have none.


def create(name: str, address: str) -> str:
    """Make a key for an address and return its fingerprint."""
    if own_key(address):
        raise ValueError(localized("{address} already has a PGP key", address=address))
    passphrase = secrets.token_urlsafe(24)
    clean = "".join(char for char in name if char not in "<>()\r\n\0").strip()
    user = f"{clean} <{address}>" if len(clean) >= 2 else f"<{address}>"
    _, log, done = _gpg("--quick-generate-key", user, "default", "default", "never", passphrase=passphrase)
    made = next((line[2] for line in _status(log) if line[0] == "KEY_CREATED"), "")
    if not done or not made:
        raise ValueError(_failure(log))
    try:
        app.store_secret(_secret_name(made), passphrase)
    except Exception:
        remove(made)
        raise
    return made


def add(content: bytes, passphrase: str = "") -> list[dict]:
    """Add the public or private keys in a file."""
    offered = _listed(_gpg("--with-colons", "--show-keys", data=content)[0])
    if not offered:
        raise ValueError(localized("this file contains no PGP key"))
    _, log, done = _gpg("--import", data=content, passphrase=passphrase)
    if not done and not any(line[0] == "IMPORT_OK" for line in _status(log)):
        raise ValueError(_failure(log))
    for key in offered:
        if not key["secret"]:
            continue
        fingerprint = key["fingerprint"]
        if not _gpg("--local-user", fingerprint, "--detach-sign", data=b"Mail", passphrase=passphrase)[2]:
            remove(fingerprint)
            raise ValueError(localized("the password of this PGP key is wrong"))
        if passphrase:
            app.store_secret(_secret_name(fingerprint), passphrase)
    prints = {key["fingerprint"] for key in offered}
    return [key for key in keys() if key["fingerprint"] in prints]


def export(fingerprint: str) -> bytes:
    """The public key, to give to other people."""
    content, log, _ = _gpg("--armor", "--export", fingerprint)
    if not content:
        raise ValueError(_failure(log))
    return content


def remove(fingerprint: str) -> None:
    _, log, done = _gpg("--delete-secret-and-public-key", fingerprint)
    if not done:
        raise ValueError(_failure(log))
    try:
        app.revoke_secret(_secret_name(fingerprint))
    except (RuntimeError, kernel.KernelDenied, kernel.KernelUnavailable):
        pass  # It had none.


def announcement(address: str) -> str:
    """The Autocrypt header that lets others answer encrypted."""
    fingerprint = own_key(address)
    if not fingerprint:
        return ""
    key = base64.b64encode(_gpg("--export-options", "export-minimal", "--export", fingerprint)[0]).decode("ascii")
    # Short pieces, because a header line has to fold between them.
    return f"addr={address}; keydata= " + " ".join(key[at:at + 64] for at in range(0, len(key), 64))


def learn(address: str, header: str) -> None:
    """Keep the key a sender announced, unless Mail already knows one for them."""
    fields = dict(part.strip().partition("=")[::2] for part in header.split(";") if "=" in part)
    if fields.get("addr", "").strip().lower() != address.lower() or not shutil.which("gpg") or _key(address):
        return
    try:
        content = base64.b64decode("".join(fields.get("keydata", "").split()), validate=True)
    except ValueError:
        return
    offered = _listed(_gpg("--with-colons", "--show-keys", data=content)[0])
    if len(offered) == 1 and not offered[0]["secret"] and address.lower() in offered[0]["addresses"]:
        _gpg("--import-options", "import-minimal", "--import", data=content)


def sign(content: bytes, address: str) -> bytes:
    fingerprint = own_key(address) or ""
    signature, log, done = _gpg(
        "--armor", "--digest-algo", "SHA256", "--local-user", fingerprint, "--detach-sign",
        data=content, passphrase=_passphrase(fingerprint),
    )
    if not done:
        raise ValueError(_failure(log))
    return signature


def encrypt(content: bytes, sender: str, recipients: list[str], hidden: list[str], *, signed: bool) -> bytes:
    """Encrypt for the recipients and for the sender, who keeps a copy."""
    own = own_key(sender) or ""
    command = ["--armor", "--recipient", own]
    for flag, addresses in (("--recipient", recipients), ("--hidden-recipient", hidden)):
        for address in addresses:
            key = _key(address)
            if key is None:
                raise ValueError(localized("no PGP key of {address} is known", address=address))
            command += [flag, key["fingerprint"]]
    if signed:
        command += ["--local-user", own, "--sign"]
    output, log, done = _gpg(*command, "--encrypt", data=content, passphrase=_passphrase(own))
    if not done:
        raise ValueError(_failure(log))
    return output


def _seal(log: str, sender: str) -> set[str]:
    """What a signature proves: ``signed`` by the sender, ``unverified`` or ``invalid``."""
    status = {line[0]: line for line in _status(log)}
    if "BADSIG" in status:
        return {"invalid"}
    if "VALIDSIG" in status and "GOODSIG" in status:
        signer = next((key for key in keys() if key["fingerprint"] == status["VALIDSIG"][-1]), None)
        return {"signed" if signer and sender.lower() in signer["addresses"] else "unverified"}
    return {"unverified"} if {"ERRSIG", "EXPSIG", "EXPKEYSIG", "REVKEYSIG"} & set(status) else set()


def verify(content: bytes, signature: bytes, sender: str) -> set[str]:
    if not shutil.which("gpg"):
        return {"unverified"}
    with tempfile.NamedTemporaryFile() as file:
        file.write(signature)
        file.flush()
        return _seal(_gpg("--verify", file.name, "-", data=content)[1], sender) or {"unverified"}


def decrypt(content: bytes, sender: str) -> tuple[bytes | None, set[str]]:
    """The plain content, or ``None`` when no key of the owner opens it."""
    if shutil.which("gpg"):
        for key in keys():
            if not key["secret"]:
                continue
            plain, log, _ = _gpg("--decrypt", data=content, passphrase=_passphrase(key["fingerprint"]))
            if any(line[0] == "DECRYPTION_OKAY" for line in _status(log)):
                return plain, _seal(log, sender)
    return None, set()
