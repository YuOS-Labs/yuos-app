from yuos_sdk.mcp import App

from main import set_mode, set_wallpaper, status


app = App.from_manifest()


@app.tool("appearance-manager.status")
def appearance_status() -> dict:
    return status()


@app.tool("appearance-manager.mode")
def appearance_mode(mode: str) -> dict:
    return set_mode(mode)


@app.tool("appearance-manager.wallpaper")
def wallpaper(path: str) -> dict:
    return set_wallpaper(path)


if __name__ == "__main__":
    app.serve()
