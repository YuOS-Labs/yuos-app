// SPDX-License-Identifier: GPL-3.0-only
//
// Shared state, messages, view helpers and `yu agent setup` shell-out
// plumbing for the Agent settings page. Each modality (LLM / TTS / STT /
// image gen / embeddings) gets its own thin `Page` wrapper around `State`;
// all the actual logic lives here so the per-modality files stay tiny.
//
// The page never touches `~/.config/yuos/config.json` directly. Reads and writes
// are funnelled through the kernel's non-interactive subcommands:
//
//   * `yu agent setup --providers <modality>` -> provider/model catalogue
//   * `yu agent setup <modality> --status`    -> currently-configured row
//   * `yu agent setup <modality> apply ...`   -> persist a new selection
//   * `yu agent setup <modality> test`        -> upstream / resolvability probe
//   * `yu agent setup <modality> --reset`     -> clear the row
//
// This keeps the atomic-write + credential-store logic in one place
// (`core/src/agent/setup.rs`) and the UI as a thin client. The kernel
// emits structured JSON on both happy and error paths so we can render
// the same error envelope ("error" / "details" / "fix") the wizard prints.

use std::process::Stdio;

use cosmic::iced::{Alignment, Length};
use crate::widget::text;
use cosmic::widget::{self, column, container, dropdown, row, space::horizontal};
use cosmic::{Apply, Element, Task};
use yuos_settings_page::Section;
use serde::Deserialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::pages;
use super::chatgpt::{self, Account};

// ---------------------------------------------------------------------------
// Modality
// ---------------------------------------------------------------------------

/// Mirrors `core::agent::setup::Modality`. Kept independent so the UI doesn't
/// have to pull in the kernel crate (which is `target = x86_64-unknown-linux-musl`
/// and not in yuos-settings' graph).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub enum Modality {
    Llm,
    Decision,
    Tts,
    Stt,
    Imagegen,
    Embed,
}

impl Modality {
    pub const ALL: [Modality; 6] = [
        Modality::Llm,
        Modality::Decision,
        Modality::Tts,
        Modality::Stt,
        Modality::Imagegen,
        Modality::Embed,
    ];

    pub const fn as_arg(self) -> &'static str {
        match self {
            Modality::Llm => "text",
            Modality::Decision => "decision",
            Modality::Tts => "tts",
            Modality::Stt => "stt",
            Modality::Imagegen => "imagegen",
            Modality::Embed => "embed",
        }
    }

    pub const fn page_id(self) -> &'static str {
        match self {
            Modality::Llm => "agent-llm",
            Modality::Decision => "agent-decision",
            Modality::Tts => "agent-tts",
            Modality::Stt => "agent-stt",
            Modality::Imagegen => "agent-imagegen",
            Modality::Embed => "agent-embed",
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Modality::Llm => "user-available-symbolic",
            Modality::Decision => "view-list-symbolic",
            Modality::Tts => "audio-speakers-symbolic",
            Modality::Stt => "audio-input-microphone-symbolic",
            Modality::Imagegen => "image-x-generic-symbolic",
            Modality::Embed => "view-list-symbolic",
        }
    }

    pub fn title(self) -> String {
        match self {
            Modality::Llm => crate::fl!("agent-llm"),
            Modality::Decision => crate::fl!("agent-decision"),
            Modality::Tts => crate::fl!("agent-tts"),
            Modality::Stt => crate::fl!("agent-stt"),
            Modality::Imagegen => crate::fl!("agent-imagegen"),
            Modality::Embed => crate::fl!("agent-embed"),
        }
    }

}

// ---------------------------------------------------------------------------
// JSON envelopes shared with `core/src/agent/setup.rs`
// ---------------------------------------------------------------------------

/// `--providers <modality>` payload.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ProvidersDoc {
    #[serde(default)]
    pub modality: String,
    #[serde(default)]
    pub default_provider: Option<String>,
    #[serde(default)]
    pub providers: Vec<ProviderEntry>,
}

fn default_available() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProviderEntry {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub needs_credential: bool,
    #[serde(default)]
    pub chatgpt_plan: bool,
    #[serde(default)]
    pub default_env: String,
    #[serde(default)]
    pub default_model: String,
    #[serde(default)]
    pub models: Vec<ModelEntry>,
    /// Declarative list of additional inputs the UI should render for
    /// this provider (e.g. Azure endpoint URL + API version). Empty for
    /// providers that only need model + credential.
    #[serde(default)]
    pub extra_fields: Vec<ExtraField>,
    /// Non-default authentication kinds. Today only `Some("oauth_device")`
    /// (GitHub Copilot) is recognised — the credential pane renders a
    /// sign-in flow instead of an API-key textbox. Absent for providers
    /// that use a plain API key, which keeps the existing UI untouched.
    #[serde(default)]
    pub auth_kind: Option<String>,
    #[serde(default = "default_available")]
    pub available: bool,
    #[serde(default)]
    pub unavailable_reason: Option<String>,
}

impl ProviderEntry {
    /// Cheap convenience — keeps view-time match arms readable.
    pub fn is_oauth_device(&self) -> bool {
        self.auth_kind.as_deref() == Some("oauth_device")
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExtraField {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub secret: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModelEntry {
    pub name: String,
    // The LLM catalogue ships richer per-model metadata; we ignore the rest
    // here and only render the name in the dropdown.
}

/// `<modality> --status` payload.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub modality: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub api_key_credential: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub configured: bool,
    #[serde(default)]
    pub ready: bool,
    /// Raw `base_url` value as it lives on disk (may include
    /// `?api-version=…` for Azure).
    #[serde(default)]
    pub base_url: Option<String>,
    /// `base_url` minus its query string, for pre-populating the
    /// "endpoint" input separately from the "API version" input.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// `api-version` value parsed out of `base_url`'s query string.
    #[serde(default)]
    pub api_version: Option<String>,
}

impl Status {
    /// Saved value of a provider-declared extra input.
    fn extra_field(&self, key: &str) -> Option<&str> {
        match key {
            "base_url" => self.endpoint.as_deref().or(self.base_url.as_deref()),
            "api_version" => self.api_version.as_deref(),
            _ => None,
        }
    }
}

/// `<modality> apply ...` payload.
#[derive(Clone, Debug, Deserialize)]
pub struct ApplyResult {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub key_source: String,
    #[serde(default)]
    pub config_path: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
}

/// `<modality> test` payload.
#[derive(Clone, Debug, Deserialize)]
pub struct TestResult {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub attempted: bool,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub reason: Option<serde_json::Value>,
    #[serde(default)]
    pub hint: Option<String>,
    /// Live provider probe verdict (text modality), carrying `error_kind`.
    #[serde(default)]
    pub probe: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// Page state
// ---------------------------------------------------------------------------

/// How the user wants the API key to be stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyMode {
    /// Save the typed secret into the agent credential store.
    Stored,
    /// Don't store anything; have the kernel read from an env var at runtime.
    EnvVar,
    ChatGpt,
    /// Provider doesn't need a credential at all (e.g. edge TTS, local
    /// embeddings). Form is read-only.
    NotRequired,
}

impl KeyMode {
    pub const PICKER: [KeyMode; 3] = [KeyMode::ChatGpt, KeyMode::Stored, KeyMode::EnvVar];

    pub fn label(self) -> String {
        match self {
            KeyMode::ChatGpt => "ChatGPT".into(),
            KeyMode::Stored => crate::fl!("agent-key-mode-stored"),
            KeyMode::EnvVar => crate::fl!("agent-key-mode-env"),
            KeyMode::NotRequired => crate::fl!("agent-key-mode-none"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct State {
    pub modality: Modality,
    pub status: Option<Status>,
    pub providers: Option<ProvidersDoc>,
    /// Index into `providers.providers`. `None` until loaded.
    pub provider_idx: Option<usize>,
    /// Index into the selected provider's `models` list. `None` if the user
    /// hasn't picked one yet or the catalogue is empty (free-form model).
    pub model_idx: Option<usize>,
    pub custom_model_active: bool,
    pub custom_model: String,
    pub api_key_input: String,
    pub api_key_hidden: bool,
    pub env_var_input: String,
    pub key_mode: KeyMode,
    chatgpt: chatgpt::Probe,
    plan: chatgpt::Plan,
    /// Live values for the selected provider's `extra_fields`, keyed by
    /// `ExtraField.key` (e.g. "base_url" → Azure endpoint URL).
    /// Cleared when the user switches provider.
    pub extra_field_values: std::collections::HashMap<String, String>,
    /// Outstanding device-authorization flow (only set while the user is
    /// in the middle of signing in with a `oauth_device` provider).
    /// Cleared after success / failure / cancel.
    pub oauth_device: Option<DeviceCodeView>,
    /// True between `oauth-start` returning and the final terminal poll.
    /// Drives the spinner + disables the sign-in button.
    pub oauth_polling: bool,
    /// Surfaces oauth-specific errors (denied, expired, network) so they
    /// don't get conflated with the global `last_apply` error.
    pub oauth_error: Option<String>,
    /// True once OAuth device sign-in or token probe succeeds for the active OAuth provider.
    pub oauth_signed_in: bool,
    /// Live-fetched Copilot model names (populated after sign-in via the
    /// `models` subcommand). Takes precedence over the static
    /// `provider.models` list when non-empty. Cleared on provider
    /// switch and on sign-out.
    pub live_models: Vec<String>,
    pub busy: bool,
    pub last_apply: Option<Result<ApplyResult, String>>,
    /// `Err` holds the user-facing explanation of a failed test.
    pub last_test: Option<Result<(), String>>,
    pub load_error: Option<String>,
    pub local_models: super::models::State,
    /// Cached dropdown labels — owned here so the iced widgets can borrow
    /// them with a lifetime tied to `State`, not to a local in `view()`.
    /// Recomputed on provider/model changes via `refresh_labels`.
    provider_labels: Vec<String>,
    model_labels: Vec<String>,
    mode_labels: Vec<String>,
    plan_mode_labels: [String; 3],
    testing: bool,
}

/// Subset of the kernel's `oauth-start` payload the UI cares about.
/// Stored in `State.oauth_device` for the lifetime of one sign-in flow.
#[derive(Clone, Debug)]
pub struct DeviceCodeView {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    /// Seconds between polls. Bumped by the kernel when GitHub returns
    /// `slow_down`. Clamped to a sane floor below.
    pub interval: u64,
    /// The user copied `user_code` to the clipboard.
    pub copied: bool,
}

/// Terminal state of a single `oauth-poll` invocation.
#[derive(Clone, Debug)]
pub enum PollStatus {
    Pending,
    SlowDown { interval: u64 },
    Authorized { credential: String },
    Expired,
    Denied,
}

impl State {
    pub fn new(modality: Modality) -> Self {
        Self {
            modality,
            status: None,
            providers: None,
            provider_idx: None,
            model_idx: None,
            custom_model_active: false,
            custom_model: String::new(),
            api_key_input: String::new(),
            api_key_hidden: true,
            env_var_input: String::new(),
            key_mode: KeyMode::Stored,
            chatgpt: chatgpt::Probe::default(),
            plan: chatgpt::Plan::default(),
            extra_field_values: std::collections::HashMap::new(),
            oauth_device: None,
            oauth_polling: false,
            oauth_error: None,
            oauth_signed_in: false,
            live_models: Vec::new(),
            busy: false,
            last_apply: None,
            last_test: None,
            load_error: None,
            local_models: super::models::State::default(),
            provider_labels: Vec::new(),
            model_labels: Vec::new(),
            mode_labels: KeyMode::PICKER[1..].iter().map(|m| m.label()).collect(),
            plan_mode_labels: [
                KeyMode::ChatGpt.label(),
                crate::fl!("agent-auth-key"),
                crate::fl!("agent-key-mode-env"),
            ],
            testing: false,
        }
    }

    pub fn selected_provider(&self) -> Option<&ProviderEntry> {
        let providers = self.providers.as_ref()?;
        providers.providers.get(self.provider_idx?)
    }

    fn shows_chatgpt_account(&self) -> bool {
        self.modality == Modality::Llm
            && self
                .selected_provider()
                .is_some_and(|p| p.name == "openai" && p.available)
    }

    fn supports_plan(&self) -> bool {
        self.shows_chatgpt_account() && self.selected_provider().is_some_and(|p| p.chatgpt_plan)
    }

    // A browser grant can exist before the first Save. Only offer it
    // automatically on an untouched, unconfigured OpenAI form.
    fn can_discover_plan(&self) -> bool {
        self.supports_plan()
            && self.load_error.is_none()
            && self.key_mode == KeyMode::Stored
            && self.api_key_input.is_empty()
            && !self.custom_model_active
            && self.extra_field_values.is_empty()
            && self.status.as_ref().is_some_and(|s| {
                matches!(s.provider.as_str(), "" | "none")
                    && !s.configured
                    && s.api_key_env.is_none()
                    && s.api_key_credential.is_none()
            })
    }

    fn discover_account<F>(&mut self, wrap: F) -> Task<pages::Message>
    where
        F: Fn(Message) -> pages::Message + Send + Sync + Clone + 'static,
    {
        if self.can_discover_plan() && self.plan.pending.is_none() {
            let generation = self.plan.begin(chatgpt::Action::Refresh);
            self.chatgpt.reset();
            return Task::future(async move {
                let report = chatgpt::request(chatgpt::Action::Refresh).await;
                wrap(Message::PlanLoaded(generation, report))
            });
        }
        self.refresh_chatgpt(wrap)
    }

    fn plan_task<F>(&mut self, action: chatgpt::Action, wrap: F) -> Task<pages::Message>
    where
        F: Fn(Message) -> pages::Message + Send + Sync + 'static,
    {
        if !self.supports_plan() || self.key_mode != KeyMode::ChatGpt || self.plan.pending.is_some() {
            return Task::none();
        }
        let generation = self.plan.begin(action);
        Task::future(async move {
            wrap(Message::PlanLoaded(generation, chatgpt::request(action).await))
        })
    }

    fn refresh_chatgpt<F>(&mut self, wrap: F) -> Task<pages::Message>
    where
        F: Fn(Message) -> pages::Message + Send + Sync + 'static,
    {
        let generation = self.chatgpt.reset();
        Task::future(async move {
            wrap(Message::ChatgptLoaded(generation, chatgpt::read().await))
        })
    }

    pub fn is_local_provider_selected(&self) -> bool {
        self.selected_provider()
            .is_some_and(|p| matches!(p.name.as_str(), "local" | "qwen3-local"))
    }

    /// The kernel tests the saved configuration, so a form that differs
    /// from it would test something other than what the user sees.
    /// OAuth model picks save immediately, so only their provider counts.
    fn has_unsaved_changes(&self) -> bool {
        let (Some(status), Some(provider)) = (&self.status, self.selected_provider()) else {
            return false;
        };
        if self.key_mode == KeyMode::ChatGpt {
            return status.provider != "chatgpt" || self.plan.model() != Some(status.model.as_str());
        }
        if provider.name != status.provider {
            return true;
        }
        if provider.is_oauth_device() {
            return false;
        }
        let key_env = (self.key_mode == KeyMode::EnvVar).then_some(&self.env_var_input);
        self.selected_model_name() != status.model
            || !self.api_key_input.is_empty()
            || (provider.needs_credential && key_env != status.api_key_env.as_ref())
            || provider
                .extra_fields
                .iter()
                .any(|field| self.extra_field_changed(field))
    }

    /// Whether a provider-declared input differs from its saved value.
    fn extra_field_changed(&self, field: &ExtraField) -> bool {
        let saved = self
            .status
            .as_ref()
            .and_then(|status| status.extra_field(&field.key));
        self.extra_field_values
            .get(&field.key)
            .map_or("", String::as_str)
            != saved.unwrap_or_default()
    }

    /// Whether the selected provider was saved with a key. Saving again with
    /// a blank key field keeps it.
    fn has_saved_key(&self) -> bool {
        let (Some(status), Some(provider)) = (&self.status, self.selected_provider()) else {
            return false;
        };
        status.provider == provider.name
            && status
                .api_key_credential
                .as_deref()
                .is_some_and(|name| !name.is_empty())
    }

    /// Whether saving needs an API key that was neither typed nor saved
    /// before. Only Ollama can go without one.
    fn is_missing_key(&self) -> bool {
        self.selected_provider().is_some_and(|provider| {
            provider.needs_credential && !provider.is_oauth_device() && provider.name != "ollama"
        }) && self.key_mode == KeyMode::Stored
            && self.api_key_input.is_empty()
            && !self.has_saved_key()
    }

    /// The step that gets an unsaved form saved, so it can be tested.
    fn unsaved_message(&self) -> String {
        let needs_sign_in = self.selected_provider().is_some_and(|provider| {
            provider.is_oauth_device() && !self.is_signed_in_to_selected_provider()
        });
        if needs_sign_in {
            crate::fl!("agent-test-sign-in")
        } else if self.is_missing_key() {
            crate::fl!("agent-test-no-key")
        } else {
            crate::fl!("agent-test-unsaved")
        }
    }

    /// Explain a refused save or reset, recognising the kernel's own messages.
    fn save_failure_message(&self, error: &str) -> Option<String> {
        if error.contains("needs a credential") {
            let new_endpoint = self.selected_provider().is_some_and(|provider| {
                provider
                    .extra_fields
                    .iter()
                    .any(|field| field.key == "base_url" && self.extra_field_changed(field))
            });
            return Some(if new_endpoint {
                crate::fl!("agent-save-key-new-endpoint")
            } else {
                crate::fl!("agent-save-key-again")
            });
        }
        if error.contains("is not signed in yet") {
            return Some(crate::fl!("agent-save-sign-in"));
        }
        if error.contains("--model is required") || error.contains("--model cannot be empty") {
            return Some(crate::fl!("agent-save-no-model"));
        }
        if error.contains("requires --base-url") {
            return Some(crate::fl!("agent-save-no-endpoint"));
        }
        if error.contains("resource root")
            || error.contains("invalid Azure OpenAI resource URL")
            || error.contains("query must contain only api-version")
        {
            return Some(crate::fl!("agent-save-bad-endpoint"));
        }
        if error.contains("must be your deployment name") {
            return Some(crate::fl!("agent-save-bad-deployment"));
        }
        if error.contains("--api-version must be") {
            return Some(crate::fl!("agent-save-bad-api-version"));
        }
        if error.contains("is not installed; run `yu engine") {
            return Some(crate::fl!("agent-save-engine-missing"));
        }
        if error.contains("local text-to-speech unavailable")
            || error.contains("speech-to-text stack unavailable")
            || error.contains("embedding stack unavailable")
        {
            return Some(crate::fl!("agent-save-model-incomplete"));
        }
        if error.contains("store credential `") {
            return Some(crate::fl!("agent-save-key-store"));
        }
        let file = |prefix: &str| {
            error
                .strip_prefix(prefix)?
                .split_once(": ")
                .map(|(path, _)| path.to_string())
                .filter(|path| path.starts_with('/'))
        };
        if let Some(path) = file("parse ") {
            return Some(crate::fl!("agent-save-config-corrupt", path = path));
        }
        if let Some(path) = file("read ") {
            return Some(crate::fl!("agent-save-config-unreadable", path = path));
        }
        if let Some(path) = file("write ") {
            return Some(if error.contains("No space left") {
                crate::fl!("agent-save-disk-full")
            } else if error.contains("Permission denied") {
                crate::fl!("agent-save-config-denied", path = path)
            } else {
                crate::fl!("agent-save-config-unwritable", path = path)
            });
        }
        None
    }

    /// Turn a failed `<modality> test` payload into one sentence the user can
    /// act on, instead of the kernel's CLI-oriented diagnostics.
    fn test_failure_message(&self, result: &TestResult) -> String {
        let Some(selected) = self.selected_provider() else {
            return crate::fl!("agent-test-failed");
        };
        let provider = provider_name(&selected.name, self.modality);
        let oauth = selected.is_oauth_device();
        let missing_credential = result
            .reason
            .as_ref()
            .and_then(|reason| reason.get("error")?.as_str())
            .is_some_and(|error| error.contains("credential"));
        let kind = result
            .probe
            .as_ref()
            .and_then(|probe| probe.get("error_kind")?.as_str())
            .unwrap_or_default();
        let status = result
            .probe
            .as_ref()
            .and_then(|probe| probe.get("status")?.as_u64());

        if self.modality == Modality::Decision {
            return crate::fl!("agent-test-not-running", name = Modality::Decision.title());
        }
        if self.is_local_provider_selected() {
            return crate::fl!("agent-test-local");
        }
        if missing_credential || kind == "auth" {
            return if oauth && self.is_signed_in_to_selected_provider() {
                crate::fl!("agent-test-sign-in-again", provider = provider)
            } else if oauth {
                crate::fl!("agent-test-sign-in")
            } else if missing_credential {
                crate::fl!("agent-test-no-key")
            } else if ["kimi", "minimax", "zhipu"].contains(&selected.name.trim_end_matches("-cn"))
            {
                crate::fl!("agent-test-key-other-platform", provider = provider)
            } else {
                crate::fl!("agent-test-key-rejected", provider = provider)
            };
        }
        match kind {
            "timeout" | "transport" if selected.name == "ollama" => {
                crate::fl!("agent-test-not-running", name = provider)
            }
            "timeout" | "transport" => crate::fl!("agent-test-unreachable", provider = provider),
            // The kernel reports a failed Copilot token exchange this way.
            "not_configured" if oauth => {
                crate::fl!("agent-test-unreachable", provider = provider)
            }
            "rate_limited" => crate::fl!("agent-test-rate-limited", provider = provider),
            "provider" if matches!(status, Some(402 | 429)) => {
                crate::fl!("agent-test-no-credit", provider = provider)
            }
            _ => crate::fl!("agent-test-failed"),
        }
    }

    /// Rebuild the cached dropdown labels from the current providers /
    /// selected provider. Cheap (small allocs) and called after every state
    /// mutation that affects what the dropdowns show.
    fn refresh_labels(&mut self) {
        self.provider_labels = self
            .providers
            .as_ref()
            .map(|p| {
                p.providers
                    .iter()
                    .map(|entry| provider_name(&entry.name, self.modality))
                    .collect()
            })
            .unwrap_or_default();

        // For OAuth providers the static `models` list is intentionally
        // empty (live-fetched after sign-in). We populate the dropdown
        // labels from `live_models` so the user picks against the same
        // catalogue Copilot would route to. Static-catalogue providers
        // keep their existing behaviour.
        self.model_labels = if let Some(p) = self.selected_provider() {
            if p.is_oauth_device() && !self.live_models.is_empty() {
                self.live_models.clone()
            } else {
                let mut labels: Vec<String> = p.models.iter().map(|m| m.name.clone()).collect();
                if !labels.is_empty() && !p.is_oauth_device() && !self.is_local_provider_selected()
                {
                    labels.push(crate::fl!("agent-model-custom-option"));
                }
                labels
            }
        } else {
            Vec::new()
        };
    }

    pub fn selected_model_name(&self) -> String {
        if self.key_mode == KeyMode::ChatGpt {
            return self.plan.model().unwrap_or_default().into();
        }
        if let Some(provider) = self.selected_provider() {
            if provider.is_oauth_device() {
                if let Some(idx) = self.model_idx {
                    if let Some(name) = self.live_models.get(idx) {
                        return name.clone();
                    }
                }
                if let Some(first) = self.live_models.first() {
                    return first.clone();
                }
                return provider.default_model.clone();
            } else if !provider.models.is_empty() {
                if let Some(idx) = self.model_idx {
                    if let Some(model) = provider.models.get(idx) {
                        return model.name.clone();
                    }
                }
                if !self.custom_model.is_empty() {
                    return self.custom_model.clone();
                }
                return provider.default_model.clone();
            }
            if !self.custom_model.is_empty() {
                return self.custom_model.clone();
            }
            return provider.default_model.clone();
        }
        self.custom_model.clone()
    }

    /// Re-seed local form state when fresh `status` + `providers` data arrives.
    fn seed_from_loaded(&mut self) {
        let Some(providers) = &self.providers else {
            return;
        };
        let status_provider = self
            .status
            .as_ref()
            .map(|s| s.provider.as_str())
            .unwrap_or("");

        let using_plan = self.modality == Modality::Llm && status_provider == "chatgpt";
        let status_provider = if using_plan { "openai" } else { status_provider };
        let keep_oauth_selection = self.oauth_signed_in
            && self
                .provider_idx
                .and_then(|i| providers.providers.get(i))
                .is_some_and(|p| {
                    p.is_oauth_device() && (status_provider.is_empty() || status_provider == p.name)
                });

        let keep_local_selection = self
            .provider_idx
            .and_then(|i| providers.providers.get(i))
            .is_some_and(|p| {
                matches!(p.name.as_str(), "local" | "qwen3-local")
                    && (status_provider.is_empty()
                        || status_provider == "none"
                        || status_provider == p.name)
            });

        let provider_idx = if keep_oauth_selection || keep_local_selection {
            self.provider_idx
        } else {
            providers
                .providers
                .iter()
                .position(|p| p.name == status_provider)
                .or_else(|| {
                    providers
                        .default_provider
                        .as_ref()
                        .and_then(|name| providers.providers.iter().position(|p| &p.name == name))
                })
                .or(if providers.providers.is_empty() {
                    None
                } else {
                    Some(0)
                })
        };

        self.provider_idx = provider_idx;

        let status_model = self.status.as_ref().map(|s| s.model.as_str()).unwrap_or("");

        if let Some(provider) = provider_idx.and_then(|i| providers.providers.get(i)) {
            if provider.is_oauth_device() {
                if self.status.as_ref().is_some_and(|s| {
                    s.provider == provider.name
                        && s.api_key_credential
                            .as_deref()
                            .is_some_and(|n| !n.is_empty())
                }) {
                    self.oauth_signed_in = true;
                }
                self.model_idx = if !self.live_models.is_empty() {
                    self.live_models
                        .iter()
                        .position(|m| m == status_model)
                        .or(self.model_idx)
                        .or(Some(0))
                } else {
                    None
                };
                self.custom_model.clear();
            } else {
                self.oauth_signed_in = false;
                self.model_idx = provider
                    .models
                    .iter()
                    .position(|m| m.name == status_model)
                    .or_else(|| {
                        if status_model.is_empty() {
                            provider
                                .models
                                .iter()
                                .position(|m| m.name == provider.default_model)
                                .or((!provider.models.is_empty()).then_some(0))
                        } else {
                            None
                        }
                    });
                if self.model_idx.is_none() && !status_model.is_empty() {
                    self.custom_model_active = true;
                    self.custom_model = status_model.to_string();
                } else {
                    self.custom_model_active = false;
                    self.custom_model.clear();
                }
            }

            if !provider.needs_credential {
                self.key_mode = KeyMode::NotRequired;
            } else if let Some(status) = &self.status {
                if using_plan && provider.chatgpt_plan && provider.name == "openai" {
                    self.key_mode = KeyMode::ChatGpt;
                    self.model_idx = provider.models.iter().position(|m| m.name == provider.default_model);
                    self.custom_model_active = false;
                    self.custom_model.clear();
                } else if status.api_key_env.is_some() {
                    self.key_mode = KeyMode::EnvVar;
                    if let Some(env) = &status.api_key_env {
                        self.env_var_input = env.clone();
                    }
                } else {
                    self.key_mode = KeyMode::Stored;
                }
                if self.env_var_input.is_empty() {
                    self.env_var_input = provider.default_env.clone();
                }
            }

            // Seed any provider-declared extra inputs from the matching
            // status fields. Currently the only two are `base_url`
            // (Azure endpoint, sans api-version) and `api_version`,
            // both produced by the kernel's status command.
            self.extra_field_values.clear();
            if let Some(status) = &self.status {
                for field in &provider.extra_fields {
                    if let Some(v) = status.extra_field(&field.key) {
                        if !v.is_empty() {
                            self.extra_field_values
                                .insert(field.key.clone(), v.to_string());
                        }
                    }
                }
            }
        }

        self.refresh_labels();
    }

    // -----------------------------------------------------------------------
    // Update
    // -----------------------------------------------------------------------

    pub fn update<F>(&mut self, msg: Message, wrap: F) -> Task<pages::Message>
    where
        F: Fn(Message) -> pages::Message + Send + Sync + Clone + 'static,
    {
        // A probe belongs to the exact form that launched it. Ignore a late
        // reply if the user has since changed the model or credentials.
        if self.modality == Modality::Llm && matches!(&msg,
            Message::ModelSelected(_) | Message::CustomModelInput(_) | Message::PlanModel(_)
            | Message::ApiKeyInput(_) | Message::EnvVarInput(_) | Message::ExtraFieldInput(_, _)
            | Message::ProviderSelected(_) | Message::KeyModeSelected(_) | Message::PlanAction(_)
            | Message::OauthSignOut | Message::LoadDone(_)
        ) {
            self.last_test = None;
            self.testing = false;
            if !matches!(&msg, Message::LoadDone(_)) {
                self.last_apply = None;
            }
        }
        // Edits while discovery is in flight must win over its late result.
        let cancel_discovery = self.key_mode == KeyMode::Stored && self.plan.pending.is_some()
            && matches!(&msg, Message::ModelSelected(_) | Message::ApiKeyInput(_)
                | Message::CustomModelInput(_) | Message::ExtraFieldInput(_, _));
        let fallback = if cancel_discovery {
            self.plan.clear();
            self.refresh_chatgpt(wrap.clone())
        } else {
            Task::none()
        };
        match msg {
            Message::PlanAction(action) => return self.plan_task(action, wrap),
            Message::PlanLoaded(generation, report) => {
                if self.supports_plan() && generation == self.plan.generation && self.plan.pending.is_some() {
                    if self.key_mode != KeyMode::ChatGpt {
                        if !self.can_discover_plan() || !matches!(report.account, Account::SignedIn(_))
                            || report.models.is_empty()
                        {
                            self.plan.clear();
                            return self.refresh_chatgpt(wrap);
                        }
                        self.key_mode = KeyMode::ChatGpt;
                    }
                    let saved = self.status.as_ref().filter(|s| s.provider == "chatgpt")
                        .map(|s| s.model.as_str());
                    self.plan.finish(generation, report, saved);
                    if let Some(status) = self.status.as_mut().filter(|s| s.provider == "chatgpt") {
                        status.ready = self.plan.models.iter().any(|m| m.name == status.model);
                    }
                }
            }
            Message::PlanModel(index) => {
                if self.key_mode == KeyMode::ChatGpt && index < self.plan.models.len() {
                    self.plan.selected = Some(index);
                    self.last_test = None;
                }
            }
            Message::ManageUsage => {
                let _ = Command::new("/usr/bin/xdg-open").arg("https://chatgpt.com/settings/usage").spawn();
            }
            Message::RefreshChatgpt => {
                if self.shows_chatgpt_account() && self.chatgpt.account != Account::Checking {
                    return self.discover_account(wrap);
                }
            }
            Message::ChatgptLoaded(generation, account) => {
                if self.shows_chatgpt_account() {
                    self.chatgpt.finish(generation, account);
                }
            }
            Message::LoadDone(loaded) => {
                self.load_error = None;
                match loaded.providers {
                    Ok(p) => self.providers = Some(p),
                    Err(e) => self.load_error = Some(e),
                }
                match loaded.status {
                    Ok(s) => self.status = Some(s),
                    Err(e) => {
                        if self.load_error.is_none() {
                            self.load_error = Some(e);
                        }
                    }
                }
                self.plan.clear();
                self.seed_from_loaded();
                self.busy = false;
                if self.key_mode == KeyMode::ChatGpt {
                    return self.plan_task(chatgpt::Action::Refresh, wrap);
                }
                if self.shows_chatgpt_account() {
                    return self.discover_account(wrap);
                }
                self.chatgpt.reset();
                if self.is_local_provider_selected() {
                    let wrap_local = wrap.clone();
                    return self
                        .local_models
                        .ensure_loaded(move |m| wrap_local(Message::LocalModel(m)));
                }
                // If the user is already signed in to an oauth_device
                // provider and we have no live models yet, kick off the
                // discovery request — the dropdown should be populated
                // the first time the user lands on this page.
                if let Some(provider) = self.selected_provider() {
                    if provider.is_oauth_device()
                        && self.is_signed_in_to_selected_provider()
                        && self.live_models.is_empty()
                    {
                        let provider_name = provider.name.clone();
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            wrap2(Message::OauthModelsFetched(
                                fetch_oauth_models(&provider_name).await,
                            ))
                        });
                    }
                }
            }
            Message::ProviderSelected(idx) => {
                self.plan.clear();
                self.provider_idx = Some(idx);
                self.custom_model_active = false;
                self.custom_model.clear();
                self.last_test = None;
                self.last_apply = None;
                self.extra_field_values.clear();
                self.oauth_device = None;
                self.oauth_polling = false;
                self.oauth_error = None;
                self.oauth_signed_in = false;
                self.live_models.clear();
                if let Some((needs_credential, default_env, default_idx)) =
                    self.selected_provider().map(|p| {
                        let idx = p
                            .models
                            .iter()
                            .position(|m| m.name == p.default_model)
                            .or((!p.models.is_empty()).then_some(0));
                        (p.needs_credential, p.default_env.clone(), idx)
                    })
                {
                    self.model_idx = default_idx;
                    self.key_mode = if needs_credential {
                        KeyMode::Stored
                    } else {
                        KeyMode::NotRequired
                    };
                    self.env_var_input = default_env;
                } else {
                    self.model_idx = None;
                }
                self.refresh_labels();
                if self.shows_chatgpt_account() {
                    return self.discover_account(wrap);
                }
                self.chatgpt.reset();
                if self.is_local_provider_selected() {
                    let wrap_local = wrap.clone();
                    return self
                        .local_models
                        .ensure_loaded(move |m| wrap_local(Message::LocalModel(m)));
                }
                // Silent probe: if the user already has a stored OAuth token
                // for this provider, `fetch_oauth_models` succeeds and we
                // transition straight to signed-in + populated model list.
                if let Some(provider) = self.selected_provider() {
                    if provider.is_oauth_device() {
                        let provider_name = provider.name.clone();
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            wrap2(Message::OauthProbeDone(
                                fetch_oauth_models(&provider_name).await,
                            ))
                        });
                    }
                }
            }
            Message::ModelSelected(idx) => {
                let is_custom_sentinel = self.selected_provider().is_some_and(|p| {
                    !p.is_oauth_device()
                        && !self.is_local_provider_selected()
                        && !p.models.is_empty()
                        && idx == p.models.len()
                });
                if is_custom_sentinel {
                    self.custom_model_active = true;
                    self.model_idx = None;
                } else {
                    self.custom_model_active = false;
                    self.model_idx = Some(idx);
                    self.custom_model.clear();
                }
                if self
                    .selected_provider()
                    .is_some_and(|p| p.is_oauth_device())
                    && self.is_signed_in_to_selected_provider()
                    && !self.busy
                {
                    if let Some(args) = self.build_apply_args() {
                        self.busy = true;
                        let modality = self.modality;
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            wrap2(Message::Saved(apply(modality, args).await))
                        });
                    }
                }
            }
            Message::CustomModelInput(s) => {
                self.custom_model_active = true;
                self.custom_model = s;
                self.model_idx = None;
            }
            Message::ApiKeyInput(s) => {
                self.api_key_input = s;
            }
            Message::TogglePasswordVisibility => {
                self.api_key_hidden = !self.api_key_hidden;
            }
            Message::EnvVarInput(s) => {
                self.env_var_input = s;
            }
            Message::KeyModeSelected(mode) => {
                if self.selected_provider().is_some_and(|p| p.needs_credential) {
                    if mode == self.key_mode || (mode == KeyMode::ChatGpt && !self.supports_plan()) {
                        return Task::none();
                    }
                    self.plan.clear();
                    self.key_mode = mode;
                    self.last_test = None;
                    self.last_apply = None;
                    if mode == KeyMode::ChatGpt {
                        return self.plan_task(chatgpt::Action::Refresh, wrap);
                    }
                    if self.shows_chatgpt_account() {
                        return self.refresh_chatgpt(wrap);
                    }
                }
            }
            Message::ExtraFieldInput(key, value) => {
                if value.is_empty() {
                    self.extra_field_values.remove(&key);
                } else {
                    self.extra_field_values.insert(key, value);
                }
            }
            Message::Save => {
                if self.busy {
                    return Task::none();
                }
                self.last_test = None;
                if self.is_missing_key() {
                    self.last_apply = Some(Err(crate::fl!("agent-save-no-key")));
                    return Task::none();
                }
                let Some(args) = self.build_apply_args() else {
                    self.last_apply = Some(Err(crate::fl!("agent-save-no-env")));
                    return Task::none();
                };
                self.busy = true;
                let modality = self.modality;
                let wrap2 = wrap.clone();
                return Task::future(async move {
                    wrap2(Message::Saved(apply(modality, args).await))
                });
            }
            Message::Saved(result) => {
                self.busy = false;
                if let Ok(applied) = &result {
                    // Successful apply: clear sensitive state and refresh
                    // status from the kernel.
                    self.api_key_input.clear();
                    let _ = applied;
                    let modality = self.modality;
                    self.last_apply = Some(result);
                    self.last_test = None;
                    let wrap2 = wrap.clone();
                    return Task::future(
                        async move { wrap2(Message::LoadDone(load(modality).await)) },
                    );
                }
                self.last_apply = Some(result.map_err(|error| {
                    self.save_failure_message(&error).unwrap_or_else(|| {
                        crate::fl!("agent-apply-failed-reason", reason = first_line(&error))
                    })
                }));
            }
            Message::Test => {
                if self.busy {
                    return Task::none();
                }
                self.last_apply = None;
                if self.has_unsaved_changes() {
                    self.last_test = Some(Err(self.unsaved_message()));
                    return Task::none();
                }
                self.busy = true;
                let modality = self.modality;
                let wrap2 = wrap.clone();
                self.testing = true;
                self.last_test = None;
                return Task::future(async move { wrap2(Message::Tested(test(modality).await)) });
            }
            Message::Tested(result) => {
                self.busy = false;
                if !std::mem::take(&mut self.testing) {
                    return Task::none();
                }
                self.last_test = Some(match result {
                    Ok(r) if r.ok => Ok(()),
                    Ok(r) => Err(self.test_failure_message(&r)),
                    Err(_) => Err(crate::fl!("agent-test-failed")),
                });
            }
            Message::Reset => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.last_test = None;
                let modality = self.modality;
                let wrap2 = wrap.clone();
                return Task::future(
                    async move { wrap2(Message::ResetDone(reset(modality).await)) },
                );
            }
            Message::ResetDone(result) => {
                self.busy = false;
                match result {
                    Ok(()) => {
                        self.api_key_input.clear();
                        self.env_var_input.clear();
                        self.custom_model_active = false;
                        self.custom_model.clear();
                        self.last_test = None;
                        self.last_apply = None;
                        let modality = self.modality;
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            wrap2(Message::LoadDone(load(modality).await))
                        });
                    }
                    Err(error) => {
                        let message = self.save_failure_message(&error).unwrap_or_else(|| {
                            crate::fl!("agent-reset-failed-reason", reason = first_line(&error))
                        });
                        self.last_apply = Some(Err(message));
                    }
                }
            }
            Message::Refresh => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                let modality = self.modality;
                let wrap2 = wrap.clone();
                return Task::future(async move { wrap2(Message::LoadDone(load(modality).await)) });
            }
            Message::OauthSignIn => {
                // Don't start a second flow while one is still in flight.
                if self.oauth_polling || self.oauth_device.is_some() {
                    return Task::none();
                }
                let provider_name = match self.selected_provider() {
                    Some(p) if p.is_oauth_device() => p.name.clone(),
                    _ => return Task::none(),
                };
                self.oauth_polling = true;
                self.oauth_error = None;
                let wrap2 = wrap.clone();
                return Task::future(async move {
                    wrap2(Message::OauthStartDone(oauth_start(&provider_name).await))
                });
            }
            Message::OauthStartDone(result) => {
                match result {
                    Ok(device) => {
                        let _ = Command::new("xdg-open").arg(&device.verification_uri).spawn();
                        let interval = device.interval.max(MIN_OAUTH_POLL_SECS);
                        let provider_name = self
                            .selected_provider()
                            .map(|p| p.name.clone())
                            .unwrap_or_default();
                        let code = device.device_code.clone();
                        self.oauth_device = Some(device);
                        // First poll fires after `interval` — gives the
                        // user time to open the URL and type the code.
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            sleep_secs(interval).await;
                            wrap2(Message::OauthPollTick(provider_name, code))
                        });
                    }
                    Err(e) => {
                        self.oauth_polling = false;
                        self.oauth_device = None;
                        self.oauth_error = Some(e);
                    }
                }
            }
            Message::OauthPollTick(provider_name, device_code) => {
                // Guard against stale ticks after a sign-out / cancel.
                let still_relevant = self.oauth_polling
                    && self
                        .oauth_device
                        .as_ref()
                        .map(|d| d.device_code == device_code)
                        .unwrap_or(false);
                if !still_relevant {
                    return Task::none();
                }
                let wrap2 = wrap.clone();
                let provider = provider_name.clone();
                let code = device_code.clone();
                return Task::future(async move {
                    wrap2(Message::OauthPollDone(
                        provider,
                        code,
                        oauth_poll(&provider_name, &device_code).await,
                    ))
                });
            }
            Message::OauthPollDone(provider_name, device_code, result) => {
                let still_relevant = self
                    .oauth_device
                    .as_ref()
                    .map(|d| d.device_code == device_code)
                    .unwrap_or(false);
                if !still_relevant {
                    return Task::none();
                }
                match result {
                    Ok(PollStatus::Pending) => {
                        let interval = self
                            .oauth_device
                            .as_ref()
                            .map(|d| d.interval)
                            .unwrap_or(MIN_OAUTH_POLL_SECS)
                            .max(MIN_OAUTH_POLL_SECS);
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            sleep_secs(interval).await;
                            wrap2(Message::OauthPollTick(provider_name, device_code))
                        });
                    }
                    Ok(PollStatus::SlowDown { interval }) => {
                        let interval = interval.max(MIN_OAUTH_POLL_SECS);
                        if let Some(device) = self.oauth_device.as_mut() {
                            device.interval = interval;
                        }
                        let wrap2 = wrap.clone();
                        return Task::future(async move {
                            sleep_secs(interval).await;
                            wrap2(Message::OauthPollTick(provider_name, device_code))
                        });
                    }
                    Ok(PollStatus::Authorized { credential: _ }) => {
                        self.oauth_polling = false;
                        self.oauth_device = None;
                        self.oauth_error = None;
                        self.oauth_signed_in = true;
                        if let Some(providers) = &self.providers {
                            if let Some(idx) = providers
                                .providers
                                .iter()
                                .position(|p| p.name == provider_name)
                            {
                                self.provider_idx = Some(idx);
                            }
                        }
                        let wrap_for_models = wrap.clone();
                        let provider_for_models = provider_name.clone();
                        return Task::future(async move {
                            wrap_for_models(Message::OauthModelsFetched(
                                fetch_oauth_models(&provider_for_models).await,
                            ))
                        });
                    }
                    Ok(PollStatus::Expired) => {
                        self.oauth_polling = false;
                        self.oauth_device = None;
                        self.oauth_error = Some(crate::fl!("agent-oauth-expired"));
                    }
                    Ok(PollStatus::Denied) => {
                        self.oauth_polling = false;
                        self.oauth_device = None;
                        self.oauth_error = Some(crate::fl!("agent-oauth-denied"));
                    }
                    Err(e) => {
                        self.oauth_polling = false;
                        self.oauth_device = None;
                        self.oauth_error = Some(e);
                    }
                }
            }
            Message::OauthCopyCode => {
                if let Some(device) = self.oauth_device.as_mut() {
                    device.copied = true;
                    return cosmic::iced::clipboard::write(device.user_code.clone());
                }
            }
            Message::OauthCancel => {
                // The kernel has no "abort device flow" endpoint —
                // expired codes are GC'd server-side. Locally we just
                // drop the in-flight state so polling stops.
                self.oauth_polling = false;
                self.oauth_device = None;
                self.oauth_error = None;
            }
            Message::OauthSignOut => {
                // Clearing the modality on the kernel side is the
                // safest revoke: the next request will see no
                // credential and error out cleanly. The token blob
                // itself is left in the credential store so the user
                // can sign back in without re-doing the device flow
                // unless they explicitly revoke from github.com.
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.oauth_device = None;
                self.oauth_polling = false;
                self.oauth_error = None;
                self.oauth_signed_in = false;
                self.live_models.clear();
                self.model_idx = None;
                self.refresh_labels();
                let modality = self.modality;
                let wrap2 = wrap.clone();
                return Task::future(
                    async move { wrap2(Message::ResetDone(reset(modality).await)) },
                );
            }
            Message::OauthProbeDone(result) => {
                if let Ok(models) = result {
                    if !models.is_empty()
                        && self.selected_provider().is_some_and(|p| p.is_oauth_device())
                    {
                        return self.update(Message::OauthModelsFetched(Ok(models)), wrap);
                    }
                }
            }
            Message::LocalModel(msg) => {
                let wrap_local = wrap.clone();
                let (task, changed) = self
                    .local_models
                    .update(msg, move |m| wrap_local(Message::LocalModel(m)));
                if changed {
                    let reload = self.update(Message::Refresh, wrap);
                    return Task::batch([task, reload]);
                }
                return task;
            }
            Message::OauthModelsFetched(result) => {
                match result {
                    Ok(mut models) if !models.is_empty() => {
                        // The saved model wins; it is only auto-saved on first sign-in.
                        let provider_name = self.selected_provider().map(|p| p.name.clone());
                        let saved = self
                            .status
                            .as_ref()
                            .filter(|s| Some(&s.provider) == provider_name.as_ref())
                            .map(|s| s.model.clone())
                            .filter(|m| !m.is_empty());
                        let current = saved.clone().unwrap_or_else(|| self.selected_model_name());
                        if saved.is_some() && !models.contains(&current) {
                            models.push(current.clone());
                        }
                        self.oauth_signed_in = true;
                        self.live_models = models;
                        self.model_idx = self
                            .live_models
                            .iter()
                            .position(|m| m == &current)
                            .or_else(|| self.live_models.iter().position(|m| m == "gpt-4o"))
                            .or(Some(0));
                        self.refresh_labels();
                        if saved.is_none() && !self.busy {
                            if let Some(args) = self.build_apply_args() {
                                self.busy = true;
                                let modality = self.modality;
                                let wrap2 = wrap.clone();
                                return Task::future(async move {
                                    wrap2(Message::Saved(apply(modality, args).await))
                                });
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        // Don't blow away `oauth_error` if it was set
                        // by something more important. Models fetch is
                        // best-effort: the user can still type a name
                        // in the custom-model textbox.
                        if self.oauth_error.is_none() {
                            self.oauth_error =
                                Some(format!("{}: {e}", crate::fl!("agent-oauth-models-failed")));
                        }
                    }
                }
            }
        }
        fallback
    }

    /// Initial load triggered from `Page::on_enter`.
    pub fn on_enter<F>(&mut self, wrap: F) -> Task<pages::Message>
    where
        F: Fn(Message) -> pages::Message + Send + Sync + 'static,
    {
        self.chatgpt.reset();
        self.busy = true;
        let modality = self.modality;
        Task::future(async move { wrap(Message::LoadDone(load(modality).await)) })
    }

    /// Build the `apply` argv from the current form state. Returns `None` if
    /// there is nothing to write (e.g. no provider selected).
    fn build_apply_args(&self) -> Option<ApplyArgs> {
        let provider = self.selected_provider()?;
        let model = self.selected_model_name();
        if self.key_mode == KeyMode::ChatGpt {
            return (self.supports_plan() && self.plan.pending.is_none() && !model.is_empty())
                .then(|| ApplyArgs {
                    provider: "chatgpt".into(),
                    model,
                    credential: CredentialArg::None,
                    extras: Vec::new(),
                });
        }
        let credential = if provider.is_oauth_device() {
            // OAuth providers establish their credential out-of-band via
            // `oauth-poll`. The kernel re-reads it on `apply` so the
            // form has nothing left to do here.
            CredentialArg::None
        } else if provider.needs_credential {
            match self.key_mode {
                KeyMode::Stored => {
                    if self.api_key_input.is_empty() {
                        CredentialArg::KeepExisting
                    } else {
                        CredentialArg::Stdin(self.api_key_input.clone())
                    }
                }
                KeyMode::EnvVar => {
                    if self.env_var_input.is_empty() {
                        return None;
                    }
                    CredentialArg::Env(self.env_var_input.clone())
                }
                KeyMode::NotRequired | KeyMode::ChatGpt => CredentialArg::None,
            }
        } else {
            CredentialArg::None
        };

        let mut extras = Vec::with_capacity(provider.extra_fields.len());
        for field in &provider.extra_fields {
            let raw = self
                .extra_field_values
                .get(&field.key)
                .map(String::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            extras.push((field.key.clone(), raw));
        }
        // Saving without an endpoint clears it, so pass on one this form has
        // no field for, such as the Ollama address from first-run setup.
        if extras.iter().all(|(key, _)| key != "base_url") {
            if let Some(url) = self
                .status
                .as_ref()
                .filter(|status| status.provider == provider.name)
                .and_then(|status| status.base_url.clone())
            {
                extras.push(("base_url".into(), url));
            }
        }

        Some(ApplyArgs {
            provider: provider.name.clone(),
            model,
            credential,
            extras,
        })
    }

    /// Whether the currently selected provider is `auth_kind=oauth_device`
    /// and the kernel reports a stored credential under that provider's
    /// expected name. Drives the sign-in / signed-in branch in the view.
    pub fn is_signed_in_to_selected_provider(&self) -> bool {
        let Some(provider) = self.selected_provider() else {
            return false;
        };
        if !provider.is_oauth_device() {
            return false;
        }
        self.oauth_signed_in || self.has_saved_key()
    }
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum Message {
    LoadDone(Loaded),
    RefreshChatgpt,
    PlanAction(chatgpt::Action),
    PlanLoaded(u64, chatgpt::ReportResult),
    PlanModel(usize),
    ManageUsage,
    ChatgptLoaded(u64, Account),
    ProviderSelected(usize),
    ModelSelected(usize),
    CustomModelInput(String),
    ApiKeyInput(String),
    TogglePasswordVisibility,
    EnvVarInput(String),
    KeyModeSelected(KeyMode),
    /// User edited one of the provider-declared `extra_fields` inputs
    /// (Azure endpoint URL, API version, …). First field is the
    /// `ExtraField.key` it came from.
    ExtraFieldInput(String, String),
    Save,
    Saved(Result<ApplyResult, String>),
    Test,
    Tested(Result<TestResult, String>),
    Reset,
    ResetDone(Result<(), String>),
    Refresh,
    /// User clicked the "Sign in with GitHub" button on an
    /// `auth_kind=oauth_device` provider.
    OauthSignIn,
    /// Result of the initial `oauth-start` shell-out.
    OauthStartDone(Result<DeviceCodeView, String>),
    /// Timer-driven poll. Carries the provider + device_code that the
    /// tick belongs to so stale ticks (from a cancelled flow) can be
    /// detected and dropped.
    OauthPollTick(String, String),
    /// Result of a single `oauth-poll` invocation. Carries provider +
    /// device_code for the same staleness check, plus the parsed
    /// status enum.
    OauthPollDone(String, String, Result<PollStatus, String>),
    /// User clicked the copy button next to the device-flow user code.
    OauthCopyCode,
    /// User clicked the "Cancel" button while the device flow was
    /// still in flight. Stops polling; no kernel call.
    OauthCancel,
    /// User clicked "Sign out" on an already-signed-in OAuth
    /// provider. Triggers a kernel `--reset` for this modality.
    OauthSignOut,
    /// Silent probe fired when selecting an OAuth provider to detect an
    /// existing stored token without surfacing errors if not signed in.
    OauthProbeDone(Result<Vec<String>, String>),
    /// Result of the `models --provider <name>` shell-out fired after
    /// a successful sign-in (or on page entry if already signed in).
    OauthModelsFetched(Result<Vec<String>, String>),
    /// Inline local-model catalog/download/remove/dialog event.
    LocalModel(super::models::Message),
}

/// Combined `--providers` + `--status` payload for a single load round-trip.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub providers: Result<ProvidersDoc, String>,
    pub status: Result<Status, String>,
}

// ---------------------------------------------------------------------------
// Shell-out helpers (yu agent setup ...)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ApplyArgs {
    provider: String,
    model: String,
    credential: CredentialArg,
    /// Provider-declared extra inputs (key → value), straight from
    /// `extra_fields`. Empty values are passed through so the kernel
    /// can clear stored extras.
    extras: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
enum CredentialArg {
    /// Provider doesn't need (or shouldn't keep) a credential.
    None,
    /// User typed a new secret; pipe it via stdin so it never hits argv.
    Stdin(String),
    /// User picked the env-var passthrough mode.
    Env(String),
    /// User left the secret field empty -> reuse whatever is already stored.
    KeepExisting,
}

fn unexpected(error: impl std::fmt::Display) -> String {
    crate::fl!("error-response", error = error.to_string())
}

fn not_run(error: std::io::Error) -> String {
    crate::fl!("error-command", command = "yu", error = error.to_string())
}

pub async fn load(modality: Modality) -> Loaded {
    let providers_fut = providers(modality);
    let status_fut = status(modality);
    let (providers, status) = tokio::join!(providers_fut, status_fut);
    Loaded { providers, status }
}

async fn providers(modality: Modality) -> Result<ProvidersDoc, String> {
    let stdout = yu_setup(&["--providers", modality.as_arg()], None).await?;
    serde_json::from_str(&stdout).map_err(unexpected)
}

async fn status(modality: Modality) -> Result<Status, String> {
    if modality == Modality::Decision {
        return decision_settings("decision-status", None).await;
    }
    let stdout = yu_setup(&[modality.as_arg(), "--status"], None).await?;
    serde_json::from_str(&stdout).map_err(unexpected)
}

async fn apply(modality: Modality, args: ApplyArgs) -> Result<ApplyResult, String> {
    if modality == Modality::Decision {
        return decision_settings("decision-apply", Some(&args.model)).await;
    }
    let provider = args.provider;
    let model = args.model;
    let modality_arg = modality.as_arg();
    let mut argv: Vec<String> = vec![
        modality_arg.into(),
        "apply".into(),
        "--provider".into(),
        provider,
    ];
    if !model.is_empty() {
        argv.push("--model".into());
        argv.push(model);
    }
    for (key, value) in &args.extras {
        // Skip empties: today the kernel has no "clear extras" flag,
        // and an empty `--base-url` would fail Azure validation.
        if value.is_empty() {
            continue;
        }
        argv.push(format!("--{}", key.replace('_', "-")));
        argv.push(value.clone());
    }
    let stdin = match args.credential {
        CredentialArg::None | CredentialArg::KeepExisting => None,
        CredentialArg::Stdin(secret) => {
            argv.push("--api-key-stdin".into());
            Some(secret)
        }
        CredentialArg::Env(env) => {
            argv.push("--api-key-env".into());
            argv.push(env);
            None
        }
    };
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    let stdout = yu_setup(&refs, stdin).await?;
    serde_json::from_str(&stdout).map_err(unexpected)
}

async fn test(modality: Modality) -> Result<TestResult, String> {
    if modality == Modality::Decision {
        return decision_settings("decision-test", None).await;
    }
    let stdout = yu_setup(&[modality.as_arg(), "test"], None).await?;
    serde_json::from_str(&stdout).map_err(unexpected)
}

async fn reset(modality: Modality) -> Result<(), String> {
    if modality == Modality::Decision {
        return decision_settings::<ApplyResult>("decision-reset", None)
            .await
            .map(|_| ());
    }
    yu_setup(&[modality.as_arg(), "--reset"], None)
        .await
        .map(|_| ())
}

async fn decision_settings<T: serde::de::DeserializeOwned>(
    action: &str,
    model: Option<&str>,
) -> Result<T, String> {
    let mut request = serde_json::json!({"action": action});
    if let Some(model) = model {
        request["decision_model"] = serde_json::json!(model);
    }
    let bytes = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
    let value = yuos_sdk::yu_call_json_async_with_stdin_binary(
        "/usr/local/bin/yu",
        "decision-settings",
        "control",
        ["__system-settings", "--request-stdin"],
        &bytes,
    )
    .await
    .map_err(|error| error.to_string())?;
    if value["modality"] != "decision" {
        return Err(unexpected("decision-settings"));
    }
    serde_json::from_value(value).map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------
// OAuth-device shell-outs (currently only Copilot)
// ---------------------------------------------------------------------------

/// Floor on the polling interval honoured by the UI. Protects us from
/// the kernel (or a misbehaving fixture) returning `interval=0`, which
/// would spin the executor.
const MIN_OAUTH_POLL_SECS: u64 = 5;

async fn oauth_start(provider: &str) -> Result<DeviceCodeView, String> {
    let stdout = yu_setup(&["text", "oauth-start", "--provider", provider], None).await?;
    let v: serde_json::Value = serde_json::from_str(&stdout).map_err(unexpected)?;
    let user_code = v
        .get("user_code")
        .and_then(|x| x.as_str())
        .ok_or_else(|| unexpected("user_code"))?
        .to_string();
    let verification_uri = v
        .get("verification_uri")
        .and_then(|x| x.as_str())
        .ok_or_else(|| unexpected("verification_uri"))?
        .to_string();
    let device_code = v
        .get("device_code")
        .and_then(|x| x.as_str())
        .ok_or_else(|| unexpected("device_code"))?
        .to_string();
    let interval = v
        .get("interval")
        .and_then(|x| x.as_u64())
        .unwrap_or(MIN_OAUTH_POLL_SECS);
    Ok(DeviceCodeView {
        user_code,
        verification_uri,
        device_code,
        interval,
        copied: false,
    })
}

async fn oauth_poll(provider: &str, device_code: &str) -> Result<PollStatus, String> {
    let stdout = yu_setup(
        &[
            "text",
            "oauth-poll",
            "--provider",
            provider,
            "--device-code",
            device_code,
        ],
        None,
    )
    .await?;
    let v: serde_json::Value = serde_json::from_str(&stdout).map_err(unexpected)?;
    let status = v
        .get("status")
        .and_then(|x| x.as_str())
        .ok_or_else(|| unexpected("status"))?;
    match status {
        "pending" => Ok(PollStatus::Pending),
        "slow_down" => Ok(PollStatus::SlowDown {
            interval: v
                .get("interval")
                .and_then(|x| x.as_u64())
                .unwrap_or(MIN_OAUTH_POLL_SECS),
        }),
        "ok" => Ok(PollStatus::Authorized {
            credential: v
                .get("credential")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string(),
        }),
        "expired" => Ok(PollStatus::Expired),
        "denied" => Ok(PollStatus::Denied),
        other => Err(unexpected(other)),
    }
}

async fn fetch_oauth_models(provider: &str) -> Result<Vec<String>, String> {
    let stdout = yu_setup(&["text", "models", "--provider", provider], None).await?;
    let v: serde_json::Value = serde_json::from_str(&stdout).map_err(unexpected)?;
    let arr = v
        .get("models")
        .and_then(|x| x.as_array())
        .ok_or_else(|| unexpected("models"))?;
    let mut out = Vec::with_capacity(arr.len());
    for entry in arr {
        if let Some(name) = entry.get("name").and_then(|x| x.as_str()) {
            if !name.is_empty() {
                out.push(name.to_string());
            }
        }
    }
    Ok(out)
}

async fn sleep_secs(secs: u64) {
    tokio::time::sleep(std::time::Duration::from_secs(
        secs.max(MIN_OAUTH_POLL_SECS),
    ))
    .await;
}

fn format_yu_setup_error(stdout: String, stderr: String, status_desc: &str) -> String {
    let mut message = if !stderr.trim().is_empty() {
        stderr
    } else if !stdout.trim().is_empty() {
        stdout
    } else {
        crate::fl!(
            "error-exit",
            command = "yu agent setup",
            status = status_desc
        )
    };
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&message) {
        let err = value.get("error").and_then(|v| v.as_str()).unwrap_or("");
        let details = value
            .get("details")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("reason").and_then(|v| v.as_str()))
            .unwrap_or("");
        let fix = value.get("fix").and_then(|v| v.as_str()).unwrap_or("");
        let mut combined = String::new();
        if !err.is_empty() {
            combined.push_str(err);
        }
        if !details.is_empty() {
            if !combined.is_empty() {
                combined.push_str(": ");
            }
            combined.push_str(details);
        }
        if !fix.is_empty() {
            if combined.is_empty() {
                combined.push_str(fix);
            } else {
                combined.push('\n');
                combined.push_str(&crate::fl!("agent-error-fix", fix = fix));
            }
        }
        if !combined.is_empty() {
            message = combined;
        }
    }
    message
}

/// Invoke `yu agent setup <argv...>`, optionally piping a secret via stdin.
/// Returns stdout on success. On failure returns stderr (or stdout if stderr
/// is empty — `yu` writes JSON error envelopes there too).
async fn yu_setup(extra_argv: &[&str], stdin_input: Option<String>) -> Result<String, String> {
    let mut cmd = Command::new("yu");
    // Unset the sandboxed Settings app's own YUOS_DATA_DIR so `yu` resolves
    // shared system models/engines under `/var/lib/yuos/` instead of the
    // app's private data directory.
    cmd.env_remove("YUOS_DATA_DIR")
        .arg("agent")
        .arg("setup")
        .args(extra_argv)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_input.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = cmd.spawn().map_err(not_run)?;

    if let Some(input) = stdin_input {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input.as_bytes()).await.map_err(not_run)?;
            drop(stdin);
        }
    }

    let output = child.wait_with_output().await.map_err(not_run)?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

    if output.status.success() {
        return Ok(stdout);
    }

    Err(format_yu_setup_error(
        stdout,
        stderr,
        &output.status.to_string(),
    ))
}

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

pub fn provider_section<P, F>(state_of: fn(&P) -> &State, wrap: F) -> Section<pages::Message>
where
    P: yuos_settings_page::Page<pages::Message> + 'static,
    F: Fn(Message) -> pages::Message + Send + Sync + Clone + 'static,
{
    Section::default().view::<P>(move |_, page, _section| {
        let state = state_of(page);
        let wrap = wrap.clone();
        let mut card = crate::widget::yuos_section();
        for item in configuration_rows(state) {
            let wrap_item = wrap.clone();
            card = card.add(item.map(move |m| wrap_item(m)));
        }
        card.into()
    })
}

pub fn actions_section<P, F>(state_of: fn(&P) -> &State, wrap: F) -> Section<pages::Message>
where
    P: yuos_settings_page::Page<pages::Message> + 'static,
    F: Fn(Message) -> pages::Message + Send + Sync + Clone + 'static,
{
    Section::default().view::<P>(move |_, page, _section| {
        let state = state_of(page);
        let view: Element<'_, Message> = actions_view(state);
        let wrap = wrap.clone();
        view.map(move |m| wrap(m))
    })
}

fn provider_name(id: &str, modality: Modality) -> String {
    let international = |name: &str| crate::fl!("agent-provider-international", name = name);
    let china = |name: &str| crate::fl!("agent-provider-china", name = name);
    match id {
        "local" | "qwen3-local" | "system-one-local" => crate::fl!("agent-provider-local"),
        "openai" => "OpenAI".to_string(),
        "chatgpt" => "ChatGPT".to_string(),
        "anthropic" => "Anthropic".to_string(),
        "copilot" => "GitHub Copilot".to_string(),
        "azure" => "Azure OpenAI".to_string(),
        "gemini" => "Gemini".to_string(),
        "deepseek" => "DeepSeek".to_string(),
        "xai" => "xAI".to_string(),
        "openrouter" => "OpenRouter".to_string(),
        "ollama" => "Ollama".to_string(),
        "groq" => "Groq".to_string(),
        "mistral" => "Mistral".to_string(),
        "edge" | "edge-tts" => "Edge".to_string(),
        "elevenlabs" => "ElevenLabs".to_string(),
        "kimi" => international("Kimi"),
        "kimi-cn" => china("Kimi"),
        "minimax" if modality == Modality::Tts => "MiniMax".to_string(),
        "minimax" => international("MiniMax"),
        "minimax-cn" => china("MiniMax"),
        "zhipu" => international(&crate::fl!("agent-provider-zhipu")),
        "zhipu-cn" => china(&crate::fl!("agent-provider-zhipu")),
        "fal" => "fal.ai".to_string(),
        "bedrock" => "Amazon Bedrock".to_string(),
        other => other.to_string(),
    }
}

/// The kernel's sentence without the CLI command it suggests on later lines.
fn first_line(error: &str) -> &str {
    error.lines().next().unwrap_or(error).trim()
}

const CONTROL_WIDTH: f32 = 224.0;

fn form_row<'a>(label: String, control: Element<'a, Message>) -> Element<'a, Message> {
    row::with_capacity(2)
        .spacing(16)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .push(text::body(label).size(13.0).width(Length::Fill))
        .push(control)
        .into()
}

/// macOS System Settings horizontal radio group (e.g. Temperature / Measurement system).
fn radio_picker<'a>(
    labels: &'a [String],
    selected: Option<usize>,
    on_select: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message> {
    let mut bar = row::with_capacity(labels.len())
        .spacing(16)
        .align_y(Alignment::Center);
    for (idx, label) in labels.iter().enumerate() {
        bar = bar.push(
            widget::radio(
                text::body(label.as_str()).size(13.0),
                idx,
                selected,
                &on_select,
            )
            .size(15.0)
            .spacing(6.0),
        );
    }
    bar.into()
}

fn status_row(state: &State) -> Element<'_, Message> {
    let trailing: Element<'_, Message> = if state.load_error.is_some() {
        text::body(crate::fl!("agent-status-load-error"))
            .size(13.0)
            .class(crate::theme::danger_text())
            .into()
    } else if let Some(status) = &state.status {
        let badge_label = if status.ready {
            if !status.provider.is_empty() && status.provider != "none" {
                if status.model.is_empty() {
                    format!(
                        "{} · {}",
                        crate::fl!("agent-status-ready"),
                        provider_name(&status.provider, state.modality)
                    )
                } else {
                    format!(
                        "{} · {} · {}",
                        crate::fl!("agent-status-ready"),
                        provider_name(&status.provider, state.modality),
                        status.model
                    )
                }
            } else {
                crate::fl!("agent-status-ready")
            }
        } else if state.modality == Modality::Decision && status.configured {
            crate::fl!("agent-decision-status-unavailable")
        } else {
            crate::fl!("agent-status-not-ready")
        };

        let dot = container(horizontal().width(Length::Fixed(7.0)))
            .width(Length::Fixed(7.0))
            .height(Length::Fixed(7.0))
            .class(crate::theme::status_dot(status.ready));

        row::with_capacity(2)
            .spacing(7)
            .align_y(Alignment::Center)
            .push(dot)
            .push(
                text::body(badge_label)
                    .size(13.0)
                    .class(crate::theme::secondary_text()),
            )
            .into()
    } else {
        text::body(crate::fl!("agent-status-loading"))
            .size(13.0)
            .class(crate::theme::secondary_text())
            .into()
    };

    form_row(crate::fl!("agent-status"), trailing)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Connection {
    Unconfigured,
    Unsaved,
    Untested,
    Testing,
    Connected,
    Failed,
}

fn connection(state: &State) -> Connection {
    if state.testing {
        return Connection::Testing;
    }
    if state.key_mode == KeyMode::ChatGpt && state.plan.model().is_none() {
        return Connection::Unconfigured;
    }
    if state.has_unsaved_changes() {
        return Connection::Unsaved;
    }
    match &state.last_test {
        Some(Ok(())) => Connection::Connected,
        Some(Err(_)) => Connection::Failed,
        None if state.status.as_ref().is_some_and(|s| s.ready) => Connection::Untested,
        None => Connection::Unconfigured,
    }
}

fn connection_row(state: &State) -> Element<'_, Message> {
    let result = connection(state);
    let label = match result {
        Connection::Unconfigured => crate::fl!("agent-status-not-ready"),
        Connection::Unsaved => crate::fl!("agent-test-unsaved"),
        Connection::Untested => crate::fl!("agent-connection-untested"),
        Connection::Testing => crate::fl!("agent-connection-testing"),
        Connection::Connected => crate::fl!("agent-connection-ok"),
        Connection::Failed => crate::fl!("agent-connection-failed"),
    };
    let dot = container(horizontal().width(Length::Fixed(7.0)))
        .width(Length::Fixed(7.0))
        .height(Length::Fixed(7.0))
        .class(crate::theme::status_dot(result == Connection::Connected));
    let caption = text::body(label).size(13.0).class(if result == Connection::Failed {
        crate::theme::danger_text()
    } else {
        crate::theme::secondary_text()
    });
    form_row(
        crate::fl!("agent-connection"),
        row::with_capacity(2).spacing(7).align_y(Alignment::Center)
            .push(dot).push(caption).into(),
    )
}

fn configuration_rows(state: &State) -> Vec<Element<'_, Message>> {
    let mut rows = provider_rows(state);
    if state.modality == Modality::Llm {
        rows.push(if state.load_error.is_some() || state.status.is_none() {
            status_row(state)
        } else {
            connection_row(state)
        });
    }
    rows
}

fn provider_rows(state: &State) -> Vec<Element<'_, Message>> {
    let mut rows: Vec<Element<'_, Message>> = Vec::with_capacity(8);
    if state.modality != Modality::Llm {
        rows.push(status_row(state));
    }

    let Some(providers) = &state.providers else {
        if state.load_error.is_none() {
            rows.push(
                text::body(crate::fl!("agent-providers-loading"))
                    .size(13.0)
                    .class(crate::theme::secondary_text())
                    .into(),
            );
        }
        return rows;
    };
    if providers.providers.is_empty() {
        rows.push(
            text::body(crate::fl!("agent-providers-empty"))
                .size(13.0)
                .class(crate::theme::secondary_text())
                .into(),
        );
        return rows;
    }

    let provider_control: Element<'_, Message> = if state.provider_labels.len() <= 3 {
        radio_picker(
            &state.provider_labels,
            state.provider_idx,
            Message::ProviderSelected,
        )
    } else {
        dropdown(
            &state.provider_labels,
            state.provider_idx,
            Message::ProviderSelected,
        )
        .padding([3, 6])
        .text_size(13.0)
        .into()
    };

    rows.push(form_row(crate::fl!("agent-provider"), provider_control));

    if let Some(provider) = state.selected_provider() {
        if !provider.available {
            if let Some(reason) = provider
                .unavailable_reason
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                rows.push(
                    text::caption(reason.to_string())
                        .class(crate::theme::danger_text())
                        .into(),
                );
            }
            return rows;
        }
        if state.key_mode == KeyMode::ChatGpt && state.supports_plan() {
            rows.push(authentication_row(state));
            rows.extend(plan_rows(&state.plan));
            if !state.plan.labels.is_empty() {
                rows.push(form_row(
                    crate::fl!("agent-plan-count", count = state.plan.labels.len().to_string()),
                    dropdown(&state.plan.labels, state.plan.selected, Message::PlanModel)
                        .padding([3, 6]).text_size(13.0).into(),
                ));
            }
            return rows;
        }
        let mut credentials = Vec::new();
        if provider.is_oauth_device() {
            credentials.push(oauth_credential_view(state));
        } else if provider.needs_credential {
            credentials.push(authentication_row(state));
            if state.shows_chatgpt_account() {
                credentials.push(chatgpt_account_view(&state.chatgpt.account));
            }

            match state.key_mode {
                KeyMode::Stored => {
                    let placeholder = if state.has_saved_key() { "••••••••" } else { "" };
                    let secret_input = crate::widget::text_field(placeholder, &state.api_key_input)
                        .password()
                        .on_input(Message::ApiKeyInput)
                        .width(Length::Fixed(CONTROL_WIDTH));
                    credentials.push(form_row(
                        crate::fl!("agent-key-input"),
                        secret_input.apply(Element::from),
                    ));
                }
                KeyMode::EnvVar => {
                    let env_input =
                        crate::widget::text_field(provider.default_env.as_str(), &state.env_var_input)
                            .on_input(Message::EnvVarInput)
                            .width(Length::Fixed(CONTROL_WIDTH));
                    credentials.push(form_row(
                        crate::fl!("agent-key-env"),
                        env_input.apply(Element::from),
                    ));
                }
                KeyMode::NotRequired | KeyMode::ChatGpt => {}
            }
        }

        if state.modality == Modality::Llm {
            rows.append(&mut credentials);
        }
        let is_local = state.is_local_provider_selected();
        let dropdown_visible = if provider.is_oauth_device() {
            state.is_signed_in_to_selected_provider() && !state.live_models.is_empty()
        } else if is_local {
            provider.models.len() > 1
        } else {
            !provider.models.is_empty()
        };
        if dropdown_visible {
            let selected_dropdown_idx = if state.custom_model_active && !provider.is_oauth_device()
            {
                Some(provider.models.len())
            } else {
                state.model_idx
            };
            let model_dropdown = dropdown(
                &state.model_labels,
                selected_dropdown_idx,
                Message::ModelSelected,
            )
            .padding([3, 6])
            .text_size(13.0);
            rows.push(form_row(
                crate::fl!("agent-model"),
                model_dropdown.apply(Element::from),
            ));
        }

        let show_custom_input = !provider.is_oauth_device()
            && !is_local
            && (provider.models.is_empty() || state.custom_model_active);
        if show_custom_input {
            let placeholder = if provider.default_model.is_empty() {
                String::new()
            } else {
                provider.default_model.clone()
            };
            let custom_input = crate::widget::text_field(placeholder, state.custom_model.as_str())
                .on_input(Message::CustomModelInput)
                .width(Length::Fixed(CONTROL_WIDTH));
            rows.push(form_row(
                crate::fl!("agent-model-custom"),
                custom_input.apply(Element::from),
            ));
        }

        if is_local {
            let model_id = state.selected_model_name();
            if let Some(row) = state.local_models.inline_row(&model_id) {
                rows.push(row.map(Message::LocalModel));
            }
        }

        rows.append(&mut credentials);
        for field in &provider.extra_fields {
            let value = state
                .extra_field_values
                .get(&field.key)
                .map(String::as_str)
                .unwrap_or("");
            let label = if field.label.is_empty() {
                field.key.clone()
            } else if field.required {
                format!("{} *", field.label)
            } else {
                field.label.clone()
            };
            let key_for_msg = field.key.clone();
            let on_input = move |v: String| Message::ExtraFieldInput(key_for_msg.clone(), v);
            let mut input = crate::widget::text_field(field.placeholder.as_str(), value)
                .on_input(on_input)
                .width(Length::Fixed(CONTROL_WIDTH));
            if field.secret {
                input = input.password();
            }
            rows.push(form_row(label, input.apply(Element::from)));
        }
    }

    rows
}

fn authentication_row(state: &State) -> Element<'_, Message> {
    let (label, labels, modes) = if state.supports_plan() {
        (crate::fl!("agent-authentication"), &state.plan_mode_labels[..], &KeyMode::PICKER[..])
    } else {
        (crate::fl!("agent-key-mode"), &state.mode_labels[..], &KeyMode::PICKER[1..])
    };
    let selected = modes.iter().position(|mode| *mode == state.key_mode);
    form_row(label, radio_picker(labels, selected, move |idx| {
        Message::KeyModeSelected(modes[idx])
    }))
}

fn plan_rows(plan: &chatgpt::Plan) -> Vec<Element<'_, Message>> {
    use chatgpt::Action;
    let mut rows = Vec::new();
    let status = match (&plan.pending, &plan.account) {
        (Some(Action::Login), _) => crate::fl!("agent-plan-browser"),
        (Some(_), _) | (_, Account::Checking) => crate::fl!("agent-chatgpt-checking"),
        (_, Account::SignedIn(Some(email))) => email.clone(),
        (_, Account::SignedIn(None)) => crate::fl!("agent-plan-active"),
        (_, Account::SignedOut) => crate::fl!("agent-plan-signed-out"),
        _ => crate::fl!("agent-plan-error"),
    };
    rows.push(form_row(crate::fl!("agent-plan-account"), text::body(status).size(13.0).into()));
    if plan.pending.is_none() {
        let refresh = crate::widget::standard_button(crate::fl!("yuos-settings-refresh"))
            .on_press(Message::PlanAction(Action::Refresh));
        if matches!(plan.account, Account::SignedIn(_)) {
            let usage = crate::widget::standard_button(crate::fl!("agent-plan-usage"))
                .on_press(Message::ManageUsage);
            let logout = crate::widget::standard_button(crate::fl!("agent-oauth-sign-out"))
                .on_press(Message::PlanAction(Action::Logout));
            rows.push(form_row(crate::fl!("agent-plan-signed-in"),
                row::with_capacity(3).spacing(6).push(usage).push(refresh).push(logout).into()));
            if plan.selected.is_none() {
                rows.push(crate::widget::notice(crate::fl!("agent-plan-select")));
            }
        } else {
            let login = crate::widget::suggested_button(crate::fl!("agent-plan-login"))
                .on_press(Message::PlanAction(Action::Login));
            rows.push(crate::widget::button_bar([refresh.into(), login.into()]));
        }
        if plan.unconfirmed {
            rows.push(crate::widget::notice(crate::fl!("agent-plan-revoke")));
        }
    }
    rows
}

fn chatgpt_account_view(account: &Account) -> Element<'_, Message> {
    let status = match account {
        Account::Checking => crate::fl!("agent-chatgpt-checking"),
        Account::SignedIn(Some(email)) => crate::fl!("agent-chatgpt-email", email = email.as_str()),
        Account::SignedIn(None) => crate::fl!("agent-chatgpt-signed-in"),
        Account::SignedOut => crate::fl!("agent-chatgpt-signed-out"),
        Account::OtherAuth => crate::fl!("agent-chatgpt-other-auth"),
        Account::NotInstalled => crate::fl!("agent-chatgpt-not-installed"),
        Account::Unavailable => crate::fl!("agent-chatgpt-unavailable"),
    };
    let refresh = crate::widget::standard_button(crate::fl!("yuos-settings-refresh"))
        .on_press_maybe((*account != Account::Checking).then_some(Message::RefreshChatgpt));
    let details = column::with_capacity(2)
        .spacing(4)
        .width(Length::Fill)
        .push(text::body(status).size(13.0))
        .push(
            text::caption(crate::fl!("agent-chatgpt-key-hint"))
                .class(crate::theme::secondary_text()),
        );
    row::with_capacity(2)
        .spacing(16)
        .align_y(Alignment::Center)
        .push(details)
        .push(refresh)
        .into()
}

fn oauth_credential_view(state: &State) -> Element<'_, Message> {
    let mut inner = column::with_capacity(3).spacing(8);

    if state.is_signed_in_to_selected_provider() {
        let sign_out_btn = crate::widget::standard_button(crate::fl!("agent-oauth-sign-out"))
            .on_press_maybe((!state.busy).then_some(Message::OauthSignOut));
        let pane = row::with_capacity(2)
            .spacing(12)
            .align_y(Alignment::Center)
            .push(
                text::caption(crate::fl!("agent-oauth-signed-in"))
                    .class(crate::theme::secondary_text()),
            )
            .push(sign_out_btn);
        inner = inner.push(form_row(crate::fl!("agent-key-mode"), Element::from(pane)));
    } else if let Some(device) = &state.oauth_device {
        let cancel_btn = crate::widget::destructive_button(crate::fl!("agent-oauth-cancel"))
            .on_press(Message::OauthCancel);
        let copy_btn = crate::widget::icon_action(if device.copied {
            crate::widget::icons::CHECK
        } else {
            crate::widget::icons::COPY
        })
        .tooltip(if device.copied {
            crate::fl!("copied-to-clipboard")
        } else {
            crate::fl!("copy-to-clipboard")
        })
        .on_press(Message::OauthCopyCode);
        let code = row::with_capacity(2)
            .spacing(4)
            .align_y(Alignment::Center)
            .push(text::heading(device.user_code.clone()))
            .push(copy_btn);
        let pane = row::with_capacity(2)
            .spacing(12)
            .align_y(Alignment::Center)
            .push(code)
            .push(cancel_btn);
        inner = inner.push(form_row(
            crate::fl!("agent-oauth-user-code"),
            Element::from(pane),
        ));
    } else {
        let sign_in_btn = crate::widget::suggested_button(crate::fl!("agent-oauth-sign-in"))
            .on_press_maybe(
                (!state.busy && !state.oauth_polling).then_some(Message::OauthSignIn),
            );
        inner = inner.push(form_row(crate::fl!("agent-key-mode"), sign_in_btn.into()));
    }

    if state.oauth_error.is_some() {
        inner = inner.push(crate::widget::notice(crate::fl!("agent-oauth-failed")));
    }

    inner.into()
}

fn actions_view(state: &State) -> Element<'_, Message> {
    let provider_unavailable = state.selected_provider().is_some_and(|p| !p.available);
    let local_missing = state.is_local_provider_selected()
        && state.local_models.model(&state.selected_model_name()).is_some()
        && !state
            .local_models
            .is_model_installed(&state.selected_model_name());
    let blocked = provider_unavailable || local_missing
        || (state.key_mode == KeyMode::ChatGpt && (state.plan.pending.is_some() || state.plan.model().is_none()));

    let can_test = !state.busy && !blocked && (state.modality != Modality::Llm
        || matches!(connection(state), Connection::Untested | Connection::Connected | Connection::Failed));
    let buttons = crate::widget::button_bar([
        crate::widget::destructive_button(crate::fl!("agent-reset"))
            .on_press_maybe((!state.busy).then_some(Message::Reset))
            .into(),
        crate::widget::standard_button(crate::fl!("agent-test"))
            .on_press_maybe(can_test.then_some(Message::Test))
            .into(),
        crate::widget::suggested_button(crate::fl!("agent-save"))
            .on_press_maybe((!state.busy && !blocked).then_some(Message::Save))
            .into(),
    ]);

    let mut col = column::with_capacity(3).spacing(12).push(buttons);

    if let Some(result) = &state.last_apply {
        col = col.push(match result {
            Ok(_) => crate::widget::done(crate::fl!("agent-apply-ok")),
            Err(message) => crate::widget::notice(message),
        });
    }

    if let Some(result) = state.last_test.as_ref().filter(|r| r.is_err() || state.modality != Modality::Llm) {
        col = col.push(match result {
            Ok(()) => crate::widget::done(crate::fl!("agent-test-ok")),
            Err(message) => crate::widget::notice(message),
        });
    }

    col.width(Length::Fill).into()
}

#[cfg(test)]
mod chatgpt_tests {
    use super::*;

    fn wrap(message: Message) -> pages::Message {
        pages::Message::Agent(Modality::Llm, message)
    }

    #[test]
    fn chatgpt_identity_does_not_authorize_models_or_replace_edits() {
        let mut state = State::new(Modality::Llm);
        let providers = serde_json::from_str(
            r#"{"providers":[{"name":"openai","needs_credential":true},{"name":"azure"}]}"#,
        )
        .unwrap();
        let initial = state.update(
            Message::LoadDone(Loaded {
                providers: Ok(providers),
                status: Ok(Status {
                    provider: "openai".into(),
                    ..Default::default()
                }),
            }),
            wrap,
        );
        assert!(state.shows_chatgpt_account());
        assert_eq!(initial.units(), 1);
        let generation = state.chatgpt.reset();
        let _ = state.update(
            Message::ChatgptLoaded(generation, Account::SignedIn(None)),
            wrap,
        );
        assert_eq!(state.chatgpt.account, Account::SignedIn(None));
        assert!(state.is_missing_key());
        assert!(!state.is_signed_in_to_selected_provider());
        assert!(!state.status.as_ref().unwrap().ready);

        state.key_mode = KeyMode::EnvVar;
        state.env_var_input = "CUSTOM_KEY".into();
        assert_eq!(state.update(Message::RefreshChatgpt, wrap).units(), 1);
        assert_eq!(state.update(Message::RefreshChatgpt, wrap).units(), 0);
        assert_eq!(state.chatgpt.account, Account::Checking);
        assert_eq!(state.env_var_input, "CUSTOM_KEY");
        assert_eq!(state.key_mode, KeyMode::EnvVar);

        assert_eq!(state.update(Message::ProviderSelected(1), wrap).units(), 0);
        assert!(!state.shows_chatgpt_account());
        assert_eq!(state.update(Message::ProviderSelected(0), wrap).units(), 1);
        assert!(state.shows_chatgpt_account());
        state.modality = Modality::Tts;
        assert!(!state.shows_chatgpt_account());
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    fn wrap(message: Message) -> pages::Message {
        pages::Message::Agent(Modality::Llm, message)
    }

    fn open(status: Status) -> State {
        let mut state = State::new(Modality::Llm);
        let providers = serde_json::from_str(
            r#"{"providers":[{"name":"openai","chatgpt_plan":true,"needs_credential":true}]}"#,
        ).unwrap();
        let _ = state.update(Message::LoadDone(Loaded {
            providers: Ok(providers),
            status: Ok(status),
        }), wrap);
        state
    }

    fn signed_in(generation: u64) -> Message {
        Message::PlanLoaded(generation, chatgpt::ReportResult {
            account: Account::SignedIn(Some("test@example.org".into())),
            models: vec![chatgpt::Model { name: "slug".into(), label: "Available".into() }],
            unconfirmed: false,
        })
    }

    #[test]
    fn grant_before_first_save_displays_account_and_catalog_without_writing() {
        let mut state = open(Status::default());
        assert_eq!(state.plan.pending, Some(chatgpt::Action::Refresh));
        let _ = state.update(signed_in(state.plan.generation), wrap);
        assert_eq!(state.key_mode, KeyMode::ChatGpt);
        assert_eq!(state.plan.labels, ["Available"]);
        assert_eq!(connection(&state), Connection::Unsaved);
        assert!(matches!(state.plan.account, Account::SignedIn(Some(_))));
        assert_eq!(state.build_apply_args().unwrap().model, "slug");
        assert!(state.has_unsaved_changes());
        assert!(!state.status.unwrap().ready);
    }

    #[test]
    fn discovery_preserves_existing_provider_and_in_flight_edits() {
        let saved = open(Status { provider: "openai".into(), ..Default::default() });
        assert!(saved.plan.pending.is_none());
        for edit in [Message::ApiKeyInput("draft".into()), Message::KeyModeSelected(KeyMode::EnvVar)] {
            let mut state = open(Status::default());
            let generation = state.plan.generation;
            let _ = state.update(edit, wrap);
            let _ = state.update(signed_in(generation), wrap);
            assert_ne!(state.key_mode, KeyMode::ChatGpt);
            assert!(state.plan.models.is_empty());
        }
    }

    #[test]
    fn connection_tracks_only_the_current_selection() {
        let mut state = open(Status {
            provider: "chatgpt".into(), model: "slug".into(), ready: true, ..Default::default()
        });
        let _ = state.update(signed_in(state.plan.generation), wrap);
        assert_eq!(connection(&state), Connection::Untested);
        let _ = state.update(Message::Test, wrap);
        assert_eq!(connection(&state), Connection::Testing);
        let reply = serde_json::from_str(r#"{"ok":true,"attempted":true}"#).unwrap();
        let _ = state.update(Message::Tested(Ok(reply)), wrap);
        assert_eq!(connection(&state), Connection::Connected);
        let _ = state.update(Message::Test, wrap);
        assert_eq!(connection(&state), Connection::Testing);
        let _ = state.update(Message::KeyModeSelected(KeyMode::EnvVar), wrap);
        let _ = state.update(Message::Tested(Err("late".into())), wrap);
        assert!(state.last_test.is_none());
        assert_eq!(connection(&state), Connection::Unsaved);
    }

    #[test]
    fn changing_the_model_clears_the_saved_banner() {
        let mut state = open(Status {
            provider: "chatgpt".into(), model: "slug".into(), ready: true, ..Default::default()
        });
        let _ = state.update(signed_in(state.plan.generation), wrap);
        state.plan.models.push(chatgpt::Model { name: "next".into(), label: "Next".into() });
        state.last_apply = Some(Ok(serde_json::from_str(r#"{"ok":true}"#).unwrap()));
        let _ = state.update(Message::PlanModel(1), wrap);
        assert!(state.last_apply.is_none());
        assert_eq!(connection(&state), Connection::Unsaved);
        assert_eq!(state.build_apply_args().unwrap().model, "next");
    }

    #[test]
    fn plan_saves_slug_without_key_or_endpoint() {
        let mut state = State::new(Modality::Llm);
        state.providers = Some(serde_json::from_str(
            r#"{"providers":[{"name":"openai","chatgpt_plan":true,"needs_credential":true}]}"#,
        ).unwrap());
        state.status = Some(Status { provider: "chatgpt".into(), model: "selected".into(), ..Default::default() });
        state.seed_from_loaded();
        assert_eq!(state.key_mode, KeyMode::ChatGpt);
        assert!(state.build_apply_args().is_none());
        state.plan.models.push(chatgpt::Model { name: "selected".into(), label: "Display".into() });
        state.plan.selected = Some(0);
        state.api_key_input = "unused".into();
        state.extra_field_values.insert("base_url".into(), "https://example.org".into());
        let args = state.build_apply_args().unwrap();
        assert_eq!(args.provider, "chatgpt");
        assert_eq!(args.model, "selected");
        assert!(matches!(args.credential, CredentialArg::None));
        assert!(args.extras.is_empty());
        assert!(!state.has_unsaved_changes());
        state.key_mode = KeyMode::Stored;
        assert!(state.has_unsaved_changes());
    }
}
