// SPDX-License-Identifier: GPL-3.0-only

mod chat;
mod compose;
mod home;
mod later;
mod settings;
mod view;

use crate::backend::{
    self, Account, Contact, EVERY, Folder, FullMessage, HOME, Key as PgpKey, MessageSummary, Moved,
    Query, Queued, STARRED, SystemAccounts, Translation,
};
use crate::page::{Images, Page, Pictures};
use crate::panes::{Divider, GAP, Panes};
use crate::prefs::Prefs;
use crate::{fl, localize, service, time, writing};
use compose::ComposeState;
use cosmic::app::{Core, CosmicFlags, Task};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::keyboard::{Event as KeyEvent, Key, Modifiers};
use cosmic::iced::widget::scrollable;
use cosmic::iced::{Event, Subscription, clipboard, event, mouse, touch, window};
use cosmic::widget::text_input;
use cosmic::{Application, ApplicationExt, Element, action};
use std::collections::HashMap;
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

/// The open message in another language.
#[derive(Debug, Default)]
enum Translated {
    #[default]
    No,
    Running,
    Shown(Translation),
    /// It is here, but the owner went back to the original.
    Hidden(Translation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Accounts,
    More,
    Senders,
    Later,
    PickedLater,
    PickedMove,
    SendLater,
    Folder,
    RuleFolder,
    SettingsAccount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountField {
    Email,
    Password,
    Name,
    Imap,
    Smtp,
}

/// What the notice on screen can take back.
#[derive(Debug)]
enum Undo {
    Moves(Vec<Moved>),
    /// A letter that has not left yet. What the owner wrote comes back as it was,
    /// or from the draft it was sent from.
    Letter(Queued, Option<Box<ComposeState>>),
}

/// A name for a new folder, or a new name for one.
#[derive(Debug, Default)]
struct FolderForm {
    folder: Option<String>,
    name: String,
    busy: bool,
    error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    Rescaled(f32),
    FoldSidebar,
    DividerPressed(Divider),
    DividerReleased,
    DividerReset(Divider),
    PointerMoved(f32),
    Escape,
    Shortcut(char),
    ToggleMenu(Menu),
    CloseMenus,
    DismissNotice,
    Undo,
    Modifiers(Modifiers),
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
    Settings(settings::Change),
    Home(home::Change),
    Chat(chat::Change),

    FoldersLoaded(Result<Vec<Folder>, String>),
    FolderSelected(String),
    NameFolder(Option<String>),
    FolderName(String),
    SaveFolder,
    FolderSaved(Result<(), String>),
    /// Delete a folder or all of its messages, once the owner asked twice.
    RemoveFolder,
    EmptyFolder,
    SearchChanged(String),
    SearchEverywhere,
    SetUnreadOnly(bool),
    Sync,
    Synced(Result<(), String>),
    MessagesLoaded(u64, Result<Vec<MessageSummary>, String>),
    ReachedEnd,
    OlderLoaded(Result<(), String>),
    ReadAll,
    Copy(String),

    RowPressed(String),
    /// The pointer came to an avatar, or left it.
    Pointed(String, bool),
    TogglePicked(String),
    PickAll,
    ClearPicked,
    MarkPicked(&'static str),
    MovePicked(String),
    DeletePicked,
    Later(later::Change),
    MessageSelected(String),
    /// The message with an id. After a move it comes with another one.
    MessageLoaded(String, Result<FullMessage, String>),
    LinkedMessageLoaded(Result<FullMessage, String>),
    CloseReader,
    ShowImages,
    ImagesLoaded(String, Result<Images, String>),
    /// Fold a message of the conversation, or unfold it.
    FoldMessage(String),
    ShowQuote(String),
    Translate,
    TranslationMade(String, Result<Translation, String>),
    SortSender(&'static str),
    OpenLink(String),
    /// A message, one of its attachments, and for saving its name.
    OpenAttachment(String, String),
    SaveAttachment(String, String, String),
    AttachmentSaved(Result<bool, String>),
    ToggleStar,
    MarkUnread,
    Marked(Result<Option<String>, String>),
    MoveSelected(String),
    DeleteSelected,
    Moved(Result<Vec<Moved>, String>),
    Snoozed(Option<String>, Result<(), String>),
    ReturnNow,
    Unsubscribe,
    Unsubscribed(Result<Option<String>, String>),
    Block,
    Print,
    EditQueued,
    SendQueued,
    QueuedSent(Result<(), String>),
    TakenBack(Result<String, String>),
    DraftBack(Result<FullMessage, String>),
    KeysLoaded(Result<Vec<PgpKey>, String>),
    Changed(Result<(), String>),
    AnswerInvitation(&'static str),
    InvitationAnswered(Result<(), String>),
    AddTask,
    AddToWorkspace,
    Handed(Result<Option<String>, String>),

    Compose,
    Reply {
        all: bool,
    },
    Forward,
    EditDraft,
    SendDraft,
    DraftSent(Result<Queued, String>),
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
    /// How many messages the folder had before older ones were asked for.
    older_from: Option<u64>,
    /// Messages chosen for one action together.
    picked: Vec<String>,
    pointed: Option<String>,
    modifiers: Modifiers,
    selected_id: Option<String>,
    selected: Option<FullMessage>,
    /// The HTML of the open conversation, by message.
    pages: HashMap<String, Page>,
    images_shown: bool,
    /// Messages of the conversation that show one line, and those that show what they quote.
    folded: Vec<String>,
    quoting: Vec<String>,
    translated: Translated,
    unread_only: bool,
    search: String,
    searched_everywhere: bool,
    syncing: bool,
    loading_accounts: bool,
    loading_messages: bool,
    menu: Option<Menu>,
    width: f32,
    panes: Panes,
    prefs: Prefs,
    home: home::Home,
    chat: chat::Chat,
    /// The divider under the owner's hand, and how far beside it they took hold.
    dragging: Option<(Divider, Option<f32>)>,
    scale: f32,
    notice: Option<String>,
    /// How long the notice has been up, in ticks.
    notice_age: u8,
    undo: Option<Undo>,
    add_account: Option<AddAccountState>,
    account_form: Option<settings::AccountForm>,
    folder_form: Option<FolderForm>,
    later: Option<later::Later>,
    /// The owner asked once for something that cannot be undone.
    sure: bool,
    keys: Vec<PgpKey>,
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

/// The first `count` characters, or all of a text.
fn until(text: &str, count: Option<usize>) -> String {
    match count {
        Some(count) => text
            .chars()
            .take(count)
            .collect::<String>()
            .trim_end()
            .into(),
        None => text.to_string(),
    }
}

/// Whether a text is not in the language the owner uses Mail in.
fn foreign(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic());
    let (chinese, all) = letters.take(2000).fold((0, 0), |(chinese, all), c| {
        let han = ('\u{4e00}'..='\u{9fff}').contains(&c);
        (chinese + usize::from(han), all + 1)
    });
    all > 12 && (chinese * 4 > all) != localize::language().starts_with("zh")
}

fn load_message(id: String) -> Task<Message> {
    Task::perform(backend::message(id.clone()), move |result| {
        action::app(Message::MessageLoaded(id, result))
    })
}

fn load_system_accounts() -> Task<Message> {
    Task::perform(backend::system_accounts(), |result| {
        action::app(Message::SystemAccountsLoaded(result))
    })
}

fn flag(message: &mut MessageSummary, state: &str) {
    match state {
        "read" => message.unread = false,
        "unread" => message.unread = true,
        "starred" => message.starred = true,
        _ => message.starred = false,
    }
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
        self.pages.clear();
        self.folded.clear();
        self.quoting.clear();
        self.translated = Translated::No;
        self.images_shown = message.images_allowed;
        let alone = message.conversation.is_empty();
        let mut tasks = vec![scroll_to_top(view::reader_id())];
        for part in std::iter::once(&message).chain(&message.conversation) {
            if part.html.trim().is_empty() {
                continue;
            }
            // The messages it repeats are right below.
            let html = until(&part.html, part.quote.html.filter(|_| !alone));
            self.pages
                .insert(part.summary.id.clone(), Page::new(&html, Images::default()));
            if part.attachments.iter().any(|file| file.inline)
                || (part.images_allowed && part.remote_images > 0)
            {
                tasks.push(load_images(part, part.images_allowed));
            }
        }
        let unread: Vec<_> = std::iter::once(&message)
            .chain(&message.conversation)
            .filter(|part| part.summary.unread)
            .map(|part| part.summary.clone())
            .collect();
        self.selected_id = Some(message.summary.id.clone());
        self.selected = Some(message);
        if !unread.is_empty() {
            tasks.push(self.mark_several(unread, "read"));
        }
        Task::batch(tasks)
    }

    /// A message of the open conversation.
    fn part(&self, id: &str) -> Option<&FullMessage> {
        let open = self.selected.as_ref()?;
        std::iter::once(open)
            .chain(&open.conversation)
            .find(|part| part.summary.id == id)
    }

    /// Show the message in its own words, or in those of the translation.
    fn redraw(&mut self) {
        let Some(open) = &self.selected else {
            return;
        };
        let (html, quote) = match &self.translated {
            Translated::Shown(translation) => (&translation.html, translation.quote.html),
            _ => (&open.html, open.quote.html),
        };
        let hidden = !open.conversation.is_empty() && !self.quoting.contains(&open.summary.id);
        let html = until(html, quote.filter(|_| hidden));
        if let Some(page) = self.pages.get_mut(&open.summary.id) {
            *page = page.with_html(&html);
        }
    }

    /// Change a flag of messages here at once and store it.
    fn mark_several(
        &mut self,
        messages: Vec<MessageSummary>,
        state: &'static str,
    ) -> Task<Message> {
        let changed = |id: &str| messages.iter().any(|message| message.id == id);
        let open = self.selected.iter_mut().flat_map(|open| {
            std::iter::once(&mut open.summary)
                .chain(open.conversation.iter_mut().map(|part| &mut part.summary))
        });
        for item in self.messages.iter_mut().chain(open) {
            if changed(&item.id) {
                flag(item, state);
            }
        }
        Task::perform(backend::mark_all(messages, state), |result| {
            action::app(Message::Marked(result))
        })
    }

    /// Change a flag here at once and store it.
    fn mark(&mut self, message: &FullMessage, state: &'static str) -> Task<Message> {
        let id = &message.summary.id;
        let listed = self.messages.iter_mut().filter(|item| &item.id == id);
        let open = self.selected.iter_mut().map(|open| &mut open.summary);
        for item in listed.chain(open.filter(|item| &item.id == id)) {
            flag(item, state);
        }
        Task::perform(
            backend::mark(message.summary.account.clone(), id.clone(), state),
            |result| action::app(Message::Marked(result)),
        )
    }

    fn close_reader(&mut self) {
        self.selected_id = None;
        self.selected = None;
        self.pages.clear();
        self.menu = None;
        self.sure = false;
    }

    fn picked_messages(&self) -> Vec<MessageSummary> {
        let picked = |message: &&MessageSummary| self.picked.contains(&message.id);
        self.messages.iter().filter(picked).cloned().collect()
    }

    /// The messages between the last picked one and this one, both included.
    fn pick_range(&mut self, id: &str) {
        let place = |id: &str| self.messages.iter().position(|item| item.id == id);
        let from = self.picked.last().and_then(|last| place(last));
        let (Some(to), Some(from)) = (place(id), from.or_else(|| place(id))) else {
            return;
        };
        for message in &self.messages[from.min(to)..=from.max(to)] {
            if !self.picked.contains(&message.id) {
                self.picked.push(message.id.clone());
            }
        }
    }

    /// Take messages out of the list before the service answers.
    fn drop_rows(&mut self, gone: &[MessageSummary]) -> Task<Message> {
        self.picked.clear();
        self.menu = None;
        let gone = |id: &str| gone.iter().any(|item| item.id == id);
        let open = self.selected_id.clone().filter(|id| gone(id));
        let next = if open.is_some() {
            self.leave_message()
        } else {
            Task::none()
        };
        self.messages.retain(|item| !gone(&item.id));
        next
    }

    /// Move messages to Trash, or delete those for good that are already there.
    fn discard(&mut self, messages: Vec<MessageSummary>) -> Task<Message> {
        let last = |message: &MessageSummary| {
            matches!(message.folder.as_str(), "Trash" | "Junk" | "Drafts")
        };
        let (deleted, moved): (Vec<_>, Vec<_>) = messages.into_iter().partition(last);
        if deleted.is_empty() {
            return self.relocate(moved, "Trash".into());
        }
        let next = self.drop_rows(&deleted);
        let stored = Task::perform(backend::delete_all(deleted), |result| {
            action::app(Message::Changed(result))
        });
        Task::batch([next, stored, self.relocate(moved, "Trash".into())])
    }

    fn in_outbox(&self) -> bool {
        self.open_queued().is_some()
    }

    fn open_queued(&self) -> Option<Queued> {
        let summary = &self.selected.as_ref()?.summary;
        (summary.folder == "Outbox").then(|| Queued {
            account: summary.account.clone(),
            id: summary.id.clone(),
        })
    }

    fn relocate(&mut self, messages: Vec<MessageSummary>, folder: String) -> Task<Message> {
        let moving: Vec<_> = messages
            .into_iter()
            .filter(|message| message.folder != folder)
            .collect();
        if moving.is_empty() {
            return Task::none();
        }
        let next = self.drop_rows(&moving);
        let stored = Task::perform(backend::move_all(moving, folder), |result| {
            action::app(Message::Moved(result))
        });
        Task::batch([next, stored])
    }

    /// Hide messages until a time, or bring them back now.
    fn snooze(&mut self, picked: bool, until: Option<jiff::civil::DateTime>) -> Task<Message> {
        let messages = if picked {
            self.picked_messages()
        } else {
            let open = self.selected.iter();
            open.map(|message| message.summary.clone()).collect()
        };
        if messages.is_empty() {
            return Task::none();
        }
        let shown = until.map(view::short_moment);
        let next = self.drop_rows(&messages);
        let stored = Task::perform(
            backend::snooze(messages, until.map(later::plain)),
            move |result| action::app(Message::Snoozed(shown.clone(), result)),
        );
        Task::batch([next, stored])
    }

    /// The addresses the owner sends from, as `(account, sender)`. An empty
    /// sender stands for the account's own address.
    fn identities(&self) -> Vec<(&Account, &str)> {
        self.own_accounts()
            .flat_map(|account| {
                let aliases = account.aliases.iter().map(String::as_str);
                std::iter::once("")
                    .chain(aliases)
                    .map(move |alias| (account, alias))
            })
            .collect()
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
            Some(next) if self.panes.split(self.room()) => {
                let id = next.id.clone();
                self.update(Message::MessageSelected(id))
            }
            _ => Task::none(),
        }
    }

    /// The width of Yu's pane while it stands beside the mail.
    fn chat_beside(&self) -> Option<f32> {
        let alone = self.at_home() && self.selected_id.is_none();
        self.panes
            .chat(self.width)
            .filter(|_| self.chat.open && !alone)
    }

    /// The width that Yu's pane leaves to the rest of the window.
    fn room(&self) -> f32 {
        self.width - self.chat_beside().map_or(0.0, |chat| chat + GAP)
    }

    fn fold(&mut self, folded: bool) {
        self.panes.folded = folded;
        self.panes.save();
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
        if self.at_home() {
            return Task::perform(backend::overview(account), move |result| {
                action::app(Message::Home(home::Change::Loaded(listing, result)))
            });
        }
        let query = Query {
            account,
            folder: self.active_folder.clone(),
            unread: self.unread_only,
            search: self.search.clone(),
            remote: self.searched_everywhere,
            focused: self.prefs.aside,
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
        self.older_from = None;
        self.picked.clear();
        self.sure = false;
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

    /// The folder of the service behind the list in view, and how many messages it has.
    fn behind(&self) -> (String, u64) {
        let folder = match backend::aside(&self.active_folder) {
            Some(_) => "INBOX",
            None => self.active_folder.as_str(),
        };
        let known = self.folders.iter().find(|item| item.id == folder);
        (folder.into(), known.map_or(0, |item| item.total_count))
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

        let prefs = Prefs::load();
        let mut app = Self {
            core,
            accounts: Vec::new(),
            active_account: None,
            system: SystemAccounts::default(),
            contacts: Vec::new(),
            folders: Vec::new(),
            active_folder: if prefs.home { HOME } else { "INBOX" }.into(),
            messages: Vec::new(),
            limit: PAGE,
            exhausted: false,
            loading_older: false,
            older_from: None,
            picked: Vec::new(),
            pointed: None,
            modifiers: Modifiers::default(),
            selected_id: None,
            selected: None,
            pages: HashMap::new(),
            images_shown: false,
            folded: Vec::new(),
            quoting: Vec::new(),
            translated: Translated::No,
            unread_only: false,
            search: String::new(),
            searched_everywhere: false,
            syncing: false,
            loading_accounts: true,
            loading_messages: true,
            menu: None,
            width: 1080.0,
            panes: Panes::load(),
            prefs,
            home: home::Home::default(),
            chat: chat::Chat::default(),
            dragging: None,
            scale: 1.0,
            notice: None,
            notice_age: 0,
            undo: None,
            add_account: None,
            account_form: None,
            folder_form: None,
            later: None,
            sure: false,
            keys: Vec::new(),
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
            Message::FoldSidebar => {
                if self.compose.is_none() {
                    self.fold(!self.panes.folded);
                }
            }
            Message::DividerPressed(divider) => self.dragging = Some((divider, None)),
            Message::DividerReleased => {
                if self.dragging.take().is_some() {
                    self.panes.save();
                }
            }
            Message::DividerReset(divider) => {
                self.panes.reset(divider);
                self.panes.save();
            }
            Message::PointerMoved(x) => {
                let (window, room) = (self.width, self.room());
                if let Some((divider, grip)) = &mut self.dragging {
                    let width = if *divider == Divider::Chat {
                        window
                    } else {
                        room
                    };
                    let at = self.panes.at(*divider, width);
                    let grip = *grip.get_or_insert(x - at);
                    self.panes.pull(*divider, x - grip, width);
                }
            }
            Message::ToggleMenu(menu) => {
                self.menu = (self.menu != Some(menu)).then_some(menu);
            }
            Message::CloseMenus => {
                self.menu = None;
                self.sure = false;
            }
            Message::DismissNotice => {
                self.notice = None;
                self.undo = None;
            }
            Message::Undo => {
                self.notice = None;
                match self.undo.take() {
                    Some(Undo::Moves(moves)) => {
                        return Task::perform(backend::move_back(moves), |result| {
                            action::app(Message::Changed(result))
                        });
                    }
                    Some(Undo::Letter(queued, letter)) => {
                        let back = Task::perform(backend::take_back(queued.clone()), |result| {
                            action::app(Message::TakenBack(result))
                        });
                        self.undo = Some(Undo::Letter(queued, letter));
                        return back;
                    }
                    None => {}
                }
            }
            Message::Modifiers(modifiers) => self.modifiers = modifiers,
            Message::Escape => {
                if self.menu.take().is_some() {
                } else if self.later.take().is_some() || self.folder_form.take().is_some() {
                } else if self.compose.is_some() {
                    return self.close_letter(false);
                } else if self.add_account.is_some() || self.account_form.is_some() {
                    return self.update(Message::CloseDialog);
                } else if !self.picked.is_empty() {
                    self.picked.clear();
                } else if self.selected_id.is_none() && self.chat.open {
                    self.chat.open = false;
                } else if self.selected_id.is_none()
                    && backend::aside(&self.active_folder).is_some()
                {
                    return self.update(Message::FolderSelected("INBOX".into()));
                } else {
                    self.close_reader();
                }
            }
            Message::Shortcut(key) => {
                if self.compose.is_some()
                    || self.add_account.is_some()
                    || self.account_form.is_some()
                    || self.folder_form.is_some()
                    || self.later.is_some()
                {
                    return Task::none();
                }
                let picked = !self.picked.is_empty();
                let open = self.selected.is_some() && !self.in_outbox();
                return match key {
                    'z' if self.undo.is_some() => self.update(Message::Undo),
                    'e' if picked => self.update(Message::MovePicked("Archive".into())),
                    's' if picked => self.update(Message::MarkPicked("starred")),
                    'u' if picked => self.update(Message::MarkPicked("unread")),
                    '\u{7f}' if picked => self.update(Message::DeletePicked),
                    'x' => match self.selected_id.clone() {
                        Some(id) => self.update(Message::TogglePicked(id)),
                        None => Task::none(),
                    },
                    'c' => self.update(Message::Compose),
                    '/' => {
                        self.fold(false);
                        text_input::focus(view::search_id())
                    }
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
                let ticks = match &self.undo {
                    Some(Undo::Letter(..)) => self.prefs.regret.max(5) / 2 - 1,
                    _ => 3,
                };
                if i64::from(self.notice_age) > ticks {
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
                self.finish_letter();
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
                if self.active_folder == HOME {
                    self.home = home::Home::default();
                } else {
                    self.active_folder = "INBOX".into();
                }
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
                // Adding an account leads back to the settings it was opened from.
                if self.add_account.take().is_none() {
                    self.account_form = None;
                }
                self.add_account = self.accounts.is_empty().then(AddAccountState::default);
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
            Message::Settings(change) => return self.change_settings(change),
            Message::Home(change) => return self.change_home(change),
            Message::Chat(change) => return self.change_chat(change),

            Message::FoldersLoaded(Ok(mut folders)) => {
                let after_inbox = folders
                    .iter()
                    .rposition(|folder| matches!(folder.id.as_str(), "INBOX" | "Snoozed"));
                folders.insert(
                    after_inbox.map_or(0, |at| at + 1),
                    Folder {
                        id: STARRED.into(),
                        name: fl!("folder-starred"),
                        ..Folder::default()
                    },
                );
                folders.insert(
                    0,
                    Folder {
                        id: HOME.into(),
                        name: fl!("home"),
                        ..Folder::default()
                    },
                );
                self.folders = folders;
                let known = |folder: &Folder| folder.id == self.active_folder;
                if backend::aside(&self.active_folder).is_none() && !self.folders.iter().any(known)
                {
                    self.active_folder = "INBOX".into();
                }
                if !self.loading_older
                    && let Some(before) = self.older_from.take()
                {
                    self.exhausted = self.behind().1 <= before;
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
            Message::NameFolder(folder) => {
                self.menu = None;
                let known = self
                    .folders
                    .iter()
                    .find(|item| Some(&item.id) == folder.as_ref());
                let name = known.map_or("", |item| item.name.as_str());
                self.folder_form = Some(FolderForm {
                    name: name.rsplit(['/', '.']).next().unwrap_or(name).to_string(),
                    folder,
                    ..FolderForm::default()
                });
                return text_input::focus(view::field_id("folder-name"));
            }
            Message::FolderName(name) => {
                if let Some(form) = &mut self.folder_form {
                    form.name = name;
                    form.error = None;
                }
            }
            Message::SaveFolder => {
                let account = self.active_account.clone().filter(|id| id != EVERY);
                let (Some(form), Some(account)) = (&mut self.folder_form, account) else {
                    return Task::none();
                };
                let name = form.name.trim().to_string();
                if name.is_empty() || form.busy {
                    return Task::none();
                }
                form.busy = true;
                let done = |result| action::app(Message::FolderSaved(result));
                return match form.folder.clone() {
                    Some(folder) => {
                        Task::perform(backend::rename_folder(account, folder, name), done)
                    }
                    None => Task::perform(backend::create_folder(account, name), done),
                };
            }
            Message::FolderSaved(Ok(())) => {
                let renamed = self.folder_form.take().and_then(|form| {
                    let folder = form.folder?;
                    let end = folder.rfind(['/', '.']).map_or(0, |mark| mark + 1);
                    Some((
                        folder.clone(),
                        format!("{}{}", &folder[..end], form.name.trim()),
                    ))
                });
                if let Some((_, now)) = renamed.filter(|(before, _)| *before == self.active_folder)
                {
                    self.active_folder = now;
                    self.close_reader();
                }
                return self.reload_folders();
            }
            Message::FolderSaved(Err(error)) => {
                if let Some(form) = &mut self.folder_form {
                    form.busy = false;
                    form.error = Some(error);
                }
            }
            Message::RemoveFolder | Message::EmptyFolder if !self.sure => self.sure = true,
            Message::RemoveFolder => {
                self.menu = None;
                self.sure = false;
                if let Some(account) = self.active_account.clone() {
                    let folder = std::mem::replace(&mut self.active_folder, "INBOX".into());
                    self.close_reader();
                    self.messages.clear();
                    return Task::perform(backend::remove_folder(account, folder), |result| {
                        action::app(Message::Changed(result))
                    });
                }
            }
            Message::EmptyFolder => {
                self.sure = false;
                if let Some(account) = self.active_account.clone() {
                    self.close_reader();
                    self.messages.clear();
                    self.loading_messages = true;
                    let folder = self.active_folder.clone();
                    return Task::perform(backend::empty_folder(account, folder), |result| {
                        action::app(Message::Changed(result))
                    });
                }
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
                self.messages = messages;
                let listed = &self.messages;
                self.picked
                    .retain(|id| listed.iter().any(|item| &item.id == id));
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
                if self.searching()
                    || matches!(self.active_folder.as_str(), STARRED | "Snoozed" | "Outbox")
                {
                    return Task::none();
                }
                let Some(account) = self.active_account.clone() else {
                    return Task::none();
                };
                let (folder, count) = self.behind();
                self.loading_older = true;
                self.older_from = Some(count);
                return Task::perform(backend::sync(account, Some(folder)), |result| {
                    action::app(Message::OlderLoaded(result))
                });
            }
            Message::OlderLoaded(result) => {
                self.loading_older = false;
                if result.is_err() {
                    self.older_from = None;
                    self.exhausted = true;
                }
                self.limit += PAGE;
                return self.reload_folders();
            }
            Message::ReadAll => {
                let unread = self.messages.iter().filter(|message| message.unread);
                let unread = unread.cloned().collect();
                return self.mark_several(unread, "read");
            }
            Message::Copy(text) => {
                self.tell(fl!("copied"));
                return clipboard::write(text);
            }

            Message::RowPressed(id) => {
                if self.modifiers.shift() {
                    self.pick_range(&id);
                } else if self.modifiers.control() || !self.picked.is_empty() {
                    return self.update(Message::TogglePicked(id));
                } else {
                    return self.update(Message::MessageSelected(id));
                }
            }
            Message::Pointed(id, true) => self.pointed = Some(id),
            Message::Pointed(id, false) => {
                if self.pointed == Some(id) {
                    self.pointed = None;
                }
            }
            Message::TogglePicked(id) => {
                match self.picked.iter().position(|picked| *picked == id) {
                    Some(at) => drop(self.picked.remove(at)),
                    None => self.picked.push(id),
                }
            }
            Message::PickAll => {
                self.picked = self.messages.iter().map(|item| item.id.clone()).collect();
            }
            Message::ClearPicked => self.picked.clear(),
            Message::MarkPicked(state) => {
                let messages = self.picked_messages();
                self.picked.clear();
                return self.mark_several(messages, state);
            }
            Message::MovePicked(folder) => {
                let messages = self.picked_messages();
                return self.relocate(messages, folder);
            }
            Message::DeletePicked => {
                let messages = self.picked_messages();
                return self.discard(messages);
            }
            Message::Later(change) => return self.change_later(change),

            Message::MessageSelected(id) => {
                self.selected_id = Some(id.clone());
                self.pointed = None;
                self.menu = None;
                // Without room beside the mail, Yu's pane would cover it.
                self.chat.open &= self.chat_beside().is_some();
                return load_message(id);
            }
            Message::MessageLoaded(id, _) if self.selected_id.as_ref() != Some(&id) => {}
            Message::MessageLoaded(_, Ok(message)) => return self.open_message(message),
            Message::MessageLoaded(_, Err(error)) => {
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
                let open = self.selected.iter();
                let parts = open.flat_map(|open| std::iter::once(open).chain(&open.conversation));
                return Task::batch(
                    parts
                        .filter(|part| part.remote_images > 0)
                        .map(|part| load_images(part, true)),
                );
            }
            Message::ImagesLoaded(id, Ok(images)) => {
                if let Some(page) = self.pages.get_mut(&id) {
                    *page = page.with_images(images);
                }
            }
            Message::ImagesLoaded(_, Err(error)) => self.tell(error),
            Message::FoldMessage(id) => match self.folded.iter().position(|item| *item == id) {
                Some(at) => drop(self.folded.remove(at)),
                None => self.folded.push(id),
            },
            Message::ShowQuote(id) => {
                if let Some(html) = self.part(&id).map(|part| part.html.clone())
                    && let Some(page) = self.pages.get_mut(&id)
                {
                    *page = page.with_html(&html);
                }
                self.quoting.push(id);
                // The open message may show its translation.
                self.redraw();
            }
            Message::Translate => {
                match std::mem::take(&mut self.translated) {
                    Translated::Shown(translation) => {
                        self.translated = Translated::Hidden(translation);
                    }
                    Translated::Hidden(translation) => {
                        self.translated = Translated::Shown(translation);
                    }
                    Translated::Running => self.translated = Translated::Running,
                    Translated::No => {
                        let Some(open) = &self.selected else {
                            return Task::none();
                        };
                        let id = open.summary.id.clone();
                        self.translated = Translated::Running;
                        return Task::perform(backend::translated(id.clone()), move |result| {
                            action::app(Message::TranslationMade(id.clone(), result))
                        });
                    }
                }
                self.redraw();
            }
            Message::TranslationMade(id, _) if self.selected_id.as_ref() != Some(&id) => {}
            Message::TranslationMade(_, Ok(translation)) => {
                self.translated = Translated::Shown(translation);
                self.redraw();
            }
            Message::TranslationMade(_, Err(error)) => {
                self.translated = Translated::No;
                self.tell(error);
            }
            Message::SortSender(category) => {
                self.menu = None;
                if let Some(open) = &mut self.selected {
                    open.summary.category = category.into();
                    return Task::perform(
                        backend::sort_sender(open.summary.id.clone(), category),
                        |result| action::app(Message::Changed(result)),
                    );
                }
            }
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
            Message::OpenAttachment(part, id) => {
                let Some(message) = self.part(&part) else {
                    return Task::none();
                };
                let Some(file) = message.attachments.iter().find(|file| file.id == id) else {
                    return Task::none();
                };
                let summary = &message.summary;
                if file.content_type == "application/pgp-keys" {
                    return Task::perform(
                        backend::import_attached_key(summary.id.clone(), id),
                        |result| {
                            action::app(Message::Handed(result.map(|()| Some(fl!("key-added")))))
                        },
                    );
                }
                if view::runs(&file.name) {
                    let name = file.name.clone();
                    return self.update(Message::SaveAttachment(part, id, name));
                }
                return Task::perform(
                    backend::open_attachment(
                        summary.account.clone(),
                        summary.id.clone(),
                        id,
                        file.name.clone(),
                    ),
                    |result| action::app(Message::Handed(result.map(|()| None))),
                );
            }
            Message::SaveAttachment(part, attachment, name) => {
                if let Some(message) = self.part(&part) {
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
                self.menu = None;
                let open = self.selected.iter();
                let messages = open.map(|message| message.summary.clone()).collect();
                return self.relocate(messages, folder);
            }
            Message::DeleteSelected => {
                let open = self.selected.iter();
                let messages = open.map(|message| message.summary.clone()).collect();
                return self.discard(messages);
            }
            Message::Moved(Ok(moves)) => {
                self.tell(if moves.len() == 1 {
                    fl!("moved")
                } else {
                    fl!("moved-many", count = moves.len())
                });
                self.undo = Some(Undo::Moves(moves));
                return self.reload_folders();
            }
            Message::Moved(Err(error)) | Message::Changed(Err(error)) => {
                self.tell(error);
                return self.reload_folders();
            }
            Message::Snoozed(until, Ok(())) => {
                self.tell(match until {
                    Some(until) => fl!("snoozed", time = until),
                    None => fl!("returned"),
                });
                return self.reload_folders();
            }
            Message::Snoozed(_, Err(error)) => {
                self.tell(error);
                return self.reload_folders();
            }
            Message::ReturnNow => return self.snooze(false, None),
            Message::Unsubscribe => {
                if let Some(message) = &self.selected {
                    let summary = &message.summary;
                    return Task::perform(
                        backend::unsubscribe(summary.account.clone(), summary.id.clone()),
                        |result| action::app(Message::Unsubscribed(result)),
                    );
                }
            }
            Message::Unsubscribed(Ok(Some(page))) => return self.update(Message::OpenLink(page)),
            Message::Unsubscribed(Ok(None)) => {
                self.tell(fl!("unsubscribed"));
                if let Some(message) = &mut self.selected {
                    message.unsubscribe.clear();
                }
            }
            Message::Unsubscribed(Err(error)) => self.tell(error),
            Message::Block => {
                self.menu = None;
                if let Some(message) = self.selected.clone() {
                    let name = parse_sender(&message.summary.sender).0;
                    let summary = message.summary;
                    let next = self.drop_rows(std::slice::from_ref(&summary));
                    let blocked =
                        Task::perform(backend::block(summary.account, summary.id), move |result| {
                            let notice = fl!("blocked", name = name.clone());
                            action::app(Message::Handed(result.map(|()| Some(notice))))
                        });
                    return Task::batch([next, blocked]);
                }
            }
            Message::Print => {
                self.menu = None;
                if let Some(message) = &self.selected {
                    let pictures = self
                        .pages
                        .get(&message.summary.id)
                        .map_or_else(Pictures::default, Page::pictures);
                    return Task::perform(
                        backend::print(
                            message.summary.subject.clone(),
                            view::printed(message),
                            pictures,
                        ),
                        |result| action::app(Message::Handed(result.map(|()| None))),
                    );
                }
            }
            Message::EditQueued => {
                if let Some(queued) = self.open_queued() {
                    self.undo = Some(Undo::Letter(queued.clone(), None));
                    return Task::perform(backend::take_back(queued), |result| {
                        action::app(Message::TakenBack(result))
                    });
                }
            }
            Message::SendQueued => {
                if let Some(queued) = self.open_queued() {
                    self.tell(fl!("sending"));
                    return Task::perform(backend::send_queued(queued), |result| {
                        action::app(Message::QueuedSent(result))
                    });
                }
            }
            Message::QueuedSent(result) => {
                self.tell(match result {
                    Ok(()) => fl!("sent"),
                    Err(error) => error,
                });
                self.close_reader();
                return self.reload_folders();
            }
            Message::TakenBack(Ok(draft)) => {
                let Some(Undo::Letter(queued, letter)) = self.undo.take() else {
                    return Task::none();
                };
                if let Some(letter) = letter {
                    // The composer still has everything, so the draft is one copy too many.
                    self.compose = Some(*letter);
                    return Task::perform(backend::delete(queued.account, draft), |result| {
                        action::app(Message::Changed(result))
                    });
                }
                self.close_reader();
                self.active_folder = "Drafts".into();
                let opened = Task::perform(backend::message(draft), |result| {
                    action::app(Message::DraftBack(result))
                });
                return Task::batch([opened, self.reload_folders()]);
            }
            Message::TakenBack(Err(error)) => self.tell(error),
            Message::DraftBack(Ok(message)) => {
                let opened = self.open_message(message);
                return Task::batch([opened, self.edit_draft()]);
            }
            Message::DraftBack(Err(error)) => self.tell(error),
            Message::KeysLoaded(result) => self.keys = result.unwrap_or_default(),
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
            Message::Handed(Ok(notice)) => {
                if let Some(notice) = notice {
                    self.tell(notice);
                }
            }
            Message::Handed(Err(error)) => self.tell(error),

            Message::Compose => return self.compose_to(writing::MailTo::default()),
            Message::Reply { all } => return self.reply(all, ""),
            Message::Forward => return self.forward(),
            Message::EditDraft => return self.edit_draft(),
            Message::SendDraft => {
                if let Some(message) = &self.selected {
                    let summary = &message.summary;
                    return Task::perform(
                        backend::send_draft(
                            summary.account.clone(),
                            summary.id.clone(),
                            time::seconds_from_now(self.prefs.regret),
                        ),
                        |result| action::app(Message::DraftSent(result)),
                    );
                }
            }
            Message::DraftSent(Ok(queued)) => {
                self.tell(fl!("sent"));
                if self.prefs.regret > 0 {
                    self.undo = Some(Undo::Letter(queued, None));
                }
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
            Event::Keyboard(KeyEvent::ModifiersChanged(modifiers)) => {
                Some(Message::Modifiers(modifiers))
            }
            Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) => match key {
                Key::Named(Named::Escape) => Some(Message::Escape),
                _ if status == event::Status::Captured => None,
                Key::Named(Named::Delete) => Some(Message::Shortcut('\u{7f}')),
                Key::Character(text) if modifiers.control() => match text.as_str() {
                    "q" | "w" => Some(Message::WindowClose),
                    "n" => Some(Message::Compose),
                    "a" => Some(Message::PickAll),
                    "p" => Some(Message::Print),
                    "z" => Some(Message::Undo),
                    "b" => Some(Message::FoldSidebar),
                    "j" => Some(Message::Chat(chat::Change::Toggle)),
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
        if self.dragging.is_none() {
            return Subscription::batch([events, changes]);
        }
        // A drag goes on wherever the pointer is, also outside the window.
        let drag = event::listen_with(|event, _status, _id| match event {
            Event::Mouse(mouse::Event::CursorMoved { position })
            | Event::Touch(touch::Event::FingerMoved { position, .. }) => {
                Some(Message::PointerMoved(position.x))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                Some(Message::DividerReleased)
            }
            _ => None,
        });
        Subscription::batch([events, changes, drag])
    }
}
