"""Unified MCP server for yuos-browser (attached Helium tabs, headless web, and search)."""

from __future__ import annotations

import json
from pathlib import Path

from yuos_sdk.mcp import App, _operation_argv, _tool_result

import attached_main
import search_main
import web_main

_HERE = Path(__file__).resolve().parent
app = App.from_manifest()


@app.tool("browser-attached.tabs.list")
def browser_tabs_list() -> dict[str, object]:
    return attached_main.tabs_list()


@app.tool("browser-attached.tabs.activate")
def browser_tabs_activate(tab_id: int) -> dict[str, object]:
    return attached_main.tabs_activate(tab_id)


@app.tool("browser-attached.nav.go")
def browser_navigate(tab_id: int, url: str) -> dict[str, object]:
    return attached_main.navigate(tab_id, url)


@app.tool("browser-attached.nav.follow")
def browser_follow_link(tab_id: int, reference: str, page_url: str) -> dict[str, object]:
    return attached_main.follow_link(tab_id, reference, page_url)


@app.tool("browser-attached.dom.query")
def browser_dom_query(tab_id: int, selector: str, page_url: str) -> dict[str, object]:
    return attached_main.dom_query(tab_id, selector, page_url)


@app.tool("browser-attached.dom.click")
def browser_dom_click(tab_id: int, reference: str, page_url: str) -> dict[str, object]:
    return attached_main.dom_click(tab_id, reference, page_url)


@app.tool("browser-attached.dom.fill")
def browser_dom_fill(tab_id: int, reference: str, value: str, page_url: str) -> dict[str, object]:
    return attached_main.dom_fill(tab_id, reference, value, page_url)


@app.tool("browser-attached.dom.press")
def browser_dom_press(tab_id: int, key: str, page_url: str, reference: str | None = None) -> dict[str, object]:
    return attached_main.dom_press(tab_id, key, page_url, reference)


@app.tool("browser-attached.dom.fill_secret")
def browser_dom_fill_secret(tab_id: int, reference: str, value: str, page_url: str) -> dict[str, object]:
    return attached_main.dom_fill_secret(tab_id, reference, value, page_url)


@app.tool("browser-attached.page.snapshot")
def browser_page_snapshot(tab_id: int, page_url: str, kind: str = "ax") -> dict[str, object]:
    return attached_main.page_snapshot(tab_id, page_url, kind)


@app.tool("browser-attached.page.screenshot")
def browser_page_screenshot(tab_id: int, output: str, page_url: str) -> dict[str, object]:
    return attached_main.page_screenshot(tab_id, output, page_url)


@app.tool("browser-attached.eval")
def browser_page_eval(tab_id: int, expr: str, page_url: str) -> dict[str, object]:
    return attached_main.page_eval(tab_id, expr, page_url)


@app.tool("search.web")
def search_web(query: str, max_results: int = 5, engine: str = "auto") -> dict[str, object]:
    return search_main.web(query, max_results, engine)


@app.tool("search.image")
def search_image(query: str, max_results: int = 5, engine: str = "auto") -> dict[str, object]:
    return search_main.image(query, max_results, engine)


_WEB_OPERATIONS = json.loads((_HERE / "web_operations.json").read_text(encoding="utf-8"))


def _run_web(op: str, arguments: dict[str, object]):
    return _tool_result(web_main.run(op, _operation_argv(_WEB_OPERATIONS[op], arguments)))


@app.tool("web.read")
def web_read(
    url: str,
    selector: str | None = None,
    wait: str | None = None,
    timeout: int = 30,
    max_length: int = 50000,
    html: bool = False,
    eval: str | None = None,
    user_agent: str | None = None,
):
    return _run_web("read", {
        "url": url, "selector": selector, "wait": wait, "timeout": timeout,
        "max-length": max_length, "html": html, "eval": eval, "user-agent": user_agent,
    })


@app.tool("web.scrape")
def web_scrape(
    urls: list[str],
    eval: str | None = None,
    concurrency: int = 10,
    timeout: int = 60,
    format: str = "json",
):
    return _run_web("scrape", {
        "urls": urls, "eval": eval, "concurrency": concurrency, "timeout": timeout, "format": format,
    })


@app.tool("web.screenshot")
def web_screenshot(
    url: str,
    output: str,
    width: int = 1280,
    height: int = 720,
    full_page: bool = False,
    timeout: int = 60,
):
    return _run_web("screenshot", {
        "url": url, "output": output, "width": width, "height": height,
        "full-page": full_page, "timeout": timeout,
    })


@app.tool("web.submit")
def web_submit(
    url: str,
    data: str | None = None,
    method: str = "POST",
    timeout: int = 30,
):
    return _run_web("submit", {
        "url": url, "data": data, "method": method, "timeout": timeout,
    })


@app.tool("web.summarize")
def web_summarize(url: str):
    return _run_web("summarize", {"url": url})


if __name__ == "__main__":
    app.serve()
