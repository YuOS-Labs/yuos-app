// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use applications::startup_apps;
use cosmic::Application;

// Use the actual picker without starting desktop services or navigating
// (normal navigation persists the owner's last active page).
fn startup_picker() -> SettingsApp {
    let mut pages = page::Binder::default();
    let active_page = pages.register::<startup_apps::Page>().id();
    let picker = pages.page_mut::<startup_apps::Page>().unwrap();
    let _ = picker.update(startup_apps::Message::ShowApplicationSidebar(
        startup_apps::DirectoryType::User,
    ));
    let mut app = SettingsApp {
        active_page,
        active_context_page: None,
        search_loaded: BTreeSet::new(),
        pages,
        config: Config::default(),
        core: Core::default(),
        last_active_page: Box::default(),
        sidebar_width: SIDEBAR_WIDTH,
        width: 1180.0,
        height: 720.0,
        nav_model: nav_bar::Model::default(),
        search_active: false,
        search_id: cosmic::widget::Id::unique(),
        sheet_search_id: cosmic::widget::Id::unique(),
        search_input: String::new(),
        search_results: search::Results::default(),
        user_name: String::new(),
        user_initials: String::new(),
        user_avatar: None,
        device_label: String::new(),
        kernel_label: String::new(),
        os_version: String::new(),
    };
    let focus = app.update(Message::OpenContextDrawer(active_page));
    assert!(focus.units() > 0);
    assert!(app.dialog().is_some());
    app
}

#[test]
fn picker_blocks_sidebar_typing_and_find_until_escape() {
    let mut app = startup_picker();
    let _ = app.update(Message::SearchActivateWith("w".into()));
    let _ = app.on_search();
    let _ = app.update(Message::SearchChanged("word".into()));
    let _ = app.update(Message::SearchSubmit);
    assert!(!app.search_active);
    assert!(app.search_input.is_empty());
    assert!(app.search_loaded.is_empty());
    assert!(app.search_results.titles.is_empty());
    assert!(app.search_results.sections.is_empty());
    let _ = app.update(Message::SheetSearchEscape);
    assert!(app.dialog().is_none());
    let _ = app.update(Message::SearchActivateWith("w".into()));
    assert!(app.search_active);
    assert_eq!(app.search_input, "w");
}

#[test]
fn escape_dismisses_picker_before_clearing_an_existing_sidebar_query() {
    let mut app = startup_picker();
    app.search_active = true;
    app.search_input = "startup".into();
    let _ = app.on_escape();
    assert!(app.dialog().is_none());
    assert!(app.search_active);
    assert_eq!(app.search_input, "startup");
    let _ = app.on_escape();
    assert!(!app.search_active);
    assert!(app.search_input.is_empty());
}
