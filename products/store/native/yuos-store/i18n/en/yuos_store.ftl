app-name = Yu OS Store
yuos-apps = Yu Apps
linux-apps = Linux Apps
linux-system-updates = Linux Apps
yuos-version-pair = Installed: { $current } → Available: { $available }
yuos-update-version = Version { $version }
yuos-catalog-loading = Loading the signed Yu Apps catalog…
yuos-catalog-unavailable = The signed Yu Apps catalog is unavailable: { $error }
yuos-no-apps = No Yu Apps are published for this architecture.
yuos-no-updates = No published Yu App updates were found.
comment = Application store for the Yu OS desktop
keywords = App;Software;Store;Shop;
back = Back
cancel = Cancel
check-for-updates = Check for updates
checking-for-updates = Checking for updates...
close = Close
install = Install
install-as-admin = Install as administrator
no-installed-applications = No installed applications.
no-updates = All installed applications are up to date.
no-results = No results for "{$search}".
ai-search-ask-yu = Ask Yu to find an app for you
ai-search-ask-yu-q = Ask Yu to find an app for "{ $query }"
ai-search-ask-yu-hint = Describe what you want to do — Yu will search the store with AI.
notification-in-progress = Installations and updates are in progress.
open = Open
see-all = See all
uninstall = Uninstall
update = Update
update-all = Update all
place-on-desktop = Place on desktop
place-applet = Place applet
place-applet-desc = Choose where to add the applet before refining its position.
panel = Panel
dock = Dock
place-and-refine = Place and refine
package-requests = Installing
package-request-overlap = An overlapping Root request is unresolved ({$invocation}). Check OS status/recovery; do not replay package effects.
package-request-submitting = An overlapping Root request is being submitted.
package-status-awaiting-approval = Waiting for OS approval
package-status-approval-ready = Approved — continue in Operations
package-status-in-progress = In progress — not confirmed yet
package-status-unconfirmed = Status unknown — check OS status
package-status-failed = Failed — see Operations

# Codec dialog
codec-title = Install additional packages?
codec-header = "{$application}" requires additional packages providing "{$description}".
codec-footer =
    The use of these additional packages may be restricted in some countries.
    You must verify that one of the following is true:
     • These restrictions do not apply in your country of legal residence
     • You have permission to use this software (for example, a patent license)
     • You are using this software for research purposes only
codec-error = There were errors during package installation.
codec-installed = The packages have been installed.
codec-installation-unconfirmed = Root handoff is pending or unconfirmed; codec installation is not successful yet. Check OS status, or close without reporting installation success.

# Progress footer
details = Details
dismiss = Dismiss message
operations-running = {$running} operations running ({$percent}%)...

# Repository add error dialog
repository-add-error-title = Failed to add repository

# Repository remove dialog
repository-remove-title = Remove "{$name}" repository?
repository-remove-body = Removing this repository will { $dependency ->
    [none] delete
    *[other] remove "{$dependency}" and delete
} the following applications and items. They will need to be reinstalled if the repository is added again.
add = Add
adding = Adding...
remove = Remove
removing = Removing...

# Uninstall Dialog
uninstall-app = Uninstall {$name}?
uninstall-app-warning = Uninstalling {$name} will delete its data.
uninstall-app-flatpak-warning = Uninstalling {$name} will keep its documents and data.
uninstall-local-appimage = The App file will be deleted. Documents and settings are kept.
uninstall-local-run = This opens the uninstaller that came with {$name}.
uninstall-local-directory = The App folder and everything in it will be deleted: {$directory}
uninstall-local-leftovers = {$name} came without an uninstaller. It will disappear from the Store and Launchpad, but the files it installed stay on this computer.
delete-app-data = Permanently delete app data

create = Create
work = Work
develop = Develop
learn = Learn
game = Game
relax = Relax
socialize = Socialize
utilities = Utilities
applets = Applets
installed-apps = Installed apps
updates = Updates

## Applets page
enable-applet-sources = Please enable Flathub and Yu OS Flatpak to see available applets.
manage-repositories = Manage repositories

# Explore Pages
editors-choice = Editor's choice
popular-apps = Popular apps
made-for-yuos = Made for Yu OS
new-apps = New apps
recently-updated = Recently updated
development-tools = Development tools
scientific-tools = Scientific tools
productivity-apps = Productivity apps
graphics-and-photography-tools = Graphics & photography tools
social-networking-apps = Social networking apps
games = Games
music-and-video-apps = Music & video apps
apps-for-learning = Apps for learning

# Details Page
addons = Addons
source-installed = {$source} (installed)
source-system = System
source-local = Local installer
developer = Developer
unknown-developer = Unknown developer
app-developers = {$app} Developers
monthly-downloads = Flathub monthly downloads
version = Version {$version}
licenses = Licenses
proprietary = Proprietary
view-more = View more

## App URLs
bug-tracker = Bug tracker
contact = Contact
donation = Donation
faq = FAQ
help = Help
homepage = Homepage
translate = Translate

# Context Pages

## Operations
operations = Operations
no-operations = No operations in history.
pending = Pending
failed = Failed

## Settings
settings = Settings

## Release notes
latest-version = Latest version
release-date = { $month ->
        [1] Jan
        [2] Feb
        [3] Mar
        [4] Apr
        [5] May
        [6] Jun
        [7] Jul
        [8] Aug
        [9] Sep
        [10] Oct
        [11] Nov
       *[12] Dec
    } { $day }, { $year }
no-description = No description available.
system-package-updates = Package updates

## System package names
system-packages = System Packages
flatpak-runtimes = Flatpak Runtimes
system-packages-summary = { $count ->
    [one] { $count } package
   *[other] { $count } packages
}

## Repositories
recommended-flatpak-sources = Recommended Flatpak sources
custom-flatpak-sources = Custom Flatpak sources
import-flatpakrepo = Import .flatpakrepo file to add a custom source
no-custom-flatpak-sources = No custom Flatpak sources
import = Import
no-flatpak = No flatpak support
software-repositories = Software repositories

### Appearance
appearance = Appearance
theme = Theme
match-desktop = Match desktop
dark = Dark
light = Light
search = Search
search-results = {$count} results for "{$search}"
source = Source
version-label = Version
about = About
links = Links
release-notes = Release notes
ask-yu-short = Ask Yu
ask-yu-placeholder = Ask about apps…
ask-yu-send = Send
ask-yu-question-limit = Keep your question to { $limit } characters.
ask-yu-permission-denied = Allow Store to use the chat model in Settings → Applications. { $error }
ask-yu-failed = Ask Yu couldn't reply: { $error }
ask-yu-empty-response = The model returned no reply.
ask-yu-search-limit = The model reached the catalog search limit. Try a more specific question.
ask-yu-invalid-tool = The model requested an unsupported Store action.
categories = Categories
library = Library

## Operations
operation-installing = Installing { $name } from { $source } ({ $percent }%)...
operation-uninstalling = Uninstalling { $name } from { $source } ({ $percent }%)...
operation-updating = Updating { $name } from { $source } ({ $percent }%)...
operation-adding-repositories = Adding repositories { $names } ({ $percent }%)
operation-removing-repositories = Removing repositories { $names } ({ $percent }%)
install-failed = Failed to install { $name } from { $source }
uninstall-failed = Failed to uninstall { $name } from { $source }
update-failed = Failed to update { $name } from { $source }
add-repositories-failed = Failed to add repositories
remove-repositories-failed = Failed to remove repositories
mixed-package-actions = Mixed Debian install/removal cannot be one retained action. Select one action kind at a time; no package request was submitted.
permission-required = This action requires permission ({ $error }). Ask the Agent to explain the request.
inhibit-reason = App Store is performing packaging operations
backend-not-found = backend { $name } not found
package-error = { $details } (code { $code })
unspecified-error = unspecified error
flatpak-replace-failed = failed to rebase { $old } to { $new }: { $error }

## Installation of Yu Apps
package-waiting = Waiting for approval.
package-approved = Approved and ready to continue.
package-installing = Installing…
package-completed = Completed.
package-failed = Failed: { $error }
package-not-applied = Could not complete update.
package-in-progress = In progress…
package-checking = Checking installation status…
package-status-unavailable = Status unavailable: { $error }
package-select-one = Select one Yu App
package-no-version = The official App has no authenticated release version
package-history-full = Store's pending package handoff history is full; query Root completion/recovery for existing requests before submitting more
package-no-data = authenticated App data is unavailable; package intent was not dispatched
package-no-outcome = Root outcome is unavailable
package-not-confirmed = cached intent is not Root completion evidence

## Importing a repository file
flatpak-repo-file = Flatpak repo file
import-unknown-scheme = { $url } has unknown scheme: { $scheme }
import-failed = failed to import repository: { $error }
import-no-file-name = "{ $path }" does not have file stem
import-read-failed = failed to read "{ $path }": { $error }

## .run installers and AppImages
local-run-about = This installer runs its own program on this computer. Install it only if you trust where it came from.
local-appimage-about = The Store keeps its own copy, so you can delete this file after installing.
local-no-apps = Installed. It added no App to open.
local-not-installed = This App is no longer installed.
local-not-finished = The installer did not finish.
local-exit-code = The installer stopped with code { $code }.
local-uninstall-incomplete = The uninstaller closed, but the App is still installed.
