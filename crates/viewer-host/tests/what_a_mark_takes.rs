//! A mark over a word, and the removal that takes what is marked (ISO 32000-2 §12.5.6.23): every letter
//! of the word goes, and no letter of the lines and words beside it does (ADR 11449).
//!
//! Each page here is one a letter of the neighbours was at stake on: lines set closely, small and large
//! type, raised and lowered figures, letters moved together, a page on its side, and words nobody sees
//! over a picture of them. The removal is the one the command line has, unchanged.

#![expect(clippy::expect_used, reason = "test code")]

use std::fmt::Write as _;

use pdf_model::view::MarkFill;
use pdf_transform::redact::{OnRefusal, RedactPlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Marking, Matching, Place, Query, Selection, Viewer,
};

const ONE: DocumentId = DocumentId(1);

/// One page of 400 by 400 with `content`, and `more` in its dictionary.
fn file(content: &str, more: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R /Resources << \
             /Font << /F1 5 0 R >> >> {more} >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        )
        .expect("a string takes it");
    }
    let table = file.len();
    write!(file, "xref\n0 6\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: ONE,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        },
    );
    viewer
}

/// The letters a person can select on the page, without the spaces between them.
fn letters(bytes: Vec<u8>) -> String {
    let mut viewer = opened(bytes);
    does(&mut viewer, Command::Select(Selection::All));
    match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected
            .text
            .chars()
            .filter(|letter| !letter.is_whitespace())
            .collect(),
        _ => String::new(),
    }
}

/// What is left of the page once every place of `word` was marked, saved and taken out.
/// Where nothing was written, why.
fn left_without(word: &str, content: &str, more: &str) -> String {
    let mut viewer = opened(file(content, more));
    let places: Vec<Place> = viewer
        .words()
        .expect("a document")
        .places(0, word, Matching::default())
        .expect("a page");
    assert!(!places.is_empty(), "{word} is not on the page");
    does(
        &mut viewer,
        Command::Edit(Edit::Redact {
            at: Marking::Places {
                words: word.to_owned(),
                places: places.into(),
            },
            fill: MarkFill::Black,
        }),
    );
    let marked = does(&mut viewer, Command::Save)
        .into_iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        })
        .expect("the marks are saved");
    let sinks = MemorySinks::new();
    let report = match apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: OnRefusal::WriteNothing,
        }),
        &[Source::new(marked)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    ) {
        Ok(report) => report,
        Err(refusal) => return format!("nothing, {refusal},"),
    };
    match sinks.into_outputs().pop() {
        Some((_, bytes)) => letters(bytes),
        None => format!("nothing, {:?},", report.refused),
    }
}

/// Three lines of `size`, `leading` apart, and the marked word in the middle of the middle one.
fn three_lines(size: f32, leading: f32) -> String {
    format!(
        "BT /F1 {size} Tf {leading} TL 20 200 Td (gjpqy Agy) Tj T* (Hq Miller jy) Tj T* (ABfl dkM) Tj ET"
    )
}

#[test]
fn a_neighbour_s_letters_stay_and_the_word_s_go() {
    let lines = "gjpqyAgyHqjyABfldkM";
    let pages: [(&str, String, &str, &str); 13] = [
        ("lines at their size", three_lines(12.0, 12.0), "", lines),
        ("lines closer than their size", three_lines(12.0, 10.5), "", lines),
        ("lines that nearly touch", three_lines(12.0, 9.0), "", lines),
        ("small type", three_lines(5.0, 5.0), "", lines),
        ("large type", three_lines(48.0, 46.0), "", lines),
        ("a page on its side", three_lines(12.0, 11.0), "/Rotate 90", lines),
        (
            "a page that begins elsewhere",
            three_lines(12.0, 11.0),
            "/CropBox [10 100 390 300]",
            lines,
        ),
        (
            "a raised figure after the word",
            "BT /F1 12 Tf 20 200 Td (Mr Miller) Tj 5 Ts /F1 7 Tf (23) Tj 0 Ts /F1 12 Tf ( came) Tj ET"
                .to_owned(),
            "",
            "Mr23came",
        ),
        (
            "a lowered figure after the word",
            "BT /F1 12 Tf 20 200 Td (Mr Miller) Tj -3 Ts /F1 7 Tf (23) Tj 0 Ts /F1 12 Tf ( came) Tj ET"
                .to_owned(),
            "",
            "Mr23came",
        ),
        (
            "a raised figure of the line below",
            "BT /F1 12 Tf 11 TL 20 200 Td (Mr Miller) Tj T* (area m) Tj 6 Ts /F1 7 Tf (2) Tj ET"
                .to_owned(),
            "",
            "Mraream2",
        ),
        (
            "letters moved together",
            "BT /F1 12 Tf 20 200 Td [(V) 80 (Miller) 90 (y) 70 (V)] TJ ET".to_owned(),
            "",
            "VyV",
        ),
        (
            "words nobody sees over a picture of them",
            "BT /F1 12 Tf 3 Tr 14 TL 20 200 Td (Mr Miller came) Tj T* (and went) Tj ET".to_owned(),
            "",
            "Mrcameandwent",
        ),
        (
            "a large word between small ones",
            "BT /F1 8 Tf 20 200 Td (so ) Tj /F1 20 Tf (Miller) Tj /F1 8 Tf ( said) Tj ET".to_owned(),
            "",
            "sosaid",
        ),
    ];
    let wrong: Vec<String> = pages
        .iter()
        .filter_map(|(called, content, more, stays)| {
            let left = left_without("Miller", content, more);
            (left != *stays).then(|| format!("{called}: {stays} was to stay, {left} did"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// On lines that slant, the removal's upright box of one letter meets its neighbours, and those go too.
/// What was marked goes all the same.
#[test]
fn a_slanted_word_goes_whole() {
    let content = "BT /F1 12 Tf 0.94 0.34 -0.34 0.94 60 100 Tm (Mr Miller came) Tj ET";
    let left = left_without("Miller", content, "");
    assert!(!left.contains(['i', 'l']), "{left}");
    assert!(left.starts_with('M') && left.ends_with("me"), "{left}");
}
