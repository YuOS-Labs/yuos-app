// Copyright 2023 System76 <info@system76.com>
// SPDX-License-Identifier: GPL-3.0-only

use crate::PageCommands;
use crate::config::Config;
#[cfg(feature = "page-accessibility")]
use crate::pages::accessibility;
#[cfg(feature = "page-agent")]
use crate::pages::agent;
use crate::pages::applications;
use crate::pages::passwords;
#[cfg(feature = "page-bluetooth")]
use crate::pages::bluetooth;
use crate::pages::desktop::{self, appearance};
#[cfg(feature = "page-display")]
use crate::pages::display;
#[cfg(feature = "page-input")]
use crate::pages::input;
#[cfg(feature = "page-networking")]
use crate::pages::networking;
#[cfg(feature = "page-power")]
use crate::pages::power;
#[cfg(feature = "page-sound")]
use crate::pages::sound;
use crate::pages::{general, system, time};
use crate::subscription::desktop_files;
use crate::widget::{icons, scroll_area, search_header, text};
#[cfg(feature = "wayland")]
use cosmic::cctk::{sctk::output::OutputInfo, wayland_client::protocol::wl_output::WlOutput};
use cosmic::{
    Element,
    app::{Core, Task},
    iced::{
        self, Alignment, Length, Subscription,
        event::{self, PlatformSpecific},
        keyboard, window,
    },
    prelude::*,
    surface,
    widget::{
        button, column, container, highlight, icon, id_container, list, mouse_area, nav_bar, row,
        scrollable, segmented_button, settings,
    },
};
#[cfg(feature = "cosmic-comp-config")]
use cosmic_comp_config::CosmicCompConfig;
#[cfg(feature = "wayland")]
use cosmic_panel_config::CosmicPanelConfig;
use yuos_settings_page::{self as page, section};
#[cfg(feature = "wayland")]
use desktop::{
    dock,
    panel::{self, applets_inner, inner as _panel},
};
#[cfg(feature = "wayland")]
use event::wayland;
use page::Entity;
use std::collections::BTreeSet;
use std::{borrow::Cow, str::FromStr};

#[allow(clippy::struct_excessive_bools)]
#[allow(clippy::module_name_repetitions)]
pub struct SettingsApp {
    last_active_page: Box<str>,
    active_page: page::Entity,
    active_context_page: Option<page::Entity>,
    loaded_pages: BTreeSet<page::Entity>,
    config: Config,
    core: Core,
    sidebar_width: f32,
    width: f32,
    height: f32,
    nav_model: nav_bar::Model,
    pages: page::Binder<crate::pages::Message>,
    search_active: bool,
    search_id: cosmic::widget::Id,
    sheet_search_id: cosmic::widget::Id,
    search_input: String,
    search_selections: Vec<(page::Entity, section::Entity)>,
    user_name: String,
    user_initials: String,
    user_avatar: Option<cosmic::widget::image::Handle>,
    device_label: String,
    kernel_label: String,
    os_version: String,
}

const SIDEBAR_WIDTH: f32 = 240.0;
const COMPACT_TOPBAR_WIDTH: f32 = 260.0;
const TOPBAR_HEIGHT: f32 = 64.0;
/// What the way back takes beside the title.
const BACK_WIDTH: f32 = 42.0;
const PAGE_WIDTH: f32 = 700.0;
/// What fades at the edges of what scrolls.
const EDGE: f32 = 10.0;
/// Between the cards of a page.
const SPACING: u16 = 22;
/// Height a sheet needs around its scrolling content.
const SHEET_CHROME: f32 = 228.0;

const SIDEBAR_GROUPS: &[&[&str]] = &[
    &["wifi", "bluetooth", "network-and-wireless", "power"],
    &["general", "accessibility", "appearance", "desktop", "display", "wallpaper"],
    &["agent"],
    &["notifications", "sound"],
    &["lock-screen", "privacy", "users", "passwords"],
    &["online-accounts"],
    &["applications"],
    &["keyboard", "mouse", "touchpad", "printers"],
];

impl SettingsApp {
    fn sidebar_entry_for(&self, page: page::Entity) -> Option<page::Entity> {
        let mut current = Some(page);
        while let Some(id) = current {
            let info = &self.pages.info[id];
            if SIDEBAR_GROUPS.iter().any(|group| group.contains(&info.id.as_ref())) {
                return Some(id);
            }
            current = info.parent;
        }
        None
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let active_entry = self.sidebar_entry_for(self.active_page);

        let ask_yu = button::custom(
            container(yuos_symbol(18.0))
                .width(Length::Fixed(32.0))
                .height(Length::Fixed(32.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .padding(0)
        .class(crate::theme::tool_button())
        .on_press(Message::AskYu);

        let search =
            crate::widget::search_field(&self.search_input, |phrase| {
                if phrase.is_empty() {
                    Message::SearchClear
                } else {
                    Message::SearchChanged(phrase)
                }
            })
            .id(self.search_id.clone())
            .on_submit(|_| Message::SearchSubmit);

        let top = mouse_area(
            container(
                row::with_capacity(2)
                    .push(ask_yu)
                    .push(search)
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(TOPBAR_HEIGHT))
            .padding([0, 12, 0, 8])
            .align_y(Alignment::Center),
        )
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize);

        let mut entries: Vec<Element<'_, Message>> = Vec::with_capacity(32);
        let mut chosen = None;
        for group in SIDEBAR_GROUPS {
            let ids: Vec<_> = group
                .iter()
                .filter_map(|id| self.pages.find_page_by_id(id).map(|(entity, _)| entity))
                .collect();
            if ids.is_empty() {
                continue;
            }
            if !entries.is_empty() {
                entries.push(cosmic::widget::space::vertical().height(9).into());
            }
            for id in ids {
                let selected = Some(id) == active_entry && !self.search_active;
                if selected {
                    chosen = Some((highlight::key(&id), entries.len()));
                }
                entries.push(self.sidebar_entry(id, selected));
            }
        }
        let entries = highlight(
            column::with_children(entries).spacing(1),
            chosen,
            crate::theme::sidebar_highlight,
        );

        let entries = scrollable(container(entries).padding([EDGE, 10.0, EDGE, 10.0]))
            .height(Length::Fill)
            .scrollbar_width(0.0)
            .scroller_width(0.0);
        let edges = column::with_capacity(3)
            .push(edge(true))
            .push(cosmic::widget::space::vertical())
            .push(edge(false));

        let avatar: Element<'_, Message> = if let Some(handle) = &self.user_avatar {
            cosmic::widget::image(handle.clone())
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .content_fit(cosmic::iced::ContentFit::Cover)
                .border_radius(15.0)
                .into()
        } else {
            container(text::caption_heading(self.user_initials.as_str()).size(11.0))
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .class(crate::theme::avatar_badge())
                .into()
        };

        let profile_meta = container(
            column::with_capacity(2)
                .push(
                    text::heading(self.user_name.as_str())
                        .size(12.5)
                        .wrapping(cosmic::iced::core::text::Wrapping::None),
                )
                .push(
                    text::caption(self.device_label.as_str())
                        .size(11.0)
                        .wrapping(cosmic::iced::core::text::Wrapping::None)
                        .class(crate::theme::tertiary_text()),
                )
                .spacing(1),
        )
        .width(Length::Fill)
        .clip(true);

        let footer = button::custom(
            container(
                row::with_capacity(2)
                    .push(avatar)
                    .push(profile_meta)
                    .spacing(10)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(0)
        .class(crate::theme::profile_button())
        .on_press(Message::OpenUsers);

        container(
            row::with_capacity(2)
                .push(
                    column::with_capacity(3)
                        .push(top)
                        .push(cosmic::iced::widget::stack![entries, edges])
                        .push(container(footer).padding(10)),
                )
                .push(cosmic::iced::widget::rule::vertical(1).class(crate::theme::rule())),
        )
        .width(Length::Fixed(self.sidebar_width))
        .height(Length::Fill)
        .clip(true)
        .into()
    }

    fn sidebar_entry(&self, id: page::Entity, selected: bool) -> Element<'_, Message> {
        let info = &self.pages.info[id];
        let label = if selected {
            text::heading(info.title.as_str()).size(13.0)
        } else {
            text::body(info.title.as_str()).size(13.0)
        };
        let content = row::with_capacity(2)
            .push_maybe(icons::page_tile(info.id.as_ref(), 22.0))
            .push(label.wrapping(iced::core::text::Wrapping::None))
            .align_y(Alignment::Center)
            .spacing(10);
        button::custom(
            container(content)
                .width(Length::Fill)
                .height(Length::Fixed(32.0))
                .padding([0, 8])
                .align_y(Alignment::Center),
        )
        .padding(0)
        .width(Length::Fill)
        .selected(selected)
        .class(crate::theme::navigation_button(selected))
        .on_press(Message::SidebarPage(id))
        .into()
    }

    fn topbar(&self) -> Element<'_, Message> {
        let info = &self.pages.info[self.active_page];
        let searching = self.search_active && !self.search_input.is_empty();
        let parent = info.parent.filter(|_| {
            !searching && self.sidebar_entry_for(self.active_page) != Some(self.active_page)
        });
        let title = if searching {
            Cow::from(crate::fl!("search"))
        } else {
            let own = parent.and_then(|_| self.pages.page[self.active_page].title());
            Cow::from(own.unwrap_or(info.title.as_str()))
        };
        let round = crate::widget::round_button::<Message>;

        // The title stands above the cards of the page, and the way back beside it if it fits.
        let pane = self.width - self.sidebar_width;
        let mut left = ((pane - PAGE_WIDTH) / 2.0).max(f32::from(self.page_margin()));
        if parent.is_some() && left > 2.0 * BACK_WIDTH {
            left -= BACK_WIDTH;
        }
        let heading = row::with_capacity(2)
            .push_maybe(parent.map(|parent| round(icons::BACK, 30.0, Message::Page(parent))))
            .push(
                text::title2(title)
                    .size(22.0)
                    .wrapping(iced::core::text::Wrapping::None),
            )
            .spacing(BACK_WIDTH - 30.0)
            .align_y(Alignment::Center);
        let heading = cosmic::widget::appear(
            heading,
            highlight::key(&self.active_page),
            0,
            crate::theme::ground,
        );

        let window_button = |svg: &'static [u8], size: u16, message: Message, close: bool| {
            button::custom(container(icons::drawing(svg, size)).center(Length::Fixed(28.0)))
                .padding(0)
                .class(if close {
                    crate::theme::close_button()
                } else {
                    crate::theme::tool_button()
                })
                .on_press(message)
        };
        let controls = row::with_capacity(5)
            .push(round(
                if cosmic::theme::is_dark() {
                    icons::SUN
                } else {
                    icons::MOON
                },
                30.0,
                Message::ToggleDarkMode,
            ))
            .push(cosmic::widget::space::horizontal().width(6))
            .push(window_button(icons::MINIMIZE, 14, Message::WindowMinimize, false))
            .push(window_button(icons::MAXIMIZE, 12, Message::WindowToggleMaximize, false))
            .push(window_button(icons::CLOSE, 16, Message::WindowClose, true))
            .spacing(2)
            .align_y(Alignment::Center);

        let heading = container(heading)
            .width(Length::Fill)
            .clip(true)
            .padding([0.0, 0.0, 0.0, left]);
        mouse_area(
            container(
                row::with_capacity(2)
                    .push(heading)
                    .push(controls)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(TOPBAR_HEIGHT))
            .align_y(Alignment::Center)
            .padding([0, 14, 0, 0]),
        )
        .on_drag(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize)
        .into()
    }

    /// Between the page and the edges of its pane.
    fn page_margin(&self) -> u16 {
        if self.core.is_condensed() { 16 } else { 32 }
    }

    fn subtask_to_page(&self, cmd: &PageCommands) -> Option<Entity> {
        match cmd {
            #[cfg(feature = "page-accessibility")]
            PageCommands::Accessibility => self.pages.page_id::<accessibility::Page>(),
            #[cfg(feature = "page-accessibility")]
            PageCommands::AccessibilityMagnifier => {
                self.pages.page_id::<accessibility::magnifier::Page>()
            }
            #[cfg(feature = "page-about")]
            PageCommands::About => self.pages.page_id::<system::about::Page>(),
            #[cfg(feature = "page-agent")]
            PageCommands::Agent => self.pages.page_id::<agent::Page>(),
            PageCommands::Appearance { command: _ } => {
                self.pages.page_id::<desktop::appearance::Page>()
            }
            PageCommands::Applications => self.pages.page_id::<applications::Page>(),
            #[cfg(feature = "page-bluetooth")]
            PageCommands::Bluetooth => self.pages.page_id::<bluetooth::Page>(),
            #[cfg(feature = "page-date")]
            PageCommands::DateTime => self.pages.page_id::<time::date::Page>(),
            #[cfg(feature = "page-default-apps")]
            PageCommands::DefaultApps => self.pages.page_id::<applications::default_apps::Page>(),
            PageCommands::Desktop => self.pages.page_id::<desktop::Page>(),
            PageCommands::DesktopIcons => self.pages.page_id::<desktop::icons::Page>(),
            #[cfg(feature = "page-display")]
            PageCommands::Displays => self.pages.page_id::<display::Page>(),
            #[cfg(feature = "wayland")]
            PageCommands::Dock => self.pages.page_id::<desktop::dock::Page>(),
            #[cfg(feature = "wayland")]
            PageCommands::DockApplet => self.pages.page_id::<desktop::dock::applets::Page>(),
            #[cfg(feature = "page-input")]
            PageCommands::Input => self.pages.page_id::<input::keyboard::Page>(),
            #[cfg(feature = "page-input")]
            PageCommands::InputMethod => self.pages.page_id::<input::input_method::Page>(),
            #[cfg(feature = "page-input")]
            PageCommands::Keyboard => self.pages.page_id::<input::keyboard::Page>(),
            #[cfg(feature = "page-legacy-applications")]
            PageCommands::LegacyApplications => self
                .pages
                .page_id::<applications::legacy_applications::Page>(),
            #[cfg(feature = "page-input")]
            PageCommands::Mouse => self.pages.page_id::<input::mouse::Page>(),
            #[cfg(feature = "page-networking")]
            PageCommands::Network => self.pages.page_id::<networking::Page>(),
            PageCommands::Notifications => {
                self.pages.page_id::<system::notifications::Page>()
            }
            #[cfg(feature = "wayland")]
            PageCommands::Panel => self.pages.page_id::<desktop::panel::Page>(),
            #[cfg(feature = "wayland")]
            PageCommands::PanelApplet => {
                self.pages.page_id::<desktop::panel::applets_inner::Page>()
            }
            PageCommands::Passwords => self.pages.page_id::<passwords::Page>(),
            #[cfg(feature = "page-power")]
            PageCommands::Power => self.pages.page_id::<power::Page>(),
            #[cfg(feature = "page-power")]
            PageCommands::DesktopWidgets => self.pages.page_id::<desktop::widgets::Page>(),
            #[cfg(feature = "page-display")]
            PageCommands::NightLight => self.pages.page_id::<display::night_light::Page>(),
            PageCommands::LockScreen => self.pages.page_id::<system::lock_screen::Page>(),
            PageCommands::Motion => self.pages.page_id::<accessibility::motion::Page>(),
            PageCommands::TextSize => self.pages.page_id::<accessibility::text_size::Page>(),
            PageCommands::SystemSounds => self.pages.page_id::<sound::system_sounds::Page>(),
            PageCommands::Backup => self.pages.page_id::<system::backup::Page>(),
            PageCommands::Privacy => self.pages.page_id::<system::privacy::Page>(),
            PageCommands::Sharing => self.pages.page_id::<system::sharing::Page>(),
            PageCommands::OnlineAccounts => self.pages.page_id::<system::online_accounts::Page>(),
            PageCommands::Firewall => self.pages.page_id::<system::firewall::Page>(),
            PageCommands::DeviceSecurity => self.pages.page_id::<system::security::Page>(),
            PageCommands::Printers => self.pages.page_id::<system::printers::Page>(),
            PageCommands::Storage => self.pages.page_id::<system::storage::Page>(),
            PageCommands::Battery => self.pages.page_id::<power::battery::Page>(),
            #[cfg(feature = "page-region")]
            PageCommands::RegionLanguage => self.pages.page_id::<time::region::Page>(),
            #[cfg(feature = "page-sound")]
            PageCommands::Sound => self.pages.page_id::<sound::Page>(),
            PageCommands::InstalledApps => self.pages.page_id::<applications::installed_apps::Page>(),
            PageCommands::StartupApps => self.pages.page_id::<applications::startup_apps::Page>(),
            PageCommands::General | PageCommands::System | PageCommands::Time => {
                self.pages.page_id::<general::Page>()
            }
            #[cfg(feature = "page-input")]
            PageCommands::Touchpad => self.pages.page_id::<input::touchpad::Page>(),
            #[cfg(feature = "page-users")]
            PageCommands::Users => self.pages.page_id::<system::users::Page>(),
            #[cfg(feature = "page-networking")]
            PageCommands::Vpn => self.pages.page_id::<networking::vpn::Page>(),
            PageCommands::Wallpaper => self.pages.page_id::<desktop::wallpaper::Page>(),
            #[cfg(feature = "page-window-management")]
            PageCommands::WindowManagement => {
                self.pages.page_id::<desktop::window_management::Page>()
            }
            #[cfg(feature = "page-networking")]
            PageCommands::Wired => self.pages.page_id::<networking::wired::Page>(),
            #[cfg(feature = "page-networking")]
            PageCommands::Wireless => self.pages.page_id::<networking::wifi::Page>(),
            #[cfg(feature = "page-workspaces")]
            PageCommands::Workspaces => self.pages.page_id::<desktop::workspaces::Page>(),
        }
    }

    fn id(&self) -> cosmic::iced::id::Id {
        let cur_page_name = self.pages.info[self.active_page].id.as_ref();
        cosmic::iced::id::Id::new(cur_page_name.to_owned())
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    AskYu,
    CheckPendingPage,
    #[cfg(feature = "wayland")]
    DesktopInfo,
    Error(String),
    None,
    OpenContextDrawer(Entity),
    SheetSearchEscape,
    #[cfg(feature = "wayland")]
    OutputAdded(OutputInfo, WlOutput),
    #[cfg(feature = "wayland")]
    OutputRemoved(WlOutput),
    Page(page::Entity),
    SidebarPage(page::Entity),
    PageMessage(crate::pages::Message),
    #[cfg(feature = "wayland")]
    PanelConfig(Box<CosmicPanelConfig>),
    #[cfg(feature = "cosmic-comp-config")]
    CompConfig(Box<CosmicCompConfig>),
    SearchActivate,
    SearchActivateWith(String),
    SearchChanged(String),
    SearchClear,
    SearchSubmit,
    AskYuSearch,
    SetTheme(cosmic::theme::Theme),
    ReloadTheme,
    SetWindowTitle,
    Surface(surface::Action),
    ToggleDarkMode,
    OpenUsers,
    UserProfileLoaded {
        name: Option<String>,
        avatar: Option<std::path::PathBuf>,
    },
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
}

impl cosmic::Application for SettingsApp {
    type Executor = cosmic::executor::single::Executor;
    type Flags = crate::Args;
    type Message = Message;

    const APP_ID: &'static str = "com.yuos.Settings";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn on_window_resize(&mut self, id: window::Id, width: f32, height: f32) {
        if self.core.main_window_id() == Some(id) {
            self.sidebar_width = (width - COMPACT_TOPBAR_WIDTH - 1.0).clamp(0.0, SIDEBAR_WIDTH);
            self.width = width;
            self.height = height;
        }
    }

    fn init(mut core: Core, flags: Self::Flags) -> (Self, Task<Self::Message>) {
        core.window.show_headerbar = false;
        core.window.content_container = false;
        core.window.show_window_menu = false;

        let config = Config::new();
        let (user_name, user_initials, user_avatar, device_label, kernel_label) =
            detect_host_profile();

        let mut app = SettingsApp {
            active_page: page::Entity::default(),
            active_context_page: None,
            last_active_page: config.active_page(),
            loaded_pages: BTreeSet::new(),
            config,
            core,
            sidebar_width: SIDEBAR_WIDTH,
            width: 1180.0,
            height: 720.0,
            nav_model: nav_bar::Model::default(),
            pages: page::Binder::default(),
            search_active: false,
            search_id: cosmic::widget::Id::unique(),
            sheet_search_id: cosmic::widget::Id::unique(),
            search_input: String::new(),
            search_selections: Vec::default(),
            user_name,
            user_initials,
            user_avatar,
            device_label,
            kernel_label,
            os_version: crate::utils::os_version().unwrap_or_default(),
        };

        #[cfg(feature = "page-networking")]
        app.insert_page::<networking::Page>();
        #[cfg(feature = "page-bluetooth")]
        app.insert_page::<bluetooth::Page>();
        #[cfg(feature = "page-power")]
        app.insert_page::<power::Page>();
        let general_id = app.insert_page::<general::Page>().id();
        #[cfg(feature = "page-accessibility")]
        app.insert_page::<accessibility::Page>();
        app.insert_page::<appearance::Page>();
        #[cfg(feature = "page-agent")]
        app.insert_page::<agent::Page>();
        app.insert_page::<desktop::Page>();
        #[cfg(feature = "page-display")]
        app.insert_page::<display::Page>();
        app.insert_page::<desktop::wallpaper::Page>();
        app.insert_page::<system::notifications::Page>();
        #[cfg(feature = "page-sound")]
        app.insert_page::<sound::Page>();
        app.insert_page::<system::lock_screen::Page>();
        app.insert_page::<system::privacy::Page>();
        #[cfg(feature = "page-users")]
        app.insert_page::<system::users::Page>();
        app.insert_page::<passwords::Page>();
        app.insert_page::<system::online_accounts::Page>();
        app.insert_page::<applications::Page>();
        #[cfg(feature = "page-input")]
        app.insert_page::<input::Page>();
        app.insert_page::<system::printers::Page>();

        let active_id = match flags.sub_command {
            Some(p) => app.subtask_to_page(&p),
            None => app.pending_page().or_else(|| {
                app.pages
                    .find_page_by_id(&app.last_active_page)
                    .map(|(id, _info)| id)
                    .filter(|&id| app.sidebar_entry_for(id).is_some())
            }),
        }
        .unwrap_or(general_id);

        let task = Task::batch([
            apply_saved_theme(),
            app.activate_page(active_id),
            cosmic::task::future(load_accounts_profile()),
        ]);
        (app, task)
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        None
    }

    fn nav_bar(&self) -> Option<Element<'_, cosmic::Action<Message>>> {
        None
    }

    fn on_app_exit(&mut self) -> Option<Self::Message> {
        self.pages.on_leave(self.active_page);
        None
    }

    fn on_escape(&mut self) -> Task<Self::Message> {
        if self.pages.dialog(self.active_page).is_some() {
            return Task::none();
        }
        if self.active_context_page.is_some() {
            return self.close_context_drawer();
        }
        if self.search_active {
            self.search_active = false;
            self.search_clear();
        } else {
            self.close_condensed_nav();
        }

        Task::none()
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Self::Message> {
        if let Some(page) = self.nav_model.data::<page::Entity>(id).copied() {
            return self.activate_page(page);
        }

        Task::none()
    }

    fn on_search(&mut self) -> Task<Self::Message> {
        if self.modal_open() {
            return self.focus_sheet_search();
        }
        self.search_active = true;
        // Search results render in the content area, which the condensed nav overlay hides.
        self.close_condensed_nav();
        cosmic::widget::text_input::focus(self.search_id.clone())
    }

    fn subscription(&self) -> Subscription<Message> {
        let page = &self.pages.page[self.active_page];

        let subscriptions = vec![
            event::listen_with(|event, status, _id| match event {
                #[cfg(feature = "wayland")]
                iced::Event::PlatformSpecific(PlatformSpecific::Wayland(
                    wayland::Event::Output(wayland::OutputEvent::Created(Some(info)), o),
                )) if info.name.is_some() => Some(Message::OutputAdded(info, o)),
                #[cfg(feature = "wayland")]
                iced::Event::PlatformSpecific(PlatformSpecific::Wayland(
                    wayland::Event::Output(wayland::OutputEvent::Removed, o),
                )) => Some(Message::OutputRemoved(o)),
                iced::Event::Window(window::Event::Focused) => Some(Message::CheckPendingPage),
                // TextInput consumes Escape to blur itself. Only a searchable
                // sheet should also dismiss on that same key press.
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                }) if status == event::Status::Captured => Some(Message::SheetSearchEscape),
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Character(c),
                    modifiers: m,
                    ..
                }) if status == event::Status::Ignored && !m.control() && !m.alt() && !m.logo() => {
                    Some(Message::SearchActivateWith(c.to_string()))
                }
                _ => None,
            }),
            #[cfg(feature = "wayland")]
            // Watch for changes to installed desktop entries
            desktop_files(0).map(|_| Message::DesktopInfo),
            crate::display_settings::watch_settings_page().map(|_| Message::CheckPendingPage),
            crate::owner_config::watch::<cosmic::cosmic_theme::ThemeMode>(
                cosmic::cosmic_theme::THEME_MODE_ID,
            )
            .map(|_| Message::ReloadTheme),
            // Watch for configuration changes to the panel.
            // TODO: This should only be active when the panel page is active.
            #[cfg(feature = "wayland")]
            crate::owner_config::watch::<CosmicPanelConfig>("com.yuos.Panel.Panel")
                .map(|update| {
                    for why in update.errors {
                        tracing::error!(?why, "panel config load error");
                    }

                    Message::PanelConfig(Box::new(update.config))
                }),
            // TODO: This should only be active when the dock page is active.
            #[cfg(feature = "wayland")]
            crate::owner_config::watch::<CosmicPanelConfig>("com.yuos.Panel.Dock")
                .map(|update| {
                    for why in update.errors {
                        tracing::error!(?why, "dock config load error");
                    }

                    Message::PanelConfig(Box::new(update.config))
                }),
            page.subscription(self.core()).map(Message::PageMessage),
            #[cfg(feature = "cosmic-comp-config")]
            crate::owner_config::watch::<CosmicCompConfig>("com.yuos.Comp")
                .map(|update| {
                    for why in update.errors {
                        tracing::error!(?why, "comp config load error");
                    }

                    Message::CompConfig(Box::new(update.config))
                }),
        ];

        Subscription::batch(subscriptions)
    }

    #[allow(clippy::too_many_lines)]
    fn update(&mut self, message: Message) -> Task<Self::Message> {
        match message {
            Message::AskYu => {
                let page_info = &self.pages.info[self.active_page];
                if let Err(err) = crate::yuos_glue::ask_yu_page(&page_info.id, &page_info.title) {
                    tracing::error!(?err, "failed to open Ask Yu OS overlay");
                }
            }
            Message::CheckPendingPage => {
                if let Some(id) = self.pending_page() {
                    return self.activate_page(id);
                }
                if let Some(page) = self.pages.page_mut::<system::notifications::Page>() {
                    page.load_apps();
                }
                if self.pages.info[self.active_page].id.as_ref() == "panel" {
                    return self
                        .pages
                        .on_enter(self.active_page)
                        .map(Message::PageMessage)
                        .map(Into::into);
                }
            }

            Message::Page(page) => return self.activate_page(page),

            Message::SidebarPage(page) => {
                if self.core.is_condensed() {
                    self.core.nav_bar_toggle_condensed();
                }
                return self.activate_page(page);
            }

            Message::None => (),

            Message::SetWindowTitle => return self.set_title(),

            // Typing outside a focused field normally starts sidebar search.
            // Never change the underlying page or load search results under a modal.
            Message::SearchActivateWith(_) | Message::SearchChanged(_) | Message::SearchSubmit
                if self.modal_open() =>
            {
                return Task::none();
            }

            Message::SearchChanged(phrase) => {
                self.search_active = true;
                return self.search_changed(phrase);
            }

            Message::SearchActivate => return self.on_search(),

            Message::SearchActivateWith(phrase) => {
                return self.on_search().chain(self.search_changed(phrase));
            }

            Message::SearchClear => {
                self.search_active = false;
                self.search_clear();
            }

            Message::SearchSubmit => {
                self.search_active = true;
                if self.core.is_condensed() && self.core.nav_bar_active() {
                    self.core.nav_bar_toggle_condensed();
                }
            }

            Message::AskYuSearch => {
                // Bridge yuos-settings' literal search to the kernel
                // agent so a natural-language query like "make pointer
                // bigger" can be resolved to the relevant settings page
                // even when keyword matching falls flat. The agent has
                // access to the `settings.search` MCP tool we ship — it
                // can iterate page ids/titles itself and tell the user
                // which page to open.
                let query = self.search_input.trim().to_string();
                if !query.is_empty() {
                    if let Err(err) = crate::yuos_glue::ask_yu_search(&query) {
                        tracing::error!(?err, "failed to open Ask Yu OS overlay");
                    }
                }
            }

            Message::PageMessage(message) => match message {
                crate::pages::Message::CloseContextDrawer => return self.close_context_drawer(),
                crate::pages::Message::AiBudget(message) => {
                    if let Some(page) = self.pages.page_mut::<system::ai_budget::Page>() {
                        return page
                            .update(message)
                            .map(|message| Message::PageMessage(message).into());
                    }
                }
                crate::pages::Message::Extra(id, message) => {
                    return self
                        .update_extra(id, message)
                        .map(|message| Message::PageMessage(message).into());
                }
                crate::pages::Message::Notifications(message) => {
                    if let Some(page) = self.pages.page_mut::<system::notifications::Page>() {
                        return page
                            .update(message)
                            .map(|message| Message::PageMessage(message).into());
                    }
                }
                crate::pages::Message::Privacy(message) => {
                    if let Some(page) = self.pages.page_mut::<system::privacy::Page>() {
                        return page
                            .update(message)
                            .map(|message| Message::PageMessage(message).into());
                    }
                }
                #[cfg(feature = "page-users")]
                crate::pages::Message::MachineSettings(login, message) => {
                    let task = if login {
                        self.pages
                            .page_mut::<system::machine::SignInPage>()
                            .map(|page| page.update(message))
                    } else {
                        self.pages
                            .page_mut::<system::machine::UpdatesPage>()
                            .map(|page| page.update(message))
                    };
                    if let Some(task) = task {
                        return task.map(|message| Message::PageMessage(message).into());
                    }
                }

                #[cfg(feature = "page-accessibility")]
                crate::pages::Message::Accessibility(message) => {
                    if let Some(page) = self.pages.page_mut::<accessibility::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }
                #[cfg(feature = "page-about")]
                crate::pages::Message::About(message) => {
                    if let Some(page) = self.pages.page_mut::<system::about::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }
                #[cfg(feature = "page-agent")]
                crate::pages::Message::Agent(modality, message) => match modality {
                    agent::Modality::Llm => {
                        if let Some(page) = self.pages.page_mut::<agent::llm::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                    agent::Modality::Decision => {
                        if let Some(page) = self.pages.page_mut::<agent::decision::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                    agent::Modality::Tts => {
                        if let Some(page) = self.pages.page_mut::<agent::tts::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                    agent::Modality::Stt => {
                        if let Some(page) = self.pages.page_mut::<agent::stt::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                    agent::Modality::Imagegen => {
                        if let Some(page) = self.pages.page_mut::<agent::imagegen::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                    agent::Modality::Embed => {
                        if let Some(page) = self.pages.page_mut::<agent::embed::Page>() {
                            return page.update(message).map(Into::into);
                        }
                    }
                },
                #[cfg(feature = "page-accessibility")]
                crate::pages::Message::AccessibilityMagnifier(message) => {
                    if let Some(page) = self.pages.page_mut::<accessibility::magnifier::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }
                #[cfg(feature = "page-input")]
                crate::pages::Message::AccessibilityShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::accessibility::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }
                crate::pages::Message::Appearance(message) => {
                    if let Some(page) = self.pages.page_mut::<appearance::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::Applications(message) => {
                    if let Some(page) = self.pages.page_mut::<applications::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::Passwords(message) => {
                    if let Some(page) = self.pages.page_mut::<passwords::Page>() {
                        return page
                            .update(message)
                            .map(|message| Message::PageMessage(message).into());
                    }
                }

                #[cfg(feature = "page-bluetooth")]
                crate::pages::Message::Bluetooth(message) => {
                    if let Some(page) = self.pages.page_mut::<bluetooth::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-date")]
                crate::pages::Message::DateAndTime(message) => {
                    if let Some(page) = self.pages.page_mut::<time::date::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-default-apps")]
                crate::pages::Message::DefaultApps(message) => {
                    if let Some(page) = self.pages.page_mut::<applications::default_apps::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::Desktop(message) => {
                    page::update!(self.pages, message, desktop::Page);
                }

                crate::pages::Message::DesktopIcons(message) => {
                    if let Some(page) = self.pages.page_mut::<desktop::icons::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::DesktopWallpaper(message) => {
                    if let Some(page) = self.pages.page_mut::<desktop::wallpaper::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-workspaces")]
                crate::pages::Message::DesktopWorkspaces(message) => {
                    page::update!(self.pages, message, desktop::workspaces::Page);
                }

                #[cfg(feature = "page-display")]
                crate::pages::Message::Displays(message) => {
                    if let Some(page) = self.pages.page_mut::<display::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "wayland")]
                crate::pages::Message::Dock(message) => {
                    if let Some(page) = self.pages.page_mut::<dock::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "wayland")]
                crate::pages::Message::DockApplet(message) => {
                    if let Some(page) = self.pages.page_mut::<dock::applets::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::Input(message) => {
                    if let Some(page) = self.pages.page_mut::<input::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::InputMethod(message) => {
                    if let Some(page) = self.pages.page_mut::<input::input_method::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::Keyboard(message) => {
                    if let Some(page) = self.pages.page_mut::<input::keyboard::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::KeyboardShortcuts(message) => {
                    if let Some(page) = self.pages.page_mut::<input::keyboard::shortcuts::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::CustomShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::custom::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-legacy-applications")]
                crate::pages::Message::LegacyApplications(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<applications::legacy_applications::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::ManageWindowShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::manage_windows::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::MoveWindowShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::move_window::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::NavShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::nav::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-region")]
                crate::pages::Message::Region(message) => {
                    if let Some(page) = self.pages.page_mut::<time::region::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-sound")]
                crate::pages::Message::Sound(message) => {
                    if let Some(page) = self.pages.page_mut::<sound::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-sound")]
                crate::pages::Message::SoundDeviceProfiles(message) => {
                    if let Some(page) = self.pages.page_mut::<sound::device_profiles::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::InstalledApps(message) => {
                    if let Some(page) = self.pages.page_mut::<applications::installed_apps::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::StartupApps(message) => {
                    if let Some(page) = self.pages.page_mut::<applications::startup_apps::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-users")]
                crate::pages::Message::User(message) => {
                    let current_uid = u64::from(rustix::process::getuid().as_raw());
                    let mut refresh_profile = false;
                    match &message {
                        system::users::Message::LoadedIcon(uid, path, _)
                            if *uid == current_uid && path.is_file() =>
                        {
                            self.user_avatar =
                                Some(cosmic::widget::image::Handle::from_path(path.clone()));
                        }
                        system::users::Message::ApplyEdit(_, _) => {
                            refresh_profile = true;
                        }
                        _ => {}
                    }
                    if let Some(page) = self.pages.page_mut::<system::users::Page>() {
                        let task = page.update(message).map(Into::into);
                        if refresh_profile {
                            return Task::batch([
                                task,
                                cosmic::task::future(load_accounts_profile()),
                            ]);
                        }
                        return task;
                    }
                }

                #[cfg(feature = "page-input")]
                crate::pages::Message::SystemShortcuts(message) => {
                    if let Some(page) = self
                        .pages
                        .page_mut::<input::keyboard::shortcuts::system::Page>()
                    {
                        return page.update(message).map(Into::into);
                    }
                }

                crate::pages::Message::External { .. } => {
                    todo!("external plugins not supported yet");
                }

                crate::pages::Message::Page(page) => {
                    return self.activate_page(page);
                }

                #[cfg(feature = "page-networking")]
                crate::pages::Message::Networking(message) => {
                    if let Some(page) = self.pages.page_mut::<networking::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "wayland")]
                crate::pages::Message::Panel(message) => {
                    if let Some(page) = self.pages.page_mut::<panel::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "wayland")]
                crate::pages::Message::PanelApplet(message) => {
                    if let Some(page) = self.pages.page_mut::<applets_inner::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-power")]
                crate::pages::Message::Power(message) => {
                    if let Some(page) = self.pages.page_mut::<power::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-networking")]
                crate::pages::Message::Vpn(message) => {
                    if let Some(page) = self.pages.page_mut::<networking::vpn::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-networking")]
                crate::pages::Message::WiFi(message) => {
                    if let Some(page) = self.pages.page_mut::<networking::wifi::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-window-management")]
                crate::pages::Message::WindowManagement(message) => {
                    if let Some(page) = self.pages.page_mut::<desktop::window_management::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

                #[cfg(feature = "page-networking")]
                crate::pages::Message::Wired(message) => {
                    if let Some(page) = self.pages.page_mut::<networking::wired::Page>() {
                        return page.update(message).map(Into::into);
                    }
                }

            },

            #[cfg(feature = "wayland")]
            Message::OutputAdded(info, output) => {
                let mut commands = vec![];
                if let Some(page) = self.pages.page_mut::<panel::Page>() {
                    commands.push(
                        page.update(panel::Message(_panel::Message::OutputAdded(
                            info.name.clone().unwrap_or_default(),
                            output.clone(),
                        )))
                        .map(Into::into),
                    );
                }

                if let Some(page) = self.pages.page_mut::<dock::Page>() {
                    commands.push(
                        page.update(dock::Message::Inner(_panel::Message::OutputAdded(
                            info.name.unwrap_or_default(),
                            output,
                        )))
                        .map(Into::into),
                    );
                }
                return Task::batch(commands);
            }

            #[cfg(feature = "wayland")]
            Message::OutputRemoved(output) => {
                let mut commands = vec![];
                if let Some(page) = self.pages.page_mut::<panel::Page>() {
                    commands.push(
                        page.update(panel::Message(_panel::Message::OutputRemoved(
                            output.clone(),
                        )))
                        .map(Into::into),
                    );
                }

                if let Some(page) = self.pages.page_mut::<dock::Page>() {
                    commands.push(
                        page.update(dock::Message::Inner(_panel::Message::OutputRemoved(output)))
                            .map(Into::into),
                    );
                }
                return Task::batch(commands);
            }

            #[cfg(feature = "wayland")]
            Message::PanelConfig(config) if config.name.to_lowercase().contains("panel") => {
                let mut tasks = Vec::new();

                if let Some(page) = self.pages.page_mut::<panel::Page>() {
                    tasks.push(
                        page.update(panel::Message(_panel::Message::PanelConfig(config.clone())))
                            .map(Into::into),
                    );
                }

                if let Some(page) = self.pages.page_mut::<applets_inner::Page>() {
                    tasks.push(
                        page.update(applets_inner::Message::PanelConfig(config))
                            .map(Into::into),
                    );
                }

                return Task::batch(tasks);
            }

            #[cfg(feature = "wayland")]
            Message::PanelConfig(config) if config.name.to_lowercase().contains("dock") => {
                let mut tasks = Vec::new();

                if let Some(page) = self.pages.page_mut::<dock::Page>() {
                    tasks.push(
                        page.update(dock::Message::Inner(_panel::Message::PanelConfig(
                            config.clone(),
                        )))
                        .map(Into::into),
                    );
                }

                if let Some(page) = self.pages.page_mut::<dock::applets::Page>() {
                    tasks.push(
                        page.update(dock::applets::Message(applets_inner::Message::PanelConfig(
                            config,
                        )))
                        .map(Into::into),
                    );
                }

                return Task::batch(tasks);
            }

            #[cfg(feature = "cosmic-comp-config")]
            Message::CompConfig(comp_config) => {
                let mut tasks = Vec::new();

                #[cfg(feature = "page-window-management")]
                if let Some(page) = self
                    .pages
                    .page_mut::<crate::pages::desktop::window_management::Page>()
                {
                    tasks.push(
                        page.update(
                            crate::pages::desktop::window_management::Message::CompConfigUpdate(
                                comp_config.clone(),
                            ),
                        )
                        .map(Into::into),
                    );
                }

                #[cfg(feature = "page-accessibility")]
                if let Some(page) = self.pages.page_mut::<accessibility::magnifier::Page>() {
                    tasks.push(
                        page.update(
                            crate::pages::accessibility::magnifier::Message::CompConfigUpdate(
                                comp_config.clone(),
                            ),
                        )
                        .map(Into::into),
                    );
                }

                return Task::batch(tasks);
            }

            #[cfg(feature = "wayland")]
            Message::PanelConfig(_) => {}
            #[cfg(feature = "wayland")]
            Message::DesktopInfo => {
                let info_list: Vec<_> = freedesktop_desktop_entry::Iter::new(
                    freedesktop_desktop_entry::default_paths(),
                )
                .filter_map(|p| applets_inner::Applet::try_from(Cow::from(p)).ok())
                .collect();

                page::update!(
                    self.pages,
                    dock::applets::Message(applets_inner::Message::Applets(info_list.clone())),
                    dock::applets::Page
                );
                if let Some(page) = self.pages.page_mut::<applets_inner::Page>() {
                    return page
                        .update(applets_inner::Message::Applets(info_list))
                        .map(Into::into);
                }
            }

            Message::SetTheme(t) => {
                return cosmic::command::set_theme(crate::theme::settings_theme(&t));
            }
            Message::ReloadTheme => return apply_saved_theme(),
            Message::ToggleDarkMode => {
                let target_dark = !cosmic::theme::is_dark();
                if let Some(page) = self.pages.page_mut::<appearance::Page>() {
                    return page
                        .update(appearance::Message::ThemePreset {
                            auto: false,
                            dark: target_dark,
                        })
                        .map(Into::into);
                }
            }
            Message::OpenUsers => {
                if let Some((id, _)) = self.pages.find_page_by_id("users") {
                    return self.activate_page(id);
                }
            }
            Message::UserProfileLoaded { name, avatar } => {
                if let Some(name) = name {
                    self.user_initials = initials_from(&name);
                    self.user_name = name;
                }
                if let Some(path) = avatar {
                    self.user_avatar = Some(cosmic::widget::image::Handle::from_path(path));
                }
            }
            Message::WindowDrag => {
                if let Some(id) = self.core.main_window_id() {
                    return window::drag(id);
                }
            }
            Message::WindowMinimize => {
                if let Some(id) = self.core.main_window_id() {
                    return window::minimize(id, true);
                }
            }
            Message::WindowToggleMaximize => {
                if let Some(id) = self.core.main_window_id() {
                    return window::toggle_maximize(id);
                }
            }
            Message::WindowClose => {
                if let Some(id) = self.core.main_window_id() {
                    return window::close(id);
                }
            }
            Message::OpenContextDrawer(page) => {
                self.active_context_page = Some(page);
                return self.focus_sheet_search();
            }
            Message::SheetSearchEscape => {
                if self.sheet_has_search() {
                    return self.close_context_drawer();
                }
            }

            Message::Error(error) => {
                tracing::error!(error, "error occurred");
            }
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(a),
                ));
            }
        }

        Task::none()
    }

    #[cfg(feature = "single-instance")]
    fn dbus_activation(&mut self, msg: cosmic::dbus_activation::Message) -> Task<Self::Message> {
        match msg.msg {
            cosmic::dbus_activation::Details::Activate
            | cosmic::dbus_activation::Details::Open { .. } => None,
            cosmic::dbus_activation::Details::ActivateAction { action, .. } => {
                PageCommands::from_str(&action)
                    .ok()
                    .and_then(|action| self.subtask_to_page(&action))
                    .map(|e| self.activate_page(e))
            }
        }
        .unwrap_or_else(Task::none)
    }

    fn view(&self) -> Element<'_, Message> {
        let body = if self.search_active && !self.search_input.is_empty() {
            self.search_view()
        } else if let Some(content) = self.pages.content(self.active_page) {
            self.page_view(content)
        } else if let Some(sub_pages) = self.pages.sub_pages(self.active_page) {
            self.sub_page_view(sub_pages)
        } else {
            self.page_container(cosmic::widget::space())
        };

        let pane = column::with_capacity(2)
            .push(self.topbar())
            .push(cosmic::iced::widget::stack![body, edge(true)])
            .height(Length::Fill)
            .width(Length::Fill);

        container(row::with_capacity(2).push(self.sidebar()).push(pane))
            .width(Length::Fill)
            .height(Length::Fill)
            .class(crate::theme::page())
            .into()
    }

    #[allow(clippy::too_many_lines)]
    fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        panic!("unknown window ID: {id:?}");
    }

    fn dialog(&self) -> Option<Element<'_, Self::Message>> {
        let dialog = self
            .pages
            .dialog(self.active_page)
            .map(|dialog| dialog.map(Message::PageMessage))
            .or_else(|| {
                let mut drawer = self.pages.context_drawer(self.active_context_page?)?;
                // All Settings sheet headers are local search inputs. Give them
                // a stable target distinct from the sidebar, even across rerenders.
                if let Some(search) = drawer.header.as_mut() {
                    search.as_widget_mut().set_id(self.sheet_search_id.clone());
                }
                Some(crate::widget::sheet(
                    drawer.map(Message::from),
                    (self.height - SHEET_CHROME).clamp(80.0, 440.0),
                ))
            })?;

        Some(
            container(dialog)
                .center(Length::Fill)
                .padding(16)
                .class(crate::theme::smoke())
                .into(),
        )
    }

    fn system_theme_update(
        &mut self,
        _keys: &[&'static str],
        new_theme: &cosmic::cosmic_theme::Theme,
    ) -> Task<Self::Message> {
        let mut tasks = vec![apply_saved_theme()];
        #[cfg(feature = "page-accessibility")]
        if let Some(page) = self.pages.page_mut::<accessibility::Page>() {
            tasks.push(
                page.update(accessibility::Message::SystemTheme(Box::new(
                    new_theme.clone(),
                )))
                .map(Into::into),
            );
        }

        Task::batch(tasks)
    }
}

impl SettingsApp {
    /// The page the Shell asked for, such as `wallpaper`, or `notifications/WeChat` for one app.
    fn pending_page(&mut self) -> Option<page::Entity> {
        let asked = crate::display_settings::take_pending_settings_page()?;
        let (page_id, app) = asked.split_once('/').unwrap_or((&asked, ""));
        if let Some(page) = self.pages.page_mut::<system::notifications::Page>() {
            page.asked_for = app.to_owned();
        }
        self.pages.find_page_by_id(page_id).map(|(id, _)| id)
    }

    /// Activates a page.
    fn activate_page(&mut self, page: page::Entity) -> Task<crate::Message> {
        let current_page = self.active_page;
        self.active_page = page;

        let mut leave_task = iced::Task::none();
        let mut close_context_drawer_task = iced::Task::none();

        if current_page != page {
            self.loaded_pages.remove(&current_page);

            close_context_drawer_task = self.close_context_drawer();

            leave_task = self
                .pages
                .on_leave(current_page)
                .unwrap_or(iced::Task::none())
                .map(Message::PageMessage)
                .map(Into::into);
            self.last_active_page = Box::from(&*self.pages.info[page].id);
            self.config.set_active_page(self.last_active_page.clone());
        }

        self.search_clear();
        self.search_active = false;
        self.activate_navbar(page);
        self.close_condensed_nav();
        self.loaded_pages.insert(page);

        let page_task = self
            .pages
            .on_enter(page)
            .map(Message::PageMessage)
            .map(Into::into);

        Task::batch(vec![
            leave_task,
            page_task,
            close_context_drawer_task,
            cosmic::task::future(async { Message::SetWindowTitle }),
        ])
    }

    fn set_title(&mut self) -> Task<crate::Message> {
        self.set_window_title(
            format!(
                "{} - {}",
                self.pages.info[self.active_page].title,
                crate::fl!("settings")
            ),
            self.core.main_window_id().unwrap(),
        )
    }

    /// Activates the navbar item associated with a page.
    fn activate_navbar(&mut self, mut page: page::Entity) {
        if let Some(parent) = self.pages.info[page].parent {
            page = parent;
        }

        if let Some(nav_id) = self.pages.data(page) {
            self.nav_model.activate(*nav_id);
        }
    }

    /// Hides the nav overlay in a condensed window so the page content is visible.
    fn close_condensed_nav(&mut self) {
        if self.core.is_condensed() && self.core.nav_bar_active() {
            self.core.nav_bar_toggle_condensed();
        }
    }

    fn update_extra(
        &mut self,
        id: &str,
        message: crate::pages::extra::Message,
    ) -> cosmic::Task<crate::pages::Message> {
        use crate::pages::extra::{Page, Spec};
        macro_rules! route {
            ($($spec:ty),* $(,)?) => {
                $(
                    if id == <$spec as Spec>::ID {
                        return self
                            .pages
                            .page_mut::<Page<$spec>>()
                            .map_or_else(cosmic::Task::none, |page| page.update(message));
                    }
                )*
            };
        }
        #[cfg(feature = "page-power")]
        route!(power::battery::Battery);
        route!(system::lock_screen::LockScreen, desktop::widgets::Widgets);
        route!(accessibility::motion::Motion, accessibility::text_size::TextSize);
        route!(sound::system_sounds::SystemSounds);
        route!(system::backup::Backup);
        route!(system::sharing::Sharing);
        route!(system::online_accounts::OnlineAccounts);
        route!(system::firewall::Firewall);
        #[cfg(feature = "page-networking")]
        route!(networking::connection::ConnectionSettings);
        route!(system::security::Security);
        route!(system::printers::Printers);
        route!(system::storage::Storage);
        #[cfg(feature = "page-display")]
        route!(display::night_light::NightLight);
        cosmic::Task::none()
    }

    fn modal_open(&self) -> bool {
        self.active_context_page.is_some() || self.pages.dialog(self.active_page).is_some()
    }

    fn sheet_has_search(&self) -> bool {
        self.active_context_page
            .and_then(|page| self.pages.context_drawer(page))
            .is_some_and(|drawer| drawer.header.is_some())
            && self.pages.dialog(self.active_page).is_none()
    }

    fn focus_sheet_search(&self) -> Task<Message> {
        if self.sheet_has_search() {
            cosmic::widget::text_input::focus(self.sheet_search_id.clone())
        } else {
            Task::none()
        }
    }

    fn close_context_drawer(&mut self) -> Task<Message> {
        let Some(owner) = self.active_context_page.take() else {
            return Task::none();
        };
        let close = self
            .pages
            .on_context_drawer_close(owner)
            .unwrap_or(iced::Task::none())
            .map(Message::PageMessage)
            .map(Into::into);
        if self.search_active {
            close.chain(cosmic::widget::text_input::focus(self.search_id.clone()))
        } else {
            close
        }
    }

    /// Adds a main page to the settings application.
    fn insert_page<P: page::AutoBind<crate::pages::Message>>(
        &mut self,
    ) -> page::Insert<'_, crate::pages::Message> {
        let id = self.pages.register::<P>().id();
        self.navbar_insert(id);

        page::Insert {
            model: &mut self.pages,
            id,
        }
    }

    fn navbar_insert(&mut self, id: page::Entity) -> segmented_button::SingleSelectEntityMut<'_> {
        let page = &self.pages.info[id];

        self.nav_model
            .insert()
            .text(page.title.clone())
            .icon(icon::from_name(&*page.icon_name))
            .data(id)
            .with_id(|nav_id| self.pages.data_set(id, nav_id))
    }

    /// Displays the view of a page.
    fn page_view(&self, content: &[section::Entity]) -> cosmic::Element<'_, Message> {
        let page = &self.pages.page[self.active_page];
        let page_info = &self.pages.info[self.active_page];
        let mut sections_column = Vec::with_capacity(content.len() + 2);

        if let Some(custom_header) = page.header() {
            sections_column.push(custom_header.map(Message::from));
        }

        for id in content.iter().copied() {
            let section = &self.pages.sections[id];
            let model = &self.pages.page[self.active_page];

            if section
                .show_while
                .as_ref()
                .is_none_or(|func| func(model.as_ref()))
            {
                sections_column.push(
                    (section.view_fn)(&self.pages, model.as_ref(), section)
                        .map(Message::PageMessage),
                );
            }
        }

        // Pages that have a row of their own for every page below them are not among these.
        let lists_sub_pages = matches!(
            page_info.id.as_ref(),
            "accessibility" | "applications" | "display" | "power" | "privacy" | "sound" | "users"
        );
        if lists_sub_pages && let Some(sub_pages) = self.pages.sub_pages(self.active_page) {
            let place = if page_info.id == "applications" {
                0
            } else {
                sections_column.len()
            };
            sections_column.insert(place, self.sub_page_list(sub_pages));
        }
        if let Some(actions) = page.actions() {
            sections_column.push(actions.map(Message::from));
        }

        self.page_container(settings::view_column(self.rising(sections_column)).spacing(SPACING))
            .apply(scroll_area)
            .height(Length::Fill)
            .apply(|w| id_container(w, self.id()))
            .into()
    }

    fn search_changed(&mut self, phrase: String) -> Task<crate::Message> {
        // If the text was cleared, clear the search results too.
        if phrase.is_empty() {
            self.search_clear();
            return Task::none();
        }

        let mut tasks = Vec::new();

        // Create a case-insensitive regular expression for the search function.
        let search_expression = regex::RegexBuilder::new(&phrase)
            .case_insensitive(true)
            .unicode(true)
            .ignore_whitespace(true)
            .size_limit(16 * 1024)
            .build();

        if let Ok(expression) = search_expression {
            // With the new search expression, generate new search results.
            let results: Vec<_> = self.pages.search(&expression).collect();

            // Use the results if results were found.
            if !results.is_empty() {
                self.search_selections = results;

                let mut unload = BTreeSet::new();
                let mut load = BTreeSet::new();

                'outer: for loaded_page in &self.loaded_pages {
                    for (page, _) in &self.search_selections {
                        if loaded_page == page {
                            continue 'outer;
                        }
                    }

                    unload.insert(*loaded_page);
                }

                for (page, _) in &self.search_selections {
                    if !self.loaded_pages.contains(page) {
                        load.insert(*page);
                    }
                }

                for page in load {
                    self.loaded_pages.insert(page);
                    tasks.push(self.pages.on_enter(page));
                }

                for page in unload {
                    self.loaded_pages.remove(&page);
                    self.pages.on_leave(page);
                }
            }
        }

        self.search_input = phrase;

        if tasks.is_empty() {
            Task::none()
        } else {
            cosmic::task::batch(tasks)
                .map(Message::PageMessage)
                .map(Into::into)
        }
    }

    /// Clears the search results so that the search page will not be shown.
    fn search_clear(&mut self) {
        self.search_selections.clear();
        self.search_input.clear();
    }

    /// Displays the search view.
    fn search_view(&self) -> cosmic::Element<'_, Message> {
        let mut sections: Vec<cosmic::Element<Message>> = Vec::new();

        let mut current_page = page::Entity::default();
        for (page, section) in self.search_selections.iter().copied() {
            let section = &self.pages.sections[section];
            let model = &self.pages.page[page];

            if section
                .show_while
                .as_ref()
                .is_some_and(|func| !func(model.as_ref()))
            {
                continue;
            }
            let found =
                (section.view_fn)(&self.pages, model.as_ref(), section).map(Message::PageMessage);
            sections.push(if page == current_page {
                found
            } else {
                current_page = page;
                iced::widget::column![search_header(&self.pages, page), found]
                    .spacing(8)
                    .into()
            });
        }

        if self.search_selections.is_empty() {
            sections.push(crate::widget::nothing(crate::fl!(
                "ai-search-no-results",
                query = self.search_input.clone()
            )));
        }

        // Always-on natural-language fallback: hand the raw query to
        // the kernel agent, which can use the `settings.search` MCP
        // tool we ship to find the right page even when the literal
        // keyword scan above couldn't.
        if !self.search_input.trim().is_empty() {
            sections.push(
                crate::widget::yuos_list_column()
                    .add(
                        settings::item::builder(crate::fl!("ai-search-ask-yu"))
                            .description(format!("\u{201C}{}\u{201D}", self.search_input))
                            .control(crate::widget::chevron())
                            .apply(list::button)
                            .on_press(Message::AskYuSearch),
                    )
                    .into(),
            );
        }

        self.page_container(settings::view_column(sections).spacing(SPACING))
            .apply(scroll_area)
            .height(Length::Fill)
            .into()
    }

    /// Lets the parts of a page rise one after the other when the page opens.
    fn rising<'a>(&self, parts: Vec<Element<'a, Message>>) -> Vec<Element<'a, Message>> {
        let page = highlight::key(&self.active_page);
        parts
            .into_iter()
            .enumerate()
            .map(|(order, part)| {
                cosmic::widget::appear(part, page, order + 1, crate::theme::ground)
            })
            .collect()
    }

    fn sub_page_list(&self, sub_pages: &[page::Entity]) -> Element<'_, Message> {
        sub_pages
            .iter()
            .copied()
            .fold(crate::widget::yuos_list_column(), |list, entity| {
                let sub_page = &self.pages.info[entity];
                let trailing: Cow<'_, str> = match sub_page.id.as_ref() {
                    "system-updates" => Cow::Borrowed(self.os_version.as_str()),
                    _ => Cow::Borrowed(""),
                };
                let glyph = (self.pages.info[self.active_page].id.as_ref() == "general").then(|| {
                    icon::from_name(&*sub_page.icon_name)
                        .size(17)
                        .symbolic(true)
                        .icon()
                        .class(crate::theme::row_icon())
                        .into()
                });
                list.add(crate::widget::page_list_item_with_icon(
                    sub_page.title.as_str(),
                    trailing,
                    glyph,
                    Message::Page(entity),
                ))
            })
            .into()
    }

    fn system_hero_card(&self) -> Element<'_, Message> {
        let mark = icons::yuos_tile(56.0);

        let subtitle = if self.kernel_label.is_empty() {
            self.device_label.clone()
        } else {
            format!("{} · {}", self.device_label, self.kernel_label)
        };

        let meta = column::with_capacity(2)
            .push(text::title3("Yu OS").size(18.0))
            .push(text::body(subtitle).class(crate::theme::secondary_text()))
            .spacing(3);

        container(
            row::with_capacity(2)
                .push(mark)
                .push(meta)
                .spacing(16)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(20)
        .class(crate::theme::section_card())
        .into()
    }

    /// Displays the sub-pages view of a page.
    fn sub_page_view(&self, sub_pages: &[page::Entity]) -> cosmic::Element<'_, Message> {
        let active_id = self.pages.info[self.active_page].id.as_ref();
        let mut blocks: Vec<Element<'_, Message>> = Vec::with_capacity(3);

        if active_id == "general" {
            blocks.push(self.system_hero_card());
        }
        blocks.push(self.sub_page_list(sub_pages));

        scroll_area(
            self.page_container(column::with_children(self.rising(blocks)).spacing(SPACING)),
        )
        .height(Length::Fill)
        .into()
    }

    fn page_container<'a, Message: 'static>(
        &self,
        content: impl Into<cosmic::Element<'a, Message>>,
    ) -> cosmic::Element<'a, Message> {
        let margin = self.page_margin();

        container(content.into())
            .max_width(PAGE_WIDTH)
            .width(Length::Fill)
            .apply(container)
            .center_x(Length::Fill)
            .padding([EDGE as u16, margin, 48, margin])
            .into()
    }
}

/// Softens the edge that content scrolls under.
fn edge<'a>(above: bool) -> Element<'a, Message> {
    container(cosmic::widget::space())
        .width(Length::Fill)
        .height(Length::Fixed(EDGE))
        .class(crate::theme::fade(above))
        .into()
}

fn shorten_device_name(raw: &str) -> String {
    let mut name = raw.trim().to_string();
    for suffix in [" with Intel", " with AMD", " with Qualcomm", " Edition"] {
        if let Some(idx) = name.find(suffix) {
            name.truncate(idx);
        }
    }
    name = name.replace(" for Business", "");
    name = name.replace(" 7th", " 7");
    name = name.replace(" 6th", " 6");
    name = name.replace(" 5th", " 5");
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn initials_from(name: &str) -> String {
    let initials: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if initials.is_empty() {
        "YU".to_string()
    } else {
        initials
    }
}

fn detect_host_profile() -> (
    String,
    String,
    Option<cosmic::widget::image::Handle>,
    String,
    String,
) {
    let user_name = std::env::var("USER").unwrap_or_else(|_| "User".to_string());
    let user_initials = initials_from(&user_name);

    let face_path = std::env::var_os("YUOS_OWNER_HOME")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .map(|home| home.join(".face"))
        .filter(|p| p.is_file());
    let user_avatar = face_path.map(cosmic::widget::image::Handle::from_path);

    let device_label = std::fs::read_to_string("/sys/class/dmi/id/product_name")
        .ok()
        .map(|s| shorten_device_name(&s))
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("to be filled by o.e.m."))
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "Yu OS".to_string());

    let kernel_label = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|v| crate::fl!("kernel-label", version = v))
        .unwrap_or_default();

    (user_name, user_initials, user_avatar, device_label, kernel_label)
}

/// Applies the saved theme in the colours of this app. The toolkit does not keep
/// such a theme up to date, so this runs again whenever the saved one changes.
fn apply_saved_theme() -> Task<Message> {
    let theme = crate::owner_config::theme()
        .unwrap_or_else(|_| cosmic::theme::system_preference());
    cosmic::command::set_theme(crate::theme::settings_theme(&theme))
}

async fn load_accounts_profile() -> Message {
    #[cfg(feature = "page-users")]
    {
        let uid = u64::from(rustix::process::getuid().as_raw());
        if let Ok(conn) = zbus::Connection::system().await
            && let Ok(user) = accounts_zbus::UserProxy::from_uid(&conn, uid).await
        {
            let name = user
                .real_name()
                .await
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let avatar = user
                .icon_file()
                .await
                .ok()
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_file());
            return Message::UserProfileLoaded { name, avatar };
        }
    }
    Message::UserProfileLoaded {
        name: None,
        avatar: None,
    }
}

fn yuos_symbol<'a>(size: f32) -> Element<'a, Message> {
    crate::widget::yuos_mark(size)
}

#[cfg(test)]
mod modal_tests {
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/test/unit/modal_focus.rs"));
}
