//! A click offers the files an annotation carries, and a person's choice saves the one chosen.
//!
//! ISO 32000-2 §12.5.6.15 states what activating a file attachment annotation does:
//!
//! > Activating the annotation extracts the embedded file and gives the user an opportunity to
//! > view it or store it in the file system.
//!
//! An *opportunity* to store, which a click that writes every file the annotation names is not.
//! So the bytes a click extracts cross as `Extraction::Activated`, which no host writes unasked,
//! and every file the page in view carries is a row of `Query::Attachments` that
//! `Command::Extract` saves as `Extraction::Asked`. Review 2378's A02 and A06; ADR 4032.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: the object numbers and offsets below are the small integers this file wrote"
)]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not build is a test that cannot run, said loudly"
)]
#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_model::restriction::Operation;
use viewer_core::{
    Answer, Command, DocumentId, Event, Extraction, PointerAction, Query, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, Viewer,
};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// A file specification and its stream, as two object bodies.
fn file(name: &str, stream: usize, payload: &str) -> [String; 2] {
    [
        format!("<< /Type /Filespec /F ({name}) /UF ({name}) /EF << /F {stream} 0 R >> >>"),
        format!(
            "<< /Type /EmbeddedFile /Length {} >>\nstream\n{payload}\nendstream",
            payload.len()
        ),
    ]
}

/// One page of 200 by 100, a `/Link` over its left half carrying `/AF [a.txt b.txt]` and a `/URI`
/// action, a page `/AF` and a catalog `/AF` each naming a different `poster.jpg`.
fn a_page_of_files() -> Vec<u8> {
    pages_of_files(false)
}

/// [`a_page_of_files`], followed by a blank second page where `blank_after` is set.
fn pages_of_files(blank_after: bool) -> Vec<u8> {
    let [a_spec, a_stream] = file("a.txt", 7, "first payload");
    let [b_spec, b_stream] = file("b.txt", 9, "second payload");
    let [catalog_spec, catalog_stream] = file("poster.jpg", 11, "the catalog's poster");
    let [page_spec, page_stream] = file("poster.jpg", 13, "the page's poster");
    let kids = if blank_after {
        "/Kids [3 0 R 14 0 R] /Count 2"
    } else {
        "/Kids [3 0 R] /Count 1"
    };
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R /AF [10 0 R] >>".to_owned(),
        format!("<< /Type /Pages {kids} >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R \
          /Annots [5 0 R] /AF [12 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 100 100] /Border [0 0 0] \
          /A << /S /URI /URI (https://example.invalid/) >> /AF [6 0 R 8 0 R] >>"
            .to_owned(),
        a_spec,
        a_stream,
        b_spec,
        b_stream,
        catalog_spec,
        catalog_stream,
        page_spec,
        page_stream,
    ];
    if blank_after {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>".to_owned());
    }
    assembled(&objects)
}

/// A file of `objects`, numbered from 1, the first of them its catalog.
fn assembled(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

fn open() -> Viewer {
    open_bytes(a_page_of_files())
}

fn open_bytes(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 300, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

/// The files that crossed, with how they were asked for.
fn extracted(events: &[Event]) -> Vec<(String, Extraction, Vec<u8>)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Extracted {
                name, asked, bytes, ..
            } => Some((name.clone(), *asked, bytes.clone())),
            _ => None,
        })
        .collect()
}

/// The keys `Query::Attachments` answers with, in its order.
fn listed(viewer: &Viewer) -> Vec<String> {
    match viewer.query(Query::Attachments) {
        Answer::Attachments(files) => files.into_iter().map(|file| file.name).collect(),
        other => panic!("the query answers attachments: {other:?}"),
    }
}

/// A press and release on the link hands nothing over as a person's request: both files come
/// out as the click's offer, and each is then a row a person saves by choosing it.
#[test]
fn a_click_on_an_annotation_with_files_offers_them_and_writes_none() {
    let mut viewer = open();
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the one-page document has page geometry");
    };
    let at = (
        geometry.origin.0 + 50.0 * geometry.scale,
        geometry.origin.1 + 50.0 * geometry.scale,
    );
    viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .for_each(drop);
    let events: Vec<Event> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Released,
        })
        .collect();
    let offered = extracted(&events);
    assert_eq!(
        offered
            .iter()
            .map(|(name, asked, _)| (name.as_str(), *asked))
            .collect::<Vec<_>>(),
        [
            ("a.txt", Extraction::Activated),
            ("b.txt", Extraction::Activated)
        ],
        "§12.5.6.15's opportunity, not a store: {events:?}"
    );

    let rows = listed(&viewer);
    assert!(
        rows.iter().any(|row| row == "b.txt"),
        "the annotation's files are rows a person can choose: {rows:?}"
    );
    let chosen = extracted(
        &viewer
            .handle(Command::Extract {
                name: "b.txt".to_owned(),
            })
            .collect::<Vec<_>>(),
    );
    assert_eq!(
        chosen,
        [(
            "b.txt".to_owned(),
            Extraction::Asked,
            b"second payload".to_vec()
        )]
    );
}

/// Two files that share a display name are two rows, and the second row saves the second file.
///
/// Table 43's `/UF` is a name for a person, not an identity, so the list's keys are made distinct
/// and each key reaches its own stream.
#[test]
fn two_files_of_one_name_are_both_reachable() {
    let mut viewer = open();
    let rows = listed(&viewer);
    let posters: Vec<&String> = rows
        .iter()
        .filter(|row| row.starts_with("poster"))
        .collect();
    assert_eq!(posters.len(), 2, "two rows: {rows:?}");
    assert_ne!(posters[0], posters[1], "two keys: {rows:?}");
    let second = posters[1].clone();
    let chosen = extracted(
        &viewer
            .handle(Command::Extract { name: second })
            .collect::<Vec<_>>(),
    );
    assert_eq!(
        chosen
            .iter()
            .map(|(_, _, bytes)| bytes.as_slice())
            .collect::<Vec<_>>(),
        [b"the page's poster".as_slice()]
    );
}

/// The same document written under §7.6.4.2's standard security handler with Table 22's bit 5
/// clear and the empty user password, so it opens without a prompt and withholds extraction.
fn withholding_extraction() -> Vec<u8> {
    withholding_extraction_of(false)
}

/// [`withholding_extraction`] over [`pages_of_files`]`(blank_after)`.
fn withholding_extraction_of(blank_after: bool) -> Vec<u8> {
    use pdf_syntax::serialize::{Access, Assembly, Form, Options, Protection};

    let clear = pages_of_files(blank_after);
    let document = pdf_syntax::Document::open(clear).expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&document]);
    for number in 1..=if blank_after { 14 } else { 13 } {
        assembly
            .copy(0, pdf_syntax::ObjectId::new(number, 0))
            .expect("the fixture's object copies");
    }
    assembly.set_root(pdf_syntax::ObjectId::new(1, 0));
    let mut encrypted = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&document)),
        &Protection {
            access: Access {
                copy: false,
                ..Access::ALL
            },
            ..Protection::owner_only("owner")
        },
        &mut pdf_syntax::SystemEntropy,
        &mut encrypted,
    )
    .expect("the fixture encrypts");
    encrypted
}

/// A person's save is §7.6.4.2's "copy or otherwise extract", asked at the reader's level for it
/// as a copy is (2316-R07): `on` refuses and hands nothing over, `ask` holds the file until the
/// answer, and the `yes` hands over the file the question named.
#[test]
fn a_persons_save_asks_the_level_for_extracting() {
    let under = |level: RestrictionLevel| {
        let mut viewer = Viewer::new(400, 300, 1.0);
        viewer
            .handle(Command::Restrict(RestrictionScope::Window(
                RestrictionPolicy::default().with(Operation::Extract, level),
            )))
            .for_each(drop);
        let opened: Vec<Event> = viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: withholding_extraction().into(),
                password: None,
                fragment: None,
            })
            .collect();
        assert!(
            opened
                .iter()
                .any(|event| matches!(event, Event::Opened { .. })),
            "{opened:?}"
        );
        let saved: Vec<Event> = viewer
            .handle(Command::Extract {
                name: "b.txt".to_owned(),
            })
            .collect();
        (viewer, saved)
    };

    let (_, refused) = under(RestrictionLevel::On);
    assert!(extracted(&refused).is_empty(), "{refused:?}");
    assert!(
        refused
            .iter()
            .any(|event| matches!(event, Event::Refused { .. })),
        "{refused:?}"
    );

    let (mut viewer, asking) = under(RestrictionLevel::Ask);
    assert!(extracted(&asking).is_empty(), "{asking:?}");
    assert!(
        asking.iter().any(|event| matches!(
            event,
            Event::Asking {
                operation: Operation::Extract,
                ..
            }
        )),
        "{asking:?}"
    );
    let answered: Vec<Event> = viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert_eq!(
        extracted(&answered),
        [(
            "b.txt".to_owned(),
            Extraction::Asked,
            b"second payload".to_vec()
        )]
    );
}

/// Review 2470's V12, ADR 9199: a held extraction whose file is no longer listed when the `yes`
/// comes — the page carrying it turned away from — hands nothing over and says so, rather than
/// answering a person's `yes` with silence.
#[test]
fn a_yes_to_an_extraction_no_longer_listed_says_it_saved_nothing() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::Extract, RestrictionLevel::Ask),
        )))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: withholding_extraction_of(true).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let asking: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "b.txt".to_owned(),
        })
        .collect();
    assert!(
        asking
            .iter()
            .any(|event| matches!(event, Event::Asking { .. })),
        "{asking:?}"
    );
    viewer
        .handle(Command::GoTo(viewer_core::PageTarget::Next))
        .for_each(drop);
    let answered: Vec<Event> = viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert!(extracted(&answered).is_empty(), "{answered:?}");
    assert!(
        answered.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains("no longer listed"))
        )),
        "{answered:?}"
    );
}

/// One page whose `/AF` names `cut.txt`, a `/FlateDecode` stream cut in half: a zlib header and
/// one final stored block of 100 bytes (RFC 1951 section 3.2.4) of which only the first 40 are in
/// the file, so the decode reaches the end of its input before the block's end.
fn a_cut_attachment() -> Vec<u8> {
    let mut stream = vec![0x78, 0x01, 0x01, 100, 0, !100, 0xFF];
    stream.extend(std::iter::repeat_n(b'x', 40));
    let bodies: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /AF [4 0 R] >>".to_vec(),
        b"<< /Type /Filespec /F (cut.txt) /UF (cut.txt) /EF << /F 5 0 R >> >>".to_vec(),
        [
            format!(
                "<< /Type /EmbeddedFile /Filter /FlateDecode /Length {} >>\nstream\n",
                stream.len()
            )
            .into_bytes(),
            stream,
            b"\nendstream".to_vec(),
        ]
        .concat(),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", index + 1).into_bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let xref_at = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1);
    for offset in &offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        bodies.len() + 1
    );
    out.extend(tail.into_bytes());
    out
}

/// A file whose stream stops short is saved as what it is, and said to be damaged beside it: the
/// 40 bytes before the cut are the producer's, and the person is told they are not the whole file
/// (§7.11.4, the file is the stream's decoded data; review 2378's A07, ADR 7961).
#[test]
fn a_damaged_attachment_is_said_to_be_damaged_when_it_is_saved() {
    let mut viewer = open_bytes(a_cut_attachment());
    let events: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "cut.txt".to_owned(),
        })
        .collect();
    assert_eq!(
        extracted(&events),
        [("cut.txt".to_owned(), Extraction::Asked, vec![b'x'; 40])],
        "{events:?}"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. } if notes.iter().any(|note| note.contains("\"cut.txt\" is damaged")
                && note.contains("decoded only 40 byte(s)")
                && note.contains("not the whole of it"))
        )),
        "the damage is said: {events:?}"
    );
}

/// Review 2470's V04: one question at a time, and never one in another's place. A second asked
/// extraction while the first waits is refused out loud, naming the question that waits; the
/// `yes` then hands over the file the question named, never the second one (ADR 8416).
#[test]
fn a_second_question_while_one_waits_is_refused_and_the_yes_answers_the_first() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    viewer
        .handle(Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default().with(Operation::Extract, RestrictionLevel::Ask),
        )))
        .for_each(drop);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: withholding_extraction().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let first: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "a.txt".to_owned(),
        })
        .collect();
    assert!(
        first
            .iter()
            .any(|event| matches!(event, Event::Asking { .. })),
        "{first:?}"
    );
    let second: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "b.txt".to_owned(),
        })
        .collect();
    assert!(
        !second
            .iter()
            .any(|event| matches!(event, Event::Asking { .. })),
        "the second question is not put: {second:?}"
    );
    assert!(
        second.iter().any(|event| matches!(
            event,
            Event::Reported { notes, .. }
                if notes.iter().any(|note| note.contains("a question about saving an embedded file is waiting"))
        )),
        "the refusal names the question that waits: {second:?}"
    );
    let answered: Vec<Event> = viewer
        .handle(Command::Answer {
            document: DOCUMENT,
            proceed: true,
        })
        .collect();
    assert_eq!(
        extracted(&answered),
        [(
            "a.txt".to_owned(),
            Extraction::Asked,
            b"first payload".to_vec()
        )],
        "the yes answers the question it was asked"
    );
}

/// A document of one page whose `/AF` names object 4, with `bodies` as objects 4 onwards.
fn one_page_carrying(bodies: &[String]) -> Vec<u8> {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /AF [4 0 R] >>".to_owned(),
    ];
    objects.extend(bodies.iter().cloned());
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// Whether any report among `events` has a note containing every one of `parts`.
fn said(events: &[Event], parts: &[&str]) -> bool {
    events.iter().any(|event| {
        matches!(event, Event::Reported { notes, .. }
            if notes.iter().any(|note| parts.iter().all(|part| note.contains(part))))
    })
}

/// Review 2378's A08: a file that will not decode is said by its cause. A filter this program does
/// not decode is named as that, not as an encryption, and nothing is handed over (trap 5).
#[test]
fn an_attachment_that_will_not_decode_is_said_by_its_cause() {
    let mut viewer = open_bytes(one_page_carrying(&[
        "<< /Type /Filespec /F (odd.bin) /UF (odd.bin) /EF << /F 5 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Filter /NoSuchDecode /Length 2 >>\nstream\nhi\nendstream"
            .to_owned(),
    ]));
    let events: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "odd.bin".to_owned(),
        })
        .collect();
    assert!(extracted(&events).is_empty(), "{events:?}");
    assert!(
        said(
            &events,
            &["\"odd.bin\"", "/NoSuchDecode", "does not decode"]
        ),
        "{events:?}"
    );
    assert!(!said(&events, &["encryption"]), "{events:?}");
}

/// Review 2378's A09: Table 44's `/Size` is "[t]he size of the uncompressed embedded file, in
/// bytes", and a file decoding to fewer is handed over with both numbers said beside it.
#[test]
fn an_attachment_shorter_than_its_stated_size_is_said() {
    let mut viewer = open_bytes(one_page_carrying(&[
        "<< /Type /Filespec /F (short.txt) /UF (short.txt) /EF << /F 5 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Params << /Size 10 >> /Length 5 >>\nstream\nhello\nendstream"
            .to_owned(),
    ]));
    let events: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "short.txt".to_owned(),
        })
        .collect();
    assert_eq!(
        extracted(&events),
        [("short.txt".to_owned(), Extraction::Asked, b"hello".to_vec())],
        "{events:?}"
    );
    assert!(
        said(&events, &["\"short.txt\"", "5 byte(s)", "as 10"]),
        "{events:?}"
    );
}

/// Review 2378's A10 and review 3185's K08, from §7.11.4.2's own EXAMPLE: the related files array
/// of a DCS 1.0 image is the whole "set of five files", its first pair the file the specification
/// itself names, under a stream of its own. Each of the five is handed over once, under its name.
#[test]
fn a_file_with_related_files_hands_them_over_beside_it() {
    let mut bodies = vec![
        "<< /Type /Filespec /F (Sunset.eps) /UF (Sunset.eps) /EF << /F 5 0 R >> \
         /RF << /F 6 0 R >> >>"
            .to_owned(),
        "<< /Type /EmbeddedFile /Length 4 >>\nstream\nmain\nendstream".to_owned(),
        "[(Sunset.eps) 7 0 R (Sunset.C) 8 0 R (Sunset.M) 9 0 R (Sunset.Y) 10 0 R \
         (Sunset.K) 11 0 R]"
            .to_owned(),
    ];
    for file in ["unix", "cyan", "mage", "yell", "blak"] {
        bodies.push(format!(
            "<< /Type /EmbeddedFile /Length 4 >>\nstream\n{file}\nendstream"
        ));
    }
    let mut viewer = open_bytes(one_page_carrying(&bodies));
    let events: Vec<Event> = viewer
        .handle(Command::Extract {
            name: "Sunset.eps".to_owned(),
        })
        .collect();
    let files: Vec<(String, Vec<u8>)> = extracted(&events)
        .into_iter()
        .map(|(name, _, bytes)| (name, bytes))
        .collect();
    let expected = [
        ("Sunset.eps", b"main"),
        ("Sunset.C", b"cyan"),
        ("Sunset.M", b"mage"),
        ("Sunset.Y", b"yell"),
        ("Sunset.K", b"blak"),
    ];
    assert_eq!(
        files,
        expected.map(|(name, bytes)| (name.to_owned(), bytes.to_vec())),
        "{events:?}"
    );
}

/// Review 3185's K10: Annex O's `ef` names one file, and a host opens what comes as
/// `Extraction::Fragment` where it is a PDF. The files §7.11.4.2 relates to it were named by the
/// document alone, so an address hands over the one it names and says the others are there.
#[test]
fn an_address_naming_a_file_hands_over_that_file_alone() {
    let bytes = one_page_carrying(&[
        "<< /Type /Filespec /F (a.pdf) /UF (a.pdf) /EF << /F 5 0 R >> /RF << /F 6 0 R >> >>"
            .to_owned(),
        "<< /Type /EmbeddedFile /Length 9 >>\nstream\n%PDF-main\nendstream".to_owned(),
        "[(a.pdf) 5 0 R (b.pdf) 7 0 R]".to_owned(),
        "<< /Type /EmbeddedFile /Length 9 >>\nstream\n%PDF-next\nendstream".to_owned(),
    ]);
    let mut viewer = Viewer::new(400, 400, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: Some("ef=a.pdf".to_owned()),
        })
        .collect();
    assert_eq!(
        extracted(&events),
        [(
            "a.pdf".to_owned(),
            Extraction::Fragment,
            b"%PDF-main".to_vec()
        )],
        "{events:?}"
    );
    assert!(said(&events, &["a.pdf", "1 file(s) related"]), "{events:?}");
}

/// ADR 9894: an `/EmbeddedFiles` tree with more in it than this program reads is not written back
/// short, so a file is neither put into it nor taken out of it, and the person is told which of the
/// two did not happen and that the document is as it was. The keys pass the reader's bound: 1025 of
/// them name one string of 64 KiB.
#[test]
fn a_file_refused_by_a_tree_read_short_is_said_to_the_person() {
    let [spec, stream] = file("old.txt", 7, "old");
    let mut viewer = open_bytes(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>".to_owned(),
        format!(
            "<< /Names [(old.txt) 6 0 R {}] >>",
            "5 0 R 6 0 R ".repeat(1025)
        ),
        format!("({})", "k".repeat(1 << 16)),
        spec,
        stream,
    ]));
    let mut said = |edit: viewer_core::Edit| -> Vec<String> {
        viewer
            .handle(Command::Edit(edit))
            .flat_map(|event| match event {
                Event::Reported { notes, .. } => notes,
                Event::Dirty { .. } => panic!("nothing was changed"),
                _ => Vec::new(),
            })
            .collect()
    };
    let attached = said(viewer_core::Edit::Attach {
        bytes: b"new".to_vec().into(),
        name: "new.txt".to_owned(),
        description: None,
        mime: None,
        home: viewer_core::AttachHome::Document,
    });
    assert!(
        matches!(attached.as_slice(), [one] if one.ends_with("nothing was attached")),
        "{attached:?}"
    );
    let detached = said(viewer_core::Edit::Detach {
        name: "old.txt".to_owned(),
    });
    assert!(
        matches!(detached.as_slice(), [one] if one.ends_with("nothing was detached")),
        "{detached:?}"
    );
}

/// ADRs 10396 and 10397: a damaged file files two files under one name, one of them in UTF-16BE, and
/// the page's `/AF` names the first. Taking the name out takes one and says that another is there;
/// taking it out again takes that one too; and the save says what still names the first.
#[test]
fn of_two_files_of_one_name_the_person_is_told_of_the_one_that_is_left() {
    let [first, first_stream] = file("old.txt", 5, "one");
    let [second, second_stream] = file("old.txt", 7, "two");
    let mut viewer = open_bytes(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(old.txt) 4 0 R \
         <FEFF006F006C0064002E007400780074> 6 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /AF [4 0 R] >>".to_owned(),
        first,
        first_stream,
        second,
        second_stream,
    ]));
    let mut said = |command: Command| -> Vec<String> {
        viewer
            .handle(command)
            .flat_map(|event| match event {
                Event::Reported { notes, .. } => notes,
                _ => Vec::new(),
            })
            .collect()
    };
    let detach = || {
        Command::Edit(viewer_core::Edit::Detach {
            name: "old.txt".to_owned(),
        })
    };
    let first_time = said(detach());
    assert!(
        matches!(first_time.as_slice(), [one] if one.ends_with("still holds one of that name")),
        "{first_time:?}"
    );
    let twice = said(detach());
    assert!(
        !twice.iter().any(|one| one.contains("nothing was")),
        "{twice:?}"
    );
    let saved = said(Command::Save);
    assert!(
        saved
            .iter()
            .any(|one| one.contains("still named by page 1's /AF")),
        "{saved:?}"
    );
}
