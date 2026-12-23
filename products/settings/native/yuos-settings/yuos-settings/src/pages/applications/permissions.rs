// SPDX-License-Identifier: GPL-3.0-only
use super::installed_apps::app_name;
use crate::widget::text;
use cosmic::widget::{column, dropdown, settings};
use cosmic::{Element, Task};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub enum Message {
    Refresh,
    Select(usize),
    Change(String, bool),
    Cancel,
    Loaded(u64, String, Result<Value, String>),
}

#[derive(Default)]
pub struct State {
    apps: Vec<String>,
    names: Vec<String>,
    selected: Option<usize>,
    details: Option<Details>,
    busy: bool,
    epoch: u64,
    handle: Option<cosmic::iced::task::Handle>,
    error: Option<String>,
    notice: Option<String>,
    quarantined: Vec<Value>,
}

#[derive(Debug, Deserialize)]
struct Catalog {
    apps: Vec<App>,
    quarantined: Vec<Value>,
    truncated: bool,
}

#[derive(Debug, Deserialize)]
struct App {
    app_id: String,
}

#[derive(Debug, Deserialize)]
struct Details {
    app_id: String,
    revision: String,
    permissions: Vec<Permission>,
}

#[derive(Debug, Deserialize)]
struct Permission {
    permission_id: String,
    label: String,
    description: String,
    target: String,
    enabled: Option<bool>,
}

impl State {
    pub fn cancel(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.busy = false;
    }

    fn start(&mut self, action: &str, request: Value) -> Task<Message> {
        self.cancel();
        self.busy = true;
        self.error = None;
        let epoch = self.epoch;
        let action = action.to_string();
        let (task, handle) = Task::future(async move {
            let result = crate::permissions::call(request).await;
            Message::Loaded(epoch, action, result)
        })
        .abortable();
        self.handle = Some(handle);
        task
    }

    fn reload_selected(&mut self) -> Task<Message> {
        self.details = None;
        match self
            .selected
            .and_then(|index| self.apps.get(index))
            .cloned()
        {
            Some(app) => self.start("show_choices", json!({"action":"show_choices", "app_id":app})),
            None => Task::none(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Cancel => {
                self.cancel();
                self.notice = Some(crate::fl!("app-permissions-cancelled"));
            }
            Message::Refresh => return self.start("list", json!({"action":"list"})),
            Message::Select(index) if index < self.apps.len() => {
                self.selected = Some(index);
                self.details = None;
                return self.reload_selected();
            }
            Message::Change(key, enable) if !self.busy => {
                if let Some(details) = &self.details {
                    if !details
                        .permissions
                        .iter()
                        .any(|permission| permission.permission_id == key)
                    {
                        self.error = Some(crate::fl!("app-permissions-unsupported"));
                        return Task::none();
                    }
                    let action = if enable { "allow" } else { "deny" };
                    let request = crate::permissions::choice(
                        enable, &details.app_id, &key, &details.revision,
                    );
                    return self.start(action, request);
                }
            }
            Message::Loaded(epoch, action, result) if epoch == self.epoch => {
                self.busy = false;
                self.handle = None;
                match result {
                    Err(error) => self.error = Some(error),
                    Ok(value) if action == "list" => match serde_json::from_value::<Catalog>(value)
                    {
                        Ok(catalog) => {
                            let selected = self
                                .selected
                                .and_then(|index| self.apps.get(index))
                                .cloned();
                            self.apps = catalog.apps.into_iter().map(|app| app.app_id).collect();
                            self.names = self.apps.iter().map(|id| app_name(id)).collect();
                            self.quarantined = catalog.quarantined;
                            self.selected = selected
                                .and_then(|app| self.apps.iter().position(|id| *id == app))
                                .or_else(|| (!self.apps.is_empty()).then_some(0));
                            self.details = None;
                            self.notice = catalog
                                .truncated
                                .then(|| crate::fl!("app-permissions-truncated"));
                            return self.reload_selected();
                        }
                        Err(error) => {
                            self.error = Some(crate::fl!("app-permissions-invalid-catalog", error = error.to_string()))
                        }
                    },
                    Ok(value) if action == "show_choices" => {
                        match serde_json::from_value::<Details>(value) {
                            Ok(details)
                                if self.selected.and_then(|index| self.apps.get(index))
                                    == Some(&details.app_id) =>
                            {
                                self.details = Some(details);
                            }
                            Ok(_) => {
                                self.details = None;
                                self.error = Some(crate::fl!("app-permissions-other-app"));
                            }
                            Err(error) => {
                                self.details = None;
                                self.error = Some(crate::fl!("app-permissions-invalid-state", error = error.to_string()))
                            }
                        }
                    }
                    Ok(_) if action == "allow" || action == "deny" => {
                        self.notice = Some(crate::fl!("app-permissions-refresh-after-change"));
                        return self.reload_selected();
                    }
                    Ok(_) => {
                        self.error = Some(crate::fl!("app-permissions-unexpected"));
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let caption = |content: String| text::caption(content).class(crate::theme::secondary_text());
        let card = (!self.apps.is_empty()).then(|| {
            let mut card = crate::widget::yuos_list_column().add(settings::item(
                crate::fl!("app-permissions-app"),
                dropdown(&self.names, self.selected, Message::Select),
            ));
            for permission in self.details.iter().flat_map(|details| &details.permissions) {
                let id = &permission.permission_id;
                let detail = if permission.target.is_empty() {
                    permission.description.clone()
                } else {
                    format!("{} · {}", permission.description, permission.target)
                };
                card = card.add(
                    settings::item::builder(&permission.label)
                        .description(detail)
                        .control(crate::widget::segmented_control([
                            (
                                crate::fl!("app-permissions-request"),
                                permission.enabled == Some(true),
                                Message::Change(id.clone(), true),
                            ),
                            (
                                crate::fl!("app-permissions-revoke"),
                                permission.enabled == Some(false),
                                Message::Change(id.clone(), false),
                            ),
                        ])),
                );
            }
            if self.details.as_ref().is_some_and(|details| details.permissions.is_empty()) {
                card = card.add(caption(crate::fl!("app-permissions-no-choices")));
            }
            card
        });
        let mut content = column::with_capacity(8)
            .spacing(8)
            .push_maybe(card)
            .push(caption(crate::fl!("app-permissions-description")))
            .push_maybe(
                (self.apps.is_empty() && !self.busy)
                    .then(|| caption(crate::fl!("app-permissions-empty"))),
            )
            .push_maybe(self.busy.then(|| caption(crate::fl!("app-permissions-loading"))))
            .push_maybe(
                self.error
                    .as_ref()
                    .map(|error| text::caption(error).class(crate::theme::danger_text())),
            )
            .push_maybe(self.notice.as_ref().map(|notice| caption(notice.clone())));
        for entry in &self.quarantined {
            content = content.push(caption(format!(
                "{}: {entry}",
                crate::fl!("app-permissions-quarantined")
            )));
        }
        let action = if self.busy {
            crate::widget::standard_button(crate::fl!("app-permissions-cancel")).on_press(Message::Cancel)
        } else {
            crate::widget::standard_button(crate::fl!("app-permissions-refresh")).on_press(Message::Refresh)
        };
        content
            .push(crate::widget::button_bar([Element::from(action)]))
            .into()
    }
}

#[cfg(test)]
mod tests {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/test/unit/applications_permissions.rs"
    ));
}
