//! Fuzzes XFA 3.3's picture clauses (chapter 26, pages 1150–1186) as output formatting reads
//! them: a template's picture text is document bytes, and so are the patterns a `localeSet`
//! packet states, which a predefined clause such as `date.long{}` is replaced by (review
//! 2318-X09). Parsing under a picture is reached through a save, which `xfa_resource` drives.
//!
//! The input is cut at NUL bytes into the picture, the canonical value, and a `localeSet` packet;
//! where the third part is no readable `localeSet`, the locales are page 153's defaults.
//!
//! **It never panics, gives one answer per input, and stays inside the module's step budget**:
//! the two formats of the same input agree, and together take less than a ceiling far above what
//! the budget's steps cost, so only a walk the budget failed to bound reaches it.

#![no_main]

use std::time::{Duration, Instant};

use libfuzzer_sys::fuzz_target;
use xfa_form::locale::LocaleSet;
use xfa_form::picture::format_untyped;
use xfa_form::xml;

/// The most the two formats may take together (as `formcalc`'s ceiling is set).
const ESCAPED: Duration = Duration::from_secs(5);

fuzz_target!(|input: &[u8]| {
    let mut parts = input.splitn(3, |byte| *byte == 0);
    let (Some(picture), Some(value)) = (parts.next(), parts.next()) else {
        return;
    };
    let (Ok(picture), Ok(value)) = (std::str::from_utf8(picture), std::str::from_utf8(value))
    else {
        return;
    };
    let locales = parts
        .next()
        .and_then(|packet| {
            let tree = xml::parse(packet).ok()?;
            let at = tree.first("localeSet")?;
            Some(LocaleSet::read(Some((&tree, at)), None))
        })
        .unwrap_or_default();
    let started = Instant::now();
    let first = format_untyped(picture, &locales, value);
    let again = format_untyped(picture, &locales, value);
    assert!(
        started.elapsed() <= ESCAPED,
        "two formats took {:?}, past the step budget's reach",
        started.elapsed()
    );
    assert_eq!(
        first, again,
        "the same picture and value formatted two ways"
    );
});
