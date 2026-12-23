// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;
use std::process::Stdio;

use cosmic::iced::{Alignment, Length, clipboard};
use cosmic::widget::{self, button, column, container, row, settings, space};
use cosmic::{Element, Task};
use serde::Deserialize;
use slotmap::SlotMap;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use yuos_settings_page::{self as page, Section, section};

use crate::pages;
use crate::widget::text;

#[derive(Clone, Debug, Deserialize)]
pub struct CredentialItem {
    pub name: String,
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub min_tier: u8,
    #[serde(default)]
    pub stored_at: String,
    #[serde(default)]
    pub expired: bool,
    #[serde(default)]
    pub key_source: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub agent_access: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct VaultSnapshot {
    pub logins: Vec<CredentialItem>,
    pub others: Vec<CredentialItem>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Loaded(Result<VaultSnapshot, String>),
    SearchChanged(String),
    ToggleAdd,
    DraftSite(String),
    DraftUsername(String),
    DraftPassword(String),
    DraftTogglePassword,
    DraftAgentAccess(String),
    SaveNew,
    Saved(Result<(), String>),
    ToggleReveal { namespace: String, name: String },
    Revealed { key: String, result: Result<String, String> },
    CopySecret { namespace: String, name: String },
    Copied { key: String, result: Result<String, String> },
    SetAccess { namespace: String, name: String, access: String },
    Delete { namespace: String, name: String },
    Menu(Option<String>),
    AuthPassword(String),
    AuthSubmit,
    AuthCancel,
    AuthChecked(bool),
    ActionDone(Result<String, String>),
}

struct AuthPrompt {
    pending: Message,
    password: String,
    checking: bool,
    failed: bool,
}

#[derive(Default)]
pub struct Page {
    snapshot: VaultSnapshot,
    loading: bool,
    search: String,
    adding: bool,
    draft_site: String,
    draft_username: String,
    draft_password: String,
    draft_show_password: bool,
    draft_agent_access: String,
    revealed: BTreeMap<String, String>,
    unlocked: bool,
    auth: Option<AuthPrompt>,
    copied_key: Option<String>,
    menu: Option<String>,
    notice: Option<String>,
    error: Option<String>,
}

static PASSWORD_INPUT: std::sync::LazyLock<widget::Id> = std::sync::LazyLock::new(widget::Id::unique);

fn item_key(namespace: &str, name: &str) -> String {
    format!("{namespace}/{name}")
}

fn agent_access_label(access: &str) -> String {
    match access {
        "allow" => fl!("passwords-agent-allow"),
        "ask" => fl!("passwords-agent-ask"),
        _ => fl!("passwords-agent-deny"),
    }
}

async fn run_yu_credential(
    args: &[String],
    stdin_input: Option<Vec<u8>>,
) -> Result<serde_json::Value, String> {
    let mut cmd = Command::new("/usr/local/bin/yu");
    cmd.env_remove("YUOS_DATA_DIR")
        .env_remove("YUOS_CREDENTIALS_DIR")
        .env("YUOS_APP_ID", "yuos-settings")
        .arg("credential")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_input.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let not_run = |error: std::io::Error| {
        fl!(
            "error-command",
            command = "yu credential",
            error = error.to_string()
        )
    };
    let mut child = cmd.spawn().map_err(not_run)?;

    if let Some(bytes) = stdin_input {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&bytes).await.map_err(not_run)?;
        }
    }

    let output = child.wait_with_output().await.map_err(not_run)?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let msg = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            fl!(
                "error-exit",
                command = "yu credential",
                status = output.status.to_string()
            )
        };
        return Err(msg);
    }

    if stdout.is_empty() {
        Ok(serde_json::Value::Null)
    } else {
        serde_json::from_str(&stdout).map_err(|e| fl!("error-response", error = e.to_string()))
    }
}

async fn load_snapshot() -> Result<VaultSnapshot, String> {
    let ns_val = run_yu_credential(&["list".into()], None).await?;
    let ns_names: Vec<String> = ns_val
        .get("namespaces")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| entry.get("namespace").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let mut logins = Vec::new();
    let mut others = Vec::new();
    for ns in ns_names {
        let list_val = run_yu_credential(&["list".into(), "--namespace".into(), ns.clone()], None).await?;
        let Some(items) = list_val.get("credentials").and_then(|v| v.as_array()) else {
            continue;
        };
        for raw in items {
            if let Ok(mut item) = serde_json::from_value::<CredentialItem>(raw.clone()) {
                if item.namespace.is_empty() {
                    item.namespace = ns.clone();
                }
                if item.namespace == "logins" || item.kind.as_deref() == Some("login") {
                    logins.push(item);
                } else {
                    others.push(item);
                }
            }
        }
    }

    logins.sort_by(|a, b| {
        let a_label = a.title.as_deref().or(a.origin.as_deref()).unwrap_or(&a.name);
        let b_label = b.title.as_deref().or(b.origin.as_deref()).unwrap_or(&b.name);
        a_label
            .to_ascii_lowercase()
            .cmp(&b_label.to_ascii_lowercase())
            .then_with(|| a.username.cmp(&b.username))
    });
    others.sort_by(|a, b| a.namespace.cmp(&b.namespace).then_with(|| a.name.cmp(&b.name)));

    Ok(VaultSnapshot {
        logins,
        others,
    })
}

/// Checks the person's own login password. Standard accounts cannot use sudo.
async fn verify_password(password: String) -> bool {
    let user = std::env::var("USER").unwrap_or_default();
    let Ok(mut child) = Command::new("su")
        .args(["-c", "/bin/true", &user])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes()).await;
    }
    child.wait().await.is_ok_and(|s| s.success())
}

async fn load_secret_value(namespace: String, name: String) -> Result<String, String> {
    let val = run_yu_credential(
        &["load".into(), name, "--namespace".into(), namespace],
        None,
    )
    .await?;
    val.get("value")
        .and_then(|v| v.as_str())
        .map(String::from)
        .ok_or_else(|| fl!("error-response", error = "value"))
}

fn login_record_name(origin: &str, host: &str, username: &str) -> String {
    let mut slug = String::new();
    let mut prev_sep = false;
    for ch in host.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !slug.is_empty() {
            slug.push('_');
            prev_sep = true;
        }
        if slug.len() >= 32 {
            break;
        }
    }
    let slug = slug.trim_matches('_');
    let slug = if slug.is_empty() { "site" } else { slug };

    // Deterministic FNV-1a 64-bit tag for (origin, username) uniqueness.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in origin
        .as_bytes()
        .iter()
        .chain(std::iter::once(&0u8))
        .chain(username.to_ascii_lowercase().as_bytes().iter())
    {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("login_{slug}_{hash:010x}")
}

fn normalize_site_input(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(fl!("passwords-site-required"));
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = url::Url::parse(&with_scheme).map_err(|_| fl!("passwords-site-invalid"))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(fl!("passwords-site-invalid"));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| fl!("passwords-site-invalid"))?
        .to_ascii_lowercase();
    let default_port = if scheme == "https" { 443 } else { 80 };
    let origin = match parsed.port() {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    };
    Ok((origin, host))
}

impl page::AutoBind<pages::Message> for Page {}

impl page::Page<pages::Message> for Page {
    fn set_id(&mut self, _: page::Entity) {}

    fn info(&self) -> page::Info {
        page::Info::new("passwords", "dialog-password-symbolic").title(fl!("passwords"))
    }

    fn content(
        &self,
        sections: &mut SlotMap<section::Entity, Section<pages::Message>>,
    ) -> Option<page::Content> {
        let content = Section::default()
            .view::<Self>(|_, page, _| page.view().map(pages::Message::Passwords));
        Some(vec![sections.insert(content)])
    }

    fn on_enter(&mut self) -> Task<pages::Message> {
        self.revealed.clear();
        self.copied_key = None;
        self.update(Message::Refresh)
    }

    fn dialog(&self) -> Option<Element<'_, pages::Message>> {
        self.auth_dialog().map(|e| e.map(pages::Message::Passwords))
    }

    fn on_leave(&mut self) -> Task<pages::Message> {
        self.revealed.clear();
        self.draft_password.clear();
        self.unlocked = false;
        self.auth = None;
        Task::none()
    }
}

impl Page {
    fn ask_password(&mut self, pending: Message) -> Task<pages::Message> {
        self.auth = Some(AuthPrompt {
            pending,
            password: String::new(),
            checking: false,
            failed: false,
        });
        widget::text_input::focus(PASSWORD_INPUT.clone())
    }

    fn auth_dialog(&self) -> Option<Element<'_, Message>> {
        let auth = self.auth.as_ref()?;
        let mut input = widget::text_input::secure_input(
            fl!("passwords-unlock-password"),
            &auth.password,
            None,
            true,
        )
        .id(PASSWORD_INPUT.clone())
        .style(crate::theme::text_input())
        .size(13.0);
        if !auth.checking {
            input = input
                .on_input(Message::AuthPassword)
                .on_submit(|_| Message::AuthSubmit);
        }
        let mut controls = column::with_capacity(2).spacing(8).push(input);
        if auth.failed {
            controls = controls.push(
                text::caption(fl!("passwords-unlock-wrong"))
                    .size(12.0)
                    .class(crate::theme::danger_text()),
            );
        }
        let unlock = button::custom(
            container(text::body(fl!("passwords-unlock-confirm")).size(13.0)).padding([4, 14]),
        )
        .padding(0)
        .class(crate::theme::primary_button())
        .on_press_maybe((!auth.checking && !auth.password.is_empty()).then_some(Message::AuthSubmit));
        let cancel = button::custom(
            container(text::body(fl!("cancel")).size(13.0)).padding([4, 14]),
        )
        .padding(0)
        .class(crate::theme::secondary_button())
        .on_press(Message::AuthCancel);
        Some(
            crate::widget::dialog()
                .title(fl!("passwords-unlock-title"))
                .body(fl!("passwords-unlock-body"))
                .control(controls)
                .primary_action(unlock)
                .secondary_action(cancel)
                .into(),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<pages::Message> {
        match message {
            Message::Refresh => {
                self.loading = true;
                self.error = None;
                return Task::future(async move {
                    pages::Message::Passwords(Message::Loaded(load_snapshot().await))
                });
            }
            Message::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok(snapshot) => {
                        self.snapshot = snapshot;
                        self.error = None;
                    }
                    Err(err) => {
                        self.error = Some(err);
                    }
                }
            }
            Message::SearchChanged(q) => {
                self.search = q;
            }
            Message::ToggleAdd => {
                self.adding = !self.adding;
                self.error = None;
                if self.adding && self.draft_agent_access.is_empty() {
                    self.draft_agent_access = "deny".into();
                }
                if !self.adding {
                    self.draft_site.clear();
                    self.draft_username.clear();
                    self.draft_password.clear();
                    self.draft_show_password = false;
                }
            }
            Message::DraftSite(v) => self.draft_site = v,
            Message::DraftUsername(v) => self.draft_username = v,
            Message::DraftPassword(v) => self.draft_password = v,
            Message::DraftTogglePassword => self.draft_show_password = !self.draft_show_password,
            Message::DraftAgentAccess(access) => self.draft_agent_access = access,
            Message::SaveNew => {
                let (origin, host) = match normalize_site_input(&self.draft_site) {
                    Ok(pair) => pair,
                    Err(err) => {
                        self.error = Some(err);
                        return Task::none();
                    }
                };
                let password = self.draft_password.clone();
                if password.is_empty() {
                    self.error = Some(fl!("passwords-password-required"));
                    return Task::none();
                }
                let username = self.draft_username.trim().to_string();
                let access = if self.draft_agent_access.is_empty() {
                    "deny".to_string()
                } else {
                    self.draft_agent_access.clone()
                };
                let name = login_record_name(&origin, &host, &username);
                self.error = None;
                self.notice = None;
                return Task::future(async move {
                    let mut args = vec![
                        "store".into(),
                        name,
                        "--value-stdin".into(),
                        "--namespace".into(),
                        "logins".into(),
                        "--tier".into(),
                        "0".into(),
                        "--kind".into(),
                        "login".into(),
                        "--origin".into(),
                        origin,
                        "--title".into(),
                        host,
                        "--agent-access".into(),
                        access,
                    ];
                    if !username.is_empty() {
                        args.push("--username".into());
                        args.push(username);
                    }
                    let res = run_yu_credential(&args, Some(password.into_bytes()))
                        .await
                        .map(|_| ());
                    pages::Message::Passwords(Message::Saved(res))
                });
            }
            Message::Saved(result) => match result {
                Ok(()) => {
                    self.adding = false;
                    self.draft_site.clear();
                    self.draft_username.clear();
                    self.draft_password.clear();
                    self.draft_show_password = false;
                    self.notice = Some(fl!("passwords-saved"));
                    return self.update(Message::Refresh);
                }
                Err(err) => self.error = Some(err),
            },
            Message::ToggleReveal { namespace, name } => {
                let key = item_key(&namespace, &name);
                if self.revealed.remove(&key).is_some() {
                    return Task::none();
                }
                if !self.unlocked {
                    return self.ask_password(Message::ToggleReveal { namespace, name });
                }
                return Task::future(async move {
                    let result = load_secret_value(namespace, name).await;
                    pages::Message::Passwords(Message::Revealed { key, result })
                });
            }
            Message::Revealed { key, result } => match result {
                Ok(value) => {
                    self.revealed.insert(key, value);
                    self.error = None;
                }
                Err(err) => self.error = Some(err),
            },
            Message::CopySecret { namespace, name } => {
                if !self.unlocked {
                    return self.ask_password(Message::CopySecret { namespace, name });
                }
                let key = item_key(&namespace, &name);
                if let Some(value) = self.revealed.get(&key).cloned() {
                    self.copied_key = Some(key);
                    return clipboard::write(value);
                }
                return Task::future(async move {
                    let result = load_secret_value(namespace, name).await;
                    pages::Message::Passwords(Message::Copied { key, result })
                });
            }
            Message::Copied { key, result } => match result {
                Ok(value) => {
                    self.copied_key = Some(key);
                    self.error = None;
                    return clipboard::write(value);
                }
                Err(err) => self.error = Some(err),
            },
            Message::SetAccess {
                namespace,
                name,
                access,
            } => {
                self.menu = None;
                self.error = None;
                return Task::future(async move {
                    let res = run_yu_credential(
                        &[
                            "set-access".into(),
                            name,
                            access,
                            "--namespace".into(),
                            namespace,
                        ],
                        None,
                    )
                    .await
                    .map(|_| String::new());
                    pages::Message::Passwords(Message::ActionDone(res))
                });
            }
            Message::Menu(key) => self.menu = key,
            Message::Delete { namespace, name } => {
                self.menu = None;
                let key = item_key(&namespace, &name);
                self.revealed.remove(&key);
                self.error = None;
                return Task::future(async move {
                    let res = run_yu_credential(
                        &["revoke".into(), name, "--namespace".into(), namespace],
                        None,
                    )
                    .await
                    .map(|_| String::new());
                    pages::Message::Passwords(Message::ActionDone(res))
                });
            }
            Message::AuthPassword(password) => {
                if let Some(auth) = &mut self.auth {
                    auth.password = password;
                    auth.failed = false;
                }
            }
            Message::AuthSubmit => {
                if let Some(auth) = &mut self.auth {
                    if auth.checking || auth.password.is_empty() {
                        return Task::none();
                    }
                    auth.checking = true;
                    let password = auth.password.clone();
                    return Task::future(async move {
                        pages::Message::Passwords(Message::AuthChecked(
                            verify_password(password).await,
                        ))
                    });
                }
            }
            Message::AuthCancel => self.auth = None,
            Message::AuthChecked(ok) => {
                if ok {
                    if let Some(auth) = self.auth.take() {
                        self.unlocked = true;
                        return self.update(auth.pending);
                    }
                } else if let Some(auth) = &mut self.auth {
                    auth.checking = false;
                    auth.failed = true;
                    auth.password.clear();
                }
            }
            Message::ActionDone(result) => match result {
                Ok(msg) => {
                    if !msg.is_empty() {
                        self.notice = Some(msg);
                    }
                    return self.update(Message::Refresh);
                }
                Err(err) => self.error = Some(err),
            },
        }
        Task::none()
    }

    fn matches_search(&self, item: &CredentialItem) -> bool {
        let q = self.search.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        [
            Some(item.name.as_str()),
            Some(item.namespace.as_str()),
            item.title.as_deref(),
            item.origin.as_deref(),
            item.username.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|field| field.to_ascii_lowercase().contains(&q))
    }

    fn view(&self) -> Element<'_, Message> {
        let mut root = column::with_capacity(6).spacing(20).width(Length::Fill);

        let mut search = crate::widget::search_field(fl!("passwords-search"), &self.search)
            .on_input(Message::SearchChanged)
            .width(Length::Fill);
        if !self.search.is_empty() {
            search = search.on_clear(Message::SearchChanged(String::new()));
        }
        let add = if self.adding {
            crate::widget::standard_button(fl!("cancel"))
        } else {
            crate::widget::suggested_button(fl!("passwords-add"))
        };
        root = root.push(
            row::with_capacity(2)
                .spacing(8)
                .align_y(Alignment::Center)
                .push(search)
                .push(add.on_press(Message::ToggleAdd)),
        );

        if let Some(error) = &self.error {
            root = root.push(text::caption(error).class(crate::theme::danger_text()));
        } else if let Some(notice) = &self.notice {
            root = root.push(text::caption(notice).class(crate::theme::secondary_text()));
        }

        if self.adding {
            root = root.push(self.add_form());
        }

        let logins: Vec<Element<'_, Message>> = self
            .snapshot
            .logins
            .iter()
            .filter(|item| self.matches_search(item))
            .map(|item| self.render_login_row(item))
            .collect();
        let empty = if self.loading {
            fl!("passwords-loading")
        } else {
            fl!("passwords-empty")
        };
        root = root.push(group(fl!("passwords-logins"), logins, Some(empty)));

        let others: Vec<Element<'_, Message>> = self
            .snapshot
            .others
            .iter()
            .filter(|item| self.matches_search(item))
            .map(|item| self.render_generic_row(item))
            .collect();
        if !others.is_empty() {
            root = root.push(group(fl!("passwords-credentials"), others, None));
        }

        root.into()
    }

    fn add_form(&self) -> Element<'_, Message> {
        let access = if self.draft_agent_access.is_empty() {
            "deny"
        } else {
            self.draft_agent_access.as_str()
        };
        let choices = ["allow", "ask", "deny"].into_iter().map(|option| {
            button::custom(text::caption(agent_access_label(option)))
                .padding([3, 10])
                .selected(access == option)
                .class(crate::theme::segment_button(access == option))
                .on_press(Message::DraftAgentAccess(option.into()))
                .into()
        });
        let access_control = container(row::with_children(choices).spacing(2))
            .padding(2)
            .class(crate::theme::segment_track());

        crate::widget::yuos_list_column()
            .add(settings::flex_item(
                fl!("passwords-site"),
                crate::widget::text_field("https://example.com", &self.draft_site)
                    .on_input(Message::DraftSite)
                    .width(Length::Fixed(280.0)),
            ))
            .add(settings::flex_item(
                fl!("passwords-username"),
                crate::widget::text_field("user@example.com", &self.draft_username)
                    .on_input(Message::DraftUsername)
                    .width(Length::Fixed(280.0)),
            ))
            .add(settings::flex_item(
                fl!("passwords-password"),
                widget::text_input::secure_input(
                    "",
                    &self.draft_password,
                    Some(Message::DraftTogglePassword),
                    !self.draft_show_password,
                )
                .style(crate::theme::text_input())
                .size(13.0)
                .on_input(Message::DraftPassword)
                .width(Length::Fixed(280.0)),
            ))
            .add(settings::flex_item(fl!("passwords-agent-access"), access_control))
            .add(
                row::with_capacity(2)
                    .push(space().width(Length::Fill))
                    .push(crate::widget::suggested_button(fl!("save")).on_press(Message::SaveNew))
                    .align_y(Alignment::Center),
            )
            .into()
    }

    fn render_login_row<'a>(&'a self, item: &'a CredentialItem) -> Element<'a, Message> {
        let title = item
            .title
            .as_deref()
            .or(item.origin.as_deref())
            .unwrap_or(&item.name);
        let subtitle = item
            .username
            .as_deref()
            .filter(|username| !username.is_empty())
            .or(item.origin.as_deref())
            .unwrap_or_default()
            .to_owned();
        let initial = title
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        self.render_row(
            item,
            crate::widget::row_tile(text::heading(initial)),
            title,
            subtitle,
            Some(item.agent_access.as_deref().unwrap_or("deny")),
        )
    }

    fn render_generic_row<'a>(&'a self, item: &'a CredentialItem) -> Element<'a, Message> {
        let glyph = widget::icon::from_name("dialog-password-symbolic")
            .size(16)
            .symbolic(true)
            .icon();
        self.render_row(
            item,
            crate::widget::row_tile(glyph),
            &item.name,
            item.namespace.clone(),
            None,
        )
    }

    fn render_row<'a>(
        &'a self,
        item: &'a CredentialItem,
        tile: Element<'a, Message>,
        title: &'a str,
        subtitle: String,
        access: Option<&'a str>,
    ) -> Element<'a, Message> {
        let key = item_key(&item.namespace, &item.name);
        let revealed = self.revealed.get(&key);
        let copied = self.copied_key.as_deref() == Some(key.as_str());
        let namespace = || item.namespace.clone();
        let name = || item.name.clone();

        let mut label = column::with_capacity(3)
            .spacing(2)
            .width(Length::Fill)
            .push(text::body(title))
            .push(text::caption(subtitle).class(crate::theme::secondary_text()));
        if let Some(secret) = revealed {
            label = label.push(text::monotext(secret));
        }

        let copy = crate::widget::icon_action(if copied {
            "object-select-symbolic"
        } else {
            "edit-copy-symbolic"
        })
        .tooltip(if copied {
            fl!("passwords-copied")
        } else {
            fl!("passwords-copy")
        })
        .on_press(Message::CopySecret {
            namespace: namespace(),
            name: name(),
        });
        let reveal = crate::widget::icon_action(if revealed.is_some() {
            "view-conceal-symbolic"
        } else {
            "view-reveal-symbolic"
        })
        .tooltip(if revealed.is_some() {
            fl!("passwords-hide")
        } else {
            fl!("passwords-show")
        })
        .on_press(Message::ToggleReveal {
            namespace: namespace(),
            name: name(),
        });

        let more = crate::widget::icon_action("view-more-symbolic");
        let more: Element<'a, Message> = if self.menu.as_deref() == Some(key.as_str()) {
            let mut menu = column::with_capacity(6).width(Length::Fixed(200.0));
            if let Some(current) = access {
                menu = menu.push(
                    container(
                        text::caption(fl!("passwords-agent-access"))
                            .class(crate::theme::secondary_text()),
                    )
                    .padding([4, 8]),
                );
                for option in ["allow", "ask", "deny"] {
                    menu = menu.push(menu_item(
                        agent_access_label(option),
                        current == option,
                        false,
                        Message::SetAccess {
                            namespace: namespace(),
                            name: name(),
                            access: option.into(),
                        },
                    ));
                }
                menu = menu.push(container(widget::divider::horizontal::light()).padding([4, 0]));
            }
            menu = menu.push(menu_item(
                fl!("passwords-delete"),
                false,
                true,
                Message::Delete {
                    namespace: namespace(),
                    name: name(),
                },
            ));
            widget::popover(more.on_press(Message::Menu(None)))
                .position(widget::popover::Position::Bottom)
                .on_close(Message::Menu(None))
                .popup(
                    container(menu)
                        .padding(4)
                        .class(cosmic::theme::Container::Dropdown),
                )
                .into()
        } else {
            more.on_press(Message::Menu(Some(key.clone()))).into()
        };

        row::with_capacity(5)
            .spacing(12)
            .align_y(Alignment::Center)
            .push(tile)
            .push(label)
            .push(copy)
            .push(reveal)
            .push(more)
            .into()
    }
}

fn group<'a>(
    title: String,
    rows: Vec<Element<'a, Message>>,
    empty: Option<String>,
) -> Element<'a, Message> {
    let mut list = crate::widget::yuos_list_column();
    if rows.is_empty()
        && let Some(empty) = empty
    {
        list = list.add(text::caption(empty).class(crate::theme::secondary_text()));
    }
    for row in rows {
        list = list.add(row);
    }
    column::with_capacity(2)
        .spacing(8)
        .push(
            container(text::caption_heading(title).class(crate::theme::secondary_text()))
                .padding([0, 4]),
        )
        .push(list)
        .into()
}

fn menu_item<'a>(
    label: String,
    checked: bool,
    destructive: bool,
    message: Message,
) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if checked {
        widget::icon::from_name("object-select-symbolic")
            .size(14)
            .symbolic(true)
            .icon()
            .into()
    } else {
        space().width(Length::Fixed(14.0)).into()
    };
    button::custom(
        row::with_capacity(2)
            .spacing(8)
            .align_y(Alignment::Center)
            .push(mark)
            .push(text::body(label)),
    )
    .width(Length::Fill)
    .padding([5, 8])
    .class(crate::theme::menu_item_button(destructive))
    .on_press(message)
    .into()
}
