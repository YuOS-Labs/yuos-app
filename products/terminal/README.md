# Terminal

The `yuos-term` App is [ATerm](https://github.com/xiaoyu-work/ATerm) under the
Yu OS name, together with the MCP tools for terminal actions (`term.*`) and
command execution (`exec.*`): bounded execution, scripts, executable lookup and
background processes.

Type `@` and a space at an empty prompt to ask a question or hand over a task.
The agent sees the recent commands and their output, and asks before it changes
anything. ATerm recognizes Yu OS by itself, answers with the configured system
model through the SDK and hides its own AI settings.

See [MODULE.md](MODULE.md) for implementation boundaries and commands.
