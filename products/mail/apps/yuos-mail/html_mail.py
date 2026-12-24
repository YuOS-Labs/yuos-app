"""HTML message bodies: readable text and the images they refer to."""

from __future__ import annotations

import base64
from concurrent.futures import ThreadPoolExecutor
from html import escape
from html.parser import HTMLParser
import ipaddress
import re
import socket
import urllib.error
import urllib.parse
import urllib.request

MAX_IMAGE_BYTES = 3 * 1024 * 1024
MAX_IMAGES_BYTES = 5 * 1024 * 1024
_IMAGE_TIMEOUT_S = 10
_CSS_URL = re.compile(r"""url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"]*))\s*\)""", re.IGNORECASE)
_HIDDEN = {"head", "style", "script", "title", "template"}
_BLOCKS = {
    "address", "article", "blockquote", "center", "dd", "div", "dl", "dt", "footer", "form",
    "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "ol", "p", "pre",
    "section", "table", "tr", "ul",
}


class _Text(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.parts: list[str] = []
        self._hidden = 0

    def handle_starttag(self, tag, attrs):
        if tag in _HIDDEN:
            self._hidden += 1
        elif tag == "br" or tag in _BLOCKS:
            self.parts.append("\n")
        if tag == "li":
            self.parts.append("• ")
        elif tag in ("td", "th"):
            self.parts.append(" ")

    def handle_endtag(self, tag):
        if tag in _HIDDEN:
            self._hidden = max(0, self._hidden - 1)
        elif tag in _BLOCKS:
            self.parts.append("\n")

    def handle_data(self, data):
        if not self._hidden:
            self.parts.append(re.sub(r"\s+", " ", data))


def to_text(html: str) -> str:
    """The words a reader sees, without styles, scripts, or markup."""
    # A body tag ends the head even when the sender never closed it.
    parser = _Text()
    parser.feed(re.sub(r"<body\b", "</head><body", html, count=1, flags=re.IGNORECASE))
    parser.close()
    # Senders pad previews with invisible characters.
    text = re.sub("[\u00ad\u034f\u200b-\u200f\u2060\ufeff]", "", "".join(parser.parts))
    lines = (re.sub(r"[ \t\u00a0]+", " ", line).strip() for line in text.split("\n"))
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()


def from_text(text: str) -> str:
    """Plain text as HTML with its line breaks."""
    return "<div>" + "<br>".join(escape(line) for line in text.splitlines()) + "</div>"


def fragment(html: str) -> str:
    """A document's styles and body, to place inside another document."""
    styles = "".join(re.findall(r"<style\b.*?</style>", html, flags=re.IGNORECASE | re.DOTALL))
    body = re.search(r"<body\b[^>]*>(.*?)(?:</body>|\Z)", html, flags=re.IGNORECASE | re.DOTALL)
    return styles + body[1] if body else html


class _Images(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.urls: dict[str, None] = {}
        self._style = False

    def _add(self, url):
        url = (url or "").strip()
        if url.startswith("//"):
            url = "https:" + url
        if url.lower().startswith(("cid:", "http://", "https://")):
            self.urls[url] = None

    def _add_css(self, css):
        for groups in _CSS_URL.findall(css or ""):
            self._add(next(filter(None, groups), ""))

    def handle_starttag(self, tag, attrs):
        self._style = tag == "style"
        for name, value in attrs:
            if name == "background" or (name == "src" and tag in ("img", "input")):
                self._add(value)
            elif name == "style":
                self._add_css(value)

    def handle_endtag(self, tag):
        self._style = False

    def handle_data(self, data):
        if self._style:
            self._add_css(data)


def image_urls(html: str) -> list[str]:
    """Image URLs in ``html`` that need content from elsewhere, in document order."""
    parser = _Images()
    parser.feed(html)
    parser.close()
    return list(parser.urls)


def content_id(url: str) -> str | None:
    if not url.lower().startswith("cid:"):
        return None
    return urllib.parse.unquote(url[4:]).strip("<> ")


def _require_public(url: str) -> None:
    """Keep a message from reaching services inside the owner's network."""
    parts = urllib.parse.urlsplit(url)
    if parts.scheme not in ("http", "https") or not parts.hostname:
        raise ValueError("not a web address")
    port = parts.port or (443 if parts.scheme == "https" else 80)
    for *_, address in socket.getaddrinfo(parts.hostname, port, type=socket.SOCK_STREAM):
        if not ipaddress.ip_address(address[0].partition("%")[0]).is_global:
            raise ValueError("the address is not public")


class _PublicRedirects(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        _require_public(newurl)
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def _fetch(url: str) -> tuple[str, bytes] | None:
    try:
        _require_public(url)
        request = urllib.request.Request(
            urllib.parse.quote(url, safe=":/?#[]@!$&'()*+,;=%~"),
            headers={"User-Agent": "Mozilla/5.0", "Accept": "image/*"},
        )
        opener = urllib.request.build_opener(_PublicRedirects)
        with opener.open(request, timeout=_IMAGE_TIMEOUT_S) as response:
            kind = response.headers.get_content_type()
            content = response.read(MAX_IMAGE_BYTES + 1)
    except (OSError, ValueError, urllib.error.URLError):
        return None
    if not kind.startswith("image/") or len(content) > MAX_IMAGE_BYTES:
        return None
    return kind, content


def post_form(url: str, fields: dict[str, str]) -> None:
    """Submit a form that a message offers."""
    _require_public(url)
    request = urllib.request.Request(
        url, data=urllib.parse.urlencode(fields).encode("ascii"), headers={"User-Agent": "Mozilla/5.0"}
    )
    with urllib.request.build_opener(_PublicRedirects).open(request, timeout=_IMAGE_TIMEOUT_S):
        pass


def load_images(html: str, inline: dict[str, tuple[str, bytes]], *, remote: bool) -> list[dict]:
    """Content of the images in ``html``: attached ones, and web ones when ``remote``."""
    urls = image_urls(html)
    web = [url for url in urls if content_id(url) is None] if remote else []
    with ThreadPoolExecutor(8) as pool:
        fetched = dict(zip(web, pool.map(_fetch, web)))
    images, total = [], 0
    for url in urls:
        cid = content_id(url)
        found = inline.get(cid) if cid is not None else fetched.get(url)
        if found is None or total + len(found[1]) > MAX_IMAGES_BYTES:
            continue
        total += len(found[1])
        images.append({
            "url": url,
            "content_type": found[0],
            "data": base64.b64encode(found[1]).decode("ascii"),
        })
    return images
