//! Optional content, checked one rule of ISO 32000-2 §8.11 at a time.
//!
//! The corpus has five first pages that draw a hidden layer, and between them they exercise
//! perhaps three of this clause's rules — which is trap 8 in `doc/HANDOVER.md`: a corpus
//! finds what documents contain, not what the specification says. Each fixture here carries
//! exactly one construction, so a rule that stops working fails one test by name rather than
//! moving a pixel count on a page that has four other things wrong with it.
//!
//! Two of them exist because getting the rule backwards is *plausible*.
//! [`a_membership_dictionary_can_show_content_when_its_group_is_off`] is the one that
//! matters most: a reader that implements "hide what `/OFF` lists" passes every simple case
//! and inverts this one, and a document uses `/AllOff` precisely when it wants content that
//! appears while a layer is hidden. And
//! [`a_single_group_reference_is_read_without_losing_which_object_it_is`] pins a defect this
//! module shipped for an afternoon: `/OCGs` may be one reference rather than an array, and
//! resolving it to see what it is throws away the identity the group is recognised by.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture or an out-of-range pixel should fail loudly, \
              and the fixtures are 100x100 pages where no index can overflow"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above the 100×100 pages these tests build.
const GENEROUS: u64 = 1 << 30;

/// The page's content stream in every fixture that does not supply its own.
///
/// A black square from (20, 20) to (80, 80), inside a marked-content section governed by the
/// `/oc` entry of the page's `/Properties`. Nothing else marks the page, so a pixel at the
/// centre is painted exactly when the section is visible.
const MARKED_SQUARE: &str = "/OC /oc BDC 20 20 60 60 re f EMC";

/// Assembles a one-page PDF around an optional content configuration.
///
/// Object numbering is fixed so that a fixture can refer to its own objects: 1 catalog,
/// 2 pages, 3 page, 4 contents, and 5 onwards whatever `extra` defines.
fn pdf(properties: &str, resources: &str, content: &str, page_extra: &str, extra: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {properties} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << {resources} >> /Contents 4 0 R {page_extra} >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n{extra}",
        content.len().saturating_add(1)
    );

    assemble(&body)
}

/// The same page with Table 31's *array* form of `/Contents`, in two parts.
///
/// Object numbering keeps `pdf`'s so that [`GROUP`] and the configurations above are reusable:
/// 1 catalog, 2 pages, 3 page, 4 the first part, 5 onwards whatever `extra` defines, and the
/// second part last — its number is one past `extra`'s, which every caller here knows because
/// `extra` is [`GROUP`] alone.
fn pdf_of_two_parts(properties: &str, resources: &str, parts: [&str; 2], extra: &str) -> Vec<u8> {
    let second = 6;
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {properties} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << {resources} >> /Contents [4 0 R {second} 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n{extra}\
         {second} 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
        parts[0].len().saturating_add(1),
        parts[0],
        parts[1].len().saturating_add(1),
        parts[1],
    );

    assemble(&body)
}

/// Wraps a body of objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Renders a fixture at one pixel per unit onto a transparent background.
fn render(bytes: Vec<u8>) -> pdf_render::Raster {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported")
}

/// The RGBA at a point given in PDF coordinates, whose y runs the other way from a raster's.
fn pixel(raster: &pdf_render::Raster, x: u32, y: u32) -> [u8; 4] {
    let row = raster.height.saturating_sub(1).saturating_sub(y);
    let at = ((row.saturating_mul(raster.width)).saturating_add(x) as usize).saturating_mul(4);
    [
        raster.data[at],
        raster.data[at + 1],
        raster.data[at + 2],
        raster.data[at + 3],
    ]
}

/// Whether the middle of the fixture square was marked at all.
fn drew(raster: &pdf_render::Raster) -> bool {
    pixel(raster, 50, 50)[3] > 0
}

/// One optional content group, listed in the properties dictionary and turned off.
///
/// §8.11.4.5: the base state — `ON` by default (Table 99) — reaches every group, and then
/// the `/OFF` array adjusts the ones it names.
const ONE_GROUP_OFF: &str = "/OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] >> >>";

/// The same group, left on, so that a test can show its fixture draws when nothing hides it.
const ONE_GROUP_ON: &str = "/OCProperties << /OCGs [5 0 R] /D << >> >>";

/// The group object itself. Table 96: `/Type` and `/Name` are the required entries.
const GROUP: &str = "5 0 obj\n<< /Type /OCG /Name (Layer) >>\nendobj\n";

/// A group the default configuration turns off hides the content marked with it.
///
/// The base case, and the one that decides whether §6.3.2.2's third obligation on a
/// rendering processor is met at all.
#[test]
fn a_marked_section_belonging_to_a_group_that_is_off_is_not_drawn() {
    let visible = render(pdf(
        ONE_GROUP_ON,
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(drew(&visible), "the group is on, so the square is drawn");

    let hidden = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(!drew(&hidden), "the group is off, so nothing is drawn");
}

/// A section may open in one part of `/Contents` and close in the next.
///
/// ISO 32000-2 §14.6.1 states the one requirement that clause puts on a *reader* — every other
/// `shall` in it is addressed to whoever writes the file:
///
/// > The Contents entry of a page object (see 7.7.3.3, "Page objects"), whether a single stream
/// > or an array of streams, is considered a single stream with respect to marked-content
/// > sequences.
///
/// The fixture is built so that a reader treating each part as a stream of its own fails it
/// rather than merely reporting differently: the `BDC` is the whole of part one, so a
/// per-part reader would discard the open section at the end of it and paint the square that
/// part two draws before the `EMC`. The rectangle *after* the `EMC` is the control — it says
/// the section ended where the second part closed it, rather than running to the end of the
/// page.
#[test]
fn a_marked_content_section_may_span_two_parts_of_the_contents_array() {
    let parts = ["/OC /oc BDC", "20 20 60 60 re f EMC 0 0 10 10 re f"];

    let visible = render(pdf_of_two_parts(
        ONE_GROUP_ON,
        "/Properties << /oc 5 0 R >>",
        parts,
        GROUP,
    ));
    assert!(drew(&visible), "the group is on, so the square is drawn");
    assert!(
        pixel(&visible, 5, 5)[3] > 0,
        "and so is the rectangle after the EMC"
    );

    let hidden = render(pdf_of_two_parts(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >>",
        parts,
        GROUP,
    ));
    assert!(
        !drew(&hidden),
        "the section opened in the first part governs the square in the second"
    );
    assert!(
        pixel(&hidden, 5, 5)[3] > 0,
        "and the EMC in the second part ends it, so what follows is drawn"
    );
}

/// Hiding stops the marking and nothing else.
///
/// §8.11.3.1: when optional content is hidden, "graphics state operations, such as setting
/// the colour, transformation matrix, and clipping, shall still be applied … graphics state
/// parameters that persist past the end of a marked-content section shall be the same
/// whether the optional content is visible or not."
///
/// The fixture sets blue inside the hidden section and fills a square *after* `EMC` without
/// setting a colour again. A reader that skips the section's operators paints it black.
#[test]
fn a_hidden_section_still_changes_the_graphics_state_it_leaves_behind() {
    let raster = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >>",
        "/OC /oc BDC 0 0 1 rg 0 0 10 10 re f EMC 20 20 60 60 re f",
        "",
        GROUP,
    ));
    assert!(!drew(&render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >>",
        "/OC /oc BDC 0 0 1 rg 0 0 10 10 re f EMC",
        "",
        GROUP,
    ))));
    assert_eq!(
        pixel(&raster, 50, 50),
        [0, 0, 255, 255],
        "the colour set inside the hidden section must outlive it"
    );
}

/// A soft mask a hidden section establishes has the values it has when the section is seen.
///
/// §8.11.3.1 keeps a hidden section's graphics state operations and says what persists past its
/// end "shall be the same whether the optional content is visible or not"; §11.6.5.1 takes the
/// mask's values from a transparency group, whose painting is therefore part of the state and no
/// mark of the section. The square after `EMC` is in no layer, and a mask built with nothing in it
/// would hide it whole, by its luminosity or by its alpha.
#[test]
fn a_soft_mask_set_inside_a_hidden_section_is_built_whole() {
    for subtype in ["Luminosity", "Alpha"] {
        let masked = |configuration: &str| {
            render(pdf(
                configuration,
                "/Properties << /oc 5 0 R >> /ExtGState << /GS1 6 0 R >>",
                "/OC /oc BDC /GS1 gs EMC 1 0 0 rg 20 20 60 60 re f",
                "",
                &format!("{GROUP}{}", mask_objects(subtype, "1 g 0 0 200 200 re f")),
            ))
        };
        let hidden = masked(ONE_GROUP_OFF);
        assert_eq!(
            pixel(&hidden, 50, 50),
            [255, 0, 0, 255],
            "{subtype}: the group's paint reaches the mask"
        );
        assert!(
            hidden.data == masked(ONE_GROUP_ON).data,
            "{subtype}: the page is the same whether the section is seen or not"
        );
    }
}

/// …and a hidden section of the mask's own group still hides what it holds: the count starts at
/// zero inside the group, and is not switched off there.
#[test]
fn a_hidden_section_inside_a_soft_masks_group_hides_its_own_content() {
    let raster = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >> /ExtGState << /GS1 6 0 R >>",
        "/OC /oc BDC /GS1 gs EMC 1 0 0 rg 20 20 60 60 re f",
        "",
        &format!(
            "{GROUP}{}",
            mask_objects("Alpha", "/OC /oc BDC 1 g 0 0 200 200 re f EMC")
        ),
    ));
    assert!(
        !drew(&raster),
        "the group paints nothing, so its alpha is 0"
    );
}

/// Objects 6 and 7: an `/ExtGState` whose `/SMask` is `subtype`, and the mask's group, which runs
/// `content` with the layer of [`GROUP`] to name.
fn mask_objects(subtype: &str, content: &str) -> String {
    format!(
        "6 0 obj\n<< /Type /ExtGState /SMask << /Type /Mask /S /{subtype} /G 7 0 R >> >>\nendobj\n\
         7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Resources << /Properties << /oc 5 0 R >> >> \
         /Group << /Type /Group /S /Transparency /CS /DeviceGray >> /Length {} >>\n\
         stream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    )
}

/// A membership dictionary can make content visible *because* a group is off.
///
/// §8.11.2.2 Table 97: `/P /AllOff` means "visible only if all of the entries in OCGs are
/// OFF". This is the case a reader that implements "skip what `/OFF` lists" gets exactly
/// backwards, and it is why membership dictionaries exist — the clause names it first among
/// the cases they are useful for.
#[test]
fn a_membership_dictionary_can_show_content_when_its_group_is_off() {
    let raster = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 6 0 R >>",
        MARKED_SQUARE,
        "",
        &format!("{GROUP}6 0 obj\n<< /Type /OCMD /OCGs [5 0 R] /P /AllOff >>\nendobj\n"),
    ));
    assert!(drew(&raster), "/AllOff shows content whose group is off");

    let inverted = render(pdf(
        ONE_GROUP_ON,
        "/Properties << /oc 6 0 R >>",
        MARKED_SQUARE,
        "",
        &format!("{GROUP}6 0 obj\n<< /Type /OCMD /OCGs [5 0 R] /P /AllOff >>\nendobj\n"),
    ));
    assert!(!drew(&inverted), "and hides it when the group is on");
}

/// `/OCGs` may be a single group rather than an array, and the reference is the identity.
///
/// §8.11.2.2 Table 97 types the entry as "dictionary or array of dictionaries". Resolving it
/// to find out which it is loses the reference, and a group with no reference matches nothing
/// in `/OCProperties /OCGs` — so every layer of `issue12007_reduced.pdf`, all of which are
/// written `<< /Type /OCMD /OCGs 38 0 R >>`, drew anyway. Found by the reference oracle after
/// this module was already in the tree and passing its other tests.
#[test]
fn a_single_group_reference_is_read_without_losing_which_object_it_is() {
    let raster = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 6 0 R >>",
        MARKED_SQUARE,
        "",
        &format!("{GROUP}6 0 obj\n<< /Type /OCMD /OCGs 5 0 R >>\nendobj\n"),
    ));
    assert!(!drew(&raster), "a lone /OCGs reference names a real group");
}

/// A visibility expression is used in preference to `/OCGs` and `/P`, and it nests.
///
/// §8.11.2.2: "If the VE key is present it shall be used in preference to the OCGs and P
/// keys", and "In evaluating a visibility expression, the ON state of an optional content
/// group shall be equated to the boolean value true; OFF shall be equated to false."
///
/// The fixture's `/OCGs` and `/P` say the opposite of its `/VE`, so a reader that evaluates
/// the wrong one fails rather than agreeing by accident. `visibility_expressions.pdf` is the
/// corpus's version of this, and it is worth knowing that `mupdf` and `ghostscript` both
/// draw all five of its lines: neither implements `/VE`, and this is one of the few pages
/// where the reference consensus is wrong and the clause is unambiguous.
#[test]
fn a_visibility_expression_outranks_the_policy_beside_it() {
    let extra = format!(
        "{GROUP}6 0 obj\n<< /Type /OCMD /OCGs [5 0 R] /P /AllOff /VE [/Not [/Or 5 0 R 5 0 R]] >>\nendobj\n"
    );
    // The group is *on*, so `/VE` — not(on or on) — hides, while `/P /AllOff` would show.
    let raster = render(pdf(
        ONE_GROUP_ON,
        "/Properties << /oc 6 0 R >>",
        MARKED_SQUARE,
        "",
        &extra,
    ));
    assert!(!drew(&raster), "/VE decides, and it says hidden");
}

/// A form `XObject` may be made optional in its entirety by an `/OC` entry.
///
/// §8.11.3.3, and the entry point `issue12007_reduced.pdf` uses. A reader that implements
/// only the marked-content form of §8.11.3.2 draws that document's hidden screenshot in full
/// while passing every test above.
#[test]
fn a_form_xobject_carrying_oc_is_skipped_when_its_group_is_off() {
    let form = "6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /OC 5 0 R \
                /Length 20 >>\nstream\n20 20 60 60 re f\nendstream\nendobj\n";
    let hidden = render(pdf(
        ONE_GROUP_OFF,
        "/XObject << /Fx 6 0 R >>",
        "/Fx Do",
        "",
        &format!("{GROUP}{form}"),
    ));
    assert!(!drew(&hidden), "the form's own /OC hides it");

    let visible = render(pdf(
        ONE_GROUP_ON,
        "/XObject << /Fx 6 0 R >>",
        "/Fx Do",
        "",
        &format!("{GROUP}{form}"),
    ));
    assert!(visible.data.iter().any(|byte| *byte > 0), "and shows it");
}

/// An annotation carrying `/OC` is not drawn when its group is off.
///
/// §8.11.3.3: an annotation with an `/OC` entry "shall be visible for screen or print only if
/// the flags have the appropriate settings and the group or membership dictionary indicates
/// it shall be visible". The flags are §12.5.3's business; this is the other half.
#[test]
fn an_annotation_carrying_oc_is_not_drawn_when_its_group_is_off() {
    let annotation = "6 0 obj\n<< /Type /Annot /Subtype /Square /Rect [20 20 80 80] /F 4 \
                      /OC 5 0 R /AP << /N 7 0 R >> >>\nendobj\n";
    let appearance = "7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 60 60] \
                      /Length 18 >>\nstream\n0 0 60 60 re f\nendstream\nendobj\n";
    let hidden = render(pdf(
        ONE_GROUP_OFF,
        "",
        "",
        "/Annots [6 0 R]",
        &format!("{GROUP}{annotation}{appearance}"),
    ));
    assert!(!drew(&hidden), "the annotation's /OC hides it");

    let visible = render(pdf(
        ONE_GROUP_ON,
        "",
        "",
        "/Annots [6 0 R]",
        &format!("{GROUP}{annotation}{appearance}"),
    ));
    assert!(drew(&visible), "and shows it when the group is on");
}

/// A group the properties dictionary never listed governs nothing.
///
/// §8.11.3.2: content is optional content "only if the tag is OC and the dictionary operand
/// is a valid optional content group that is included in the OCGs array of the optional
/// content properties dictionary … or a valid optional content membership dictionary". The
/// fixture's group is written exactly like a real one and turned off by an `/OFF` array that
/// names it — but `/OCGs` does not, so it is not one of the document's groups.
#[test]
fn a_group_missing_from_the_properties_dictionary_hides_nothing() {
    let raster = render(pdf(
        "/OCProperties << /OCGs [] /D << /OFF [5 0 R] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(drew(&raster), "an undeclared group is not a group");
}

/// Without `/OCProperties`, optional content structures are ignored entirely.
///
/// §8.11.4.2: the dictionary "shall be present if the PDF file contains any optional content;
/// if it is missing, a PDF processor shall ignore any optional content structures in the
/// document". So a `/OC` marked section in such a file is drawn, and there is nothing to
/// decide.
#[test]
fn a_document_with_no_properties_dictionary_draws_everything() {
    let raster = render(pdf(
        "",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(drew(&raster), "no /OCProperties means no optional content");
}

/// A group outside the configuration's intent has no effect on visibility.
///
/// §8.11.2.3: "If one or more of a group's intents is contained in the current
/// configuration's set of intents, the group shall be used in determining visibility. If
/// there is no match, the group shall have no effect on visibility." The configuration here
/// takes the default — `View` — and the group declares `Design`, which is what a drawing
/// application writes for a layer that organises artwork rather than presentation.
///
/// So the square is drawn *even though its group is off*, which is the rule's whole point and
/// is indistinguishable from a bug unless the reason is written down.
#[test]
fn a_group_whose_intent_the_configuration_ignores_does_not_hide_anything() {
    let raster = render(pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Intent /Design >>\nendobj\n",
    ));
    assert!(
        drew(&raster),
        "a Design-only group is not consulted by a View configuration"
    );

    // And the same group *is* consulted when the configuration asks for every intent.
    let all = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] /Intent /All >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Intent /Design >>\nendobj\n",
    ));
    assert!(
        !all.data.iter().any(|byte| *byte > 0),
        "/Intent /All covers every group"
    );
}

/// `/BaseState /OFF` hides every group, and `/ON` names the exceptions.
///
/// §8.11.4.5 a) and b), and Table 99's note that with a base state of `OFF` the `/OFF` array
/// is redundant. A reader that only ever consults `/OFF` shows a document written this way
/// in full.
#[test]
fn a_base_state_of_off_hides_the_groups_the_on_array_does_not_name() {
    let hidden = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /BaseState /OFF >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(!drew(&hidden), "/BaseState /OFF reaches every group");

    let restored = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /BaseState /OFF /ON [5 0 R] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        GROUP,
    ));
    assert!(drew(&restored), "and /ON names the exceptions");
}

/// A visibility expression nested past the interpreter's bound is reported, and drawn.
///
/// `/VE` is a tree the document supplies, so it is untrusted input with a natural recursion
/// in it, and the bound is the answer to that. Two things are being pinned here, and the
/// second is the one that matters:
///
/// - **The bound holds.** A 40-deep chain of `/Not` does not recurse to the bottom.
/// - **Reaching it is loud.** `Unsupported::OptionalContent` is reported, so the page stops
///   claiming to be complete and leaves the oracle's gate rather than being compared while
///   wrong. Silent caps are defects, not safety — the interpreter's operand cap taught this
///   project that once already, by truncating a `TJ` array mid-sentence with
///   `unsupported: []`.
///
/// The content is *drawn* rather than hidden, which is the deliberate choice between the two
/// ways to be wrong: something visible that should be hidden is on the page where a reader
/// can see it, where something hidden that should be visible is gone without a trace.
#[test]
fn a_visibility_expression_past_the_bound_is_reported_rather_than_recursed() {
    let mut expression = String::from("5 0 R");
    for _ in 0..40 {
        expression = format!("[/Not {expression}]");
    }
    let bytes = pdf(
        ONE_GROUP_OFF,
        "/Properties << /oc 6 0 R >>",
        MARKED_SQUARE,
        "",
        &format!("{GROUP}6 0 obj\n<< /Type /OCMD /VE {expression} >>\nendobj\n"),
    );

    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);

    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("OptionalContent"),
        "a bound reached must be said out loud: {reported}"
    );
}

/// A `/VE` that §8.11.2.2 gives no reading is drawn and reported in a sentence of its own.
///
/// > If the first element is Not , it shall have only one subsequent element.
///
/// `[/Not]` has none, and an operator outside And, Or and Not is no expression either. Neither is
/// the depth bound, which is a resource limit and says so; a malformed expression one level deep
/// named as that limit would send a reader after the wrong cause.
#[test]
fn a_malformed_visibility_expression_is_reported_as_itself_and_drawn() {
    for (expression, sentence) in [
        ("[/Not]", "whose /Not has no operand"),
        ("[/Xor 5 0 R]", "whose operator is not And, Or or Not"),
        ("[5 0 R]", "whose first element is not an operator name"),
    ] {
        let bytes = pdf(
            ONE_GROUP_OFF,
            "/Properties << /oc 6 0 R >>",
            MARKED_SQUARE,
            "",
            &format!("{GROUP}6 0 obj\n<< /Type /OCMD /VE {expression} >>\nendobj\n"),
        );
        let document = Document::open(bytes).expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let interpretation = pdf_model::interpret(&document, &page);
        let reported = format!("{:?}", interpretation.unsupported);
        assert!(
            reported.contains(sentence) && !reported.contains("bound"),
            "{expression}: {reported}"
        );
        let list = interpretation.display_list;
        let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
        let raster = CpuRasterizer::new()
            .with_medium(pdf_render::Medium::NONE)
            .rasterize(&list, target)
            .expect("supported");
        assert!(drew(&raster), "{expression} is drawn");
    }
}

/// §8.11.2.3's group with "no effect on visibility" drops out of a nested operator as well, and
/// `/Not` with more than its one operand is answered by the first.
///
/// `[/And off [/Not design]]` is decided by the OFF group alone — the `/Not` of a group outside
/// the configuration's intent has nothing left to negate and leaves the `/And` with one operand —
/// so it hides; `[/Not on off]` negates the ON group and hides; `[/Not off on]` shows.
#[test]
fn a_group_with_no_effect_drops_out_of_a_nested_expression() {
    const TWO_GROUPS: &str = "5 0 obj\n<< /Type /OCG /Name (Off) >>\nendobj\n\
         7 0 obj\n<< /Type /OCG /Name (Design) /Intent /Design >>\nendobj\n\
         8 0 obj\n<< /Type /OCG /Name (On) >>\nendobj\n";
    let page = |expression: &str| {
        render(pdf(
            "/OCProperties << /OCGs [5 0 R 7 0 R 8 0 R] /D << /OFF [5 0 R] >> >>",
            "/Properties << /oc 6 0 R >>",
            MARKED_SQUARE,
            "",
            &format!("{TWO_GROUPS}6 0 obj\n<< /Type /OCMD /VE {expression} >>\nendobj\n"),
        ))
    };
    assert!(
        !drew(&page("[/And 5 0 R [/Not 7 0 R]]")),
        "the OFF group decides"
    );
    assert!(
        drew(&page("[/Or [/Not 7 0 R] [/And 7 0 R]]")),
        "nothing left: visible"
    );
    assert!(
        !drew(&page("[/Not 8 0 R 5 0 R]")),
        "the first operand, ON, negated"
    );
    assert!(
        drew(&page("[/Not 5 0 R 8 0 R]")),
        "the first operand, OFF, negated"
    );
}

/// §8.11.4.4's `/AS` array switches a group off after the base configuration set it on.
///
/// > For each of the groups in OCGs , the entries in its usage dictionary … specified by
/// > Category shall be examined to yield a recommended state for the group. If all the
/// > entries yield a recommended state of ON , the group's state shall be set to ON ;
/// > otherwise, its state shall be set to OFF .
///
/// The corpus cannot test this: eight of its documents carry an `/AS`, every one of them
/// pairs a `View` event with the `View` category, and not one of their groups states a
/// `/ViewState` of `OFF`. So the mechanism runs on every one of them and changes nothing,
/// which is exactly the shape trap 8 describes.
#[test]
fn a_usage_application_dictionary_turns_a_group_off() {
    let visible = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /View /Category [/View] \
         /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /View << /ViewState /ON >> >> >>\nendobj\n",
    ));
    let hidden = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /View /Category [/View] \
         /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /View << /ViewState /OFF >> >> >>\nendobj\n",
    ));

    assert!(drew(&visible), "an ON view state leaves the group on");
    assert!(!drew(&hidden), "an OFF view state turns it off");
}

/// Only the `View` event applies here, because only viewing is what this is.
///
/// §8.11.4.5: an interactive processor "shall examine the AS array for usage application
/// dictionaries that have an Event of type View", and a `Print` one applies "for the duration
/// of the print operation". A viewer that applied `Print` would hide a watermark the document
/// means to show on screen — or show one it means only to print.
#[test]
fn a_print_event_does_not_apply_to_a_screen() {
    let raster = render(pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /Print /Category [/Print] \
         /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /Print << /PrintState /OFF >> >> >>\n\
         endobj\n",
    ));

    assert!(drew(&raster), "a Print event has no say over a screen");
}

/// The categories are an AND, and a group named twice is an AND across both dictionaries.
///
/// §8.11.4.4:
///
/// > If a given optional content group appears in more than one OCGs array, its state shall
/// > be ON only if all categories in all the usage application dictionaries it appears in
/// > have a state of ON .
#[test]
fn every_category_of_every_dictionary_has_to_agree() {
    // Each location and ordering must implement AND. A last-writer-wins implementation
    // could pass an ON-then-OFF case, so exercise OFF-then-ON and the all-ON control too.
    let applications = [
        "<< /Event /View /Category [/View] /OCGs [5 0 R] >> << /Event /View /Category [/Export] /OCGs [5 0 R] >>",
        "<< /Event /View /Category [/Export] /OCGs [5 0 R] >> << /Event /View /Category [/View] /OCGs [5 0 R] >>",
        "<< /Event /View /Category [/View /Export] /OCGs [5 0 R] >>",
        "<< /Event /View /Category [/Export /View] /OCGs [5 0 R] >>",
    ];
    for application in applications {
        for (view, export, expected_alpha) in [
            ("ON", "ON", 255),
            ("OFF", "ON", 0),
            ("ON", "OFF", 0),
            ("OFF", "OFF", 0),
        ] {
            let properties =
                format!("/OCProperties << /OCGs [5 0 R] /D << /AS [{application}] >> >>");
            let group = format!(
                "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /View << /ViewState /{view} >> /Export << /ExportState /{export} >> >> >>\nendobj\n"
            );
            let bytes = pdf(
                &properties,
                "/Properties << /oc 5 0 R >>",
                MARKED_SQUARE,
                "",
                &group,
            );
            assert!(
                !Document::open(bytes.clone())
                    .expect("exact-xref fixture")
                    .was_recovered()
            );
            let raster = render(bytes);
            assert_eq!(
                pixel(&raster, 50, 50),
                [0, 0, 0, expected_alpha],
                "AND for View={view}, Export={export}, applications={application}"
            );
            assert_eq!(
                pixel(&raster, 5, 5),
                [0, 0, 0, 0],
                "outside the marked square"
            );
        }
    }
}

/// A category about *this machine* leaves the state alone and says so.
///
/// `User` matches "the user's identification" and `Language` "the language and locale of the
/// application", and neither is a question about the document. The clause's "otherwise OFF"
/// would hide content on the strength of a question nobody asked, so the configuration's own
/// state stands and the page reports what it could not answer.
#[test]
fn a_category_about_this_machine_is_reported_rather_than_guessed() {
    let bytes = pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /View /Category [/Language] \
         /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /Language << /Lang (es-MX) >> >> >>\n\
         endobj\n",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);

    assert!(
        !interpretation.is_complete(),
        "the Language category must be reported"
    );
    assert!(
        !interpretation.display_list.commands().is_empty(),
        "and the group's own state must stand, which here draws"
    );
}

/// `Zoom` is answered at a magnification of 1.0, which is a choice this file records.
///
/// A display list carries no magnification — it is built once and rasterised at whatever
/// scale the caller asks for — so the clause's "current magnification level of the document"
/// has to be supplied from somewhere. It is 1.0, the magnification at which a page is its
/// stated size. A group asking for more than that is off; a group asking for less is on.
#[test]
fn a_zoom_category_is_answered_at_the_pages_stated_size() {
    let with = |zoom: &str| {
        render(pdf(
            "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /View /Category [/Zoom] \
             /OCGs [5 0 R] >>] >> >>",
            "/Properties << /oc 5 0 R >>",
            MARKED_SQUARE,
            "",
            &format!(
                "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /Zoom << {zoom} >> >> >>\nendobj\n"
            ),
        ))
    };

    assert!(drew(&with("/min 0.5 /max 2.0")), "1.0 is inside 0.5..2.0");
    assert!(!drew(&with("/min 2.0")), "and below a minimum of 2.0");
    // "greater than or equal to min and less than max", so the maximum is exclusive.
    assert!(
        !drew(&with("/max 1.0")),
        "and not less than a maximum of 1.0"
    );
    assert!(
        drew(&with("/min 1.0")),
        "and not less than a minimum of 1.0"
    );
}

/// Interprets a fixture without demanding that it be complete, and answers what it reported.
///
/// [`render`] asserts completeness, which is right for every test above and wrong for
/// §8.9.5.4: an alternate image dictionary stating no `/Image` is a document defect the clause
/// has no step for, and naming it is what the tests below check.
fn interpret(bytes: Vec<u8>) -> (pdf_render::Raster, Vec<String>) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let reports = interpretation
        .unsupported
        .iter()
        .map(|item| format!("{item:?}"))
        .collect();
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    (raster, reports)
}

/// Two optional content groups: object 5 is off and object 9 is on.
const TWO_GROUPS: &str = "/OCProperties << /OCGs [5 0 R 6 0 R] /D << /OFF [5 0 R] >> >>";

/// Object 9, the group the configuration leaves on.
const SECOND_GROUP: &str = "6 0 obj\n<< /Type /OCG /Name (Shown) >>\nendobj\n";

/// A one-pixel greyscale image object, `number`, of the given sample byte.
///
/// Greyscale rather than RGB so that the sample *is* the colour: 0x00 draws black and 0xFF
/// white, and a test can say which image reached the page by reading one pixel. The sample goes
/// in through `ASCIIHexDecode` so that every byte of the fixture stays printable — `pdf` builds
/// its offsets over a `String`, and a raw 0xFF would be two bytes of UTF-8 rather than one
/// sample.
fn one_pixel_image(number: u32, sample: u8, extra: &str) -> String {
    format!(
        "{number} 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode {extra} \
         /Length 3 >>\nstream\n{sample:02X}>\nendstream\nendobj\n"
    )
}

/// Draws object 6 as an image across the middle of the page.
const DRAW_IMAGE: &str = "q 60 0 0 60 20 20 cm /Im Do Q";

/// §8.9.5.4 step a), as Errata Collection 3 amends it: "[i]f the base image contains an OC
/// entry that specifies that the content is not visible, then nothing shall be shown."
///
/// Terminal, so the `/Alternates` are not examined — which is where this differs from the 2020
/// algorithm, whose step c) sent a hidden base image to its alternates.
#[test]
fn a_hidden_base_image_shows_nothing_and_does_not_reach_its_alternates() {
    let base = one_pixel_image(7, 0x00, "/OC 5 0 R /Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 6 0 R >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
    ));
    assert!(!drew(&raster), "nothing shall be shown");
    assert!(reports.is_empty(), "a decision is not a gap: {reports:?}");
}

/// Step d): "the first alternate containing an OC entry specifying that its content is visible
/// shall be shown" — examined in the array's order, so an alternate whose group is off is
/// passed over for the next one.
#[test]
fn a_base_image_with_no_group_shows_the_first_visible_alternate() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    // A third alternate, visible too and later in the array, is what makes "first" the thing
    // under test: a selection of the last visible alternate would draw it instead.
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 5 0 R >> << /Image 10 0 R /OC 6 0 R >> \
                      << /Image 11 0 R /OC 6 0 R >> ]\nendobj\n";
    let hidden = one_pixel_image(9, 0x40, "");
    let shown = one_pixel_image(10, 0xFF, "");
    let later = one_pixel_image(11, 0x80, "");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{hidden}{shown}{later}"),
    ));
    assert_eq!(
        pixel(&raster, 50, 50),
        [255, 255, 255, 255],
        "the second alternate, the first whose group is on"
    );
    assert!(reports.is_empty(), "{reports:?}");
}

/// Step d)'s parenthesis — "(Alternates that have no OC entry shall not be shown.)" — with
/// step e) behind it: "[i]f steps c and d above do not identify an alternate to be rendered
/// then the base image shall be rendered."
///
/// This is the sentence the 2020 clause contradicted itself about and the one this tree used to
/// resolve the other way, drawing the alternate and reporting the choice.
#[test]
fn an_alternate_with_no_group_is_not_shown_and_the_base_image_is() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
    ));
    assert_eq!(
        pixel(&raster, 50, 50),
        [0, 0, 0, 255],
        "the base image, by step e)"
    );
    assert!(reports.is_empty(), "a decision is not a gap: {reports:?}");
}

/// Step e) again, from the other side: every alternate states a group and every group is off.
#[test]
fn a_base_image_whose_alternates_are_all_hidden_is_drawn_itself() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 5 0 R >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
    ));
    assert_eq!(pixel(&raster, 50, 50), [0, 0, 0, 255], "the base image");
    assert!(reports.is_empty(), "{reports:?}");
}

/// Step b): "[i]f the base image contains an OC entry that specifies that the base image is
/// visible, then the base image shall be rendered" — `/Alternates` beside it changes nothing.
#[test]
fn a_visible_base_image_is_drawn_whatever_its_alternates_say() {
    let base = one_pixel_image(7, 0x00, "/OC 6 0 R /Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 6 0 R >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
    ));
    assert_eq!(pixel(&raster, 50, 50), [0, 0, 0, 255], "the base image");
    assert!(reports.is_empty(), "{reports:?}");
}

/// Step d)'s closing sentence, which inverts what the 2020 clause asked for: "[f]urthermore if
/// the image dictionary that forms the value of the Image key of the selected alternate
/// contains an OC entry, then that OC in the image dictionary shall not be examined."
///
/// So the selected alternate is drawn even though its own image `XObject` carries Table 87's
/// `/OC` naming a group that is off.
#[test]
fn the_selected_alternates_own_image_group_is_not_examined() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 6 0 R >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "/OC 5 0 R");
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
    ));
    assert_eq!(
        pixel(&raster, 50, 50),
        [255, 255, 255, 255],
        "the alternate the dictionary selected"
    );
    assert!(reports.is_empty(), "{reports:?}");
}

/// Table 89 makes `/Image` required. An alternate that states none identifies no alternate to
/// be rendered, which is step e)'s condition — and the document's defect is named rather than
/// swallowed by it.
#[test]
fn an_alternate_that_states_no_image_is_reported_and_the_base_is_drawn() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /OC 6 0 R >> ]\nendobj\n";
    let (raster, reports) = interpret(pdf(
        TWO_GROUPS,
        "/XObject << /Im 7 0 R >>",
        DRAW_IMAGE,
        "",
        &format!("{GROUP}{SECOND_GROUP}{base}{alternates}"),
    ));
    assert_eq!(pixel(&raster, 50, 50), [0, 0, 0, 255], "the base image");
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("states no /Image"), "{reports:?}");
}

/// §8.11.4.3's Table 99 `/ListMode` `VisiblePages` needs one question answered about the file:
///
/// > Display only those groups in the Order array that are referenced by one or more visible
/// > pages.
///
/// The clause does not say what *referenced by* means, so `groups_referenced_by` takes the three
/// places §8.11 puts an `/OC` — the page's `/Resources /Properties`, which a `BDC /OC` names; an
/// `XObject`'s own entry; and an annotation's — and every group a membership dictionary's
/// `/OCGs` or `/VE` mentions. A group nothing on the page names is what the entry exists to
/// hide, and that is the case with no witness in the corpus: `visibility_expressions.pdf` is the
/// one document that states the entry, and its page reaches all three of its groups.
/// §8.11.3.2's `DP` form: a group referenced by a page that draws nothing in it.
///
/// > In addition, a DP marked-content operator may be placed in a page's content stream to force
/// > a reference to an optional content group or groups on the page, even when the page has no
/// > current content in that layer.
///
/// The sentence's only consequence is the *reference*: a marked-content point marks nothing, so
/// nothing is drawn either way, and the one entry that asks who references what is Table 99's
/// `/ListMode /VisiblePages`. `groups_referenced_by` answers it from the page's resources rather
/// than by interpreting the stream, so a `DP` naming a property in `/Properties` is counted by
/// construction — which is what this test pins, because a walk that ever became an
/// interpretation would drop the case silently.
#[test]
fn a_group_named_only_by_a_marked_content_point_is_still_referenced() {
    let bytes = pdf(
        "/OCProperties << /OCGs [5 0 R 6 0 R] /D << >> >>",
        "/Properties << /forced 5 0 R >>",
        // No `BDC` at all: the page draws one square in no layer, and states the group with a
        // marked-content *point*, which is the clause's own "no current content in that layer".
        "/OC /forced DP 20 20 60 60 re f",
        "",
        "5 0 obj\n<< /Type /OCG /Name (forced by DP) >>\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (named by nothing on this page) >>\nendobj\n",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let found = pdf_model::optional_content::groups_referenced_by(&document, &page);
    let numbers: Vec<u32> = found.iter().map(|id| id.number).collect();
    assert_eq!(
        numbers,
        vec![5],
        "the DP'd group is referenced by the page and 6, which nothing names, is not"
    );

    // And it is still a page that draws: a marked-content point governs nothing.
    assert!(
        drew(&render(pdf(
            "/OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] >> >>",
            "/Properties << /forced 5 0 R >>",
            "/OC /forced DP 20 20 60 60 re f",
            "",
            "5 0 obj\n<< /Type /OCG /Name (forced by DP) >>\nendobj\n",
        ))),
        "a DP is a point, so switching its group off must not hide the square beside it"
    );
}

#[test]
fn a_page_names_the_groups_its_content_annotations_and_forms_reach() {
    let bytes = pdf(
        "/OCProperties << /OCGs [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] /D << >> >>",
        "/Properties << /oc 5 0 R /ocmd 10 0 R >> /XObject << /Fx 11 0 R >>",
        MARKED_SQUARE,
        "/Annots [12 0 R]",
        "5 0 obj\n<< /Type /OCG /Name (named by the page) >>\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (named by a membership dictionary) >>\nendobj\n\
         7 0 obj\n<< /Type /OCG /Name (named by a visibility expression) >>\nendobj\n\
         8 0 obj\n<< /Type /OCG /Name (named by a form XObject) >>\nendobj\n\
         9 0 obj\n<< /Type /OCG /Name (named by nothing on this page) >>\nendobj\n\
         10 0 obj\n<< /Type /OCMD /OCGs [6 0 R] /VE [/Not 7 0 R] >>\nendobj\n\
         11 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /OC 8 0 R \
         /Length 0 >>\nstream\n\nendstream\nendobj\n\
         12 0 obj\n<< /Type /Annot /Subtype /Square /Rect [0 0 10 10] /OC 6 0 R >>\nendobj\n",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let found = pdf_model::optional_content::groups_referenced_by(&document, &page);
    let numbers: Vec<u32> = found.iter().map(|id| id.number).collect();
    assert_eq!(
        numbers,
        vec![5, 6, 7, 8],
        "every group the page reaches, and only those: 9 is in /OCGs and on no page"
    );
}

/// Renders a fixture with the two factors §8.11.4.4 asks this *processor* for.
///
/// `magnification` goes in through `ViewState::set_magnification`, which is where §8.11.4.5's
/// reapplication happens, so these tests exercise the same path a zoom gesture does rather than
/// a back door built for them.
fn render_for(
    bytes: Vec<u8>,
    magnification: Option<f32>,
    audience: &pdf_model::optional_content::Audience,
) -> (pdf_render::Raster, bool) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    let moved = state.set_audience(audience.clone());
    let magnified = state.set_magnification(magnification);
    let interpretation = pdf_model::content::interpret_with(&document, &page, &state);
    let complete = interpretation.is_complete();
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    let _ = (moved, magnified);
    (raster, complete)
}

/// A one-group fixture whose `/AS` names one category over that group.
fn usage_fixture(category: &str, usage: &str) -> Vec<u8> {
    pdf(
        &format!(
            "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /View /Category [/{category}] \
             /OCGs [5 0 R] >>] >> >>"
        ),
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        &format!("5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << {usage} >> >>\nendobj\n"),
    )
}

/// §8.11.4.5's reapplication: a change of zoom runs the `View` dictionaries again.
///
/// > Whenever there is a change to a factor that the usage application dictionaries with event
/// > type View depend on (such as zoom level), the corresponding dictionaries shall be
/// > reapplied.
///
/// The range is the clause's own arithmetic — "greater than or equal to min and less than max" —
/// chosen to exclude 1.0 and include 2.0, so that one fixture answers differently at two
/// magnifications and a reader can see which sentence decided it. Nothing in the corpus states
/// a `/Zoom` range at all (`examples/oc_usage_census` over 963 pdf.js documents and 65 720 crawl
/// documents finds none), which is trap 8's shape exactly and why this is a fixture.
#[test]
fn a_change_of_zoom_reapplies_the_view_usage_dictionaries() {
    let bytes = || usage_fixture("Zoom", "/Zoom << /min 1.5 /max 4.0 >>");

    let (unstated, _) = render_for(bytes(), None, &pdf_model::optional_content::Audience::NONE);
    let (at_one, _) = render_for(
        bytes(),
        Some(1.0),
        &pdf_model::optional_content::Audience::NONE,
    );
    let (at_two, _) = render_for(
        bytes(),
        Some(2.0),
        &pdf_model::optional_content::Audience::NONE,
    );

    assert!(
        !drew(&unstated),
        "1.0 is the magnification a caller that states none is answered at, and it is below 1.5"
    );
    assert!(!drew(&at_one), "and stating it changes nothing");
    assert!(
        drew(&at_two),
        "2.0 is inside 1.5..4.0, so the reapplication has to turn the group back on"
    );
}

/// And a manual change survives the reapplication, which §8.11.4.5 requires in the same breath.
///
/// > Manual changes shall override the states that were set automatically. The states of these
/// > groups remain overridden and shall not be readjusted based on usage application dictionaries
/// > with event type View as long as the document is open (or until the user reverts the document
/// > to its original state).
#[test]
fn a_manual_change_is_not_readjusted_by_a_later_zoom() {
    let document =
        Document::open(usage_fixture("Zoom", "/Zoom << /min 1.5 /max 4.0 >>")).expect("valid");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    let group = pdf_syntax::ObjectId::new(5, 0);

    // The group is off at 1.0, and a person switches it on.
    assert_eq!(
        state.optional_content().and_then(|oc| oc.state(group)),
        Some(false)
    );
    assert!(state.set_group(group, true), "the switch is not locked");

    // A zoom to 2.0 would recommend ON anyway, and a zoom back to 1.0 would recommend OFF.
    state.set_magnification(Some(2.0));
    state.set_magnification(Some(1.0));
    assert_eq!(
        state.optional_content().and_then(|oc| oc.state(group)),
        Some(true),
        "a manual change is not readjusted by a View usage application dictionary"
    );

    let interpretation = pdf_model::content::interpret_with(&document, &page, &state);
    assert!(
        !interpretation.display_list.commands().is_empty(),
        "and the page draws what the person asked for"
    );
}

/// §8.11.4.4's `User` category, once a host has said who is reading.
///
/// > The Name entry shall specify a name or names to match with the user's identification. The
/// > Type entry determines how the Name entry shall be interpreted (name, title, or
/// > organisation). If there is an exact match, the ON state shall be used; otherwise OFF shall
/// > be used.
///
/// Three answers, because the clause has three cases and only two of them are branches of that
/// sentence: the named reader matches, a different reader does not, and a machine nobody has
/// told is in neither branch — there is no "user's identification" for the comparison to be made
/// against, so the configuration's state stands and the page says so.
#[test]
fn a_user_category_is_answered_where_a_host_says_who_is_reading() {
    use pdf_model::optional_content::{Audience, Reader};

    let bytes = || usage_fixture("User", "/User << /Type /Ind /Name (Alice) >>");
    let named = |who: &str| Audience {
        reader: Reader {
            individual: vec![who.to_owned()],
            ..Reader::NONE
        },
        language: None,
    };

    let (alice, alice_complete) = render_for(bytes(), None, &named("Alice"));
    let (bob, bob_complete) = render_for(bytes(), None, &named("Bob"));
    let (nobody, nobody_complete) = render_for(bytes(), None, &Audience::NONE);

    assert!(drew(&alice), "an exact match is the clause's ON");
    assert!(alice_complete, "and nothing is left unanswered");
    assert!(
        !drew(&bob),
        "and any other identification is its otherwise OFF"
    );
    assert!(bob_complete, "which is an answer rather than a silence");
    assert!(
        drew(&nobody),
        "with nobody named the configuration's own state stands"
    );
    assert!(
        !nobody_complete,
        "and the page reports the category it could not answer"
    );
}

/// The same `/User` dictionary asks about an organisation, and a reader's name does not answer it.
///
/// Table 100 makes `/Type` decide what the names mean, so a host that said who the individual is
/// has not said which organisation they belong to. That is a question still unanswered rather
/// than a match that failed, and the difference is the one the test above turns on.
#[test]
fn a_user_type_a_host_did_not_answer_is_still_unanswered() {
    use pdf_model::optional_content::{Audience, Reader};

    let (raster, complete) = render_for(
        usage_fixture("User", "/User << /Type /Org /Name (Acme) >>"),
        None,
        &Audience {
            reader: Reader {
                individual: vec!["Alice".to_owned()],
                ..Reader::NONE
            },
            language: None,
        },
    );

    assert!(drew(&raster), "the configuration's state stands");
    assert!(!complete, "and the category is reported unanswered");
}

/// §8.11.4.4's `Language` category, whose rule is stated over the whole `/OCGs` list.
///
/// > If an exact match to the language and locale is found among the Lang entries of the optional
/// > content groups in the usage application dict ionary's OCGs list, all groups that have exact
/// > matches shall receive an ON recommendation. If no exact match is found, but a partial match
/// > is found (that is, the language matches but not the locale), all partially matching groups
/// > that have Preferred entries with a value of ON shall receive an ON recommendation. All other
/// > groups shall receive an OFF recommendation.
///
/// Table 100 makes `Preferred` default to `OFF`, so the partial match is the entry that decides
/// between the two halves of this fixture, and §14.9.2.2 makes the comparison case-insensitive:
/// "all language tags shall be treated as case-insensitive".
#[test]
fn a_language_category_prefers_a_partial_match_that_says_it_is_preferred() {
    use pdf_model::optional_content::Audience;

    let speaking = |tag: &str| Audience {
        reader: pdf_model::optional_content::Reader::NONE,
        language: Some(tag.to_owned()),
    };
    let preferred = || usage_fixture("Language", "/Language << /Lang (es-MX) /Preferred /ON >>");
    let plain = || usage_fixture("Language", "/Language << /Lang (es-MX) >>");

    let (exact, exact_complete) = render_for(preferred(), None, &speaking("es-MX"));
    let (cased, _) = render_for(preferred(), None, &speaking("ES-mx"));
    let (partial, _) = render_for(preferred(), None, &speaking("es-ES"));
    let (unpreferred, _) = render_for(plain(), None, &speaking("es-ES"));
    let (other, _) = render_for(preferred(), None, &speaking("de-DE"));
    let (unsaid, unsaid_complete) = render_for(preferred(), None, &Audience::NONE);

    assert!(drew(&exact), "an exact match is an ON recommendation");
    assert!(exact_complete, "and nothing is left unanswered");
    assert!(drew(&cased), "and the tags are compared case-insensitively");
    assert!(
        drew(&partial),
        "a partial match with /Preferred /ON is an ON recommendation"
    );
    assert!(
        !drew(&unpreferred),
        "and the same partial match without it is one of the other groups, which are OFF"
    );
    assert!(!drew(&other), "a language that matches nothing is OFF");
    assert!(
        drew(&unsaid),
        "with no language said the configuration's own state stands"
    );
    assert!(!unsaid_complete, "and the page reports it");
}

/// Renders a fixture with §8.11.4.4's event — what the output is *for* — stated by the caller.
///
/// It goes in through `ViewState::set_purpose`, which is the one channel, so these tests
/// exercise the path a print job or an export verb takes rather than a back door built for them.
fn render_as(bytes: Vec<u8>, purpose: pdf_model::optional_content::Purpose) -> pdf_render::Raster {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.set_purpose(purpose);
    let interpretation = pdf_model::content::interpret_with(&document, &page, &state);
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported")
}

/// One group, with a `/View` and a `/Print` application that disagree about it.
///
/// The shape `bug1650302_reduced.pdf` states and the only shape in the pdf.js corpus where the
/// two events give different answers: the configuration leaves the group on, the `View` event
/// turns it off, and the `Print` event has to turn it back on.
fn view_off_print_on() -> Vec<u8> {
    pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /AS [\
         << /Event /View /Category [/View] /OCGs [5 0 R] >> \
         << /Event /Print /Category [/Print] /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /View << /ViewState /OFF >> \
         /Print << /PrintState /ON >> >> >>\nendobj\n",
    )
}

/// §8.11.4.5's `Print` event, applied because a caller said what the output is for.
///
/// > When a document is printed by an interactive PDF processor, usage application dictionaries
/// > with an event type Print shall be applied over the current states of optional content
/// > groups.
///
/// And it has to be able to turn a group **on**, which §8.11.4.4 states as an assignment rather
/// than as an AND with what stood before: "[i]f all the entries yield a recommended state of ON
/// , the group's state shall be set to ON ; otherwise, its state shall be set to OFF ." A rule
/// that could only ever turn a group off would make this fixture — and the corpus document it is
/// drawn from — print a blank page where the producer put the printed layer.
#[test]
fn a_print_event_turns_on_the_layer_the_view_event_turned_off() {
    assert!(
        !drew(&render_as(
            view_off_print_on(),
            pdf_model::optional_content::Purpose::View
        )),
        "the View event turns the group off on screen"
    );
    assert!(
        drew(&render_as(
            view_off_print_on(),
            pdf_model::optional_content::Purpose::Print
        )),
        "and the Print event turns it back on for the paper"
    );
}

/// The `Export` event, on the condition §8.11.4.5 and Table 100 write for it.
///
/// > Similarly, when a document is exported to a format that does not support optional content,
/// > usage application dictionaries with an event type Export shall be applied over the current
/// > states of optional content groups.
///
/// The three events are separate: a group the `Export` dictionary turns off is untouched by a
/// print and by a screen, because §8.11.4.5 names the operation each applies to.
#[test]
fn an_export_event_applies_only_to_an_export() {
    use pdf_model::optional_content::Purpose;

    let bytes = || {
        pdf(
            "/OCProperties << /OCGs [5 0 R] /D << /AS [<< /Event /Export /Category [/Export] \
             /OCGs [5 0 R] >>] >> >>",
            "/Properties << /oc 5 0 R >>",
            MARKED_SQUARE,
            "",
            "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /Export << /ExportState /OFF >> >> \
             >>\nendobj\n",
        )
    };

    assert!(drew(&render_as(bytes(), Purpose::View)), "not on a screen");
    assert!(drew(&render_as(bytes(), Purpose::Print)), "not on paper");
    assert!(
        !drew(&render_as(bytes(), Purpose::Export)),
        "and off in a format that cannot carry the layer"
    );
}

/// The duration §8.11.4.5 gives the two events: stating `View` again gives the groups back.
///
/// > These changes shall persist only for the duration of the print operation; then all groups
/// > shall revert to their prior states.
#[test]
fn an_events_changes_last_only_while_the_purpose_stands() {
    use pdf_model::optional_content::Purpose;

    let document = Document::open(view_off_print_on()).expect("valid");
    let mut state = pdf_model::view::ViewState::of(&document);
    let group = pdf_syntax::ObjectId::new(5, 0);
    let state_of = |state: &pdf_model::view::ViewState| {
        state.optional_content().and_then(|oc| oc.state(group))
    };

    assert_eq!(
        state_of(&state),
        Some(false),
        "the View event turned it off"
    );
    assert!(state.set_purpose(Purpose::Print), "the state moves");
    assert_eq!(state_of(&state), Some(true), "on for the duration");
    assert!(state.set_purpose(Purpose::View), "and moves back");
    assert_eq!(state_of(&state), Some(false), "reverted to its prior state");
}

/// A category the group's usage dictionary does not state recommends nothing at all.
///
/// §8.11.4.4's own `Zoom` example writes the rule — "Object 4 has none; therefore, it is not
/// affected by zoom level changes" — and it is what makes the assignment above safe: a `/Print`
/// application over a group with no `/Print` entry must leave it where it stands, not switch it
/// on because nothing said otherwise. `issue18823.pdf` is the corpus document of this shape:
/// three events over seven groups, not one of which states a `/Usage` dictionary.
#[test]
fn an_event_whose_categories_read_nothing_leaves_the_group_alone() {
    use pdf_model::optional_content::Purpose;

    let bytes = || {
        pdf(
            "/OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] /AS [\
             << /Event /Print /Category [/Print] /OCGs [5 0 R] >>] >> >>",
            "/Properties << /oc 5 0 R >>",
            MARKED_SQUARE,
            "",
            GROUP,
        )
    };

    assert!(!drew(&render_as(bytes(), Purpose::View)), "the /OFF array");
    assert!(
        !drew(&render_as(bytes(), Purpose::Print)),
        "and a /Print category over a group with no /Print entry leaves it off"
    );
}

/// A manual change pins the group against `View` and against nothing else.
///
/// §8.11.4.5 names the event it pins against: manual changes "shall not be readjusted based on
/// usage application dictionaries with event type **View** as long as the document is open". A
/// person who switched a layer on to look at it has not said what should happen to it on paper,
/// and the `Print` dictionaries apply "over the current states" with no exception written.
#[test]
fn a_manual_change_does_not_survive_a_print_event() {
    use pdf_model::optional_content::Purpose;

    let document = Document::open(view_off_print_on()).expect("valid");
    let mut state = pdf_model::view::ViewState::of(&document);
    let group = pdf_syntax::ObjectId::new(5, 0);
    let state_of = |state: &pdf_model::view::ViewState| {
        state.optional_content().and_then(|oc| oc.state(group))
    };

    assert!(state.set_group(group, true), "a person switches it on");
    assert_eq!(state_of(&state), Some(true));
    state.set_purpose(Purpose::Print);
    assert_eq!(
        state_of(&state),
        Some(true),
        "the Print category agrees with them here"
    );

    // And the other way, with the print dictionary saying off.
    let off_on_paper = pdf(
        "/OCProperties << /OCGs [5 0 R] /D << /OFF [5 0 R] /AS [\
         << /Event /Print /Category [/Print] /OCGs [5 0 R] >>] >> >>",
        "/Properties << /oc 5 0 R >>",
        MARKED_SQUARE,
        "",
        "5 0 obj\n<< /Type /OCG /Name (Layer) /Usage << /Print << /PrintState /OFF >> >> >>\n\
         endobj\n",
    );
    let document = Document::open(off_on_paper).expect("valid");
    let mut state = pdf_model::view::ViewState::of(&document);
    assert!(state.set_group(group, true), "switched on by hand");
    state.set_purpose(Purpose::Print);
    assert_eq!(
        state_of(&state),
        Some(false),
        "the Print event applies over the current states, manual ones included"
    );
    state.set_purpose(Purpose::View);
    assert_eq!(state_of(&state), Some(true), "and gives it back afterwards");
}

/// §8.9.5.4 step c), as Errata Collection 3 amends it (Issue #79, the caret on page 279 of the
/// sponsored copy, which `tools/spec-errata` reads back and `doc/md/` shows none of): "Otherwise
/// if the PDF is being printed and any of the Alternates entries has `DefaultForPrinting` set to
/// true, then that alternate image shall be printed."
///
/// The condition is about the operation and not about the file, so it is answered by the same
/// input §8.11.4.4's event is: a screen and an export both fail it and fall through to step d),
/// which here identifies nothing and leaves e) to draw the base image.
#[test]
fn a_default_for_printing_alternate_is_chosen_only_when_the_pdf_is_being_printed() {
    use pdf_model::optional_content::Purpose;

    let bytes = || {
        let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
        let alternates = "8 0 obj\n[ << /Image 9 0 R /DefaultForPrinting true >> ]\nendobj\n";
        let alternate = one_pixel_image(9, 0xFF, "");
        pdf(
            TWO_GROUPS,
            "/XObject << /Im 7 0 R >>",
            DRAW_IMAGE,
            "",
            &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
        )
    };

    let black = [0, 0, 0, 255];
    let white = [255, 255, 255, 255];
    assert_eq!(
        pixel(&render_as(bytes(), Purpose::View), 50, 50),
        black,
        "step e) draws the base image on a screen"
    );
    assert_eq!(
        pixel(&render_as(bytes(), Purpose::Export), 50, 50),
        black,
        "and on an export, because c) asks whether the PDF is being printed"
    );
    assert_eq!(
        pixel(&render_as(bytes(), Purpose::Print), 50, 50),
        white,
        "and step c) draws the designated alternate on paper"
    );
}

/// c) belongs to a base image that states no `/OC`, because it opens at "Otherwise".
///
/// Steps a) and b) dispose of every base image that states one — a) terminally, b) by drawing it
/// — so a hidden base image shows nothing even on paper, and a visible one is itself. Printing
/// does not reopen the `/Alternates` that a) closed.
#[test]
fn a_base_image_stating_a_group_never_reaches_default_for_printing() {
    use pdf_model::optional_content::Purpose;

    let alternates = "8 0 obj\n[ << /Image 9 0 R /DefaultForPrinting true >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");

    let hidden = one_pixel_image(7, 0x00, "/OC 5 0 R /Alternates 8 0 R");
    let raster = render_as(
        pdf(
            TWO_GROUPS,
            "/XObject << /Im 7 0 R >>",
            DRAW_IMAGE,
            "",
            &format!("{GROUP}{SECOND_GROUP}{hidden}{alternates}{alternate}"),
        ),
        Purpose::Print,
    );
    assert!(!drew(&raster), "step a) is terminal on paper too");

    // The same base image, naming the group `TWO_GROUPS` leaves on.
    let shown = one_pixel_image(7, 0x00, "/OC 6 0 R /Alternates 8 0 R");
    let raster = render_as(
        pdf(
            TWO_GROUPS,
            "/XObject << /Im 7 0 R >>",
            DRAW_IMAGE,
            "",
            &format!("{GROUP}{SECOND_GROUP}{shown}{alternates}{alternate}"),
        ),
        Purpose::Print,
    );
    assert_eq!(
        pixel(&raster, 50, 50),
        [0, 0, 0, 255],
        "and step b) draws the base image itself"
    );
}

/// The designated alternate's own `/OC` is not examined, because c) states no such sentence.
///
/// The retired step d) did — "if this selected alternate image has an OC entry, then that OC
/// entry shall also be processed to determine if the alternate image shall be printed or not" —
/// and Errata Collection 3 strikes it out whole. Step d)'s own closing sentence, which survives,
/// says the same thing of the alternate's *image* dictionary; nothing in c) sends a designated
/// alternate back to be checked.
#[test]
fn a_designated_alternate_is_printed_whatever_its_own_group_says() {
    let base = one_pixel_image(7, 0x00, "/Alternates 8 0 R");
    let alternates = "8 0 obj\n[ << /Image 9 0 R /OC 5 0 R /DefaultForPrinting true >> ]\nendobj\n";
    let alternate = one_pixel_image(9, 0xFF, "");
    let raster = render_as(
        pdf(
            TWO_GROUPS,
            "/XObject << /Im 7 0 R >>",
            DRAW_IMAGE,
            "",
            &format!("{GROUP}{SECOND_GROUP}{base}{alternates}{alternate}"),
        ),
        pdf_model::optional_content::Purpose::Print,
    );
    assert_eq!(
        pixel(&raster, 50, 50),
        [255, 255, 255, 255],
        "the alternate c) designates is printed"
    );
}

/// §8.11.4.4's own example, in the one sentence that decides between an assignment and an AND.
///
/// Its fixture states `/BaseState /OFF` with `/ON [1 0 R]`, so object 4 begins off; it states
/// `<</Event /Print /Category [/Print] /OCGs [4 0 R]>>`; it gives object 4 a `/PrintState` of
/// `ON`; and it then says outright:
///
/// > When printing or exporting, object 4 receives an ON recommendation.
///
/// A recommendation that could not reach a group whose initial state is OFF would make that
/// sentence say nothing, which is why §8.11.4.4's "the group's state shall be set to ON" is read
/// as the assignment it is written as.
#[test]
fn a_group_the_base_state_turned_off_is_on_when_the_print_event_says_so() {
    use pdf_model::optional_content::Purpose;

    let bytes = || {
        pdf(
            "/OCProperties << /OCGs [5 0 R] /D << /BaseState /OFF /AS [\
             << /Event /Print /Category [/Print] /OCGs [5 0 R] >>] >> >>",
            "/Properties << /oc 5 0 R >>",
            MARKED_SQUARE,
            "",
            "5 0 obj\n<< /Type /OCG /Name (Copyright notice) /Usage << /Print << /PrintState \
             /ON >> >> >>\nendobj\n",
        )
    };

    assert!(
        !drew(&render_as(bytes(), Purpose::View)),
        "the base state of OFF holds on a screen"
    );
    assert!(
        drew(&render_as(bytes(), Purpose::Print)),
        "and the Print event sets it to ON for the paper"
    );
}

#[test]
fn language_matching_turns_on_all_exact_or_all_preferred_partials_as_a_set() {
    use pdf_model::optional_content::{Audience, Reader};
    let groups = [
        ("a", "fr-CA", None),
        ("b", "FR-ca", None), // second case-insensitive exact match
        ("c", "fr-FR", Some("ON")),
        ("d", "fr-BE", Some("ON")),
        ("e", "fr-CH", None), // Preferred defaults OFF
    ];
    let properties = String::from(
        "/OCProperties << /OCGs [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] /D << /AS [<< /Event /View /Category [/Language] /OCGs [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>] >> >>",
    );
    let mut resources = String::from("/Properties <<");
    let mut content = String::new();
    let mut extra = String::new();
    for (index, (property, lang, preferred)) in groups.iter().enumerate() {
        let object = 5 + index;
        let _ = write!(resources, " /{property} {object} 0 R");
        let x = 5 + index * 19;
        let _ = write!(content, "/OC /{property} BDC 0 g {x} 20 14 20 re f EMC ");
        let preferred = preferred.map_or_else(String::new, |value| format!(" /Preferred /{value}"));
        let _ = write!(
            extra,
            "{object} 0 obj\n<< /Type /OCG /Name ({property}) /Usage << /Language << /Lang ({lang}){preferred} >> >> >>\nendobj\n"
        );
    }
    resources.push_str(" >>");
    let fixture = pdf(&properties, &resources, &content, "", &extra);
    assert!(
        !Document::open(fixture.clone())
            .expect("exact-xref fixture")
            .was_recovered()
    );
    let speaking = |tag: &str| Audience {
        reader: Reader::NONE,
        language: Some(tag.to_owned()),
    };

    // The presence of an exact match suppresses otherwise-preferred partials, while both exact groups turn on.
    let (exact, complete) = render_for(fixture.clone(), None, &speaking("fr-CA"));
    assert!(complete);
    assert!(
        [10, 29].iter().all(|x| pixel(&exact, *x, 30)[3] > 0),
        "all exact matches are ON"
    );
    assert!(
        [48, 67, 86].iter().all(|x| pixel(&exact, *x, 30)[3] == 0),
        "partials are ignored when an exact match exists"
    );

    // With no exact match, every preferred partial match turns on; an unspecified Preferred is OFF.
    let (partial, complete) = render_for(fixture, None, &speaking("fr-MX"));
    assert!(complete);
    assert!([10, 29, 86].iter().all(|x| pixel(&partial, *x, 30)[3] == 0));
    assert!(
        [48, 67].iter().all(|x| pixel(&partial, *x, 30)[3] > 0),
        "all preferred partial matches are ON"
    );
}

/// A page whose one layer is off, carrying a link and a text field's widget on that layer.
///
/// Object 5 is [`GROUP`], 6 the link over (10..40, 10..40), 7 the widget over (50..90, 50..90).
fn interaction_on_a_layer() -> Document {
    let link = "6 0 obj\n<< /Type /Annot /Subtype /Link /Rect [10 10 40 40] /F 4 /OC 5 0 R \
                /A << /S /URI /URI (https://example.org/) >> >>\nendobj\n";
    let widget = "7 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [50 50 90 90] /F 4 /OC 5 0 R \
                  /FT /Tx /T (field) /V (value) /DA (/Helv 0 Tf 0 g) /P 3 0 R >>\nendobj\n";
    let bytes = pdf(
        &format!("{ONE_GROUP_OFF} /AcroForm << /Fields [7 0 R] >>"),
        "",
        "",
        "/Annots [6 0 R 7 0 R]",
        &format!("{GROUP}{link}{widget}"),
    );
    Document::open(bytes).expect("the fixture is a valid PDF")
}

/// The file alone is the state a document opens in, so §8.11.4.3's default configuration hides a
/// widget from `field_at` as it does from `field_at_in_view`: the field on a layer that is off is
/// no field under the pointer, by either route.
#[test]
fn a_widget_on_a_layer_the_default_configuration_turns_off_is_no_field_under_the_pointer() {
    use pdf_model::view::{ViewState, field_at, field_at_in_view};

    let document = interaction_on_a_layer();
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("page one");
    let view = ViewState::of(&document);
    assert!(field_at_in_view(&document, &page, &view, 60.0, 60.0).is_none());
    assert!(
        field_at(&document, &page, 60.0, 60.0).is_none(),
        "the file's own /D hides the widget"
    );
}

/// §8.11.3.3: an annotation with `/OC` "shall be visible for screen or print only if … the group
/// or membership dictionary indicates it shall be visible", and §12.5.3's `Hidden` already says
/// that an annotation not displayed is not interacted with. So a link and a widget on a layer
/// that is off are neither followed, nor reached by the pointer or the focus, nor handed to a
/// host as a control; turning the layer on with the configuration the view holds — not the
/// document's default — gives all of it back.
#[test]
fn a_link_and_a_widget_on_an_off_layer_do_not_interact() {
    use pdf_model::view::{ViewState, annotation_at, annotation_present, link_at};
    use pdf_syntax::ObjectId;

    let document = interaction_on_a_layer();
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("page one");
    let mut view = ViewState::of(&document);
    let widget = ObjectId {
        number: 7,
        generation: 0,
    };

    assert!(
        link_at(&document, &page, &view, 20.0, 20.0).is_none(),
        "the link is hidden"
    );
    assert!(annotation_at(&document, &page, &view, 60.0, 60.0).is_none());
    assert!(!annotation_present(&document, widget, &view), "no focus");
    assert!(
        pdf_model::form::fields(&document, &page, &view).is_empty(),
        "no host control over a hidden widget"
    );

    let group = ObjectId {
        number: 5,
        generation: 0,
    };
    assert!(view.set_group(group, true), "the layer turns on");
    assert!(link_at(&document, &page, &view, 20.0, 20.0).is_some());
    assert_eq!(
        annotation_at(&document, &page, &view, 60.0, 60.0),
        Some(widget)
    );
    assert!(annotation_present(&document, widget, &view));
    assert_eq!(pdf_model::form::fields(&document, &page, &view).len(), 1);
}
