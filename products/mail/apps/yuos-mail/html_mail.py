"""HTML message bodies: readable text and the images they refer to."""

from __future__ import annotations

import base64
from concurrent.futures import ThreadPoolExecutor
from html import escape, unescape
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


_TOKEN = re.compile(
    r"<!--.*?-->|<(style|script|title|template|svg)\b.*?</\1\s*>|<(?:[^<>\"']|\"[^\"]*\"|'[^']*')*>", re.IGNORECASE | re.DOTALL
)
_TAG = re.compile(r"<(/?)([a-z][a-z0-9]*)", re.IGNORECASE)
# Tags inside a sentence. Every other tag ends it.
_INLINE = {
    "a", "abbr", "b", "bdi", "cite", "code", "del", "em", "font", "i", "ins", "label", "mark", "q", "s", "small", "span",
    "strike", "strong", "sub", "sup", "time", "tt", "u", "wbr",
}


class Sentences:
    """The texts of an HTML message, to put other words into the same layout.

    A text is a run of words between two blocks. Tags within it stand as ``<1>``
    and ``</1>``, so a translation can put them where they belong.
    """

    def __init__(self, html: str) -> None:
        # Strings to keep, and numbers of texts between them.
        self._parts: list[str | int] = []
        self.texts: list[str] = []
        self._own: list[str] = []
        self._tags: list[dict[str, str]] = []
        run: list[tuple[str, str]] = []
        at = 0
        for token in _TOKEN.finditer(html):
            run.append(("", html[at:token.start()]))
            at = token.end()
            tag = _TAG.match(token[0])
            if tag and tag[2].lower() in _INLINE:
                run.append((tag[1] + tag[2].lower(), token[0]))
            else:
                self._close(run)
                run = []
                self._parts.append(token[0])
        run.append(("", html[at:]))
        self._close(run)

    def _close(self, run: list[tuple[str, str]]) -> None:
        run = [item for item in run if item[1]]
        partner: dict[int, int] = {}
        opened: list[int] = []
        for index, (tag, _) in enumerate(run):
            if tag.startswith("/"):
                if opened and run[opened[-1]][0] == tag[1:]:
                    partner[index] = opened.pop()
                    partner[partner[index]] = index
            elif tag and tag != "wbr":
                opened.append(index)
        # Tags around all of the words stay outside the text.
        first, last = 0, len(run) - 1
        while first <= last:
            for index in (first, last):
                tag, content = run[index]
                if index not in partner and (tag or not unescape(content).strip()):
                    break
            else:
                if partner.get(first) != last:
                    break
                first, last = first + 1, last - 1
                continue
            first, last = (first + 1, last) if index == first else (first, last - 1)
        inner = run[first:last + 1]
        if not re.search(r"[^\W\d_]", "".join(unescape(content) for tag, content in inner if not tag)):
            first, last, inner = len(run), len(run), []
        self._parts += [content for _, content in run[:first]]
        if inner:
            tags, text = {}, ""
            for index, (tag, content) in enumerate(inner, first):
                if tag:
                    number = min(index, partner.get(index, index)) - first + 1
                    mark = f"</{number}>" if tag.startswith("/") else f"<{number}>"
                    tags[mark] = content
                    text += mark
                else:
                    text += re.sub(r"\s+", " ", unescape(content))
            self._parts.append(len(self.texts))
            self.texts.append(text.strip())
            self._own.append("".join(content for _, content in inner))
            self._tags.append(tags)
        self._parts += [content for _, content in run[last + 1:]]

    def _filled(self, index: int, text: str) -> str:
        tags = self._tags[index]
        pieces = re.split(r"(</?\d+>)", text)
        marks = pieces[1::2]
        html = "".join(tags.get(piece, "") if at % 2 else escape(piece, quote=False) for at, piece in enumerate(pieces))
        if sorted(marks) == sorted(tags) and _nested(marks):
            return html
        # The tags came back in disorder. Without them the words still read well.
        return "".join(escape(piece, quote=False) for piece in pieces[::2])

    def replaced(self, texts: dict[int, str]) -> str:
        """The message with some of its texts exchanged."""
        return "".join(
            part if isinstance(part, str) else self._filled(part, texts[part]) if part in texts else self._own[part]
            for part in self._parts
        )


def _nested(marks: list[str]) -> bool:
    """Whether what opens last closes first."""
    opened: list[str] = []
    for mark in marks:
        if not mark.startswith("</"):
            opened.append(mark[1:])
        elif not opened or opened.pop() != mark[2:]:
            return False
    return not opened


_QUOTE = re.compile(
    r"<(?:div|blockquote|table|hr|p)\b[^<>]{0,2000}?(?:gmail_quote|gmail_extra|yahoo_quoted|moz-cite-prefix|OutlookMessageHeader|protonmail_quote"
    r"|divRplyFwdMsg|appendonsend|stopSpelling|isReplyContent|isForwardContent|ntes-mailmaster-quote|type=[\"']?cite)"
    r"|<(?:div|p)\b[^<>]{0,2000}>(?:\s|&nbsp;|<[^<>]{0,500}>){0,40}-{4,}(?:\s|&nbsp;)*(?:原始邮件|Original(?: Message)?|回复的原邮件|转发邮件信息)(?:\s|&nbsp;)*-{4,}",
    re.IGNORECASE,
)


def quote_at(html: str) -> int | None:
    """Where the message starts to repeat the one it answers. Nothing when it answers below the quote."""
    found = _QUOTE.search(html)
    return found.start() if found and to_text(html[:found.start()]) else None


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
