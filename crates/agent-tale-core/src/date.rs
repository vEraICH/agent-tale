//! Dates in frontmatter.
//!
//! The Node core passed whatever YAML gave it to `new Date()`. Here only these forms are read:
//!
//! - a date, `2026-04-09`: midnight UTC
//! - a date and time, `2026-04-09T10:00`, with seconds and a fraction if wanted: **UTC, always**
//! - either of those with a zone, `Z` or `+07:00` (or `+0700`)
//!
//! `T` may be lowercase or a single space. A fraction is cut to milliseconds, as JavaScript does.
//! Anything else is refused, including forms only JavaScript reads (`2026-02-30`, `24:00`,
//! `2026-4-9`, `2026`).

use std::fmt;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::Offset;
use serde::{Serialize, Serializer};

/// A moment, written out as JavaScript's `toISOString()` does: `2026-04-09T10:00:00.000Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(Timestamp);

impl Date {
    /// The moment `ms` milliseconds after 1970-01-01T00:00:00Z.
    pub fn from_millisecond(ms: i64) -> Option<Self> {
        Timestamp::from_millisecond(ms).ok().map(Self)
    }

    /// Read a date as written in frontmatter. See the module notes for the forms.
    pub fn parse(text: &str) -> Option<Self> {
        let mut cursor = Cursor(text.as_bytes());
        let year = cursor.digits(4)?;
        cursor.byte(b'-')?;
        let month = cursor.digits(2)?;
        cursor.byte(b'-')?;
        let day = cursor.digits(2)?;
        if cursor.is_empty() {
            return civil(year, month, day, 0, 0, 0, 0).and_then(|dt| at_offset(dt, 0));
        }
        cursor.one_of(b"Tt ")?;
        let hour = cursor.digits(2)?;
        cursor.byte(b':')?;
        let minute = cursor.digits(2)?;
        let mut second = 0;
        let mut millis = 0;
        if cursor.byte(b':').is_some() {
            second = cursor.digits(2)?;
            if cursor.byte(b'.').is_some() {
                millis = cursor.fraction_as_millis()?;
            }
        }
        let offset_seconds = cursor.zone()?;
        if !cursor.is_empty() {
            return None;
        }
        civil(year, month, day, hour, minute, second, millis)
            .and_then(|dt| at_offset(dt, offset_seconds))
    }

    /// Milliseconds since 1970-01-01T00:00:00Z.
    pub fn as_millisecond(self) -> i64 {
        self.0.as_millisecond()
    }

    /// The moment as RSS writes it (RFC 822, with a four-digit year), in UTC:
    /// `Thu, 09 Apr 2026 10:00:00 GMT`.
    pub fn rfc822(self) -> String {
        const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let dt = Offset::UTC.to_datetime(self.0);
        let day = DAYS[usize::from(dt.weekday().to_monday_zero_offset().unsigned_abs())];
        let month = MONTHS[usize::from(dt.month().unsigned_abs()).saturating_sub(1)];
        format!(
            "{day}, {:02} {month} {:04} {:02}:{:02}:{:02} GMT",
            dt.day(),
            dt.year(),
            dt.hour(),
            dt.minute(),
            dt.second()
        )
    }

    /// The day in UTC: year, month (1 to 12) and day of the month.
    pub fn ymd(self) -> (i16, i8, i8) {
        let dt = Offset::UTC.to_datetime(self.0);
        (dt.year(), dt.month(), dt.day())
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let dt = Offset::UTC.to_datetime(self.0);
        // `toISOString` gives years before 0 six digits and a sign.
        if dt.year() < 0 {
            write!(f, "-{:06}", -i32::from(dt.year()))?;
        } else {
            write!(f, "{:04}", dt.year())?;
        }
        write!(
            f,
            "-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
            dt.subsec_nanosecond() / 1_000_000
        )
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

fn civil(
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    minute: i32,
    second: i32,
    millis: i32,
) -> Option<DateTime> {
    let narrow = |v: i32| i8::try_from(v).ok();
    DateTime::new(
        i16::try_from(year).ok()?,
        narrow(month)?,
        narrow(day)?,
        narrow(hour)?,
        narrow(minute)?,
        narrow(second)?,
        millis * 1_000_000,
    )
    .ok()
}

fn at_offset(dt: DateTime, offset_seconds: i32) -> Option<Date> {
    Offset::from_seconds(offset_seconds)
        .ok()?
        .to_timestamp(dt)
        .ok()
        .map(Date)
}

struct Cursor<'a>(&'a [u8]);

impl Cursor<'_> {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn byte(&mut self, expected: u8) -> Option<()> {
        self.one_of(&[expected]).map(|_| ())
    }

    fn one_of(&mut self, allowed: &[u8]) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        allowed.contains(&first).then(|| {
            self.0 = rest;
            first
        })
    }

    fn digits(&mut self, count: usize) -> Option<i32> {
        let taken = self.0.get(..count)?;
        if !taken.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.0 = &self.0[count..];
        Some(taken.iter().fold(0, |n, d| n * 10 + i32::from(d - b'0')))
    }

    /// One or more digits after the dot; the first three are milliseconds.
    fn fraction_as_millis(&mut self) -> Option<i32> {
        let len = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        if len == 0 {
            return None;
        }
        let millis = (0..3).fold(0, |n, i| {
            n * 10
                + self
                    .0
                    .get(i)
                    .filter(|_| i < len)
                    .map_or(0, |d| i32::from(d - b'0'))
        });
        self.0 = &self.0[len..];
        Some(millis)
    }

    /// No zone, `Z`, or `+HH:MM` / `+HHMM`: the offset in seconds.
    fn zone(&mut self) -> Option<i32> {
        match self.one_of(b"Zz+-") {
            None => Some(0),
            Some(b'Z' | b'z') => Some(0),
            Some(sign) => {
                let hours = self.digits(2)?;
                let _ = self.byte(b':');
                let minutes = self.digits(2)?;
                if minutes > 59 {
                    return None;
                }
                let seconds = hours * 3600 + minutes * 60;
                Some(if sign == b'-' { -seconds } else { seconds })
            }
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn rfc822_is_the_moment_in_utc_with_its_weekday() {
        let at = |t: &str| Date::parse(t).map(Date::rfc822).unwrap_or_default();
        assert_eq!(at("2026-04-09T10:00:00Z"), "Thu, 09 Apr 2026 10:00:00 GMT");
        assert_eq!(at("2026-04-02"), "Thu, 02 Apr 2026 00:00:00 GMT");
        // An offset is turned into UTC: the day can change.
        assert_eq!(
            at("2026-01-01T01:30:00+07:00"),
            "Wed, 31 Dec 2025 18:30:00 GMT"
        );
        assert_eq!(at("2024-02-29T23:59:59Z"), "Thu, 29 Feb 2024 23:59:59 GMT");
    }

    use super::*;

    fn iso(text: &str) -> Option<String> {
        Date::parse(text).map(|d| d.to_string())
    }

    #[test]
    fn a_plain_date_is_midnight_utc() {
        assert_eq!(
            iso("2026-01-23").as_deref(),
            Some("2026-01-23T00:00:00.000Z")
        );
    }

    #[test]
    fn no_zone_means_utc() {
        assert_eq!(
            iso("2026-04-09T10:00:00").as_deref(),
            Some("2026-04-09T10:00:00.000Z")
        );
        assert_eq!(
            iso("2026-04-09T10:00").as_deref(),
            Some("2026-04-09T10:00:00.000Z")
        );
        assert_eq!(
            iso("2026-04-09 10:00:00").as_deref(),
            Some("2026-04-09T10:00:00.000Z")
        );
    }

    #[test]
    fn a_zone_moves_the_moment() {
        assert_eq!(
            iso("2026-01-24T10:30:00+07:00").as_deref(),
            Some("2026-01-24T03:30:00.000Z")
        );
        assert_eq!(
            iso("2026-01-24T10:30:00+0700").as_deref(),
            Some("2026-01-24T03:30:00.000Z")
        );
        assert_eq!(
            iso("2026-01-24T10:30:00-01:30").as_deref(),
            Some("2026-01-24T12:00:00.000Z")
        );
        assert_eq!(
            iso("2026-01-24t10:30:00z").as_deref(),
            Some("2026-01-24T10:30:00.000Z")
        );
    }

    #[test]
    fn a_fraction_is_cut_to_milliseconds() {
        assert_eq!(
            iso("2026-04-09T10:00:00.1234Z").as_deref(),
            Some("2026-04-09T10:00:00.123Z")
        );
        assert_eq!(
            iso("2026-04-09T10:00:00.5Z").as_deref(),
            Some("2026-04-09T10:00:00.500Z")
        );
    }

    #[test]
    fn refuses_what_only_javascript_reads() {
        for text in [
            "someday",
            "",
            "2026",
            "2026-04",
            "2026-4-9",
            " 2026-04-09",
            "2026-02-30",
            "2026-13-01",
            "2026-04-09T24:00:00",
            "2026-04-09T10:00:00+07",
            "2026-04-09T10:00:00 Z",
            "2026-04-09T10",
        ] {
            assert_eq!(iso(text), None, "{text:?}");
        }
    }

    #[test]
    fn milliseconds_since_the_epoch() {
        assert_eq!(
            Date::from_millisecond(0).map(|d| d.to_string()).as_deref(),
            Some("1970-01-01T00:00:00.000Z")
        );
        let day = Date::parse("2026-01-01").map(Date::as_millisecond);
        assert_eq!(
            day.and_then(Date::from_millisecond),
            Date::parse("2026-01-01")
        );
    }

    #[test]
    fn the_day_is_read_in_utc() {
        let d = |s: &str| Date::parse(s).unwrap_or_else(|| panic!("{s}"));
        assert_eq!(d("2026-04-09").ymd(), (2026, 4, 9));
        assert_eq!(d("2026-09-30T23:30:00Z").ymd(), (2026, 9, 30));
        // 01:00 in Bangkok is still the day before in UTC.
        assert_eq!(d("2026-10-01T01:00:00+07:00").ymd(), (2026, 9, 30));
    }
}
