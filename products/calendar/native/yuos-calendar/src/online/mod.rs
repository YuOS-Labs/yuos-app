//! Calendars kept online: Google, Outlook, CalDAV servers and addresses to follow.

mod caldav;
mod feed;
mod google;
mod outlook;

use std::{
    collections::HashSet,
    fs::File,
    process::{Command, Stdio},
    sync::LazyLock,
    thread,
    time::Duration,
};

use serde::Deserialize;
use serde_json::{Value, json};
use ureq::{
    Agent,
    http::Request,
    tls::{RootCerts, TlsConfig},
};
use url::Url;
use yuos_sdk::{app, i18n::localized};

use crate::{
    model::{Account, Calendar, Event, Result, known_id, new_id, text},
    store::{Series, Store},
    time::{self, When},
};

/// What to tell the provider about a series.
pub enum Act {
    Save,
    /// The changed occurrence at this place in the series.
    SaveOccurrence(usize),
    Skip(When),
    Remove,
    Respond(String),
}

/// A calendar an account has.
#[derive(Default)]
struct Found {
    remote: String,
    name: String,
    color: String,
    writable: bool,
    /// The owner doesn't look at it there either.
    hidden: bool,
}

/// What changed in a calendar since the last look.
#[derive(Default)]
struct Pulled {
    /// Where to go on next time.
    token: String,
    /// Whether this is everything, so what isn't here is gone.
    whole: bool,
    series: Vec<Series>,
    gone: Vec<String>,
}

fn account(store: &Store, calendar: &Calendar) -> Result<Option<Account>> {
    Ok(store.accounts()?.into_iter().find(|account| account.id == calendar.account))
}

/// Tells the provider first, so what is stored is what it accepted.
pub fn push(store: &Store, calendar: &Calendar, act: &Act, series: &mut Series, email_guests: bool) -> Result<()> {
    let Some(account) = account(store, calendar)? else { return Ok(()) };
    match account.provider.as_str() {
        "google" => google::push(store, calendar, act, series, email_guests),
        "outlook" => outlook::push(store, calendar, act, series),
        "caldav" => caldav::push(calendar, &account, act, series),
        _ => Ok(()),
    }
}

/// Changes a whole series that is stored occurrence by occurrence, then reads its occurrences again.
pub fn push_listed(store: &Store, calendar: &Calendar, act: &Act, old: &Event, new: &Event) -> Result<()> {
    outlook::push_series(act, old, new)?;
    pull(store, &calendar.id)
}

/// Outlook spells out every occurrence of a new series itself.
pub fn read_back(store: &Store, calendar: &Calendar, event: &Event) -> Result<()> {
    let outlook = account(store, calendar)?.is_some_and(|account| account.provider == "outlook");
    if outlook && !event.repeat.is_empty() { pull(store, &calendar.id) } else { Ok(()) }
}

/// Reads what changed in one calendar.
fn pull(store: &Store, id: &str) -> Result<()> {
    let version = store.version()?;
    let known = store.event_ids(id)?;
    let calendar = store.calendar(id)?;
    let Some(account) = account(store, &calendar)? else { return Ok(()) };
    let pulled = match account.provider.as_str() {
        "google" => google::pull(store, &calendar),
        "outlook" => outlook::pull(store, &calendar, &account),
        "caldav" => caldav::pull(store, &calendar, &account),
        _ => feed::pull(&calendar, &account),
    }?;
    let mut kept = HashSet::new();
    let (mut new, mut gone) = (Vec::new(), Vec::new());
    for Series { event, changed } in pulled.series {
        let old = store.find_remote(id, &event.remote)?;
        let event = Event {
            id: old.as_ref().map_or_else(|| known_id(id, &event.remote), |old| old.id.clone()),
            calendar: id.into(),
            links: old.as_ref().map(|old| old.links.clone()).unwrap_or_default(),
            ..event
        };
        let changed: Vec<_> = changed
            .into_iter()
            .map(|one| Event {
                id: known_id(&event.id, &one.occurrence.unwrap_or(one.start).to_string()),
                calendar: id.into(),
                series: event.id.clone(),
                ..one
            })
            .collect();
        kept.insert(event.id.clone());
        // Some servers say it changed just now, every time.
        let same = |a: &Event, b: &Event| Event { updated: b.updated, ..a.clone() } == *b;
        let known = store.changed(&event.id)?;
        let changes = changed.len() != known.len() || !changed.iter().zip(&known).all(|(a, b)| same(a, b));
        if changes || !old.is_some_and(|old| same(&event, &old)) {
            new.push(Series { event, changed });
        }
    }
    if pulled.whole {
        gone.extend(known.into_iter().filter(|event| !kept.contains(event)));
    }
    for remote in pulled.gone {
        gone.extend(store.find_remote(id, &remote)?.map(|event| event.id));
    }
    let next = |store: &Store| store.put_calendar(&Calendar { token: pulled.token.clone(), ..store.calendar(id)? });
    if new.is_empty() && gone.is_empty() {
        return next(store);
    }
    let outdated = store.change(|store| {
        gone.iter().try_for_each(|event| store.remove_event(event))?;
        new.iter().try_for_each(|series| store.put_series(series))?;
        next(store)?;
        Ok(store.version()? != version)
    })?;
    // What was changed here while this was on its way is there by now.
    if outdated { pull(store, id) } else { Ok(()) }
}

/// Holds off every other sync until it is dropped.
fn turn() -> Result<File> {
    let turn = File::create(app::data_dir().map_err(text)?.join("sync.lock")).map_err(text)?;
    turn.lock().map_err(text)?;
    Ok(turn)
}

/// Brings every account up to date, one process at a time.
pub fn sync(store: &Store) -> Result<()> {
    let _turn = turn()?;
    for account in store.accounts()? {
        let trouble = sync_account(store, &account).err().unwrap_or_default();
        if trouble != account.trouble {
            store.change(|store| store.put_account(&Account { trouble, ..account }))?;
        }
    }
    Ok(())
}

fn sync_account(store: &Store, account: &Account) -> Result<()> {
    let found = match account.provider.as_str() {
        "google" => google::calendars()?,
        "outlook" => outlook::calendars()?,
        "caldav" => caldav::calendars(account)?,
        _ => vec![Found { remote: account.url.clone(), name: account.name.clone(), ..Found::default() }],
    };
    let own: Vec<_> = store.calendars()?.into_iter().filter(|calendar| calendar.account == account.id).collect();
    let mut changes = Vec::new();
    for found in &found {
        let old = own.iter().find(|calendar| calendar.remote == found.remote);
        let mut calendar = old.cloned().unwrap_or_else(|| Calendar {
            id: known_id(&account.id, &found.remote),
            color: if found.color.is_empty() { "#12a594".into() } else { found.color.clone() },
            visible: !found.hidden,
            account: account.id.clone(),
            remote: found.remote.clone(),
            ..Calendar::default()
        });
        if !found.name.is_empty() {
            calendar.name = found.name.clone();
        }
        calendar.writable = found.writable;
        if old != Some(&calendar) {
            changes.push(calendar);
        }
    }
    let gone: Vec<_> =
        own.iter().filter(|calendar| !found.iter().any(|found| found.remote == calendar.remote)).collect();
    if !changes.is_empty() || !gone.is_empty() {
        store.change(|store| {
            gone.iter().try_for_each(|calendar| store.remove_calendar(&calendar.id))?;
            changes.iter().try_for_each(|calendar| store.put_calendar(calendar))
        })?;
    }
    for calendar in store.calendars()?.iter().filter(|calendar| calendar.account == account.id) {
        pull(store, &calendar.id)?;
    }
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct NewAccount {
    provider: String,
    url: String,
    user: String,
    password: String,
}

/// Adds an account. Google and Outlook may need the owner to sign in first, which goes on by itself.
pub fn add(store: &Store, new: NewAccount) -> Result<Value> {
    let account = match new.provider.as_str() {
        "google" | "outlook" => {
            if token(&new.provider).is_err() {
                let provider = new.provider.clone();
                let begun = json!({ "provider": provider, "until": time::now() + chrono::Duration::seconds(SIGN_IN + 30) });
                store.change(|store| store.set_state("sign_in", &begun))?;
                thread::spawn(move || {
                    let error = sign_in(&provider).and_then(|()| finish(&Store::open()?, signed_in(&provider)?));
                    let state = error.err().map(|error| json!({ "provider": provider, "error": error }));
                    let _ = Store::open().and_then(|store| store.change(|store| store.set_state("sign_in", &state)));
                });
                return Ok(json!({ "signing_in": true }));
            }
            signed_in(&new.provider)?
        }
        "caldav" => {
            let mut account =
                Account { id: new_id(), provider: new.provider, name: new.user, url: new.url, ..Account::default() };
            account.url = caldav::discover(&account, &new.password)?;
            app::store_secret(&account.id, &new.password).map_err(text)?;
            account
        }
        _ => {
            let url = new.url.trim().replacen("webcal://", "https://", 1);
            let name = feed::name(&url)?;
            Account { id: known_id("feed", &url), provider: "feed".into(), name, url, ..Account::default() }
        }
    };
    let id = account.id.clone();
    finish(store, account)?;
    let account = store.accounts()?.into_iter().find(|account| account.id == id);
    Ok(json!({ "account": account.as_ref().map(view) }))
}

/// An account without its address, which can be a secret of its own.
pub fn view(account: &Account) -> Value {
    json!({ "id": account.id, "provider": account.provider, "name": account.name, "trouble": account.trouble })
}

/// The sign-in that goes on, or why the last one failed.
pub fn signing_in(store: &Store) -> Result<Option<Value>> {
    let state = store.state::<Value>("sign_in")?.filter(Value::is_object);
    // Calendar may have been closed in the middle of it.
    Ok(state.filter(|state| {
        let until = state["until"].as_str().and_then(|until| When::parse(until, time::local()).ok());
        until.is_none_or(|until| until.moment() > time::now())
    }))
}

fn finish(store: &Store, account: Account) -> Result<()> {
    store.change(|store| store.put_account(&account))?;
    sync(store)
}

/// The OS keeps one sign-in for each provider.
fn signed_in(provider: &str) -> Result<Account> {
    let name = if provider == "google" { google::owner() } else { outlook::owner() }?;
    Ok(Account { id: provider.into(), provider: provider.into(), name, ..Account::default() })
}

pub fn remove(store: &Store, id: &str) -> Result<()> {
    let _turn = turn()?;
    let account = store.accounts()?.into_iter().find(|account| account.id == id);
    if account.is_some_and(|account| account.provider == "caldav") {
        app::revoke_secret(id).map_err(text)?;
    }
    store.change(|store| store.remove_account(id))
}

/// How many seconds the owner has to sign in.
const SIGN_IN: i64 = 180;

/// The OS signs in through the browser and keeps the token fresh.
fn sign_in(provider: &str) -> Result<()> {
    let provider = if provider == "outlook" { "microsoft" } else { provider };
    let mut command = Command::new(std::env::var_os("YUOS_KERNEL_BIN").unwrap_or_else(|| "yu".into()));
    command.args(["credential", "oauth-login", provider, "--namespace", "default", "--timeout", &SIGN_IN.to_string()]);
    // It is the owner who signs in, not this App.
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if name.starts_with("YUOS_APP_") || name == "YUOS_SESSION" || name == "YUOS_COMMAND" {
            command.env_remove(name);
        }
    }
    let output = command.stdin(Stdio::null()).output().map_err(text)?;
    if output.status.success() {
        return Ok(());
    }
    let said: Option<Value> =
        [&output.stdout, &output.stderr].into_iter().find_map(|output| serde_json::from_slice(output).ok());
    Err(said
        .and_then(|said| said["error"].as_str().map(Into::into))
        .unwrap_or_else(|| localized("Signing in didn't finish.").into()))
}

fn token(provider: &str) -> Result<String> {
    let name = if provider == "google" { "GOOGLE_ACCESS_TOKEN" } else { "MICROSOFT_ACCESS_TOKEN" };
    app::secret(name, "default")
        .ok()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| localized("Sign in again to go on syncing.").into())
}

struct Reply {
    status: u16,
    etag: String,
    text: String,
    /// The address that answered, after redirects.
    url: String,
}

impl Reply {
    fn json(&self) -> Result<Value> {
        serde_json::from_str(&self.text).map_err(text)
    }
}

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    Agent::config_builder()
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent("YuOS-Calendar/1.0")
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .new_agent()
});

fn send(method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<Reply> {
    let mut url = Url::parse(url).map_err(|_| localized!("{url} isn't a web address.", url = url))?;
    for _ in 0..6 {
        let mut request = Request::builder().method(method).uri(url.as_str());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let sent = match body {
            Some(body) => AGENT.run(request.body(body.to_owned()).map_err(text)?),
            None => AGENT.run(request.body(()).map_err(text)?),
        };
        let host = url.host_str().unwrap_or_default().to_owned();
        let failed = |error: ureq::Error| {
            eprintln!("yuos-calendar: {method} {host}: {error}");
            localized!("Couldn't reach {host}.", host = host)
        };
        let mut reply = sent.map_err(failed)?;
        let header = |name: &str| reply.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
        let status = reply.status().as_u16();
        if let (301 | 302 | 303 | 307 | 308, Some(next)) = (status, header("location")) {
            let next = url.join(&next).map_err(text)?;
            if url.scheme() == "https" && next.scheme() != "https" {
                break;
            }
            url = next;
            continue;
        }
        let etag = header("etag").unwrap_or_default();
        let text = reply.body_mut().with_config().limit(64 << 20).lossy_utf8(true).read_to_string().map_err(failed)?;
        return Ok(Reply { status, etag, text, url: url.into() });
    }
    Err(localized!("{url} leads nowhere.", url = url))
}

/// Where a service is; a debug build can be pointed at a stand-in.
fn service(name: &str, url: &str) -> String {
    let stand_in = std::env::var(format!("YUOS_DEV_{name}_URL")).ok().filter(|_| cfg!(debug_assertions));
    stand_in.unwrap_or_else(|| url.into())
}

/// Calls a JSON API with the owner's sign-in, and gives back a refusal as the provider words it.
fn api(provider: &str, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<Reply> {
    let bearer = format!("Bearer {}", token(provider)?);
    let mut all = vec![("Authorization", bearer.as_str()), ("Content-Type", "application/json")];
    all.extend(headers);
    send(method, url, &all, body.map(Value::to_string).as_deref())
}

fn accepted(reply: Reply) -> Result<Reply> {
    match reply.status {
        200..=299 => Ok(reply),
        401 => Err(localized("Sign in again to go on syncing.").into()),
        404 | 410 => Err(localized("That event no longer exists.").into()),
        status => {
            let said = reply.json().unwrap_or_default();
            let message = said["error"]["message"].as_str().unwrap_or_default().trim();
            Err(if message.is_empty() {
                localized!("The calendar service refused this ({status}).", status = status)
            } else {
                message.into()
            })
        }
    }
}

/// The parts of `new` that differ from `old`.
fn difference(old: &Value, new: Value) -> Value {
    let Value::Object(new) = new else { return new };
    new.into_iter().filter(|(name, value)| old[name] != *value).collect::<serde_json::Map<_, _>>().into()
}

/// A path segment.
fn segment(text: &str) -> String {
    let mut url = Url::parse("https://localhost/").expect("a fixed address");
    url.path_segments_mut().expect("a web address").push(text);
    url.path()[1..].replace('+', "%2B").replace('@', "%40").replace('=', "%3D")
}
