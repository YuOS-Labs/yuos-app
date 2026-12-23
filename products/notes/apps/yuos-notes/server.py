"""MCP tools for Notes, used by the Agent, the Web interface and the phone."""

import inspect
import json

from yuos_sdk.mcp import App, ToolResult

import main as notes


def _bind(name: str, handler) -> None:
    def tool(**arguments):
        try:
            result = handler(**arguments)
        except ValueError as error:
            return ToolResult.error(str(error))
        # An image is large enough that it shouldn't travel twice.
        return ToolResult.text(json.dumps(result)) if name == "image" else ToolResult.structured(result)

    tool.__signature__ = inspect.signature(handler)
    app.tool(f"{notes.APP_ID}.{name}")(tool)


app = App.from_manifest()
for _name, _handler in notes.TOOLS.items():
    _bind(_name, _handler)

if __name__ == "__main__":
    app.serve()
