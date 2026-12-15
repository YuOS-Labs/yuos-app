"""Four native tools bound to the embedded shared product implementation."""

from yuos_sdk.mcp import App


def _native_limit(value: int, maximum: int) -> int:
    if type(value) is not int:
        raise ValueError("limit must be an integer")
    return max(1, min(value, maximum))


app = App.from_manifest(os.environ["YUOS_APP_MANIFEST"])


@app.tool("launcher.find")
def launcher_find(query: str, limit: int = 10) -> dict[str, object]:
    return find(query, _native_limit(limit, 50))


@app.tool("launcher.list")
def launcher_list(
    include_no_display: bool = False,
    include_hidden: bool = False,
) -> dict[str, object]:
    return list_apps(include_no_display=include_no_display, include_hidden=include_hidden)


@app.tool("launcher.open")
def launcher_open(
    app_id: str,
    extras: list[str] | None = None,
    uri: list[str] | None = None,
    path: list[str] | None = None,
) -> dict[str, object]:
    if uri or path:
        return open_app(app_id, uri, path)
    return open_extras(app_id, extras)


@app.tool("launcher.recent")
def launcher_recent(limit: int = 20) -> dict[str, object]:
    return recent(_native_limit(limit, 200))


@app.tool("launcher.is-running")
def launcher_is_running(app_id: str) -> dict[str, object]:
    return is_running(app_id)


if __name__ == "__main__":
    app.serve()
