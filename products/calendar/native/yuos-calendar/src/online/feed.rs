//! Calendars to follow at an address, such as holidays or a team's fixtures.

use url::Url;

use super::{Pulled, Reply, accepted, send};
use crate::{
    ics::{self, Component},
    model::{Account, Calendar, Event, Result},
    store::Series,
};

fn fetch(url: &str, etag: &str) -> Result<Reply> {
    let headers = [("Accept", "text/calendar"), ("If-None-Match", etag)];
    send("GET", url, if etag.is_empty() { &headers[..1] } else { &headers }, None)
}

/// What the calendar at an address calls itself.
pub fn name(url: &str) -> Result<String> {
    let name = Component::parse(&accepted(fetch(url, "")?)?.text)?.text("X-WR-CALNAME");
    let host = Url::parse(url).ok().and_then(|url| url.host_str().map(Into::into));
    Ok(if name.is_empty() { host.unwrap_or_default() } else { name })
}

pub fn pull(calendar: &Calendar, account: &Account) -> Result<Pulled> {
    let reply = fetch(&account.url, &calendar.token)?;
    if reply.status == 304 {
        return Ok(Pulled { token: calendar.token.clone(), ..Pulled::default() });
    }
    let reply = accepted(reply)?;
    let series = ics::read_all(&Component::parse(&reply.text)?, "").into_iter().map(|series| Series {
        event: Event { remote: format!("{} {}", series.event.uid, series.event.start), ..series.event },
        changed: series.changed,
    });
    Ok(Pulled { token: reply.etag, whole: true, series: series.collect(), gone: Vec::new() })
}
