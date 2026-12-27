// SPDX-License-Identifier: GPL-3.0-only

//! Local calendar time for message dates.

pub struct Local {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    /// Days since the epoch in the owner's time zone.
    pub day_number: i64,
}

pub fn local(iso: &str) -> Option<Local> {
    parse_rfc3339_timestamp(iso).map_or_else(|| wall_clock(iso), from_timestamp)
}

/// A date, or a time without a zone, already names the owner's own time.
fn wall_clock(iso: &str) -> Option<Local> {
    if iso.len() < 10 {
        return None;
    }
    let full = format!("{iso}{}Z", "0000-01-01T00:00:00".get(iso.len()..)?);
    let number = |range| full.get::<std::ops::Range<usize>>(range)?.parse().ok();
    Some(Local {
        day_number: parse_rfc3339_timestamp(&full)?.div_euclid(86400),
        year: number(0..4)?,
        month: number(5..7)?,
        day: number(8..10)?,
        hour: number(11..13)?,
        minute: number(14..16)?,
    })
}

/// Whether a moment still lies ahead.
pub fn is_ahead(iso: &str) -> bool {
    iso.parse::<jiff::Timestamp>()
        .is_ok_and(|at| at > jiff::Timestamp::now())
}

/// Whether a moment is less than some minutes ago.
pub fn within(iso: &str, minutes: i64) -> bool {
    iso.parse::<jiff::Timestamp>().is_ok_and(|at| {
        jiff::Timestamp::now().duration_since(at) < jiff::SignedDuration::from_mins(minutes)
    })
}

/// A moment in the owner's time for a model, such as `2026-12-26 19:05`.
pub fn plain(iso: &str) -> String {
    local(iso).map_or_else(
        || iso.to_string(),
        |at| {
            format!(
                "{}-{:02}-{:02} {:02}:{:02}",
                at.year, at.month, at.day, at.hour, at.minute
            )
        },
    )
}

/// A moment some seconds from now, for the engine.
pub fn seconds_from_now(seconds: i64) -> String {
    let at = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(seconds);
    at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// This moment for a model that has to understand "next Monday".
pub fn now_plain() -> String {
    jiff::Zoned::now()
        .strftime("%A, %Y-%m-%d %H:%M")
        .to_string()
}

fn now() -> Option<Local> {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    from_timestamp(elapsed.as_secs() as i64)
}

pub fn today() -> i64 {
    now().map_or(0, |at| at.day_number)
}

fn from_timestamp(timestamp: i64) -> Option<Local> {
    let mut tm = LinuxTm::default();
    if unsafe { localtime_r(&timestamp, &mut tm) }.is_null() {
        return None;
    }
    Some(Local {
        year: tm.tm_year + 1900,
        month: tm.tm_mon + 1,
        day: tm.tm_mday,
        hour: tm.tm_hour,
        minute: tm.tm_min,
        day_number: (timestamp + tm.tm_gmtoff).div_euclid(86400),
    })
}

fn parse_rfc3339_timestamp(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !matches!(bytes.get(10), Some(b'T' | b't'))
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = bytes.get(range)?;
        digits.iter().try_fold(0i64, |value, byte| {
            byte.is_ascii_digit()
                .then(|| value * 10 + i64::from(byte - b'0'))
        })
    };
    let year = number(0..4)?;
    let month = number(5..7)?;
    let day = number(8..10)?;
    let hour = number(11..13)?;
    let minute = number(14..16)?;
    let second = number(17..19)?;
    if !(1..=12).contains(&month)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day < 1 || day > month_days[(month - 1) as usize] {
        return None;
    }

    let mut zone = 19;
    if bytes.get(zone) == Some(&b'.') {
        zone += 1;
        let fraction_start = zone;
        while bytes.get(zone).is_some_and(u8::is_ascii_digit) {
            zone += 1;
        }
        if fraction_start == zone {
            return None;
        }
    }
    let offset = match bytes.get(zone)? {
        b'Z' | b'z' if zone + 1 == bytes.len() => 0,
        sign @ (b'+' | b'-') if bytes.get(zone + 3) == Some(&b':') => {
            let hours = number(zone + 1..zone + 3)?;
            let minutes = number(zone + 4..zone + 6)?;
            if hours > 23 || minutes > 59 || zone + 6 != bytes.len() {
                return None;
            }

            let offset = hours * 3600 + minutes * 60;
            if *sign == b'+' { offset } else { -offset }
        }
        _ => return None,
    };

    let adjusted_year = year - i64::from(month <= 2);
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let adjusted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    Some(days * 86400 + hour * 3600 + minute * 60 + second - offset)
}

#[repr(C)]
#[derive(Default)]
struct LinuxTm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const std::ffi::c_char,
}

unsafe extern "C" {
    fn localtime_r(timep: *const i64, result: *mut LinuxTm) -> *mut LinuxTm;
}

#[cfg(test)]
mod tests {
    use super::{local, parse_rfc3339_timestamp};

    #[test]
    fn parses_equivalent_rfc3339_offsets() {
        assert_eq!(
            parse_rfc3339_timestamp("1970-01-01T01:00:00+01:00"),
            parse_rfc3339_timestamp("1970-01-01T00:00:00Z")
        );
        assert_eq!(parse_rfc3339_timestamp("1970-01-01T00:00:00.25Z"), Some(0));
    }

    #[test]
    fn keeps_times_without_a_zone() {
        let shown = |iso| local(iso).map(|at| (at.month, at.day, at.hour, at.minute));
        assert_eq!(shown("2026-12-31T14:05"), Some((12, 31, 14, 5)));
        assert_eq!(shown("2026-12-31"), Some((12, 31, 0, 0)));
        assert_eq!(shown("next week"), None);
    }

    #[test]
    fn rejects_malformed_rfc3339_timezones() {
        assert_eq!(parse_rfc3339_timestamp("1970-01-01T00:00:00"), None);
        assert_eq!(parse_rfc3339_timestamp("1970-01-01T00:00:00.Z"), None);
        assert_eq!(parse_rfc3339_timestamp("1970-01-01T00:00:00Zextra"), None);
    }
}
