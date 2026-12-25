//! CalDAV servers, such as iCloud, Fastmail and Nextcloud.

use base64::{Engine, engine::general_purpose::STANDARD};
use roxmltree::{Document, Node};
use url::Url;
use yuos_sdk::{app, i18n::localized};

use super::{Act, Found, Pulled, Reply, send};
use crate::{
    ics::{self, Component},
    model::{APP_ID, Account, Calendar, Event, Guest, Result, text},
    store::{Series, Store},
};

fn authorization(user: &str, password: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
}

fn password(account: &Account) -> Result<String> {
    app::secret(&account.id, APP_ID).map_err(|_| localized("The password for this account is missing.").into())
}

fn xml(authorization: &str, method: &str, url: &str, depth: &str, body: &str) -> Result<Reply> {
    let headers = [("Authorization", authorization), ("Content-Type", "application/xml; charset=utf-8"), ("Depth", depth)];
    send(method, url, &headers, Some(&format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>{body}")))
}

fn multistatus(reply: &Reply) -> Result<Document<'_>> {
    match reply.status {
        207 => Document::parse(&reply.text).map_err(text),
        401 => Err(localized("The user name or password isn't right.").into()),
        status => Err(localized!("The calendar service refused this ({status}).", status = status)),
    }
}

fn find<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.descendants().find(|node| node.tag_name().name() == name)
}

fn words(node: Node, name: &str) -> String {
    find(node, name).and_then(|node| node.text()).unwrap_or_default().trim().into()
}

fn join(base: &str, href: &str) -> Result<String> {
    Ok(Url::parse(base).and_then(|base| base.join(href)).map_err(text)?.into())
}

/// Finds where an account keeps its calendars, from whatever address the owner knows.
pub fn discover(account: &Account, password: &str) -> Result<String> {
    let mut address = account.url.trim().to_owned();
    if !address.contains("://") {
        address = format!("https://{address}");
    }
    let authorization = authorization(&account.name, password);
    let ask = |url: &str, name: &str| -> Result<Option<String>> {
        let body = format!(
            "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:prop><{name}/></d:prop></d:propfind>"
        );
        let reply = xml(&authorization, "PROPFIND", url, "0", &body)?;
        if !matches!(reply.status, 207 | 401) {
            return Ok(None);
        }
        let document = multistatus(&reply)?;
        let found = find(document.root(), &name[2..]).and_then(|node| find(node, "href")).and_then(|node| node.text());
        found.map(|href| join(&reply.url, href.trim())).transpose()
    };
    let known = join(&address, "/.well-known/caldav")?;
    for start in [address.as_str(), &known] {
        let Some(principal) = ask(start, "d:current-user-principal")? else { continue };
        if let Some(home) = ask(&principal, "c:calendar-home-set")? {
            return Ok(home);
        }
    }
    Err(localized("There are no calendars at this address.").into())
}

pub fn calendars(account: &Account) -> Result<Vec<Found>> {
    let authorization = authorization(&account.name, &password(account)?);
    let body = "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:a=\"http://apple.com/ns/ical/\">\
        <d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><c:supported-calendar-component-set/>\
        <d:current-user-privilege-set/></d:prop></d:propfind>";
    let reply = xml(&authorization, "PROPFIND", &account.url, "1", body)?;
    let document = multistatus(&reply)?;
    let mut found = Vec::new();
    for response in document.descendants().filter(|node| node.tag_name().name() == "response") {
        let Some(kind) = find(response, "resourcetype") else { continue };
        let kinds: Vec<_> = kind.children().map(|node| node.tag_name().name()).collect();
        let components = find(response, "supported-calendar-component-set");
        let events = components.is_none_or(|set| set.children().any(|node| node.attribute("name") == Some("VEVENT")));
        if !kinds.contains(&"calendar") || !events {
            continue;
        }
        let privileges = find(response, "current-user-privilege-set");
        let writes = ["write", "write-content", "all"];
        found.push(Found {
            remote: join(&reply.url, &words(response, "href"))?,
            name: words(response, "displayname"),
            color: words(response, "calendar-color").chars().take(7).collect(),
            writable: privileges.is_none_or(|set| {
                set.descendants().any(|node| writes.contains(&node.tag_name().name()))
            }),
            hidden: false,
        });
    }
    Ok(found)
}

pub fn pull(store: &Store, calendar: &Calendar, account: &Account) -> Result<Pulled> {
    let authorization = authorization(&account.name, &password(account)?);
    let changes = |token: &str| {
        let body = format!(
            "<d:sync-collection xmlns:d=\"DAV:\"><d:sync-token>{token}</d:sync-token><d:sync-level>1</d:sync-level>\
             <d:prop><d:getetag/></d:prop></d:sync-collection>"
        );
        xml(&authorization, "REPORT", &calendar.remote, "0", &body)
    };
    let mut whole = calendar.token.is_empty();
    let mut reply = changes(&calendar.token)?;
    if reply.status != 207 && !whole {
        // Too long ago to say what changed.
        whole = true;
        reply = changes("")?;
    }
    if reply.status != 207 {
        // A server that doesn't keep track lists everything it has.
        whole = true;
        let body = "<d:propfind xmlns:d=\"DAV:\"><d:prop><d:getetag/></d:prop></d:propfind>";
        reply = xml(&authorization, "PROPFIND", &calendar.remote, "1", body)?;
    }
    let document = multistatus(&reply)?;
    let own = Url::parse(&calendar.remote).map_err(text)?;
    let mut pulled = Pulled { token: words(document.root(), "sync-token"), whole, ..Pulled::default() };
    let mut wanted = Vec::new();
    for response in document.descendants().filter(|node| node.tag_name().name() == "response") {
        let href = join(&reply.url, &words(response, "href"))?;
        let status = response.children().find(|node| node.tag_name().name() == "status").and_then(|node| node.text());
        if status.is_some_and(|status| status.contains("404")) {
            pulled.gone.push(href);
            continue;
        }
        let etag = words(response, "getetag");
        if etag.is_empty() || Url::parse(&href).is_ok_and(|href| href.path() == own.path()) {
            continue;
        }
        match store.find_remote(&calendar.id, &href)? {
            Some(event) if event.etag == etag => {
                if whole {
                    pulled.series.push(store.series(&event.id)?);
                }
            }
            _ => wanted.push(href),
        }
    }
    for hrefs in wanted.chunks(50) {
        let list: String = hrefs
            .iter()
            .filter_map(|href| Url::parse(href).ok())
            .map(|href| format!("<d:href>{}</d:href>", href.path().replace('&', "&amp;")))
            .collect();
        let body = format!(
            "<c:calendar-multiget xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\">\
             <d:prop><d:getetag/><c:calendar-data/></d:prop>{list}</c:calendar-multiget>"
        );
        let reply = xml(&authorization, "REPORT", &calendar.remote, "1", &body)?;
        let document = multistatus(&reply)?;
        for response in document.descendants().filter(|node| node.tag_name().name() == "response") {
            let source = words(response, "calendar-data");
            let href = join(&reply.url, &words(response, "href"))?;
            if let Some(series) = read(&source, account) {
                let etag = words(response, "getetag");
                let event = Event { remote: href, etag, source, ..series.event };
                pulled.series.push(Series { event, changed: series.changed });
            }
        }
    }
    Ok(pulled)
}

/// A resource holds one event and its changed occurrences.
fn read(source: &str, account: &Account) -> Option<Series> {
    ics::read_all(&Component::parse(source).ok()?, &account.name).into_iter().next()
}

pub fn push(calendar: &Calendar, account: &Account, act: &Act, series: &mut Series) -> Result<()> {
    let authorization = authorization(&account.name, &password(account)?);
    let event = &mut series.event;
    if !event.guests.is_empty() && !event.guests.iter().any(|guest| guest.organizer) && account.name.contains('@') {
        // The server invites the guests in the name of the organizer.
        let me = Guest { email: account.name.clone(), response: "accepted".into(), organizer: true, me: true, ..Guest::default() };
        event.guests.insert(0, me);
    }
    if let Act::Remove = act {
        let reply = send("DELETE", &event.remote, &[("Authorization", &authorization)], None)?;
        // It may be gone already.
        return if matches!(reply.status, 404 | 410) { Ok(()) } else { stored(&reply) };
    }
    let new = event.remote.is_empty();
    if new {
        event.remote = join(&calendar.remote, &format!("{}.ics", event.id))?;
    }
    for last in [false, true] {
        let body = ics::write(&series.event.source, series);
        let mut headers = vec![("Authorization", authorization.as_str()), ("Content-Type", "text/calendar; charset=utf-8")];
        if new {
            headers.push(("If-None-Match", "*"));
        } else if !series.event.etag.is_empty() {
            headers.push(("If-Match", series.event.etag.as_str()));
        }
        let reply = send("PUT", &series.event.remote, &headers, Some(&body))?;
        if reply.status != 412 || new || last {
            stored(&reply)?;
            series.event.source = body;
            series.event.etag = reply.etag;
            return Ok(());
        }
        // It changed there meanwhile, so the change goes on top of that.
        let now = send("GET", &series.event.remote, &[("Authorization", &authorization)], None)?;
        stored(&now)?;
        series.event.source = now.text;
        series.event.etag = now.etag;
    }
    Ok(())
}

fn stored(reply: &Reply) -> Result<()> {
    if reply.status < 300 { Ok(()) } else { multistatus(reply).map(|_| ()) }
}
