// SPDX-License-Identifier: GPL-3.0-only

use super::{SettingsApp, page, section};
use crate::pages::Message;

#[derive(Default)]
pub(super) struct Results {
    pub titles: Vec<page::Entity>,
    pub sections: Vec<(page::Entity, section::Entity)>,
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl Results {
    // Visibility can change after on_enter completes, so filter at render time.
    pub fn visible_sections<'a>(
        &'a self,
        pages: &'a page::Binder<Message>,
    ) -> impl Iterator<Item = (page::Entity, section::Entity)> + 'a {
        self.sections.iter().copied().filter(|&(id, section)| {
            pages.sections[section]
                .show_while
                .as_ref()
                .is_none_or(|visible| visible(pages.page[id].as_ref()))
        })
    }

    pub fn find(pages: &page::Binder<Message>, input: &str) -> Self {
        let query = normalized(input);
        if query.is_empty() {
            return Self::default();
        }

        // Registration order breaks ties. Include containers without content sections.
        let mut exact = Vec::new();
        let mut prefix = Vec::new();
        let mut other = Vec::new();
        for (id, info) in &pages.info {
            let title = normalized(&info.title);
            if title == query {
                exact.push(id);
            } else if title.starts_with(&query) {
                prefix.push(id);
            } else if title.contains(&query) {
                other.push(id);
            }
        }

        // An exact title should not expose unrelated controls from descriptive text.
        let has_exact = !exact.is_empty();
        let mut results = Self {
            titles: exact.into_iter().chain(prefix).chain(other).collect(),
            sections: Vec::new(),
        };
        if has_exact {
            return results;
        }

        // The section matcher takes a regex. Only whitespace is flexible.
        let pattern = query
            .split(' ')
            .map(regex::escape)
            .collect::<Vec<_>>()
            .join(r"\s+");
        if let Ok(rule) = regex::RegexBuilder::new(&pattern)
            .case_insensitive(true)
            .size_limit(64 * 1024)
            .build()
        {
            results.sections = pages
                .search(&rule)
                .filter(|(id, _)| !results.titles.contains(id))
                .collect();
        }
        results
    }
}

impl SettingsApp {
    pub(super) fn search_path(&self, id: page::Entity) -> String {
        let mut path = vec![self.pages.info[id].title.as_str()];
        let mut current = id;
        while let Some(parent) = self.pages.info[current].parent {
            if self.sidebar_entry_for(current) == Some(current) {
                break;
            }
            path.push(&self.pages.info[parent].title);
            current = parent;
        }
        path.reverse();
        path.join(" › ")
    }
}

#[cfg(test)]
mod tests {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/test/unit/search.rs"));
}
