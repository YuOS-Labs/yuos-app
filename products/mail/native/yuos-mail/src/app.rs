// SPDX-License-Identifier: GPL-3.0-only

mod compose;
mod view;

use crate::backend::{
    self, Account, AiAction, AiProgress, Contact, EVERY, Folder, FullMessage, MessageSummary,
    Proposal, Query, STARRED, SystemAccounts,
};
use crate::page::{Images, Page};
use crate::{fl, service, writing};
use compose::ComposeState;
use cosmic::app::{Core, CosmicFlags, Task};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::keyboard::{Event as KeyEvent, Key};
use cosmic::iced::widget::{scrollable, text_editor};
use cosmic::iced::{Event, Subscription, event, window};
use cosmic::widget::text_input;
use cosmic::{Application, ApplicationExt, Element, action};
use std::time::{Duration, SystemTime};

/// Messages shown at first, and added each time the list reaches its end.
const PAGE: usize = 50;

pub struct Flags {
    /// What the window opens with: a message, `mailto:` or an App link.
    pub link: Option<String>,
}

impl CosmicFlags for Flags {
    type SubCommand = String;
    type Args = Vec<String>;

    fn action(&self) -> Option<&String> {
        self.link.as_ref()
    }
}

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

/// Settings of an account that already exists.
#[derive(Debug)]
struct AccountForm {
    account: Account,
    name: String,
    signature: text_editor::Content,
    password: String,
    /// The owner pressed Remove once.
    removing: bool,
    busy: bool,
    error: Option<String>,
}

/// Yu AI's work on the open message.
#[derive(Debug)]
struct Assistant {
    action: AiAction,
    text: String,
    running: bool,
}

/// A question about the owner's mail, asked from the search field.
#[derive(Debug)]
struct Question {
    text: String,
    answer: String,
    sources: Vec<MessageSummary>,
    running: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Accounts,
    Assistant,
    More,
    Senders,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountField {
    Email,
    Password,
    Name,
    Imap,
    Smtp,
}

/// A move the owner can take back.
#[derive(Clone, Debug)]
pub struct Moved {
    account: String,
    id: String,
    from: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    Rescaled(f32),
    Escape,
    Shortcut(char),
    ToggleMenu(Menu),
    CloseMenus,
    DismissNotice,
    Tick,

    AccountsLoaded(Result<Vec<Account>, String>, Option<String>),
    SystemAccountsLoaded(Result<SystemAccounts, String>),
    ContactsLoaded(Result<Vec<Contact>, String>),
    AccountSelected(String),
    OpenAddAccount,
    CloseDialog,
    AddFieldChanged(AccountField, String),
    SubmitAddress,
    UseAppPassword,
    SubmitPassword,
    SignIn(Provider),
    AccountConnected(Result<String, String>),
    EditAccount(String),
    EditFieldChanged(AccountField, String),
    EditSignature(text_editor::Action),
    SaveAccount,
    RemoveAccount,
    AccountSaved(Result<(), String>),

    FoldersLoaded(Result<Vec<Folder>, String>),
    FolderSelected(String),
    SearchChanged(String),
    SearchEverywhere,
    SetUnreadOnly(bool),
    Sync,
    Synced(Result<(), String>),
    MessagesLoaded(u64, Result<Vec<MessageSummary>, String>),
    ReachedEnd,
    OlderLoaded(Result<(), String>),
    AskMailbox,
    EvidenceFound(u64, Result<Vec<MessageSummary>, String>),
    MailboxAnswer(u64, AiProgress),
    CloseAnswer,

    MessageSelected(String),
    MessageLoaded(Result<FullMessage, String>),
    LinkedMessageLoaded(Result<FullMessage, String>),
    CloseReader,
    ShowImages,
    ImagesLoaded(String, Result<Images, String>),
    OpenLink(String),
    SaveAttachment(String, String),
    AttachmentSaved(Result<bool, String>),
    ToggleStar,
    MarkUnread,
    Marked(Result<Option<String>, String>),
    MoveSelected(String),
    DeleteSelected,
    MovedTo(Moved, Result<String, String>),
    UndoMove(Moved),
    Changed(Result<(), String>),
    AnswerInvitation(&'static str),
    InvitationAnswered(Result<(), String>),
    AddProposal(Proposal),
    AddTask,
    AddToWorkspace,
    AskYu,
    Handed(Result<Option<String>, String>),
    RunAi(AiAction),
    Ai(u64, AiProgress),
    CloseAssistant,

    Compose,
    Reply { all: bool },
    ReplyWith(String),
    Forward,
    EditDraft,
    SendDraft,
    DraftSent(Result<Option<String>, String>),
    Letter(compose::Change),
}

pub struct MailApp {
    core: Core,
    accounts: Vec<Account>,
    active_account: Option<String>,
    system: SystemAccounts,
    contacts: Vec<Contact>,
    folders: Vec<Folder>,
    active_folder: String,
    messages: Vec<MessageSummary>,
    /// Most messages the list shows.
    limit: usize,
    /// Neither this computer nor the service has older messages.
    exhausted: bool,
    loading_older: bool,
    selected_id: Option<String>,
    selected: Option<FullMessage>,
    page: Option<Page>,
    images_shown: bool,
    unread_only: bool,
    search: String,
    searched_everywhere: bool,
    question: Option<Question>,
    syncing: bool,
    loading_accounts: bool,
    loading_messages: bool,
    menu: Option<Menu>,
    width: f32,
    scale: f32,
    notice: Option<String>,
    /// How long the notice has been up, in ticks.
    notice_age: u8,
    undo: Option<Moved>,
    assistant: Option<Assistant>,
    add_account: Option<AddAccountState>,
    account_form: Option<AccountForm>,
    compose: Option<ComposeState>,
    /// When the mailbox last changed, by any part of Mail.
    changed_at: Option<SystemTime>,
    /// Answers to an earlier request than this are out of date.
    listing: u64,
    ai_run: u64,
}

fn parse_sender(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (fl!("unknown-sender"), String::new());
    }
    if let (Some(start), Some(end)) = (trimmed.find('<'), trimmed.rfind('>'))
        && start < end
    {
        let name = trimmed[..start].trim().trim_matches('"');
        let address = trimmed[start + 1..end].trim();
        let display = if name.is_empty() { address } else { name };
        return (display.to_string(), address.to_string());
    }
    let address = if trimmed.contains('@') { trimmed } else { "" };
    (trimmed.to_string(), address.to_string())
}

fn mailbox_changed_at() -> Option<SystemTime> {
    std::fs::metadata(service::data_dir().join("mail/mailbox.db"))
        .and_then(|file| file.modified())
        .ok()
}

fn load_images(message: &FullMessage, remote: bool) -> Task<Message> {
    let id = message.summary.id.clone();
    Task::perform(
        backend::images(message.summary.account.clone(), id.clone(), remote),
        move |result| action::app(Message::ImagesLoaded(id.clone(), result)),
    )
}

fn load_message(id: String) -> Task<Message> {
    Task::perform(backend::message(id), |result| {
        action::app(Message::MessageLoaded(result))
    })
}

fn load_system_accounts() -> Task<Message> {
    Task::perform(backend::system_accounts(), |result| {
        action::app(Message::SystemAccountsLoaded(result))
    })
}

fn scroll_to_top(id: cosmic::widget::Id) -> Task<Message> {
    let top = scrollable::AbsoluteOffset {
        x: None,
        y: Some(0.0),
    };
    scrollable::scroll_to(id, top)
}

impl MailApp {
    fn signs_in(&self, provider: Provider) -> bool {
        let status = match provider {
            Provider::Google => &self.system.google,
            Provider::Outlook => &self.system.microsoft,
            _ => return false,
        };
        status.client_configured || status.signed_in
    }

    fn own_accounts(&self) -> impl Iterator<Item = &Account> {
        self.accounts.iter().filter(|account| account.id != EVERY)
    }

    fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.id == id)
    }

    /// Why the accounts in view cannot reach their mail service.
    fn sync_error(&self) -> Option<&str> {
        let active = self.active_account.as_deref()?;
        self.own_accounts()
            .filter(|account| active == EVERY || account.id == active)
            .map(|account| account.sync_error.as_str())
            .find(|error| !error.is_empty())
    }

    /// Show a short notice in place of an earlier one.
    fn tell(&mut self, notice: String) {
        // The engine writes its errors for a log line.
        let mut letters = notice.chars();
        self.notice = letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect());
        self.notice_age = 0;
        self.undo = None;
    }

    fn searching(&self) -> bool {
        !self.search.trim().is_empty()
    }

    fn open_message(&mut self, message: FullMessage) -> Task<Message> {
        let has_page = !message.html.trim().is_empty();
        self.page = has_page.then(|| Page::new(&message.html, Images::default()));
        self.images_shown = message.images_allowed;
        let images = if has_page
            && (message.attachments.iter().any(|file| file.inline)
                || (message.images_allowed && message.remote_images > 0))
        {
            load_images(&message, message.images_allowed)
        } else {
            Task::none()
        };
        let read = if message.summary.unread {
            self.mark(&message, "read")
        } else {
            Task::none()
        };
        self.selected_id = Some(message.summary.id.clone());
        self.selected = Some(message);
        Task::batch([images, read, scroll_to_top(view::reader_id())])
    }

    /// Change a flag here at once and store it.
    fn mark(&mut self, message: &FullMessage, state: &'static str) -> Task<Message> {
        let id = &message.summary.id;
        let listed = self.messages.iter_mut().filter(|item| &item.id == id);
        let open = self.selected.iter_mut().map(|open| &mut open.summary);
        for item in listed.chain(open.filter(|item| &item.id == id)) {
            match state {
                "read" => item.unread = false,
                "unread" => item.unread = true,
                "starred" => item.starred = true,
                _ => item.starred = false,
            }
        }
        Task::perform(
            backend::mark(message.summary.account.clone(), id.clone(), state),
            |result| action::app(Message::Marked(result)),
        )
    }

    fn close_reader(&mut self) {
        self.selected_id = None;
        self.selected = None;
        self.page = None;
        self.assistant = None;
        self.menu = None;
    }

    /// Take the open message out of the list and show the one after it.
    fn leave_message(&mut self) -> Task<Message> {
        let at = self
            .messages
            .iter()
            .position(|item| Some(&item.id) == self.selected_id.as_ref());
        self.close_reader();
        let Some(at) = at else {
            return Task::none();
        };
        self.messages.remove(at);
        match self.messages.get(at) {
            Some(next) if self.width >= view::SPLIT_WIDTH => {
                let id = next.id.clone();
                self.update(Message::MessageSelected(id))
            }
            _ => Task::none(),
        }
    }

    fn step(&mut self, forward: bool) -> Task<Message> {
        let at = self
            .messages
            .iter()
            .position(|item| Some(&item.id) == self.selected_id.as_ref());
        let next = match (at, forward) {
            (None, _) => Some(0),
            (Some(at), true) => Some(at + 1),
            (Some(at), false) => at.checked_sub(1),
        };
        match next.and_then(|next| self.messages.get(next)) {
            Some(message) => {
                let id = message.id.clone();
                self.update(Message::MessageSelected(id))
            }
            None => Task::none(),
        }
    }

    fn reload_accounts(&self, select: Option<String>) -> Task<Message> {
        Task::perform(backend::accounts(), move |result| {
            action::app(Message::AccountsLoaded(result, select.clone()))
        })
    }

    fn reload_folders(&self) -> Task<Message> {
        let Some(account) = self.active_account.clone() else {
            return Task::none();
        };
        Task::perform(backend::folders(account), |result| {
            action::app(Message::FoldersLoaded(result))
        })
    }

    fn reload_messages(&mut self) -> Task<Message> {
        let Some(account) = self.active_account.clone() else {
            return Task::none();
        };
        self.listing += 1;
        let listing = self.listing;
        let query = Query {
            account,
            folder: self.active_folder.clone(),
            unread: self.unread_only,
            search: self.search.clone(),
            remote: self.searched_everywhere,
            limit: self.limit,
        };
        Task::perform(backend::messages(query), move |result| {
            action::app(Message::MessagesLoaded(listing, result))
        })
    }

    /// Show another list from its start.
    fn restart_list(&mut self) -> Task<Message> {
        self.limit = PAGE;
        self.exhausted = false;
        self.loading_older = false;
        self.searched_everywhere = false;
        self.question = None;
        Task::batch([scroll_to_top(view::list_id()), self.reload_messages()])
    }

    fn open_link(&mut self, link: &str) -> Task<Message> {
        if link.starts_with("mailto:") {
            let letter = writing::mailto(link);
            return self.compose_to(letter);
        }
        if link.ends_with("/compose") {
            return self.update(Message::Compose);
        }
        match yuos_sdk::objects::parse_reference(link) {
            Ok(reference)
                if matches!(
                    reference.object_type.as_str(),
                    "mail-message" | "mail-draft"
                ) =>
            {
                Task::perform(backend::message(reference.object_id), |result| {
                    action::app(Message::LinkedMessageLoaded(result))
                })
            }
            _ => Task::none(),
        }
    }

    fn assist(&mut self, action: AiAction) -> Task<Message> {
        let Some(message) = &self.selected else {
            return Task::none();
        };
        self.ai_run += 1;
        let run = self.ai_run;
        let progress = backend::assist(action, message);
        self.assistant = Some(Assistant {
            action,
            text: String::new(),
            running: true,
        });
        Task::run(progress, move |part| action::app(Message::Ai(run, part)))
    }

    fn save_account(&mut self) -> Task<Message> {
        let Some(form) = &mut self.account_form else {
            return Task::none();
        };
        form.busy = true;
        form.error = None;
        Task::perform(
            backend::update_account(
                form.account.id.clone(),
                form.name.trim().to_string(),
                form.signature.text().trim().to_string(),
                form.password.clone(),
            ),
            |result| action::app(Message::AccountSaved(result)),
        )
    }
}

impl Application for MailApp {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = "com.yuos.Mail";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, flags: Self::Flags) -> (Self, Task<Self::Message>) {
        core.window.show_headerbar = false;
        core.window.content_container = false;
        core.window.show_window_menu = false;

        let mut app = Self {
            core,
            accounts: Vec::new(),
            active_account: None,
            system: SystemAccounts::default(),
            contacts: Vec::new(),
            folders: Vec::new(),
            active_folder: "INBOX".into(),
            messages: Vec::new(),
            limit: PAGE,
            exhausted: false,
            loading_older: false,
            selected_id: None,
            selected: None,
            page: None,
            images_shown: false,
            unread_only: false,
            search: String::new(),
            searched_everywhere: false,
            question: None,
            syncing: false,
            loading_accounts: true,
            loading_messages: true,
            menu: None,
            width: 1080.0,
            scale: 1.0,
            notice: None,
            notice_age: 0,
            undo: None,
            assistant: None,
            add_account: None,
            account_form: None,
            compose: None,
            changed_at: None,
            listing: 0,
            ai_run: 0,
        };

        let window = match app.core.main_window_id() {
            Some(id) => Task::batch([
                app.set_window_title(fl!("app-title"), id),
                window::scale_factor(id).map(|scale| action::app(Message::Rescaled(scale))),
            ]),
            None => Task::none(),
        };
        let link = match flags.link {
            Some(link) => app.open_link(&link),
            None => Task::none(),
        };
        let accounts = app.reload_accounts(None);
        (
            app,
            Task::batch([window, accounts, link, load_system_accounts()]),
        )
    }

    fn dbus_activation(&mut self, message: cosmic::dbus_activation::Message) -> Task<Message> {
        match message.msg {
            cosmic::dbus_activation::Details::ActivateAction { action, .. } => {
                self.open_link(&action)
            }
            _ => Task::none(),
        }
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
                if self.compose.is_some() {
                    return self.close_letter(true);
                }
                if let Some(id) = self.core.main_window_id() {
                    return window::close(id);
                }
            }
            Message::Rescaled(scale) => self.scale = scale,
            Message::ToggleMenu(menu) => {
                self.menu = (self.menu != Some(menu)).then_some(menu);
            }
            Message::CloseMenus => self.menu = None,
            Message::DismissNotice => {
                self.notice = None;
                self.undo = None;
            }
            Message::Escape => {
                if self.menu.take().is_some() {
                } else if self.compose.is_some() {
                    return self.close_letter(false);
                } else if self.add_account.is_some() || self.account_form.is_some() {
                    return self.update(Message::CloseDialog);
                } else {
                    self.close_reader();
                }
            }
            Message::Shortcut(key) => {
                if self.compose.is_some()
                    || self.add_account.is_some()
                    || self.account_form.is_some()
                {
                    return Task::none();
                }
                let open = self.selected.is_some();
                return match key {
                    'c' => self.update(Message::Compose),
                    '/' => text_input::focus(view::search_id()),
                    'j' => self.step(true),
                    'k' => self.step(false),
                    'r' if open => self.update(Message::Reply { all: false }),
                    'a' if open => self.update(Message::Reply { all: true }),
                    'f' if open => self.update(Message::Forward),
                    'e' if open => self.update(Message::MoveSelected("Archive".into())),
                    's' if open => self.update(Message::ToggleStar),
                    'u' if open => self.update(Message::MarkUnread),
                    '\u{7f}' if open => self.update(Message::DeleteSelected),
                    _ => Task::none(),
                };
            }
            Message::Tick => {
                self.notice_age = self.notice_age.saturating_add(1);
                if self.notice_age > 3 {
                    self.notice = None;
                    self.undo = None;
                }
                let changed = mailbox_changed_at();
                if changed != self.changed_at {
                    self.changed_at = changed;
                    return self.reload_accounts(None);
                }
            }

            Message::AccountsLoaded(Ok(accounts), select) => {
                let first = std::mem::take(&mut self.loading_accounts);
                self.accounts = accounts;
                if first && !self.accounts.is_empty() {
                    backend::keep_in_sync(true);
                }
                if self.accounts.len() > 1 {
                    self.accounts.insert(
                        0,
                        Account {
                            id: EVERY.into(),
                            name: fl!("all-inboxes"),
                            ..Account::default()
                        },
                    );
                }
                let selected = select.is_some();
                let active = select
                    .or_else(|| self.active_account.clone())
                    .filter(|id| self.account(id).is_some())
                    .or_else(|| self.accounts.first().map(|account| account.id.clone()));
                if active.is_none() {
                    self.active_account = None;
                    self.folders.clear();
                    self.messages.clear();
                    self.close_reader();
                    if self.add_account.is_none() {
                        self.add_account = Some(AddAccountState::default());
                        return text_input::focus(view::account_email_id());
                    }
                    return Task::none();
                }
                if active != self.active_account {
                    self.active_account = active;
                    if selected {
                        self.active_folder = "INBOX".into();
                        self.messages.clear();
                        self.close_reader();
                    }
                }
                return self.reload_folders();
            }
            Message::AccountsLoaded(Err(error), _) => {
                self.loading_accounts = false;
                self.tell(error);
            }
            Message::SystemAccountsLoaded(Ok(system)) => self.system = system,
            Message::SystemAccountsLoaded(Err(_)) => {}
            Message::ContactsLoaded(result) => self.contacts = result.unwrap_or_default(),
            Message::AccountSelected(id) => {
                self.active_account = Some(id);
                self.active_folder = "INBOX".into();
                self.search.clear();
                self.menu = None;
                self.messages.clear();
                self.loading_messages = true;
                self.close_reader();
                let messages = self.restart_list();
                return Task::batch([messages, self.reload_folders()]);
            }
            Message::OpenAddAccount => {
                self.menu = None;
                self.add_account = Some(AddAccountState::default());
                return Task::batch([
                    text_input::focus(view::account_email_id()),
                    load_system_accounts(),
                ]);
            }
            Message::CloseDialog => {
                self.add_account = self.accounts.is_empty().then(AddAccountState::default);
                self.account_form = None;
            }
            Message::AddFieldChanged(field, value) => {
                if let Some(state) = &mut self.add_account {
                    state.error = None;
                    match field {
                        AccountField::Email => {
                            state.details &= Provider::of(&value) == Provider::of(&state.email);
                            state.email = value;
                        }
                        AccountField::Password => state.password = value,
                        AccountField::Name => state.name = value,
                        AccountField::Imap => state.imap = value,
                        AccountField::Smtp => state.smtp = value,
                    }
                }
            }
            Message::SubmitAddress => {
                let Some(state) = &self.add_account else {
                    return Task::none();
                };
                let Some(provider) = Provider::of(&state.email) else {
                    return Task::none();
                };
                if !state.use_password && self.signs_in(provider) {
                    return self.update(Message::SignIn(provider));
                }
                if let Some(state) = &mut self.add_account {
                    state.details = true;
                    (state.imap, state.smtp) = provider.endpoints(&state.email);
                }
                return text_input::focus(view::account_password_id());
            }
            Message::UseAppPassword => {
                if let Some(state) = &mut self.add_account {
                    state.use_password = true;
                }
                return self.update(Message::SubmitAddress);
            }
            Message::SignIn(provider) => {
                if let Some(state) = &mut self.add_account {
                    state.busy = true;
                    state.error = None;
                }
                let name = if provider == Provider::Google {
                    "google"
                } else {
                    "microsoft"
                };
                return Task::perform(backend::connect_system_account(name), |result| {
                    action::app(Message::AccountConnected(result))
                });
            }
            Message::SubmitPassword => {
                let Some(state) = &mut self.add_account else {
                    return Task::none();
                };
                let fields = [
                    &state.email,
                    &state.password,
                    &state.name,
                    &state.imap,
                    &state.smtp,
                ]
                .map(|field| field.trim().to_string());
                let [email, password, name, imap, smtp] = fields;
                if [&email, &password, &imap, &smtp]
                    .iter()
                    .any(|field| field.is_empty())
                {
                    state.error = Some(fl!("error-account-fields"));
                    return Task::none();
                }
                state.busy = true;
                state.error = None;
                return Task::perform(
                    backend::connect_account(email, password, name, imap, smtp),
                    |result| action::app(Message::AccountConnected(result)),
                );
            }
            Message::AccountConnected(Ok(account)) => {
                self.add_account = None;
                self.syncing = true;
                backend::keep_in_sync(true);
                let sync = Task::perform(backend::sync(account.clone(), None), |result| {
                    action::app(Message::Synced(result))
                });
                return Task::batch([self.reload_accounts(Some(account)), sync]);
            }
            Message::AccountConnected(Err(error)) => {
                if let Some(state) = &mut self.add_account {
                    state.busy = false;
                    state.error = Some(error);
                }
            }
            Message::EditAccount(id) => {
                self.menu = None;
                self.account_form = self.account(&id).cloned().map(|account| AccountForm {
                    name: account.name.clone(),
                    signature: text_editor::Content::with_text(&account.signature),
                    account,
                    password: String::new(),
                    removing: false,
                    busy: false,
                    error: None,
                });
            }
            Message::EditFieldChanged(field, value) => {
                if let Some(form) = &mut self.account_form {
                    match field {
                        AccountField::Password => form.password = value,
                        _ => form.name = value,
                    }
                }
            }
            Message::EditSignature(action) => {
                if let Some(form) = &mut self.account_form {
                    form.signature.perform(action);
                }
            }
            Message::SaveAccount => return self.save_account(),
            Message::RemoveAccount => {
                let Some(form) = &mut self.account_form else {
                    return Task::none();
                };
                if !form.removing {
                    form.removing = true;
                    return Task::none();
                }
                form.busy = true;
                if self.accounts.len() == 1 {
                    backend::keep_in_sync(false);
                }
                let id = self
                    .account_form
                    .as_ref()
                    .map(|form| form.account.id.clone());
                return Task::perform(backend::remove_account(id.unwrap_or_default()), |result| {
                    action::app(Message::AccountSaved(result))
                });
            }
            Message::AccountSaved(Ok(())) => {
                self.account_form = None;
                return self.reload_accounts(None);
            }
            Message::AccountSaved(Err(error)) => {
                if let Some(form) = &mut self.account_form {
                    form.busy = false;
                    form.error = Some(error);
                }
            }

            Message::FoldersLoaded(Ok(mut folders)) => {
                let after_inbox = folders.iter().position(|folder| folder.id == "INBOX");
                folders.insert(
                    after_inbox.map_or(0, |at| at + 1),
                    Folder {
                        id: STARRED.into(),
                        name: fl!("folder-starred"),
                        ..Folder::default()
                    },
                );
                self.folders = folders;
                if !self
                    .folders
                    .iter()
                    .any(|folder| folder.id == self.active_folder)
                {
                    self.active_folder = "INBOX".into();
                }
                self.changed_at = mailbox_changed_at();
                return self.reload_messages();
            }
            Message::FoldersLoaded(Err(error)) => self.tell(error),
            Message::FolderSelected(id) => {
                self.active_folder = id;
                self.search.clear();
                self.messages.clear();
                self.loading_messages = true;
                self.close_reader();
                return self.restart_list();
            }
            Message::SearchChanged(search) => {
                self.search = search;
                return self.restart_list();
            }
            Message::SearchEverywhere => {
                if self.searching() && !self.searched_everywhere {
                    self.searched_everywhere = true;
                    self.syncing = true;
                    return self.reload_messages();
                }
            }
            Message::SetUnreadOnly(unread_only) => {
                self.unread_only = unread_only;
                return self.restart_list();
            }
            Message::Sync => {
                if let Some(account) = self.active_account.clone().filter(|_| !self.syncing) {
                    self.syncing = true;
                    return Task::perform(backend::sync(account, None), |result| {
                        action::app(Message::Synced(result))
                    });
                }
            }
            Message::Synced(result) => {
                self.syncing = false;
                // The account itself remembers why it could not sync.
                let _ = result;
                return self.reload_accounts(None);
            }
            Message::MessagesLoaded(listing, _) if listing != self.listing => {}
            Message::MessagesLoaded(_, Ok(messages)) => {
                self.loading_messages = false;
                if self.searched_everywhere {
                    self.syncing = false;
                }
                if self.loading_older {
                    self.loading_older = false;
                    self.exhausted = messages.len() <= self.messages.len();
                }
                self.messages = messages;
            }
            Message::MessagesLoaded(_, Err(error)) => {
                self.loading_messages = false;
                self.syncing = false;
                self.tell(error);
            }
            Message::ReachedEnd => {
                if self.loading_older || self.exhausted || self.messages.is_empty() {
                    return Task::none();
                }
                if self.messages.len() >= self.limit {
                    self.limit += PAGE;
                    return self.reload_messages();
                }
                if self.searching() || self.active_folder == STARRED {
                    return Task::none();
                }
                let Some(account) = self.active_account.clone() else {
                    return Task::none();
                };
                self.loading_older = true;
                return Task::perform(
                    backend::sync(account, Some(self.active_folder.clone())),
                    |result| action::app(Message::OlderLoaded(result)),
                );
            }
            Message::OlderLoaded(result) => {
                self.exhausted = result.is_err();
                self.limit += PAGE;
                return self.reload_messages();
            }
            Message::AskMailbox => {
                let (Some(account), true) = (self.active_account.clone(), self.searching()) else {
                    return Task::none();
                };
                self.ai_run += 1;
                let run = self.ai_run;
                let text = self.search.trim().to_string();
                self.question = Some(Question {
                    text: text.clone(),
                    answer: String::new(),
                    sources: Vec::new(),
                    running: true,
                });
                return Task::perform(backend::evidence(account, text), move |result| {
                    action::app(Message::EvidenceFound(run, result))
                });
            }
            Message::EvidenceFound(run, _) | Message::MailboxAnswer(run, _)
                if run != self.ai_run => {}
            Message::EvidenceFound(run, Ok(found)) => {
                if let Some(question) = &mut self.question {
                    question.sources = found.clone();
                    return cosmic::iced::Task::future(backend::answer(
                        question.text.clone(),
                        found,
                    ))
                    .then(move |answer| {
                        Task::run(answer, move |part| {
                            action::app(Message::MailboxAnswer(run, part))
                        })
                    });
                }
            }
            Message::EvidenceFound(_, Err(error)) => {
                if let Some(question) = &mut self.question {
                    question.running = false;
                    question.answer = error;
                }
            }
            Message::MailboxAnswer(_, progress) => {
                if let Some(question) = &mut self.question {
                    match progress {
                        AiProgress::Text(text) => question.answer = text,
                        AiProgress::Done => question.running = false,
                        AiProgress::Failed(error) => {
                            question.running = false;
                            question.answer = error;
                        }
                    }
                }
            }
            Message::CloseAnswer => self.question = None,

            Message::MessageSelected(id) => {
                self.selected_id = Some(id.clone());
                self.assistant = None;
                self.menu = None;
                return load_message(id);
            }
            Message::MessageLoaded(Ok(message)) => {
                if self.selected_id.as_ref() == Some(&message.summary.id) {
                    return self.open_message(message);
                }
            }
            Message::MessageLoaded(Err(error)) => {
                self.tell(error);
                self.close_reader();
            }
            Message::LinkedMessageLoaded(Ok(message)) => {
                self.active_account = Some(message.summary.account.clone());
                self.active_folder = message.summary.folder.clone();
                self.search.clear();
                let opened = self.open_message(message);
                return Task::batch([opened, self.reload_folders()]);
            }
            Message::LinkedMessageLoaded(Err(error)) => self.tell(error),
            Message::CloseReader => self.close_reader(),
            Message::ShowImages => {
                self.images_shown = true;
                if let Some(message) = &self.selected {
                    return load_images(message, true);
                }
            }
            Message::ImagesLoaded(id, _) if self.selected_id.as_ref() != Some(&id) => {}
            Message::ImagesLoaded(_, Ok(images)) => {
                if let Some(message) = &self.selected {
                    self.page = Some(Page::new(&message.html, images));
                }
            }
            Message::ImagesLoaded(_, Err(error)) => self.tell(error),
            Message::OpenLink(link) => {
                if link.starts_with("mailto:") {
                    return self.open_link(&link);
                }
                if (link.starts_with("https://") || link.starts_with("http://"))
                    && let Err(error) = open::that_detached(&link)
                {
                    self.tell(error.to_string());
                }
            }
            Message::SaveAttachment(attachment, name) => {
                if let Some(message) = &self.selected {
                    let summary = &message.summary;
                    return Task::perform(
                        backend::save_attachment(
                            summary.account.clone(),
                            summary.id.clone(),
                            attachment,
                            name,
                        ),
                        |result| action::app(Message::AttachmentSaved(result)),
                    );
                }
            }
            Message::AttachmentSaved(Ok(saved)) => {
                if saved {
                    self.tell(fl!("attachment-saved"));
                }
            }
            Message::AttachmentSaved(Err(error)) => self.tell(error),
            Message::ToggleStar => {
                if let Some(message) = self.selected.clone() {
                    let state = if message.summary.starred {
                        "unstarred"
                    } else {
                        "starred"
                    };
                    return self.mark(&message, state);
                }
            }
            Message::MarkUnread => {
                if let Some(message) = self.selected.clone() {
                    let marked = self.mark(&message, "unread");
                    self.close_reader();
                    return marked;
                }
            }
            Message::Marked(Ok(problem)) => {
                if let Some(problem) = problem {
                    self.tell(problem);
                }
                return self.reload_folders();
            }
            Message::Marked(Err(error)) => self.tell(error),
            Message::MoveSelected(folder) => {
                let Some(message) = self
                    .selected
                    .as_ref()
                    .map(|message| message.summary.clone())
                else {
                    return Task::none();
                };
                if message.folder == folder {
                    return Task::none();
                }
                let moved = Moved {
                    account: message.account.clone(),
                    id: String::new(),
                    from: message.folder,
                };
                let stored = Task::perform(
                    backend::move_to(message.account, message.id, folder),
                    move |result| action::app(Message::MovedTo(moved.clone(), result)),
                );
                return Task::batch([self.leave_message(), stored]);
            }
            Message::DeleteSelected => {
                let Some(message) = self
                    .selected
                    .as_ref()
                    .map(|message| message.summary.clone())
                else {
                    return Task::none();
                };
                if !matches!(message.folder.as_str(), "Trash" | "Junk" | "Drafts") {
                    return self.update(Message::MoveSelected("Trash".into()));
                }
                let deleted =
                    Task::perform(backend::delete(message.account, message.id), |result| {
                        action::app(Message::Changed(result))
                    });
                return Task::batch([self.leave_message(), deleted]);
            }
            Message::MovedTo(moved, Ok(id)) => {
                self.tell(fl!("moved"));
                self.undo = Some(Moved { id, ..moved });
                return self.reload_folders();
            }
            Message::MovedTo(_, Err(error)) | Message::Changed(Err(error)) => {
                self.tell(error);
                self.undo = None;
                return self.reload_folders();
            }
            Message::UndoMove(moved) => {
                self.notice = None;
                self.undo = None;
                return Task::perform(
                    backend::move_to(moved.account, moved.id, moved.from),
                    |result| action::app(Message::Changed(result.map(drop))),
                );
            }
            Message::Changed(Ok(())) => return self.reload_folders(),
            Message::AnswerInvitation(response) => {
                if let Some(message) = &mut self.selected {
                    if let Some(invitation) = &mut message.invitation {
                        invitation.response = Some(response.into());
                    }
                    return Task::perform(
                        backend::answer_invitation(message.clone(), response),
                        |result| action::app(Message::InvitationAnswered(result)),
                    );
                }
            }
            Message::InvitationAnswered(result) => {
                self.tell(match result {
                    Ok(()) => fl!("answer-sent"),
                    Err(error) => error,
                });
                if let Some(id) = self.selected_id.clone() {
                    return load_message(id);
                }
            }
            Message::AddProposal(proposal) => {
                self.assistant = None;
                return Task::perform(backend::add_proposal(proposal), |result| {
                    action::app(Message::Handed(result.map(|()| Some(fl!("event-added")))))
                });
            }
            Message::AddTask => {
                self.menu = None;
                if let Some(message) = self.selected.clone() {
                    return Task::perform(backend::add_task(message), |result| {
                        action::app(Message::Handed(result.map(|()| Some(fl!("task-added")))))
                    });
                }
            }
            Message::AddToWorkspace => {
                self.menu = None;
                if let Some(message) = self.selected.clone() {
                    return Task::perform(backend::add_to_workspace(message), |result| {
                        action::app(Message::Handed(result.map(|()| None)))
                    });
                }
            }
            Message::AskYu => {
                self.menu = None;
                if let Some(message) = self.selected.clone() {
                    return Task::perform(backend::ask_yu(message), |result| {
                        action::app(Message::Handed(result.map(|()| None)))
                    });
                }
            }
            Message::Handed(Ok(notice)) => {
                if let Some(notice) = notice {
                    self.tell(notice);
                }
            }
            Message::Handed(Err(error)) => self.tell(error),
            Message::RunAi(action) => {
                self.menu = None;
                return self.assist(action);
            }
            Message::Ai(run, _) if run != self.ai_run => {}
            Message::Ai(_, progress) => {
                if let Some(assistant) = &mut self.assistant {
                    match progress {
                        AiProgress::Text(text) => assistant.text = text,
                        AiProgress::Done => assistant.running = false,
                        AiProgress::Failed(error) => {
                            assistant.running = false;
                            // An error is prose, whatever the task was.
                            assistant.action = AiAction::Summarize;
                            assistant.text = error;
                        }
                    }
                }
            }
            Message::CloseAssistant => self.assistant = None,

            Message::Compose => return self.compose_to(writing::MailTo::default()),
            Message::Reply { all } => return self.reply(all, ""),
            Message::ReplyWith(text) => return self.reply(false, &text),
            Message::Forward => return self.forward(),
            Message::EditDraft => return self.edit_draft(),
            Message::SendDraft => {
                if let Some(message) = &self.selected {
                    let summary = &message.summary;
                    return Task::perform(
                        backend::send_draft(summary.account.clone(), summary.id.clone()),
                        |result| action::app(Message::DraftSent(result)),
                    );
                }
            }
            Message::DraftSent(Ok(problem)) => {
                self.tell(problem.unwrap_or_else(|| fl!("sent")));
                self.close_reader();
                return self.reload_folders();
            }
            Message::DraftSent(Err(error)) => self.tell(error),
            Message::Letter(change) => return self.change_letter(change),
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
        let events = event::listen_with(|event, status, _id| match event {
            Event::Window(window::Event::CloseRequested) => Some(Message::WindowClose),
            Event::Window(window::Event::Rescaled(scale)) => Some(Message::Rescaled(scale)),
            Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) => match key {
                Key::Named(Named::Escape) => Some(Message::Escape),
                _ if status == event::Status::Captured => None,
                Key::Named(Named::Delete) => Some(Message::Shortcut('\u{7f}')),
                Key::Character(text) if modifiers.control() => match text.as_str() {
                    "q" | "w" => Some(Message::WindowClose),
                    "n" => Some(Message::Compose),
                    _ => None,
                },
                Key::Character(text) if !modifiers.alt() && !modifiers.logo() => {
                    text.chars().next().map(Message::Shortcut)
                }
                _ => None,
            },
            _ => None,
        });
        // Mail also changes in the background and at the Agent's hands.
        let changes = cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::Tick);
        Subscription::batch([events, changes])
    }
}
