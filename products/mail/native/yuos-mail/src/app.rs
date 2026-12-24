// SPDX-License-Identifier: GPL-3.0-only

mod view;

use crate::backend::{self, Account, Folder, FullMessage, MessageSummary, OAuthStatuses};
use crate::fl;
use crate::page::{Images, Page};
use cosmic::app::{Core, Task};
use cosmic::iced::keyboard::{Event as KeyEvent, Key};
use cosmic::iced::widget::{scrollable, text_editor};
use cosmic::iced::{Event, Subscription, event, window};
use cosmic::widget::text_input;
use cosmic::{Application, ApplicationExt, Element, action};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Google,
    Outlook,
    ICloud,
    Qq,
    NetEase,
    Other,
}

impl Provider {
    /// The service behind an address, once its domain is complete.
    fn of(email: &str) -> Option<Self> {
        let (name, domain) = email.trim().rsplit_once('@')?;
        let (host, suffix) = domain.rsplit_once('.')?;
        if name.is_empty() || host.is_empty() || suffix.len() < 2 {
            return None;
        }
        Some(match domain.to_ascii_lowercase().as_str() {
            "gmail.com" | "googlemail.com" => Self::Google,
            "outlook.com" | "hotmail.com" | "live.com" | "msn.com" => Self::Outlook,
            "icloud.com" | "me.com" | "mac.com" => Self::ICloud,
            "qq.com" | "vip.qq.com" | "foxmail.com" => Self::Qq,
            "163.com" | "126.com" | "yeah.net" | "vip.163.com" | "vip.126.com" => Self::NetEase,
            _ => Self::Other,
        })
    }

    fn endpoints(self, email: &str) -> (String, String) {
        let domain = email.trim().rsplit('@').next().unwrap_or_default();
        let (imap, smtp) = match self {
            Self::Google => ("imap.gmail.com:993", "smtp.gmail.com:587"),
            Self::Outlook => ("outlook.office365.com:993", "smtp.office365.com:587"),
            Self::ICloud => ("imap.mail.me.com:993", "smtp.mail.me.com:587"),
            Self::Qq => ("imap.qq.com:993", "smtp.qq.com:465"),
            Self::NetEase | Self::Other => {
                return (format!("imap.{domain}:993"), format!("smtp.{domain}:465"));
            }
        };
        (imap.into(), smtp.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiAction {
    Summarize,
    SmartReply,
    Triage,
    TranslateEn,
    TranslateZh,
}

#[derive(Debug, Default)]
struct AddAccountState {
    email: String,
    /// The address is confirmed and the form asks for the rest.
    details: bool,
    use_password: bool,
    password: String,
    name: String,
    imap: String,
    smtp: String,
    busy: bool,
    error: Option<String>,
}

#[derive(Debug)]
struct ComposeState {
    account_id: Option<String>,
    to: String,
    cc: String,
    subject: String,
    body: text_editor::Content,
    draft_id: Option<String>,
    show_cc: bool,
    show_senders: bool,
    show_ai: bool,
    ai_intent: String,
    ai_style: usize,
    busy: bool,
    error: Option<String>,
    in_reply_to: Option<String>,
    references: Option<String>,
}

impl ComposeState {
    fn new(to: String, cc: String, subject: String, body: &str, draft_id: Option<String>) -> Self {
        let show_cc = !cc.is_empty();
        Self {
            account_id: None,
            to,
            cc,
            subject,
            body: text_editor::Content::with_text(body),
            draft_id,
            show_cc,
            show_senders: false,
            show_ai: false,
            ai_intent: String::new(),
            ai_style: 0,
            busy: false,
            error: None,
            in_reply_to: None,
            references: None,
        }
    }

    fn is_blank(&self) -> bool {
        self.to.is_empty() && self.subject.is_empty() && self.body.text().trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    AccountsLoaded(Result<Vec<Account>, String>, Option<String>),
    OAuthStatusesLoaded(Result<OAuthStatuses, String>),
    AccountSelected(usize),
    ToggleAccountMenu,
    CloseMenus,
    DismissNotice,
    Escape,
    CloseReader,
    FoldersLoaded(Result<(Vec<Folder>, Option<String>), String>),
    FolderSelected(String),
    SearchChanged(String),
    SearchClear,
    SetUnreadOnly(bool),
    SyncClicked,
    SyncFinished(Result<(), String>),
    MessagesLoaded(Result<Vec<MessageSummary>, String>),
    MessageSelected(String),
    MessageLoaded(Result<FullMessage, String>),
    MessageMarkedRead(Result<Option<String>, String>),
    DownloadAttachment(String, String),
    AttachmentSavePath(Result<Option<(String, String, String, String)>, String>),
    AttachmentDownloaded(Result<(), String>),
    DeepLinkMessageLoaded(Result<FullMessage, String>),
    ShowImages,
    ImagesLoaded(String, Result<Images, String>),
    OpenLink(String),
    Rescaled(f32),
    MoveSelected(String),
    MoveFinished(Result<(), String>),
    OpenAddAccount,
    CloseModal,
    SubmitAddress,
    UseAppPassword,
    AddEmailChanged(String),
    AddPasswordChanged(String),
    AddNameChanged(String),
    AddImapChanged(String),
    AddSmtpChanged(String),
    SubmitImapAccount,
    SubmitOAuthAccount(Provider),
    AccountConnected(Result<String, String>),
    OpenCompose,
    ReplySelected,
    ReplyAllSelected,
    ForwardSelected,
    EditSelectedDraft,
    SendSelectedDraft,
    ComposeToChanged(String),
    ComposeShowCc,
    ComposeCcChanged(String),
    ComposeToggleSenders,
    ComposeSenderSelected(String),
    ComposeSubjectChanged(String),
    ComposeBodyAction(text_editor::Action),
    ComposeToggleAi,
    ComposeAiIntentChanged(String),
    ComposeAiStyleChanged(usize),
    ComposeAiGenerate,
    ComposeAiDone(Result<(Option<String>, String), String>),
    ComposeSaveDraft,
    ComposeSend,
    ComposeDone(Result<(), String>),
    ToggleAiMenu,
    RunAi(AiAction),
    AiFinished(String, Result<String, String>),
    CloseAiPanel,
}

pub struct MailApp {
    core: Core,
    accounts: Vec<Account>,
    active_account: Option<String>,
    folders: Vec<Folder>,
    active_folder: String,
    messages: Vec<MessageSummary>,
    selected_id: Option<String>,
    selected_message: Option<FullMessage>,
    page: Option<Page>,
    images_shown: bool,
    unread_only: bool,
    search_query: String,
    syncing: bool,
    loading_accounts: bool,
    loading_messages: bool,
    account_menu_open: bool,
    width: f32,
    scale: f32,
    notice: Option<String>,
    sync_error: Option<String>,
    oauth: OAuthStatuses,
    ai_menu_open: bool,
    ai_loading: bool,
    ai_output: Option<String>,
    add_account: Option<AddAccountState>,
    compose: Option<ComposeState>,
}

fn parse_sender(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (fl!("unknown-sender"), String::new());
    }
    if let (Some(lt), Some(gt)) = (trimmed.find('<'), trimmed.rfind('>'))
        && lt < gt
    {
        let name = trimmed[..lt].trim().trim_matches('"');
        let addr = trimmed[lt + 1..gt].trim();
        let display = if name.is_empty() { addr } else { name };
        return (display.to_string(), addr.to_string());
    }
    let addr = if trimmed.contains('@') {
        trimmed.to_string()
    } else {
        String::new()
    };
    (trimmed.to_string(), addr)
}

fn format_recipients(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

fn recipient_addresses(val: &serde_json::Value) -> Vec<String> {
    let values: Vec<&str> = match val {
        serde_json::Value::String(value) => value.split(',').collect(),
        serde_json::Value::Array(items) => items.iter().filter_map(|item| item.as_str()).collect(),
        _ => Vec::new(),
    };
    values
        .into_iter()
        .filter_map(|value| {
            let (_, address) = parse_sender(value);
            (!address.is_empty()).then_some(address)
        })
        .collect()
}

impl OAuthStatuses {
    /// Whether this provider's own sign-in page can be used.
    fn signs_in(&self, provider: Provider) -> bool {
        let status = match provider {
            Provider::Google => &self.google,
            Provider::Outlook => &self.microsoft,
            _ => return false,
        };
        status.client_configured || status.signed_in
    }
}

fn load_images(message: &FullMessage, remote: bool) -> Task<Message> {
    let id = message.id.clone();
    Task::perform(
        backend::message_images(message.account.clone(), message.id.clone(), remote),
        move |res| action::app(Message::ImagesLoaded(id.clone(), res)),
    )
}

impl MailApp {
    fn open_message(&mut self, message: FullMessage) -> Task<Message> {
        self.page = (!message.html.trim().is_empty())
            .then(|| Page::new(&message.html, Images::default()));
        self.images_shown = message.images_allowed;
        let images = if message.attachments.iter().any(|file| file.inline)
            || (message.images_allowed && message.remote_images > 0)
        {
            load_images(&message, message.images_allowed)
        } else {
            Task::none()
        };
        self.selected_message = Some(message);
        let top = scrollable::AbsoluteOffset {
            x: None,
            y: Some(0.0),
        };
        Task::batch([images, scrollable::scroll_to(view::reader_id(), top)])
    }

    fn close_reader(&mut self) {
        self.selected_id = None;
        self.selected_message = None;
        self.page = None;
        self.ai_loading = false;
        self.ai_output = None;
        self.ai_menu_open = false;
    }

    fn close_menus(&mut self) {
        self.account_menu_open = false;
        self.ai_menu_open = false;
        if let Some(compose) = &mut self.compose {
            compose.show_senders = false;
        }
    }

    fn reload_accounts(&mut self, select: Option<String>) -> Task<Message> {
        self.loading_accounts = true;
        Task::perform(backend::list_accounts(), move |res| {
            action::app(Message::AccountsLoaded(res, select.clone()))
        })
    }

    fn reload_folders(&self) -> Task<Message> {
        let Some(acct) = self.active_account.clone() else {
            return Task::none();
        };
        Task::perform(backend::list_folders(acct), |res| {
            action::app(Message::FoldersLoaded(res))
        })
    }

    fn reload_messages(&self) -> Task<Message> {
        let Some(acct) = self.active_account.clone() else {
            return Task::none();
        };
        let folder = self.active_folder.clone();
        let unread = self.unread_only;
        let query = self.search_query.clone();
        Task::perform(backend::list_messages(acct, folder, unread, query), |res| {
            action::app(Message::MessagesLoaded(res))
        })
    }

}

impl Application for MailApp {
    type Executor = cosmic::executor::Default;
    type Flags = Option<String>;
    type Message = Message;
    const APP_ID: &'static str = "com.yuos.Mail";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, open_uri: Self::Flags) -> (Self, Task<Self::Message>) {
        core.window.show_headerbar = false;
        core.window.content_container = false;
        core.window.show_window_menu = false;

        let mut app = Self {
            core,
            accounts: Vec::new(),
            active_account: None,
            folders: Vec::new(),
            active_folder: "INBOX".into(),
            messages: Vec::new(),
            selected_id: None,
            selected_message: None,
            page: None,
            images_shown: false,
            unread_only: false,
            search_query: String::new(),
            syncing: false,
            loading_accounts: true,
            loading_messages: true,
            account_menu_open: false,
            width: 1080.0,
            scale: 1.0,
            notice: None,
            sync_error: None,
            oauth: OAuthStatuses::default(),
            ai_menu_open: false,
            ai_loading: false,
            ai_output: None,
            add_account: None,
            compose: None,
        };

        let title_task = if let Some(id) = app.core.main_window_id() {
            Task::batch([
                app.set_window_title(fl!("app-title"), id),
                window::scale_factor(id).map(|scale| action::app(Message::Rescaled(scale))),
            ])
        } else {
            Task::none()
        };

        let init_tasks = Task::batch([
            title_task,
            app.reload_accounts(None),
            Task::perform(backend::oauth_statuses(), |res| {
                action::app(Message::OAuthStatusesLoaded(res))
            }),
            match open_uri.as_deref() {
                Some("yuos-app://yuos-mail/compose")
                | Some("yuos-app://email/compose") => {
                    Task::done(action::app(Message::OpenCompose))
                }
                Some(uri) => match yuos_sdk::objects::parse_reference(uri) {
                    Ok(reference)
                        if matches!(reference.app_id.as_str(), "yuos-mail" | "email")
                            && reference.object_type == "mail-message" =>
                    {
                        Task::perform(
                            backend::read_message_reference(reference.object_id),
                            |res| action::app(Message::DeepLinkMessageLoaded(res)),
                        )
                    }
                    _ => Task::none(),
                },
                None => Task::none(),
            },
        ]);
        (app, init_tasks)
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        match message {
            Message::Noop => {}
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
            Message::OAuthStatusesLoaded(Ok(st)) => {
                self.oauth = st;
            }
            Message::OAuthStatusesLoaded(Err(_)) => {}
            Message::AccountsLoaded(Ok(accounts), select) => {
                self.loading_accounts = false;
                self.notice = None;
                self.accounts = accounts;
                if self.accounts.len() > 1 {
                    self.accounts.insert(
                        0,
                        Account {
                            id: "*".into(),
                            name: fl!("all-inboxes"),
                            email: String::new(),
                            backend: "all".into(),
                            imap_endpoint: String::new(),
                            smtp_endpoint: String::new(),
                            default: false,
                        },
                    );
                }
                let desired = select.or_else(|| self.active_account.clone());
                self.active_account = desired
                    .filter(|id| self.accounts.iter().any(|a| &a.id == id))
                    .or_else(|| {
                        self.accounts
                            .iter()
                            .find(|account| account.id == "*")
                            .or_else(|| self.accounts.first())
                            .map(|account| account.id.clone())
                    });

                if self.active_account.is_some() {
                    return self.reload_folders();
                } else {
                    self.folders.clear();
                    self.messages.clear();
                    self.close_reader();
                    self.add_account.get_or_insert_default();
                    return text_input::focus(view::account_email_id());
                }
            }
            Message::AccountsLoaded(Err(err), _) => {
                self.loading_accounts = false;
                self.notice = Some(err);
            }
            Message::AccountSelected(idx) => {
                if let Some(acct) = self.accounts.get(idx) {
                    self.active_account = Some(acct.id.clone());
                    self.active_folder = "INBOX".into();
                    self.account_menu_open = false;
                    self.messages.clear();
                    self.loading_messages = true;
                    self.close_reader();
                    return self.reload_folders();
                }
            }
            Message::FoldersLoaded(Ok((folders, sync_error))) => {
                self.folders = folders;
                self.sync_error = sync_error;
                if !self.folders.iter().any(|f| f.id == self.active_folder)
                    && let Some(first) = self.folders.first()
                {
                    self.active_folder = first.id.clone();
                }
                return self.reload_messages();
            }
            Message::FoldersLoaded(Err(err)) => {
                self.notice = Some(err);
            }
            Message::FolderSelected(id) => {
                self.active_folder = id;
                self.search_query.clear();
                self.messages.clear();
                self.loading_messages = true;
                self.close_reader();
                return self.reload_messages();
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                return self.reload_messages();
            }
            Message::SearchClear => {
                self.search_query.clear();
                return self.reload_messages();
            }
            Message::SetUnreadOnly(unread_only) => {
                self.unread_only = unread_only;
                return self.reload_messages();
            }
            Message::SyncClicked => {
                if let Some(acct) = self.active_account.clone() {
                    self.syncing = true;
                    return Task::perform(backend::sync_account(acct), |res| {
                        action::app(Message::SyncFinished(res))
                    });
                }
            }
            Message::SyncFinished(res) => {
                self.syncing = false;
                if let Err(err) = res {
                    self.sync_error = Some(err);
                } else {
                    return self.reload_folders();
                }
            }
            Message::MessagesLoaded(Ok(messages)) => {
                self.loading_messages = false;
                self.messages = messages;
            }
            Message::MessagesLoaded(Err(err)) => {
                self.loading_messages = false;
                self.notice = Some(err);
            }
            Message::MessageSelected(id) => {
                let Some(acct) = self.active_account.clone() else {
                    return Task::none();
                };
                self.selected_id = Some(id.clone());
                self.ai_loading = false;
                self.ai_output = None;
                self.ai_menu_open = false;
                return Task::perform(backend::read_message(acct, id), |res| {
                    action::app(Message::MessageLoaded(res))
                });
            }
            Message::MessageLoaded(Ok(msg)) => {
                let mark_read = Task::perform(backend::mark_read(msg.clone()), |res| {
                    action::app(Message::MessageMarkedRead(res))
                });
                return Task::batch([self.open_message(msg), mark_read]);
            }
            Message::ShowImages => {
                self.images_shown = true;
                if let Some(message) = &self.selected_message {
                    return load_images(message, true);
                }
            }
            Message::ImagesLoaded(id, _) if self.selected_id.as_ref() != Some(&id) => {}
            Message::ImagesLoaded(_, Ok(images)) => {
                if let Some(message) = &self.selected_message {
                    self.page = Some(Page::new(&message.html, images));
                }
            }
            Message::ImagesLoaded(_, Err(err)) => {
                self.notice = Some(err);
            }
            Message::OpenLink(link) => {
                if let Some(address) = link.strip_prefix("mailto:") {
                    let to = address.split('?').next().unwrap_or_default().to_string();
                    let task = self.update(Message::OpenCompose);
                    if let Some(compose) = &mut self.compose {
                        compose.to = to;
                    }
                    return task;
                }
                if (link.starts_with("https://") || link.starts_with("http://"))
                    && let Err(error) = open::that_detached(&link)
                {
                    self.notice = Some(error.to_string());
                }
            }
            Message::Rescaled(scale) => {
                self.scale = scale;
            }
            Message::MessageMarkedRead(Ok(sync_error)) => {
                if let Some(message) = &mut self.selected_message {
                    message.unread = false;
                }
                self.sync_error = sync_error;
                return self.reload_folders();
            }
            Message::MessageMarkedRead(Err(err)) => {
                self.notice = Some(err);
            }
            Message::DownloadAttachment(attachment_id, name) => {
                let Some(message) = self.selected_message.as_ref() else {
                    return Task::none();
                };
                let account = message.account.clone();
                let message_id = message.id.clone();
                let default_name = std::path::Path::new(&name)
                    .file_name()
                    .and_then(|value| value.to_str())
                    .filter(|value| !value.is_empty())
                    .unwrap_or("attachment")
                    .to_string();
                let title = fl!("save-attachment");
                return Task::perform(
                    tokio::task::spawn_blocking(move || {
                        yuos_sdk::gui::save_file(&default_name, &title)
                            .map(|path| path.map(|path| (account, message_id, attachment_id, path)))
                    }),
                    |result| {
                        action::app(Message::AttachmentSavePath(match result {
                            Ok(Ok(Some((account, message_id, attachment_id, path)))) => {
                                Ok(Some((account, message_id, attachment_id, path)))
                            }
                            Ok(Ok(None)) => Ok(None),
                            Ok(Err(error)) => Err(error),
                            Err(error) => Err(fl!("error-file-picker", error = error.to_string())),
                        }))
                    },
                );
            }
            Message::AttachmentSavePath(Ok(Some((account, message_id, attachment_id, path)))) => {
                return Task::perform(
                    backend::download_attachment(account, message_id, attachment_id, path),
                    |result| action::app(Message::AttachmentDownloaded(result)),
                );
            }
            Message::AttachmentSavePath(Ok(None)) => {}
            Message::AttachmentSavePath(Err(err)) => {
                self.notice = Some(err);
            }
            Message::AttachmentDownloaded(Ok(())) => {
                self.notice = Some(fl!("attachment-saved"));
            }
            Message::AttachmentDownloaded(Err(err)) => {
                self.notice = Some(err);
            }
            Message::MessageLoaded(Err(err)) => {
                self.notice = Some(err);
            }
            Message::DeepLinkMessageLoaded(Ok(message)) => {
                self.active_account = Some(message.account.clone());
                self.active_folder = message.folder.clone();
                self.selected_id = Some(message.id.clone());
                return Task::batch([self.open_message(message), self.reload_folders()]);
            }
            Message::DeepLinkMessageLoaded(Err(err)) => {
                self.notice = Some(err);
            }
            Message::MoveSelected(folder) => {
                if let (Some(message), Some(id)) =
                    (self.selected_message.as_ref(), self.selected_id.clone())
                {
                    let acct = message.account.clone();
                    return Task::perform(backend::move_message(acct, id, folder), |res| {
                        action::app(Message::MoveFinished(res))
                    });
                }
            }
            Message::MoveFinished(Ok(())) => {
                self.close_reader();
                return self.reload_folders();
            }
            Message::MoveFinished(Err(err)) => {
                self.notice = Some(err);
            }
            Message::OpenAddAccount => {
                self.compose = None;
                self.account_menu_open = false;
                self.add_account = Some(AddAccountState::default());
                return Task::batch([
                    text_input::focus(view::account_email_id()),
                    Task::perform(backend::oauth_statuses(), |res| {
                        action::app(Message::OAuthStatusesLoaded(res))
                    }),
                ]);
            }
            Message::CloseModal => {
                self.add_account = self.accounts.is_empty().then(AddAccountState::default);
                self.compose = None;
            }
            Message::ToggleAccountMenu => {
                self.account_menu_open = !self.account_menu_open;
            }
            Message::CloseMenus => self.close_menus(),
            Message::DismissNotice => {
                self.notice = None;
            }
            Message::CloseReader => self.close_reader(),
            Message::Escape => {
                let menu_open = self.account_menu_open
                    || self.ai_menu_open
                    || self.compose.as_ref().is_some_and(|c| c.show_senders);
                if menu_open {
                    self.close_menus();
                } else if let Some(compose) = &self.compose {
                    if compose.is_blank() {
                        self.compose = None;
                    }
                } else if self.add_account.is_some() {
                    return self.update(Message::CloseModal);
                } else {
                    self.close_reader();
                }
            }
            Message::SubmitAddress => {
                let Some(st) = &mut self.add_account else {
                    return Task::none();
                };
                let Some(provider) = Provider::of(&st.email) else {
                    return Task::none();
                };
                if !st.use_password && self.oauth.signs_in(provider) {
                    return self.update(Message::SubmitOAuthAccount(provider));
                }
                st.details = true;
                (st.imap, st.smtp) = provider.endpoints(&st.email);
                return text_input::focus(view::account_password_id());
            }
            Message::UseAppPassword => {
                if let Some(st) = &mut self.add_account {
                    st.use_password = true;
                }
                return self.update(Message::SubmitAddress);
            }
            Message::AddEmailChanged(v) => {
                if let Some(st) = &mut self.add_account {
                    st.details &= Provider::of(&v) == Provider::of(&st.email);
                    st.email = v;
                    st.error = None;
                }
            }
            Message::AddPasswordChanged(v) => {
                if let Some(st) = &mut self.add_account {
                    st.password = v;
                }
            }
            Message::AddNameChanged(v) => {
                if let Some(st) = &mut self.add_account {
                    st.name = v;
                }
            }
            Message::AddImapChanged(v) => {
                if let Some(st) = &mut self.add_account {
                    st.imap = v;
                }
            }
            Message::AddSmtpChanged(v) => {
                if let Some(st) = &mut self.add_account {
                    st.smtp = v;
                }
            }
            Message::SubmitOAuthAccount(provider) => {
                if let Some(st) = &mut self.add_account {
                    st.busy = true;
                    st.error = None;
                }
                let key = match provider {
                    Provider::Google => "google",
                    _ => "microsoft",
                };
                return Task::perform(backend::oauth_connect(key.into()), |res| {
                    action::app(Message::AccountConnected(res))
                });
            }
            Message::SubmitImapAccount => {
                let Some(st) = &mut self.add_account else {
                    return Task::none();
                };
                if st.email.trim().is_empty()
                    || st.password.is_empty()
                    || st.imap.trim().is_empty()
                    || st.smtp.trim().is_empty()
                {
                    st.error = Some(fl!("error-account-fields"));
                    return Task::none();
                }
                st.busy = true;
                st.error = None;
                let (email, password, name, imap, smtp) = (
                    st.email.trim().to_string(),
                    st.password.clone(),
                    st.name.trim().to_string(),
                    st.imap.trim().to_string(),
                    st.smtp.trim().to_string(),
                );
                return Task::perform(
                    backend::connect_imap_account(email, password, name, imap, smtp),
                    |res| action::app(Message::AccountConnected(res)),
                );
            }
            Message::AccountConnected(Ok(acct_id)) => {
                self.add_account = None;
                let select = (!acct_id.is_empty()).then_some(acct_id);
                return self.reload_accounts(select);
            }
            Message::AccountConnected(Err(err)) => {
                if let Some(st) = &mut self.add_account {
                    st.busy = false;
                    st.error = Some(err);
                }
            }
            Message::OpenCompose => {
                self.add_account = None;
                let mut compose = ComposeState::new(
                    String::new(),
                    String::new(),
                    String::new(),
                    "",
                    None,
                );
                compose.account_id = self
                    .active_account
                    .as_ref()
                    .filter(|id| id.as_str() != "*")
                    .and_then(|id| self.accounts.iter().find(|account| &account.id == id))
                    .or_else(|| {
                        self.accounts
                            .iter()
                            .find(|account| account.default && account.id != "*")
                    })
                    .or_else(|| self.accounts.iter().find(|account| account.id != "*"))
                    .map(|account| account.id.clone());
                self.compose = Some(compose);
                return text_input::focus(view::compose_to_id());
            }
            Message::ReplySelected => {
                if let Some(msg) = &self.selected_message {
                    let (_, addr) = parse_sender(&msg.sender);
                    let subj = if msg.subject.to_ascii_lowercase().starts_with("re:") {
                        msg.subject.clone()
                    } else {
                        format!("Re: {}", msg.subject)
                    };
                    let mut compose = ComposeState::new(addr, String::new(), subj, "", None);
                    compose.account_id = Some(msg.account.clone());
                    compose.in_reply_to = Some(msg.rfc_message_id.clone());
                    let references = msg.references.trim();
                    compose.references = Some(if references.is_empty() {
                        msg.rfc_message_id.clone()
                    } else if references.split_whitespace().any(|id| id == msg.rfc_message_id) {
                        references.to_string()
                    } else {
                        format!("{references} {}", msg.rfc_message_id)
                    });
                    self.compose = Some(compose);
                }
            }
            Message::ReplyAllSelected => {
                if let Some(msg) = &self.selected_message {
                    let (_, sender) = parse_sender(&msg.sender);
                    let own_address = self
                        .accounts
                        .iter()
                        .find(|account| account.id == msg.account)
                        .map(|account| account.email.to_ascii_lowercase())
                        .unwrap_or_default();
                    let sender_lower = sender.to_ascii_lowercase();
                    let mut cc = Vec::new();
                    for address in recipient_addresses(&msg.recipients)
                        .into_iter()
                        .chain(recipient_addresses(&msg.cc))
                    {
                        let address_lower = address.to_ascii_lowercase();
                        if !address_lower.is_empty()
                            && address_lower != own_address
                            && address_lower != sender_lower
                            && !cc
                                .iter()
                                .any(|existing: &String| existing.eq_ignore_ascii_case(&address))
                        {
                            cc.push(address);
                        }
                    }
                    let subject = if msg.subject.to_ascii_lowercase().starts_with("re:") {
                        msg.subject.clone()
                    } else {
                        format!("Re: {}", msg.subject)
                    };
                    let mut compose =
                        ComposeState::new(sender, cc.join(", "), subject, "", None);
                    compose.account_id = Some(msg.account.clone());
                    compose.in_reply_to = Some(msg.rfc_message_id.clone());
                    let references = msg.references.trim();
                    compose.references = Some(if references.is_empty() {
                        msg.rfc_message_id.clone()
                    } else if references.split_whitespace().any(|id| id == msg.rfc_message_id) {
                        references.to_string()
                    } else {
                        format!("{references} {}", msg.rfc_message_id)
                    });
                    self.compose = Some(compose);
                }
            }
            Message::ForwardSelected => {
                if let Some(msg) = &self.selected_message {
                    let subj = if msg.subject.to_ascii_lowercase().starts_with("fwd:") {
                        msg.subject.clone()
                    } else {
                        format!("Fwd: {}", msg.subject)
                    };
                    let body = format!("\n\n--- {} ---\n{}", fl!("forwarded"), msg.body);
                    let mut compose = ComposeState::new(
                        String::new(),
                        String::new(),
                        subj,
                        &body,
                        None,
                    );
                    compose.account_id = Some(msg.account.clone());
                    self.compose = Some(compose);
                    return text_input::focus(view::compose_to_id());
                }
            }
            Message::EditSelectedDraft => {
                if let Some(msg) = &self.selected_message {
                    let mut compose = ComposeState::new(
                        format_recipients(&msg.recipients),
                        format_recipients(&msg.cc),
                        msg.subject.clone(),
                        &msg.body,
                        Some(msg.id.clone()),
                    );
                    compose.account_id = Some(msg.account.clone());
                    compose.in_reply_to = (!msg.in_reply_to.is_empty())
                        .then(|| msg.in_reply_to.clone());
                    compose.references =
                        (!msg.references.is_empty()).then(|| msg.references.clone());
                    self.compose = Some(compose);
                }
            }
            Message::SendSelectedDraft => {
                if let (Some(message), Some(id)) =
                    (self.selected_message.as_ref(), self.selected_id.clone())
                {
                    let acct = message.account.clone();
                    return Task::perform(backend::send_draft(acct, id), |res| {
                        action::app(Message::MoveFinished(res))
                    });
                }
            }
            Message::ComposeToChanged(v) => {
                if let Some(c) = &mut self.compose {
                    c.to = v;
                }
            }
            Message::ComposeShowCc => {
                if let Some(c) = &mut self.compose {
                    c.show_cc = true;
                }
            }
            Message::ComposeToggleSenders => {
                if let Some(c) = &mut self.compose {
                    c.show_senders = !c.show_senders;
                }
            }
            Message::ComposeSenderSelected(account) => {
                if let Some(c) = &mut self.compose {
                    c.account_id = Some(account);
                    c.show_senders = false;
                }
            }
            Message::ComposeCcChanged(v) => {
                if let Some(c) = &mut self.compose {
                    c.cc = v;
                }
            }
            Message::ComposeSubjectChanged(v) => {
                if let Some(c) = &mut self.compose {
                    c.subject = v;
                }
            }
            Message::ComposeBodyAction(act) => {
                if let Some(c) = &mut self.compose {
                    c.body.perform(act);
                }
            }
            Message::ComposeToggleAi => {
                if let Some(c) = &mut self.compose {
                    c.show_ai = !c.show_ai;
                }
            }
            Message::ComposeAiIntentChanged(v) => {
                if let Some(c) = &mut self.compose {
                    c.ai_intent = v;
                }
            }
            Message::ComposeAiStyleChanged(i) => {
                if let Some(c) = &mut self.compose {
                    c.ai_style = i;
                }
            }
            Message::ComposeAiGenerate => {
                let Some(c) = &mut self.compose else {
                    return Task::none();
                };
                if c.ai_intent.trim().is_empty() {
                    return Task::none();
                }
                c.busy = true;
                c.error = None;
                let style = match c.ai_style {
                    1 => "casual",
                    2 => "short",
                    _ => "formal",
                };
                let (intent, subject, body) = (
                    c.ai_intent.trim().to_string(),
                    c.subject.trim().to_string(),
                    c.body.text(),
                );
                return Task::perform(
                    backend::ai_compose(intent, style.into(), subject, body),
                    |res| action::app(Message::ComposeAiDone(res)),
                );
            }
            Message::ComposeAiDone(Ok((subj, body))) => {
                if let Some(c) = &mut self.compose {
                    c.busy = false;
                    if let Some(s) = subj
                        && c.subject.trim().is_empty()
                    {
                        c.subject = s;
                    }
                    if !body.is_empty() {
                        c.body = text_editor::Content::with_text(&body);
                    }
                }
            }
            Message::ComposeAiDone(Err(err)) => {
                if let Some(c) = &mut self.compose {
                    c.busy = false;
                    c.error = Some(err);
                }
            }
            Message::ComposeSaveDraft => {
                let Some(c) = &mut self.compose else {
                    return Task::none();
                };
                let Some(acct) = c.account_id.clone() else {
                    c.error = Some(fl!("error-draft-account"));
                    return Task::none();
                };
                if c.to.trim().is_empty() || c.subject.trim().is_empty() {
                    c.error = Some(fl!("error-draft-fields"));
                    return Task::none();
                }
                c.busy = true;
                c.error = None;
                let (to, cc, subject, body, draft_id, in_reply_to, references) = (
                    c.to.trim().to_string(),
                    c.cc.trim().to_string(),
                    c.subject.trim().to_string(),
                    c.body.text(),
                    c.draft_id.clone(),
                    c.in_reply_to.clone(),
                    c.references.clone(),
                );
                return Task::perform(
                    backend::save_draft(acct, to, cc, subject, body, draft_id, in_reply_to, references),
                    |res| action::app(Message::ComposeDone(res)),
                );
            }
            Message::ComposeSend => {
                let Some(c) = &mut self.compose else {
                    return Task::none();
                };
                let Some(acct) = c.account_id.clone() else {
                    c.error = Some(fl!("error-send-account"));
                    return Task::none();
                };
                let body = c.body.text();
                if c.to.trim().is_empty() || c.subject.trim().is_empty() || body.trim().is_empty() {
                    c.error = Some(fl!("error-send-fields"));
                    return Task::none();
                }
                c.busy = true;
                c.error = None;
                let (to, cc, subject, in_reply_to, references) = (
                    c.to.trim().to_string(),
                    c.cc.trim().to_string(),
                    c.subject.trim().to_string(),
                    c.in_reply_to.clone(),
                    c.references.clone(),
                );
                return Task::perform(
                    backend::send_message(acct, to, cc, subject, body, in_reply_to, references),
                    |res| action::app(Message::ComposeDone(res)),
                );
            }
            Message::ComposeDone(Ok(())) => {
                self.compose = None;
                return self.reload_folders();
            }
            Message::ComposeDone(Err(err)) => {
                if let Some(c) = &mut self.compose {
                    c.busy = false;
                    c.error = Some(err);
                }
            }
            Message::ToggleAiMenu => {
                self.ai_menu_open = !self.ai_menu_open;
            }
            Message::RunAi(act) => {
                let Some(msg) = &self.selected_message else {
                    return Task::none();
                };
                self.ai_menu_open = false;
                self.ai_loading = true;
                self.ai_output = None;
                let (kind, target) = match act {
                    AiAction::Summarize => ("summarize", None),
                    AiAction::SmartReply => ("smart_reply", None),
                    AiAction::Triage => ("triage", None),
                    AiAction::TranslateEn => ("translate", Some("English".into())),
                    AiAction::TranslateZh => ("translate", Some("Simplified Chinese".into())),
                };
                let body = if msg.body.trim().is_empty() {
                    msg.snippet.clone()
                } else {
                    msg.body.clone()
                };
                let id = msg.id.clone();
                return Task::perform(
                    backend::run_ai(
                        kind.into(),
                        msg.subject.clone(),
                        msg.sender.clone(),
                        body,
                        target,
                    ),
                    move |res| action::app(Message::AiFinished(id.clone(), res)),
                );
            }
            Message::AiFinished(id, _) if self.selected_id.as_ref() != Some(&id) => {}
            Message::AiFinished(_, res) => {
                self.ai_loading = false;
                self.ai_output = Some(match res {
                    Ok(text) => text,
                    Err(err) => err,
                });
            }
            Message::CloseAiPanel => {
                self.ai_loading = false;
                self.ai_output = None;
            }
        }
        Task::none()
    }

    fn on_window_resize(&mut self, _id: window::Id, width: f32, _height: f32) {
        self.width = width;
    }

    fn view(&self) -> Element<'_, Self::Message> {
        self.root()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        event::listen_with(|ev, status, _id| match ev {
            Event::Window(window::Event::CloseRequested) => Some(Message::WindowClose),
            Event::Window(window::Event::Rescaled(scale)) => Some(Message::Rescaled(scale)),
            Event::Keyboard(KeyEvent::KeyPressed {
                key: Key::Named(cosmic::iced::keyboard::key::Named::Escape),
                ..
            }) => Some(Message::Escape),
            Event::Keyboard(KeyEvent::KeyPressed {
                key: Key::Character(ref c),
                modifiers,
                ..
            }) if matches!(status, event::Status::Ignored) && modifiers.control() => {
                match c.as_str() {
                    "q" => Some(Message::WindowClose),
                    "n" => Some(Message::OpenCompose),
                    _ => None,
                }
            }
            _ => None,
        })
    }
}
