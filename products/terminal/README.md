# Terminal

The `yuos-term` App provides the native terminal UI and MCP tools for terminal
actions (`term.*`) and command execution (`exec.*`). The command tools cover
bounded execution, scripts, executable lookup and background process
management.

Process permissions and sandbox enforcement remain in Yu OS. This source
move does not migrate user data. The native Terminal includes
ATerm's own agent: type `@ ` at the start of a shell command line to ask a
question or perform a task using the current directory and terminal output.
Replies, tool confirmations and questions appear in the same terminal.
Tabs and splits keep separate conversations. AI uses the configured Yu OS
model through the SDK, not Copilot CLI or the system Agent App.

See [MODULE.md](MODULE.md) for implementation boundaries and commands.
