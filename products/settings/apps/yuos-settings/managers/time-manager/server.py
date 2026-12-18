from yuos_sdk.mcp import App

from main import set_ntp, set_timezone, status


app = App.from_manifest()


@app.tool("time-manager.status")
def time_status() -> dict:
    return status()


@app.tool("time-manager.timezone")
def timezone(timezone: str) -> dict:
    return set_timezone(timezone)


@app.tool("time-manager.ntp")
def ntp(state: str) -> dict:
    return set_ntp(state)


if __name__ == "__main__":
    app.serve()
