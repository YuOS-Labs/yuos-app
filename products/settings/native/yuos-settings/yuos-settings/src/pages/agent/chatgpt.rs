// SPDX-License-Identifier: GPL-3.0-only

//! Read-only account information. This never satisfies the provider's API key requirement.
use std::{fmt, process::Stdio, time::Duration};

use serde::Deserialize;
use tokio::{process::Command, time::timeout};

const HELPER: &str = "/usr/local/bin/yuos-openai-account";

#[derive(Clone, Default, PartialEq, Eq)]
pub enum Account {
    #[default]
    Checking,
    SignedIn(Option<String>),
    SignedOut,
    OtherAuth,
    NotInstalled,
    Unavailable,
}

// Messages and page state derive Debug. Keep the email out of diagnostics.
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Checking => "Checking",
            Self::SignedIn(_) => "SignedIn",
            Self::SignedOut => "SignedOut",
            Self::OtherAuth => "OtherAuth",
            Self::NotInstalled => "NotInstalled",
            Self::Unavailable => "Unavailable",
        })
    }
}

#[derive(Deserialize)]
struct Report {
    status: String,
    email: Option<String>,
}

fn parse(success: bool, stdout: &[u8]) -> Account {
    let Ok(report) = serde_json::from_slice::<Report>(stdout) else {
        return Account::Unavailable;
    };
    match report.status.as_str() {
        // The helper exits with code 1 when Codex isn't installed.
        "not_installed" => Account::NotInstalled,
        "signed_in" if success => Account::SignedIn(report.email.filter(|email| {
            !email.trim().is_empty() && email.len() <= 320 && !email.chars().any(char::is_control)
        })),
        "signed_out" if success => Account::SignedOut,
        "other_auth" if success => Account::OtherAuth,
        _ => Account::Unavailable,
    }
}

pub async fn read() -> Account {
    read_from(HELPER).await
}

async fn read_from(helper: &str) -> Account {
    let mut command = Command::new(helper);
    command
        .arg("--show-email")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    match timeout(Duration::from_secs(8), command.output()).await {
        Ok(Ok(output)) => parse(output.status.success(), &output.stdout),
        _ => Account::Unavailable,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Probe {
    generation: u64,
    pub account: Account,
}

impl Probe {
    pub fn reset(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.account = Account::Checking;
        self.generation
    }

    pub fn finish(&mut self, generation: u64, account: Account) {
        if self.generation == generation {
            self.account = account;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_in_with_or_without_email() {
        let account = parse(true, br#"{"status":"signed_in","email":"a@example.org"}"#);
        assert_eq!(account, Account::SignedIn(Some("a@example.org".into())));
        assert!(!format!("{account:?}").contains("example.org"));
        for body in [
            r#"{"status":"signed_in"}"#,
            r#"{"status":"signed_in","email":null}"#,
            r#"{"status":"signed_in","email":"a\nb"}"#,
        ] {
            assert_eq!(parse(true, body.as_bytes()), Account::SignedIn(None));
        }
    }

    #[test]
    fn handles_other_modes_and_failures() {
        assert_eq!(
            parse(true, br#"{"status":"signed_out"}"#),
            Account::SignedOut
        );
        assert_eq!(
            parse(true, br#"{"status":"other_auth"}"#),
            Account::OtherAuth
        );
        assert_eq!(
            parse(false, br#"{"status":"not_installed"}"#),
            Account::NotInstalled
        );
        assert_eq!(
            parse(false, br#"{"status":"signed_in"}"#),
            Account::Unavailable
        );
        assert_eq!(
            parse(true, br#"{"status":"unknown"}"#),
            Account::Unavailable
        );
        assert_eq!(parse(true, b"broken"), Account::Unavailable);
    }

    #[test]
    fn late_reply_cannot_restore_previous_account() {
        let mut probe = Probe::default();
        let first = probe.reset();
        let next = probe.reset();
        probe.finish(next, Account::SignedOut);
        probe.finish(first, Account::SignedIn(None));
        assert_eq!(probe.account, Account::SignedOut);
        probe.reset();
        assert_eq!(probe.account, Account::Checking);
    }
}
