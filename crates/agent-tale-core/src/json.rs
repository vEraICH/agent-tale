//! A small JSON writer, for the files the engine publishes for agents and scripts
//! (`/graph.json`). Writing only: the engine reads no JSON.
//!
//! Text is escaped as JSON requires, and `<`, `>`, `&` and the two line separators are written
//! as `\u` escapes as well, so the text stays inert wherever the file ends up.

use std::fmt::{self, Write};

/// A JSON value. An object keeps its keys in the order given.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    /// A finite number; anything else is written as `null`.
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// An object from its fields.
    pub fn object<K: Into<String>>(fields: impl IntoIterator<Item = (K, Json)>) -> Self {
        Self::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// Text, or `null` with none.
    pub fn maybe_text(text: Option<&str>) -> Self {
        text.map_or(Self::Null, |t| Self::Text(t.to_owned()))
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<bool> for Json {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<usize> for Json {
    fn from(n: usize) -> Self {
        Self::Int(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<u64> for Json {
    fn from(n: u64) -> Self {
        Self::Int(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(items: Vec<T>) -> Self {
        Self::List(items.into_iter().map(Into::into).collect())
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("null"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Int(n) => write!(f, "{n}"),
            Self::Number(n) if n.is_finite() => write!(f, "{n}"),
            Self::Number(_) => f.write_str("null"),
            Self::Text(s) => write_text(f, s),
            Self::List(items) => {
                f.write_char('[')?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_char(']')
            }
            Self::Object(fields) => {
                f.write_char('{')?;
                for (i, (key, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write_text(f, key)?;
                    write!(f, ":{value}")?;
                }
                f.write_char('}')
            }
        }
    }
}

fn write_text(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    f.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => write!(f, "\\u{:04x}", u32::from(c))?,
            c if u32::from(c) < 0x20 => write!(f, "\\u{:04x}", u32::from(c))?,
            c => f.write_char(c)?,
        }
    }
    f.write_char('"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_kind_of_value() {
        let v = Json::object([
            ("a", Json::Null),
            ("b", true.into()),
            ("c", Json::Int(-3)),
            ("d", Json::Number(0.25)),
            ("e", Json::Number(f64::NAN)),
            ("f", vec!["x", "y"].into()),
            ("g", Json::object::<&str>([])),
        ]);
        assert_eq!(
            v.to_string(),
            r#"{"a":null,"b":true,"c":-3,"d":0.25,"e":null,"f":["x","y"],"g":{}}"#
        );
    }

    #[test]
    fn text_is_escaped_and_stays_inert() {
        let v = Json::from("say \"hi\" \\ </script> & \u{2028}\n\u{1}");
        assert_eq!(
            v.to_string(),
            r#""say \"hi\" \\ \u003c/script\u003e \u0026 \u2028\n\u0001""#
        );
    }

    #[test]
    fn a_json_reader_gets_the_same_text_back() {
        let title = "A \"quoted\" title </script><script>alert(1)</script> ช้าๆ อ่าน\u{2029}";
        let v = Json::object([("title", Json::from(title)), ("n", Json::Number(43.44))]);
        let back: serde_json::Value = serde_json::from_str(&v.to_string()).unwrap_or_default();
        assert_eq!(back["title"], title);
        assert_eq!(back["n"], 43.44);
    }

    #[test]
    fn thai_and_emoji_pass_through_as_they_are() {
        assert_eq!(Json::from("สวัสดี 🌱").to_string(), "\"สวัสดี 🌱\"");
    }
}
