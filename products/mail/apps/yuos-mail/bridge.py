"""One request from the native program to the mail engine: JSON in, JSON out."""

import json
import os
from pathlib import Path
import sys

sys.path[:0] = [
    path
    for path in (str(Path(__file__).resolve().parent), os.environ.get("YUOS_SDK_PYTHON_DIR"), "/usr/lib/yuos/python")
    if path
]

import ai_helpers  # noqa: E402
import home  # noqa: E402
import main  # noqa: E402
import transport  # noqa: E402
import worker  # noqa: E402


def _arguments(values: dict) -> list[str]:
    """Named tool arguments as the engine's command line."""
    arguments = []
    for name, value in values.items():
        flag = f"--{name.replace('_', '-')}"
        if value is True:
            arguments.append(flag)
        elif value is not None and value is not False:
            text = value if isinstance(value, str) else json.dumps(value)
            arguments.append(f"{flag}={text}")
    return arguments


def _tool(name: str, values: dict) -> dict:
    operation = name.partition(".")[2]
    if operation == "widget_unread":
        return main.widget_unread()
    if operation in ai_helpers.HANDLERS:
        return ai_helpers.HANDLERS[operation](**values)
    return main.run(operation, _arguments(values))


def _connect_system_account(provider: str) -> dict:
    """Add the Google or Microsoft account of this computer, signing in first when needed."""
    if not transport.oauth_status(provider)["signed_in"]:
        transport.run_oauth_login(provider)
    backend = "gmail" if provider == "google" else "outlook"
    address, name = transport.fetch_oauth_profile(backend)
    return main.run("accounts", ["--email", address, "--name", name, "--backend", backend])


def _answer(request: dict) -> dict:
    action = request["action"]
    if action == "tool":
        return _tool(request["name"], request["input"])
    if action == "operation":
        return main.run(request["name"], request["arguments"])
    if action == "message":
        return main.message(request["id"])
    if action == "overview":
        return home.overview(request["accounts"])
    if action == "briefing":
        return home.briefing(request["accounts"], request["language"], make=request["make"])
    if action == "finish_todo":
        return home.finish_todo(request["accounts"], request["mail"], request["title"])
    if action == "translated":
        return home.translated(request["id"], request["language"])
    if action == "sort_sender":
        main.sort_sender(request["id"], request["category"])
        return {}
    if action == "settle":
        main.settle(request["id"])
        return {}
    if action == "contacts":
        return {"contacts": main.contacts()}
    if action == "system_accounts":
        return {name: transport.oauth_status(name) for name in ("google", "microsoft")}
    if action == "connect_system_account":
        return _connect_system_account(request["provider"])
    if action == "login_item":
        worker.set_login_item(request["enabled"])
        return {}
    raise ValueError(f"unknown action: {action}")


if __name__ == "__main__":
    if sys.argv[1:] == ["worker"]:
        worker.run()
    else:
        try:
            reply = _answer(json.load(sys.stdin))
        except Exception as error:
            reply = {"error": str(error) or type(error).__name__}
        json.dump(reply, sys.stdout, ensure_ascii=False)
