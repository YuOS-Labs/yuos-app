type-to-search = Search apps, files, or ask Yu…

category-all = All
category-apps = Apps
category-files = Files
category-content = Content
category-commands = Commands
category-recent = Recent
category-settings = Settings
category-ai = AI

section-apps = Apps
section-settings = Settings
section-files = Files
section-content = Content

action-open = Open
action-open-folder = Open Folder

state-searching = Searching…
state-no-results = No results

ask-yu-ai = Ask Yu AI: { $query }
ask-yu-ai-hint = AI

ai-card-title = Yu AI
ai-card-thinking = Thinking…
ai-exit-status = Yu AI exited with status { $code }
ai-terminated = Yu AI process terminated
ai-start-failed = failed to run yu: { $error }
ai-wait-failed = failed waiting for yu: { $error }

## Preview
folder = Folder
modified-now = Just now
modified-minutes = { $count }m ago
modified-hours = { $count }h ago
modified-days = { $count }d ago

## Labels of the launcher backend
source-local = Local
source-system = System
source-system-wide = { $name } (System)
volume-mute = Toggle Mute
    .desc = Silence and unsilence the default audio sink
volume-up = Volume Up
    .desc = Raise volume 5%
volume-down = Volume Down
    .desc = Lower volume 5%
session-suspend = Suspend
    .desc = Suspend the system
session-power-off = Power off
    .desc = Shut down the system
session-lock = Lock
    .desc = Lock the screen
session-log-out = Log Out
    .desc = Log out to the login screen
session-bios = Enter BIOS
    .desc = Reboot into BIOS
session-restart = Restart
    .desc = Reboot the system
graphics-nvidia = Switch to NVIDIA Graphics
    .desc = Use NVIDIA GPU for display and applications
graphics-compute = Switch to Compute Graphics
    .desc = Use integrated GPU for display; discrete for CUDA / OpenCL
graphics-integrated = Switch to Integrated Graphics
    .desc = Use integrated GPU for display and applications
graphics-hybrid = Switch to Hybrid Graphics
    .desc = Use integrated GPU for display; applications may request discrete
help-documents = Document full-text search (Recoll)
    .desc =
        Syntax: docs <query>
        Example: docs season report 2025
help-recent = Recently-opened document search
    .desc =
        Syntax: recent <filename>
        Example: recent my-document.odt
help-find = File search
    .desc =
        Syntax: find <filename>
        Example: find my-document.odt
help-files = File navigation with tab autocomplete
    .desc =
        Syntax: {"{"} / | ~/ {"}"}
        Example: ~/Documents
help-terminal = Terminal or background commands
    .desc =
        Syntax: {"{"} run | t: | : {"}"} <command>
        Example: run sudo apt update
help-web = Web search
    .desc =
        Syntax: {"{"} ddg | google | ... {"}"} <keywords>
        Example: ddg how to install YuOS
help-calculator = Calculator with unit conversion (uses Qalculate! expressions)
    .desc =
        Syntax: = <expression>
        Example: = 10 J / (196x^2) = 4 kW/s
run-in-terminal = run command in terminal
documents-no-results = docs: no results
documents-no-matches = No matches
documents-error = docs: error
calculator-missing = qalc command is not installed
calculator-manual = Qalculate! Manual
find-missing = fdfind command is not installed
launch-integrated-gpu = Launch Using Integrated Graphics Card
launch-discrete-gpu = Launch Using Discrete Graphics Card
launch-gpu = Launch using { $gpu }
launch-default-gpu = Launch using { $gpu } (default)
web-query = { $site }: { $query }
web-search = Search
web-images = Images
web-maps = Maps
web-news = News
web-open = Open Website
