//! The footer's lab readout, counted when the site is built. Nothing here runs in the browser.
//! Ported from the rl-23 shell (PR #21, `lab-readout.ts`).

use std::collections::HashSet;

use agent_tale_core::Date;

/// The numbers in the footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readout {
    pub tales: usize,
    /// Pairs of tales joined by a link, counted once whichever way it points: A → B and B → A
    /// are one link, as the graph draws one line. Self-links and links to anything that is not
    /// one of the tales are left out.
    pub links: usize,
    /// The newest tale's date.
    pub last_tale: Option<Date>,
}

impl Readout {
    /// Count from the tales (slug and date) and the links between them (source, target).
    pub fn count(tales: &[(&str, Date)], links: &[(&str, &str)]) -> Self {
        let slugs: HashSet<&str> = tales.iter().map(|(slug, _)| *slug).collect();
        let pairs: HashSet<(&str, &str)> = links
            .iter()
            .filter(|(a, b)| a != b && slugs.contains(a) && slugs.contains(b))
            .map(|&(a, b)| if a < b { (a, b) } else { (b, a) })
            .collect();
        Self {
            tales: tales.len(),
            links: pairs.len(),
            last_tale: tales
                .iter()
                .map(|(_, date)| *date)
                .max_by_key(|d| d.as_millisecond()),
        }
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A date as the pages show it: `9 Apr 2026`, in UTC so the build machine's time zone does not
/// move the day.
pub fn day_month_year(date: Date) -> String {
    let (year, month, day) = date.ymd();
    let month = usize::try_from(month - 1)
        .ok()
        .and_then(|m| MONTHS.get(m))
        .copied()
        .unwrap_or("?");
    format!("{day} {month} {year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> Date {
        Date::parse(s).unwrap_or_else(|| panic!("{s}"))
    }

    fn tales() -> Vec<(&'static str, Date)> {
        vec![
            ("a", date("2026-04-01")),
            ("b", date("2026-04-09")),
            ("c", date("2026-03-15")),
        ]
    }

    #[test]
    fn counts_the_tales() {
        assert_eq!(Readout::count(&tales(), &[]).tales, 3);
    }

    #[test]
    fn counts_a_pair_of_linked_tales_once_whichever_way_the_links_point() {
        let links = [("a", "b"), ("b", "a"), ("a", "b"), ("b", "c")];
        assert_eq!(Readout::count(&tales(), &links).links, 2);
    }

    #[test]
    fn leaves_out_self_links_and_links_to_anything_but_the_tales() {
        let links = [("a", "a"), ("a", "missing"), ("draft", "a")];
        assert_eq!(Readout::count(&tales(), &links).links, 0);
    }

    #[test]
    fn the_last_tale_is_the_newest_date() {
        assert_eq!(
            Readout::count(&tales(), &[]).last_tale,
            Some(date("2026-04-09"))
        );
        assert_eq!(Readout::count(&[], &[]).last_tale, None);
    }

    #[test]
    fn dates_read_like_9_apr_2026_in_utc() {
        assert_eq!(day_month_year(date("2026-04-09")), "9 Apr 2026");
        assert_eq!(day_month_year(date("2026-09-30T23:30:00Z")), "30 Sep 2026");
        assert_eq!(
            day_month_year(date("2026-10-01T01:00:00+07:00")),
            "30 Sep 2026"
        );
    }
}
