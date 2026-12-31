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
    left_without_the_first(word, usize::MAX, content, more)
}

/// The same with the first `many` places of `word` marked, and no other.
fn left_without_the_first(word: &str, many: usize, content: &str, more: &str) -> String {
    let mut viewer = opened(file(content, more));
    let places: Vec<Place> = viewer
        .words()
        .expect("a document")
        .places(0, word, Matching::default())
        .expect("a page")
        .into_iter()
        .take(many)
        .collect();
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

/// ISO 32000-2 §12.5.6.23: whoever carries out a mark "shall remove all traces of the specified content".
/// A word drawn a second time a little further on, for a bold look or a shadow, is a trace of it, so the
/// copy goes with the one that was marked, and the words beside both stay (ADR 11496).
#[test]
fn the_copy_of_a_word_goes_with_it() {
    let twice = |right: f32, up: f32| {
        format!(
            "BT /F1 12 Tf 1 0 0 1 20 200 Tm (so all came) Tj 1 0 0 1 {} {} Tm (so all came) Tj ET",
            20.0 + right,
            200.0 + up
        )
    };
    let wrong: Vec<String> = [(0.0, 0.0), (0.3, 0.0), (1.5, -1.5), (2.5, 0.0), (4.0, 4.0)]
        .into_iter()
        .filter_map(|(right, up)| {
            let left = left_without_the_first("all", 1, &twice(right, up), "");
            (left != "socamesocame").then(|| format!("{right} {up}: {left}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A word that is there again is no copy: the next one in the line and the same one in the next line stay.
#[test]
fn the_same_word_beside_it_stays() {
    let content = "BT /F1 12 Tf 9 TL 20 200 Td (lall) Tj T* (all haha) Tj 60 0 Td (oh [ll]) Tj ET";
    assert_eq!(
        left_without_the_first("all", 1, content, ""),
        "lallhahaoh[ll]"
    );
    assert_eq!(
        left_without_the_first("ha", 1, content, ""),
        "lallallhaoh[ll]"
    );
    assert_eq!(
        left_without_the_first("l]", 1, content, ""),
        "lallallhahaoh[l"
    );
}

/// On lines that slant, the upright boxes the removal asks reach over each other. The words beside the
/// marked one stay all the same, "the specified content" of §12.5.6.23 being that word alone (ADR 11496).
#[test]
fn a_slanted_word_goes_and_the_words_beside_it_stay() {
    let wrong: Vec<String> = (0..360_u16)
        .step_by(15)
        .filter_map(|degrees| {
            let (sine, cosine) = f32::from(degrees).to_radians().sin_cos();
            let content = format!(
                "BT /F1 12 Tf {cosine} {sine} {} {cosine} 200 200 Tm (Mr Miller came) Tj ET",
                -sine
            );
            let left = left_without("Miller", &content, "");
            (left != "Mrcame").then(|| format!("{degrees}: {left}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
