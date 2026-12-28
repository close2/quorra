//! The machine's face the viewer drew a font from is embedded under every profile where the face's
//! own licence permits (`doc/adr/2773`, ADR 10018).
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 require the program of every
//! rendered font in the file. Where the file names a face this machine has installed, the viewer
//! draws that face, so the program that keeps the page as it was shown is that face's, and the
//! shipped face embedded in its place is the loss `machine-face`.
//!
//! **Which faces a machine has is a fact of the machine**, so each test asks the viewer first,
//! through `pdf_font::LoadedFont` and not through the conversion under test, whether it draws the
//! fixture's font from a face of this machine's, and says so where it does not: what `as-shown`
//! converts is what this machine showed.

use super::*;

/// A page showing `A` in a simple font of `subtype` named `base_font`, stating a descriptor
/// without a program, `/WinAnsiEncoding` and the width `667` (Annex D's `A` of Helvetica).
fn a_font_named(subtype: &str, base_font: &str) -> Vec<u8> {
    a_font_named_at(subtype, base_font, "667")
}

/// [`a_font_named`] with `A` stated at `width`.
fn a_font_named_at(subtype: &str, base_font: &str, width: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /{subtype} /BaseFont /{base_font} /FirstChar 65 \
                 /LastChar 65 /Widths [{width}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /{base_font} /Flags 32 \
                 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                 /CapHeight 716 /StemV 80 >>"
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The fixtures: a dictionary of each kind named for a face Table 124 admits under it as it stands
/// or once the dictionary is restated, one `glyf` face and one carrying a `CFF ` table.
const NAMED: [(&str, &str); 4] = [
    ("TrueType", "DejaVuSans"),
    ("Type1", "DejaVuSans"),
    ("TrueType", "NimbusSans-Regular"),
    ("Type1", "NimbusSans-Regular"),
];

/// The outline the viewer draws code 65 of the font `F1` (object 6) of `bytes` with, wound one way
/// (the viewer winds a substitute's glyphs counter-clockwise and leaves an embedded program's as
/// drawn, ADR 0396, and §8.5.3.3's two rules paint a lone glyph alike either way), and whether the
/// font is a substitute.
fn drawn_a(bytes: &[u8]) -> (Option<Vec<pdf_render::PathCommand>>, bool) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = document.get(ObjectId::new(6, 0));
    let font = font.as_dict().expect("object 6 is the font");
    let loaded = pdf_font::LoadedFont::load(&document, font, "F1").expect("the font loads");
    let wound = loaded.outline(pdf_font::Code::single_byte(65)).map(|path| {
        if path.signed_area() < 0.0 {
            path.reversed().commands().to_vec()
        } else {
            path.commands().to_vec()
        }
    });
    (wound, loaded.is_substituted())
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "needs a machine face for one of NAMED, which CI installs on Linux only \
              (fonts-dejavu-core)"
)]
fn the_machines_face_the_viewer_drew_is_embedded_where_the_profile_withholds_its_loss() {
    let mut converted = 0;
    for (subtype, base_font) in NAMED {
        let source = a_font_named(subtype, base_font);
        if !drawn_from_a_machine_face(&source) {
            eprintln!("{subtype} {base_font}: this machine has no such face, so nothing to embed");
            continue;
        }
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            // Every loss withheld, as `as-shown` withholds `machine-face`.
            let (report, output) = convert(&source, target, Authorisations::default());
            let output = written(&report, output);
            assert!(
                conversion(&report).settled.is_empty(),
                "{subtype} {base_font} {target}: the first pass embeds it"
            );
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{subtype} {base_font} {target}: what was written is held to the target again"
            );
            let font = conversion(&report).substituted.first().expect("one font");
            assert_eq!(
                (font.authority, font.losses),
                (
                    pdf_archive_convert::FaceAuthority::Machine,
                    Losses::default()
                ),
                "{subtype} {base_font} {target}: the machine's face, and nothing lost"
            );
            assert!(
                font.face.contains("a face of the converting machine's"),
                "{}",
                font.face
            );
            // ISO 32000-2 §9.6.5: the embedded program now answers the code, and it draws the
            // outline the window drew.
            let (before, substituted_before) = drawn_a(&source);
            let (after, substituted_after) = drawn_a(&output);
            assert!(substituted_before && !substituted_after);
            assert!(before.is_some(), "the window drew a glyph for A");
            assert_eq!(
                before, after,
                "{subtype} {base_font} {target}: the output draws what the window drew"
            );
            converted += 1;
        }
    }
    assert!(
        converted > 0,
        "this machine draws none of NAMED from a face of its own, so nothing was judged: install \
         fonts-dejavu-core"
    );
    eprintln!("{converted} conversions embedded a face of this machine's");
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "needs a machine face for one of NAMED, which CI installs on Linux only \
              (fonts-dejavu-core)"
)]
fn where_the_profile_authorises_the_loss_the_machines_face_still_goes_in() {
    let mut judged = 0;
    for (subtype, base_font) in NAMED {
        let source = a_font_named(subtype, base_font);
        if !drawn_from_a_machine_face(&source) {
            eprintln!("{subtype} {base_font}: this machine has no such face");
            continue;
        }
        let (report, output) =
            convert(&source, Target::Two(Level::B), the_face_losses_authorised());
        written(&report, output);
        let font = conversion(&report).substituted.first().expect("one font");
        assert_eq!(
            font.authority,
            pdf_archive_convert::FaceAuthority::Machine,
            "{subtype} {base_font}: the window's face first under every profile (ADR 10018)"
        );
        assert_eq!(font.losses, Losses::default(), "{subtype} {base_font}");
        judged += 1;
    }
    assert!(
        judged > 0,
        "this machine draws none of NAMED from a face of its own, so nothing was judged: install \
         fonts-dejavu-core"
    );
}

/// ADR 2789, R09: a font the viewer draws from a machine's CFF face fitted to narrower widths —
/// `A` stated at 600 where `NimbusSans-Regular`'s is 667, so ADR 0358's scale is 600/667 — goes
/// in with the fitting written into the face's charstrings where the profile withholds
/// `substitute-stretch` and `machine-face` (`as-shown`), and loses nothing. ISO 19005-2 section 6.2.11.4.1 and ISO
/// 19005-4 section 6.2.10.4.1 are met by the embedding; section 6.2.11.5 by the advance, which the
/// scale does not touch, so the file's width stands. The expected outline is the window's: each
/// x times the scale, within one unit of the face's 1000-unit em (a point's rounding to the
/// integer a charstring states, ADR 2769's unit), each y the same. A profile that
/// accepts the loss gets the same face with the same fitting (ADR 10018). The plant: the face's own
/// `A`, at its own width, is wider than the window's by more than the unit.
#[test]
#[ignore = "needs NimbusSans-Regular (fonts-urw-base35), a CFF face CI does not install; run with \
            --run-ignored where it is installed"]
fn a_machines_cff_face_fitted_horizontally_is_embedded_with_its_fitting() {
    let within = 1.0 / 1000.0 + f32::EPSILON;
    for subtype in ["TrueType", "Type1"] {
        let source = a_font_named_at(subtype, "NimbusSans-Regular", "600");
        assert!(
            drawn_from_a_machine_face(&source),
            "{subtype}: this machine has no NimbusSans-Regular, so nothing to embed"
        );
        let stretch = drawn_fitted(&source);
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = convert(&source, target, Authorisations::default());
            let output = written(&report, output);
            let conversion = conversion(&report);
            assert!(
                conversion.settled.is_empty(),
                "{subtype} {target}: a first-pass construction"
            );
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{subtype} {target}"
            );
            let font = conversion.substituted.first().cloned().expect("one font");
            assert_eq!(
                (font.authority, font.losses, font.fitting),
                (
                    pdf_archive_convert::FaceAuthority::Machine,
                    Losses::default(),
                    Some(Fitting::Written(stretch))
                ),
                "{subtype} {target}: the machine's face, its fitting written, nothing lost"
            );
            assert_eq!(stated_widths(&output), vec![600.0], "{subtype} {target}");
            let (before, after) = (a_outline(&source), a_outline(&output));
            assert!(
                drawn_alike(&before, &after, within),
                "{subtype} {target}: the output does not draw the window's A"
            );
        }
        let accepting = Authorisations {
            substitute_stretch: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, Target::Two(Level::B), accepting);
        let output = written(&report, output);
        let font = conversion(&report)
            .substituted
            .first()
            .cloned()
            .expect("one font");
        assert_eq!(font.losses, Losses::default(), "{subtype}");
        let drawn = a_outline(&output);
        assert!(drawn_alike(&a_outline(&source), &drawn, within));
        let unfitted = a_outline(&a_font_named_at(subtype, "NimbusSans-Regular", "667"));
        assert!(!drawn_alike(&unfitted, &drawn, within));
    }
}

/// The outline the viewer draws `A` of the font `F1` (object 6) with, wound one way.
fn a_outline(bytes: &[u8]) -> pdf_render::Path {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let dict = document
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("object 6 is the font");
    let path = pdf_font::LoadedFont::load(&document, &dict, "F1")
        .expect("the font loads")
        .outline(pdf_font::Code::single_byte(b'A'))
        .expect("A draws");
    let path = pdf_render::Path::clone(&path);
    if path.signed_area() < 0.0 {
        path.reversed()
    } else {
        path
    }
}

/// ADR 3266, R08: a font the viewer draws from a machine's face, showing a code
/// `/WinAnsiEncoding` names nothing for — a line feed, as `219789`'s fonts show on every page —
/// converts where the profile authorises the shipped face. ISO 32000-2 §9.6.5 sends the code to
/// `.notdef`, which draws nothing from either face, and ISO 19005-2 section 6.2.11.8 and ISO 19005-4
/// section 6.2.10.9 forbid showing `.notdef`, so the code is given a glyph of its own that draws
/// nothing (`super::empty`, A48); the proof holds that glyph to the window's nothing rather than to
/// a glyph of the shipped face's, which the code has none of.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "needs a machine face for one of NAMED, which CI installs on Linux only \
              (fonts-dejavu-core)"
)]
fn a_code_on_notdef_drawn_from_a_machines_face_is_given_an_empty_glyph() {
    let line_feed = pdf_font::Code::single_byte(b'\n');
    let mut converted = 0;
    // `219789`'s own font, which the shipped CFF serif stands for: the route whose proof this is.
    let times = ("TrueType", "TimesNewRomanPS-BoldMT");
    for (subtype, base_font) in NAMED.into_iter().chain([times]) {
        let source = Conforming {
            resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                        [0.9505 1.0 1.089] >>] >>"
                .to_owned(),
            contents: Some((
                String::new(),
                b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A\\nA) Tj ET".to_vec(),
            )),
            objects: vec![
                format!(
                    "<< /Type /Font /Subtype /{subtype} /BaseFont /{base_font} /FirstChar 10 \
                     /LastChar 65 /Widths [250 {} 667] /FontDescriptor 7 0 R \
                     /Encoding /WinAnsiEncoding >>",
                    ["0"; 54].join(" ")
                ),
                format!(
                    "<< /Type /FontDescriptor /FontName /{base_font} /Flags 32 \
                     /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                     /CapHeight 716 /StemV 80 >>"
                ),
            ],
            ..Conforming::part_two()
        }
        .build();
        if !drawn_from_a_machine_face(&source) {
            eprintln!("{subtype} {base_font}: this machine has no such face");
            continue;
        }
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = convert(&source, target, the_face_losses_authorised());
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{subtype} {base_font} {target}: what was written is held to the target again"
            );
            let document = Document::open(output).expect("it opens");
            let dict = document
                .get(ObjectId::new(6, 0))
                .as_dict()
                .cloned()
                .expect("object 6 is the font");
            let font = pdf_font::LoadedFont::load(&document, &dict, "F1").expect("it loads");
            assert!(
                !font.is_substituted(),
                "{subtype} {base_font}: its own program"
            );
            assert!(
                font.glyph_index(line_feed)
                    .is_some_and(|glyph| glyph != pdf_font::NOTDEF_GLYPH),
                "{subtype} {base_font} {target}: the line feed reaches a glyph of its own"
            );
            assert!(
                font.outline(line_feed)
                    .is_none_or(|outline| outline.commands().is_empty()),
                "{subtype} {base_font} {target}: and it draws nothing"
            );
            assert!(
                (font.advance(line_feed) - 0.25).abs() < 1e-6,
                "{subtype} {base_font} {target}: at the width the dictionary states"
            );
            converted += 1;
        }
    }
    assert!(
        converted > 0,
        "this machine draws none of the fixtures from a face of its own, so nothing was judged: \
         install fonts-dejavu-core"
    );
    eprintln!("{converted} conversions gave the line feed an empty glyph");
}

/// A font the file neither embeds nor gives an `/Encoding` is drawn by names this reader chooses, and
/// the face embedded for it is selected by those names. ISO 32000-2 §9.10.2 reads text by them too, and
/// nobody stated the character, so the archive says that it is unknown; the letter stays drawn. An
/// encoding the file states needs no such map.
#[test]
fn a_name_this_reader_chose_is_not_written_as_the_files_word_for_a_character() {
    no_character_is_said_that_the_file_does_not_state();
}

/// The same of the face this program ships, which goes in under the symbolic `TrueType` dictionary as it
/// is: §9.6.5.4 gives that font no encoding, and its program's `cmap` is what would say the character.
#[test]
fn a_character_a_shipped_face_was_chosen_by_is_not_the_files_word_for_it() {
    if judged_without_machine_faces(
        a_character_a_shipped_face_was_chosen_by_is_not_the_files_word_for_it,
    ) {
        return;
    }
    no_character_is_said_that_the_file_does_not_state();
}

fn no_character_is_said_that_the_file_does_not_state() {
    let given = a_font_named("TrueType", "AuditMystery");
    // Each as long as what it replaces, so that the cross-reference table stays exact.
    let mut nothing = given.clone();
    for (stated, instead) in [
        (&b"/Encoding /WinAnsiEncoding"[..], &[b' '; 26][..]),
        (b"/Flags 32", b"/Flags 4 "),
    ] {
        let at = nothing
            .windows(stated.len())
            .position(|window| window == stated)
            .expect("the fixture states it");
        nothing.splice(at..at.saturating_add(stated.len()), instead.iter().copied());
    }
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for (source, states) in [(&given, true), (&nothing, false)] {
            let plan = annotation_flags::shipped("at-least-a-scan", target);
            let (report, output) = convert_with_plan(source, &plan);
            let output = written(&report, output);
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            let held = Document::open_with_limits(output.clone(), Limits::DEFAULT);
            let held = held.expect("it opens");
            let font = held.get(ObjectId::new(6, 0));
            let font = font.as_dict().expect("object 6 is the font");
            let said = pdf_font::to_unicode(&held, font).char_for(0x41);
            assert_eq!(said, (!states).then_some('\u{FFFD}'), "{target}");
            let maps = &conversion(&report).restated_font_maps;
            assert_eq!(maps.is_empty(), states, "{maps:?}");
            assert_eq!(drawn_a(source).0, drawn_a(&output).0, "{target}");
        }
    }
}
