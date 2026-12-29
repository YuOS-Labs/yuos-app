"""ntfy.sh push-notification gateway.

Outbound-only. ``send`` POSTs a UTF-8 plain-text body to
``<server>/<topic>``. Optional metadata is shipped via headers
that ntfy understands (``Title``, ``Priority``, ``Tags``,
``Click``, ``Markdown``).

Auth modes (mutually exclusive; checked in order):

  1. ``--bearer <token>`` → ``Authorization: Bearer <token>``
  2. ``--basic <user:pass>`` → ``Authorization: Basic <base64>``
  3. Stored ``ntfy_token`` credential / env ``YUOS_NTFY_TOKEN``, only when
     the send target strictly matches the trusted configured server
     (``YUOS_NTFY_SERVER`` env or ``ntfy_server`` credential). The
     per-call ``server`` argument never counts as that configuration,
     and the public default server never receives the stored token.
  4. None (anonymous, only works on public topics)

Requests that carry ``Authorization`` do not follow redirects. Failures
report only the HTTP status or a fixed message, never the remote error
body or exception text, so credentials cannot surface in errors.

Body is sent as ``text/plain; charset=utf-8`` so it works against
both ntfy.sh and self-hosted ntfy servers without going through
the JSON-publish endpoint.

The kernel resolves the server from ``--server``, ``YUOS_NTFY_SERVER``,
or the ``ntfy_server`` credential before launch, falling back to
``https://ntfy.sh``. Topic defaults to ``ntfy_default_topic`` /
``YUOS_NTFY_DEFAULT_TOPIC`` when only the body is supplied.

Stdlib only.
"""

from __future__ import annotations

import base64
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request


from yuos_sdk import credentials
from yuos_sdk.i18n import localized


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Refuse every redirect so credentials stay with the first target."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def _http_request(method: str, url: str, *, headers=None, body=None, timeout: float = 20.0):
    req = urllib.request.Request(url, data=body, headers=dict(headers or {}), method=method)
    if any(str(name).lower() == "authorization" for name in req.headers):
        # urllib would otherwise replay Authorization at the redirect target.
        # A refused redirect surfaces as the 3xx HTTPError itself.
        opener = urllib.request.build_opener(_NoRedirectHandler)
        with opener.open(req, timeout=timeout) as resp:
            return resp.status, dict(resp.headers), resp.read()
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.status, dict(resp.headers), resp.read()


def _parse_gateway_args(args, *, positional=(), value_flags=(), bool_flags=()):
    values = {name: "" for name in positional}
    values.update({name: None for name in value_flags})
    values.update({name: False for name in bool_flags})
    positionals = []
    options = True
    index = 0
    while index < len(args):
        token = str(args[index])
        if options and token == "--":
            options = False
            index += 1
            continue
        if options and token.startswith("--"):
            raw = token[2:]
            name, separator, inline = raw.partition("=")
            if name in bool_flags:
                if separator:
                    normalized = inline.strip().lower()
                    if normalized not in {"1", "true", "yes", "on", "0", "false", "no", "off"}:
                        return None, f"--{name} requires a boolean value"
                    values[name] = normalized in {"1", "true", "yes", "on"}
                else:
                    values[name] = True
                index += 1
                continue
            if name in value_flags:
                if separator:
                    values[name] = inline
                    index += 1
                    continue
                if index + 1 >= len(args) or str(args[index + 1]).startswith("--"):
                    return None, f"--{name} requires a value"
                values[name] = str(args[index + 1])
                index += 2
                continue
            return None, f"unknown flag: --{name}"
        positionals.append(token)
        index += 1
    if len(positionals) > len(positional):
        return None, f"too many positional arguments: {positionals!r}"
    for name, value in zip(positional, positionals):
        values[name] = value
    return values, None


PLATFORM = "ntfy"
USER_AGENT = "YuOSNtfy/0.1.0"
DEFAULT_SERVER = "https://ntfy.sh"
SOFT_LEN = 4000
ALLOWED_PRIORITIES = {"min", "low", "default", "high", "max", "urgent"}
_DEFAULT_PORTS = {"https": 443, "http": 80}
_SERVER_PATTERN = re.compile(
    r"(https?)://([A-Za-z0-9.-]+|\[[0-9A-Fa-f:.]+\])(?::([0-9]{1,5}))?"
    r"((?:/(?:[A-Za-z0-9._~!$&'()*+,;=:@-]|%[0-9A-Fa-f]{2})+)*)/*",
    re.ASCII,
)
_BOUND_TOPIC_PATTERN = re.compile(r"[A-Za-z0-9_-]{1,64}", re.ASCII)


def _load_credential(name: str) -> tuple[str | None, str | None]:
    return credentials.load_credential(name)


def _env_or_credential(env_var: str, cred_name: str) -> str | None:
    val = os.environ.get(env_var)
    if val and val.strip():
        return val.strip()
    cred, _ = _load_credential(cred_name)
    return cred


def _truncate(text: str, limit: int = SOFT_LEN) -> str:
    if len(text) <= limit:
        return text
    return text[: limit - 1] + "\u2026"


def _resolve_topic(topic: str | None) -> str | None:
    if topic and topic.strip():
        return topic.strip()
    return _env_or_credential("YUOS_NTFY_DEFAULT_TOPIC", "ntfy_default_topic")


def _resolve_server(server: str | None) -> str:
    if server and server.strip():
        s = server.strip().rstrip("/")
    else:
        s = DEFAULT_SERVER
    return s


def _normalize_server(server: str | None) -> tuple[str, str, int, str] | None:
    """Return a strict ``(scheme, host, port, path)`` identity, or ``None``.

    Anything that is not a plain ``http(s)://host[:port][/path]`` URL
    (userinfo, query, fragment, dot segments, trailing-dot or non-ASCII
    hosts) has no identity and therefore never matches. Path segments
    may use any RFC 3986 path character and are compared exactly.
    """
    if not isinstance(server, str):
        return None
    match = _SERVER_PATTERN.fullmatch(server.strip())
    if match is None:
        return None
    scheme, host, port_text, path = match.groups()
    host = host.lower()
    if host.startswith(".") or host.endswith(".") or ".." in host:
        return None
    port = int(port_text) if port_text else _DEFAULT_PORTS[scheme]
    if not 1 <= port <= 65535:
        return None
    if any(urllib.parse.unquote(segment) in {".", ".."} for segment in path.split("/")):
        return None
    return scheme, host, port, path


def _stored_token_allowed(resolved_server: str, resolved_topic: str) -> bool:
    """Whether the stored token is bound to this exact send target.

    The binding comes only from trusted configuration, never from the
    server supplied with the current call.
    """
    target = _normalize_server(resolved_server)
    if target is None or target == _normalize_server(DEFAULT_SERVER):
        return False
    if _BOUND_TOPIC_PATTERN.fullmatch(resolved_topic) is None:
        return False
    configured = _normalize_server(
        _env_or_credential("YUOS_NTFY_SERVER", "ntfy_server")
    )
    return configured is not None and configured == target


def _valid_header_value(value: str) -> bool:
    return all(" " <= ch <= "~" for ch in value)


def _resolve_auth_header(
    bearer: str | None,
    basic: str | None,
    *,
    allow_stored_token: bool = False,
) -> str | None:
    if bearer and bearer.strip():
        return f"Bearer {bearer.strip()}"
    if basic and basic.strip():
        token = base64.b64encode(basic.encode("utf-8")).decode("ascii")
        return f"Basic {token}"
    if not allow_stored_token:
        return None
    cred = _env_or_credential("YUOS_NTFY_TOKEN", "ntfy_token")
    if cred:
        return f"Bearer {cred}"
    return None


def _send(
    topic: str | None,
    text: str,
    *,
    title: str | None = None,
    priority: str | None = None,
    tags: str | None = None,
    click: str | None = None,
    markdown: bool = False,
    server: str | None = None,
    bearer: str | None = None,
    basic: str | None = None,
) -> dict:
    if not text or not str(text).strip():
        return {"ok": False, "error": "text required"}
    resolved_topic = _resolve_topic(topic)
    if not resolved_topic:
        return {"ok": False, "error": "topic required"}
    resolved_server = _resolve_server(server)
    if not resolved_server.startswith(("https://", "http://")):
        return {
            "ok": False,
            "error": f"ntfy server must be http(s) URL, got: {resolved_server!r}",
        }

    pri_norm: str | None = None
    if priority is not None:
        pri_norm = str(priority).strip().lower()
        if pri_norm and pri_norm not in ALLOWED_PRIORITIES:
            return {
                "ok": False,
                "error": (
                    f"priority must be one of {sorted(ALLOWED_PRIORITIES)}, "
                    f"got: {priority!r}"
                ),
            }

    body_text = _truncate(str(text)).encode("utf-8")
    headers: dict[str, str] = {
        "Content-Type": "text/plain; charset=utf-8",
        "User-Agent": USER_AGENT,
    }
    if title and str(title).strip():
        headers["Title"] = str(title).strip()
    if pri_norm:
        headers["Priority"] = pri_norm
    if tags and str(tags).strip():
        headers["Tags"] = str(tags).strip()
    if click and str(click).strip():
        headers["Click"] = str(click).strip()
    if markdown:
        headers["Markdown"] = "yes"
    explicit = bool((bearer and bearer.strip()) or (basic and basic.strip()))
    auth = _resolve_auth_header(
        bearer,
        basic,
        allow_stored_token=(
            not explicit and _stored_token_allowed(resolved_server, resolved_topic)
        ),
    )
    if auth:
        if not _valid_header_value(auth):
            return {
                "ok": False,
                "error": localized("The authorization value is not valid."),
            }
        headers["Authorization"] = auth

    url = f"{resolved_server}/{resolved_topic}"
    try:
        status, _, raw_resp = _http_request(
            "POST",
            url,
            headers=headers,
            body=body_text,
            timeout=20,
        )
        raw = raw_resp.decode("utf-8", errors="replace")
        try:
            data = json.loads(raw)
        except json.JSONDecodeError:
            data = {"raw": raw}
        ok = 200 <= status < 300
        return {
            "ok": ok,
            "platform": PLATFORM,
            "server": resolved_server,
            "topic": resolved_topic,
            "status": status,
            "id": data.get("id") if isinstance(data, dict) else None,
            "result": data,
        }
    except urllib.error.HTTPError as e:
        # The remote body and exception text are untrusted and may echo
        # request credentials, so only the status code is reported.
        code = e.code
        e.close()
        return {
            "ok": False,
            "platform": PLATFORM,
            "server": resolved_server,
            "topic": resolved_topic,
            "error": localized("The ntfy server answered with HTTP {code}.", code=code),
        }
    except urllib.error.URLError:
        return {
            "ok": False,
            "platform": PLATFORM,
            "server": resolved_server,
            "topic": resolved_topic,
            "error": localized("Could not reach the ntfy server."),
        }
    except Exception as e:
        denial = getattr(e, "denial", None)
        if denial is not None:
            return {
                "ok": False,
                "platform": PLATFORM,
                "server": resolved_server,
                "topic": resolved_topic,
                "error": "permission denied",
                "denial": denial,
            }
        # Never re-raise: the exception text could carry request details.
        return {
            "ok": False,
            "platform": PLATFORM,
            "server": resolved_server,
            "topic": resolved_topic,
            "error": localized("Could not send the ntfy message."),
        }


def _status(server: str | None = None) -> dict:
    server = _resolve_server(server)
    topic = _env_or_credential("YUOS_NTFY_DEFAULT_TOPIC", "ntfy_default_topic")
    has_token = bool(_env_or_credential("YUOS_NTFY_TOKEN", "ntfy_token"))
    return {
        "ok": True,
        "platform": PLATFORM,
        "running": False,
        "server": server,
        "default_topic": topic,
        "token_configured": has_token,
        "note": (
            "ntfy supports anonymous publish on public topics; "
            "ntfy_token only needed for protected topics."
        ),
    }


def _parse_send_args(args) -> tuple[str | None, str, dict, str | None]:
    flags: dict = {"markdown": False}
    if isinstance(args, dict):
        topic = args.get("topic")
        text = args.get("text", "")
        for k in (
            "title",
            "priority",
            "tags",
            "click",
            "server",
            "bearer",
            "basic",
        ):
            v = args.get(k)
            if v is not None:
                flags[k] = str(v)
        if args.get("markdown"):
            flags["markdown"] = True
        return (
            str(topic) if topic is not None else None,
            str(text or ""),
            flags,
            None,
        )
    if not isinstance(args, list):
        return None, "", flags, "invalid args"
    parsed, error = _parse_gateway_args(
        args,
        positional=("text",),
        value_flags=(
            "topic",
            "title",
            "priority",
            "tags",
            "click",
            "server",
            "bearer",
            "basic",
        ),
        bool_flags=("markdown",),
    )
    if error:
        return None, "", flags, error
    flags.update(
        {
            name: parsed[name]
            for name in ("title", "priority", "tags", "click", "server", "bearer", "basic")
            if parsed[name] is not None
        }
    )
    flags["markdown"] = parsed["markdown"]
    return parsed["topic"], parsed["text"], flags, None


def run(command: str, args):
    if command == "send":
        topic, text, flags, error = _parse_send_args(args)
        if error:
            return {"ok": False, "error": error}
        result = _send(
            topic,
            text,
            title=flags.get("title"),
            priority=flags.get("priority"),
            tags=flags.get("tags"),
            click=flags.get("click"),
            markdown=bool(flags.get("markdown")),
            server=flags.get("server"),
            bearer=flags.get("bearer"),
            basic=flags.get("basic"),
        )
        return result
    if command == "status":
        if isinstance(args, dict):
            return _status(args.get("server"))
        parsed, error = _parse_gateway_args(args, value_flags=("server",))
        if error:
            return {"ok": False, "error": error}
        return _status(parsed["server"])
    return {"ok": False, "error": f"unknown command: {command}"}


from yuos_sdk.app import command as _sdk_command  # noqa: E402
_sdk_command("send")(lambda args, _op="send": run(_op, args))
_sdk_command("status")(lambda args, _op="status": run(_op, args))

if __name__ == "__main__":
    cmd = os.environ.get("YUOS_COMMAND") or (sys.argv[1] if len(sys.argv) > 1 else "")
    raw_args = os.environ.get("YUOS_ARGS_JSON")
    if raw_args:
        parsed_args = json.loads(raw_args)
    else:
        parsed_args = sys.argv[2:]
    print(json.dumps(run(cmd, parsed_args)))
