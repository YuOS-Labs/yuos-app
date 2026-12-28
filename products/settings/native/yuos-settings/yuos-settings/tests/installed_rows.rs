// SPDX-License-Identifier: GPL-3.0-only
// Test presentation only. The broker decides what can be removed.
#[path = "../src/pages/applications/installed_apps/rows.rs"]
mod rows;
#[path = "../src/pages/applications/installed_apps/visibility.rs"]
mod visibility;

use std::collections::HashMap;

use rows::{Answer, Launcher, YuApp, block, rows};
use visibility::Scope;

fn launcher(id: &str, name: &str, scope: Scope, rank: usize, package: Option<&str>) -> Launcher {
    Launcher {
        desktop_id: id.to_string(),
        scope,
        rank,
        hidden: false,
        no_display: false,
        launchable: true,
        name: name.to_string(),
        icon: format!("/icons/{rank}/{name}.png"),
        package: package.map(str::to_string),
        flatpak: None,
    }
}

/// A launcher in one of the ordinary desktop directories.
fn desktop(id: &str, name: &str, rank: usize, package: Option<&str>) -> Launcher {
    launcher(id, name, Scope::Desktop, rank, package)
}

/// `/usr/local` ships the desktop's launcher for Helium, `/usr/share` the one
/// of the `helium-bin` package.
fn helium() -> Vec<Launcher> {
    vec![
        desktop("helium.desktop", "Helium", 1, Some("yuos-desktop")),
        desktop("helium.desktop", "Helium", 2, Some("helium-bin")),
    ]
}

fn yu_app(id: &str, name: &str, package: &str) -> YuApp {
    YuApp {
        id: id.to_string(),
        name: name.to_string(),
        package: package.to_string(),
    }
}

fn answers(list: &[(&str, Answer)]) -> HashMap<String, Answer> {
    list.iter()
        .map(|(package, answer)| (package.to_string(), answer.clone()))
        .collect()
}

#[test]
fn helium_is_one_row_that_manages_helium_bin() {
    let listed = rows(&helium(), &[]);
    assert_eq!(listed.len(), 1);
    let row = &listed[0];
    assert_eq!(row.id, "helium.desktop");
    assert_eq!(row.name, "Helium");
    assert_eq!(row.icon, "/icons/1/Helium.png");
    assert_eq!(row.target.as_deref(), Some("helium-bin"));
    assert!(row.also.is_empty());
}

#[test]
fn enumeration_order_does_not_matter() {
    let base = [
        desktop("helium.desktop", "Helium", 1, Some("yuos-desktop")),
        desktop("helium.desktop", "Helium", 2, Some("helium-bin")),
        desktop("notes.desktop", "Notes", 2, Some("notes")),
    ];
    let expected = rows(&base, &[]);
    assert_eq!(expected.len(), 2);
    for swap in 0..base.len() {
        for rotate in 0..base.len() {
            let mut order = base.clone();
            order.swap(0, swap);
            order.rotate_left(rotate);
            assert_eq!(rows(&order, &[]), expected, "swap {swap}, rotate {rotate}");
        }
    }
}

#[test]
fn hidden_user_entry_masks_the_system_entry() {
    let mut hidden = desktop("helium.desktop", "Helium", 0, None);
    hidden.hidden = true;
    let system = desktop("helium.desktop", "Helium", 2, Some("helium-bin"));
    assert!(rows(&[hidden, system], &[]).is_empty());
}

#[test]
fn no_display_entry_is_not_listed() {
    let mut background = desktop("hidden.desktop", "Hidden", 0, Some("hidden"));
    background.no_display = true;
    assert!(rows(&[background], &[]).is_empty());
}

#[test]
fn same_name_distinct_ids_stay_two_rows() {
    let listed = rows(
        &[
            desktop("org.alpha.notes.desktop", "Notes", 2, Some("alpha")),
            desktop("org.beta.notes.desktop", "Notes", 0, None),
        ],
        &[],
    );
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id, "org.alpha.notes.desktop");
    assert_eq!(listed[0].target.as_deref(), Some("alpha"));
    assert_eq!(listed[1].id, "org.beta.notes.desktop");
    assert_eq!(listed[1].target, None);
}

#[test]
fn flatpak_user_and_system_are_two_rows() {
    let id = "org.example.Fixture.desktop";
    let mut user = launcher(id, "Fixture", Scope::FlatpakUser, 0, None);
    let mut system = launcher(id, "Fixture", Scope::FlatpakSystem, 0, None);
    user.flatpak = Some("flatpak:user:org.example.Fixture".to_string());
    system.flatpak = Some("flatpak:system:org.example.Fixture".to_string());
    let mut listed = rows(&[user, system], &[]);
    assert_eq!(listed.len(), 2);
    let user_target = "flatpak:user:org.example.Fixture";
    let system_target = "flatpak:system:org.example.Fixture";
    assert_eq!(listed[0].target.as_deref(), Some(user_target));
    assert_eq!(listed[1].target.as_deref(), Some(system_target));
    block(
        &mut listed,
        &answers(&[(user_target, Answer::Yes), (system_target, Answer::Yes)]),
    );
    assert!(listed.iter().all(|row| row.removable()));
}

#[test]
fn three_apps_in_one_package_list_each_other() {
    let listed = rows(
        &[
            desktop("suite-writer.desktop", "Writer", 2, Some("suite")),
            desktop("suite-calc.desktop", "Calc", 2, Some("suite")),
            desktop("suite-notes.desktop", "Notes", 2, Some("suite")),
        ],
        &[],
    );
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].name, "Calc");
    assert_eq!(listed[0].also, ["Notes", "Writer"]);
    assert_eq!(listed[1].also, ["Calc", "Writer"]);
    assert_eq!(listed[2].also, ["Calc", "Notes"]);
}

#[test]
fn yu_app_without_launcher_gets_a_row() {
    let diagnostics = yu_app("yuos-netdiag", "Network Diagnostics", "yuos-app-netdiag");
    let listed = rows(&[], &[diagnostics]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "yuos-netdiag");
    assert_eq!(listed[0].name, "Network Diagnostics");
    assert_eq!(listed[0].icon, "application-x-executable");
    assert_eq!(listed[0].target.as_deref(), Some("yuos-app-netdiag"));
}

#[test]
fn yu_app_with_launcher_is_not_repeated() {
    let files = desktop("files.desktop", "Files", 2, Some("yuos-app-files"));
    let app = yu_app("yuos-files", "Files", "yuos-app-files");
    let listed = rows(&[files], &[app]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "files.desktop");
    assert_eq!(listed[0].target.as_deref(), Some("yuos-app-files"));
    assert!(
        listed[0].also.is_empty(),
        "an app is not listed beside itself"
    );
}

#[test]
fn yu_app_behind_a_desktop_override_is_not_repeated() {
    let custom = desktop("browser.desktop", "Browser", 1, Some("yuos-desktop"));
    let stock = desktop("browser.desktop", "Browser", 2, Some("yuos-app-browser"));
    let browser = yu_app("yuos-browser", "Browser", "yuos-app-browser");
    let listed = rows(&[custom, stock], &[browser]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].target.as_deref(), Some("yuos-app-browser"));
    assert!(listed[0].also.is_empty());
}

#[test]
fn yu_app_without_window_joins_the_rows_of_its_package() {
    let writer = desktop("suite-writer.desktop", "Writer", 2, Some("suite"));
    let tools = yu_app("yuos-suite-tools", "Suite Tools", "suite");
    let listed = rows(&[writer], &[tools]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Writer");
    assert_eq!(listed[0].also, ["Suite Tools"]);
}

#[test]
fn desktop_override_never_guesses_its_target() {
    let custom = desktop("web.desktop", "Web", 1, Some("yuos-desktop"));
    let unowned = desktop("web.desktop", "Web", 2, None);
    let listed = rows(&[custom.clone(), unowned], &[]);
    assert_eq!(listed[0].target.as_deref(), Some("yuos-desktop"));
    let second = desktop("web.desktop", "Web", 2, Some("second"));
    let third = desktop("web.desktop", "Web", 3, Some("third"));
    let listed = rows(&[custom, second, third], &[]);
    assert_eq!(listed[0].target, None);
}

#[test]
fn unknown_owner_offers_no_uninstall() {
    let manual = desktop("manual.desktop", "Manual", 2, None);
    let mut listed = rows(&[manual], &[]);
    block(&mut listed, &HashMap::new());
    let row = &listed[0];
    assert_eq!(row.target, None);
    assert!(!row.blocked);
    assert!(!row.removable());
}

#[test]
fn unanswered_target_cannot_be_uninstalled() {
    let app = desktop("yes.desktop", "Yes", 0, Some("yes"));
    let mut listed = rows(&[app], &[]);
    block(&mut listed, &HashMap::new());
    assert!(listed[0].blocked);
    assert!(!listed[0].removable());
}

#[test]
fn only_a_yes_offers_uninstall() {
    let package = |name: &str| desktop(name, name, 0, Some(name));
    let mut listed = rows(&[package("yes"), package("no"), package("unanswered")], &[]);
    block(
        &mut listed,
        &answers(&[("yes", Answer::Yes), ("no", Answer::No)]),
    );
    let expected = [("no", true), ("unanswered", true), ("yes", false)];
    assert_eq!(listed.len(), expected.len());
    for (row, (name, blocked)) in listed.iter().zip(expected) {
        assert_eq!(row.target.as_deref(), Some(name));
        assert_eq!(row.blocked, blocked);
        assert_eq!(row.removable(), !blocked);
    }
}

#[test]
fn hidden_yu_app_does_not_come_back_from_its_manifest() {
    let mut hidden = desktop("notes.desktop", "", 0, None);
    hidden.hidden = true;
    let system = desktop("notes.desktop", "Notes", 1, Some("yuos-app-notes"));
    let apps = [yu_app("notes", "Notes", "yuos-app-notes")];
    assert!(rows(&[hidden, system.clone()], &apps).is_empty());
    let mut quiet = system;
    quiet.no_display = true;
    assert!(rows(&[quiet], &apps).is_empty());
}
