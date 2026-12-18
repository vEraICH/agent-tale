//! Reading time. Port of `packages/core/src/content/reading-time.ts`.

use serde::Serialize;

use crate::js::is_js_whitespace;

/// Words a minute, as the Node core assumed.
pub const WORDS_PER_MINUTE: u64 = 238;

/// How long a tale takes to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingTime {
    /// For people, e.g. `3 min read`.
    pub text: String,
    /// Rounded up, at least 1.
    pub minutes: u64,
    /// The word count it comes from.
    pub words: u64,
}

/// Reading time for a number of words. An empty tale still reads in one minute.
pub fn calculate_reading_time(words: u64, words_per_minute: u64) -> ReadingTime {
    let minutes = words.div_ceil(words_per_minute.max(1)).max(1);
    ReadingTime {
        text: format!("{minutes} min read"),
        minutes,
        words,
    }
}

/// Words as `text.split(/\s+/).filter((w) => w.length > 0)` counted them.
pub(crate) fn count_words(text: &str) -> u64 {
    let words = text
        .split(is_js_whitespace)
        .filter(|w| !w.is_empty())
        .count();
    u64::try_from(words).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    // calculateReadingTime, reading-time.test.ts
    #[test]
    fn one_minute_for_very_short_content() {
        assert_eq!(
            calculate_reading_time(10, 238),
            ReadingTime {
                text: "1 min read".into(),
                minutes: 1,
                words: 10
            }
        );
    }

    #[test]
    fn rounds_up_to_the_next_minute() {
        assert_eq!(
            calculate_reading_time(239, 238),
            ReadingTime {
                text: "2 min read".into(),
                minutes: 2,
                words: 239
            }
        );
    }

    #[test]
    fn longer_content() {
        assert_eq!(
            calculate_reading_time(1000, 238),
            ReadingTime {
                text: "5 min read".into(),
                minutes: 5,
                words: 1000
            }
        );
    }

    #[test]
    fn one_minute_for_zero_words() {
        assert_eq!(calculate_reading_time(0, 238).minutes, 1);
    }

    #[test]
    fn custom_words_per_minute() {
        assert_eq!(
            calculate_reading_time(500, 250),
            ReadingTime {
                text: "2 min read".into(),
                minutes: 2,
                words: 500
            }
        );
    }

    #[test]
    fn words_split_on_javascript_whitespace() {
        assert_eq!(count_words("  one\ttwo\u{FEFF}three\u{85}four  "), 3);
        assert_eq!(count_words(""), 0);
    }
}
