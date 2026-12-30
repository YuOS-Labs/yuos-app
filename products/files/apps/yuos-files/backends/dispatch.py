"""Dispatch fs.* and docs.* MCP tools for the unified yuos-files App."""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent


def _changed(fs_main, result, path, operation, call_id, entry=None):
    from yuos_sdk import events
    from yuos_sdk.objects import ObjectRefError, format_reference

    # An entry operation reports the entry it acted on; resolving that path
    # again would follow a leaf symlink to its target.
    path = result[entry] if entry else fs_main._abs(path)
    try:
        reference = format_reference({"app_id": "yuos-files", "object_type": "file", "object_id": path})
    except ObjectRefError as error:
        if not entry:
            raise
        # The entry operation already succeeded; an entry that cannot be named
        # by a reference gets no event or artifact rather than a failed call.
        return {**result, "reference_error": str(error), "effects_not_repeated": True, "artifacts": []}
    key = "file-" + hashlib.sha256(
        json.dumps({"operation": operation, "object": reference, "call": call_id}, sort_keys=True).encode()
    ).hexdigest()
    try:
        events.publish("file.changed", key, entity_id=path, payload={"object": reference, "operation": operation})
    except Exception as error:
        result = {**result, "event_error": str(error), "effects_not_repeated": True}
    return {**result, "artifacts": [reference]}


def _plan_call(file_plans, handler, event_type, *args, **kwargs):
    from yuos_sdk import events

    try:
        value = handler(*args, **kwargs)
    except file_plans.PlanError as error:
        return {"is_error": True, "value": {"error": str(error), "code": error.code}}
    except ValueError as error:
        return {"is_error": True, "value": {"error": str(error), "code": "invalid_args"}}
    except OSError as error:
        return {"is_error": True, "value": {"error": f"file plan I/O failed: {error}", "code": "file_plan_io"}}

    if event_type:
        try:
            events.publish(
                event_type,
                "plan-" + value["plan_id"] + "-" + event_type,
                entity_id=value["path"],
                payload={"object": value["reference"]},
            )
        except Exception as error:
            value = {**value, "event_error": str(error), "effects_not_repeated": True}
    return {"is_error": False, "value": value}


def dispatch(tool: str, args: dict, session_id: str, call_id: str) -> dict:
    if tool.startswith("docs."):
        sys.path.insert(0, str(_HERE / "docs"))
        import main as docs_main

        op = tool.removeprefix("docs.")
        if op == "search":
            return {"is_error": False, "value": docs_main.search(args["query"], args.get("max_results", 20))}
        if op == "index":
            return {"is_error": False, "value": docs_main.index()}
        if op == "status":
            return {"is_error": False, "value": docs_main.status()}
        if op == "configure":
            return {"is_error": False, "value": docs_main.configure()}
        raise ValueError(f"unknown docs tool: {tool}")

    sys.path.insert(0, str(_HERE / "fs"))
    import file_plans
    import main as fs_main

    op = tool.split(".", 1)[1] if "." in tool else tool
    if op == "plan_write":
        return _plan_call(file_plans, file_plans.plan_write, "file.plan.created", args["path"], args["content"], args.get("ttl_seconds", 3600))
    if op == "plan_show":
        return _plan_call(file_plans, file_plans.plan_show, None, args["path"], args.get("plan"))
    if op == "plan_apply":
        return _plan_call(file_plans, file_plans.plan_apply, "file.changed", args["path"], args["plan"], args["review"], args["confirm"], session_id=session_id)
    if op == "plan_prune":
        return _plan_call(file_plans, file_plans.plan_prune, None, args["path"], args["confirm"], args.get("keep", 10))
    if op == "ls":
        return {"is_error": False, "value": fs_main.ls(args.get("path", "."))}
    if op == "read":
        return {"is_error": False, "value": fs_main.read(args["path"], args.get("offset", 0), args.get("limit", 1_000_000), args.get("start"), args.get("end"))}
    if op == "write":
        return {"is_error": False, "value": _changed(fs_main, fs_main.write(args["path"], args["content"], session_id=session_id), args["path"], "write", call_id)}
    if op == "rm":
        return {"is_error": False, "value": _changed(fs_main, fs_main.rm(args["path"], session_id=session_id), args["path"], "remove", call_id, "removed")}
    if op == "mkdir":
        return {"is_error": False, "value": _changed(fs_main, fs_main.mkdir(args["path"], session_id=session_id), args["path"], "mkdir", call_id)}
    if op == "stat":
        return {"is_error": False, "value": fs_main.stat(args["path"])}
    if op == "search":
        return {"is_error": False, "value": fs_main.search(args["query"], args.get("path", "/workspace"))}
    if op == "tag":
        return {"is_error": False, "value": _changed(fs_main, fs_main.tag(args["path"], args["tags"], session_id=session_id), args["path"], "tag", call_id)}
    if op == "widget_recent":
        return {"is_error": False, "value": fs_main.widget_recent()}
    if op == "recent":
        return {"is_error": False, "value": fs_main.recent(args.get("n", 10))}
    if op == "rename":
        return {"is_error": False, "value": _changed(fs_main, fs_main.rename(args["src"], args["dst"], session_id=session_id), args["dst"], "rename", call_id, "to")}
    if op == "move":
        return {"is_error": False, "value": _changed(fs_main, fs_main.move(args["src"], args["dst"], session_id=session_id), args["dst"], "move", call_id, "to")}
    if op == "copy":
        return {"is_error": False, "value": _changed(fs_main, fs_main.copy(args["src"], args["dst"], session_id=session_id), args["dst"], "copy", call_id)}
    if op == "read_bytes":
        return {"is_error": False, "value": fs_main.read_bytes(args["path"], args.get("offset", 0), args.get("limit", 4_194_304))}
    if op == "write_bytes":
        return {"is_error": False, "value": _changed(fs_main, fs_main.write_bytes(args["path"], args["content"], session_id=session_id), args["path"], "write_bytes", call_id)}
    raise ValueError(f"unknown fs tool: {tool}")


def main() -> None:
    req = json.load(sys.stdin)
    try:
        out = dispatch(req["tool"], req.get("arguments") or {}, req.get("session_id") or "", req.get("call_id") or "")
    except Exception as exc:
        out = {"is_error": True, "value": {"error": str(exc)}}
    json.dump(out, sys.stdout, ensure_ascii=False)
    sys.stdout.flush()


if __name__ == "__main__":
    main()
