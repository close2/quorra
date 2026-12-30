//! ISO 32000-2 §6.3.2.2's "unless otherwise instructed", checked by what is left on the page.
//!
//! A native host places its own controls over §12.7's fields, so it asks for the page without the
//! pictures of them. What that must not do is take ink off the page that nothing replaces, which
//! is why every assertion here is about a *region* of the raster rather than about a command
//! count: the widget's rectangle goes empty, and every other rectangle on the page is untouched.
//!
//! The fixture carries four annotations on purpose, because the interesting cases are the ones
//! that look like widgets and are not delegated:
//!
//! | object | what it is | delegated |
//! |---|---|---|
//! | 5 | a text field's widget, reached from `/AcroForm /Fields` | yes |
//! | 7 | a `/Square` markup with an appearance stream | no — §12.5.6.10 has no control |
//! | 9 | `/Subtype /Widget` with no `/T` and no `/Parent` | no — §12.7.4.2's "simply a Widget annotation" |
//! | 11 | a widget with an appearance and no `/Rect` | no — nothing can place a control over it |

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

use pdf_model::view::{ViewState, WidgetAppearances};

/// Pixel budget, far above the 200×100 page this fixture builds.
const GENEROUS: u64 = 1 << 30;

/// The page the fixture draws on, in points.
const PAGE: (u32, u32) = (200, 100);

/// A one-page PDF with the four annotations the module table describes.
///
/// Each appearance fills its whole `/BBox`, so "was it drawn" is a question about a rectangle of
/// the raster and needs no glyph and no font.
fn fixture() -> Vec<u8> {
    let (width, height) = PAGE;
    // One appearance per annotation, each filling its own `/BBox` with a colour of its own, so
    // that "was it drawn" is a question about a rectangle of the raster and needs no font.
    //
    // The last of the four states its box in the page's own coordinates rather than at the
    // origin, because it has no `/Rect`: §12.5.5's algorithm has nothing to map onto, and this
    // crate places such an annotation where its appearance's box says (ADR 0113's converse).
    let stream = filled;
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 7 0 R 9 0 R 11 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (typed) /Rect [10 10 90 30] \
         /F 4 /AP << /N 6 0 R >> >>\nendobj\n\
         6 0 obj\n{}\nendobj\n\
         7 0 obj\n<< /Type /Annot /Subtype /Square /Rect [110 10 190 30] /F 4 \
         /AP << /N 8 0 R >> >>\nendobj\n\
         8 0 obj\n{}\nendobj\n\
         9 0 obj\n<< /Type /Annot /Subtype /Widget /Rect [10 60 90 80] /F 4 \
         /AP << /N 10 0 R >> >>\nendobj\n\
         10 0 obj\n{}\nendobj\n\
         11 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (unplaced) /F 4 \
         /AP << /N 12 0 R >> >>\nendobj\n\
         12 0 obj\n{}\nendobj\n",
        stream(FIELD, "0 0 1 rg"),
        stream(MARKUP, "1 0 0 rg"),
        stream(FIELDLESS, "0 1 0 rg"),
        stream(RECTLESS, "1 0 1 rg"),
    );

    assembled(&body)
}

/// A form `XObject` filling its whole `/BBox` with one colour.
fn filled(box_: [u32; 4], colour: &str) -> String {
    let contents = format!(
        "{colour} {} {} {} {} re f",
        box_[0],
        box_[1],
        box_[2].saturating_sub(box_[0]),
        box_[3].saturating_sub(box_[1])
    );
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [{} {} {} {}] /Length {} >>\nstream\n\
         {contents}\nendstream",
        box_[0],
        box_[1],
        box_[2],
        box_[3],
        contents.len().saturating_add(1)
    )
}

/// Writes object bodies numbered from 1 as a file with §7.5.4's table and a trailer.
fn assembled(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    // §7.5.4's table, written whole: the objects are numbered contiguously from 1, so one entry
    // per offset after the free head is the section the clause describes.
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

/// Rasterises the fixture under one policy.
fn drawn(appearances: WidgetAppearances) -> pdf_render::Raster {
    drawn_from(fixture(), appearances)
}

/// Rasterises one file's first page under one policy.
fn drawn_from(file: Vec<u8>, appearances: WidgetAppearances) -> pdf_render::Raster {
    let document = Document::open(file).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut view = ViewState::of(&document);
    assert_eq!(
        view.widget_appearances(),
        WidgetAppearances::Drawn,
        "§6.3.2.2's default is what a document opens in"
    );
    view.set_widget_appearances(appearances);
    let list = pdf_model::content::interpret_with(&document, &page, &view).display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported")
}

/// How many opaque pixels a user-space rectangle of the page holds.
///
/// The raster's rows run down from the top of a 100-point page, so a PDF y becomes `100 - y`.
fn ink(raster: &pdf_render::Raster, rect: [u32; 4]) -> usize {
    let (top, bottom) = (
        PAGE.1.saturating_sub(rect[3]),
        PAGE.1.saturating_sub(rect[1]),
    );
    (rect[0]..rect[2])
        .flat_map(|x| (top..bottom).map(move |y| (x, y)))
        .filter(|(x, y)| {
            let index = (y.saturating_mul(raster.width).saturating_add(*x) as usize)
                .saturating_mul(4)
                .saturating_add(3);
            raster.data.get(index).copied().unwrap_or_default() > 0
        })
        .count()
}

/// The text field's widget, which is the one a host is handed a control for.
const FIELD: [u32; 4] = [10, 10, 90, 30];
/// §12.5.6.10's square, which no toolkit has a widget for.
const MARKUP: [u32; 4] = [110, 10, 190, 30];
/// The widget §12.7.4.2 leaves outside the form.
const FIELDLESS: [u32; 4] = [10, 60, 90, 80];
/// The widget with no `/Rect`, placed by its appearance's own box.
const RECTLESS: [u32; 4] = [110, 60, 190, 80];

#[test]
fn a_delegated_page_loses_the_field_and_keeps_everything_else() {
    let before = drawn(WidgetAppearances::Drawn);
    let after = drawn(WidgetAppearances::Delegated);

    assert!(
        ink(&before, FIELD) > 0,
        "the field's own appearance is drawn when nobody has instructed otherwise"
    );
    assert_eq!(
        ink(&after, FIELD),
        0,
        "§6.3.2.2's instruction takes the field's picture off the page"
    );

    // The other three, which no host was handed a control for. A rule that suppressed by
    // `/Subtype` alone would empty two of these.
    for (name, rect) in [
        ("the markup", MARKUP),
        ("the fieldless widget", FIELDLESS),
        ("the widget with no /Rect", RECTLESS),
    ] {
        assert_eq!(
            ink(&before, rect),
            ink(&after, rect),
            "{name} is drawn either way, and by the same pixels"
        );
        assert!(ink(&after, rect) > 0, "{name} is drawn at all");
    }
}

#[test]
fn only_the_widgets_a_host_was_told_about_are_delegated() {
    let document = Document::open(fixture()).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let view = ViewState::of(&document);

    let told: std::collections::BTreeSet<_> = pdf_model::form::fields(&document, &page, &view)
        .iter()
        .filter(|field| field.control.is_delegable())
        .flat_map(|field| field.widgets.iter())
        .map(|widget| widget.annotation)
        .collect();
    let delegated = pdf_model::form::delegated_widgets(&document, &page, &view);
    assert_eq!(
        delegated, told,
        "what leaves the page is exactly what `Query::Fields` handed over"
    );
    assert_eq!(
        delegated.len(),
        1,
        "the fixture has four annotations, three of which no control replaces: {delegated:?}"
    );
    assert!(
        delegated.iter().all(|id| id.number == 5),
        "and the one is the text field's widget: {delegated:?}"
    );
}

/// The readback follows the picture, which is not obvious and is the right answer.
///
/// §12.5.6.19 makes a widget's appearance the field's, so a page drawn without it reads back
/// without the value in it — and a host that drew the control has the characters in its own
/// control, where the platform's own selection reaches them. A readback that still named text
/// nobody can see would put a selection over a rectangle with nothing in it.
#[test]
fn a_delegated_field_leaves_the_readback_with_the_page() {
    let document = Document::open(fixture()).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut view = ViewState::of(&document);
    let before = pdf_model::content::interpret_with(&document, &page, &view);
    view.set_widget_appearances(WidgetAppearances::Delegated);
    let after = pdf_model::content::interpret_with(&document, &page, &view);

    assert_eq!(
        before.text, after.text,
        "this fixture's appearances draw no glyphs, so neither reading names any text"
    );
    assert!(
        after.display_list.commands().len() < before.display_list.commands().len(),
        "and the list is shorter by what the widget drew: {} against {}",
        after.display_list.commands().len(),
        before.display_list.commands().len()
    );
}

/// Four fields, of which only the one whose value a toolkit control shows is delegated.
///
/// Every widget states an appearance filling its `/Rect` in the one colour, so the question is
/// only which rectangles still hold ink under [`WidgetAppearances::Delegated`].
fn valueless_fields() -> Vec<u8> {
    let (width, height) = PAGE;
    let wide = [0, 0, 80, 20];
    let appearance = filled(wide, "0 0 1 rg");
    let widget = |kind: &str, name: &str, rect: [u32; 4], ap: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget {kind} /T ({name}) /Rect [{} {} {} {}] /F 4 \
             /AP << /N {ap} 0 R >> >>",
            rect[0], rect[1], rect[2], rect[3]
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R 8 0 R] \
         >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R 6 0 R 7 0 R 8 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n{}\nendobj\n\
         6 0 obj\n{}\nendobj\n\
         7 0 obj\n{}\nendobj\n\
         8 0 obj\n{}\nendobj\n\
         9 0 obj\n{appearance}\nendobj\n",
        widget("/FT /Tx", "typed", FIELD, 9),
        widget("/FT /Btn /Ff 65536", "pressed", MARKUP, 9),
        widget("/FT /Sig", "signed", FIELDLESS, 9),
        widget("", "unstated", RECTLESS, 9),
    );
    assembled(&body)
}

/// ISO 32000-2 §12.7.5.2.2's push-button, §12.7.5.5's signature and a field with no `/FT` keep
/// their appearance under a host's instruction, because no control a host places replaces it.
///
/// §6.3.2.2's "unless otherwise instructed" is an instruction about the appearances a host draws
/// itself, and a host draws no push-button: the producer's `/AP` is the only picture it has
/// (ADR 1357). A rule that delegated every field's widget would empty all four rectangles.
#[test]
fn a_field_with_no_value_a_control_shows_keeps_its_appearance() {
    let before = drawn_from(valueless_fields(), WidgetAppearances::Drawn);
    let after = drawn_from(valueless_fields(), WidgetAppearances::Delegated);
    assert!(
        ink(&before, FIELD) > 0,
        "the text field is drawn by default"
    );
    assert_eq!(
        ink(&after, FIELD),
        0,
        "and a host that places an entry draws it instead"
    );
    for (name, rect) in [
        ("the push-button", MARKUP),
        ("the signature", FIELDLESS),
        ("the field stating no /FT", RECTLESS),
    ] {
        assert!(ink(&before, rect) > 0, "{name} is drawn by default");
        assert_eq!(
            ink(&before, rect),
            ink(&after, rect),
            "{name} keeps its own appearance under a host's instruction"
        );
    }
}

/// A page turned by `/Rotate` with a text field holding words, one holding none and a check box, each
/// turned against the page by Table 192's `/R`.
fn turned_page(rotate: i32, against: i32) -> Vec<u8> {
    let widget = format!("/Type /Annot /Subtype /Widget /F 4 /MK << /R {against} >>");
    assembled(&format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Rotate {rotate} \
         /Annots [4 0 R 5 0 R 6 0 R] >>\nendobj\n\
         4 0 obj\n<< {widget} /FT /Tx /T (held) /V (words) /Rect [10 10 90 30] >>\nendobj\n\
         5 0 obj\n<< {widget} /FT /Tx /T (empty) /Rect [10 40 90 60] >>\nendobj\n\
         6 0 obj\n<< {widget} /FT /Btn /T (box) /Rect [10 70 30 90] >>\nendobj\n"
    ))
}

/// A toolkit's control writes upright, so a widget whose words lie turned stays the page's (ADR
/// 11251). ISO 32000-2 §7.7.3.3 turns the page by `/Rotate` "clockwise" and Table 192's `/R` turns the
/// widget "counterclockwise relative to the page", so equal turns stand upright.
#[test]
fn words_that_lie_turned_stay_on_the_page() {
    for (rotate, against, turned) in [
        (0, 0, false),
        (90, 0, true),
        (180, 0, true),
        (270, 0, true),
        (0, 90, true),
        (90, 90, false),
        (270, 270, false),
        (270, -90, false),
        (90, 270, true),
    ] {
        let document = Document::open(turned_page(rotate, against)).expect("a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let view = ViewState::of(&document);
        let delegated: Vec<u32> = pdf_model::form::delegated_widgets(&document, &page, &view)
            .iter()
            .map(|id| id.number)
            .collect();
        let expected: &[u32] = if turned { &[5, 6] } else { &[4, 5, 6] };
        assert_eq!(delegated, expected, "/Rotate {rotate}, /R {against}");
    }
}

/// Check boxes and radio buttons the file gives no look, on and off, one beside another, and one
/// that has a border of its own; a text field with nothing in it is at the end.
fn lookless_buttons() -> Vec<u8> {
    const RADIO: u32 = 1 << 15;
    let widget = |number: u32, rect: [u32; 4], entries: &str| {
        format!(
            "{number} 0 obj\n<< /Type /Annot /Subtype /Widget /T (f{number}) /F 4 \
             /Rect [{} {} {} {}] {entries} >>\nendobj\n",
            rect[0], rect[1], rect[2], rect[3]
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields \
         [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R 8 0 R 9 0 R] >>\nendobj\n{}{}{}{}{}{}",
        PAGE.0,
        PAGE.1,
        widget(4, UNTICKED, "/FT /Btn"),
        widget(5, TICKED, "/FT /Btn /V /Yes /AS /Yes"),
        widget(6, RADIO_OFF, &format!("/FT /Btn /Ff {RADIO}")),
        widget(7, RADIO_ON, &format!("/FT /Btn /Ff {RADIO} /V /a /AS /a")),
        widget(8, BORDERED, "/FT /Btn /MK << /BC [1 0 0] >>"),
        widget(9, EMPTY_TEXT, "/FT /Tx"),
    );
    assembled(&body)
}

/// The widgets of [`lookless_buttons`].
const UNTICKED: [u32; 4] = [10, 10, 30, 30];
const TICKED: [u32; 4] = [40, 10, 60, 30];
const RADIO_OFF: [u32; 4] = [70, 10, 90, 30];
const RADIO_ON: [u32; 4] = [100, 10, 120, 30];
const BORDERED: [u32; 4] = [130, 10, 150, 30];
const EMPTY_TEXT: [u32; 4] = [10, 60, 90, 80];

/// ADR 11363: §12.7.5.2.3 has a button's states drawn from streams the file states, and a page a
/// person fills in at a window with no controls of its own shows one where there are none, so that
/// it can be seen before it is pressed. Nobody else's page gains a mark, and no other field does.
#[test]
fn a_button_with_no_look_is_seen_where_the_page_is_the_form() {
    let plain = drawn_from(lookless_buttons(), WidgetAppearances::Drawn);
    let operated = drawn_from(lookless_buttons(), WidgetAppearances::Operated);
    for rect in [UNTICKED, TICKED, RADIO_OFF, RADIO_ON] {
        assert_eq!(ink(&plain, rect), 0, "{rect:?} as the file states it");
        assert!(ink(&operated, rect) > 40, "{rect:?} as a person sees it");
    }
    assert!(ink(&operated, TICKED) > ink(&operated, UNTICKED));
    assert!(ink(&operated, RADIO_ON) > ink(&operated, RADIO_OFF));
    for rect in [BORDERED, EMPTY_TEXT] {
        assert_eq!(
            ink(&plain, rect),
            ink(&operated, rect),
            "{rect:?} is shown by the file, or is no button"
        );
    }
    assert!(ink(&plain, BORDERED) > 0);
}

/// The box is the screen's: a printed sheet says what the file says (ADR 11363).
#[test]
fn a_printed_page_has_no_box_the_file_does_not_state() {
    let document = Document::open(lookless_buttons()).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let commands = |appearances, purpose| {
        let mut view = ViewState::of(&document);
        view.set_widget_appearances(appearances);
        view.set_purpose(purpose);
        pdf_model::content::interpret_with(&document, &page, &view)
            .display_list
            .commands()
            .len()
    };
    for purpose in [
        pdf_model::optional_content::Purpose::Print,
        pdf_model::optional_content::Purpose::Export,
    ] {
        assert_eq!(
            commands(WidgetAppearances::Operated, purpose),
            commands(WidgetAppearances::Drawn, purpose)
        );
    }
    let screen = pdf_model::optional_content::Purpose::View;
    assert!(
        commands(WidgetAppearances::Operated, screen) > commands(WidgetAppearances::Drawn, screen)
    );
}
