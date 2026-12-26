// SPDX-License-Identifier: GPL-3.0-only

use super::*;

struct TestPage(&'static str);

impl page::Page<Message> for TestPage {
    fn info(&self) -> page::Info {
        page::Info::new(self.0, "").title(self.0)
    }
}

#[test]
fn localized_page_titles_match_without_sections_in_rank_order() {
    let mut pages = page::Binder::default();
    let language = pages.register_page(TestPage("语言模型"));
    let models = pages.register_page(TestPage("模型"));
    let service = pages.register_page(TestPage("模型服务"));
    let update = pages.register_page(TestPage("System Updates"));
    let storage = pages.register_page(TestPage("Storage"));
    assert_eq!(
        Results::find(&pages, "模型").titles,
        [models, service, language]
    );
    assert_eq!(
        Results::find(&pages, "  SYSTEM   updates ").titles,
        [update]
    );
    assert_eq!(Results::find(&pages, "storage").titles, [storage]);
    assert!(Results::find(&pages, "systemupdates").titles.is_empty());
}

#[test]
fn exact_title_wins_over_unrelated_controls_and_misses_are_empty() {
    let mut pages = page::Binder::default();
    let wallpaper = pages.register_page(TestPage("Wallpaper"));
    let sound = pages.register_page(TestPage("Sound"));
    let audio = pages
        .sections
        .insert(page::Section::default().title("Video sound"));
    pages.content.insert(wallpaper, vec![audio]);
    let found = Results::find(&pages, "sound");
    assert_eq!(found.titles, [sound]);
    assert!(found.sections.is_empty());
    for input in ["soundzzz", "[", ".", "  "] {
        let miss = Results::find(&pages, input);
        assert!(miss.titles.is_empty() && miss.sections.is_empty());
    }
    assert_eq!(
        Results::find(&pages, "video   sound").sections,
        [(wallpaper, audio)]
    );
}

#[test]
fn section_search_is_literal_and_does_not_duplicate_a_title() {
    let mut pages = page::Binder::default();
    let display = pages.register_page(TestPage("Displays"));
    let section = pages
        .sections
        .insert(page::Section::default().title("Display [1]."));
    pages.content.insert(display, vec![section]);
    for query in ["[", ".", "[1]."] {
        assert_eq!(Results::find(&pages, query).sections, [(display, section)]);
    }
    let partial = Results::find(&pages, "displ");
    assert_eq!(partial.titles, [display]);
    assert!(partial.sections.is_empty());
}

#[test]
fn hidden_sections_do_not_prevent_the_empty_state() {
    let mut pages = page::Binder::default();
    let power = pages.register_page(TestPage("Power"));
    let hidden = pages.sections.insert(
        page::Section::default()
            .title("Battery")
            .show_while::<TestPage>(|_| false),
    );
    pages.content.insert(power, vec![hidden]);
    let results = Results::find(&pages, "battery");
    assert!(results.titles.is_empty());
    assert_eq!(results.visible_sections(&pages).count(), 0);
    pages.sections[hidden].show_while = None;
    assert_eq!(results.visible_sections(&pages).count(), 1);
}
