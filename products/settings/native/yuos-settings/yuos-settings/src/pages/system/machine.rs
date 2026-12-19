// SPDX-License-Identifier: GPL-3.0-only
//! Sign-in via Yu OS boot login (`yuos-desktop-login`) and system updates through PackageKit.

use crate::widget::text;
use cosmic::iced::Length;
use cosmic::widget::{button, settings};
use cosmic::{Apply, Task};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use slotmap::SlotMap;
use yuos_settings_page::{self as page, Section, section};
use zbus::zvariant::OwnedObjectPath;

use crate::pages;

const PACKAGEKIT: &str = "org.freedesktop.PackageKit";
const PACKAGEKIT_PATH: &str = "/org/freedesktop/PackageKit";
/// PackageKit filter `none`.
const FILTER_NONE: u64 = 1 << 1;
/// PackageKit transaction flag `only-trusted`.
const ONLY_TRUSTED: u64 = 1 << 1;
/// PackageKit statuses after downloading: install, update, cleanup, test commit, commit.
const INSTALLING: [u32; 5] = [9, 10, 11, 15, 16];
/// Debian's marker for installed updates that take effect after a restart.
const REBOOT_REQUIRED: &str = "/run/reboot-required";

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Status,
    EnableAutomaticLogin,
    DisableAutomaticLogin,
    CheckUpdates,
    InstallUpdates,
    RestartForUpdates,
    RollbackUpdates,
    RestartForRollback,
    CancelRollback,
    EnableAutomaticUpdates,
    DisableAutomaticUpdates,
    EnableAutomaticRestart,
    DisableAutomaticRestart,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    current_user: String,
    automatic_login_user: Option<String>,
    /// PackageKit package IDs with available updates; `None` until checked.
    updates: Option<Vec<String>>,
    /// Automatic updates downloaded an update that installs at the next restart.
    prepared: bool,
    /// Installed updates finish at the next restart.
    restart_required: bool,
    rollback_ready: bool,
    rollback_versions: Vec<(String, String)>,
    automatic_updates: bool,
    automatic_restart: bool,
    /// `VERSION` from `/etc/os-release`.
    current_version: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Run(Action),
    Loaded(u64, Result<State, String>),
    Progress(u64, Progress),
}

#[derive(Clone, Copy, Debug)]
pub enum Progress {
    Percent(u32),
    Installing,
}

#[derive(Clone, Debug, Default)]
pub struct MachinePage<const LOGIN: bool> {
    state: State,
    loaded: bool,
    error: Option<String>,
    busy: bool,
    revision: u64,
    /// The running action and its PackageKit progress, when known.
    activity: Option<Action>,
    progress: Option<u32>,
    installing: bool,
}

pub type SignInPage = MachinePage<true>;
pub type UpdatesPage = MachinePage<false>;

enum Event {
    Signal(zbus::Message),
    Percent(u32),
    Status(u32),
}

/// Runs one PackageKit transaction and returns the package IDs it reported,
/// sending the transaction's progress as it changes.
async fn packagekit<B>(
    conn: &zbus::Connection,
    method: &str,
    body: &B,
    progress: &UnboundedSender<Progress>,
) -> Result<Vec<String>, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let root = zbus::Proxy::new(conn, PACKAGEKIT, PACKAGEKIT_PATH, PACKAGEKIT)
        .await
        .map_err(|why| why.to_string())?;
    let path: OwnedObjectPath = root
        .call("CreateTransaction", &())
        .await
        .map_err(|why| why.to_string())?;
    let transaction = zbus::Proxy::new(
        conn,
        PACKAGEKIT,
        path,
        "org.freedesktop.PackageKit.Transaction",
    )
    .await
    .map_err(|why| why.to_string())?;
    transaction
        .call::<_, _, ()>("SetHints", &(vec!["interactive=true"],))
        .await
        .map_err(|why| why.to_string())?;
    let signals = transaction
        .receive_all_signals()
        .await
        .map_err(|why| why.to_string())?
        .map(Event::Signal);
    let percentages = transaction
        .receive_property_changed::<u32>("Percentage")
        .await
        .filter_map(|change| async move { change.get().await.ok() })
        .map(Event::Percent);
    let statuses = transaction
        .receive_property_changed::<u32>("Status")
        .await
        .filter_map(|change| async move { change.get().await.ok() })
        .map(Event::Status);
    let mut events = std::pin::pin!(futures::stream::select(
        signals,
        futures::stream::select(percentages, statuses),
    ));
    transaction
        .call_method(method, body)
        .await
        .map_err(|why| why.to_string())?;
    let mut packages = Vec::new();
    let mut error = None;
    while let Some(event) = events.next().await {
        let signal = match event {
            // PackageKit reports 101 while the percentage is unknown.
            Event::Percent(percent) if percent <= 100 => {
                let _ = progress.unbounded_send(Progress::Percent(percent));
                continue;
            }
            Event::Status(status) if INSTALLING.contains(&status) => {
                let _ = progress.unbounded_send(Progress::Installing);
                continue;
            }
            Event::Percent(_) | Event::Status(_) => continue,
            Event::Signal(signal) => signal,
        };
        let header = signal.header();
        match header.member().map(|member| member.as_str()) {
            Some("Package") => {
                let (_, id, _): (u32, String, String) =
                    signal.body().deserialize().map_err(|why| why.to_string())?;
                packages.push(id);
            }
            Some("ErrorCode") => {
                let (_, details): (u32, String) =
                    signal.body().deserialize().map_err(|why| why.to_string())?;
                error = Some(details);
            }
            Some("Finished") => break,
            _ => {}
        }
    }
    error.map_or(Ok(packages), Err)
}

/// Calls Yu OS machine settings (`yuos-desktop-login` and automatic update policy).
async fn system_settings(action: &str) -> Result<serde_json::Value, String> {
    yuos_sdk::yu_call_json_async_with_binary(
        "/usr/local/bin/yu",
        "settings",
        "system",
        ["__system-settings", action],
    )
    .await
    .map_err(|why| why.to_string())
}

async fn request<const LOGIN: bool>(
    action: Action,
    mut state: State,
    progress: UnboundedSender<Progress>,
) -> Result<State, String> {
    if LOGIN {
        let action_name = match action {
            Action::EnableAutomaticLogin => "enable-automatic-login",
            Action::DisableAutomaticLogin => "disable-automatic-login",
            _ => "status",
        };
        let response = system_settings(action_name).await?;
        state.current_user = response["current_user"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        state.automatic_login_user = response["automatic_login_user"].as_str().map(str::to_owned);
        return Ok(state);
    }

    let conn = zbus::Connection::system()
        .await
        .map_err(|why| why.to_string())?;
    state.current_version = std::fs::read_to_string("/etc/os-release").ok().and_then(|release| {
        release
            .lines()
            .find_map(|line| line.strip_prefix("VERSION="))
            .map(|version| version.trim_matches('"').to_string())
    });
    let mut policy = None;
    match action {
        Action::Status | Action::EnableAutomaticLogin | Action::DisableAutomaticLogin => {}
        Action::CheckUpdates => {
            packagekit(&conn, "RefreshCache", &(false,), &progress).await?;
            state.updates =
                Some(packagekit(&conn, "GetUpdates", &(FILTER_NONE,), &progress).await?);
        }
        Action::InstallUpdates => {
            let ids = state.updates.clone().unwrap_or_default();
            packagekit(&conn, "UpdatePackages", &(ONLY_TRUSTED, ids), &progress).await?;
            state.updates =
                Some(packagekit(&conn, "GetUpdates", &(FILTER_NONE,), &progress).await?);
        }
        Action::RestartForUpdates if state.prepared => {
            system_settings("restart-for-updates").await?;
        }
        Action::RestartForUpdates => {
            zbus::Proxy::new(
                &conn,
                "org.freedesktop.login1",
                "/org/freedesktop/login1",
                "org.freedesktop.login1.Manager",
            )
            .await
            .map_err(|why| why.to_string())?
            .call::<_, _, ()>("Reboot", &(true,))
            .await
            .map_err(|why| why.to_string())?;
        }
        Action::EnableAutomaticUpdates => {
            policy = Some(system_settings("enable-automatic-updates").await?)
        }
        Action::DisableAutomaticUpdates => {
            policy = Some(system_settings("disable-automatic-updates").await?)
        }
        Action::EnableAutomaticRestart => {
            policy = Some(system_settings("enable-automatic-restart").await?)
        }
        Action::DisableAutomaticRestart => {
            policy = Some(system_settings("disable-automatic-restart").await?)
        }
        Action::RollbackUpdates => {
            policy = Some(system_settings("rollback-updates").await?)
        }
        Action::CancelRollback => {
            policy = Some(system_settings("cancel-updates").await?)
        }
        Action::RestartForRollback => {
            policy = Some(system_settings("restart-for-updates").await?)
        }
    }

    state.restart_required = std::path::Path::new(REBOOT_REQUIRED).exists();
    let policy = match policy {
        Some(policy) => policy,
        None => system_settings("status").await?,
    };
    state.automatic_updates = policy["updates"]["automatic_updates"] == true;
    state.automatic_restart = policy["updates"]["automatic_restart"] == true;
    let ready = policy["updates"]["ready"] == true;
    state.rollback_ready = ready && policy["updates"]["rollback_pending"] == true;
    state.prepared = ready && !state.rollback_ready;
    state.rollback_versions = policy["updates"]["rollback"]["packages"]
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    Ok(state)
}

fn message<const LOGIN: bool>(message: Message) -> pages::Message {
    pages::Message::MachineSettings(LOGIN, message)
}

impl<const LOGIN: bool> page::AutoBind<pages::Message> for MachinePage<LOGIN> {}

impl<const LOGIN: bool> page::Page<pages::Message> for MachinePage<LOGIN> {
    fn set_id(&mut self, _: page::Entity) {}

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<pages::Message>>,
    ) -> Option<page::Content> {
        let content =
            Section::default().view::<Self>(|_, page, _| page.view().map(message::<LOGIN>));
        Some(vec![sections.insert(content)])
    }

    fn info(&self) -> page::Info {
        if LOGIN {
            page::Info::new("sign-in", "system-users-symbolic")
                .title(fl!("yuos-sign-in"))
                .description(fl!("yuos-sign-in-description"))
        } else {
            page::Info::new("system-updates", "system-software-update-symbolic")
                .title(fl!("yuos-system-updates"))
                .description(fl!("yuos-update-description"))
        }
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        if self.busy {
            Task::none()
        } else {
            self.start(Action::Status)
        }
    }
}

impl<const LOGIN: bool> MachinePage<LOGIN> {
    fn start(&mut self, action: Action) -> Task<pages::Message> {
        self.busy = true;
        self.error = None;
        self.activity = Some(action);
        self.progress = None;
        self.installing = false;
        self.revision += 1;
        let revision = self.revision;
        let state = self.state.clone();
        let (sender, receiver) = futures::channel::mpsc::unbounded();
        let progress =
            receiver.map(move |progress| message::<LOGIN>(Message::Progress(revision, progress)));
        let done = futures::stream::once(async move {
            message::<LOGIN>(Message::Loaded(
                revision,
                request::<LOGIN>(action, state, sender).await,
            ))
        });
        Task::stream(futures::stream::select(progress, done))
    }

    pub fn update(&mut self, input: Message) -> Task<pages::Message> {
        match input {
            Message::Run(action) if !self.busy => return self.start(action),
            Message::Loaded(revision, result) if revision == self.revision => {
                self.busy = false;
                match result {
                    Ok(state) => {
                        self.state = state;
                        self.loaded = true;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            Message::Progress(revision, progress) if revision == self.revision => match progress {
                Progress::Percent(percent) => self.progress = Some(percent),
                Progress::Installing => self.installing = true,
            },
            _ => {}
        }
        Task::none()
    }

    fn view(&self) -> cosmic::Element<'_, Message> {
        let mut content = crate::widget::yuos_list_column();
        if let Some(error) = &self.error {
            content = content.add(text::body(error));
        }
        if self.busy {
            let label = match self.activity {
                Some(Action::CheckUpdates) => fl!("yuos-update-checking"),
                Some(Action::InstallUpdates) if self.installing => fl!("yuos-update-installing"),
                Some(Action::InstallUpdates) => fl!("yuos-update-downloading"),
                _ => fl!("yuos-settings-working"),
            };
            let mut activity = cosmic::widget::column::with_capacity(2)
                .spacing(8)
                .push(text::body(label));
            if let Some(percent) = self.progress {
                activity = activity.push(
                    cosmic::iced::widget::progress_bar(0.0..=100.0, percent as f32)
                        .length(Length::Fill)
                        .girth(Length::Fixed(6.0))
                        .class(crate::theme::progress_bar_style()),
                );
            }
            content = content.add(activity);
        }
        if !self.loaded {
            if !self.busy {
                content =
                    content.add(self.button(fl!("yuos-settings-refresh"), Action::Status, true));
            }
            return content.apply(cosmic::Element::from);
        }
        let state = &self.state;
        if LOGIN {
            let description = match state.automatic_login_user.as_deref() {
                Some(user) => fl!("yuos-login-on", user = user),
                None => fl!("yuos-login-off"),
            };
            let (label, action) =
                if state.automatic_login_user.as_deref() == Some(state.current_user.as_str()) {
                    (fl!("yuos-login-disable"), Action::DisableAutomaticLogin)
                } else {
                    (fl!("yuos-login-enable"), Action::EnableAutomaticLogin)
                };
            content = content
                .add(text::body(fl!("yuos-sign-in-description")))
                .add(
                    settings::item::builder(fl!("yuos-auto-login"))
                        .description(description)
                        .flex_control(self.button(label, action, !self.busy)),
                );
            if state
                .automatic_login_user
                .as_deref()
                .is_some_and(|user| user != state.current_user)
            {
                content = content.add(self.button(
                    fl!("yuos-login-disable"),
                    Action::DisableAutomaticLogin,
                    !self.busy,
                ));
            }
        } else {
            let enabled = !self.busy;
            let status = if state.prepared {
                fl!("yuos-update-ready")
            } else if state.restart_required {
                fl!("yuos-update-restart-required")
            } else {
                match &state.updates {
                    None => fl!("yuos-update-unchecked"),
                    Some(updates) if updates.is_empty() => fl!("yuos-update-current"),
                    Some(_) => fl!("yuos-update-available"),
                }
            };
            content = content.add(text::body(status));
            if let Some(version) = &state.current_version {
                content = content.add(settings::flex_item(
                    fl!("yuos-update-current-version"),
                    text::body(version),
                ));
            }
            let os_version = state.updates.iter().flatten().find_map(|id| {
                let mut fields = id.split(';');
                (fields.next() == Some("yuos-base")).then(|| fields.next()).flatten()
            });
            if let Some(version) = os_version {
                let version = version.split_once(':').map_or(version, |(_, version)| version);
                content = content.add(settings::flex_item(
                    fl!("yuos-update-new-version"),
                    text::body(version),
                ));
            }
            if state.prepared || state.restart_required {
                content = content.add(text::body(fl!("yuos-update-save-work"))).add(
                    crate::widget::suggested_button(fl!("yuos-update-restart"))
                        .on_press_maybe(enabled.then_some(Message::Run(Action::RestartForUpdates))),
                );
            } else {
                content = content.add(self.button(
                    fl!("yuos-update-check"),
                    Action::CheckUpdates,
                    enabled,
                ));
                if state.updates.as_ref().is_some_and(|updates| !updates.is_empty()) {
                    content = content.add(
                        crate::widget::suggested_button(fl!("yuos-update-install"))
                            .on_press_maybe(enabled.then_some(Message::Run(Action::InstallUpdates))),
                    );
                }
            }
            content = content.add(
                settings::item::builder(fl!("yuos-update-automatic"))
                    .description(fl!("yuos-update-automatic-help"))
                    .toggler_maybe(
                        state.automatic_updates,
                        enabled.then_some(|on| {
                            Message::Run(if on {
                                Action::EnableAutomaticUpdates
                            } else {
                                Action::DisableAutomaticUpdates
                            })
                        }),
                    ),
            );
            if state.automatic_updates {
                content = content.add(
                    settings::item::builder(fl!("yuos-update-auto-restart"))
                        .description(fl!("yuos-update-auto-restart-help"))
                        .toggler_maybe(
                            state.automatic_restart,
                            enabled.then_some(|on| {
                                Message::Run(if on {
                                    Action::EnableAutomaticRestart
                                } else {
                                    Action::DisableAutomaticRestart
                                })
                            }),
                        ),
                );
            }
            if state.rollback_ready {
                content = content
                    .add(text::body(fl!("yuos-update-rollback-ready")))
                    .add(self.button(
                        fl!("yuos-update-rollback-restart"),
                        Action::RestartForRollback,
                        enabled,
                    ))
                    .add(self.button(fl!("cancel"), Action::CancelRollback, enabled));
            } else if !state.rollback_versions.is_empty() {
                let mut rollback = settings::item::builder(fl!("yuos-update-rollback"));
                if let Some((_, version)) = state
                    .rollback_versions
                    .iter()
                    .find(|(package, _)| package == "yuos-base")
                {
                    let version = version.split_once(':').map_or(version.as_str(), |(_, version)| version);
                    rollback = rollback.description(format!("Yu OS {version}"));
                }
                content = content.add(
                    rollback.flex_control(self.button(
                        fl!("yuos-update-rollback"),
                        Action::RollbackUpdates,
                        enabled && !state.prepared,
                    )),
                );
            }
        }
        content.apply(cosmic::Element::from)
    }

    fn button(&self, label: String, action: Action, enabled: bool) -> cosmic::Element<'_, Message> {
        crate::widget::standard_button(label)
            .on_press_maybe(enabled.then_some(Message::Run(action)))
            .into()
    }
}
