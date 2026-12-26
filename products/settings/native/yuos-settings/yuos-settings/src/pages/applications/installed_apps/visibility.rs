// SPDX-License-Identifier: GPL-3.0-only

//! Which launcher rows the installed-apps list shows. This is presentation
//! only: a row being listed, or not, says nothing about who owns it or whether
//! it may be removed. The broker decides that.

use std::collections::HashMap;

/// Where a launcher was deployed. The same desktop ID in two scopes is two
/// deployments, and neither overrides the other.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Scope {
    Desktop,
    FlatpakUser,
    FlatpakSystem,
}

/// What the caller already read from one desktop entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry<'a> {
    /// Compared exactly. An entry with an empty ID is never shown.
    pub desktop_id: &'a str,
    pub scope: Scope,
    /// Lookup precedence within one scope: the lower rank wins.
    pub rank: usize,
    pub hidden: bool,
    pub no_display: bool,
    pub launchable: bool,
}

/// Indices into `entries` of the rows to show, in input order.
///
/// Overriding is settled first, by `(scope, desktop_id)` alone; equal ranks go
/// to the earlier entry. Only then is the winner filtered, so a winner that is
/// hidden or cannot be launched also masks the entries it overrides. Display
/// names, packages and paths are never used to guess that two rows are one app.
pub(crate) fn visible(entries: &[Entry<'_>]) -> Vec<usize> {
    let mut winners: HashMap<(Scope, &str), usize> = HashMap::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        if entry.desktop_id.is_empty() {
            continue;
        }
        let winner = winners
            .entry((entry.scope, entry.desktop_id))
            .or_insert(index);
        if entry.rank < entries[*winner].rank {
            *winner = index;
        }
    }
    entries
        .iter()
        .enumerate()
        .filter(|&(index, entry)| {
            winners.get(&(entry.scope, entry.desktop_id)) == Some(&index)
                && !entry.hidden
                && !entry.no_display
                && entry.launchable
        })
        .map(|(index, _)| index)
        .collect()
}
