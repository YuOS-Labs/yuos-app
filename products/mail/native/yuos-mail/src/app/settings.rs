// SPDX-License-Identifier: GPL-3.0-only

//! Settings of an account: identity, rules for arriving mail, and PGP keys.

use super::view::{
    avatar, bare_field, folder_icon, folder_label, label, menu, menu_item, one_line, scroll_within,
    segments, strong,
};
use super::{MailApp, Menu, Message};
use crate::backend::{self, Account, Folder, Key, Rule};
use crate::{fl, glass, icons};
use cosmic::app::Task;
use cosmic::iced::alignment::Horizontal;
use cosmic::iced::widget::{Column, Row, column, container, row, text_editor};
use cosmic::iced::{Alignment, Length};
use cosmic::widget::button;
use cosmic::widget::popover::{Position, popover};
use cosmic::{Element, action, theme};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Rules,
    Keys,
}

#[derive(Debug, Default)]
pub struct AccountForm {
    account: Account,
    tab: Tab,
    name: String,
    signature: text_editor::Content,
    aliases: Vec<String>,
    alias: String,
    password: String,
    /// The owner pressed Remove once.
    removing: bool,
    busy: bool,
    error: Option<String>,
    folders: Vec<Folder>,
    rules: Vec<Rule>,
    rule: Rule,
    keys: Vec<Key>,
    /// A private key's file, waiting for its password.
    key_file: Option<(String, String)>,
    /// Fingerprint of the key whose removal the owner asked for once.
    dropping: String,
}

#[derive(Clone, Debug)]
pub enum Change {
    Open(String),
    Show(Tab),
    Name(String),
    Signature(text_editor::Action),
    Alias(String),
    AddAlias,
    DropAlias(usize),
    Password(String),
    Save,
    Saved(Result<(), String>),
    Remove,

    Folders(Result<Vec<Folder>, String>),
    Rules(Result<Vec<Rule>, String>),
    Sender(String),
    Recipient(String),
    Subject(String),
    Folder(String),
    MarkRead,
    Star,
    AddRule,
    RuleAdded(Result<Vec<Rule>, String>),
    DropRule(u64),

    Keys(Result<Vec<Key>, String>),
    CreateKey,
    PickKey,
    KeyPicked(Result<Option<String>, String>),
    KeyPassword(String),
    ImportKey,
    ExportKey(Key),
    Exported(Result<(), String>),
    DropKey(String),
}

fn settings(change: Change) -> Message {
    Message::Settings(change)
}

fn ask<T: Send + 'static>(
    work: impl Future<Output = Result<T, String>> + Send + 'static,
    done: fn(Result<T, String>) -> Change,
) -> Task<Message> {
    Task::perform(work, move |result| action::app(settings(done(result))))
}

impl AccountForm {
    fn wait(&mut self) {
        self.busy = true;
        self.error = None;
    }

    /// Take over what the engine stored, or say why it did not.
    fn settle<T>(&mut self, result: Result<T, String>) -> Option<T> {
        self.busy = false;
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }

    fn take_alias(&mut self) {
        let alias = self.alias.trim();
        if alias.contains('@') {
            self.aliases.push(alias.to_string());
            self.alias.clear();
        }
    }
}

impl MailApp {
    pub(super) fn change_settings(&mut self, change: Change) -> Task<Message> {
        if let Change::Open(id) = change {
            self.menu = None;
            let Some(account) = self.account(&id).cloned() else {
                return Task::none();
            };
            self.account_form = Some(AccountForm {
                name: account.name.clone(),
                signature: text_editor::Content::with_text(&account.signature),
                aliases: account.aliases.clone(),
                account,
                ..AccountForm::default()
            });
            return Task::batch([
                ask(backend::folders(id.clone()), Change::Folders),
                ask(backend::rules(id), Change::Rules),
                ask(backend::keys(), Change::Keys),
            ]);
        }
        let only_account = self.accounts.len() == 1;
        let Some(form) = &mut self.account_form else {
            return Task::none();
        };
        let id = form.account.id.clone();
        match change {
            Change::Open(_) => {}
            Change::Show(tab) => {
                form.tab = tab;
                form.error = None;
            }
            Change::Name(name) => form.name = name,
            Change::Signature(action) => form.signature.perform(action),
            Change::Alias(alias) => form.alias = alias,
            Change::AddAlias => form.take_alias(),
            Change::DropAlias(index) => {
                form.aliases.remove(index);
            }
            Change::Password(password) => form.password = password,
            Change::Save => {
                form.take_alias();
                form.wait();
                return ask(
                    backend::update_account(
                        id,
                        form.name.trim().to_string(),
                        form.signature.text().trim().to_string(),
                        form.aliases.clone(),
                        form.password.clone(),
                    ),
                    Change::Saved,
                );
            }
            Change::Remove if !form.removing => form.removing = true,
            Change::Remove => {
                form.wait();
                if only_account {
                    backend::keep_in_sync(false);
                }
                return ask(backend::remove_account(id), Change::Saved);
            }
            Change::Saved(result) => {
                if form.settle(result).is_some() {
                    self.account_form = None;
                    return self.reload_accounts(None);
                }
            }

            Change::Folders(result) => form.folders = form.settle(result).unwrap_or_default(),
            Change::Rules(result) => {
                if let Some(rules) = form.settle(result) {
                    form.rules = rules;
                }
            }
            Change::Sender(text) => form.rule.sender = text,
            Change::Recipient(text) => form.rule.recipient = text,
            Change::Subject(text) => form.rule.subject = text,
            Change::Folder(folder) => {
                form.rule.folder = folder;
                self.menu = None;
            }
            Change::MarkRead => form.rule.mark_read = !form.rule.mark_read,
            Change::Star => form.rule.star = !form.rule.star,
            Change::AddRule => {
                form.wait();
                return ask(backend::add_rule(id, form.rule.clone()), Change::RuleAdded);
            }
            Change::RuleAdded(result) => {
                if let Some(rules) = form.settle(result) {
                    form.rules = rules;
                    form.rule = Rule::default();
                    return self.reload_folders();
                }
            }
            Change::DropRule(rule) => {
                form.wait();
                return ask(backend::remove_rule(id, rule), Change::Rules);
            }

            Change::Keys(result) => {
                if let Some(keys) = form.settle(result) {
                    form.keys = keys;
                    form.key_file = None;
                    form.dropping.clear();
                }
            }
            Change::CreateKey => {
                form.wait();
                return ask(backend::create_key(id), Change::Keys);
            }
            Change::PickKey => return ask(backend::pick_file(), Change::KeyPicked),
            Change::KeyPicked(result) => {
                let Some(Some(path)) = form.settle(result) else {
                    return Task::none();
                };
                let private = std::fs::read(&path).is_ok_and(|content| {
                    content.windows(17).any(|part| part == b"PRIVATE KEY BLOCK")
                });
                form.key_file = Some((path, String::new()));
                if !private {
                    return self.change_settings(Change::ImportKey);
                }
            }
            Change::KeyPassword(text) => {
                if let Some((_, password)) = &mut form.key_file {
                    *password = text;
                }
            }
            Change::ImportKey => {
                if let Some((path, password)) = form.key_file.clone() {
                    form.wait();
                    return ask(backend::import_key(path, password), Change::Keys);
                }
            }
            Change::ExportKey(key) => return ask(backend::export_key(key), Change::Exported),
            Change::Exported(result) => {
                form.settle(result);
            }
            Change::DropKey(fingerprint) if form.dropping != fingerprint => {
                form.dropping = fingerprint;
            }
            Change::DropKey(fingerprint) => {
                form.wait();
                return ask(backend::remove_key(fingerprint), Change::Keys);
            }
        }
        Task::none()
    }

    pub(super) fn account_settings<'a>(&'a self, form: &'a AccountForm) -> Element<'a, Message> {
        let page = match form.tab {
            Tab::General => general(form),
            Tab::Rules => self.rules(form),
            Tab::Keys => keys(form),
        };
        let tab = |tab: Tab| settings(Change::Show(tab));
        let mut content = column![
            container(avatar(&form.account.name, &form.account.email, 56.0)).center_x(Length::Fill),
            centered(form.account.email.clone(), 14.0),
            container(segments(
                vec![
                    (fl!("tab-general"), tab(Tab::General)),
                    (fl!("tab-rules"), tab(Tab::Rules)),
                    (fl!("tab-keys"), tab(Tab::Keys)),
                ],
                form.tab as usize,
            ))
            .center_x(Length::Fill),
            // The same height on every tab, so the tabs stay under the pointer.
            container(scroll_within(page, 400.0)).height(Length::Fixed(400.0)),
        ]
        .spacing(14);
        if let Some(error) = &form.error {
            content = content.push(centered(error.clone(), 13.0).class(glass::danger()));
        }
        self.dialog(content.into())
    }

    fn rules<'a>(&'a self, form: &'a AccountForm) -> Column<'a, Message, cosmic::Theme> {
        let mut page = Column::new().spacing(14);
        if !form.rules.is_empty() {
            page = page.push(group(form.rules.iter().map(|rule| {
                line(
                    rule_text(rule, &form.folders),
                    settings(Change::DropRule(rule.id)),
                )
            })));
        }
        let text = |hint: String, value: &'a str, change: fn(String) -> Change| {
            bare_field(hint, value)
                .on_input(move |text| settings(change(text)))
                .into()
        };
        let toggle = |name: String, on: bool, change: Change| {
            button::custom(
                row![
                    icons::line(if on { icons::CHECK } else { icons::PLUS }, 14),
                    label(name, 13.0)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 14])
            .class(if on {
                glass::primary(999.0)
            } else {
                glass::soft()
            })
            .on_press(settings(change))
        };
        let rule = &form.rule;
        let ready = !form.busy
            && [&rule.sender, &rule.recipient, &rule.subject]
                .iter()
                .any(|text| !text.trim().is_empty())
            && (!rule.folder.is_empty() || rule.mark_read || rule.star);
        page.push(group([
            text(fl!("rule-sender"), &rule.sender, Change::Sender),
            text(fl!("rule-subject"), &rule.subject, Change::Subject),
            text(fl!("rule-recipient"), &rule.recipient, Change::Recipient),
        ]))
        .push(
            Row::with_children([
                self.rule_folder(form),
                toggle(fl!("mark-read"), rule.mark_read, Change::MarkRead).into(),
                toggle(fl!("star"), rule.star, Change::Star).into(),
            ])
            .spacing(8)
            .wrap(),
        )
        .push(wide(
            fl!("add-rule"),
            ready.then_some(settings(Change::AddRule)),
        ))
    }

    fn rule_folder<'a>(&'a self, form: &'a AccountForm) -> Element<'a, Message> {
        let open = self.menu == Some(Menu::RuleFolder);
        let chosen = form
            .folders
            .iter()
            .find(|folder| folder.id == form.rule.folder);
        let anchor = popover(
            button::custom(
                row![
                    icons::line(chosen.map_or(icons::FOLDER, folder_icon), 14),
                    label(chosen.map_or_else(|| fl!("move-to"), folder_label), 13.0),
                    icons::line(icons::CHEVRON_DOWN, 13),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 14])
            .class(if chosen.is_some() {
                glass::primary(999.0)
            } else {
                glass::soft()
            })
            .on_press(Message::ToggleMenu(Menu::RuleFolder)),
        )
        .position(Position::Bottom)
        .on_close(Message::CloseMenus);
        if !open {
            return anchor.into();
        }
        let fixed = ["INBOX", "Drafts", "Sent", "Outbox", "Snoozed"];
        let items = form
            .folders
            .iter()
            .filter(|folder| !fixed.contains(&folder.id.as_str()))
            .fold(Column::new(), |items, folder| {
                items.push(menu_item(
                    Some(folder_icon(folder)),
                    folder_label(folder),
                    settings(Change::Folder(folder.id.clone())),
                ))
            });
        anchor.popup(menu(items, 168.0)).into()
    }
}

fn centered<'a>(content: String, size: f32) -> cosmic::iced::widget::Text<'a, cosmic::Theme> {
    label(content, size)
        .align_x(Horizontal::Center)
        .width(Length::Fill)
}

/// Lines that belong together, with a hairline between them.
fn group<'a>(lines: impl IntoIterator<Item = Element<'a, Message>>) -> Element<'a, Message> {
    let mut list = Column::new();
    for (index, line) in lines.into_iter().enumerate() {
        if index > 0 {
            list = list.push(container(glass::hairline()).padding([0, 0, 0, 16]));
        }
        list = list.push(line);
    }
    container(list)
        .class(theme::Container::custom(glass::group))
        .into()
}

/// One entry of a list with a way to take it off.
fn line<'a>(text: String, remove: Message) -> Element<'a, Message> {
    row![
        one_line(label(text, 13.5)).width(Length::Fill),
        button::custom(icons::line(icons::CLOSE, 14))
            .padding(6)
            .class(glass::ghost(false))
            .on_press(remove),
    ]
    .padding([7, 8, 7, 16])
    .align_y(Alignment::Center)
    .into()
}

fn wide<'a>(name: String, message: Option<Message>) -> Element<'a, Message> {
    button::custom(centered(name, 14.0))
        .width(Length::Fill)
        .padding([11, 14])
        .class(glass::primary(12.0))
        .on_press_maybe(message)
        .into()
}

fn general(form: &AccountForm) -> Column<'_, Message, cosmic::Theme> {
    let mut identity: Vec<Element<'_, Message>> = vec![
        bare_field(fl!("display-name"), &form.name)
            .on_input(|text| settings(Change::Name(text)))
            .into(),
        text_editor(&form.signature)
            .placeholder(fl!("signature"))
            .on_action(|action| settings(Change::Signature(action)))
            .size(14.0)
            .line_height(cosmic::iced::core::text::LineHeight::Relative(1.5))
            .padding([13, 16])
            .height(Length::Fixed(92.0))
            .class(theme::iced::TextEditor::Custom(Box::new(
                glass::bare_editor,
            )))
            .into(),
    ];
    if form.account.backend == "imap" {
        identity.push(
            bare_field(fl!("new-password"), &form.password)
                .on_input(|text| settings(Change::Password(text)))
                .password()
                .into(),
        );
    }
    let aliases = form
        .aliases
        .iter()
        .enumerate()
        .map(|(index, alias)| line(alias.clone(), settings(Change::DropAlias(index))))
        .chain([bare_field(fl!("add-alias"), &form.alias)
            .on_input(|text| settings(Change::Alias(text)))
            .on_submit(|_| settings(Change::AddAlias))
            .into()]);
    column![
        group(identity),
        group(aliases),
        wide(fl!("save"), (!form.busy).then_some(settings(Change::Save))),
        button::custom(
            centered(
                if form.removing {
                    fl!("remove-account-confirm")
                } else {
                    fl!("remove-account")
                },
                13.0
            )
            .class(glass::danger())
        )
        .width(Length::Fill)
        .padding([7, 14])
        .class(glass::ghost(false))
        .on_press_maybe((!form.busy).then_some(settings(Change::Remove))),
    ]
    .spacing(14)
}

/// `news@example.com · Sale → Archive`
fn rule_text(rule: &Rule, folders: &[Folder]) -> String {
    let texts = [&rule.sender, &rule.recipient, &rule.subject];
    let when: Vec<_> = texts
        .into_iter()
        .filter(|text| !text.is_empty())
        .cloned()
        .collect();
    let folder = folders.iter().find(|folder| folder.id == rule.folder);
    let mut then: Vec<_> = folder.map(folder_label).into_iter().collect();
    if rule.mark_read {
        then.push(fl!("mark-read"));
    }
    if rule.star {
        then.push(fl!("star"));
    }
    format!("{} → {}", when.join(" · "), then.join(" · "))
}

fn keys(form: &AccountForm) -> Column<'_, Message, cosmic::Theme> {
    let mut page = Column::new().spacing(14);
    if !form.keys.is_empty() {
        page = page.push(group(form.keys.iter().map(|key| {
            let name = key
                .addresses
                .first()
                .cloned()
                .unwrap_or_else(|| key.user.clone());
            let sure = form.dropping == key.fingerprint;
            let mut entry = row![
                icons::line(if key.own { icons::KEY } else { icons::LOCK }, 15)
                    .class(glass::muted_icon()),
                column![
                    one_line(if key.own {
                        strong(name, 13.5)
                    } else {
                        label(name, 13.5)
                    }),
                    one_line(
                        label(
                            key.fingerprint
                                .get(key.fingerprint.len().saturating_sub(16)..)
                                .unwrap_or_default()
                                .to_string(),
                            11.5
                        )
                        .class(glass::muted())
                    ),
                ]
                .width(Length::Fill),
            ]
            .spacing(12)
            .padding([7, 8, 7, 16])
            .align_y(Alignment::Center);
            if key.own && !sure {
                entry = entry.push(
                    button::custom(icons::line(icons::DOWNLOAD, 14))
                        .padding(6)
                        .class(glass::ghost(false))
                        .on_press(settings(Change::ExportKey(key.clone()))),
                );
            }
            let drop = settings(Change::DropKey(key.fingerprint.clone()));
            entry
                .push(if sure {
                    button::custom(label(fl!("delete-key"), 12.5).class(glass::danger()))
                        .padding([5, 8])
                        .class(glass::ghost(false))
                        .on_press(drop)
                } else {
                    button::custom(icons::line(icons::CLOSE, 14))
                        .padding(6)
                        .class(glass::ghost(false))
                        .on_press(drop)
                })
                .into()
        })));
    }
    if let Some((path, password)) = &form.key_file {
        let name = path.rsplit('/').next().unwrap_or(path);
        return page
            .push(group([bare_field(
                fl!("key-password", name = name),
                password,
            )
            .on_input(|text| settings(Change::KeyPassword(text)))
            .on_submit(|_| settings(Change::ImportKey))
            .password()
            .into()]))
            .push(wide(
                fl!("import-key"),
                (!form.busy).then_some(settings(Change::ImportKey)),
            ));
    }
    let address = form.account.email.to_lowercase();
    if !form
        .keys
        .iter()
        .any(|key| key.own && key.addresses.contains(&address))
    {
        page = page.push(wide(
            if form.busy {
                fl!("creating-key")
            } else {
                fl!("create-key")
            },
            (!form.busy).then_some(settings(Change::CreateKey)),
        ));
    }
    page.push(
        button::custom(centered(fl!("import-key"), 13.0))
            .width(Length::Fill)
            .padding([7, 14])
            .class(glass::ghost(false))
            .on_press_maybe((!form.busy).then_some(settings(Change::PickKey))),
    )
}
