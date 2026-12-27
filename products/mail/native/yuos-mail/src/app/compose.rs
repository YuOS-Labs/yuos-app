// SPDX-License-Identifier: GPL-3.0-only

//! The composer's state and what the owner does in it.

use super::{MailApp, Message, Undo, later, parse_sender, view};
use crate::backend::{self, AiProgress, AttachmentSummary, Contact, Draft, Letter, Queued, Source};
use crate::clip::Clip;
use crate::writing::{self, MailTo};
use crate::{fl, time};
use cosmic::action;
use cosmic::app::Task;
use cosmic::iced::clipboard;
use cosmic::iced::widget::text_editor::{self, Content};
use cosmic::iced::window;
use cosmic::widget::text_input;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    To,
    Cc,
    Bcc,
    Subject,
}

#[derive(Clone, Copy, Debug)]
pub enum Style {
    Bold,
    Italic,
    List,
    Link,
}

#[derive(Clone, Debug)]
pub enum Change {
    Field(Field, String),
    Person(Field, Contact),
    ShowCopies,
    /// An account, and one of its aliases or nothing.
    Sender(String, String),
    Body(text_editor::Action),
    Format(Style),
    Attach,
    Attached(Result<Option<String>, String>),
    Paste,
    Pasted(Option<Clip>),
    RemoveFile(usize),
    RemoveKept(String),
    DropQuote,
    ToggleAi,
    Intent(String),
    Tone(usize),
    Write,
    Written(u64, AiProgress),
    Save,
    Saved(bool, Result<String, String>),
    Discard,
    Sign,
    Encrypt,
    Send,
    /// The letter is in the Outbox; the text says when it goes if that is later.
    Sent(Option<String>, Result<Queued, String>),
}

/// A file from this computer that goes out with the letter.
#[derive(Debug)]
pub struct Attached {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Default)]
pub struct ComposeState {
    pub account: String,
    /// The alias to send from, or nothing for the account's own address.
    pub from: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    /// The Cc and Bcc fields are visible.
    pub copies: bool,
    pub subject: String,
    pub body: Content,
    pub files: Vec<Attached>,
    /// Attachments a stored draft already has.
    pub kept: Vec<AttachmentSummary>,
    pub draft: Option<Draft>,
    pub source: Option<Source>,
    pub sign: bool,
    pub encrypt: bool,
    /// First words of the quoted message.
    pub quote: String,
    in_reply_to: String,
    references: String,
    signature: String,
    /// The recipient field being typed in.
    pub typing: Option<Field>,
    pub show_ai: bool,
    pub intent: String,
    pub tone: usize,
    pub writing: Option<u64>,
    pub busy: bool,
    pub error: Option<String>,
}

fn signed(signature: &str) -> String {
    if signature.is_empty() {
        String::new()
    } else {
        format!("\n\n-- \n{signature}")
    }
}

fn prefixed(prefix: &str, subject: &str) -> String {
    let known = subject
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix));
    if known {
        subject.to_string()
    } else {
        format!("{prefix} {subject}")
    }
}

impl ComposeState {
    /// Nothing the owner would miss.
    fn is_blank(&self) -> bool {
        self.to.trim().is_empty()
            && self.subject.trim().is_empty()
            && self.files.is_empty()
            && self.body.text().trim() == signed(&self.signature).trim()
    }

    fn field(&mut self, field: Field) -> &mut String {
        match field {
            Field::To => &mut self.to,
            Field::Cc => &mut self.cc,
            Field::Bcc => &mut self.bcc,
            Field::Subject => &mut self.subject,
        }
    }

    fn letter(&self) -> Letter {
        let recipients = |field: &str| field.trim().trim_end_matches(',').to_string();
        let body = self.body.text().trim_end().to_string();
        Letter {
            account: self.account.clone(),
            from: self.from.clone(),
            to: recipients(&self.to),
            cc: recipients(&self.cc),
            bcc: recipients(&self.bcc),
            subject: self.subject.trim().to_string(),
            html: writing::formatted(&body),
            body,
            files: self.files.iter().map(|file| file.path.clone()).collect(),
            draft: self.draft.clone(),
            source: self.source.clone(),
            in_reply_to: self.in_reply_to.clone(),
            references: self.references.clone(),
            sign: self.sign,
            encrypt: self.encrypt,
            at: String::new(),
        }
    }

    fn attach(&mut self, path: String) {
        let size = std::fs::metadata(&path).map_or(0, |file| file.len());
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        if !self.files.iter().any(|file| file.path == path) {
            self.files.push(Attached { path, name, size });
        }
    }

    fn failed(&mut self, error: String) {
        self.busy = false;
        self.error = Some(error);
    }
}

impl MailApp {
    /// Choose the sender when there is none yet, and end the text with their signature.
    fn sign_off(&self, letter: &mut ComposeState, text: &str) {
        if letter.account.is_empty() {
            let active = self.active_account.as_deref().unwrap_or_default();
            letter.account = self
                .own_accounts()
                .find(|account| account.id == active)
                .or_else(|| self.own_accounts().find(|account| account.default))
                .or_else(|| self.own_accounts().next())
                .map(|account| account.id.clone())
                .unwrap_or_default();
        }
        if letter.draft.is_none() {
            letter.signature = self
                .account(&letter.account)
                .map(|account| account.signature.clone())
                .unwrap_or_default();
        }
        letter.body = Content::with_text(&format!("{text}{}", signed(&letter.signature)));
    }

    /// A link can open the composer before the accounts are known.
    pub(super) fn finish_letter(&mut self) {
        if let Some(mut letter) = self.compose.take() {
            if letter.account.is_empty() {
                let text = letter.body.text().trim_end().to_string();
                self.sign_off(&mut letter, &text);
            }
            self.compose = Some(letter);
        }
    }

    fn open_letter(&mut self, mut letter: ComposeState, text: &str) -> Task<Message> {
        self.sign_off(&mut letter, text);
        letter.copies |= !letter.cc.is_empty() || !letter.bcc.is_empty();
        let focus = if letter.to.is_empty() {
            view::compose_to_id()
        } else {
            view::compose_body_id()
        };
        self.menu = None;
        self.add_account = None;
        self.compose = Some(letter);
        let contacts = Task::perform(backend::contacts(), |result| {
            action::app(Message::ContactsLoaded(result))
        });
        let keys = Task::perform(backend::keys(), |result| {
            action::app(Message::KeysLoaded(result))
        });
        Task::batch([text_input::focus(focus), contacts, keys])
    }

    pub(super) fn compose_to(&mut self, link: MailTo) -> Task<Message> {
        let letter = ComposeState {
            to: link.to,
            cc: link.cc,
            bcc: link.bcc,
            subject: link.subject,
            ..ComposeState::default()
        };
        self.open_letter(letter, &link.body)
    }

    pub(super) fn reply(&mut self, all: bool, text: &str) -> Task<Message> {
        let Some(message) = &self.selected else {
            return Task::none();
        };
        let own: Vec<(String, &str)> = self
            .identities()
            .into_iter()
            .filter(|(account, _)| account.id == message.summary.account)
            .map(|(account, alias)| {
                let sender = if alias.is_empty() {
                    &account.email
                } else {
                    alias
                };
                (parse_sender(sender).1.to_lowercase(), alias)
            })
            .collect();
        let is_own = |address: &str| own.iter().any(|(own, _)| own == address);
        let everyone = || message.summary.recipients.iter().chain(&message.cc);
        // The answer comes from the address the message was sent to.
        let from = everyone()
            .map(|person| parse_sender(person).1.to_lowercase())
            .find_map(|address| own.iter().find(|(own, _)| *own == address))
            .map_or("", |(_, alias)| alias)
            .to_string();
        // Answering one's own message goes to the people it was sent to.
        let mine = is_own(&parse_sender(&message.summary.sender).1.to_lowercase());
        let (to, others) = if mine {
            (message.summary.recipients.join(", "), message.cc.clone())
        } else {
            let to = if message.reply_to.is_empty() {
                &message.summary.sender
            } else {
                &message.reply_to
            };
            (to.clone(), everyone().cloned().collect())
        };
        let mut cc = Vec::<String>::new();
        for person in others.into_iter().filter(|_| all) {
            let address = parse_sender(&person).1.to_lowercase();
            let known = |listed: &str| listed.to_lowercase().contains(&address);
            if !is_own(&address) && !known(&to) && !cc.iter().any(|listed| known(listed)) {
                cc.push(person);
            }
        }
        let private = message.security.iter().any(|seal| seal == "encrypted");
        let letter = ComposeState {
            account: message.summary.account.clone(),
            from,
            encrypt: private,
            sign: private,
            to,
            cc: cc.join(", "),
            subject: prefixed("Re:", &message.summary.subject),
            source: Some(Source::Reply(message.summary.id.clone())),
            quote: quote(&message.summary.sender, &message.summary.snippet),
            ..ComposeState::default()
        };
        self.open_letter(letter, text)
    }

    pub(super) fn forward(&mut self) -> Task<Message> {
        let Some(message) = &self.selected else {
            return Task::none();
        };
        let letter = ComposeState {
            account: message.summary.account.clone(),
            subject: prefixed("Fwd:", &message.summary.subject),
            source: Some(Source::Forward(message.summary.id.clone())),
            quote: quote(&message.summary.sender, &message.summary.snippet),
            ..ComposeState::default()
        };
        self.open_letter(letter, "")
    }

    pub(super) fn edit_draft(&mut self) -> Task<Message> {
        let Some(message) = self.selected.clone() else {
            return Task::none();
        };
        let alias = |alias: &&str| parse_sender(alias).1 == parse_sender(&message.summary.sender).1;
        let from = self
            .account(&message.summary.account)
            .and_then(|account| account.aliases.iter().map(String::as_str).find(alias))
            .unwrap_or_default()
            .to_string();
        let asked = |wish: &str| message.security.iter().any(|seal| seal.starts_with(wish));
        let letter = ComposeState {
            account: message.summary.account.clone(),
            from,
            sign: asked("sign"),
            encrypt: asked("encrypt"),
            to: message.summary.recipients.join(", "),
            cc: message.cc.join(", "),
            bcc: message.bcc.join(", "),
            subject: message.summary.subject,
            kept: message.attachments,
            draft: Some(Draft {
                id: message.summary.id,
                account: message.summary.account,
                removed: Vec::new(),
            }),
            in_reply_to: message.in_reply_to,
            references: message.references,
            ..ComposeState::default()
        };
        self.open_letter(letter, &message.body)
    }

    /// Close the composer; what the owner wrote stays as a draft.
    pub(super) fn close_letter(&mut self, close_window: bool) -> Task<Message> {
        let Some(letter) = &mut self.compose else {
            return Task::none();
        };
        if letter.busy {
            return Task::none();
        }
        if letter.is_blank() {
            self.compose = None;
            return match self.core.main_window_id().filter(|_| close_window) {
                Some(id) => window::close(id),
                None => Task::none(),
            };
        }
        letter.busy = true;
        letter.error = None;
        Task::perform(backend::save_draft(letter.letter()), move |result| {
            action::app(Message::Letter(Change::Saved(close_window, result)))
        })
    }

    /// Whether the letter's sender has a PGP key to sign and encrypt with.
    pub(super) fn has_key(&self, letter: &ComposeState) -> bool {
        let own = self.account(&letter.account).map(|account| &account.email);
        let sender = if letter.from.is_empty() {
            own.cloned().unwrap_or_default()
        } else {
            parse_sender(&letter.from).1
        };
        let sender = sender.to_lowercase();
        self.keys
            .iter()
            .any(|key| key.own && key.addresses.contains(&sender))
    }

    /// Hand the letter to the Outbox, to go out at a time or once the owner can no longer regret it.
    pub(super) fn send_letter(&mut self, at: Option<jiff::civil::DateTime>) -> Task<Message> {
        let regret = self.prefs.regret;
        let Some(letter) = &mut self.compose else {
            return Task::none();
        };
        if [&letter.to, &letter.cc, &letter.bcc]
            .iter()
            .all(|field| field.trim().is_empty())
        {
            letter.error = Some(fl!("error-recipient"));
            return Task::none();
        }
        letter.busy = true;
        letter.error = None;
        let shown = at.map(view::short_moment);
        let letter = Letter {
            at: at.map_or_else(|| time::seconds_from_now(regret), later::plain),
            ..letter.letter()
        };
        Task::perform(backend::send(letter), move |result| {
            action::app(Message::Letter(Change::Sent(shown.clone(), result)))
        })
    }

    pub(super) fn change_letter(&mut self, change: Change) -> Task<Message> {
        let Some(letter) = &mut self.compose else {
            return Task::none();
        };
        match change {
            Change::Field(field, value) => {
                *letter.field(field) = value;
                letter.typing = Some(field);
                letter.error = None;
            }
            Change::Person(field, person) => {
                let value = letter.field(field);
                *value = writing::complete(value, &person);
                letter.typing = None;
            }
            Change::ShowCopies => {
                letter.copies = true;
                return text_input::focus(view::compose_cc_id());
            }
            Change::Sender(account, from) => {
                self.menu = None;
                let signature = self
                    .accounts
                    .iter()
                    .find(|item| item.id == account)
                    .map(|item| item.signature.clone())
                    .unwrap_or_default();
                letter.account = account;
                letter.from = from;
                let text = letter.body.text();
                let earlier = signed(&letter.signature);
                if letter.draft.is_none()
                    && let Some(text) = text.trim_end().strip_suffix(earlier.trim_end())
                {
                    letter.body = Content::with_text(&format!("{text}{}", signed(&signature)));
                    letter.signature = signature;
                }
            }
            Change::Body(action) => letter.body.perform(action),
            Change::Format(style) => {
                match style {
                    Style::Bold => writing::emphasize(&mut letter.body, "**"),
                    Style::Italic => writing::emphasize(&mut letter.body, "*"),
                    Style::List => writing::list(&mut letter.body),
                    Style::Link => writing::link(&mut letter.body),
                }
                return text_input::focus(view::compose_body_id());
            }
            Change::Attach => {
                return Task::perform(backend::pick_file(), |result| {
                    action::app(Message::Letter(Change::Attached(result)))
                });
            }
            Change::Attached(Ok(Some(path))) => letter.attach(path),
            Change::Paste => {
                return clipboard::read_data::<Clip>()
                    .map(|clip| action::app(Message::Letter(Change::Pasted(clip))));
            }
            Change::Pasted(Some(Clip::Files(paths))) => {
                for path in paths {
                    letter.attach(path);
                }
            }
            Change::Pasted(Some(Clip::Picture(content))) => match backend::keep_picture(&content) {
                Ok(path) => letter.attach(path),
                Err(error) => letter.error = Some(error),
            },
            Change::Pasted(Some(Clip::Text(text))) => writing::paste(&mut letter.body, text),
            Change::Pasted(None) => {}
            Change::Attached(Ok(None)) => {}
            Change::Attached(Err(error)) => letter.error = Some(error),
            Change::RemoveFile(index) => {
                letter.files.remove(index);
            }
            Change::RemoveKept(id) => {
                letter.kept.retain(|file| file.id != id);
                if let Some(draft) = &mut letter.draft {
                    draft.removed.push(id);
                }
            }
            Change::DropQuote => {
                // The reply still belongs to its conversation.
                if let (Some(Source::Reply(_)), Some(message)) = (&letter.source, &self.selected) {
                    letter.in_reply_to = message.rfc_message_id.clone();
                    letter.references =
                        format!("{} {}", message.references, message.rfc_message_id);
                }
                letter.source = None;
                letter.quote.clear();
            }
            Change::ToggleAi => {
                letter.show_ai = !letter.show_ai;
                if letter.show_ai {
                    return text_input::focus(view::compose_intent_id());
                }
            }
            Change::Intent(intent) => letter.intent = intent,
            Change::Tone(tone) => letter.tone = tone,
            Change::Write => {
                if letter.intent.trim().is_empty() || letter.writing.is_some() {
                    return Task::none();
                }
                self.ai_run += 1;
                let run = self.ai_run;
                letter.writing = Some(run);
                letter.error = None;
                let progress = backend::write(
                    letter.intent.trim(),
                    letter.tone,
                    &letter.subject,
                    &letter.body.text(),
                );
                return Task::run(progress, move |part| {
                    action::app(Message::Letter(Change::Written(run, part)))
                });
            }
            Change::Written(run, _) if letter.writing != Some(run) => {}
            Change::Written(_, AiProgress::Text(text)) => {
                let text = format!("{}{}", text.trim(), signed(&letter.signature));
                letter.body = Content::with_text(&text);
            }
            Change::Written(_, AiProgress::Done) => {
                letter.writing = None;
                letter.intent.clear();
            }
            Change::Written(_, AiProgress::Failed(error)) => {
                letter.writing = None;
                letter.error = Some(error);
            }
            Change::Save => return self.close_letter(false),
            Change::Saved(close_window, Ok(_)) => {
                self.compose = None;
                if let Some(id) = self.core.main_window_id().filter(|_| close_window) {
                    return window::close(id);
                }
                self.tell(fl!("draft-saved"));
                if self.active_folder == "Drafts" {
                    self.close_reader();
                }
                return self.reload_folders();
            }
            Change::Saved(_, Err(error)) | Change::Sent(_, Err(error)) => letter.failed(error),
            Change::Sign => letter.sign = !letter.sign,
            Change::Encrypt => letter.encrypt = !letter.encrypt,
            Change::Discard => {
                let draft = letter.draft.take();
                self.compose = None;
                if let Some(draft) = draft {
                    self.close_reader();
                    return Task::perform(backend::delete(draft.account, draft.id), |result| {
                        action::app(Message::Changed(result))
                    });
                }
            }
            Change::Send => return self.send_letter(None),
            Change::Sent(later, Ok(queued)) => {
                let regrets = later.is_some() || self.prefs.regret > 0;
                self.tell(match later {
                    Some(time) => fl!("scheduled", time = time),
                    None => fl!("sent"),
                });
                let mut letter = self.compose.take();
                if letter.as_ref().is_some_and(|letter| letter.draft.is_some()) {
                    // Its files are only in the draft that the Outbox gives back.
                    letter = None;
                    self.close_reader();
                }
                if let Some(letter) = &mut letter {
                    letter.busy = false;
                }
                if regrets {
                    self.undo = Some(Undo::Letter(queued, letter.map(Box::new)));
                }
                return self.reload_folders();
            }
        }
        Task::none()
    }
}

fn quote(sender: &str, snippet: &str) -> String {
    format!("{}: {snippet}", parse_sender(sender).0)
}
