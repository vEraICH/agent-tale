//! What the sign-in pages read and write (rust-07c2): form and query parameters, percent-coding,
//! HTML escaping and cookies. Small enough to write here, with no new dependency.

/// The most parameters read: the sign-in's requests have under ten. More is refused before any
/// is gone through, so a long list of them costs nothing.
const MOST_PARAMS: usize = 32;

/// Parameters as `application/x-www-form-urlencoded`, which a query string is too: `a=1&b=x+y`.
/// `None` when an escape is broken or the text is not UTF-8. The same name may come more than
/// once: [`one`] says so. `None` also when there are more than [`MOST_PARAMS`].
pub fn parse(text: &str) -> Option<Vec<(String, String)>> {
    if text.split('&').nth(MOST_PARAMS).is_some() {
        return None;
    }
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(name)?, decode(value)?))
        })
        .collect()
}

fn decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'+' => b' ',
            b'%' => {
                let high = char::from(bytes.next()?).to_digit(16)?;
                let low = char::from(bytes.next()?).to_digit(16)?;
                u8::try_from(high * 16 + low).ok()?
            }
            other => other,
        });
    }
    String::from_utf8(out).ok()
}

/// A parameter came more than once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Twice;

/// The one value of a parameter, if it is there.
pub fn one<'a>(params: &'a [(String, String)], name: &str) -> Result<Option<&'a str>, Twice> {
    let mut found = params.iter().filter(|(k, _)| k == name);
    let first = found.next().map(|(_, v)| v.as_str());
    if found.next().is_some() {
        Err(Twice)
    } else {
        Ok(first)
    }
}

/// Does any parameter come twice?
pub fn any_twice(params: &[(String, String)]) -> bool {
    params
        .iter()
        .enumerate()
        .any(|(i, (name, _))| params[i + 1..].iter().any(|(other, _)| other == name))
}

/// Text as part of an address: everything but the unreserved characters is percent-coded.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 15] {
                out.extend(char::from_digit(u32::from(half), 16).map(|c| c.to_ascii_uppercase()));
            }
        }
    }
    out
}

/// An address with these parameters after it. The address has no query of its own.
pub fn with_query(address: &str, params: &[(&str, &str)]) -> String {
    let query: Vec<String> = params
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    format!("{address}?{}", query.join("&"))
}

/// Text as HTML, for an element's content or a quoted attribute.
pub fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// The value of one cookie among a request's `Cookie` headers; `None` if it comes twice.
pub fn cookie<'a>(headers: impl Iterator<Item = &'a str>, name: &str) -> Option<&'a str> {
    let mut found = headers
        .flat_map(|header| header.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .filter(|(k, _)| *k == name)
        .map(|(_, v)| v);
    let first = found.next();
    first.filter(|_| found.next().is_none())
}

/// The names of a request's cookies that start so, each once.
pub fn cookie_names<'a>(headers: impl Iterator<Item = &'a str>, start: &str) -> Vec<&'a str> {
    let mut names: Vec<&str> = headers
        .flat_map(|header| header.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .map(|(name, _)| name)
        .filter(|name| name.starts_with(start))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn parameters_are_decoded_and_broken_ones_refused() {
        assert_eq!(
            parse("a=1&b=x+y%26z&&c=%E0%B8%81&d&e=%3d=2"),
            Some(owned(&[
                ("a", "1"),
                ("b", "x y&z"),
                ("c", "ก"),
                ("d", ""),
                ("e", "==2"),
            ]))
        );
        assert_eq!(parse(""), Some(Vec::new()));
        let many = |n: usize| "a=1&".repeat(n - 1) + "a=1";
        assert_eq!(
            parse(&many(MOST_PARAMS)).map(|p| p.len()),
            Some(MOST_PARAMS)
        );
        assert_eq!(parse(&many(MOST_PARAMS + 1)), None);
        for broken in ["a=%", "a=%4", "a=%zz", "a=%ff", "%=1"] {
            assert_eq!(parse(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_parameter_that_comes_twice_is_seen() {
        let params = owned(&[("a", "1"), ("b", "2"), ("a", "1")]);
        assert_eq!(one(&params, "a"), Err(Twice));
        assert_eq!(one(&params, "b"), Ok(Some("2")));
        assert_eq!(one(&params, "c"), Ok(None));
        assert!(any_twice(&params));
        assert!(!any_twice(&params[..2]));
        // Written two ways, it is still the same name.
        assert!(any_twice(&parse("a=1&%61=2").unwrap_or_default()));
    }

    #[test]
    fn what_goes_into_an_address_cannot_break_out_of_its_parameter() {
        let state = "a b&c=d#e\r\nSet-Cookie: x/ก?<\">";
        let address = with_query("https://app.example/cb", &[("state", state)]);
        let query = address.split_once('?').map_or("", |(_, q)| q);
        assert!(
            query
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~%=".contains(&b)),
            "{address}"
        );
        assert_eq!(parse(query), Some(owned(&[("state", state)])));
    }

    #[test]
    fn html_is_escaped() {
        assert_eq!(
            html(r#"<script a="b" c='d'>&amp;</script>"#),
            "&lt;script a=&quot;b&quot; c=&#39;d&#39;&gt;&amp;amp;&lt;/script&gt;"
        );
    }

    #[test]
    fn one_cookie_is_read_by_its_whole_name_and_two_are_none() {
        let read = |headers: &'static [&'static str]| cookie(headers.iter().copied(), "__Host-a");
        assert_eq!(read(&["x=1; __Host-a=v; y=2"]), Some("v"));
        assert_eq!(read(&["x=1", "__Host-a=v"]), Some("v"));
        assert_eq!(read(&["a=v; __Host-ab=v; x__Host-a=v"]), None);
        assert_eq!(read(&["__Host-a=v; __Host-a=w"]), None);
        assert_eq!(read(&["__Host-a=v", "__Host-a=v"]), None);
        assert_eq!(read(&[]), None);
    }
}
