//! Fuzzes what crosses between a window and the locked process that compares a signed file with what
//! was signed, or one document with the one that was made of it: the questions, as the worker reads them, and
//! the answers, as the unconfined window reads them (ADRs 11437, 11693).
//!
//! **Every answer is a parser over bytes a subverted worker chose.** The input is
//! `[reader, payload...]`; the reader, taken modulo nine, is the open frame's, the look frame's, the
//! survey's, the page's, both answers behind the survey's length, which go into a report as they
//! would in a window, or of two documents: both as they are opened, how many pages they have, where a page
//! looks different, or its two drawings. Beyond never panicking — overflow checks stay on in this profile:
//!
//! - **What is read is written as the bytes it was read from**, for each value has one spelling.
//! - **A report made of any answers never says that nothing was changed while it holds a page nobody
//!   could draw**, and every change it lists names signatures the survey has.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_difference::{CannotSay, Report, wire as found};
use pdf_difference_worker::wire::{
    decode_look, decode_open, decode_pages, decode_two, encode_look, encode_open, encode_pages,
    encode_two,
};

fuzz_target!(|data: &[u8]| {
    let Some((reader, payload)) = data.split_first() else {
        return;
    };
    match reader % 9 {
        0 => {
            if let Some(opening) = decode_open(payload) {
                assert_eq!(encode_open(opening), payload);
            }
        }
        1 => {
            if let Some(page) = decode_look(payload) {
                assert_eq!(encode_look(page), payload);
            }
        }
        2 => {
            if let Ok(survey) = found::read_survey(payload) {
                assert_eq!(found::survey(&survey), payload);
            }
        }
        3 => {
            if let Ok(seen) = found::read_seen(payload) {
                assert_eq!(found::seen(&seen), payload);
            }
        }
        4 => report(payload),
        5 => {
            if let Some((was, is)) = decode_two(payload) {
                assert_eq!(encode_two(was, is), payload);
            }
        }
        6 => {
            if let Some(pages) = decode_pages(payload) {
                assert_eq!(encode_pages(pages), payload);
            }
        }
        7 => {
            if let Ok(beside) = found::read_beside(payload) {
                assert_eq!(found::beside(&beside), payload);
            }
        }
        _ => {
            if let Ok(drawn) = found::read_drawn(payload) {
                assert_eq!(found::drawn(&drawn), payload);
            }
        }
    }
});

/// A report made of the survey and the page `payload` holds.
fn report(payload: &[u8]) {
    let Some((length, answers)) = payload.split_first_chunk::<2>() else {
        return;
    };
    let length = usize::from(u16::from_be_bytes(*length));
    let Some((survey, seen)) = answers.split_at_checked(length) else {
        return;
    };
    let (Ok(survey), Ok(seen)) = (found::read_survey(survey), found::read_seen(seen)) else {
        return;
    };
    let signatures: Vec<usize> = survey
        .versions
        .iter()
        .map(|version| version.signature)
        .collect();
    let page = survey.to_look_at.first().copied().unwrap_or(0);
    let mut report = Report::default();
    report.surveyed(survey);
    report.seen(page, seen);
    if report.cannot_say() != CannotSay::Nothing {
        assert!(report.at_least() && !report.is_unchanged());
    }
    for change in report.changes() {
        assert!(
            change
                .differs_from
                .iter()
                .chain(&change.before)
                .all(|signature| signatures.contains(signature))
        );
    }
}
