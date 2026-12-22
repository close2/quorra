//! XFA 3.3's picture clauses, read for input parsing: a value a person typed, taken apart by the
//! field's picture and written in [`super::canonical`]'s form. The same reading serves output
//! formatting, the inverse, which `format` writes (ADR 2434).
//!
//! Chapter 26, *Picture Clause Specification* (pages 1150–1186), is the grammar: alternates
//! separated by `|` (page 1159), each a run of literals and of `category(locale){symbols}`
//! clauses or one bare clause whose category is inferred from its symbols (page 1157), and
//! predefined clauses such as `date.long{}` read from the locale's patterns (pages 1155–1156).
//! The symbols read are the standard ones: the date symbols of page 1167, the time symbols of
//! page 1173, the numeric symbols of pages 1177–1178, the text symbols of page 1183, the null and
//! zero categories of page 1184, and the global `?`, `*` and `+` of page 1152.
//!
//! **What this module does not read is said, never guessed** (trap 5): the full-width and
//! ideographic symbols of pages 1161–1166, a week number (`w`, `WW`), a time zone (`Z`, `z`, whose
//! parsed value page 1176 makes depend on the platform's own zone), a numeric exponent (`E`), and
//! the `datetime` category, whose body XFA 3.3 gives no symbol rules — each is an `Err` naming the
//! symbol, which the save reports. A picture XFA 3.3 itself calls unacceptable for parsing — a
//! repeated kind of date or time symbol (page 1171), an hour of the meridiem without its meridiem
//! (page 1175), a reserved character (page 1153) — is an `Err` too. An input that no alternative
//! matches is `Ok(None)`: chapter 4's Rule 2 (page 163) then takes the text as already canonical.

use std::collections::HashSet;

use super::canonical::{self, Date, Time};
use super::locale::{LocaleSet, Names, Patterns};

mod format;

/// A picture clause's category (page 1157's keywords).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Category {
    Date,
    Time,
    Num,
    Text,
    Null,
    Zero,
}

/// How the field's own value type breaks a tie between categories its picture's symbols allow
/// (page 1157 has the processor infer the category from the symbols the clause holds).
pub(crate) type Hint = Option<Category>;

/// The most picture text this module reads; a template's picture is a few dozen characters, so
/// this bounds a hostile file and is not a reading (principle 3).
const MAX_PICTURE: usize = 512;

/// The most variable-width date and time symbols one clause may hold. Page 1171 lets each kind
/// appear once, which makes seven a generous ceiling; past it the backtracking would be the file's
/// to choose.
const MAX_VARIABLE: usize = 12;

/// The most characters of a value this module parses under a picture. XFA 3.3 states no limit,
/// and the value is whatever the host holds for the field, as long as a file likes; a picture's value
/// is a date, a time, a number or a short mask, so this bounds a hostile file and is not a reading
/// (principle 3). It is what keeps a numeric `8`'s fraction, read digit by digit, from costing the
/// square of an unbounded length (ADR 7141).
const MAX_VALUE: usize = 4096;

/// The most steps one parse's match may take, a step being one position of the backtracking
/// walk. A numeric or text clause's failures are remembered, so its walk is the product of a few
/// hundred tokens and the value's length; a date or time clause's are not, and its variable-width
/// symbols are each a branch per run length, so a clause of a dozen `*`s against forty spaces
/// would try some 10^10 splits. Past the budget the parse is refused by name rather than finished
/// (principle 3).
const MAX_STEPS: usize = 1 << 20;

/// Parses `input` under `picture` in the prevailing `locale`: the canonical value of the first
/// alternative that matches, `Ok(None)` where none does.
///
/// # Errors
///
/// A sentence saying which part of the picture this module does not read, or why XFA 3.3 calls
/// the picture unacceptable for parsing.
pub(crate) fn canonicalize(
    picture: &str,
    hint: Hint,
    locale: &str,
    locales: &LocaleSet,
    input: &str,
) -> Result<Option<String>, String> {
    canonicalize_counting(picture, hint, locale, locales, input, &mut 0)
}

/// [`canonicalize`], adding to `steps` those its matches took, each bounded by [`MAX_STEPS`]:
/// what a caller parsing many values bounds the whole of them by.
///
/// # Errors
///
/// As [`canonicalize`].
pub(crate) fn canonicalize_counting(
    picture: &str,
    hint: Hint,
    locale: &str,
    locales: &LocaleSet,
    input: &str,
    steps: &mut usize,
) -> Result<Option<String>, String> {
    if picture.len() > MAX_PICTURE {
        return Err(format!(
            "its picture clause is {} bytes, past this reader's {MAX_PICTURE}",
            picture.len()
        ));
    }
    let length = input.chars().count();
    if length > MAX_VALUE {
        return Err(format!(
            "its value is {length} characters, past the {MAX_VALUE} this reader parses under a picture"
        ));
    }
    for alternative in alternatives(picture, locale, locales)? {
        let clauses = clauses(&alternative, hint, locale, locales, Purpose::Parse)?;
        if let Some(canonical) = parse_clauses(&clauses, input, steps)? {
            return Ok(Some(canonical));
        }
    }
    Ok(None)
}

/// Formats the canonical `value` under `picture` in the prevailing `locale`: the output of the
/// first alternative that can write it (page 1159 tries them in order, as EXAMPLE 26.12 does for
/// output), `Ok(None)` where none can.
///
/// # Errors
///
/// A sentence saying which part of the picture this module does not read, or why XFA 3.3 leaves
/// the picture's output undefined.
pub(crate) fn format(
    picture: &str,
    hint: Hint,
    locale: &str,
    locales: &LocaleSet,
    value: &str,
) -> Result<Option<String>, String> {
    if picture.len() > MAX_PICTURE {
        return Err(format!(
            "its picture clause is {} bytes, past this reader's {MAX_PICTURE}",
            picture.len()
        ));
    }
    for alternative in alternatives(picture, locale, locales)? {
        let clauses = clauses(&alternative, hint, locale, locales, Purpose::Format)?;
        if let Some(formatted) = format::pieces(&clauses, value) {
            return Ok(Some(formatted));
        }
    }
    Ok(None)
}

/// Formats a null value under `picture` in the prevailing `locale`: the output of the first of its
/// alternatives that is a null clause and nothing else (page 1184), `Ok(None)` where it holds none.
/// The other alternatives are not asked, since a value that is absent is no text, date or number of
/// theirs; so one this reader does not read takes nothing from it.
///
/// # Errors
///
/// As [`format()`], where the picture may hold a null clause and is not read.
pub(crate) fn format_null(
    picture: &str,
    locale: &str,
    locales: &LocaleSet,
) -> Result<Option<String>, String> {
    if !picture.contains("null") {
        return Ok(None);
    }
    if picture.len() > MAX_PICTURE {
        return Err(format!(
            "its picture clause is {} bytes, past this reader's {MAX_PICTURE}",
            picture.len()
        ));
    }
    for alternative in split_unquoted(picture, '|') {
        let alternative = alternative.trim();
        if !matches!(opener(alternative), Some((Some(Some(Category::Null)), ..))) {
            continue;
        }
        let clauses = clauses(alternative, None, locale, locales, Purpose::Format)?;
        let null = clauses
            .iter()
            .all(|piece| matches!(piece, Piece::Clause(Category::Null, _) | Piece::Literal(_)));
        if null && let Some(formatted) = format::pieces(&clauses, "") {
            return Ok(Some(formatted));
        }
    }
    Ok(None)
}

/// Whether the canonical `value` is of the content type `value_type`, `date`, `time` or
/// `dateTime` (pages 1045–1047).
pub(crate) fn is_of_type(value_type: Option<&str>, value: &str) -> bool {
    match value_type {
        Some("date") => canonical::date(value).is_some(),
        Some("time") => canonical::time(value).is_some(),
        Some("dateTime") => canonical::is_date_time(value),
        _ => false,
    }
}

/// Formats the canonical `value` under `picture` for a caller outside a form's template, which
/// states no value type and no locale: the category is inferred from the picture's symbols alone
/// (page 1157), and the locale is the one `locales` makes prevail — the configuration's, else
/// page 153's `en_US`. It is this module's `format` for `util.printd`'s XFA picture clause
/// (ADR 9158).
///
/// # Errors
///
/// As this module's `format`: a sentence saying which part of the picture this module does not
/// read, or which of the locale's names `locales` does not hold.
pub fn format_untyped(
    picture: &str,
    locales: &LocaleSet,
    value: &str,
) -> Result<Option<String>, String> {
    format(picture, None, &locales.prevailing(None), locales, value)
}

/// The picture's alternatives (page 1159), a predefined clause that stands alone in its
/// alternative replaced by its locale pattern's own alternatives, each read in the predefined
/// clause's category and locale.
///
/// Page 1156 carries the predefined clauses in the `localeSet`, whose patterns are picture
/// clauses ("The data-content is interpreted as the format of a number pattern", page 955), and a
/// picture clause may be alternates (page 1155's "picture-clause|picture-clause"), as a locale's
/// currency pattern `$z,zz9.99|($z,zz9.99)` is. A pattern whose alternatives a predefined clause
/// shares its alternative with — literals or other clauses beside it — has no one reading as a
/// sequence, and is read as one clause, which refuses the `|` by name.
fn alternatives(picture: &str, locale: &str, locales: &LocaleSet) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for alternative in split_unquoted(picture, '|') {
        let alternative = alternative.trim();
        if let Some((Some(Some(category)), Some(sub), named, used)) = opener(alternative)
            && alternative.get(used..) == Some("}")
            && let Some((keyword, _)) = KEYWORDS.iter().find(|(_, c)| *c == Some(category))
        {
            // not a repair: a clause that names no locale of its own is read in the ambient one,
            //   as `clauses` reads it.
            let clause_locale = named.unwrap_or(locale);
            let body = predefined(Some(category), sub, clause_locale, locales)?;
            let parts = split_unquoted(&body, '|');
            if parts.len() > 1 {
                out.extend(
                    parts
                        .into_iter()
                        .map(|part| format!("{keyword}({clause_locale}){{{}}}", part.trim())),
                );
                continue;
            }
        }
        out.push(alternative.to_owned());
    }
    Ok(out)
}

/// What a picture is read for. Chapter 26 holds a picture read for parsing to stricter rules
/// than one read for formatting (page 1170): a repeated kind of date symbol (page 1171) and an
/// hour of the meridiem without its meridiem (page 1175) are refused for parsing only, and an
/// `8` left of the radix, whose meaning page 1181 leaves undefined, is refused for formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Parse,
    Format,
}

/// One piece of an alternative: a clause of one category in one locale, or literal text between
/// clauses (page 1157's EXAMPLE 26.9 puts literals either side of the braces alike).
#[derive(Debug)]
enum Piece {
    Literal(String),
    Clause(Category, Vec<Token>),
}

/// The text split at every `separator` outside single quotes.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every offset is a position inside the picture text, bounded by MAX_PICTURE bytes"
)]
fn split_unquoted(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (at, c) in text.char_indices() {
        if c == '\'' {
            quoted = !quoted;
        } else if c == separator && !quoted {
            parts.push(&text[start..at]);
            start = at + c.len_utf8();
        }
    }
    parts.push(&text[start..]);
    parts
}

const KEYWORDS: [(&str, Option<Category>); 7] = [
    ("datetime", None),
    ("date", Some(Category::Date)),
    ("time", Some(Category::Time)),
    ("num", Some(Category::Num)),
    ("text", Some(Category::Text)),
    ("null", Some(Category::Null)),
    ("zero", Some(Category::Zero)),
];

/// A clause opener at the start of `rest`: its keyword's category (`None` for `datetime`), its
/// subcategory, its locale, and the length of the opener up to and including `{`.
type Opener<'a> = (
    Option<Option<Category>>,
    Option<&'a str>,
    Option<&'a str>,
    usize,
);

#[expect(
    clippy::arithmetic_side_effects,
    reason = "every offset is a position inside the picture text, bounded by MAX_PICTURE bytes"
)]
fn opener(rest: &str) -> Option<Opener<'_>> {
    let (category, mut at) = KEYWORDS
        .iter()
        .find(|(word, _)| rest.starts_with(word))
        .map_or((None, 0), |(word, category)| (Some(*category), word.len()));
    let mut subcategory = None;
    if category.is_some() && rest[at..].starts_with('.') {
        let tail = &rest[at + 1..];
        // not a repair: the end of a name found in this reader's own scan of the picture, not a
        // value the file states.
        let length = tail
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(tail.len());
        subcategory = Some(&tail[..length]);
        at += 1 + length;
    }
    let mut locale = None;
    if rest[at..].starts_with('(') {
        let close = rest[at..].find(')')?;
        locale = Some(&rest[at + 1..at + close]);
        at += close + 1;
    }
    (rest[at..].starts_with('{') && (category.is_some() || locale.is_some())).then_some((
        category,
        subcategory,
        locale,
        at + 1,
    ))
}

/// Whether an opener stands anywhere in `text` outside single quotes.
fn has_opener(text: &str) -> bool {
    let mut quoted = false;
    text.char_indices().any(|(at, c)| {
        if c == '\'' {
            quoted = !quoted;
        }
        !quoted && opener(&text[at..]).is_some()
    })
}

/// The byte offset of the first `}` in `text` outside single quotes. Page 1157: "Brace characters
/// may be included as literals in picture clauses by enclosing them in quotation marks", so a
/// quoted brace inside a clause's body is the body's, not its close.
fn unquoted_close(text: &str) -> Option<usize> {
    let mut quoted = false;
    text.char_indices().find_map(|(at, c)| {
        if c == '\'' {
            quoted = !quoted;
        }
        (c == '}' && !quoted).then_some(at)
    })
}

/// Whether `c` is page 1152's whitespace: "any \[UNICODE\] character classified as a break
/// space", the characters `*`, `+` and a literal space accept. Unicode's space separators
/// (general category Zs) less the three that forbid a line break (U+00A0, U+2007, U+202F, which
/// UAX #14 classes GL). A tab or a line feed is a control character, not a space, so it is not one;
/// the standard names no Unicode version's property, and this list is Unicode 15's Zs, which no
/// version since has changed.
const fn is_break_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{1680}' | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200A}' | '\u{205F}' | '\u{3000}'
    )
}

/// An alternative read into its pieces: one bare clause, or clauses with literals between.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every offset is a position inside the picture text, bounded by MAX_PICTURE bytes"
)]
fn clauses(
    alternative: &str,
    hint: Hint,
    locale: &str,
    locales: &LocaleSet,
    purpose: Purpose,
) -> Result<Vec<Piece>, String> {
    if !has_opener(alternative) {
        return Ok(vec![clause(
            alternative,
            None,
            (hint, purpose),
            locale,
            locales,
        )?]);
    }
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let mut rest = alternative;
    while let Some(c) = rest.chars().next() {
        if c == '\'' {
            let (text, used) = quoted(rest)?;
            literal.push_str(&text);
            rest = &rest[used..];
            continue;
        }
        if let Some((category, subcategory, named, used)) = opener(rest) {
            let close = unquoted_close(&rest[used..])
                .ok_or("its picture clause opens a brace it does not close")?;
            // not a repair: a category that names no locale of its own is read in the clause's
            //   ambient one, which is how XFA 3.3's picture grammar scopes a locale.
            let clause_locale = named.unwrap_or(locale);
            if !literal.is_empty() {
                pieces.push(Piece::Literal(std::mem::take(&mut literal)));
            }
            let category = match category {
                Some(Some(category)) => Some(category),
                Some(None) => {
                    return Err(
                        "its picture clause uses the datetime category, whose symbols XFA 3.3 \
                         page 1157 lists without rules, so this program does not read it"
                            .to_owned(),
                    );
                }
                None => None,
            };
            let body = match subcategory {
                Some(sub) => predefined(category, sub, clause_locale, locales)?,
                None => rest[used..used + close].to_owned(),
            };
            // A predefined body comes from the document's `localeSet`, not from the picture, so
            // the picture's own length did not bound it.
            if body.len() > MAX_PICTURE {
                return Err(format!(
                    "its picture clause's predefined body is {} bytes, past this reader's {MAX_PICTURE}",
                    body.len()
                ));
            }
            pieces.push(clause(
                &body,
                category,
                (hint, purpose),
                clause_locale,
                locales,
            )?);
            rest = &rest[used + close + 1..];
            continue;
        }
        if is_break_space(c) || matches!(c, ',' | '-' | ':' | '/' | '.') {
            literal.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        return Err(format!(
            "its picture clause {alternative:?} holds {c:?} outside its braces, which XFA 3.3 \
             page 1153 reserves"
        ));
    }
    if !literal.is_empty() {
        pieces.push(Piece::Literal(literal));
    }
    Ok(pieces)
}

/// A quoted literal at the start of `text`: its content and the bytes it used. Page 1152: two
/// quotes stand for one.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every offset is a position inside the picture text, bounded by MAX_PICTURE bytes"
)]
fn quoted(text: &str) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if c == '\'' {
            if chars.peek().is_some_and(|&(_, next)| next == '\'') {
                out.push('\'');
                chars.next();
            } else {
                return Ok((out, at + 1));
            }
        } else {
            out.push(c);
        }
    }
    if text == "''" {
        return Ok(("'".to_owned(), 2));
    }
    Err("its picture clause opens a quoted literal it does not close".to_owned())
}

/// A predefined clause's pattern from the locale (pages 1155–1156). `medium` is the locale set's
/// `med`; `default` is implementation-defined there, and this program takes `med`; `num.integer`
/// is the integer part of the `numeric` pattern and `num.decimal` the whole of it.
fn predefined(
    category: Option<Category>,
    sub: &str,
    locale: &str,
    locales: &LocaleSet,
) -> Result<String, String> {
    let date_or_time = |which| -> Result<String, String> {
        let name = match sub {
            "short" | "long" | "full" => sub,
            "medium" | "default" => "med",
            _ => {
                return Err(format!(
                    "its picture clause names no predefined {sub} picture"
                ));
            }
        };
        locales.pattern(locale, which, name).map(str::to_owned)
    };
    match category {
        Some(Category::Date) => date_or_time(Patterns::Date),
        Some(Category::Time) => date_or_time(Patterns::Time),
        Some(Category::Num) => {
            let (name, integer) = match sub {
                "integer" => ("numeric", true),
                "decimal" => ("numeric", false),
                "currency" | "percent" => (sub, false),
                _ => return Err(format!("its picture clause names no predefined num.{sub}")),
            };
            let pattern = locales.pattern(locale, Patterns::Number, name)?;
            Ok(if integer {
                // Page 1156: "The integer part of it is used for num.integer formatting" — each
                // alternative without its radix and the fraction digits after it, the symbols
                // that follow them (a closing bracket, a sign) kept.
                split_unquoted(pattern, '|')
                    .into_iter()
                    .map(|part| match part.split_once('.') {
                        Some((whole, after)) => {
                            whole.to_owned() + after.trim_start_matches(['8', '9', 'z', 'Z'])
                        }
                        None => part.to_owned(),
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            } else {
                pattern.to_owned()
            })
        }
        _ => Err(format!(
            "its picture clause names a predefined {sub} picture of a category that has none"
        )),
    }
}

/// One matcher of a clause's body.
#[derive(Debug, Clone)]
enum Token {
    /// Text matched exactly and contributing nothing (page 1152).
    Literal(String),
    /// `?`: any one character.
    Any,
    /// `*` (zero or more) and `+` (one or more) whitespace characters.
    Spaces(usize),
    /// A date or time number of `min..=max` ASCII digits, into `field`, within `range`.
    Digits(Field, usize, usize, (u16, u16)),
    /// A name from a locale list, its index into `field` (offset by `base`).
    Name(Field, Vec<String>, u16),
    /// A numeric digit: `9` required; `z` and `8` optional; `Z` a digit or a space; `8` right
    /// of the radix writes every fraction digit the value states (page 1180).
    NumDigit {
        required: bool,
        space: bool,
        expands: bool,
    },
    /// The grouping separator, optional until a digit has been read.
    Grouping(String),
    /// The radix: the locale's for `.`; implied as well for `V` and `v` when parsing, and for
    /// `v` alone when formatting (page 1178).
    Radix(String, bool, bool),
    /// `S` and `s`: a minus or a plus, `S` a space as well, either nothing (page 1182's `S9999`).
    Sign(String, bool),
    /// `CR`, `DB` (or spaces) and `cr`, `db` (or nothing): the text that marks a negative.
    Negative(&'static str, bool),
    /// `(` and `)`: a negative's brackets, or a space, or nothing.
    Bracket(bool),
    /// `$`, `$$` and `%`: a locale symbol; `%` makes the value a percentage.
    Symbol(String, bool),
    /// A text symbol: `A` alphabetic, `X` any, `O` and `0` alphanumeric, `9` a digit.
    Character(fn(char) -> bool),
}

/// Which part of a date or time a symbol supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Day,
    DayOfYear,
    Month,
    Weekday,
    IsoWeekday,
    Year2,
    Year4,
    Era,
    Hour12,
    Hour11,
    Hour23,
    Hour24,
    Minute,
    Second,
    Millisecond,
    Meridiem,
}

impl Field {
    /// The kind page 1171 lets appear once in a clause read for parsing.
    const fn kind(self) -> u8 {
        match self {
            Self::Day | Self::DayOfYear => 0,
            Self::Month => 1,
            Self::Weekday | Self::IsoWeekday => 2,
            Self::Year2 | Self::Year4 => 3,
            Self::Era => 4,
            Self::Hour12 | Self::Hour11 | Self::Hour23 | Self::Hour24 => 5,
            Self::Minute => 6,
            Self::Second => 7,
            Self::Millisecond => 8,
            Self::Meridiem => 9,
        }
    }
}

/// A clause's body read under its category, or under the category its symbols allow.
fn clause(
    body: &str,
    category: Option<Category>,
    (hint, purpose): (Hint, Purpose),
    locale: &str,
    locales: &LocaleSet,
) -> Result<Piece, String> {
    if let Some(category) = category {
        return Ok(Piece::Clause(
            category,
            tokens(body, category, purpose, locale, locales)?,
        ));
    }
    let mut readings = Vec::new();
    let mut errors = Vec::new();
    for category in [
        Category::Date,
        Category::Time,
        Category::Num,
        Category::Text,
    ] {
        match tokens(body, category, purpose, locale, locales) {
            Ok(tokens) if tokens.iter().any(is_symbol) => readings.push((category, tokens)),
            Ok(_) => {}
            Err(error) => errors.push((category, error)),
        }
    }
    let chosen = if readings.len() == 1 {
        readings.pop()
    } else {
        readings
            .iter()
            .position(|(c, _)| Some(*c) == hint)
            .map(|at| readings.swap_remove(at))
    };
    match chosen {
        Some((category, tokens)) => Ok(Piece::Clause(category, tokens)),
        // The field's own category says best why its picture does not read; without one, each
        // category's reason is given.
        None if readings.is_empty() => Err(match errors.iter().find(|(c, _)| Some(*c) == hint) {
            Some((_, error)) => error.clone(),
            None if errors.is_empty() => {
                format!("its picture clause {body:?} holds no picture symbol")
            }
            None => errors
                .iter()
                .map(|(_, error)| error.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        }),
        None => Err(format!(
            "its picture clause {body:?} reads as more than one category and states none, which \
             XFA 3.3 page 1157 makes an error"
        )),
    }
}

const fn is_symbol(token: &Token) -> bool {
    !matches!(token, Token::Literal(_) | Token::Any | Token::Spaces(_))
}

/// The separators page 1168 (and its kin for each category) treat as literals.
fn separator(c: char, category: Category) -> bool {
    match c {
        '-' | ':' | '/' | ' ' => true,
        ',' | '.' => !matches!(category, Category::Num | Category::Null | Category::Zero),
        _ => false,
    }
}

/// A clause's body as tokens of `category`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every offset is a position inside the picture text, bounded by MAX_PICTURE bytes"
)]
fn tokens(
    body: &str,
    category: Category,
    purpose: Purpose,
    locale: &str,
    locales: &LocaleSet,
) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = body.chars().collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut after_one_letter = false;
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let run = chars[at..].iter().take_while(|&&d| d == c).count();
        let mut used = 1;
        let token = match c {
            '\'' => {
                let text: String = chars[at..].iter().collect();
                let (literal, bytes) = quoted(&text)?;
                used = text[..bytes].chars().count();
                Token::Literal(literal)
            }
            '?' => Token::Any,
            '*' => Token::Spaces(0),
            '+' => Token::Spaces(1),
            c if separator(c, category) => Token::Literal(c.to_string()),
            _ => {
                let (token, length) = symbol(&chars[at..], run, category, locale, locales)?;
                used = length;
                if let Token::Digits(field, ..) | Token::Name(field, ..) = &token
                    && !seen.insert(field.kind())
                    && purpose == Purpose::Parse
                {
                    return Err(format!(
                        "its picture clause states the same kind of date or time symbol twice, \
                         which XFA 3.3 page 1171 makes unacceptable for parsing ({body:?})"
                    ));
                }
                token
            }
        };
        // Page 1171's EXAMPLE 26.16: "Date picture clauses with adjacent one letter picture
        // symbols are ambiguous", `YYMD` reading "99121" as either of two dates. Its heading
        // calls them unacceptably ambiguous rather than saying a processor shall refuse them;
        // this reader refuses one for parsing, as it refuses the repeated kinds beside it, rather
        // than choosing a date the picture does not determine (ADR 9015).
        let one_letter = category == Category::Date
            && used == 1
            && matches!(token, Token::Digits(..) | Token::Name(..));
        if one_letter && after_one_letter && purpose == Purpose::Parse {
            return Err(format!(
                "its date picture puts two one-letter symbols side by side, which XFA 3.3 page \
                 1171 calls unacceptably ambiguous ({body:?})"
            ));
        }
        after_one_letter = one_letter;
        out.push(token);
        at += used;
    }
    if category == Category::Num {
        acceptable_number(&out)?;
    }
    if category == Category::Time && purpose == Purpose::Parse {
        let meridiem = seen.contains(&Field::Meridiem.kind());
        let twelve = out
            .iter()
            .any(|t| matches!(t, Token::Digits(Field::Hour12 | Field::Hour11, ..)));
        if twelve && !meridiem {
            return Err(
                "its time picture states an hour of the meridiem without the meridiem, which \
                 XFA 3.3 page 1175 makes invalid for parsing"
                    .to_owned(),
            );
        }
    }
    if purpose == Purpose::Format {
        // not a repair: the position of a token in this reader's own list, none meaning no radix,
        // not a file value.
        let radix = out
            .iter()
            .position(|t| matches!(t, Token::Radix(..)))
            .unwrap_or(out.len());
        if out[..radix]
            .iter()
            .any(|t| matches!(t, Token::NumDigit { expands: true, .. }))
        {
            return Err(
                "its numeric picture puts an 8 left of the radix, whose meaning XFA 3.3 page 1181 \
                 leaves undefined"
                    .to_owned(),
            );
        }
    }
    let variable = out
        .iter()
        .filter(|t| {
            matches!(t, Token::Digits(_, min, max, _) if min != max)
                || matches!(t, Token::Name(..) | Token::Spaces(_))
        })
        .count();
    if variable > MAX_VARIABLE {
        return Err(format!(
            "its picture clause holds {variable} symbols of variable width, past this reader's \
             {MAX_VARIABLE}"
        ));
    }
    Ok(out)
}

/// Page 1181's *Requirements for Acceptable Number Picture Clauses*, for output and input alike:
/// "When the parentheses picture symbols are used in a numeric picture clause, they must be
/// paired, left with right, and must enclose all occurrences of 9, z, and Z picture symbols";
/// "When the 8 picture symbol is used in a numeric picture clause, it must not be intermixed to
/// the right of the . picture symbol with either 9 or Z picture symbols"; and "When the % picture
/// symbol is used in a numeric picture clause, it must follow all occurrences of the 9, z, and Z
/// picture symbols". The `E` rule beside them needs no check: this reader refuses `E` itself.
fn acceptable_number(tokens: &[Token]) -> Result<(), String> {
    // `9`, `z` and `Z`: every digit symbol but `8`, the one that expands.
    let place = |t: &Token| matches!(t, Token::NumDigit { expands: false, .. });
    let unacceptable = |rule: &str| {
        Err(format!(
            "its numeric picture {rule}, which XFA 3.3 page 1181 makes unacceptable"
        ))
    };
    let opens: Vec<usize> = (0..tokens.len())
        .filter(|&at| matches!(tokens.get(at), Some(Token::Bracket(true))))
        .collect();
    let closes: Vec<usize> = (0..tokens.len())
        .filter(|&at| matches!(tokens.get(at), Some(Token::Bracket(false))))
        .collect();
    // One pair: the parentheses are one negative's marks (page 1178), so a second pair is no
    // pairing this reader can enclose the digits with.
    match (opens.as_slice(), closes.as_slice()) {
        ([], []) => {}
        ([open], [close]) if open < close => {
            let outside = tokens
                .iter()
                .enumerate()
                .any(|(at, t)| place(t) && (at < *open || at > *close));
            if outside {
                return unacceptable("leaves a 9, z or Z outside its parentheses");
            }
        }
        _ => return unacceptable("does not pair its parentheses left with right"),
    }
    if let Some(percent) = tokens
        .iter()
        .position(|t| matches!(t, Token::Symbol(_, true)))
        && tokens
            .get(percent..)
            .is_some_and(|after| after.iter().any(place))
    {
        return unacceptable("puts a 9, z or Z after its %");
    }
    if let Some(radix) = tokens.iter().position(|t| matches!(t, Token::Radix(..)))
        && let Some(fraction) = tokens.get(radix..)
        && fraction
            .iter()
            .any(|t| matches!(t, Token::NumDigit { expands: true, .. }))
        && fraction.iter().any(|t| {
            matches!(
                t,
                Token::NumDigit { required: true, .. } | Token::NumDigit { space: true, .. }
            )
        })
    {
        return unacceptable("mixes an 8 with a 9 or a Z right of its radix");
    }
    Ok(())
}

fn unread(c: char, category: Category) -> String {
    format!(
        "its {} picture uses {c:?}, which this program's picture reader does not read",
        match category {
            Category::Date => "date",
            Category::Time => "time",
            Category::Num => "numeric",
            Category::Text => "text",
            Category::Null => "null",
            Category::Zero => "zero",
        }
    )
}

/// The token a run of `run` letters `c` makes in `category`, and the characters it used.
fn symbol(
    chars: &[char],
    run: usize,
    category: Category,
    locale: &str,
    locales: &LocaleSet,
) -> Result<(Token, usize), String> {
    // not a repair: the caller hands this function a nonempty run of the picture, so the space is
    // unreachable.
    let c = chars.first().copied().unwrap_or(' ');
    let digits = |field, min, max, range| Ok((Token::Digits(field, min, max, range), run));
    let names = |field, list, base| -> Result<(Token, usize), String> {
        Ok((
            Token::Name(field, locales.names(locale, list)?.to_vec(), base),
            run,
        ))
    };
    match (category, c, run) {
        (Category::Date, 'D', 1) => digits(Field::Day, 1, 2, (1, 31)),
        (Category::Date, 'D', 2) => digits(Field::Day, 2, 2, (1, 31)),
        (Category::Date, 'J', 1) => digits(Field::DayOfYear, 1, 3, (1, 366)),
        (Category::Date, 'J', 3) => digits(Field::DayOfYear, 3, 3, (1, 366)),
        (Category::Date, 'M', 1) => digits(Field::Month, 1, 2, (1, 12)),
        (Category::Date, 'M', 2) => digits(Field::Month, 2, 2, (1, 12)),
        (Category::Date, 'M', 3) => names(Field::Month, Names::MonthsAbbr, 1),
        (Category::Date, 'M', 4) => names(Field::Month, Names::Months, 1),
        (Category::Date, 'E', 1) => digits(Field::Weekday, 1, 1, (1, 7)),
        (Category::Date, 'E', 3) => names(Field::Weekday, Names::DaysAbbr, 1),
        (Category::Date, 'E', 4) => names(Field::Weekday, Names::Days, 1),
        (Category::Date, 'e', 1) => digits(Field::IsoWeekday, 1, 1, (1, 7)),
        (Category::Date, 'G', 1) => names(Field::Era, Names::Eras, 0),
        (Category::Date, 'Y', 2) => digits(Field::Year2, 2, 2, (0, 99)),
        (Category::Date, 'Y', 4) => digits(Field::Year4, 4, 4, (0, 9999)),
        (Category::Time, 'h', 1) => digits(Field::Hour12, 1, 2, (1, 12)),
        (Category::Time, 'h', 2) => digits(Field::Hour12, 2, 2, (1, 12)),
        (Category::Time, 'k', 1) => digits(Field::Hour11, 1, 2, (0, 11)),
        (Category::Time, 'k', 2) => digits(Field::Hour11, 2, 2, (0, 11)),
        (Category::Time, 'H', 1) => digits(Field::Hour23, 1, 2, (0, 23)),
        (Category::Time, 'H', 2) => digits(Field::Hour23, 2, 2, (0, 23)),
        (Category::Time, 'K', 1) => digits(Field::Hour24, 1, 2, (1, 24)),
        (Category::Time, 'K', 2) => digits(Field::Hour24, 2, 2, (1, 24)),
        (Category::Time, 'M', 1) => digits(Field::Minute, 1, 2, (0, 59)),
        (Category::Time, 'M', 2) => digits(Field::Minute, 2, 2, (0, 59)),
        (Category::Time, 'S', 1) => digits(Field::Second, 1, 2, (0, 59)),
        (Category::Time, 'S', 2) => digits(Field::Second, 2, 2, (0, 59)),
        (Category::Time, 'F', 3) => digits(Field::Millisecond, 3, 3, (0, 999)),
        (Category::Time, 'A', 1) => names(Field::Meridiem, Names::Meridiems, 0),
        // Page 1184: a null or a zero clause "may use any of the symbols defined for numeric
        // picture clauses".
        (Category::Num | Category::Null | Category::Zero, _, _) => {
            num_symbol(chars, locale, locales)
        }
        (Category::Text, 'A', _) => Ok((Token::Character(char::is_alphabetic), 1)),
        (Category::Text, 'X', _) => Ok((Token::Character(|_| true), 1)),
        (Category::Text, 'O' | '0', _) => Ok((Token::Character(char::is_alphanumeric), 1)),
        (Category::Text, '9', _) => Ok((Token::Character(|c| c.is_ascii_digit()), 1)),
        _ => Err(unread(c, category)),
    }
}

/// One numeric symbol of pages 1177–1178 at the start of `chars`.
fn num_symbol(chars: &[char], locale: &str, locales: &LocaleSet) -> Result<(Token, usize), String> {
    // not a repair: the caller hands this function a nonempty run of the picture, so the space is
    // unreachable.
    let c = chars.first().copied().unwrap_or(' ');
    let next = chars.get(1).copied();
    let symbol = |name| locales.symbol(locale, false, name).map(str::to_owned);
    Ok(match (c, next) {
        ('9', _) => (
            Token::NumDigit {
                required: true,
                space: false,
                expands: false,
            },
            1,
        ),
        ('z' | '8', _) => (
            Token::NumDigit {
                required: false,
                space: false,
                expands: c == '8',
            },
            1,
        ),
        // Page 1177 gives `Z`'s input parsing as "a single digit or a space" where `z`'s is "a
        // single digit or nothing", and page 1179 says the two symbols' differences "do not affect
        // the parsing of input, only the formatting of output". The text contradicts itself, so
        // this is a choice (ADR 9014): `Z` reads a digit, a space or nothing, each sentence's
        // reading accepted, so that `Z` and `z` read alike wherever page 1179 asks and a space
        // `Z` formatted reads back as page 1177 asks.
        ('Z', _) => (
            Token::NumDigit {
                required: false,
                space: true,
                expands: false,
            },
            1,
        ),
        (',', _) => (Token::Grouping(symbol("grouping")?), 1),
        ('.', _) => (Token::Radix(symbol("decimal")?, false, false), 1),
        ('V' | 'v', _) => (Token::Radix(symbol("decimal")?, true, c == 'v'), 1),
        ('S', _) => (Token::Sign(symbol("minus")?, true), 1),
        ('s', _) => (Token::Sign(symbol("minus")?, false), 1),
        ('C', Some('R')) => (Token::Negative("CR", true), 2),
        ('c', Some('r')) => (Token::Negative("CR", false), 2),
        ('D', Some('B')) => (Token::Negative("DB", true), 2),
        ('d', Some('b')) => (Token::Negative("DB", false), 2),
        ('(', _) => (Token::Bracket(true), 1),
        (')', _) => (Token::Bracket(false), 1),
        ('$', Some('$')) => (
            Token::Symbol(locales.symbol(locale, true, "isoname")?.to_owned(), false),
            2,
        ),
        ('$', _) => (
            Token::Symbol(locales.symbol(locale, true, "symbol")?.to_owned(), false),
            1,
        ),
        ('%', _) => (Token::Symbol(symbol("percent")?, true), 1),
        _ => return Err(unread(c, Category::Num)),
    })
}

/// What a match has read so far.
#[derive(Debug, Clone, Default)]
struct Read {
    fields: Vec<(Field, u16)>,
    negative: bool,
    whole: String,
    fraction: Option<String>,
    percent: bool,
    bracket_open: bool,
    text: String,
    /// The canonical values of the clauses already read, by category.
    done: Vec<(Category, String)>,
}

impl Read {
    fn field(&self, wanted: Field) -> Option<u16> {
        self.fields
            .iter()
            .find(|(f, _)| *f == wanted)
            .map(|&(_, v)| v)
    }
}

/// Matches `input` against an alternative's pieces, in order, and writes its canonical value:
/// `Ok(None)` where it does not match. The steps it took are added to `steps`.
///
/// # Errors
///
/// A sentence where the match passed [`MAX_STEPS`] before it was decided.
fn parse_clauses(
    pieces: &[Piece],
    input: &str,
    steps: &mut usize,
) -> Result<Option<String>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut walker = Walker {
        pieces,
        input: &chars,
        failed: HashSet::new(),
        steps: 0,
    };
    let found = walker.walk(0, 0, 0, Read::default());
    *steps = steps.saturating_add(walker.steps);
    if walker.steps > MAX_STEPS {
        return Err(format!(
            "matching its value against its picture clause took past this reader's {MAX_STEPS} steps"
        ));
    }
    let Some(read) = found else {
        return Ok(None);
    };
    Ok(whole_value(&read))
}

/// The canonical value of a whole match.
fn whole_value(read: &Read) -> Option<String> {
    let of = |wanted| read.done.iter().find(|(c, _)| *c == wanted).map(|(_, v)| v);
    match (of(Category::Date), of(Category::Time)) {
        // Page 1157: a date clause and a time clause compounded read a date-time (page 1047).
        (Some(date), Some(time)) => Some(format!("{date}T{time}")),
        _ => read.done.first().map(|(_, value)| value.clone()),
    }
}

/// A failed position of a numeric or text clause: the piece, the token, the character, and the
/// state the rest of the match depends on — whether an integer digit and a fraction digit have
/// been read, and whether a bracket is open.
type Position = (usize, usize, usize, bool, bool, bool);

/// One way a token may match: the characters it takes, and how it changes what is read.
type Choice<'a> = (usize, Box<dyn Fn(&mut Read) + 'a>);

/// The backtracking match over one alternative. A numeric or text clause's failures are
/// remembered by [`Position`], so a run of optional digits costs the product of its length and
/// the input's rather than a power; a date or time clause's are not, because its validity is
/// decided once the whole clause is read, and [`MAX_STEPS`] bounds it.
struct Walker<'a> {
    pieces: &'a [Piece],
    input: &'a [char],
    failed: HashSet<Position>,
    /// The positions walked so far; past [`MAX_STEPS`] every position fails, which ends the walk.
    steps: usize,
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "positions are inside the input, piece and token indices inside their slices, and \
              a name's index is under the thirteen a locale list holds"
)]
impl Walker<'_> {
    /// Counts one step of the walk; `false` once the walk is past [`MAX_STEPS`].
    fn charge(&mut self) -> bool {
        self.steps = self.steps.saturating_add(1);
        self.steps <= MAX_STEPS
    }

    /// The input's next `length` characters as text, where there are that many.
    fn ahead(&self, at: usize, length: usize) -> Option<String> {
        self.input.get(at..at + length).map(|s| s.iter().collect())
    }

    /// Whether `text` stands at `at`; the characters it takes.
    fn stands(&self, at: usize, text: &str) -> Option<usize> {
        let length = text.chars().count();
        (length > 0 && self.ahead(at, length).as_deref() == Some(text)).then_some(length)
    }

    /// Piece `p`, token `t` of it, at character `at`.
    fn walk(&mut self, p: usize, t: usize, at: usize, read: Read) -> Option<Read> {
        if !self.charge() {
            return None;
        }
        let Some(piece) = self.pieces.get(p) else {
            return (at == self.input.len()).then_some(read);
        };
        match piece {
            Piece::Literal(text) => {
                let length = self.stands(at, text)?;
                self.walk(p + 1, 0, at + length, read)
            }
            Piece::Clause(category, tokens) => {
                let memo = matches!(category, Category::Num | Category::Text);
                let key = (
                    p,
                    t,
                    at,
                    read.whole.is_empty(),
                    read.fraction.as_deref().is_some_and(|f| !f.is_empty()),
                    read.bracket_open,
                );
                if memo && self.failed.contains(&key) {
                    return None;
                }
                let result = self.step(p, *category, tokens, t, at, read);
                if memo && result.is_none() {
                    self.failed.insert(key);
                }
                result
            }
        }
    }

    /// Each choice of `options` — the characters a token takes, and how it changes what is
    /// read — tried in order.
    fn first(
        &mut self,
        p: usize,
        t: usize,
        at: usize,
        read: &Read,
        options: Vec<Choice<'_>>,
    ) -> Option<Read> {
        for (width, change) in options {
            let mut read = read.clone();
            change(&mut read);
            if let Some(found) = self.walk(p, t + 1, at + width, read) {
                return Some(found);
            }
        }
        None
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per token of pages 1152, 1167, 1173, 1177–1178 and 1183, read together"
    )]
    fn step(
        &mut self,
        p: usize,
        category: Category,
        tokens: &[Token],
        t: usize,
        at: usize,
        read: Read,
    ) -> Option<Read> {
        let Some(token) = tokens.get(t) else {
            // The clause is read; its value is decided and the next piece begins.
            let value = finish(category, &read)?;
            let mut done = read.done;
            done.push((category, value));
            return self.walk(
                p + 1,
                0,
                at,
                Read {
                    done,
                    ..Read::default()
                },
            );
        };
        let here = self.input.get(at).copied();
        let keep = || -> Box<dyn Fn(&mut Read)> { Box::new(|_| {}) };
        let mut options: Vec<Choice<'_>> = Vec::new();
        match token {
            Token::Literal(text) => {
                options.push((self.stands(at, text)?, keep()));
            }
            Token::Any => {
                here?;
                options.push((1, keep()));
            }
            Token::Spaces(min) => {
                let available = self.input[at..]
                    .iter()
                    .take_while(|&&c| is_break_space(c))
                    .count();
                for n in *min..=available {
                    options.push((n, keep()));
                }
            }
            Token::Digits(field, min, max, (low, high)) => {
                for n in (*min..=*max).rev() {
                    let Some(digits) = self.ahead(at, n) else {
                        continue;
                    };
                    if !digits.chars().all(|c| c.is_ascii_digit()) {
                        continue;
                    }
                    let Ok(value) = digits.parse::<u16>() else {
                        continue;
                    };
                    if (*low..=*high).contains(&value) {
                        let field = *field;
                        options.push((
                            n,
                            Box::new(move |r: &mut Read| r.fields.push((field, value))),
                        ));
                    }
                }
            }
            Token::Name(field, names, base) => {
                for (index, name) in names.iter().enumerate() {
                    let length = name.chars().count();
                    let matches = self.ahead(at, length).is_some_and(|slice| {
                        length > 0 && slice.to_lowercase() == name.to_lowercase()
                    });
                    let Ok(index) = u16::try_from(index) else {
                        continue;
                    };
                    if matches {
                        let (field, value) = (*field, index + *base);
                        options.push((
                            length,
                            Box::new(move |r: &mut Read| r.fields.push((field, value))),
                        ));
                    }
                }
            }
            Token::NumDigit {
                required,
                space,
                expands,
            } => {
                // Page 1177: an `8` right of the radix parses as it formats, every fraction digit
                // there is, so it may read a digit and stay where it is. Staying is tried longest
                // run first, each length then taking the token's own choices where the run stops,
                // as reading one digit and walking the same token again would; a loop rather than
                // that recursion, so a long fraction costs no stack per digit.
                if *expands && read.fraction.is_some() {
                    let run = self.input.get(at..).map_or(0, |rest| {
                        rest.iter().take_while(|c| c.is_ascii_digit()).count()
                    });
                    let mut more = read.clone();
                    if let (Some(fraction), Some(digits)) =
                        (&mut more.fraction, self.input.get(at..at + run))
                    {
                        fraction.extend(digits);
                    }
                    for stayed in (1..=run).rev() {
                        if !self.charge() {
                            return None;
                        }
                        let there = self.input.get(at + stayed).copied();
                        let options = num_digit_choices(there, *required, *space);
                        if let Some(found) = self.first(p, t, at + stayed, &more, options) {
                            return Some(found);
                        }
                        if let Some(fraction) = &mut more.fraction {
                            fraction.pop();
                        }
                    }
                }
                options.extend(num_digit_choices(here, *required, *space));
            }
            Token::Grouping(symbol) => {
                if let Some(length) = self.stands(at, symbol) {
                    options.push((length, keep()));
                }
                if read.whole.is_empty() {
                    options.push((0, keep()));
                }
            }
            Token::Radix(symbol, implied, _) => {
                let start = || -> Box<dyn Fn(&mut Read)> {
                    Box::new(|r: &mut Read| r.fraction = Some(String::new()))
                };
                if let Some(length) = self.stands(at, symbol) {
                    options.push((length, start()));
                }
                if *implied {
                    options.push((0, start()));
                }
                // A radix may be absent where every fraction symbol after it is optional —
                // page 1179's `z` that leaves the radix out of a number that has none, read
                // for parsing as for formatting.
                if tokens[t + 1..]
                    .iter()
                    .all(|t| !matches!(t, Token::NumDigit { required: true, .. }))
                {
                    options.push((0, keep()));
                }
            }
            Token::Sign(minus, space) => {
                if let Some(length) = self.stands(at, minus) {
                    options.push((length, Box::new(|r: &mut Read| r.negative = true)));
                }
                if here == Some('+') || (*space && here == Some(' ')) {
                    options.push((1, keep()));
                }
                options.push((0, keep()));
            }
            Token::Negative(text, spaces) => {
                if self.stands(at, text).is_some() {
                    options.push((2, Box::new(|r: &mut Read| r.negative = true)));
                }
                if *spaces && self.stands(at, "  ").is_some() {
                    options.push((2, keep()));
                }
                options.push((0, keep()));
            }
            Token::Bracket(true) => {
                if here == Some('(') {
                    options.push((
                        1,
                        Box::new(|r: &mut Read| {
                            r.bracket_open = true;
                            r.negative = true;
                        }),
                    ));
                }
                if here == Some(' ') {
                    options.push((1, keep()));
                }
                options.push((0, keep()));
            }
            Token::Bracket(false) => {
                if read.bracket_open {
                    if here == Some(')') {
                        options.push((1, Box::new(|r: &mut Read| r.bracket_open = false)));
                    }
                } else {
                    if here == Some(' ') {
                        options.push((1, keep()));
                    }
                    options.push((0, keep()));
                }
            }
            Token::Symbol(symbol, percent) => {
                let length = self.stands(at, symbol)?;
                let percent = *percent;
                options.push((length, Box::new(move |r: &mut Read| r.percent |= percent)));
            }
            Token::Character(accepts) => {
                let c = here.filter(|&c| accepts(c))?;
                options.push((1, Box::new(move |r: &mut Read| r.text.push(c))));
            }
        }
        self.first(p, t, at, &read, options)
    }
}

/// A numeric digit token's choices at a character `here`: a digit read into the whole or the
/// fraction, a space where the token admits one, and nothing where the digit is optional
/// (pages 1177-1178).
fn num_digit_choices<'a>(here: Option<char>, required: bool, space: bool) -> Vec<Choice<'a>> {
    let mut options: Vec<Choice<'a>> = Vec::new();
    if let Some(digit) = here.filter(char::is_ascii_digit) {
        options.push((
            1,
            Box::new(move |r: &mut Read| match &mut r.fraction {
                Some(fraction) => fraction.push(digit),
                None => r.whole.push(digit),
            }),
        ));
    }
    if space && here == Some(' ') {
        options.push((1, Box::new(|_| {})));
    }
    if !required {
        options.push((0, Box::new(|_| {})));
    }
    options
}

/// A clause's canonical value from what it read, `None` where what it read is no value of its
/// kind: a date that does not exist, a weekday that disagrees with its date, a year before the
/// common era, a number with no digit.
fn finish(category: Category, read: &Read) -> Option<String> {
    match category {
        Category::Date => date(read).map(Date::write),
        Category::Time => time(read).map(Time::write),
        Category::Num => {
            if read.whole.is_empty() && read.fraction.as_deref().is_none_or(str::is_empty) {
                return None;
            }
            if read.bracket_open {
                return None;
            }
            let (whole, fraction) = if read.percent {
                // not a repair: a number with no fraction digits has an empty fraction, not a value
                // the file states.
                hundredth(&read.whole, read.fraction.as_deref().unwrap_or(""))
            } else {
                (read.whole.clone(), read.fraction.clone())
            };
            Some(canonical::number(
                read.negative,
                &whole,
                fraction.as_deref(),
            ))
        }
        Category::Text => Some(read.text.clone()),
        // Page 1184: a null clause matches a null value, which the data writes as nothing, and
        // a zero clause a zero.
        Category::Null => Some(String::new()),
        Category::Zero => (read.whole.bytes().all(|b| b == b'0')
            && read
                .fraction
                .as_deref()
                .is_none_or(|f| f.bytes().all(|b| b == b'0')))
        .then(|| "0".to_owned()),
    }
}

/// A percentage's digits divided by a hundred. Page 1181's prose says the value is multiplied
/// on input and divided on output; its EXAMPLE 26.27 reads `12%` as `0.12` and `1,234.5%` as
/// `12.345`, which is the only reading under which `12%` means twelve hundredths, so this follows
/// the example.
fn hundredth(whole: &str, fraction: &str) -> (String, Option<String>) {
    let padded = format!("{whole:0>3}");
    // `padded` holds at least three ASCII digits.
    let split = padded.len().saturating_sub(2);
    (
        padded[..split].to_owned(),
        Some(format!("{}{fraction}", &padded[split..])),
    )
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "a two-digit year is under 100 and a weekday at most 7"
)]
fn date(read: &Read) -> Option<Date> {
    // Page 1171's century split: 00–29 are 2000–2029, 30–99 are 1930–1999.
    let year = match (read.field(Field::Year4), read.field(Field::Year2)) {
        (Some(year), _) => year,
        (None, Some(short)) if short < 30 => 2000 + short,
        (None, Some(short)) => 1900 + short,
        (None, None) => return None,
    };
    // Era 0 is the first of the locale's `eraNames`, before the common era; chapter 24 writes no
    // such year.
    if read.field(Field::Era) == Some(0) {
        return None;
    }
    let (month, day) = match (
        read.field(Field::Month),
        read.field(Field::Day),
        read.field(Field::DayOfYear),
    ) {
        // Page 1171's EXAMPLE 26.18 names `JJJ` with `DD` as two symbols for one kind of data;
        // a month stated beside a day of the year is not refused, as page 1171 does not name
        // it, but it must be the ordinal's own month, as a stated weekday must be its date's.
        (stated, None, Some(ordinal)) => {
            let (month, day) = canonical::from_day_of_year(year, ordinal)?;
            if stated.is_some_and(|stated| stated != u16::from(month)) {
                return None;
            }
            (Some(month), Some(day))
        }
        (Some(month), day, None) => (
            // not a repair: a month or day outside u8 is refused (None), nothing is put in its
            // place.
            Some(u8::try_from(month).ok()?),
            day.map(u8::try_from).transpose().ok()?,
        ),
        (None, None, None) => (None, None),
        _ => return None,
    };
    if let (Some(month), Some(day)) = (month, day) {
        if day > canonical::days_in_month(year, month) {
            return None;
        }
        let weekday = canonical::weekday(year, month, day);
        if read
            .field(Field::Weekday)
            .is_some_and(|stated| stated != u16::from(weekday))
        {
            return None;
        }
        // `e` counts from Monday (page 1168).
        if read
            .field(Field::IsoWeekday)
            .is_some_and(|stated| stated != u16::from((weekday + 5) % 7 + 1))
        {
            return None;
        }
    } else if read.field(Field::Weekday).is_some() || read.field(Field::IsoWeekday).is_some() {
        return None;
    }
    if month.is_none() && day.is_none() && read.field(Field::Day).is_some() {
        return None;
    }
    Some(Date { year, month, day })
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "an hour of the meridiem is at most 12 and of the day at most 24"
)]
fn time(read: &Read) -> Option<Time> {
    let pm = read.field(Field::Meridiem) == Some(1);
    let hour = match (
        read.field(Field::Hour23),
        read.field(Field::Hour24),
        read.field(Field::Hour12),
        read.field(Field::Hour11),
    ) {
        (Some(hour), ..) => hour,
        (None, Some(hour), ..) => hour % 24,
        (None, None, Some(hour), _) => hour % 12 + if pm { 12 } else { 0 },
        (None, None, None, Some(hour)) => hour + if pm { 12 } else { 0 },
        _ => return None,
    };
    let minute = read.field(Field::Minute);
    let second = read.field(Field::Second).filter(|_| minute.is_some());
    let millisecond = read.field(Field::Millisecond).filter(|_| second.is_some());
    Some(Time {
        // not a repair: an hour, minute or second outside u8 is refused (None), nothing is put in
        // its place.
        hour: u8::try_from(hour).ok()?,
        minute: minute.map(u8::try_from).transpose().ok()?,
        second: second.map(u8::try_from).transpose().ok()?,
        millisecond,
    })
}

#[cfg(test)]
mod tests {
    use super::{Category, Hint, canonicalize, format};
    use crate::locale::LocaleSet;
    use crate::xml::parse;

    /// An `en_US` and an `fr_FR` locale, spelled with the symbols chapter 26's examples assume.
    fn locales() -> LocaleSet {
        let text = "<localeSet>\
            <locale name=\"en_US\"><calendarSymbols>\
            <monthNames><month>January</month><month>February</month><month>March</month>\
            <month>April</month><month>May</month><month>June</month><month>July</month>\
            <month>August</month><month>September</month><month>October</month>\
            <month>November</month><month>December</month></monthNames>\
            <monthNames abbr=\"1\"><month>Jan</month><month>Feb</month><month>Mar</month>\
            <month>Apr</month><month>May</month><month>Jun</month><month>Jul</month>\
            <month>Aug</month><month>Sep</month><month>Oct</month><month>Nov</month>\
            <month>Dec</month></monthNames>\
            <dayNames><day>Sunday</day><day>Monday</day><day>Tuesday</day><day>Wednesday</day>\
            <day>Thursday</day><day>Friday</day><day>Saturday</day></dayNames>\
            <meridiemNames><meridiem>AM</meridiem><meridiem>PM</meridiem></meridiemNames>\
            <eraNames><era>BC</era><era>AD</era></eraNames></calendarSymbols>\
            <datePatterns><datePattern name=\"med\">MMM D, YYYY</datePattern></datePatterns>\
            <numberPatterns><numberPattern name=\"numeric\">z,zzz,zz9.zzz</numberPattern>\
            </numberPatterns>\
            <numberSymbols><numberSymbol name=\"decimal\">.</numberSymbol>\
            <numberSymbol name=\"grouping\">,</numberSymbol><numberSymbol name=\"percent\">%</numberSymbol>\
            <numberSymbol name=\"minus\">-</numberSymbol><numberSymbol name=\"zero\">0</numberSymbol>\
            </numberSymbols><currencySymbols><currencySymbol name=\"symbol\">$</currencySymbol>\
            <currencySymbol name=\"isoname\">USD</currencySymbol></currencySymbols></locale>\
            <locale name=\"fr_FR\"><calendarSymbols><monthNames><month>janvier</month>\
            <month>f\u{e9}vrier</month><month>mars</month><month>avril</month><month>mai</month>\
            <month>juin</month><month>juillet</month><month>ao\u{fb}t</month><month>septembre</month>\
            <month>octobre</month><month>novembre</month><month>d\u{e9}cembre</month></monthNames>\
            </calendarSymbols><numberSymbols><numberSymbol name=\"decimal\">,</numberSymbol>\
            <numberSymbol name=\"grouping\"> </numberSymbol><numberSymbol name=\"minus\">-</numberSymbol>\
            </numberSymbols></locale></localeSet>";
        let tree = parse(text.as_bytes()).expect("well formed");
        LocaleSet::read(Some((&tree, 0)), None)
    }

    fn parsed(picture: &str, locale: &str, input: &str) -> Option<String> {
        canonicalize(picture, None, locale, &locales(), input).expect("a picture this reads")
    }

    fn formatted(picture: &str, hint: Hint, locale: &str, value: &str) -> Option<String> {
        format(picture, hint, locale, &locales(), value).expect("a picture this reads")
    }

    /// Chapter 26's numeric input-parsing table (EXAMPLE 26.29, page 1182), its `%` table
    /// (EXAMPLE 26.27, page 1181), its `S9999` sentence (page 1182), and chapter 4's French
    /// EXAMPLE 4.40 (page 163) whose canonical value is "1234.56".
    #[test]
    fn the_chapters_numeric_examples_parse_as_printed() {
        for (picture, input, canonical) in [
            ("99V99", "1050", "10.50"),
            ("99V99", "3125", "31.25"),
            ("z999", "150", "150"),
            ("z999", "0150", "150"),
            ("z,zz9.99", "10.50", "10.50"),
            ("z,zz9.99", "3,125.00", "3125.00"),
            ("$z,zz9.99DB", "$1,234.00", "1234.00"),
            ("$z,zz9.99DB", "$1,234.00DB", "-1234.00"),
            ("zz9%", "12%", "0.12"),
            // Page 1181's second row types "1,234.5%" against `.99`, whose two `9`s page 1177
            // makes required digits; the row is taken with both typed.
            ("zzz,zz9.99%", "1,234.50%", "12.3450"),
            ("S9999", "-5000", "-5000"),
            ("S9999", "+5000", "5000"),
            ("S9999", "5000", "5000"),
            ("zz,zz9.99", "2,157.50", "2157.50"),
        ] {
            assert_eq!(
                parsed(picture, "en_US", input).as_deref(),
                Some(canonical),
                "{picture} {input}"
            );
        }
        assert_eq!(
            parsed("z,zz9.99", "fr_FR", "1 234,56").as_deref(),
            Some("1234.56")
        );
        // Page 163: "deux" does not match, and neither does the already canonical "1234.56";
        // Rule 2 then copies each as it is, which is the caller's to do.
        assert_eq!(parsed("z,zz9.99", "fr_FR", "deux"), None);
        assert_eq!(parsed("z,zz9.99", "fr_FR", "1234.56"), None);
    }

    /// Page 1172's date input-parsing table (EXAMPLE 26.20), page 164's French EXAMPLES 4.41 and
    /// 4.42, and page 1171's century split.
    #[test]
    fn the_chapters_date_examples_parse_as_printed() {
        assert_eq!(
            parsed("MM/D/YY", "en_US", "12/2/99").as_deref(),
            Some("1999-12-02")
        );
        assert_eq!(
            parsed("MMM D, YYYY", "en_US", "Jan 10, 1999").as_deref(),
            Some("1999-01-10")
        );
        assert_eq!(
            parsed("D-MMMM-YYYY", "fr_FR", "12-janvier-2004").as_deref(),
            Some("2004-01-12")
        );
        assert_eq!(
            parsed("D-MMMM-YYYY|D-M-YYYY", "fr_FR", "12-01-2004").as_deref(),
            Some("2004-01-12")
        );
        assert_eq!(
            parsed("MM/DD/YY", "en_US", "01/02/29").as_deref(),
            Some("2029-01-02")
        );
        assert_eq!(
            parsed("date(fr_FR){D MMMM YYYY}", "en_US", "30 octobre 2004").as_deref(),
            Some("2004-10-30")
        );
        assert_eq!(
            parsed("EEEE, MMMM D, YYYY", "en_US", "Saturday, January 1, 2000").as_deref(),
            Some("2000-01-01")
        );
        // A date that does not exist, and a weekday that disagrees with its date, match nothing.
        assert_eq!(parsed("MM/DD/YYYY", "en_US", "02/30/2004"), None);
        assert_eq!(
            parsed("EEEE, MMMM D, YYYY", "en_US", "Monday, January 1, 2000"),
            None
        );
        assert_eq!(
            parsed("date.medium{}", "en_US", "Jul 1, 2006").as_deref(),
            Some("2006-07-01")
        );
    }

    /// Page 1176's time input-parsing table (EXAMPLE 26.23) where its result has no zone, the
    /// compound date and time of page 1157, and the text mask of page 1183 (EXAMPLE 26.32).
    #[test]
    fn times_compounds_and_text_masks_parse() {
        // The table prints "18" for this row. Its canonical time grammar, `HH[:MM[:SS[.FFF]]]`,
        // makes "18" and "18:00" the same time; keeping the minutes the picture clause read is
        // this reader's choice, and the row departs from the printed spelling, not its value.
        assert_eq!(parsed("HH:MM", "en_US", "18:00").as_deref(), Some("18:00"));
        assert_eq!(
            parsed("H.MM 'Uhr'", "en_US", "12.59 Uhr").as_deref(),
            Some("12:59")
        );
        assert_eq!(
            parsed("h:MM:SS A", "en_US", "1:05:10 PM").as_deref(),
            Some("13:05:10")
        );
        assert_eq!(
            parsed("date{YYYY-MM-DD} time{HH:MM}", "en_US", "1999-07-16 10:30").as_deref(),
            Some("1999-07-16T10:30")
        );
        assert_eq!(
            parsed("AAA-9999-X", "en_US", "ABC-1234-5").as_deref(),
            Some("ABC12345")
        );
        assert_eq!(
            parsed("null{}|text{999*9999}", "en_US", "555 1212").as_deref(),
            Some("5551212")
        );
        assert_eq!(
            parsed("null{}|text{999*9999}", "en_US", "").as_deref(),
            Some("")
        );
    }

    /// What is not read is said: a zone, an exponent, a week, the `datetime` category, an hour
    /// of the meridiem without its meridiem, a repeated kind of symbol, a locale the packet lacks.
    #[test]
    fn what_this_does_not_read_is_an_error() {
        let set = locales();
        for (picture, locale) in [
            ("HH:MM Z", "en_US"),
            ("99.999E", "en_US"),
            ("YYYY-'W'WW-e", "en_US"),
            ("datetime{YYYY}", "en_US"),
            ("h:MM", "en_US"),
            ("DD/MM/DD", "en_US"),
            ("MMMM D, YYYY", "de_DE"),
            ("999-9999", "en_US"),
        ] {
            assert!(
                canonicalize(picture, None, locale, &set, "x").is_err(),
                "{picture}"
            );
        }
        // A tie broken by the field's own type: text for a text field, a number for a number.
        assert_eq!(
            canonicalize("999-9999", Some(Category::Text), "en_US", &set, "555-1212"),
            Ok(Some("5551212".to_owned()))
        );
        assert_eq!(
            canonicalize("999-9999", Some(Category::Num), "en_US", &set, "555-1212"),
            Ok(Some("5551212".to_owned()))
        );
    }

    /// Chapter 26's date and time output tables as printed: the dates of EXAMPLE 26.19 (page
    /// 1172) that use no week symbol and chapter 4's French EXAMPLE 4.45 (page 165), and the
    /// times of EXAMPLE 26.22 (page 1175) that use no zone.
    #[test]
    fn the_chapters_date_and_time_output_examples_format_as_printed() {
        for (picture, hint, locale, value, output) in [
            (
                "MMMM DD, YYYY",
                None,
                "en_US",
                "2002-10-25",
                "October 25, 2002",
            ),
            (
                "e 'days after Sunday'",
                None,
                "en_US",
                "20040722",
                "4 days after Sunday",
            ),
            (
                "E 'days after Saturday'",
                None,
                "en_US",
                "20040722",
                "5 days after Saturday",
            ),
            (
                "EEEE, 'the' D 'of' MMMM, YYYY",
                None,
                "en_US",
                "2000-01-01",
                "Saturday, the 1 of January, 2000",
            ),
            (
                "D-MMMM-YYYY",
                None,
                "fr_FR",
                "2004-01-12",
                "12-janvier-2004",
            ),
            ("h:MM A", None, "en_US", "11:11:11", "11:11 AM"),
            ("h:MM A", None, "en_US", "14:30:59", "2:30 PM"),
        ] {
            assert_eq!(
                formatted(picture, hint, locale, value).as_deref(),
                Some(output),
                "{picture} {value}"
            );
        }
    }

    /// Chapter 26's numeric, text and alternate output tables as printed: the `z` and `Z` table of
    /// EXAMPLE 26.25 and the `8` table of EXAMPLE 26.26 (page 1180); the `%` rows of EXAMPLE 26.27
    /// and the rows of EXAMPLE 26.28 (pages 1181–1182) that use no exponent; the text rows of
    /// EXAMPLE 26.31 (page 1183); the alternates of EXAMPLE 26.12 (page 1159) and of EXAMPLE 26.37
    /// (page 1185).
    ///
    /// EXAMPLE 26.28's `$ZZ,ZZ9.99CR` row prints two spaces after the `$` where its five digit
    /// places hold four digits and so pad one; it is left out rather than matched (ADR 2434).
    #[test]
    fn the_chapters_numeric_text_and_alternate_output_examples_format_as_printed() {
        let text = Some(Category::Text);
        for (picture, hint, locale, value, output) in [
            ("zz9.zzz", None, "en_US", "1.234", "1.234"),
            ("zz9.zzz", None, "en_US", "12.345", "12.345"),
            ("zz9.zzz", None, "en_US", "123", "123"),
            ("zz9.zzz", None, "en_US", "123.", "123."),
            ("zz9.zzz", None, "en_US", "123.0", "123.0"),
            ("zz9.zzz", None, "en_US", "123.000", "123.000"),
            ("ZZ9.ZZZ", None, "en_US", "1.234", "  1.234"),
            ("ZZ9.ZZZ", None, "en_US", "12.345", " 12.345"),
            ("ZZ9.ZZZ", None, "en_US", "123.456", "123.456"),
            ("ZZ9.ZZZ", None, "en_US", "123", "123."),
            ("ZZ9.ZZZ", None, "en_US", "123.", "123."),
            ("ZZ9.ZZZ", None, "en_US", "123.0", "123.0"),
            ("zzz,zz9.8888", None, "en_US", "123456.000", "123,456.000"),
            ("zzz,zz9.8888", None, "en_US", "123456.0", "123,456.0"),
            ("zzz,zz9.8888", None, "en_US", "123456", "123,456"),
            ("zzz,zz9.88", None, "en_US", "123456", "123,456"),
            ("zzz,zz9.88888888", None, "en_US", "12345.67", "12,345.67"),
            (
                "zzz,zz9.88888888",
                None,
                "en_US",
                "12345.0000",
                "12,345.0000",
            ),
            ("zzz,zz9.8", None, "en_US", "12345.6789", "12,345.6789"),
            ("zzz,zz9.8", None, "en_US", "12345.", "12,345"),
            ("zz9%", None, "en_US", "0.12", "12%"),
            ("zzz,zz9.99%", None, "en_US", "12.345", "1,234.50%"),
            ("S999v99", None, "en_US", "-1.23", "-00123"),
            ("S999V99", None, "en_US", "1.23", " 001.23"),
            ("S999V99", None, "en_US", "123", " 123.00"),
            ("SZZ9.99", None, "en_US", "12.3", "  12.30"),
            ("SZZ9.99", None, "en_US", "-12.3", "- 12.30"),
            ("szz9.99", None, "en_US", "123", "123.00"),
            ("szz9.99", None, "en_US", "-123", "-123.00"),
            // EXAMPLE 26.28 prints no space after this row's "$1,234.00"; page 1178's own row
            // for `DB` writes spaces where the number is not negative, and the symbol's row is
            // what this follows (ADR 2434).
            ("$z,zz9.99DB", None, "en_US", "1234", "$1,234.00  "),
            ("$z,zz9.99DB", None, "en_US", "-1234", "$1,234.00DB"),
            ("z,zz9.99", None, "fr_FR", "1234.56", "1 234,56"),
            ("A9A 9A9", text, "en_US", "K1S5K2", "K1S 5K2"),
            (
                "'+1 ('999') '999-9999",
                text,
                "en_US",
                "6135551212",
                "+1 (613) 555-1212",
            ),
            ("999.999.9999", text, "en_US", "6135551212", "613.555.1212"),
        ] {
            assert_eq!(
                formatted(picture, hint, locale, value).as_deref(),
                Some(output),
                "{picture} {value}"
            );
        }
        let phone = "null{'No data'}|null{}|text{999*9999}|text{999*999*9999}";
        for (value, output) in [
            ("5551212", "555 1212"),
            ("6135551212", "613 555 1212"),
            // EXAMPLE 26.12's null; this program's data holds a null as the empty string.
            ("", "No data"),
        ] {
            assert_eq!(
                formatted(phone, None, "en_US", value).as_deref(),
                Some(output)
            );
        }
        let amount = "null{'n/a'}|zero{9}|num{z,zz9.9}";
        for (value, output) in [("", "n/a"), ("0", "0"), ("1234.5", "1,234.5")] {
            assert_eq!(
                formatted(amount, None, "en_US", value).as_deref(),
                Some(output)
            );
        }
    }

    /// Parsing what formatting wrote gives the canonical value back, one or more pictures per
    /// category: date, time, numeric, text, null, zero, and a compound date and time.
    #[test]
    fn parse_after_format_is_the_identity() {
        let text = Some(Category::Text);
        for (picture, hint, locale, canonical) in [
            ("DD-MM-YYYY", None, "en_US", "2026-10-26"),
            ("D MMMM YYYY", None, "fr_FR", "2004-01-12"),
            ("EEEE, MMMM D, YYYY", None, "en_US", "2000-01-01"),
            ("MM/DD/YY", None, "en_US", "1999-12-02"),
            ("JJJ-YYYY", None, "en_US", "2004-03-01"),
            ("date.medium{}", None, "en_US", "2006-07-01"),
            ("HH:MM:SS", None, "en_US", "14:30:59"),
            ("h:MM A", None, "en_US", "14:30"),
            ("HH:MM:SS.FFF", None, "en_US", "09:05:07.250"),
            ("KK:MM", None, "en_US", "00:15"),
            ("z,zz9.99", None, "en_US", "1234.50"),
            ("z,zz9.99", None, "fr_FR", "1234.56"),
            ("S999V99", None, "en_US", "-1.23"),
            ("zz9%", None, "en_US", "0.12"),
            ("$z,zz9.99DB", None, "en_US", "-1234.00"),
            ("zzz,zz9.8", None, "en_US", "12345.6789"),
            ("(zz9.99)", None, "en_US", "-12.50"),
            ("num.integer{}", None, "en_US", "1234567"),
            ("AAA-9999-X", text, "en_US", "ABC12345"),
            ("999*9999", text, "en_US", "5551212"),
            ("null{'n/a'}|num{z9}", None, "en_US", ""),
            ("zero{'none'}|num{z9}", None, "en_US", "0"),
            ("zero{9}|num{z9}", None, "en_US", "0"),
            (
                "date{DD-MM-YYYY} time{HH:MM}",
                None,
                "en_US",
                "2026-10-26T14:30",
            ),
        ] {
            let output = formatted(picture, hint, locale, canonical)
                .unwrap_or_else(|| panic!("{picture} writes {canonical}"));
            let set = locales();
            assert_eq!(
                canonicalize(picture, hint, locale, &set, &output),
                Ok(Some(canonical.to_owned())),
                "{picture} {canonical} {output}"
            );
        }
        // A zero clause reads a zero only: a five is the next alternative's.
        assert_eq!(
            parsed("zero{9}|num{z9}", "en_US", "5").as_deref(),
            Some("5")
        );
    }

    /// A value a picture cannot write without dropping or inventing a part is `None`; a picture
    /// whose output XFA 3.3 leaves undefined, or whose symbol this does not read, is an error; and
    /// what page 1171 and page 1175 refuse only for parsing is written.
    #[test]
    fn what_a_picture_cannot_write_is_none() {
        let (text, num) = (Some(Category::Text), Some(Category::Num));
        for (picture, hint, value) in [
            ("999", num, "1234"),
            ("999", num, "-12"),
            ("9.9", num, "1.25"),
            ("zz9", None, "abc"),
            ("zz9", None, "1E3"),
            ("DD-MM-YYYY", None, "2004-01"),
            ("HH:MM:SS", None, "14:30"),
            ("HH:MM", None, "14:30:00Z"),
            ("AAA", text, "AB1"),
            ("AAA", text, "ABCD"),
            ("null{'n/a'}", None, "12"),
            ("zero{9}", None, "12"),
        ] {
            assert_eq!(
                formatted(picture, hint, "en_US", value),
                None,
                "{picture} {value}"
            );
        }
        let set = locales();
        for picture in ["8999.99", "99.999E", "HH:MM Z", "YYYY-'W'WW"] {
            assert!(
                format(picture, None, "en_US", &set, "1").is_err(),
                "{picture}"
            );
        }
        assert_eq!(
            formatted("DD/MM/DD", None, "en_US", "2004-01-12").as_deref(),
            Some("12/01/12")
        );
        assert_eq!(
            formatted("h:MM", None, "en_US", "14:30").as_deref(),
            Some("2:30")
        );
    }

    /// A date clause of twelve whitespace runs against forty spaces, which no year can finish and
    /// whose splits number some 10^10, is refused by name once the walk passes its step budget
    /// rather than enumerated (review 2318's X16, its first part).
    #[test]
    fn a_date_clause_of_spaces_ends_in_bounded_work() {
        let refused = canonicalize(
            "date{************}",
            None,
            "en_US",
            &locales(),
            &" ".repeat(40),
        )
        .expect_err("the walk passes its budget");
        assert!(refused.contains("steps"), "{refused}");
    }

    /// An expanding `8` reads a fraction of thousands of digits, as page 1177 has it read every
    /// fraction digit there is, without a stack frame per digit; a value past [`super::MAX_VALUE`]
    /// is refused by name before any match (review 2318's X16, its second part).
    #[test]
    fn an_expanding_eight_reads_a_long_fraction_without_recursion() {
        let fraction = "5".repeat(super::MAX_VALUE - 2);
        let value = format!("1.{fraction}");
        // A thread of 256 KiB: the recursion this replaced took a frame chain per digit.
        let read = std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(move || parsed("zz9.8", "en_US", &value))
            .expect("the thread starts")
            .join()
            .expect("no stack overflow");
        assert_eq!(
            read,
            Some(format!("1.{}", "5".repeat(super::MAX_VALUE - 2)))
        );
        let refused = canonicalize(
            "zz9.8",
            None,
            "en_US",
            &locales(),
            &format!("1.{fraction}5"),
        )
        .expect_err("one character past the bound");
        assert!(refused.contains("characters"), "{refused}");
    }

    /// A predefined clause's body comes from the `localeSet`, and is held to the picture's bound
    /// as the picture is (review 2318's X16, its third part).
    #[test]
    fn a_predefined_body_is_held_to_the_picture_bound() {
        let long = "D".to_owned() + &" ".repeat(super::MAX_PICTURE);
        let text = format!(
            "<localeSet><locale name=\"en_US\"><datePatterns>\
             <datePattern name=\"med\">{long}</datePattern></datePatterns></locale></localeSet>"
        );
        let tree = parse(text.as_bytes()).expect("well formed");
        let locales = LocaleSet::read(Some((&tree, 0)), None);
        let refused = canonicalize("date.medium{}", None, "en_US", &locales, "1")
            .expect_err("the body is past the bound");
        assert!(refused.contains("predefined body"), "{refused}");
    }

    /// A locale's currency pattern that is two alternatives (page 1155's "picture-clause|picture-
    /// clause"), as an `en_US` `localeSet` writes it: `num.currency{}` formats a positive value by
    /// the first and a negative one by the second, whose brackets page 1178 writes around it, and
    /// parses each back; `num.integer{}` takes each alternative's integer part (page 1156).
    #[test]
    fn a_predefined_pattern_of_alternatives_is_read_as_alternatives() {
        let text = "<localeSet><locale name=\"en_US\"><numberPatterns>\
            <numberPattern name=\"currency\">$z,zz9.99|($z,zz9.99)</numberPattern>\
            <numberPattern name=\"numeric\">z,zz9.zzz|(z,zz9.zzz)</numberPattern>\
            </numberPatterns><numberSymbols><numberSymbol name=\"decimal\">.</numberSymbol>\
            <numberSymbol name=\"grouping\">,</numberSymbol>\
            <numberSymbol name=\"minus\">-</numberSymbol></numberSymbols><currencySymbols>\
            <currencySymbol name=\"symbol\">$</currencySymbol></currencySymbols></locale>\
            </localeSet>";
        let tree = parse(text.as_bytes()).expect("well formed");
        let locales = LocaleSet::read(Some((&tree, 0)), None);
        let written = |picture: &str, value: &str| {
            format(picture, None, "en_US", &locales, value).expect("a picture this reads")
        };
        assert_eq!(
            written("num.currency{}", "1234.5").as_deref(),
            Some("$1,234.50")
        );
        assert_eq!(
            written("num.currency{}", "-1234.5").as_deref(),
            Some("($1,234.50)")
        );
        assert_eq!(
            written("num.integer{}", "-1234").as_deref(),
            Some("(1,234)")
        );
        let read = |input: &str| {
            canonicalize("num.currency{}", None, "en_US", &locales, input)
                .expect("a picture this reads")
        };
        assert_eq!(read("$1,234.50").as_deref(), Some("1234.50"));
        assert_eq!(read("($1,234.50)").as_deref(), Some("-1234.50"));
    }

    /// Page 1157: "Brace characters may be included as literals in picture clauses by enclosing
    /// them in quotation marks", so a quoted `}` inside a clause's braces is a literal of the
    /// clause and the clause closes at the brace after it.
    #[test]
    fn a_quoted_brace_is_a_literal_inside_a_clause() {
        assert_eq!(
            parsed("text{'}'999}", "en_US", "}123").as_deref(),
            Some("123")
        );
        assert_eq!(
            parsed("num{'{'99'}'}", "en_US", "{42}").as_deref(),
            Some("42")
        );
    }

    /// Page 1177 reads `Z` as "a single digit or a space"; page 1179 says `Z` and `z` differ
    /// only in output. Both readings are kept (ADR 9014): `ZZ9` reads a value padded with spaces
    /// as page 1177 prints it, and one without them as page 1179 has `zz9` read it.
    #[test]
    fn capital_z_reads_a_space_and_reads_as_lowercase_z_does() {
        assert_eq!(parsed("ZZ9", "en_US", "  5").as_deref(), Some("5"));
        assert_eq!(
            parsed("ZZ9", "en_US", "5").as_deref(),
            parsed("zz9", "en_US", "5").as_deref()
        );
        assert_eq!(parsed("zz9", "en_US", "  5"), None);
    }

    /// Page 1152's footnote: whitespace is "any \[UNICODE\] character classified as a break
    /// space". A no-break space (U+00A0), a figure space (U+2007) and a tab are not; an en quad
    /// (U+2000) and an ideographic space (U+3000) are.
    #[test]
    fn a_no_break_space_is_not_picture_whitespace() {
        for input in ["1\u{a0}2", "1\u{2007}2", "1\t2"] {
            assert_eq!(parsed("text{9+9}", "en_US", input), None, "{input:?}");
        }
        for input in ["1 2", "1\u{2000}2", "1\u{3000}2"] {
            assert_eq!(
                parsed("text{9+9}", "en_US", input).as_deref(),
                Some("12"),
                "{input:?}"
            );
        }
    }

    /// Page 1181's three requirements on an acceptable number picture: parentheses paired and
    /// around every `9`, `z` and `Z`; `%` after every one of them; no `8` beside a `9` or a `Z`
    /// right of the radix. Each picture that breaks one is refused, for output and input alike,
    /// and the picture that keeps them all is read.
    #[test]
    fn page_1181s_unacceptable_numeric_pictures_are_refused() {
        let set = locales();
        for picture in [
            "%zz9", "(zz9", "zz9)", ")zz9(", "9(zz9)", "zz9.89", "zz9.8Z", "(z9)(9)",
        ] {
            let parse = canonicalize(picture, None, "en_US", &set, "1")
                .expect_err("page 1181 makes it unacceptable");
            assert!(parse.contains("page 1181"), "{picture}: {parse}");
            let write = format(picture, None, "en_US", &set, "1")
                .expect_err("page 1181 makes it unacceptable");
            assert!(write.contains("page 1181"), "{picture}: {write}");
        }
        assert_eq!(
            parsed("(zz9.88)", "en_US", "(12.5)").as_deref(),
            Some("-12.5")
        );
        assert_eq!(parsed("zz9%", "en_US", "12%").as_deref(), Some("0.12"));
        assert_eq!(parsed("zz9.88z", "en_US", "12.5").as_deref(), Some("12.5"));
    }

    /// Page 1171's EXAMPLE 26.16: `YYMD` is unacceptably ambiguous, "99121" reading as either of
    /// two dates, so it is refused for parsing (ADR 9015); for output, where page 1171 accepts
    /// conflicting symbols, it still writes.
    #[test]
    fn example_26_16_is_refused_as_ambiguous() {
        let set = locales();
        let error = canonicalize("YYMD", None, "en_US", &set, "99121")
            .expect_err("adjacent one-letter symbols");
        assert!(error.contains("page 1171"), "{error}");
        assert_eq!(
            format("date{YYMD}", None, "en_US", &set, "1999-12-01")
                .expect("written")
                .as_deref(),
            Some("99121")
        );
        assert_eq!(
            parsed("YY-M-D", "en_US", "99-12-1").as_deref(),
            Some("1999-12-01")
        );
    }

    /// A month stated beside a day of the year must be that day's month, as a stated weekday must
    /// be its date's: day 32 of 1999 is February 1.
    #[test]
    fn a_month_beside_a_day_of_the_year_must_agree_with_it() {
        assert_eq!(
            parsed("YYYY-MM-JJJ", "en_US", "1999-02-032").as_deref(),
            Some("1999-02-01")
        );
        assert_eq!(parsed("YYYY-MM-JJJ", "en_US", "1999-12-032"), None);
    }

    /// Page 1184: "[z]ero-category picture clauses specify output formatting for zero values", and
    /// `0.00` is a zero, though its clause has no place for the fraction it is written with.
    #[test]
    fn a_zero_clause_writes_a_zero_however_it_is_written() {
        let locales = LocaleSet::default();
        for (picture, value, expected) in [
            ("zero{'none'}|num{zz9.99}", "0.00", "none"),
            ("zero{9}", "0.0", "0"),
            ("zero{9}", "0", "0"),
        ] {
            assert_eq!(
                format(picture, None, "en_US", &locales, value),
                Ok(Some(expected.to_owned())),
                "{picture} {value}"
            );
        }
        assert_eq!(format("zero{9}", None, "en_US", &locales, "0.01"), Ok(None));
    }
}
