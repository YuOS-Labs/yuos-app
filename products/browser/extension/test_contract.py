"""Retain the attached-browser extension's manifest and source inputs."""

import json
from pathlib import Path
import subprocess

import pytest


ROOT = Path(__file__).parent


def test_extension_identity_permissions_and_resources_are_preserved():
    manifest = json.loads((ROOT / "manifest.json").read_text())
    app = json.loads((ROOT.parent / "apps/yuos-browser/app.json").read_text())
    assert manifest["manifest_version"] == 3
    assert manifest["version"] == app["version"]
    assert manifest["permissions"] == [
        "tabs", "scripting", "activeTab", "nativeMessaging", "sidePanel", "storage", "tabGroups", "debugger",
    ]
    assert manifest["host_permissions"] == ["<all_urls>"]
    assert (ROOT / manifest["background"]["service_worker"]).is_file()
    assert "default_popup" not in manifest["action"]
    assert (ROOT / manifest["side_panel"]["default_path"]).is_file()
    assert (ROOT / "_locales" / manifest["default_locale"] / "messages.json").is_file()
    for script in manifest["content_scripts"]:
        # Page control stays in the top frame; logins are often in an iframe.
        assert script["all_frames"] is (script["js"] == ["passwords.js"])
        for resource in script["js"]:
            assert (ROOT / resource).is_file()
    assert (ROOT / "popup.js").is_file()


@pytest.mark.parametrize("script", ["background.js", "content.js", "passwords.js", "popup.js"])
def test_extension_javascript_parses(script):
    subprocess.run(["node", "--check", str(ROOT / script)], check=True, timeout=20)
