// SPDX-License-Identifier: GPL-3.0-only
//! Sign-in via Yu OS boot login (`yuos-desktop-login`) and system updates: the Yu OS update
//! service checks and downloads signed updates, which install at the next restart before sign-in.

use crate::widget::text;
use cosmic::Task;
use cosmic::iced::{Alignment, Length};
use cosmic::widget::{column, container, row, settings};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use slotmap::SlotMap;
use yuos_settings_page::{self as page, Section, section};

use crate::pages;

/// Debian's marker for installed updates that take effect after a restart.
const REBOOT_REQUIRED: &str = "/run/reboot-required";

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Status,
    EnableAutomaticLogin,
    DisableAutomaticLogin,
    CheckUpdates,
    DownloadUpdates,
    RestartForUpdates,
    RollbackUpdates,
    RestartForRollback,
    CancelInstall,
    EnableAutomaticUpdates,
    DisableAutomaticUpdates,
    EnableAutomaticRestart,
    DisableAutomaticRestart,
}

#[derive(Clone, Debug, Default)]
pub struct State {
    current_user: String,
    automatic_login_user: Option<String>,
    /// Yu OS packages with their new versions; `None` until checked.
    updates: Option<Vec<(String, String)>>,
    /// A downloaded update installs at the next restart, before sign-in.
    prepared: bool,
    /// Why the last check, download or installation failed.
    failure: Option<String>,
    /// Packages installed by other means finish at the next restart.
    restart_required: bool,
    rollback_ready: bool,
    rollback_versions: Vec<(String, String)>,
    automatic_updates: bool,
    automatic_restart: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Run(Action),
    Loaded(u64, Result<State, String>),
    Progress(u64, Job),
}

/// What the update service is doing.
#[derive(Clone, Copy, Debug)]
pub enum Job {
    Checking,
    /// The percent downloaded.
    Downloading(u32),
}

#[derive(Clone, Debug, Default)]
pub struct MachinePage<const LOGIN: bool> {
    state: State,
    loaded: bool,
    error: Option<String>,
    busy: bool,
    revision: u64,
    job: Option<Job>,
    version: Option<String>,
}

pub type SignInPage = MachinePage<true>;
pub type UpdatesPage = MachinePage<false>;

/// Calls Yu OS machine settings (`yuos-desktop-login` and automatic update policy).
pub async fn system_settings(action: &str) -> Result<serde_json::Value, String> {
    yuos_sdk::yu_call_json_async_with_binary(
        "/usr/local/bin/yu",
        "settings",
        "system",
        ["__system-settings", action],
    )
    .await
    .map_err(|why| if why.is_denied() { String::new() } else { why.to_string() })
}

/// Waits for the update service to finish, reporting what it does meanwhile.
async fn finish(
    mut policy: serde_json::Value,
    progress: &UnboundedSender<Job>,
) -> Result<serde_json::Value, String> {
    while policy["updates"]["busy"] == true {
        let job = match policy["updates"]["phase"].as_str() {
            Some("checking") => Some(Job::Checking),
            Some("downloading") => Some(Job::Downloading(
                policy["updates"]["progress"].as_u64().unwrap_or(0) as u32,
            )),
            _ => None,
        };
        if let Some(job) = job {
            let _ = progress.unbounded_send(job);
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        policy = system_settings("status").await?;
    }
    Ok(policy)
}

/// Runs `action` and reads the new state. The error is empty when no valid
/// password was entered: nothing changed, and there is nothing to report.
async fn request<const LOGIN: bool>(
    action: Action,
    mut state: State,
    progress: UnboundedSender<Job>,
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

    let mut policy = None;
    match action {
        Action::Status | Action::EnableAutomaticLogin | Action::DisableAutomaticLogin => {}
        Action::CheckUpdates => policy = Some(system_settings("check-updates").await?),
        Action::DownloadUpdates => policy = Some(system_settings("prepare-updates").await?),
        Action::RestartForUpdates if state.prepared => {
            system_settings("restart-for-updates").await?;
        }
        Action::RestartForUpdates => {
            let conn = zbus::Connection::system()
                .await
                .map_err(|why| why.to_string())?;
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
            .map_err(|why| {
                if crate::utils::not_authorized(&why) { String::new() } else { why.to_string() }
            })?;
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
        Action::CancelInstall => {
            policy = Some(system_settings("cancel-updates").await?)
        }
        Action::RestartForRollback => {
            policy = Some(system_settings("restart-for-updates").await?)
        }
    }

    state.restart_required = std::path::Path::new(REBOOT_REQUIRED).exists();
    let mut policy = match policy {
        Some(policy) => policy,
        None => system_settings("status").await?,
    };
    if matches!(
        action,
        Action::Status | Action::CheckUpdates | Action::DownloadUpdates
    ) {
        policy = finish(policy, &progress).await?;
    }
    let updates = &policy["updates"];
    state.automatic_updates = updates["automatic_updates"] == true;
    state.automatic_restart = updates["automatic_restart"] == true;
    let ready = updates["ready"] == true;
    state.rollback_ready = ready && updates["rollback_pending"] == true;
    state.prepared = ready && !state.rollback_ready;
    let phase = updates["phase"].as_str().unwrap_or_default();
    // Once downloaded, an update is no longer one that is available.
    state.updates = matches!(phase, "available" | "up-to-date" | "ready" | "installed").then(|| {
        updates["packages"]
            .as_array()
            .filter(|_| !ready)
            .into_iter()
            .flatten()
            .filter_map(|item| {
                Some((
                    item["package"].as_str()?.to_owned(),
                    item["version"].as_str()?.to_owned(),
                ))
            })
            .collect()
    });
    state.failure = matches!(phase, "failed" | "install-failed")
        .then(|| updates["error"].as_str().unwrap_or_default().to_owned())
        .filter(|error| !error.is_empty());
    state.rollback_versions = updates["rollback"]["packages"]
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
            page::Info::new("system-updates", "view-refresh-symbolic")
                .title(fl!("yuos-system-updates"))
                .description(fl!("yuos-update-description"))
        }
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        self.version = crate::utils::os_version();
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
        self.job = match action {
            Action::CheckUpdates => Some(Job::Checking),
            Action::DownloadUpdates => Some(Job::Downloading(0)),
            _ => None,
        };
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
                self.job = None;
                match result {
                    Ok(state) => {
                        self.error = state.failure.clone();
                        self.state = state;
                        self.loaded = true;
                    }
                    Err(error) => self.error = (!error.is_empty()).then_some(error),
                }
            }
            Message::Progress(revision, job) if revision == self.revision => {
                // The bar only grows.
                self.job = Some(match (self.job, job) {
                    (Some(Job::Downloading(before)), Job::Downloading(now)) => {
                        Job::Downloading(before.max(now))
                    }
                    (_, job) => job,
                });
            }
            _ => {}
        }
        Task::none()
    }

    fn view(&self) -> cosmic::Element<'_, Message> {
        if LOGIN {
            self.sign_in_view()
        } else {
            self.updates_view()
        }
    }

    fn sign_in_view(&self) -> cosmic::Element<'_, Message> {
        let state = &self.state;
        let card = self.loaded.then(|| {
            let description = match state.automatic_login_user.as_deref() {
                _ if self.busy => fl!("yuos-settings-working"),
                Some(user) => fl!("yuos-login-on", user = user),
                None => fl!("yuos-login-off"),
            };
            crate::widget::yuos_list_column().add(
                settings::item::builder(fl!("yuos-auto-login"))
                    .description(description)
                    .toggler_maybe(
                        state.automatic_login_user.is_some(),
                        (!self.busy).then_some(|on| {
                            Message::Run(if on {
                                Action::EnableAutomaticLogin
                            } else {
                                Action::DisableAutomaticLogin
                            })
                        }),
                    ),
            )
        });
        column::with_capacity(4)
            .spacing(8)
            .push_maybe(card)
            .push_maybe(self.error.as_ref().map(crate::widget::notice))
            .push_maybe((!self.loaded && !self.busy).then(|| {
                crate::widget::button_bar([self.button(
                    fl!("yuos-settings-refresh"),
                    Action::Status,
                    true,
                )])
            }))
            .into()
    }

    fn updates_view(&self) -> cosmic::Element<'_, Message> {
        let state = &self.state;
        let enabled = !self.busy;
        let pending = state.updates.as_ref().is_some_and(|updates| !updates.is_empty());
        let restart = state.prepared || state.restart_required;
        let new_version = state.updates.iter().flatten().find_map(|(package, version)| {
            (package == "yuos-base")
                .then(|| version.split_once(':').map_or(version.as_str(), |(_, version)| version))
        });

        let status = match self.job {
            Some(Job::Checking) => fl!("yuos-update-checking"),
            Some(Job::Downloading(_)) => fl!("yuos-update-downloading"),
            None if self.busy => fl!("yuos-settings-working"),
            None => {
                if let Some(version) = new_version {
                    fl!("yuos-update-new-available", version = version)
                } else if pending {
                    fl!("yuos-update-available")
                } else if state.prepared {
                    fl!("yuos-update-ready")
                } else if state.restart_required {
                    fl!("yuos-update-restart-required")
                } else if state.updates.is_some() {
                    fl!("yuos-update-current")
                } else {
                    fl!("yuos-update-unchecked")
                }
            }
        };

        let title = match &self.version {
            Some(version) => format!("Yu OS {version}"),
            None => "Yu OS".to_owned(),
        };
        let progress = match self.job {
            Some(Job::Downloading(percent)) => Some(
                container(cosmic::widget::meter(
                    percent as f32 / 100.0,
                    1,
                    crate::theme::meter,
                ))
                .padding([8, 0, 0, 0]),
            ),
            _ => None,
        };
        let info = column::with_capacity(5)
            .spacing(2)
            .width(Length::Fill)
            .push(text::title3(title))
            .push(text::body(status).class(crate::theme::secondary_text()))
            .push_maybe((restart && enabled).then(|| {
                text::caption(fl!("yuos-update-save-work")).class(crate::theme::secondary_text())
            }))
            .push_maybe(progress);
        let check = || self.button(fl!("yuos-update-check"), Action::CheckUpdates, true);
        let download = || self.prominent(fl!("yuos-update-download"), Action::DownloadUpdates);
        let restart_label = fl!("yuos-update-restart");
        let actions: Vec<cosmic::Element<'_, Message>> = if self.busy {
            match self.job {
                Some(Job::Checking) => {
                    vec![cosmic::widget::indeterminate_circular().size(24.0).into()]
                }
                _ => Vec::new(),
            }
        } else if !self.loaded {
            vec![self.button(fl!("yuos-settings-refresh"), Action::Status, true)]
        } else if state.prepared {
            vec![
                self.button(fl!("cancel"), Action::CancelInstall, true),
                self.prominent(fl!("yuos-update-restart-install"), Action::RestartForUpdates),
            ]
        } else {
            match (state.restart_required, pending) {
                (true, true) => vec![
                    self.button(restart_label, Action::RestartForUpdates, true),
                    download(),
                ],
                (true, false) => vec![
                    check(),
                    self.prominent(restart_label, Action::RestartForUpdates),
                ],
                (false, true) => vec![download()],
                (false, false) => vec![check()],
            }
        };
        let hero = container(
            row::with_capacity(3)
                .spacing(16)
                .align_y(Alignment::Center)
                .push(crate::widget::icons::yuos_tile(56.0))
                .push(info)
                .push_maybe((!actions.is_empty()).then(|| row::with_children(actions).spacing(8))),
        )
        .width(Length::Fill)
        .padding(18)
        .class(crate::theme::section_card());

        let mut page = column::with_capacity(4)
            .spacing(22)
            .push(hero)
            .push_maybe(self.error.as_ref().map(crate::widget::notice));
        if !self.loaded {
            return page.into();
        }

        let mut automatic = crate::widget::yuos_list_column().add(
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
            automatic = automatic.add(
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
        page = page.push(automatic);

        if state.rollback_ready {
            page = page.push(
                crate::widget::yuos_list_column().add(
                    settings::item::builder(fl!("yuos-update-rollback"))
                        .description(fl!("yuos-update-rollback-ready"))
                        .control(
                            row::with_capacity(2)
                                .spacing(8)
                                .push(self.button(fl!("cancel"), Action::CancelInstall, enabled))
                                .push(self.button(
                                    fl!("yuos-update-rollback-restart"),
                                    Action::RestartForRollback,
                                    enabled,
                                )),
                        ),
                ),
            );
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
            page = page.push(crate::widget::yuos_list_column().add(rollback.control(self.button(
                fl!("yuos-update-rollback-action"),
                Action::RollbackUpdates,
                enabled && !state.prepared,
            ))));
        }
        page.into()
    }

    fn prominent(&self, label: String, action: Action) -> cosmic::Element<'_, Message> {
        crate::widget::suggested_button(label)
            .on_press(Message::Run(action))
            .into()
    }

    fn button(&self, label: String, action: Action, enabled: bool) -> cosmic::Element<'_, Message> {
        crate::widget::standard_button(label)
            .on_press_maybe(enabled.then_some(Message::Run(action)))
            .into()
    }
}
