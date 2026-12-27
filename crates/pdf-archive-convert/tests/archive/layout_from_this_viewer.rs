//! A simple font outside the standard 14 that states neither a descriptor nor `/Widths` converts
//! behind the loss `layout-from-this-viewer` (`doc/questions/A687`, `doc/adr/2504`).
//!
//! ISO 32000-2 §9.6.2.1's Table 109 makes `/Widths` and `/FontDescriptor` required of every
//! simple font but the fourteen; the layout of any other name is stated by nothing, so what the
//! output states is this viewer's. `at-least-a-scan` discards the loss and `as-shown` stops on it.
//! One that leaves out only the descriptor has stated its layout, and keeps it with no loss
//! (`doc/adr/3047`).

use super::*;

/// A page showing `Hello` in a simple font stated by name alone: the subtype and `/BaseFont` the
/// caller writes (`base_font` is the whole entry, or empty), no `/FontDescriptor`, no `/Widths`.
fn a_font_stating_nothing(subtype: &str, base_font: &str, extra: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![format!(
            "<< /Type /Font /Subtype /{subtype} {base_font} /Encoding /WinAnsiEncoding {extra} >>"
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// Every loss a face embedded over a font the file did not describe can incur, authorised: which
/// of the face losses a fixture incurs depends on the faces the machine has installed.
fn every_font_loss() -> Authorisations {
    let mut authorised = the_face_losses_authorised();
    authorised.authorise(Loss::LayoutFromThisViewer);
    authorised
}

/// The converted font's entry, converted to `target` with every font loss authorised.
fn converted(source: &[u8], target: Target) -> (Converted, Vec<u8>) {
    let (report, output) = convert(source, target, every_font_loss());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{target}: what was written is held to the target again"
    );
    (report, output)
}

#[test]
fn a_named_face_outside_the_fourteen_converts_under_the_loss_at_both_parts() {
    for subtype in ["Type1", "MMType1", "TrueType"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let source = a_font_stating_nothing(subtype, "/BaseFont /Arial", "");
            let (report, output) = converted(&source, target);
            let font = conversion(&report).substituted.first().expect("one font");
            assert!(
                font.losses.contains(Loss::LayoutFromThisViewer),
                "{subtype} {target}: {}",
                font.losses.words()
            );
            let (held, dict) = described_font(&output);
            assert_eq!(name_entry(&held, &dict, "BaseFont"), "Arial", "{subtype}");
            let descriptor = held.get_key(&dict, "FontDescriptor");
            let descriptor = descriptor.as_dict().expect("a descriptor");
            assert_eq!(name_entry(&held, descriptor, "FontName"), "Arial");
            assert!(
                held.get_key(&dict, "Widths").as_array().is_some(),
                "{subtype}: the widths the page is laid out by are stated"
            );
            // The face's program sits under a key of the descriptor, so the font is drawn from
            // its own program and from no substitute.
            assert!(
                ["FontFile2", "FontFile3"]
                    .iter()
                    .any(|key| !held.get_key(descriptor, key).is_null()),
                "{subtype}: a program is embedded"
            );
        }
    }
}

#[test]
fn the_widths_written_are_the_layout_the_viewer_drew_to_a_thousandth_of_an_em() {
    // ADR 2477's proof: the converted font read back through this reader's own font loader
    // advances every one of the 256 codes as the source font did, and is drawn from its own
    // program rather than from a substitute.
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Arial", "");
    let target = Target::Two(Level::B);
    let (_, output) = converted(&source, target);
    let drawn = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let before = drawn
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("font");
    let before = pdf_font::LoadedFont::load(&drawn, &before, "F1").expect("the source loads");
    let (held, dict) = described_font(&output);
    let after = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("the output loads");
    assert!(
        after.substitute_program().is_none(),
        "the output is drawn from the program it embeds"
    );
    for code in 0..=u8::MAX {
        let code = pdf_font::Code::single_byte(code);
        let (was, is) = (before.advance(code), after.advance(code));
        assert!(
            (was - is).abs() < 0.001,
            "code {}: {was} em before, {is} em after",
            code.value()
        );
    }
}

#[test]
fn a_font_naming_no_base_font_is_given_one_equal_to_its_descriptors_font_name() {
    // Table 120's `/FontName`: "This name shall be the same as the value of BaseFont in the font
    // or CIDFont dictionary that refers to this font descriptor." veraPDF 6.2.11.2 test 3.
    let source = a_font_stating_nothing("TrueType", "", "");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = converted(&source, target);
        let (held, dict) = described_font(&output);
        let base_font = name_entry(&held, &dict, "BaseFont");
        assert!(!base_font.is_empty(), "{target}: a BaseFont is supplied");
        assert!(
            !base_font.contains(' '),
            "{base_font:?} is a PostScript name"
        );
        let descriptor = held.get_key(&dict, "FontDescriptor");
        let descriptor = descriptor.as_dict().expect("a descriptor");
        assert_eq!(name_entry(&held, descriptor, "FontName"), base_font);
        assert!(
            conversion(&report)
                .substituted
                .first()
                .is_some_and(|font| font.losses.contains(Loss::LayoutFromThisViewer)),
            "{target}"
        );
    }
}

#[test]
fn the_name_supplied_is_the_postscript_name_the_embedded_program_states() {
    use skrifa::MetadataProvider as _;

    if judged_without_machine_faces(
        the_name_supplied_is_the_postscript_name_the_embedded_program_states,
    ) {
        return;
    }
    // ISO 32000-2 §9.6.3: "If the TrueType or OpenType font program's "name" table contains a
    // PostScript language name, it should be used." The name table's name ID 6 is read from the
    // program the output carries, not from anything the converter wrote beside it.
    let source = a_font_stating_nothing("TrueType", "", "");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (_, output) = converted(&source, target);
        let (held, dict) = described_font(&output);
        let descriptor = held.get_key(&dict, "FontDescriptor");
        let descriptor = descriptor.as_dict().expect("a descriptor");
        let program = held.get_key(descriptor, "FontFile2");
        let program = program
            .as_stream()
            .expect("an sfnt program under FontFile2");
        let bytes = held.decoded_stream_data(program).expect("it decodes");
        let font = skrifa::FontRef::new(&bytes).expect("the program is an sfnt");
        let stated: String = font
            .localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
            .english_or_first()
            .expect("the program states a PostScript name")
            .chars()
            .collect();
        assert_eq!(name_entry(&held, &dict, "BaseFont"), stated, "{target}");
        assert_eq!(
            name_entry(&held, descriptor, "FontName"),
            stated,
            "{target}"
        );
    }
}

#[test]
fn a_base_font_the_file_states_is_kept_byte_for_byte() {
    // A name with bytes outside ASCII (UTF-8, which ISO 19005 binds names to) must survive as the
    // same bytes in both entries, because Table 120 asks for equality of the names.
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Ari#c3#a9l", "");
    let (_, output) = converted(&source, Target::Two(Level::B));
    let (held, dict) = described_font(&output);
    let bytes = |dict: &pdf_syntax::object::Dictionary, key: &str| {
        held.get_key(dict, key)
            .as_name()
            .map(|name| name.as_bytes().to_vec())
    };
    let descriptor = held.get_key(&dict, "FontDescriptor");
    let descriptor = descriptor.as_dict().expect("a descriptor");
    assert_eq!(
        bytes(&dict, "BaseFont"),
        Some("Ari\u{e9}l".as_bytes().to_vec())
    );
    assert_eq!(
        bytes(descriptor, "FontName"),
        Some("Ari\u{e9}l".as_bytes().to_vec())
    );
}

#[test]
fn without_the_loss_the_conversion_names_it_and_writes_nothing() {
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Tahoma", "");
    let mut partial = every_font_loss();
    partial.layout_from_this_viewer = false;
    let (report, output) = convert(&source, Target::Two(Level::B), partial);
    assert!(output.is_none(), "nothing is written");
    let Decision::Unauthorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!(
            "the font requirement waits on the loss: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        );
    };
    assert!(
        losses.contains(Loss::LayoutFromThisViewer),
        "{}",
        losses.words()
    );
}

#[test]
fn the_standard_fourteen_by_name_do_not_incur_the_loss() {
    // Annex D publishes their metrics, so the layout is the standard's and not this viewer's.
    let source = a_font_stating_nothing("Type1", "/BaseFont /Helvetica", "");
    let (report, _) = converted(&source, Target::Two(Level::B));
    let font = conversion(&report).substituted.first().expect("one font");
    assert!(!font.losses.contains(Loss::LayoutFromThisViewer));
}

/// `Hello`'s four letters at Arial's widths, which the shipped sans face shares, and no other.
const HELLO_WIDTHS: &str = "/FirstChar 72 /LastChar 111 /Widths [722 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \
                            0 0 0 0 0 0 0 0 0 0 0 0 0 556 0 0 0 0 0 0 222 0 0 556]";

/// A font outside the fourteen stating `/Widths` and no descriptor is laid out by its own widths
/// (ISO 32000-2 §9.2.4), so it is given the descriptor Table 109 requires and keeps them, and the
/// layout is no loss (`doc/adr/3047`).
#[test]
fn a_font_stating_widths_but_no_descriptor_keeps_them_beside_the_descriptor_it_is_given() {
    for subtype in ["Type1", "TrueType"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let source = a_font_stating_nothing(subtype, "/BaseFont /Arial", HELLO_WIDTHS);
            let (report, output) = converted(&source, target);
            let font = conversion(&report).substituted.first().expect("one font");
            assert!(
                !font.losses.contains(Loss::LayoutFromThisViewer),
                "{subtype} {target}: {}",
                font.losses.words()
            );
            let (held, dict) = described_font(&output);
            assert_eq!(name_entry(&held, &dict, "BaseFont"), "Arial", "{subtype}");
            let descriptor = held.get_key(&dict, "FontDescriptor");
            let descriptor = descriptor.as_dict().expect("a descriptor");
            assert_eq!(name_entry(&held, descriptor, "FontName"), "Arial");
            let after = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("the output loads");
            assert!(
                after.substitute_program().is_none(),
                "{subtype}: a program is embedded"
            );
            for (letter, width) in [(b'H', 0.722), (b'e', 0.556), (b'l', 0.222), (b'o', 0.556)] {
                let advance = after.advance(pdf_font::Code::single_byte(letter));
                assert!(
                    (advance - width).abs() < 1e-6,
                    "{subtype}: {letter} {advance}"
                );
            }
        }
    }
}

/// The window's advance of every code is the converted font's: the file's widths in their range,
/// and outside it the advance of the glyph the window painted, which the converted font states
/// because its descriptor's `/MissingWidth` would otherwise be 0 (`doc/adr/3046`).
#[test]
fn a_font_stating_widths_but_no_descriptor_moves_no_code() {
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Arial", HELLO_WIDTHS);
    let (_, output) = converted(&source, Target::Two(Level::B));
    let drawn = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let before = drawn
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("font");
    let before = pdf_font::LoadedFont::load(&drawn, &before, "F1").expect("the source loads");
    assert!(
        before.advance(pdf_font::Code::single_byte(b'A')) > 0.0,
        "a code outside the range is not laid out at 0"
    );
    let (held, dict) = described_font(&output);
    let after = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("the output loads");
    for code in 0..=u8::MAX {
        let code = pdf_font::Code::single_byte(code);
        let (was, is) = (before.advance(code), after.advance(code));
        assert!(
            (was - is).abs() < 0.001,
            "code {}: {was} em before, {is} after",
            code.value()
        );
    }
}

#[test]
fn a_font_of_a_subtype_no_simple_font_has_stays_refused() {
    let source = a_font_stating_nothing("Type7", "/BaseFont /Times-Italic", "");
    let (report, output) = convert(&source, Target::Two(Level::B), every_font_loss());
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("the font requirement is refused");
    };
    assert!(
        because
            .sentence()
            .contains("none of Type1, MMType1 and TrueType"),
        "{}",
        because.sentence()
    );
}

#[test]
fn a_base_font_that_is_no_name_stays_refused() {
    let source = a_font_stating_nothing("TrueType", "/BaseFont (Arial)", "");
    let (report, output) = convert(&source, Target::Two(Level::B), every_font_loss());
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("the font requirement is refused");
    };
    assert!(
        because.sentence().contains("a BaseFont that is not a name"),
        "{}",
        because.sentence()
    );
}

#[test]
fn both_shipped_profiles_take_the_layout_the_window_drew() {
    // The widths written are the window's own layout, so no glyph moves (ADR 9849).
    for name in ["at-least-a-scan", "as-shown"] {
        let profile = pdf_archive_convert::profiles::named(name).expect("a shipped profile");
        let configuration =
            pdf_archive_convert::Configuration::read(profile.text, Target::Two(Level::B))
                .expect("the shipped profile reads");
        let authorised = configuration.authorisations(Target::Two(Level::B));
        assert!(authorised.grants(Loss::LayoutFromThisViewer), "{name}");
    }
}

#[test]
fn the_files_own_history_says_the_widths_are_this_viewers() {
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Arial", "");
    let (report, _) = converted(&source, Target::Two(Level::B));
    let recorded = conversion(&report).recorded.as_deref().expect("a history");
    assert!(recorded.contains("layout-from-this-viewer"), "{recorded}");
    assert!(
        recorded.contains("the widths written are the layout this viewer drew it with"),
        "{recorded}"
    );
}

#[test]
fn the_report_does_not_say_the_face_agrees_with_widths_the_file_never_stated() {
    let source = a_font_stating_nothing("TrueType", "/BaseFont /Arial", "");
    let (report, _) = converted(&source, Target::Two(Level::B));
    let text = conversion(&report).render();
    assert!(
        text.contains(
            "the file states no widths for it, so the widths this viewer laid it out by are written as its own"
        ),
        "{text}"
    );
    assert!(
        !text.contains("the face's own advances are the widths the file states"),
        "{text}"
    );
}

/// A page showing `Hello` in a simple font outside the fourteen that states a descriptor and no
/// `/Widths`, embedding no program: `issue5470.pdf`'s shape (`doc/questions/Q859`).
fn a_font_with_a_descriptor_and_no_widths(subtype: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /{subtype} /BaseFont /Arial /FirstChar 32 \
                 /LastChar 255 /Encoding /WinAnsiEncoding /FontDescriptor 7 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 /ItalicAngle 0 /StemV 80 \
             /FontBBox [-665 -325 2000 1006] /Ascent 905 /Descent -212 /CapHeight 716 >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_font_with_a_descriptor_and_no_widths_converts_under_the_loss_at_the_windows_advances() {
    // ISO 32000-2 Table 109 requires `/Widths` of `/Arial`, which is not one of §9.6.2.2's
    // fourteen; the window lays it out by Helvetica's published metrics, the font's name and flags
    // resembling it (`doc/questions/A859`, ADR 2898), and the output states exactly that layout:
    // every one of the 256 codes advances in the output as it did in the source.
    for subtype in ["TrueType", "Type1"] {
        let source = a_font_with_a_descriptor_and_no_widths(subtype);
        let drawn = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
        let dict = drawn
            .get(ObjectId::new(6, 0))
            .as_dict()
            .cloned()
            .expect("font");
        let before = pdf_font::LoadedFont::load(&drawn, &dict, "F1").expect("the source loads");
        assert!(before.supplied_widths().is_some(), "{subtype}");
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = converted(&source, target);
            let font = conversion(&report).substituted.first().expect("one font");
            assert!(
                font.losses.contains(Loss::LayoutFromThisViewer),
                "{subtype} {target}: {}",
                font.losses.words()
            );
            let (held, dict) = described_font(&output);
            let after = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("the output loads");
            for code in 0..=u8::MAX {
                let code = pdf_font::Code::single_byte(code);
                let (was, is) = (before.advance(code), after.advance(code));
                assert!(
                    (was - is).abs() < 0.001,
                    "{subtype} {target} code {}: {was} em before, {is} em after",
                    code.value()
                );
            }
        }
    }
}

#[test]
fn without_the_loss_a_font_with_a_descriptor_and_no_widths_is_not_written() {
    let source = a_font_with_a_descriptor_and_no_widths("TrueType");
    let mut partial = every_font_loss();
    partial.layout_from_this_viewer = false;
    let (report, output) = convert(&source, Target::Two(Level::B), partial);
    assert!(output.is_none(), "nothing is written");
    let Decision::Unauthorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!(
            "the font requirement waits on the loss: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        );
    };
    assert!(
        losses.contains(Loss::LayoutFromThisViewer),
        "{}",
        losses.words()
    );
}

/// A page showing `Hello` in an embedded Liberation Sans that states a descriptor and no `/Widths`.
fn an_embedded_program_with_no_widths() -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans \
             /Encoding /WinAnsiEncoding /FontDescriptor 7 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_embedded_program_with_no_widths_is_written_at_the_windows_advances_under_the_loss() {
    // ISO 32000-2 Table 109 requires `/Widths` of `/LiberationSans`; the window lays it out by the
    // embedded program's own advances first (`doc/questions/A859`, `doc/questions/A868`, ADR 2898,
    // ADR 2906), and the output states exactly that layout under `layout-from-this-viewer`: every
    // one of the 256 codes advances in the output as it did in the source, and the array written
    // agrees with the program, as ISO 19005-2 section 6.2.11.5 asks.
    let source = an_embedded_program_with_no_widths();
    let drawn = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let dict = drawn
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("font");
    let before = pdf_font::LoadedFont::load(&drawn, &dict, "F1").expect("the source loads");
    assert!(!before.is_substituted(), "the program is drawn");
    let supplied = before
        .supplied_widths()
        .expect("the missing /Widths is said");
    assert!(supplied.from_program > 0, "{supplied:?}");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = converted(&source, target);
        let Decision::Authorised { losses, .. } =
            decision(&report, "fonts/simple-font-states-its-widths")
        else {
            panic!(
                "{target}: {:?}",
                decision(&report, "fonts/simple-font-states-its-widths")
            );
        };
        assert!(
            losses.contains(Loss::LayoutFromThisViewer),
            "{target}: {}",
            losses.words()
        );
        let (held, dict) = described_font(&output);
        let after = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("the output loads");
        for code in 0..=u8::MAX {
            let code = pdf_font::Code::single_byte(code);
            let (was, is) = (before.advance(code), after.advance(code));
            assert!(
                (was - is).abs() < 0.001,
                "{target} code {}: {was} em before, {is} em after",
                code.value()
            );
        }
    }
}

/// `source` with its one `/Subtype /<subtype>` entry blanked to spaces of the same length, so that
/// every cross-reference offset still holds and the font states no kind at all.
fn without_its_subtype(mut source: Vec<u8>, subtype: &str) -> Vec<u8> {
    let stated = format!("/Subtype /{subtype} ");
    let at = source
        .windows(stated.len())
        .position(|window| window == stated.as_bytes())
        .expect("the fixture states the font's kind");
    let end = at.saturating_add(stated.len());
    source[at..end].fill(b' ');
    source
}

/// The kind the output's one font resource states.
fn subtype_written(output: &[u8]) -> Option<Vec<u8>> {
    let (held, font) = described_font(output);
    held.get_key(&font, "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

#[test]
fn a_font_stating_no_subtype_is_given_the_kind_its_embedded_program_is_filed_as() {
    // ISO 32000-2 §9.6.2.1's Table 109 makes `/Subtype` required, and §9.9's Table 124 files a
    // TrueType program under `/FontFile2` for a `TrueType` font: the program's filing decides the
    // kind, so that is the one written (ADR 3409).
    let source = without_its_subtype(an_embedded_program_with_no_widths(), "TrueType");
    let row = "fonts/font-dictionary-states-its-subtype";
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == row),
            "{target}: a font stating no kind fails the row before anything is converted"
        );
        let (report, output) = converted(&source, target);
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::FontSubtypeStated),
            "{target}"
        );
        assert_eq!(
            subtype_written(&output),
            Some(b"TrueType".to_vec()),
            "{target}"
        );
    }
}

#[test]
fn a_standard_font_stating_no_subtype_is_given_the_kind_of_the_face_embedded_for_it() {
    // `T02-04-01_005`'s shape: a font naming `Times-Italic` and stating nothing else. No table
    // describes it, so its layout is this viewer's (§9.6.2.2's fourteen are Type 1 fonts, and this
    // states no kind), and the kind is the one the face embedded for it goes under (ADR 3409).
    let source = without_its_subtype(
        a_font_stating_nothing("Type1", "/BaseFont /Times-Italic", ""),
        "Type1",
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = converted(&source, target);
        let written = subtype_written(&output).expect("a kind is written");
        assert!(
            written == b"Type1" || written == b"TrueType",
            "{target}: {}",
            String::from_utf8_lossy(&written)
        );
        let font = conversion(&report).substituted.first().expect("one font");
        assert!(
            font.losses.contains(Loss::LayoutFromThisViewer),
            "{target}: the layout of a font no table describes is this viewer's"
        );
    }
}

/// A page showing `Hello` in text rendering mode 3 only, in a font stating no kind, no
/// descriptor and the `/BaseFont` given.
fn an_invisible_font_stating_no_subtype(base_font: &str) -> Vec<u8> {
    without_its_subtype(
        Conforming {
            resources: "/Font << /F1 6 0 R >>".to_owned(),
            contents: Some((
                String::new(),
                b"BT 3 Tr /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
            )),
            objects: vec![format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base_font} >>"
            )],
            ..Conforming::part_two()
        }
        .build(),
        "Type1",
    )
}

#[test]
fn a_font_stating_no_subtype_that_nothing_decides_a_kind_for_stays_refused() {
    // Shown only in text rendering mode 3, so no face is embedded for it; it embeds no program
    // whose filing would decide its kind, and names no standard font: refused by name.
    let source = an_invisible_font_stating_no_subtype("Tahoma");
    let (report, output) = convert(&source, Target::Two(Level::B), every_font_loss());
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-dictionary-states-its-subtype")
    else {
        panic!(
            "the kind is refused: {:?}",
            decision(&report, "fonts/font-dictionary-states-its-subtype")
        );
    };
    assert!(
        because.sentence().contains("no face was embedded for it"),
        "{}",
        because.sentence()
    );
}

#[test]
fn an_invisible_standard_font_stating_no_subtype_is_given_type1() {
    // The same, naming one of §9.6.2.2's fourteen, which are Type 1 fonts: it draws nothing, and
    // its metrics are the ones the window laid it out by, so `Type1` moves no glyph (ADR 3409).
    let source = an_invisible_font_stating_no_subtype("Times-Italic");
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (_, output) = converted(&source, target);
        assert_eq!(
            subtype_written(&output),
            Some(b"Type1".to_vec()),
            "{target}"
        );
    }
}
