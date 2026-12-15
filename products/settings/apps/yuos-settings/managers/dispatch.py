"""Dispatch merged *-manager MCP tools for the unified yuos-settings App."""

from __future__ import annotations

import importlib.util
import json
import os
import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent


def dispatch(tool: str, arguments: dict) -> dict:
    manager, sep, _ = tool.partition(".")
    if not sep or not manager.endswith("-manager"):
        raise ValueError(f"unknown settings manager tool: {tool}")
    mdir = _HERE / manager
    manifest = mdir / "manifest.json"
    server_path = mdir / "server.py"
    if not manifest.is_file() or not server_path.is_file():
        raise ValueError(f"missing settings manager backend: {manager}")
    os.environ["YUOS_APP_MANIFEST"] = str(manifest)
    sys.path.insert(0, str(mdir))
    spec = importlib.util.spec_from_file_location("yuos_settings_manager_server", server_path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    entry = module.app._tools.get(tool)
    if entry is None or entry.handler is None:
        raise ValueError(f"unbound settings manager tool: {tool}")
    result = entry.handler(**arguments)
    if hasattr(result, "structured_content") and hasattr(result, "is_error"):
        val = result.structured_content if result.structured_content is not None else {"text": "".join(c.get("text", "") for c in result.content)}
        return {"is_error": bool(result.is_error), "value": val}
    if isinstance(result, dict) and "error" in result:
        return {"is_error": True, "value": result}
    return {"is_error": False, "value": result if isinstance(result, dict) else {"result": result}}


def main() -> None:
    req = json.load(sys.stdin)
    try:
        out = dispatch(req["tool"], req.get("arguments") or {})
    except Exception as exc:
        out = {"is_error": True, "value": {"error": str(exc)}}
    json.dump(out, sys.stdout, ensure_ascii=False)
    sys.stdout.flush()


if __name__ == "__main__":
    main()
