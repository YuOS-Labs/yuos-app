from __future__ import annotations

from pathlib import Path

import pytest

from test_support import load_local_module

attached_main = load_local_module(Path(__file__).with_name("attached_main.py"), "attached_main")


def test_tabs_open_validates_and_opens_canonical_http_url(monkeypatch):
    calls = []

    def request(action, **fields):
        calls.append((action, fields))
        return {"opened_tab_id": 41, "url": "https://example.com/"}

    monkeypatch.setattr(attached_main.browser_bridge, "request", request)

    assert attached_main.tabs_open("HTTPS://Example.COM") == {
        "opened_tab_id": 41,
        "url": "https://example.com/",
    }
    assert calls == [("tabs.create", {"url": "https://Example.COM/"})]


@pytest.mark.parametrize("url", ["file:///etc/passwd", "https://user:pass@example.com/"])
def test_tabs_open_rejects_non_web_urls_before_bridge_call(monkeypatch, url):
    monkeypatch.setattr(
        attached_main.browser_bridge,
        "request",
        lambda *_args, **_kwargs: pytest.fail("invalid URL reached the browser bridge"),
    )

    with pytest.raises(ValueError):
        attached_main.tabs_open(url)


def test_tabs_open_rejects_invalid_bridge_response(monkeypatch):
    monkeypatch.setattr(
        attached_main.browser_bridge,
        "request",
        lambda *_args, **_kwargs: {"opened_tab_id": 0, "url": "https://example.com/"},
    )

    with pytest.raises(RuntimeError, match="opened tab id"):
        attached_main.tabs_open("https://example.com/")
