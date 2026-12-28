//! Text that spells its words another way than letter by letter (ISO 32000-2 §7.11.4, §12.5.6.23,
//! ADR 10700).
//!
//! An attached file is any kind of file. Many of them are text and do not hold their words as they are
//! read: a web page writes `&#83;` for a letter, JSON `\u0053`, an address `%53`, and a mail message
//! wraps whole documents into lines of letters and digits. What one character stands for is read here
//! ([`plain`]). What takes a reader of its own is not, and the file is then named as one that was not
//! searched ([`is_spelled_otherwise`]).

use super::traces::{referred, unmarked};

/// The names of characters that are no letters, which a web page may write between words. `referred`
/// reads the five of XML.
const MARKS: [&str; 24] = [
    "amp", "apos", "bdquo", "bull", "copy", "deg", "emsp", "ensp", "euro", "gt", "hellip", "laquo",
    "ldquo", "lsquo", "lt", "mdash", "middot", "nbsp", "ndash", "quot", "raquo", "rdquo", "rsquo",
    "sbquo",
];

/// The fewest letters and digits in a row that are taken for data and no word, and of hexadecimal digits.
/// A line of a mail message has 76, one of a key 64.
const DATA_IN_A_ROW: usize = 64;
const DIGITS_IN_A_ROW: usize = 128;

/// `text` as its escapes and its markup have it read: each reading that differs from the text itself.
pub(super) fn plain(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    if text.contains(['&', '\\', '<']) {
        let unescaped = unescaped(text);
        // With the markup, whose attributes hold words, and without it, since it may part a word.
        out.push(referred(&unescaped));
        out.push(unmarked(&unescaped));
    }
    if text.contains('%') {
        out.push(of_an_address(text));
    }
    out.retain(|read| read != text);
    out
}

/// `text` with the escapes of JSON and of scripts read: a character by its number in hexadecimal digits,
/// and a line's end or a tabulator, which stand between words.
fn unescaped(text: &str) -> String {
    let number = |digits: Option<&str>| {
        let digits = digits.filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
        // not a repair: what is no escape is text, and is kept as it is written.
        u16::from_str_radix(digits, 16).ok()
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('\\') {
        out.push_str(before);
        let mut units = Vec::new();
        let mut tail = after;
        // The two halves of one character stand in two escapes.
        while let Some(unit) = tail
            .strip_prefix('u')
            .and_then(|tail| number(tail.get(..4)))
        {
            units.push(unit);
            let next = tail.get(5..).unwrap_or_default();
            tail = next;
            let Some(more) = next.strip_prefix('\\').filter(|more| more.starts_with('u')) else {
                break;
            };
            if number(more.get(1..5)).is_none() {
                break;
            }
            tail = more;
        }
        if !units.is_empty() {
            out.push_str(&String::from_utf16_lossy(&units));
            rest = tail;
        } else if let Some(unit) = after
            .strip_prefix('x')
            .and_then(|tail| number(tail.get(..2)))
        {
            out.extend(char::from_u32(u32::from(unit)));
            rest = after.get(3..).unwrap_or_default();
        } else if after.starts_with(['n', 'r', 't', 'b', 'f']) {
            out.push(' ');
            rest = after.get(1..).unwrap_or_default();
        } else {
            out.push('\\');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `text` with the bytes that an address writes as `%53` read (RFC 3986 section 2.1), as UTF-8.
fn of_an_address(text: &str) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.extend_from_slice(before.as_bytes());
        let digits = after.get(..2);
        let digits = digits.filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()));
        // not a repair: a sign that no two digits follow is text, and is kept.
        if let Some(byte) = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            out.push(byte);
            rest = after.get(2..).unwrap_or_default();
        } else {
            out.push(b'%');
            rest = after;
        }
    }
    out.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether `text` says of itself that it holds words in a spelling that is not read here: RTF and
/// `PostScript`, the encodings of mail, a letter by its name, and long rows of letters and digits.
pub(super) fn is_spelled_otherwise(text: &str) -> bool {
    let small = text.to_ascii_lowercase();
    let start = small.trim_start();
    let encoded = |(at, field): (usize, &str)| {
        let rest = small
            .get(at.saturating_add(field.len())..)
            .unwrap_or_default();
        let value = rest.trim_start_matches([' ', '\t', '\r', '\n', '"', '\'']);
        value.starts_with("base64") || value.starts_with("quoted-printable")
    };
    start.starts_with("{\\rtf")
        || start.starts_with("%!")
        || small.starts_with("begin 6")
        || small.contains("\nbegin 6")
        || small.contains(";base64,")
        || small.contains("?b?")
        || small.contains("?q?")
        || small
            .match_indices("content-transfer-encoding:")
            .any(encoded)
        || names_a_letter(text)
        || is_data(text)
}

/// Whether `text` writes a letter by its name, as `&uuml;`.
fn names_a_letter(text: &str) -> bool {
    /// The most characters of such a name.
    const LONGEST: usize = 32;
    text.match_indices('&').any(|(at, _)| {
        let rest = text.get(at.saturating_add(1)..).unwrap_or_default();
        let length = rest
            .bytes()
            .take(LONGEST)
            .take_while(u8::is_ascii_alphanumeric)
            .count();
        let name = rest.get(..length).unwrap_or_default();
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && rest.as_bytes().get(length) == Some(&b';')
            && MARKS.binary_search(&name).is_err()
    })
}

/// Whether `text` holds a row of characters that is data: of letters of both cases and digits, or of
/// hexadecimal digits.
fn is_data(text: &str) -> bool {
    let is_one = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=');
    text.as_bytes().split(|byte| !is_one(byte)).any(|row| {
        let has = |is: fn(&u8) -> bool| row.iter().any(is);
        (row.len() >= DATA_IN_A_ROW
            && has(u8::is_ascii_uppercase)
            && has(u8::is_ascii_lowercase)
            && has(u8::is_ascii_digit))
            || (row.len() >= DIGITS_IN_A_ROW && row.iter().all(u8::is_ascii_hexdigit))
    })
}

#[cfg(test)]
mod tests {
    use super::{MARKS, is_spelled_otherwise, plain};

    /// What stands for one character is read, and what stands for none is left.
    #[test]
    fn a_character_by_its_number_is_read() {
        for (text, read) in [
            ("&#83;ECRET", "SECRET"),
            ("SE<b>CR</b>ET", "SECRET"),
            ("<a title=\"&#x53;ECRET\">", "<a title=\"SECRET\">"),
            (r"\u0053ECRET", "SECRET"),
            (r"\ud83d\ude00 \x53ECRET", "\u{1F600} SECRET"),
            (r"a\nSECRET", "a SECRET"),
            (r"C:\u12", r"C:\u12"),
            ("%53ECRET%20M%C3%BCller 5%", "SECRET M\u{FC}ller 5%"),
        ] {
            let found = plain(text);
            assert!(
                found.iter().any(|found| found == read) || (found.is_empty() && text == read),
                "{text}: {found:?}"
            );
        }
        assert_eq!(plain("nothing of note"), Vec::<String>::new());
    }

    /// What takes a reader of its own is known by what it says of itself.
    #[test]
    fn another_spelling_is_known() {
        let row = "Ab1".repeat(25);
        for text in [
            r"{\rtf1\ansi S\'45CRET}",
            "%!PS-Adobe-3.0 EPSF-3.0",
            "Subject: a\nContent-Transfer-Encoding: base64\n\nU0VDUkVU",
            "CONTENT-TRANSFER-ENCODING: Quoted-Printable",
            "Subject: =?utf-8?B?U0VDUkVU?=",
            "<img src=\"data:image/png;base64,AAAA\">",
            "M&uuml;ller",
            &row,
            &"0f".repeat(64),
            "begin 644 a.txt",
        ] {
            assert!(is_spelled_otherwise(text), "{text}");
        }
        for text in [
            "nothing of note",
            "a &amp; b&nbsp;&#83; AT&T; is",
            "Content-Transfer-Encoding: 7bit",
            "https://example.org/a/long/address/of/many/parts/that/has/no/digits/in/it/at/all",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        ] {
            assert_eq!(is_spelled_otherwise(text), text.contains("AT&T;"), "{text}");
        }
        assert!(MARKS.is_sorted());
    }
}
