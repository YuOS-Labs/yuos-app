// SPDX-License-Identifier: GPL-3.0-only
// Test presentation only. The broker decides what can be removed.
#[path = "../src/pages/applications/installed_apps/visibility.rs"]
mod visibility;

use visibility::{Entry, Scope, visible};

fn row(id: &'static str, scope: Scope, rank: usize) -> Entry<'static> {
    Entry { desktop_id: id, scope, rank, hidden: false, no_display: false, launchable: true }
}

#[test]
fn helium_override() {
    let packaged = row("helium.desktop", Scope::Desktop, 2);
    let custom = row("helium.desktop", Scope::Desktop, 1);
    assert_eq!(visible(&[packaged, custom]), [1]);
    assert_eq!(visible(&[row("x.desktop", Scope::Desktop, 0), row("x.desktop", Scope::Desktop, 2)]), [0]);
}

#[test]
fn same_name_distinct_ids() {
    let a = row("org.alpha.Editor.desktop", Scope::Desktop, 1);
    let b = row("org.beta.Editor.desktop", Scope::Desktop, 1);
    assert_eq!(visible(&[a, b]), [0, 1]);
}

#[test]
fn shared_package_products() {
    let a = row("compound-writer.desktop", Scope::Desktop, 2);
    let b = row("compound-calc.desktop", Scope::Desktop, 2);
    assert_eq!(visible(&[a, b]), [0, 1]);
}

#[test]
fn flatpak_instances() {
    let id = "org.example.App.desktop";
    let rows = [row(id, Scope::FlatpakUser, 0), row(id, Scope::FlatpakSystem, 3),
                row(id, Scope::Desktop, 1), row(id, Scope::FlatpakUser, 4)];
    assert_eq!(visible(&rows), [0, 1, 2]);
}

#[test]
fn hidden_masks_lower_entry() {
    let mut hidden = row("helium.desktop", Scope::Desktop, 0);
    hidden.hidden = true;
    assert!(visible(&[row("helium.desktop", Scope::Desktop, 2), hidden]).is_empty());
    hidden.launchable = false;
    assert!(visible(&[row("helium.desktop", Scope::Desktop, 2), hidden]).is_empty());
}

#[test]
fn no_display_and_unlaunchable() {
    let mut no = row("hidden.desktop", Scope::Desktop, 0);
    no.no_display = true;
    let mut invalid = row("broken.desktop", Scope::Desktop, 1);
    invalid.launchable = false;
    assert!(visible(&[no, row("hidden.desktop", Scope::Desktop, 1), invalid]).is_empty());
}

#[test]
fn unknown_owner_visible() {
    assert_eq!(visible(&[row("unowned.desktop", Scope::Desktop, 0)]), [0]);
}

#[test]
fn stable_order_and_tie() {
    assert!(visible(&[]).is_empty());
    let desktop = || row("z.desktop", Scope::Desktop, 2);
    let a = row("a.desktop", Scope::Desktop, 1);
    assert_eq!(visible(&[desktop(), a, desktop(), row("", Scope::Desktop, 0)]), [0, 1]);
}
