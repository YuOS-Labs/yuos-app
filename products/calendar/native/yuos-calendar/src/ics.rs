//! iCalendar text: reading it, writing it, and changing it without losing what Calendar doesn't know.

use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use yuos_sdk::i18n::localized;

use crate::{
    model::{Event, Guest, Result},
    repeat,
    store::Series,
    time::{self, When},
};

#[derive(Clone, Debug, Default)]
pub struct Property {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Property {
    fn new(name: &str, value: impl Into<String>) -> Self {
        Self { name: name.into(), params: Vec::new(), value: value.into() }
    }

    fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.push((name.into(), value.into()));
        self
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(param, _)| param == name).map(|(_, value)| value.as_str())
    }
}

/// `BEGIN:NAME` to `END:NAME`, with everything between.
#[derive(Clone, Debug, Default)]
pub struct Component {
    pub name: String,
    pub properties: Vec<Property>,
    pub components: Vec<Component>,
}

impl Component {
    fn new(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let unfolded = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
        let mut open = vec![Self::default()];
        for line in unfolded.lines().filter(|line| !line.is_empty()) {
            let Some(property) = parse_line(line) else { continue };
            match property.name.as_str() {
                "BEGIN" => open.push(Self::new(&property.value.to_ascii_uppercase())),
                "END" if open.len() > 1 => {
                    let done = open.pop().unwrap_or_default();
                    open.last_mut().expect("the root stays open").components.push(done);
                }
                _ => open.last_mut().expect("the root stays open").properties.push(property),
            }
        }
        open.swap_remove(0)
            .components
            .into_iter()
            .find(|component| component.name == "VCALENDAR")
            .ok_or_else(|| localized("This isn't a calendar file.").into())
    }

    pub fn get(&self, name: &str) -> Option<&Property> {
        self.properties.iter().find(|property| property.name == name)
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).map(|property| unescape(&property.value)).unwrap_or_default()
    }

    /// Puts `new` in place of every property called `name`.
    fn set(&mut self, name: &str, new: impl IntoIterator<Item = Property>) {
        self.properties.retain(|property| property.name != name);
        self.properties.extend(new);
    }

    fn set_text(&mut self, name: &str, value: &str) {
        self.set(name, (!value.is_empty()).then(|| Property::new(name, escape(value))));
    }

    fn write(&self, out: &mut String) {
        fold(&format!("BEGIN:{}", self.name), out);
        for property in &self.properties {
            let mut line = String::new();
            write_line(property, &mut line);
            fold(&line, out);
        }
        self.components.iter().for_each(|component| component.write(out));
        fold(&format!("END:{}", self.name), out);
    }
}

impl std::fmt::Display for Component {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

/// Splits `NAME;PARAM="a:b":value`.
fn parse_line(line: &str) -> Option<Property> {
    let mut quoted = false;
    let mut cuts = Vec::new();
    let colon = line.char_indices().find_map(|(at, letter)| {
        match letter {
            '"' => quoted = !quoted,
            ';' if !quoted => cuts.push(at),
            ':' if !quoted => return Some(at),
            _ => {}
        }
        None
    })?;
    cuts.push(colon);
    let params = cuts
        .windows(2)
        .filter_map(|cut| line[cut[0] + 1..cut[1]].split_once('='))
        .map(|(name, value)| (name.to_ascii_uppercase(), value.trim_matches('"').into()))
        .collect();
    Some(Property { name: line[..cuts[0]].to_ascii_uppercase(), params, value: line[colon + 1..].into() })
}

fn write_line(property: &Property, line: &mut String) {
    line.push_str(&property.name);
    for (name, value) in &property.params {
        let quote = if value.contains([':', ';', ',']) { "\"" } else { "" };
        line.push_str(&format!(";{name}={quote}{value}{quote}"));
    }
    line.push(':');
    line.push_str(&property.value);
}

/// Lines hold at most 75 bytes; the rest goes on after a space.
fn fold(line: &str, out: &mut String) {
    let mut width = 0;
    for letter in line.chars() {
        if width + letter.len_utf8() > 74 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(letter);
        width += letter.len_utf8();
    }
    out.push_str("\r\n");
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(letter),
        }
    }
    out
}

/// What Windows calls the zones people are most likely to be in.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Mountain Standard Time", "America/Denver"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("Eastern Standard Time", "America/New_York"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("India Standard Time", "Asia/Kolkata"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
];

fn zone(name: &str) -> Option<Tz> {
    let name = name.trim_matches('/');
    let known = WINDOWS_ZONES.iter().find(|(windows, _)| *windows == name).map(|(_, zone)| *zone);
    known.unwrap_or(name).parse().ok().or_else(|| {
        // Some programs put their own name in front: `/example.org/Europe/Paris`.
        let parts: Vec<_> = name.split('/').collect();
        parts.len().checked_sub(2).and_then(|start| parts[start..].join("/").parse().ok())
    })
}

fn when(value: &str, zone: Tz) -> Option<When> {
    if let Ok(day) = NaiveDate::parse_from_str(value, "%Y%m%d") {
        return Some(When::Day(day));
    }
    let wall = NaiveDateTime::parse_from_str(value.trim_end_matches('Z'), "%Y%m%dT%H%M%S").ok()?;
    Some(When::At(if value.ends_with('Z') { wall.and_utc() } else { time::moment(wall, zone) }))
}

/// Reads a duration such as `-PT15M` or `P1D`.
fn duration(text: &str) -> Option<Duration> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.trim_start_matches('+')),
    };
    let (mut total, mut number) = (0i64, 0i64);
    for letter in rest.strip_prefix('P')?.chars() {
        let unit = match letter {
            '0'..='9' => {
                number = number * 10 + letter.to_digit(10)? as i64;
                continue;
            }
            'T' => continue,
            'W' => 604_800,
            'D' => 86_400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        total += number * unit;
        number = 0;
    }
    Some(Duration::seconds(sign * total))
}

pub fn email(property: &Property) -> String {
    let value = property.value.trim();
    value.get(..7).filter(|start| start.eq_ignore_ascii_case("mailto:")).map_or(value, |_| &value[7..]).into()
}

fn read_guest(property: &Property) -> Guest {
    Guest {
        email: email(property),
        name: property.param("CN").unwrap_or_default().into(),
        response: match property.param("PARTSTAT").unwrap_or_default() {
            "ACCEPTED" => "accepted",
            "TENTATIVE" => "tentative",
            "DECLINED" => "declined",
            _ => "",
        }
        .into(),
        organizer: property.name == "ORGANIZER",
        me: false,
    }
}

/// The clock a property's times are read on.
fn clock(property: &Property) -> Tz {
    property.param("TZID").and_then(zone).unwrap_or_else(time::local)
}

fn times(property: &Property) -> impl Iterator<Item = When> + '_ {
    let zone = clock(property);
    property.value.split(',').filter_map(move |value| when(value.split('/').next()?, zone))
}

/// Reads RRULE, EXDATE and RDATE lines: the rule, the days it skips and the days it adds.
pub fn read_rules(lines: &[&str]) -> (String, Vec<When>, Vec<When>) {
    let properties: Vec<_> = lines.iter().filter_map(|line| parse_line(line)).collect();
    let named = |name: &'static str| properties.iter().filter(move |property| property.name == name);
    let rule = named("RRULE").next().map(|rule| rule.value.clone()).unwrap_or_default();
    (rule, named("EXDATE").flat_map(times).collect(), named("RDATE").flat_map(times).collect())
}

/// The same lines for an event.
pub fn write_rules(event: &Event) -> Vec<String> {
    let zone = Some(event.zone());
    let line = |property: Property| {
        let mut line = String::new();
        write_line(&property, &mut line);
        line
    };
    (!event.repeat.is_empty())
        .then(|| format!("RRULE:{}", event.repeat))
        .into_iter()
        .chain(event.skipped.iter().map(|at| line(time_property("EXDATE", *at, zone))))
        .chain(event.extra.iter().map(|at| line(time_property("RDATE", *at, zone))))
        .collect()
}

/// Reads one VEVENT. `me` is the owner's address, when known.
pub fn read(component: &Component, me: &str) -> Option<Event> {
    let at = |property: &Property| times(property).next();
    let list = |name: &str| component.properties.iter().filter(|property| property.name == name).flat_map(times).collect();
    let begin = component.get("DTSTART")?;
    let start = at(begin)?;
    let end = component.get("DTEND").and_then(at).or_else(|| {
        component.get("DURATION").and_then(|property| duration(&property.value)).map(|length| start.plus(length))
    });
    let end = end.filter(|end| end.moment() > start.moment());
    let end = end.unwrap_or(if start.is_day() { start.plus(Duration::days(1)) } else { start });
    // One that is given in UTC repeats by it.
    let clock = if begin.value.ends_with('Z') && component.get("RRULE").is_some() { Tz::UTC } else { clock(begin) };

    let mut guests: Vec<Guest> = component
        .properties
        .iter()
        .filter(|property| property.name == "ATTENDEE")
        .map(read_guest)
        .filter(|guest| guest.email.contains('@'))
        .collect();
    if let Some(organizer) = component.get("ORGANIZER").filter(|_| !guests.is_empty()) {
        let address = email(organizer);
        match guests.iter_mut().find(|guest| guest.email.eq_ignore_ascii_case(&address)) {
            Some(guest) => guest.organizer = true,
            None => guests.insert(0, Guest { response: "accepted".into(), ..read_guest(organizer) }),
        }
    }
    for guest in &mut guests {
        guest.me = !me.is_empty() && guest.email.eq_ignore_ascii_case(me);
    }

    let mut reminders: Vec<i64> = component
        .components
        .iter()
        .filter(|alarm| alarm.name == "VALARM")
        .filter_map(|alarm| alarm.get("TRIGGER"))
        .filter(|trigger| trigger.param("RELATED") != Some("END"))
        .filter_map(|trigger| duration(&trigger.value))
        .map(|before| -before.num_minutes())
        .collect();
    reminders.sort_unstable();
    reminders.dedup();

    let mut event = Event {
        uid: component.get("UID").map(|uid| uid.value.clone()).unwrap_or_default(),
        title: component.text("SUMMARY"),
        start,
        end,
        timezone: if start.is_day() { String::new() } else { clock.name().into() },
        description: component.text("DESCRIPTION"),
        location: component.text("LOCATION"),
        url: component.text("X-GOOGLE-CONFERENCE"),
        repeat: component.get("RRULE").map(|rule| rule.value.clone()).unwrap_or_default(),
        skipped: list("EXDATE"),
        extra: list("RDATE"),
        occurrence: component.get("RECURRENCE-ID").and_then(at),
        reminders,
        guests,
        status: match component.text("STATUS").as_str() {
            "CANCELLED" => "cancelled",
            "TENTATIVE" => "tentative",
            _ => "confirmed",
        }
        .into(),
        updated: component
            .get("LAST-MODIFIED")
            .or_else(|| component.get("DTSTAMP"))
            .and_then(|property| when(&property.value, Tz::UTC))
            .map_or_else(time::now, When::moment),
        ..Event::default()
    };
    if event.url.is_empty() {
        event.url = component.text("URL");
    }
    event.repeat = repeat::tidy(&event.repeat, event.start, event.zone()).unwrap_or_default();
    Some(event)
}

/// Every event in a calendar file, each with the changed occurrences that belong to it.
pub fn read_all(calendar: &Component, me: &str) -> Vec<Series> {
    let events = calendar.components.iter().filter(|component| component.name == "VEVENT");
    let (changed, whole): (Vec<Event>, Vec<Event>) =
        events.filter_map(|component| read(component, me)).partition(|event| event.occurrence.is_some());
    let mut all: Vec<Series> = whole.into_iter().map(|event| Series { event, changed: Vec::new() }).collect();
    for event in changed {
        match all.iter_mut().find(|series| series.event.uid == event.uid) {
            Some(series) => series.changed.push(event),
            None => all.push(Series { event: Event { occurrence: None, ..event }, changed: Vec::new() }),
        }
    }
    all
}

fn stamp(at: DateTime<Utc>) -> String {
    at.format("%Y%m%dT%H%M%SZ").to_string()
}

/// A day, a UTC moment, or a reading of the event's own clock.
fn time_property(name: &str, at: When, zone: Option<Tz>) -> Property {
    match (at, zone) {
        (When::Day(day), _) => Property::new(name, day.format("%Y%m%d").to_string()).with("VALUE", "DATE"),
        (When::At(at), None) => Property::new(name, stamp(at)),
        (When::At(_), Some(zone)) => {
            Property::new(name, at.wall(zone).format("%Y%m%dT%H%M%S").to_string()).with("TZID", zone.name())
        }
    }
}

/// Writes what Calendar knows about an event over what the component already says.
fn write_event(component: &mut Component, event: &Event, zone: Option<Tz>) {
    let known = read(component, "").unwrap_or_default();
    let fresh = component.properties.is_empty();
    let sequence = component.get("SEQUENCE").and_then(|sequence| sequence.value.parse().ok()).unwrap_or(-1i64) + 1;
    component.set("UID", [Property::new("UID", &event.uid)]);
    component.set("DTSTAMP", [Property::new("DTSTAMP", stamp(time::now()))]);
    component.set("LAST-MODIFIED", [Property::new("LAST-MODIFIED", stamp(event.updated))]);
    component.set("SEQUENCE", [Property::new("SEQUENCE", sequence.to_string())]);
    component.set("DTSTART", [time_property("DTSTART", event.start, zone)]);
    component.set("DTEND", [time_property("DTEND", event.end, zone)]);
    component.set("DURATION", []);
    component.set("RECURRENCE-ID", event.occurrence.map(|at| time_property("RECURRENCE-ID", at, zone)));
    component.set("RRULE", (!event.repeat.is_empty()).then(|| Property::new("RRULE", &event.repeat)));
    component.set("EXDATE", event.skipped.iter().map(|at| time_property("EXDATE", *at, zone)));
    component.set("RDATE", event.extra.iter().map(|at| time_property("RDATE", *at, zone)));
    component.set("STATUS", [Property::new("STATUS", event.status.to_uppercase())]);
    component.set_text("SUMMARY", &event.title);
    component.set_text("DESCRIPTION", &event.description);
    component.set_text("LOCATION", &event.location);
    if fresh || known.url != event.url {
        component.set("X-GOOGLE-CONFERENCE", []);
        component.set("URL", (!event.url.is_empty()).then(|| Property::new("URL", &event.url)));
    }
    if fresh || known.reminders != event.reminders {
        component.components.retain(|alarm| alarm.name != "VALARM");
        component.components.extend(event.reminders.iter().map(|minutes| alarm(&event.title, *minutes)));
    }
    let answers = |guests: &[Guest]| -> Vec<_> {
        guests.iter().map(|guest| (guest.email.clone(), guest.response.clone())).collect()
    };
    if fresh || answers(&known.guests) != answers(&event.guests) {
        let organizer = event.guests.iter().find(|guest| guest.organizer);
        component.set("ORGANIZER", organizer.map(|guest| person("ORGANIZER", guest)));
        component.set(
            "ATTENDEE",
            event.guests.iter().map(|guest| {
                let response = match guest.response.as_str() {
                    "" => "NEEDS-ACTION".into(),
                    response => response.to_uppercase(),
                };
                person("ATTENDEE", guest).with("PARTSTAT", response).with("RSVP", "TRUE")
            }),
        );
    }
}

fn alarm(title: &str, minutes: i64) -> Component {
    let trigger = if minutes < 0 { format!("PT{}M", -minutes) } else { format!("-PT{minutes}M") };
    Component {
        name: "VALARM".into(),
        properties: vec![
            Property::new("ACTION", "DISPLAY"),
            Property::new("DESCRIPTION", escape(title)),
            Property::new("TRIGGER", trigger),
        ],
        components: Vec::new(),
    }
}

fn person(name: &str, guest: &Guest) -> Property {
    let person = Property::new(name, format!("mailto:{}", guest.email));
    if guest.name.is_empty() { person } else { person.with("CN", guest.name.replace('"', "'")) }
}

/// The series as iCalendar text, on top of what `source` already says.
pub fn write(source: &str, series: &Series) -> String {
    let mut calendar = Component::parse(source).unwrap_or_else(|_| empty());
    add(&mut calendar, series);
    calendar.to_string()
}

/// A calendar file with all of `events`.
pub fn write_all(name: &str, events: &[Series]) -> String {
    let mut calendar = empty();
    calendar.set_text("X-WR-CALNAME", name);
    events.iter().for_each(|series| add(&mut calendar, series));
    calendar.to_string()
}

fn empty() -> Component {
    let mut calendar = Component::new("VCALENDAR");
    calendar.properties = vec![Property::new("VERSION", "2.0"), Property::new("PRODID", "-//Yu OS//Calendar//EN")];
    calendar
}

fn add(calendar: &mut Component, series: &Series) {
    let event = &series.event;
    let zone = Some(event.zone()).filter(|zone| *zone != Tz::UTC && !event.start.is_day());
    if let Some(zone) = zone {
        let known = calendar.components.iter().any(|component| {
            component.name == "VTIMEZONE" && component.get("TZID").is_some_and(|id| id.value == zone.name())
        });
        if !known {
            calendar.components.insert(0, write_zone(zone, event.start.wall(zone).year()));
        }
    }
    let (mut old, rest): (Vec<_>, Vec<_>) =
        std::mem::take(&mut calendar.components).into_iter().partition(|component| {
            component.name == "VEVENT" && component.get("UID").is_some_and(|uid| uid.value == event.uid)
        });
    calendar.components = rest;
    let everything = std::iter::once(event).chain(&series.changed);
    for (index, event) in everything.enumerate() {
        let occurrence = event.occurrence.filter(|_| index > 0);
        let known = old
            .iter()
            .position(|component| read(component, "").is_some_and(|event| event.occurrence == occurrence))
            .map(|place| old.swap_remove(place));
        let mut component = known.unwrap_or_else(|| Component::new("VEVENT"));
        write_event(&mut component, &Event { uid: series.event.uid.clone(), occurrence, ..event.clone() }, zone);
        calendar.components.push(component);
    }
}

/// A VTIMEZONE with the rules the zone follows in `year`.
fn write_zone(zone: Tz, year: i32) -> Component {
    let offset = |at: DateTime<Utc>| zone.offset_from_utc_datetime(&at.naive_utc()).fix().local_minus_utc();
    let written = |seconds: i32| {
        let sign = if seconds < 0 { '-' } else { '+' };
        format!("{sign}{:02}{:02}", seconds.abs() / 3600, seconds.abs() / 60 % 60)
    };
    let first = time::moment(NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or_default().and_time(NaiveTime::MIN), zone);
    let mut changes: Vec<(DateTime<Utc>, i32, i32)> = (1..365 * 24)
        .map(|hour| first + Duration::hours(hour))
        .map(|at| (at, offset(at - Duration::hours(1)), offset(at)))
        .filter(|(_, from, to)| from != to)
        .collect();
    let twice = changes.len() == 2;
    if !twice {
        changes = vec![(first, offset(first), offset(first))];
    }
    let standard = changes.iter().map(|(_, _, to)| *to).min().unwrap_or_default();
    let rules = changes.into_iter().map(|(at, from, to)| {
        let wall = at.naive_utc() + Duration::seconds(from.into());
        let mut rule = Component::new(if to == standard { "STANDARD" } else { "DAYLIGHT" });
        rule.properties = vec![
            Property::new("DTSTART", wall.format("%Y%m%dT%H%M%S").to_string()),
            Property::new("TZOFFSETFROM", written(from)),
            Property::new("TZOFFSETTO", written(to)),
        ];
        if twice {
            let last = (wall.date() + Days::new(7)).month() != wall.month();
            let nth = if last { "-1".into() } else { (wall.day0() / 7 + 1).to_string() };
            let day = wall.weekday().to_string().to_uppercase();
            let yearly = format!("FREQ=YEARLY;BYMONTH={};BYDAY={nth}{}", wall.month(), &day[..2]);
            rule.properties.push(Property::new("RRULE", yearly));
        }
        rule
    });
    Component {
        name: "VTIMEZONE".into(),
        properties: vec![Property::new("TZID", zone.name())],
        components: rules.collect(),
    }
}
