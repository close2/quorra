//! A run of regular characters the window draws as the number on its front is written as that
//! number, the loss `content-as-drawn`, and the page stays text (`doc/adr/2638`).
//!
//! The expected values come from ISO 32000-2: §7.2.3 ("A sequence of consecutive regular
//! characters comprises a single token"), so `33600.272.58` is one token; §7.3.3, which spells a
//! real with one period, so that token is no number and the checker reads it as the operator
//! §7.8.2 makes of a keyword (`doc/adr/2619`); and from this reader's salvage of the front of such
//! a run (`doc/adr/1004`), which is what the window draws: `33600.272` from `33600.272.58` and
//! `454` from `454` followed by the byte 85h. A run whose front is no number is not a run this
//! reader draws, and its page keeps the fence's answer.
//!
//! A lone `>` or `)` is a delimiter (§7.2.3) that opens nothing, which this tree's lexer hands over
//! as a keyword: the reader meets §7.8.2's error and clears the operands before it, so where none
//! stands before it the page draws as though the byte were white space, and it is written as white
//! space under the same loss (`doc/adr/2859`). After an operand its clearing changes the drawing,
//! and it is left.
use super::statement::{holds_fact, stated};
use super::*;
use pdf_archive::Flavour;
use pdf_archive_convert::Loss;

const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";

/// A simple font with no program and no descriptor, which the conversion embeds a shipped face
/// for (ISO 19005-2 section 6.2.11.4.1).
const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// The front of RFC 1950's zlib framing around one RFC 1951 stored block of `whole` — the
/// encoding ISO 32000-2 §7.4.4.1 names for `FlateDecode` — cut after its first `kept` bytes, so the
/// block states a length that runs past what the stream holds.
fn a_stored_block_cut_after(whole: &[u8], kept: usize) -> Vec<u8> {
    let len = u16::try_from(whole.len()).expect("one stored block is at most 65535 bytes");
    // RFC 1950 section 2.2: CM 8, CINFO 7 and an FCHECK making the header a multiple of 31; RFC
    // 1951 section 3.2.4: BFINAL and BTYPE 00, then LEN and its one's complement NLEN.
    let mut out = vec![0x78, 0x01, 0x01];
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(&whole[..kept]);
    out
}

/// A page showing "Hello" in Helvetica, then `more`, its content stream written whole.
fn a_page_drawing(more: &[u8]) -> Vec<u8> {
    a_page_whose_stream_is(
        String::new(),
        [&b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET "[..], more].concat(),
    )
}

/// A page showing whatever `data` draws, under `dict` added to its content stream's dictionary.
fn a_page_whose_stream_is(dict: String, data: Vec<u8>) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((dict, data)),
        objects: vec![HELVETICA.to_owned()],
        ..Conforming::part_two()
    }
    .build()
}

/// The plan a shipped profile makes for `target`, with the authorisations its `discard` steps
/// stand for and the preservations its `append-statement` steps ask.
fn under(profile: &str, target: Target) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named(profile)
        .expect("a shipped profile")
        .text;
    let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// Whether `haystack` holds `needle` as a run of bytes.
fn holds_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn a_run_the_window_draws_as_a_number_is_written_as_that_number_and_the_page_stays_text() {
    let source = a_page_drawing(b"q 33600.272.58 0 m 10 10 l S Q");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([Loss::ContentAsDrawn]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let conversion = conversion(&report);
        assert!(
            conversion.photographed.is_empty(),
            "no page is photographed"
        );
        let [written] = conversion.runs_written_as_drawn.as_slice() else {
            panic!("one run: {:?}", conversion.runs_written_as_drawn);
        };
        assert_eq!(written.pages, [1]);
        assert_eq!(written.run, b"33600.272.58");
        assert_eq!(written.number, b"33600.272");
        // The producer's operators around the run are the producer's, byte for byte.
        let contents = decoded_contents(&output);
        assert!(
            holds_bytes(&contents, b"q 33600.272 0 m 10 10 l S Q"),
            "{}",
            String::from_utf8_lossy(&contents)
        );
        assert!(!holds_bytes(&contents, b"33600.272.58"));
        let json = conversion.to_json().render();
        assert!(json.contains("33600.272.58"), "{json}");
        // The file's own `xmpMM:History` names the run and the number.
        let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
        assert!(packet.contains("33600.272.58"), "{packet}");
    }
}

// The plant: a `)` where no string began, standing after the operand `1`, which the reader's
// clearing at the `)` discards; written as white space it would hand `1` to the `S` after it, so it
// is left, and the page it stands on is photographed for the operator row. The run beside it is in
// the content the photograph took off the page, so no run is written and none is reported (ADR 9855).
#[test]
fn a_stray_delimiter_after_an_operand_keeps_its_page_photographed() {
    let source = a_page_drawing(b"q 33600.272.58 0 m 10 10 l 1 ) S Q");
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
    let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
        panic!("{:?}", decision(&report, OPERATORS));
    };
    assert!(
        losses.iter().any(|loss| loss == Loss::PageAsImage),
        "{}",
        losses.words()
    );
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pages = &conversion(&report).photographed;
    assert_eq!(pages.len(), 1, "{pages:?}");
    assert_eq!(pages[0].requirements, [OPERATORS]);
    assert!(
        !losses.contains(Loss::ContentAsDrawn)
            && conversion(&report).runs_written_as_drawn.is_empty(),
        "nothing says a run was written into a page that is a picture: {:?}",
        conversion(&report).runs_written_as_drawn
    );
}

// A `>` that closes nothing, standing after a string shown where no operand does. The reader
// clears nothing at it, so the stream is written with white space in the delimiter's place, the
// producer's other bytes kept, and the page stays text. `hesr13613-sup-0001-Authormatrix.pdf`
// writes a `Tj` after it, which is given no operand either way: that is §7.8.2's shortfall, which
// no rewrite answers and which is refused by name (ADR 3542), so it is not this fixture's.
#[test]
fn a_lone_delimiter_where_no_operand_stands_is_written_as_white_space() {
    let source = a_page_drawing(b"BT /F1 12 Tf 10 80 Td (World) Tj > ET");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([Loss::ContentAsDrawn]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let conversion = conversion(&report);
        assert!(conversion.settled.is_empty(), "{:?}", conversion.settled);
        assert_eq!(
            conversion.photographed,
            [] as [pdf_archive_convert::PhotographedPage; 0]
        );
        let [written] = conversion.runs_written_as_drawn.as_slice() else {
            panic!("one delimiter: {:?}", conversion.runs_written_as_drawn);
        };
        assert_eq!(written.run, b">");
        assert_eq!(written.number, [] as [u8; 0]);
        let contents = decoded_contents(&output);
        assert!(
            holds_bytes(&contents, b"(World) Tj   ET"),
            "{}",
            String::from_utf8_lossy(&contents)
        );
    }
}

// A lone `)` where no operand stands, beside an operator no write answers: the page is photographed
// for the operator row either way, and with its content go the run and the delimiter, so neither is
// reported written.
#[test]
fn a_lone_delimiter_beside_an_unanswered_operator_is_left_with_its_page() {
    let source = a_page_drawing(b"q 33600.272.58 0 m 10 10 l S Q ) 1 Frobnicate");
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let conversion = conversion(&report);
    assert_eq!(conversion.photographed.len(), 1);
    assert!(
        conversion.runs_written_as_drawn.is_empty(),
        "{:?}",
        conversion.runs_written_as_drawn
    );
}

// An operator no table defines, where no operand stands: `sci-notation.pdf`'s `ETBT`, the producer's
// `ET BT` run together. The reader clears nothing at it and the text object goes on, so the next
// `Td` moves from the line the first show began, and the keyword is written as the white space it
// was read as, under the proof (`doc/adr/3698`).
#[test]
fn an_undefined_operator_where_no_operand_stands_is_written_as_white_space() {
    let source = a_page_drawing(b"BT /F1 12 Tf 10 80 Td (Hello) Tj ETBT 0 -14 Td (World) Tj ET");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([Loss::ContentAsDrawn]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let conversion = conversion(&report);
        assert!(conversion.photographed.is_empty(), "the page stays text");
        let [written] = conversion.runs_written_as_drawn.as_slice() else {
            panic!("one keyword: {:?}", conversion.runs_written_as_drawn);
        };
        assert_eq!(written.run, b"ETBT");
        assert_eq!(written.number, [] as [u8; 0]);
        let contents = decoded_contents(&output);
        assert!(
            holds_bytes(&contents, b"(Hello) Tj   0 -14 Td"),
            "{}",
            String::from_utf8_lossy(&contents)
        );
    }
}

// The control: after an operand the reader's clearing discards it, which is what drew the page, so
// the keyword is left and `as-shown` keeps the fence's refusal.
#[test]
fn an_undefined_operator_after_an_operand_keeps_the_fence_under_as_shown() {
    let source = a_page_drawing(b"1 0 0 ETBT rg 0 0 m 5 5 l S");
    let (report, output) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
    assert!(output.is_none());
}

// The proof draws both files, and nobody watches it: forty forms each drawing the next twice are
// 2^40 readings, of which it takes its allowance (`doc/adr/10507`). Two pages cut short alike are no
// proof of the rest, so the keyword is not written, and the conversion ends.
#[test]
fn a_page_past_the_allowance_proves_no_write() {
    let mut objects = vec![HELVETICA.to_owned()];
    for level in 0..40 {
        let (content, next) = match level {
            39 => ("0 0 9 9 re f", 7),
            _ => ("0 g /F Do /F Do", 8 + level),
        };
        objects.push(format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /XObject \
             << /F {next} 0 R >> >> /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >> /XObject << /F 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"0 g BT /F1 12 Tf 10 100 Td (Hello) Tj ETBT 0 -14 Td (World) Tj ET /F Do".to_vec(),
        )),
        objects,
        ..Conforming::part_two()
    }
    .build();
    let (report, _) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        matches!(decision(&report, OPERATORS), Decision::Refused(_)),
        "{:?}",
        decision(&report, OPERATORS)
    );
    let written = &conversion(&report).runs_written_as_drawn;
    assert!(written.is_empty(), "the keyword is left: {written:?}");
}

// An operator no table defines inside a compatibility section, with operands before it: ISO
// 32000-2 Table 33's `BX` has "Unrecognised operators (along with their operands) shall be ignored
// without error until the balancing EX operator is encountered", so the operator and its operands
// are written as one white-space character, under the loss and the proof (`doc/adr/8302`).
#[test]
fn an_undefined_operator_inside_a_compatibility_section_is_written_out_with_its_operands() {
    let source =
        a_page_drawing(b"BT /F1 12 Tf 10 80 Td (Hello) Tj ET BX 1 2 /Frame frob EX 0 0 m 5 5 l S");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([Loss::ContentAsDrawn]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        let part = if matches!(target, Target::Two(_)) {
            "2b"
        } else {
            "4"
        };
        for_verapdf(&format!("compatibility-section-{part}.pdf"), &output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let conversion = conversion(&report);
        assert!(conversion.photographed.is_empty(), "the page stays text");
        let [written] = conversion.runs_written_as_drawn.as_slice() else {
            panic!("one operator: {:?}", conversion.runs_written_as_drawn);
        };
        assert_eq!(written.run, b"1 2 /Frame frob");
        assert_eq!(written.number, [] as [u8; 0]);
        let contents = decoded_contents(&output);
        assert!(
            holds_bytes(&contents, b"ET BX   EX 0 0 m"),
            "{}",
            String::from_utf8_lossy(&contents)
        );
    }
}

// The control: `EX` closes the section, and after it §7.8.2's error stands again, so an undefined
// operator after an operand is left and `as-shown` keeps the fence's refusal (`doc/adr/8302`).
#[test]
fn an_undefined_operator_after_the_section_closes_keeps_the_fence_under_as_shown() {
    let source = a_page_drawing(b"BX EX 1 0 0 frob rg 0 0 m 5 5 l S");
    let (report, output) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
    assert!(output.is_none());
}

// The control: a `>` after operands is where the reader's clearing discards them, so it is left
// and `as-shown` keeps the fence's refusal.
#[test]
fn a_lone_delimiter_after_operands_keeps_the_fence_under_as_shown() {
    let source = a_page_drawing(b"1 0 0 > rg 0 0 m 5 5 l S");
    let (report, output) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
    assert!(output.is_none());
}

// A FlateDecode stream cut inside its one stored block (RFC 1951 section 3.2.4) decodes to the
// bytes before the cut, which every reader draws; the run that ends them is written as `454`.
#[test]
fn a_run_ending_a_damaged_stream_is_written_as_the_number_it_draws() {
    let front = b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET 1 0 0 1 10 454\x85".to_vec();
    let whole = [&front[..], b" cm 0 0 m 5 5 l S"].concat();
    let cut = a_stored_block_cut_after(&whole, front.len());
    let source = a_page_whose_stream_is("/Filter /FlateDecode".to_owned(), cut);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
    let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
        panic!("{:?}", decision(&report, OPERATORS));
    };
    assert!(
        losses.iter().eq([Loss::ContentAsDrawn]),
        "{}",
        losses.words()
    );
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let conversion = conversion(&report);
    let [written] = conversion.runs_written_as_drawn.as_slice() else {
        panic!("one run: {:?}", conversion.runs_written_as_drawn);
    };
    assert_eq!(written.run, b"454\x85");
    assert_eq!(written.number, b"454");
    let contents = decoded_contents(&output);
    assert!(
        contents.ends_with(b"1 0 0 1 10 454"),
        "{}",
        String::from_utf8_lossy(&contents)
    );
    assert!(conversion.to_json().render().contains("454\\\\x85"));
}

// `as-shown` discards at the operator row, which authorises `content-as-drawn` and nothing that
// removes an operator: a page whose one unlisted operator is no run keeps the fence's refusal.
#[test]
fn an_operator_that_is_no_run_keeps_the_fence_under_as_shown() {
    let source = a_page_drawing(b"1 2 Frobnicate");
    let (report, output) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
    assert!(output.is_none());
    assert_eq!(
        conversion(&report).runs_written_as_drawn,
        [] as [pdf_archive_convert::WrittenRun; 0]
    );
}

#[test]
fn state_every_loss_names_each_run_on_its_appended_page() {
    let source = a_page_drawing(b"q 33600.272.58 0 m 3NT-DE290.58 10 l S Q");
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &under("state-every-loss", target));
    let output = output.expect("a file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let conversion = conversion(&report);
    assert_eq!(conversion.runs_written_as_drawn.len(), 2);
    let statement = conversion.statement.as_ref().expect("a statement page");
    assert!(
        statement.sites.contains(&OPERATORS),
        "{:?}",
        statement.sites
    );
    let page = stated(&output, statement);
    for fact in [
        "Loss: content-as-drawn",
        "Pages: 1",
        "Run as the producer wrote it: 33600.272.58",
        "Number written: 33600.272 (ISO 32000-2 7.3.3)",
        "Run as the producer wrote it: 3NT-DE290.58",
        "Number written: 3 (ISO 32000-2 7.3.3)",
    ] {
        assert!(holds_fact(&page, fact), "{fact}:\n{page}");
    }
}

// The bound: each run is at least two bytes, a digit and what the number leaves out, so the runs
// one stream yields are at most half its length, and one conversion writes at most 65536 of them
// (`as_drawn::MOST_RUNS`, ISO 32000-2 setting no limit of its own). At the bound every run is
// written and the file's own history names the first sixteen and counts the rest; one past it,
// none is, and the operator row keeps its refusal.
#[test]
fn the_runs_one_conversion_writes_are_bounded_and_tested_at_the_bound() {
    const MOST_RUNS: usize = 1 << 16;
    let target = Target::Two(Level::B);
    let at_the_bound = b"1.2.3 ".repeat(MOST_RUNS);
    assert!(MOST_RUNS <= at_the_bound.len() / 2);
    let (report, output) = convert_with_plan(
        &a_page_drawing(&at_the_bound),
        &under("at-least-a-scan", target),
    );
    let output = output.expect("a file is written");
    assert_eq!(conversion(&report).runs_written_as_drawn.len(), MOST_RUNS);
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains(&format!("and {} more", MOST_RUNS - 16)),
        "{}",
        &packet[..packet.len().min(4000)]
    );
    let past = b"1.2.3 ".repeat(MOST_RUNS + 1);
    let (report, _) = convert_with_plan(&a_page_drawing(&past), &under("at-least-a-scan", target));
    assert_eq!(
        conversion(&report).runs_written_as_drawn,
        [] as [pdf_archive_convert::WrittenRun; 0]
    );
    assert!(
        !matches!(
            decision(&report, OPERATORS),
            Decision::Authorised { losses, .. } if losses.iter().any(|loss| loss == Loss::ContentAsDrawn)
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
}

// `hesr13613-sup-0001-Authormatrix.pdf`'s other shape: the lone `>` stands in a form whose own
// `/Resources` writes a Type 0 font directly, its embedded Type 2 CIDFont stating no
// `/CIDToGIDMap`. ISO 32000-1's Table 117 gives that entry the default `Identity`, so the form is a
// holder the CIDFont is given the entry in (ADR 2722), and the delimiter's repair rewrites the
// same form's bytes. The repair changes the stream's filter and length and nothing else of its
// dictionary, so the dictionary is still given the entry, in the first pass (ADR 2860).
#[test]
fn a_form_whose_bytes_are_written_as_drawn_keeps_its_cid_font_s_identity_map() {
    let source = Conforming {
        resources: "/XObject << /Fm0 8 0 R >>".to_owned(),
        contents: Some((String::new(), b"/Fm0 Do".to_vec())),
        objects: vec![
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 7 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            {
                let data = b"BT /F0 12 Tf 10 100 Td <0024> Tj > ET";
                stream(
                    &format!(
                        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font \
                         << /F0 << /Type /Font /Subtype /Type0 /BaseFont /LiberationSans \
                         /Encoding /Identity-H /DescendantFonts [<< /Type /Font /Subtype \
                         /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << /Registry \
                         (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 6 0 R \
                         /DW 1000 /W [36 [667]] >>] >> >> >> /Length {}",
                        data.len()
                    ),
                    data,
                )
            },
        ],
        ..Conforming::part_two()
    }
    .build();
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let mapped = decision(&report, "fonts/cid-to-gid-map-present");
        assert_eq!(
            mapped.rewrite(),
            Some(Rewrite::CidToGidIdentity),
            "{mapped:?}"
        );
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{:?}", decision(&report, OPERATORS));
        };
        assert!(
            losses.iter().eq([Loss::ContentAsDrawn]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let conversion = conversion(&report);
        assert!(conversion.settled.is_empty(), "{:?}", conversion.settled);
        assert_eq!(
            conversion.photographed,
            [] as [pdf_archive_convert::PhotographedPage; 0]
        );
        let [written] = conversion.runs_written_as_drawn.as_slice() else {
            panic!("one delimiter: {:?}", conversion.runs_written_as_drawn);
        };
        assert_eq!(written.run, b">");
    }
}

// The guard: in a file one of whose streams did not decode, an undefined keyword may be the
// damage's bytes rather than anything a producer wrote, so nothing is written for it (`doc/adr/3698`
// item 5). pdf.js's `issue19484_2` is the case: its content stream decrypts to noise. Here the page
// also paints a form whose `/LZWDecode` filter is given an `/EarlyChange` Table 8 does not admit
// ("0" or "1"), which the decode refuses, so the reader logs `syntax/stream-data-undecodable`, and
// the `ETBT` on the page, which a clean file would have written as white space, is left:
// `as-shown` keeps the fence's refusal.
#[test]
fn an_undefined_operator_is_not_written_in_a_file_with_a_stream_that_did_not_decode() {
    let noise = b"\x80\x0b\x60\x50\x22\x0c\x0c\x85\x01";
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >> /XObject << /Fm0 7 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 80 Td (Hello) Tj ETBT 0 -14 Td (World) Tj ET q /Fm0 Do Q".to_vec(),
        )),
        objects: vec![HELVETICA.to_owned()],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Filter /LZWDecode \
                 /DecodeParms << /EarlyChange 7 >> /Length {}",
                noise.len()
            ),
            noise,
        )],
        ..Conforming::part_two()
    }
    .build();
    let document = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let _ = pdf_archive::check(&document, Target::Two(Level::B));
    assert!(
        document
            .repairs()
            .iter()
            .any(|logged| logged.class.name == "syntax/stream-data-undecodable"),
        "the form does not decode: {:?}",
        document
            .repairs()
            .iter()
            .map(|logged| logged.class.name)
            .collect::<Vec<_>>()
    );
    let (report, output) = convert_with_plan(&source, &under("as-shown", Target::Two(Level::B)));
    assert!(
        conversion(&report)
            .runs_written_as_drawn
            .iter()
            .all(|written| written.run != b"ETBT"),
        "{:?}",
        conversion(&report).runs_written_as_drawn
    );
    assert!(
        matches!(
            decision(&report, OPERATORS),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, OPERATORS)
    );
    assert!(output.is_none());
}

#[test]
fn a_run_in_a_file_already_claiming_its_target_is_named_in_its_history() {
    // The file claims the target it is converted to, and the run is the one thing it fails, so no
    // other rewrite writes the packet: the entry naming the run and its number is the condition of
    // writing the run at all (`doc/adr/2638`), and the file has to carry it (ADR 8701).
    for (base, target) in [
        (Conforming::part_two(), Target::Two(Level::B)),
        (Conforming::default(), Target::Four(Flavour::Plain)),
    ] {
        let source = Conforming {
            contents: Some((String::new(), b"q 33600.272.58 0 m 10 10 l S Q".to_vec())),
            ..base
        }
        .build();
        let (report, output) = convert_with_plan(&source, &under("at-least-a-scan", target));
        let Decision::Authorised { losses, .. } = decision(&report, OPERATORS) else {
            panic!("{target}: {:?}", decision(&report, OPERATORS));
        };
        assert!(losses.iter().eq([Loss::ContentAsDrawn]), "{target}");
        let output = output.expect("a file is written");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
        assert!(
            packet.contains("33600.272.58") && packet.contains("content-as-drawn"),
            "{target}: the history names the run and its loss\n{packet}"
        );
    }
}
