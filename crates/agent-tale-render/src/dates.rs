//! A date as a reader sees it: in the journal's calendar (D36) and with month names in its
//! language. Only what a page shows changes. `ymd` and `iso` are for machines (a `datetime`
//! attribute, a comparison), so they are always the common era; and the feed, the sitemap and
//! every other machine file write their dates themselves.
//!
//! **The month names are here, and only here**, so they are easy to correct. English is the
//! default; Thai is used for a journal whose `language` is `th` (or `th-TH`, …). Any other
//! language gets English for now.

use agent_tale_core::{Calendar, Date, primary_language};

/// English month names, full and short.
const EN_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const EN_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Thai month names, full and short (to be checked by Vashira).
const TH_FULL: [&str; 12] = [
    "มกราคม",
    "กุมภาพันธ์",
    "มีนาคม",
    "เมษายน",
    "พฤษภาคม",
    "มิถุนายน",
    "กรกฎาคม",
    "สิงหาคม",
    "กันยายน",
    "ตุลาคม",
    "พฤศจิกายน",
    "ธันวาคม",
];
const TH_SHORT: [&str; 12] = [
    "ม.ค.",
    "ก.พ.",
    "มี.ค.",
    "เม.ย.",
    "พ.ค.",
    "มิ.ย.",
    "ก.ค.",
    "ส.ค.",
    "ก.ย.",
    "ต.ค.",
    "พ.ย.",
    "ธ.ค.",
];

/// How a journal's pages show a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dates {
    pub calendar: Calendar,
    /// Whether month names are Thai.
    pub thai: bool,
}

impl Dates {
    /// For a journal in `language` with `calendar`.
    pub fn new(calendar: Calendar, language: &str) -> Self {
        Self {
            calendar,
            thai: primary_language(language) == "th",
        }
    }
}

impl Default for Dates {
    /// The common era, English.
    fn default() -> Self {
        Self {
            calendar: Calendar::Gregorian,
            thai: false,
        }
    }
}

/// A date in one of the `date` filter's patterns, or `None` for an unknown pattern.
///
/// | Pattern | English, common era | Thai, Buddhist era |
/// |---|---|---|
/// | `day` | `4 Apr 2026` | `4 เม.ย. 2569` |
/// | `day_month` | `4 Apr` | `4 เม.ย.` |
/// | `month` | `Apr 2026` | `เม.ย. 2569` |
/// | `month_full` | `April 2026` | `เมษายน 2569` |
/// | `year` | `2026` | `2569` |
/// | `ymd` | `2026-04-04` | `2026-04-04` (always) |
/// | `iso` | `2026-04-04T00:00:00.000Z` | the same (always) |
pub fn format(date: Date, pattern: &str, dates: Dates) -> Option<String> {
    let (year, month, day) = date.ymd();
    let shown_year = match dates.calendar {
        Calendar::Gregorian => i64::from(year),
        Calendar::Buddhist => i64::from(year) + 543,
    };
    let (full, short) = if dates.thai {
        (&TH_FULL, &TH_SHORT)
    } else {
        (&EN_FULL, &EN_SHORT)
    };
    let index = usize::try_from(month - 1).ok().filter(|m| *m < 12);
    let name = index.map_or("?", |m| short[m]);
    let full = index.map_or("?", |m| full[m]);
    Some(match pattern {
        "day" => format!("{day} {name} {shown_year}"),
        "day_month" => format!("{day} {name}"),
        "month" => format!("{name} {shown_year}"),
        "month_full" => format!("{full} {shown_year}"),
        "year" => shown_year.to_string(),
        "ymd" => format!("{year:04}-{month:02}-{day:02}"),
        "iso" => date.to_string(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_calendar_and_language() {
        let date = Date::parse("2026-04-04").unwrap_or_else(|| unreachable!());
        let all = |dates: Dates| {
            ["day", "day_month", "month", "month_full", "year", "ymd"]
                .map(|p| format(date, p, dates).unwrap_or_default())
        };
        assert_eq!(
            all(Dates::default()),
            [
                "4 Apr 2026",
                "4 Apr",
                "Apr 2026",
                "April 2026",
                "2026",
                "2026-04-04"
            ]
        );
        assert_eq!(
            all(Dates::new(Calendar::Buddhist, "th")),
            [
                "4 เม.ย. 2569",
                "4 เม.ย.",
                "เม.ย. 2569",
                "เมษายน 2569",
                "2569",
                "2026-04-04"
            ]
        );
        assert_eq!(
            all(Dates::new(Calendar::Buddhist, "en")),
            [
                "4 Apr 2569",
                "4 Apr",
                "Apr 2569",
                "April 2569",
                "2569",
                "2026-04-04"
            ]
        );
        assert_eq!(
            all(Dates::new(Calendar::Gregorian, "th-TH"))[0],
            "4 เม.ย. 2026"
        );
        assert_eq!(all(Dates::new(Calendar::Gregorian, "fr"))[3], "April 2026");
        assert_eq!(
            format(date, "iso", Dates::new(Calendar::Buddhist, "th")).as_deref(),
            Some("2026-04-04T00:00:00.000Z")
        );
        assert!(format(date, "dmy", Dates::default()).is_none());
    }
}
