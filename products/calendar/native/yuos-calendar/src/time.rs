//! Days, moments and the computer's time zone.

use chrono::{DateTime, Days, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use yuos_sdk::i18n::localized;

/// A whole day or a moment: what everything starts, ends or is due at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum When {
    Day(NaiveDate),
    At(DateTime<Utc>),
}

impl When {
    /// Reads a date, or a date and time. Without an offset the time is in `zone`.
    pub fn parse(text: &str, zone: Tz) -> Result<Self, String> {
        let text = text.trim();
        if let Ok(day) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
            return Ok(Self::Day(day));
        }
        let text = text.replacen(' ', "T", 1);
        if let Ok(at) = DateTime::parse_from_rfc3339(&text) {
            return Ok(Self::At(at.to_utc()));
        }
        ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%MZ"]
            .into_iter()
            .find_map(|format| {
                let wall = NaiveDateTime::parse_from_str(&text, format).ok()?;
                Some(Self::At(if format.ends_with('Z') { wall.and_utc() } else { moment(wall, zone) }))
            })
            .ok_or_else(|| localized!("{text} isn't a date and time.", text = text))
    }

    /// The moment it begins; a day begins at midnight on this computer.
    pub fn moment(self) -> DateTime<Utc> {
        match self {
            Self::Day(day) => midnight(day),
            Self::At(at) => at,
        }
    }

    /// The clock reading in `zone`; a day reads midnight anywhere.
    pub fn wall(self, zone: Tz) -> NaiveDateTime {
        match self {
            Self::Day(day) => day.and_time(NaiveTime::MIN),
            Self::At(at) => at.with_timezone(&zone).naive_local(),
        }
    }

    pub fn is_day(self) -> bool {
        matches!(self, Self::Day(_))
    }

    /// The same kind of value at another clock reading.
    pub fn at_wall(self, wall: NaiveDateTime, zone: Tz) -> Self {
        match self {
            Self::Day(_) => Self::Day(wall.date()),
            Self::At(_) => Self::At(moment(wall, zone)),
        }
    }

    pub fn plus(self, length: Duration) -> Self {
        match self {
            Self::Day(day) => Self::Day(day + Days::new(length.num_days().max(0) as u64)),
            Self::At(at) => Self::At(at + length),
        }
    }

    pub fn since(self, earlier: Self) -> Duration {
        match (self, earlier) {
            (Self::Day(end), Self::Day(start)) => end - start,
            (end, start) => end.moment() - start.moment(),
        }
    }
}

impl std::fmt::Display for When {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Day(day) => write!(f, "{day}"),
            Self::At(at) => f.write_str(&stamp(*at)),
        }
    }
}

impl Serialize for When {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for When {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?, Tz::UTC).map_err(D::Error::custom)
    }
}

pub fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn today() -> NaiveDate {
    now().with_timezone(&local()).date_naive()
}

/// The computer's time zone, which can change while Calendar runs.
pub fn local() -> Tz {
    iana_time_zone::get_timezone().ok().and_then(|name| name.parse().ok()).unwrap_or(Tz::UTC)
}

pub fn midnight(day: NaiveDate) -> DateTime<Utc> {
    moment(day.and_time(NaiveTime::MIN), local())
}

/// When a clock in `zone` reads `wall`. A reading that daylight saving skips moves an hour on.
pub fn moment(wall: NaiveDateTime, zone: Tz) -> DateTime<Utc> {
    match zone.from_local_datetime(&wall) {
        LocalResult::Single(at) | LocalResult::Ambiguous(at, _) => at.to_utc(),
        LocalResult::None => zone
            .from_local_datetime(&(wall + Duration::hours(1)))
            .earliest()
            .map_or_else(|| wall.and_utc(), |at| at.to_utc()),
    }
}
