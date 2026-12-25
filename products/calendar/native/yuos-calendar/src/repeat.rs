//! Repeating events. A rule runs on the event's own clock, so 9:00 stays 9:00 across daylight saving.

use std::str::FromStr;

use chrono::{DateTime, Datelike, Days, Duration, Months, NaiveDate, NaiveDateTime, Utc, Weekday};
use chrono_tz::Tz;
use rrule::{RRule, RRuleSet, Unvalidated};
use yuos_sdk::i18n::localized;

use crate::{
    model::{Event, Result},
    time::When,
};

const DAY_NAMES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

/// The parts of an RRULE, in order.
fn parts(rule: &str) -> Vec<(String, String)> {
    rule.trim()
        .trim_start_matches("RRULE:")
        .split(';')
        .filter_map(|part| part.split_once('='))
        .map(|(name, value)| (name.trim().to_ascii_uppercase(), value.trim().to_ascii_uppercase()))
        .collect()
}

fn join(parts: &[(String, String)]) -> String {
    parts.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join(";")
}

pub fn part(rule: &str, name: &str) -> Option<String> {
    parts(rule).into_iter().find(|(part, _)| part == name).map(|(_, value)| value)
}

/// The rule in its usual spelling, or an error when nothing could follow it.
pub fn tidy(rule: &str, start: When, zone: Tz) -> Result<String> {
    if rule.trim().is_empty() {
        return Ok(String::new());
    }
    let tidy = join(&parts(rule));
    set(&tidy, start.wall(zone), zone).ok_or_else(|| localized!("{rule} isn't a repeat rule.", rule = rule))?;
    Ok(tidy)
}

/// The end of the rule on the event's own clock.
pub fn until(rule: &str, zone: Tz) -> Option<NaiveDateTime> {
    let value = part(rule, "UNTIL")?;
    if let Ok(day) = NaiveDate::parse_from_str(&value, "%Y%m%d") {
        return day.and_hms_opt(23, 59, 59);
    }
    let wall = NaiveDateTime::parse_from_str(value.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()?;
    Some(if value.ends_with('Z') { wall.and_utc().with_timezone(&zone).naive_local() } else { wall })
}

/// The latest start before `from` that the rule goes on from just as well, so old events needn't be counted through.
fn closer(rule: &str, start: NaiveDateTime, from: NaiveDateTime) -> NaiveDateTime {
    if from <= start || part(rule, "COUNT").is_some() {
        return start;
    }
    let interval = part(rule, "INTERVAL").and_then(|interval| interval.parse().ok()).unwrap_or(1u32).max(1);
    let days = |length: u32| {
        let turns = (from - start).num_days() as u64 / u64::from(length);
        start + Days::new(turns * u64::from(length))
    };
    let years = |length: u32| {
        let turns = (from.year() - start.year() - 1).max(0) as u32 / length;
        start + Months::new(turns * length * 12)
    };
    match part(rule, "FREQ").as_deref() {
        Some("DAILY") => days(interval),
        Some("WEEKLY") => days(interval * 7),
        // Every fourth year has the same days, also in February.
        Some("MONTHLY" | "YEARLY") => years(interval * 4),
        _ => start,
    }
}

/// The rule as a set whose moments are clock readings.
fn set(rule: &str, start: NaiveDateTime, zone: Tz) -> Option<RRuleSet> {
    let mut parts = parts(rule);
    if let Some(end) = until(rule, zone) {
        for (name, value) in &mut parts {
            if name == "UNTIL" {
                *value = end.format("%Y%m%dT%H%M%SZ").to_string();
            }
        }
    }
    let first = start.and_utc().with_timezone(&rrule::Tz::UTC);
    let rule = RRule::<Unvalidated>::from_str(&join(&parts)).ok()?.validate(first).ok()?;
    Some(RRuleSet::new(first).rrule(rule))
}

/// When its occurrences start that could touch the time between two moments, in order.
pub fn starts(event: &Event, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<When> {
    let zone = event.zone();
    let mut starts = vec![event.start];
    let after = from - event.length() - Duration::days(1);
    if let Some(set) = set(&event.repeat, closer(&event.repeat, event.start.wall(zone), after.naive_utc()), zone) {
        let edge = |at: DateTime<Utc>| at.with_timezone(&rrule::Tz::UTC);
        let dates = set.after(edge(after)).before(edge(to + Duration::days(1))).all(u16::MAX).dates;
        starts.extend(dates.iter().map(|at| event.start.at_wall(at.naive_utc(), zone)));
    }
    starts.extend(&event.extra);
    starts.retain(|start| {
        let begin = start.moment();
        begin < to
            && (begin >= from || start.plus(event.length()).moment() > from)
            && !event.skipped.iter().any(|skipped| same(*skipped, *start, zone))
    });
    starts.sort_by_key(|start| start.moment());
    starts.dedup();
    starts
}

/// Whether two values name the same occurrence. Some calendars skip a timed one by its day.
fn same(a: When, b: When, zone: Tz) -> bool {
    a == b || (a.is_day() != b.is_day() && a.wall(zone).date() == b.wall(zone).date())
}

/// When the last occurrence ends, or nothing if it repeats for ever.
pub fn ends(event: &Event) -> Option<DateTime<Utc>> {
    let zone = event.zone();
    let extra = event.extra.iter().map(|start| start.plus(event.length()).moment()).max();
    let last = if event.repeat.is_empty() {
        event.end.moment()
    } else if let Some(end) = until(&event.repeat, zone) {
        event.start.at_wall(end, zone).plus(event.length()).moment()
    } else if part(&event.repeat, "COUNT").is_some() {
        let dates = set(&event.repeat, event.start.wall(zone), zone)?.all(u16::MAX).dates;
        event.start.at_wall(dates.last()?.naive_utc(), zone).plus(event.length()).moment()
    } else {
        return None;
    };
    Some(extra.map_or(last, |extra| extra.max(last)))
}

/// The rule for the occurrences before `at`, and the one for those from it on.
pub fn split(event: &Event, at: When) -> (String, String) {
    let zone = event.zone();
    let end = match at {
        When::Day(day) => (day - Days::new(1)).format("%Y%m%d").to_string(),
        When::At(at) => (at - Duration::seconds(1)).format("%Y%m%dT%H%M%SZ").to_string(),
    };
    let mut before = parts(&event.repeat);
    let mut after = before.clone();
    before.retain(|(name, _)| name != "COUNT" && name != "UNTIL");
    before.push(("UNTIL".into(), end));
    for (name, value) in &mut after {
        if name == "COUNT" {
            let past = set(&event.repeat, event.start.wall(zone), zone)
                .map_or(0, |set| set.all(u16::MAX).dates.iter().filter(|start| start.naive_utc() < at.wall(zone)).count());
            *value = value.parse::<usize>().unwrap_or(1).saturating_sub(past).max(1).to_string();
        }
    }
    (join(&before), join(&after))
}

/// The rule after its event moves to another day: a weekly Monday becomes a weekly Tuesday.
pub fn follow(rule: &str, old: NaiveDate, new: NaiveDate) -> String {
    let name = |day: Weekday| DAY_NAMES[day.num_days_from_monday() as usize];
    let nth = (new.day0() / 7 + 1) as i32;
    let mut parts = parts(rule);
    for (part, value) in &mut parts {
        match part.as_str() {
            "BYDAY" => {
                let mut days: Vec<String> = value
                    .split(',')
                    .map(|day| match day.strip_suffix(name(old.weekday())) {
                        Some("") => name(new.weekday()).into(),
                        Some("-1") => format!("-1{}", name(new.weekday())),
                        Some(_) => format!("{nth}{}", name(new.weekday())),
                        None => day.into(),
                    })
                    .collect();
                days.dedup();
                *value = days.join(",");
            }
            "BYMONTHDAY" if *value == old.day().to_string() => *value = new.day().to_string(),
            "BYMONTH" if *value == old.month().to_string() => *value = new.month().to_string(),
            _ => {}
        }
    }
    join(&parts)
}
