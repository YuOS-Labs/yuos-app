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
for _op_name, _op_decl in _WEB_OPERATIONS.items():
    def _bind_web(_name=_op_name, _decl=_op_decl):
        def invoke(**arguments):
            return _tool_result(web_main.run(_name, _operation_argv(_decl, arguments)))
        return invoke
    app.tool(f"web.{_op_name}")(_bind_web())


if __name__ == "__main__":
    app.serve()
