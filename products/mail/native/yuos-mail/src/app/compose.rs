// SPDX-License-Identifier: GPL-3.0-only

//! The composer's state and what the owner does in it.

use super::{MailApp, Message, parse_sender, view};
use crate::backend::{self, AiProgress, AttachmentSummary, Contact, Draft, Letter, Source};
use crate::fl;
use crate::writing::{self, MailTo};
use cosmic::action;
use cosmic::app::Task;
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
    Sender(String),
    Body(text_editor::Action),
    Format(Style),
    Attach,
    Attached(Result<Option<String>, String>),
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
    Send,
    Sent(Result<Option<String>, String>),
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
        }
    }

    fn failed(&mut self, error: String) {
        self.busy = false;
        self.error = Some(error);
    }
}

impl MailApp {
    fn open_letter(&mut self, mut letter: ComposeState, text: &str) -> Task<Message> {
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
        Task::batch([text_input::focus(focus), contacts])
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
        let own = self
            .account(&message.summary.account)
            .map(|account| account.email.to_lowercase())
            .unwrap_or_default();
        // Answering one's own message goes to the people it was sent to.
        let mine = parse_sender(&message.summary.sender).1.to_lowercase() == own;
        let (to, others) = if mine {
            (message.summary.recipients.join(", "), message.cc.clone())
        } else {
            let others = message
                .summary
                .recipients
                .iter()
                .chain(&message.cc)
                .cloned();
            (message.summary.sender.clone(), others.collect())
        };
        let mut cc = Vec::<String>::new();
        for person in others.into_iter().filter(|_| all) {
            let address = parse_sender(&person).1.to_lowercase();
            let known = |listed: &str| listed.to_lowercase().contains(&address);
            if address != own && !known(&to) && !cc.iter().any(|listed| known(listed)) {
                cc.push(person);
            }
        }
        let letter = ComposeState {
            account: message.summary.account.clone(),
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
        let letter = ComposeState {
            account: message.summary.account.clone(),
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
            Change::Sender(account) => {
                self.menu = None;
                let signature = self
                    .accounts
                    .iter()
                    .find(|item| item.id == account)
                    .map(|item| item.signature.clone())
                    .unwrap_or_default();
                letter.account = account;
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
            Change::Attached(Ok(Some(path))) => {
                let size = std::fs::metadata(&path).map_or(0, |file| file.len());
                let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                if !letter.files.iter().any(|file| file.path == path) {
                    letter.files.push(Attached { path, name, size });
                }
            }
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
            Change::Saved(_, Err(error)) | Change::Sent(Err(error)) => letter.failed(error),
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
            Change::Send => {
                if [&letter.to, &letter.cc, &letter.bcc]
                    .iter()
                    .all(|field| field.trim().is_empty())
                {
                    letter.error = Some(fl!("error-recipient"));
                    return Task::none();
                }
                letter.busy = true;
                letter.error = None;
                return Task::perform(backend::send(letter.letter()), |result| {
                    action::app(Message::Letter(Change::Sent(result)))
                });
            }
            Change::Sent(Ok(problem)) => {
                let replaced = letter.draft.is_some();
                self.compose = None;
                self.tell(problem.unwrap_or_else(|| fl!("sent")));
                if replaced {
                    self.close_reader();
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
