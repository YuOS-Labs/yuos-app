"""Private adapter over the canonical Terminal command implementation."""



def dispatch(request):
    operation, arguments = request["operation"], request["arguments"]
    if operation == "run":
        result = backend.cmd_run([
            "--timeout", str(arguments["timeout_secs"]), "--",
            arguments["command"], *arguments["arguments"],
        ])
        if "error" in result and not result.get("timed_out"):
            raise ValueError(result["error"])
        return {
            "stdout": result["stdout"], "stderr": result["stderr"],
            "exit_code": result["exit_code"], "timed_out": result.get("timed_out", False),
        }
    if operation == "which":
        program = arguments["program"]
        result = backend.cmd_which(["--", program])
        if result.get("error") not in (None, "not found"):
            raise ValueError(result["error"])
        return {"program": program, "path": result.get("path"), "found": "path" in result}
    if operation == "exec.run":
        argv = ["--timeout", str(arguments.get("timeout", 300))]
        if arguments.get("shell"):
            argv.append("--shell")
        argv.extend(["--", arguments["command"], *(arguments.get("arguments") or [])])
        return backend.cmd_run(argv)
    if operation == "exec.script":
        argv = ["--lang", str(arguments.get("lang", "bash")), "--timeout", str(arguments.get("timeout", 300))]
        if arguments.get("file"):
            argv.extend(["--file", str(arguments["file"])])
        code = arguments.get("code") or []
        if code:
            argv.append("--")
            argv.extend(code)
        return backend.cmd_script(argv)
    if operation == "exec.which":
        return backend.cmd_which(["--", arguments["name"]])
    if operation == "exec.start":
        return backend.cmd_start(["--", arguments["command"], *(arguments.get("arguments") or [])])
    if operation == "exec.stop":
        return backend.cmd_stop(["--", str(arguments["pid"])])
    if operation == "exec.ps":
        return backend.cmd_ps([])
    raise ValueError("unknown private Terminal operation")


try:
    print(json.dumps(dispatch(json.load(sys.stdin))))
except (PermissionError, OSError, ValueError, TypeError, KeyError) as error:
    print(json.dumps({"error": str(error)}))
    raise SystemExit(1)
