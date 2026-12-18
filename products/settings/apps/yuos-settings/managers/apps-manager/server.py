from yuos_sdk.mcp import App

from main import install, installed, search, uninstall


app = App.from_manifest()


@app.tool("apps-manager.list")
def apps_list() -> dict:
    return installed()


@app.tool("apps-manager.search")
def apps_search(query: str, limit: int = 10) -> dict:
    return search(query, limit)


@app.tool("apps-manager.install")
def apps_install(source: str, id: str, scope: str = "system", remote: str = "flathub") -> dict:
    return install(source, id, scope, remote)


@app.tool("apps-manager.uninstall")
def apps_uninstall(source: str, id: str, scope: str = "system") -> dict:
    return uninstall(source, id, scope)


if __name__ == "__main__":
    app.serve()
