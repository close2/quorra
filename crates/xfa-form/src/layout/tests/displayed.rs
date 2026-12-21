//! What a field shows for its value where no picture of its own writes it, and what a button
//! shows for its group's: each expected value from the XFA 3.3 page it names.

use super::{Layout, LocaleSet, Template, laid_with_in, named, parse};

/// A `localeSet` of a German locale, its patterns and radix as Example 4.46's locale states
/// its own, and of an English one that states nothing.
fn locales() -> LocaleSet {
    let packet = "<localeSet><locale name=\"de_DE\"><datePatterns><datePattern name=\"med\">\
                  DD.MM.YYYY</datePattern></datePatterns><timePatterns><timePattern name=\"med\">\
                  HH:MM</timePattern></timePatterns><numberSymbols><numberSymbol name=\"decimal\">,\
                  </numberSymbol></numberSymbols></locale><locale name=\"en_US\"/></localeSet>";
    let tree = parse(packet.as_bytes()).expect("well formed");
    LocaleSet::read(Some((&tree, 0)), None)
}

/// The text the field `F` shows and what the layout declined, `F` in `locale` with the
/// properties `inside`, over `data`.
fn shown(locale: &str, inside: &str, data: &str) -> (Vec<String>, Vec<String>) {
    let body =
        format!("<field name=\"F\" w=\"3in\" h=\"1in\" locale=\"{locale}\">{inside}</field>");
    let (template, layout) = laid_with_in("", &body, data, &locales());
    let texts = named(&template, &layout, "F")
        .text
        .iter()
        .map(|run| run.text.clone())
        .collect();
    let declined = layout
        .declined
        .iter()
        .map(|remark| remark.what.to_owned())
        .collect();
    (texts, declined)
}

/// Page 165's Rule 4: a value whose field states no output picture is formatted by its content
/// element — a date with the locale's medium date, a time with its medium time, a date-time with
/// both "separated with a `T`", a decimal or a float with the locale's radix and no separators.
#[test]
fn page_165s_rule_4_formats_a_value_with_no_picture() {
    let typed = |kind: &str, data: &str| {
        let inside = format!("<ui><textEdit/></ui><value><{kind}/></value>");
        shown("de_DE", &inside, &format!("<A><F>{data}</F></A>"))
    };
    for (kind, data, expected) in [
        ("date", "2004-01-12", "12.01.2004"),
        ("time", "14:05:09", "14:05"),
        ("dateTime", "2004-01-12T14:05:09", "12.01.2004T14:05"),
        ("decimal", "1234.5", "1234,5"),
        ("float", "-0.25", "-0,25"),
        // No radix, a type the rule does not list, and values that are not of their types.
        ("decimal", "1234", "1234"),
        ("integer", "12", "12"),
        ("text", "1234.5", "1234.5"),
        ("date", "soon", "soon"),
        ("decimal", "a.b", "a.b"),
    ] {
        let (texts, declined) = typed(kind, data);
        assert_eq!(texts, [expected], "{kind} {data}");
        assert!(declined.is_empty(), "{kind} {data}: {declined:?}");
    }
}

/// Page 157: where "the data may not be suitable for formatting via the picture clause", the
/// processor "falls back on the default picture clause of the appropriate type for the locale".
#[test]
fn page_157s_unsuitable_picture_falls_back_on_the_default() {
    let inside = "<ui><numericEdit/></ui><format><picture>z9</picture></format>\
                  <value><decimal/></value>";
    let (texts, declined) = shown("de_DE", inside, "<A><F>1234.5</F></A>");
    assert_eq!(texts, ["1234,5"]);
    assert!(declined.is_empty(), "{declined:?}");
}

/// Page 158: a locale inherits what it leaves out, at last from a root "essentially US English".
/// An English locale's radix is therefore the canonical one; a date pattern the form does not
/// carry is declined by name, and the value shown as it is.
#[test]
fn a_default_the_locale_does_not_state_is_declined() {
    let number = "<ui><numericEdit/></ui><value><decimal/></value>";
    assert_eq!(
        shown("en_US", number, "<A><F>1.5</F></A>"),
        (vec!["1.5".to_owned()], Vec::new())
    );
    let date = "<ui><dateTimeEdit/></ui><value><date/></value>";
    let (texts, declined) = shown("en_US", date, "<A><F>2004-01-12</F></A>");
    assert_eq!(texts, ["2004-01-12"]);
    assert!(
        matches!(declined.as_slice(), [what] if what.contains("page 165")),
        "{declined:?}"
    );
}

/// Page 1184's Example 26.33 and Example 26.37's first row: a null value is written by the
/// picture's null clause, and a picture without one writes nothing for it.
#[test]
fn a_null_clause_writes_a_field_with_no_value() {
    let with = |picture: &str| {
        let inside = format!(
            "<ui><numericEdit/></ui><format><picture>{picture}</picture></format>\
             <value><decimal/></value>"
        );
        shown("de_DE", &inside, "").0
    };
    assert_eq!(with("null{'n/a'}|num{z9}"), ["n/a"]);
    assert_eq!(with("num{z9}|null{'No data'}"), ["No data"]);
    assert_eq!(with("null{}|num{z9}"), Vec::<String>::new());
    // An alternative of another category is not asked, read or unread.
    assert_eq!(with("num.nothing{}|null{'n/a'}"), ["n/a"]);
    assert_eq!(with("num.currency{} null{}"), Vec::<String>::new());
    assert_eq!(with("num{99}"), Vec::<String>::new());
}

/// Example 4.60's template: the group `sex` of the buttons `male`, `female` and `NA`, whose on
/// values are `M`, `F` and `NA`, `female` on by its own default.
fn sexes(data: &str) -> (Template, Layout) {
    let button = |name: &str, on: &str, value: &str| {
        format!(
            "<field name=\"{name}\"><ui><checkButton shape=\"round\"/></ui><items><text>{on}</text>\
             </items>{value}</field>"
        )
    };
    let body = format!(
        "<exclGroup name=\"sex\">{}{}{}</exclGroup>",
        button("male", "M", ""),
        button("female", "F", "<value><text>F</text></value>"),
        button("NA", "NA", "")
    );
    laid_with_in("", &body, data, &locales())
}

/// Page 196's short exclusion format: the group holds the value, its fields "are left unbound",
/// and they "rely on the value of their parent exclusion group to determine whether they are on
/// or off" — Example 4.60's figure has `male` on, `female` and `NA` off. In the long format of
/// the same page each bound field relies on its own value, and with no data on its default.
#[test]
fn page_196s_short_format_asserts_the_button_the_group_s_value_names() {
    let on = |data: &str| {
        let (template, layout) = sexes(data);
        assert!(layout.declined.is_empty(), "{:?}", layout.declined);
        ["male", "female", "NA"].map(|name| {
            named(&template, &layout, name)
                .widget
                .as_ref()
                .and_then(|widget| widget.check.as_ref())
                .is_some_and(|check| check.asserted)
        })
    };
    assert_eq!(on("<A><sex>M</sex></A>"), [true, false, false]);
    assert_eq!(on("<A><sex>NA</sex></A>"), [false, false, true]);
    assert_eq!(on("<A><sex></sex></A>"), [false, false, false]);
    assert_eq!(
        on("<A><male>M</male><female></female></A>"),
        [true, false, false]
    );
    assert_eq!(on(""), [false, true, false]);
}
