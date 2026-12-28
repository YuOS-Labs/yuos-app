"""Terminal source completeness, its pinned ATerm and the private adapters."""

import json
from pathlib import Path
import tomllib

import pytest
from test_support import load_local_module

PRODUCT = Path(__file__).resolve().parents[1]
ROOT = PRODUCT.parents[1]
NATIVE = PRODUCT / "native/yuos-term"


def test_native_staging_preserves_every_file_and_mode(tmp_path):
    native = load_local_module(ROOT / "tools/stage_native.py", "terminal_native_stage")
    assert native.stage("terminal", tmp_path) == ["yuos-term"]
    for path in NATIVE.rglob("*"):
        relative = path.relative_to(NATIVE)
        if path.is_file():
            assert (tmp_path / "yuos-term" / relative).read_bytes() == path.read_bytes()
            assert (tmp_path / "yuos-term" / relative).stat().st_mode == path.stat().st_mode
    for source, target in [
        ("apps/yuos-term/app.json", "app.json"), ("apps/yuos-term/exec_backend.py", "exec_backend.py"),
    ]:
        assert (tmp_path / "yuos-term" / target).read_bytes() == (PRODUCT / source).read_bytes()


def test_builds_a_pinned_aterm_against_the_sdk_in_this_tree(tmp_path):
    native = load_local_module(ROOT / "tools/native_build.py", "terminal_native_build")
    destination = tmp_path / "terminal"
    native.prepare("terminal", ROOT / "yuos-sdk/rust", destination)
    cargo = tomllib.loads((destination / "Cargo.toml").read_text())
    sdk = {"path": str(ROOT / "yuos-sdk/rust")}
    assert cargo["dependencies"]["yuos-sdk"] == sdk
    assert cargo["patch"]["https://github.com/YuOS-Labs/Yu-OS.git"] == {"yuos-sdk": sdk}
    aterm = cargo["dependencies"]["aterm"]
    assert len(aterm["rev"]) == 40
    lock = tomllib.loads((NATIVE / "Cargo.lock").read_text())
    outside = {package["source"] for package in lock["package"] if package.get("source", "").startswith("git+")}
    assert outside == {f"git+{aterm['git']}?rev={aterm['rev']}#{aterm['rev']}"}


@pytest.mark.parametrize(("operation", "result", "expected"), [
    ("run", {"stdout": "", "stderr": "", "exit_code": 7}, {
        "stdout": "", "stderr": "", "exit_code": 7, "timed_out": False,
    }),
    ("run", {"stdout": "partial", "stderr": "", "exit_code": -15,
             "timed_out": True, "error": "timeout"}, {
        "stdout": "partial", "stderr": "", "exit_code": -15, "timed_out": True,
    }),
    ("which", {"command": "fixture", "error": "not found"}, {
        "program": "fixture", "path": None, "found": False,
    }),
])
def test_private_adapter_preserves_nonzero_timeout_and_missing_shapes(operation, result, expected):
    import ast
    import types
    source = ast.parse((NATIVE / "product_bridge.py").read_text())
    function = next(node for node in source.body if isinstance(node, ast.FunctionDef))
    calls = []
    def command(args):
        calls.append(args)
        return result
    scope = {"backend": types.SimpleNamespace(cmd_run=command, cmd_which=command)}
    exec(compile(ast.Module(body=[function], type_ignores=[]), "<fixture>", "exec"), scope)
    assert scope["dispatch"]({
        "operation": operation,
        "arguments": {"command": "fixture", "arguments": ["--shell", "$(not-executed)"],
                      "timeout_secs": 30, "program": "fixture"},
    }) == expected
    if operation == "run":
        assert calls == [["--timeout", "30", "--", "fixture", "--shell", "$(not-executed)"]]
