//! ADR 4340's second check: hand-built forms, printed through `Query::PrintPage`, each holding
//! what the clauses say a printed field shows.
//!
//! The defect is the owner's (`doc/rfc/0017` §0): a viewer that printed a form with its fields
//! empty. pdfium issue 932, "Filled forms are printed blank", is the record of it, and
//! [`pdfium_932s_shape_a_filled_form_prints_every_value`] is that shape. Every other test is one
//! row of ADR 4340's list. Each asserts the first check — every field holding a value has its
//! characters on the printed page, read from what its widget's appearance painted
//! (`pdf_model::printed`) — and the sentences the job says, by name.
//!
//! The expected value of each comes from the clause its comment names and from nothing else: a
//! field prints what §12.7.4.3 lays out of its value, through the widget Table 167 prints.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing, and the object numbers below are the small integers this \
              file wrote"
)]

use std::fmt::Write as _;

use pdf_model::printed::{FieldOnPaper, Verdict};
use pdf_model::view::{Entered, WidgetAppearances};
use pdf_render::Rasterizer;
use print_job::job::{Decision, Level, Loss, Mode, decide};
use render_cpu::CpuRasterizer;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, PrintPage, Printing, Query, Rendered, Sheet, Viewer,
};

/// The document every test here opens.
const DOCUMENT: DocumentId = DocumentId(1);

/// Table 221's bit 1 of `/F`, Table 167's Print flag: what every widget below sets unless the row
/// it tests is the flag.
const PRINT: u32 = 4;

/// A one-page form whose fields and annotations are the caller's.
///
/// Objects 1 to 5 are the catalog, the page tree, the page, the field font and the page's empty
/// content stream, so every glyph on the printed page is an annotation's. `objects` are numbered
/// from 6 in the order given; `fields` is the `/AcroForm`'s `/Fields`, `annots` the page's
/// `/Annots`, and `acroform` anything more the form dictionary states (Table 224's
/// `/NeedAppearances` where a row is about it).
fn form(acroform: &str, fields: &str, annots: &str, objects: &[String]) -> Vec<u8> {
    let mut all = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{fields}] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> {acroform} >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> \
             /Contents 5 0 R /Annots [{annots}] >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        stream("", ""),
    ];
    all.extend_from_slice(objects);
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in all.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref = out.len();
    let size = all.len() + 1;
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A stream object with the dictionary entries `entries` and the content `content`.
fn stream(entries: &str, content: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// A form `XObject` appearance of a 180 × 30 widget, with the field font in its resources.
fn appearance(content: &str) -> String {
    stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 180 30] \
         /Resources << /Font << /Helv 4 0 R >> >>",
        content,
    )
}

/// A merged text field and widget (§12.7.4.1) at the top of the page, with `/F` 4 and `more`.
fn text_field(name: &str, more: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /F {PRINT} \
         /Rect [20 240 200 270] /P 3 0 R /DA (/Helv 12 Tf 0 g) {more} >>"
    )
}

/// A viewer with `bytes` open, its first page drawn, the edits made, and a print job started.
fn printing(bytes: Vec<u8>, edits: Vec<Edit>) -> Viewer {
    printing_under(bytes, edits, WidgetAppearances::Drawn)
}

/// [`printing`] in a window whose host has said who draws its form widgets on the screen.
fn printing_under(bytes: Vec<u8>, edits: Vec<Edit>, widgets: WidgetAppearances) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let events: Vec<Event> = viewer.handle(Command::Delegate(widgets)).collect();
    settle(&mut viewer, events);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    settle(&mut viewer, events);
    for edit in edits {
        let events: Vec<Event> = viewer.handle(Command::Edit(edit)).collect();
        settle(&mut viewer, events);
    }
    let events: Vec<Event> = viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: Some([0.0, 0.0, 595.0, 842.0]),
            scale: 300.0 / 72.0,
            page_scale: 1.0,
        })))
        .collect();
    settle(&mut viewer, events);
    viewer
}

/// Answers whatever renders the events asked for, so that the viewer holds a frame.
fn settle(viewer: &mut Viewer, events: Vec<Event>) {
    for event in events {
        let Event::NeedsRender(request) = event else {
            continue;
        };
        let raster = CpuRasterizer::new()
            .rasterize(&request.list, request.target)
            .expect("the CPU backend draws this page");
        let more: Vec<Event> = viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Raster(raster),
            })
            .collect();
        settle(viewer, more);
    }
}

/// Page one of the job.
fn page_one(viewer: &Viewer) -> Box<PrintPage> {
    match viewer.query(Query::PrintPage(0)) {
        Answer::PrintPage(page) => page,
        _ => panic!("a job is running, so page one prints"),
    }
}

/// Page one of `bytes`, printed after `edits`, and held to check 3's read-back half.
fn printed(bytes: Vec<u8>, edits: Vec<Edit>) -> Box<PrintPage> {
    let page = page_one(&printing(bytes, edits));
    read_back(&page);
    page
}

/// ADR 4428 point 1: the page written as an XPS package, read back and drawn, is the oracle's page
/// within `print_job::check`'s derived bound of one level a channel, and every mark the oracle drew
/// is on it. The page's glyphs are glyph runs over fonts rebuilt from their outlines (ADR 4422), so
/// check 1 runs on the read-back too: every field's text is read out of the package's runs inside
/// its widget's box and is what the print display list held there.
fn read_back(page: &PrintPage) {
    let target = page
        .target
        .expect("a 300 × 300 page fits the job's resolution");
    let written = print_job::xps::write(
        &[print_job::xps::PageToWrite {
            list: &page.list,
            target,
            glyphs: &page.glyphs,
            tiled_fills: &page.tiled_fills,
            images: &[],
            colours: &[],
        }],
        &print_job::ticket::Ticket::default(),
        &print_job::xps::Options::default(),
    )
    .expect("the page writes as XPS");
    assert!(
        written.fallbacks.is_empty(),
        "a form's page is exact rows only: {:?}",
        written.fallbacks
    );
    assert_eq!(
        written.glyphs.as_paths,
        [],
        "every glyph of a form's page is a glyph of a run"
    );
    assert_eq!(written.glyphs.in_runs, page.glyphs.len());
    let read = print_job::xps::read_pages(&written.package, &print_job::xps::Limits::default())
        .expect("the package reads back");
    let compared =
        print_job::check::read_back(&page.list, &read[0].list, target).expect("both pages draw");
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
    let texts: Vec<print_job::check::FieldText<'_>> = page
        .fields
        .iter()
        .filter(|field| field.is_text)
        .map(|field| print_job::check::FieldText {
            name: &field.field,
            printed: &field.printed,
            area: field.area,
        })
        .collect();
    assert_eq!(
        print_job::check::text_kept(&read[0].glyphs, &texts),
        [],
        "check 1 on the read-back"
    );
}

/// The one field on the page, which must have been checked.
fn only(page: &PrintPage) -> &FieldOnPaper {
    assert_eq!(
        page.fields.len(),
        1,
        "one field holds a value: {:?}",
        page.fields
    );
    &page.fields[0]
}

/// The page's sentences that name `needle`.
fn saying<'a>(page: &'a PrintPage, needle: &str) -> Vec<&'a String> {
    page.reports
        .iter()
        .filter(|report| report.contains(needle))
        .collect()
}

/// Asserts the field printed its value with nothing said about it.
fn prints_value(page: &PrintPage, value: &str) {
    let field = only(page);
    assert_eq!(field.verdict, Verdict::Printed, "{field:?}");
    assert_eq!(field.expected, value);
    assert!(
        saying(page, "field ").is_empty(),
        "a field printed with its value is not said: {:?}",
        page.reports
    );
}

/// ISO 32000-2 §12.7.4.3: a field whose widget states no `/AP` has its appearance constructed,
/// since "the PDF processor shall construct an appearance stream dynamically at rendering time"
/// for variable text; and §12.5.5 draws that appearance on paper as on the screen.
#[test]
fn a_text_field_with_a_value_and_no_appearance_prints_its_value() {
    let page = printed(
        form("", "6 0 R", "6 0 R", &[text_field("name", "/V (Jane Doe)")]),
        Vec::new(),
    );
    prints_value(&page, "Jane Doe");
    assert_eq!(page.fields[0].printed.replace(' ', ""), "JaneDoe");
}

/// ISO 32000-2 §12.7.3, Table 224's `NeedAppearances`: "A flag specifying whether to construct
/// appearance streams and appearance dictionaries for all widget annotations in the document";
/// with it set, the stored stream showing `Old` is set aside and `/V` is what prints.
#[test]
fn need_appearances_over_a_stale_appearance_prints_the_value() {
    let page = printed(
        form(
            "/NeedAppearances true",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (New) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT /Helv 12 Tf 2 10 Td (Old) Tj ET EMC"),
            ],
        ),
        Vec::new(),
    );
    prints_value(&page, "New");
}

/// ISO 32000-2 §12.7.3, Table 224: "A PDF writer shall include this key, with a value of true ,
/// if it has not provided appearance streams for all visible widget annotations present in the
/// document." A stored `/V` whose stream is an empty `/Tx` sequence is a writer that owed the
/// flag: the field prints its value, and the job says the appearance was constructed (ADR 4338
/// point 3) with the object and the page.
#[test]
fn a_stored_value_over_an_empty_tx_sequence_is_repaired_and_named() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Filled) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC EMC"),
            ],
        ),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Printed, "{field:?}");
    assert_eq!(field.printed, "Filled");
    let said = saying(&page, "drawn from what is filled in");
    assert_eq!(said.len(), 1, "the repair is named: {:?}", page.reports);
    assert!(said[0].starts_with("page 1: "), "{}", said[0]);
    assert!(said[0].contains("(object 6)"), "{}", said[0]);
}

/// ADR 4338 point 1 and §12.7.4.3's "construct an appearance stream dynamically": the value a
/// person typed and has not saved is the field's value, and the paper shows it rather than the
/// stored `/V` and the stored stream that matches it.
#[test]
fn a_value_typed_and_not_saved_is_the_one_printed() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Before) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT /Helv 12 Tf 2 10 Td (Before) Tj ET EMC"),
            ],
        ),
        vec![Edit::SetField {
            field: "name".into(),
            value: Entered::Text("After".to_owned()),
        }],
    );
    prints_value(&page, "After");
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 25, `Comb`: the field "shall be automatically divided
/// into as many equally spaced positions, or combs , as the value of `MaxLen` , and the text is
/// laid out into those combs" — every character, one to a cell.
#[test]
fn a_comb_field_prints_every_character() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[text_field("code", "/Ff 16777216 /MaxLen 6 /V (123456)")],
        ),
        Vec::new(),
    );
    prints_value(&page, "123456");
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 13, `Multiline`: "the field may contain multiple lines of
/// text"; a value longer than the widget is wide wraps, and every word prints.
#[test]
fn a_multiline_field_prints_every_word() {
    let value = "one two three four five six seven eight";
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (notes) /F {PRINT} /Ff 4096 \
                 /Rect [20 150 120 270] /P 3 0 R /DA (/Helv 10 Tf 0 g) /V ({value}) >>"
            )],
        ),
        Vec::new(),
    );
    prints_value(&page, value);
}

/// ISO 32000-2 §12.7.5.3, Table 231 bit 14, `Password`: "Characters typed from the keyboard
/// shall instead be echoed in some unreadable form, such as asterisks or bullet characters" —
/// what prints is the echo, one per character, and never the characters.
#[test]
fn a_password_field_prints_its_echo_and_not_its_characters() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[text_field("secret", "/Ff 8192 /V (hunter2)")],
        ),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Printed, "{field:?}");
    assert_eq!(field.expected.chars().count(), 7);
    assert!(
        !field.printed.contains("hunter"),
        "the characters never reach paper"
    );
}

/// ISO 32000-2 §12.7.4.3, of a field with Table 231 bit 26 `RichText`: "the entire annotation
/// appearance shall be regenerated each time the value is changed" — and the text it shows is
/// the value's.
#[test]
fn a_rich_text_field_prints_its_value() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[text_field(
                "rich",
                "/Ff 33554432 /V (Bold words) \
                 /RV (<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>Bold words</p></body>)",
            )],
        ),
        Vec::new(),
    );
    prints_value(&page, "Bold words");
}

/// A choice field over `/Opt` (Alpha, Beta, Gamma) with the flags and value given.
fn choice(name: &str, flags: u32, value: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Ch /T ({name}) /F {PRINT} /Ff {flags} \
         /Rect [20 180 200 270] /P 3 0 R /DA (/Helv 12 Tf 0 g) \
         /Opt [(Alpha) (Beta) (Gamma)] /V ({value}) >>"
    )
}

/// ISO 32000-2 §12.7.5.4: a list box may show several options, and its `/V` names the one
/// chosen; the chosen option's text is on the printed page.
#[test]
fn a_list_box_prints_its_selection() {
    let page = printed(
        form("", "6 0 R", "6 0 R", &[choice("pick", 0, "Beta")]),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Printed, "{field:?}");
    assert!(field.printed.contains("Beta"), "{field:?}");
}

/// ISO 32000-2 §12.7.5.4, Table 233 bit 18, `Combo`: "the field is a combo box"; its one shown
/// item is the value, and the paper shows it — KDE bug 343834's shape, a choice field's value
/// missing from print.
#[test]
fn a_combo_box_prints_its_selection() {
    let page = printed(
        form("", "6 0 R", "6 0 R", &[choice("pick", 131_072, "Gamma")]),
        Vec::new(),
    );
    prints_value(&page, "Gamma");
}

/// ISO 32000-2 §6.3.2.2's "unless otherwise instructed" is a host drawing a field in a control of
/// its own on the screen, as `quorra-gtk` and `quorra-qt` do; a sheet of paper has no control, so
/// the printed page draws the widget's appearance whoever draws it on the screen (§12.5.3's Table
/// 167 Print flag, §12.7.4.3), and the value is on paper — pdfium issue 932's shape in a
/// delegating window (ADR 4790).
#[test]
fn a_window_drawing_its_fields_in_controls_prints_their_values() {
    let viewer = printing_under(
        form("", "6 0 R", "6 0 R", &[text_field("name", "/V (Jane Doe)")]),
        Vec::new(),
        WidgetAppearances::Delegated,
    );
    let page = page_one(&viewer);
    read_back(&page);
    prints_value(&page, "Jane Doe");
}

/// ISO 32000-2 §12.7.5.4: an `/Opt` element may be a pair of an export value and a name, and `/V`
/// "is a text string representing the selected item, as given in the field dictionary's Opt
/// array", and "\[f]or items represented in the Opt array by a two-element array, the name string
/// is the second of the two array elements". So a combo box of pairs holds the chosen name, and the
/// paper shows that name and not the export value beside it.
#[test]
fn a_combo_box_of_export_pairs_prints_the_name_it_shows() {
    let field = "<< /Type /Annot /Subtype /Widget /FT /Ch /T (pick) /F 4 /Ff 131072 \
                 /Rect [20 180 200 270] /P 3 0 R /DA (/Helv 12 Tf 0 g) \
                 /Opt [[(a) (Alpha)] [(g) (Gamma)]] /V (Gamma) >>";
    let page = printed(form("", "6 0 R", "6 0 R", &[field.to_owned()]), Vec::new());
    let checked = only(&page);
    assert_eq!(checked.verdict, Verdict::Printed, "{checked:?}");
    assert_eq!(checked.printed.replace(' ', ""), "Gamma");
}

/// A check box whose on state `/Yes` fills a square and whose `/Off` draws nothing.
fn check_box(state: &str) -> Vec<u8> {
    form(
        "",
        "6 0 R",
        "6 0 R",
        &[
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F {PRINT} \
                 /Rect [20 240 50 270] /P 3 0 R /V /{state} /AS /{state} \
                 /AP << /N << /Yes 7 0 R /Off 8 0 R >> >> >>"
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 30 30]",
                "5 5 20 20 re f",
            ),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 30 30]", ""),
        ],
    )
}

/// ISO 32000-2 §12.7.5.2.3: a check box's states are "defined by an appearance stream in the
/// appearance dictionary of the field's widget annotation", and Table 166's `/AS` "selects the
/// applicable appearance stream". The `/Yes` state prints its mark and `/Off` prints none. A
/// button holds no text, so the first check reads which state's stream was drawn (ADR 4340
/// point 1: "the appearance state `/V` names for a button").
#[test]
fn a_check_box_prints_the_state_its_value_names() {
    let on = printed(check_box("Yes"), Vec::new());
    let off = printed(check_box("Off"), Vec::new());
    let checked = only(&on);
    assert_eq!(checked.verdict, Verdict::Printed, "{checked:?}");
    assert_eq!(
        (checked.expected.as_str(), checked.printed.as_str()),
        ("Yes", "Yes")
    );
    let unchecked = only(&off);
    assert_eq!(unchecked.verdict, Verdict::Printed, "{unchecked:?}");
    assert_eq!(unchecked.expected, "Off");
    assert!(saying(&on, "field ").is_empty() && saying(&off, "field ").is_empty());
    assert_eq!(on.list.commands().len(), 1, "the on state's square");
    assert_eq!(off.list.commands().len(), 0, "the off state draws nothing");
}

/// ISO 32000-2 §12.5.5: an appearance subdictionary maps each state to "a single appearance
/// stream", and §12.7.5.2.3 makes the on state's stream the checked box. A box whose `/V` names
/// `/Yes` while `/Yes` names no stream (a reference to an object the file does not hold, which
/// §7.3.10 reads as null) has nothing on paper for its value: the check finds it missing and the
/// job names the field with its object and page, the paper's version of pdfium issue 932.
#[test]
fn a_check_box_whose_on_state_has_no_stream_is_named() {
    let bytes = form(
        "",
        "6 0 R",
        "6 0 R",
        &[
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /F {PRINT} \
                 /Rect [20 240 50 270] /P 3 0 R /V /Yes /AS /Yes \
                 /AP << /N << /Yes 99 0 R /Off 7 0 R >> >> >>"
            ),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 30 30]", ""),
        ],
    );
    let page = printed(bytes, Vec::new());
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Missing, "{field:?}");
    assert!(field.is_loss());
    assert_eq!(
        saying(&page, "field \"agree\" (object 6, page 1)").len(),
        1,
        "{:?}",
        page.reports
    );
}

/// ISO 32000-2 §12.7.5.2.4: "The parent field's V entry holds a name object corresponding to
/// the appearance state of whichever child field is currently in the on state". `/V /B` prints
/// the second kid's mark, at the second kid's place, and only it.
#[test]
fn a_radio_group_prints_the_kid_its_value_names() {
    let kid = |state: &str, left: u32, on_stream: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F {PRINT} \
             /Rect [{left} 240 {} 270] /P 3 0 R /AS /{} \
             /AP << /N << /{state} {on_stream} 0 R /Off 10 0 R >> >> >>",
            left + 30,
            if state == "B" { "B" } else { "Off" }
        )
    };
    let page = printed(
        form(
            "",
            "6 0 R",
            "7 0 R 8 0 R",
            &[
                "<< /FT /Btn /T (choice) /Ff 49152 /V /B /Kids [7 0 R 8 0 R] >>".to_owned(),
                kid("A", 20, 9),
                kid("B", 100, 9),
                stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 30 30]",
                    "5 5 20 20 re f",
                ),
                stream("/Type /XObject /Subtype /Form /BBox [0 0 30 30]", ""),
            ],
        ),
        Vec::new(),
    );
    let states: Vec<(&str, &str, Verdict)> = page
        .fields
        .iter()
        .map(|field| {
            (
                field.expected.as_str(),
                field.printed.as_str(),
                field.verdict,
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            ("Off", "Off", Verdict::Printed),
            ("B", "B", Verdict::Printed)
        ],
        "each kid is checked against the state its value gives it"
    );
    assert_eq!(page.list.commands().len(), 1, "one kid is on");
}

/// ISO 32000-2 §12.5.3, Table 167, under the print intent: Print set prints, Print clear does not
/// ("If clear, never print the annotation, regardless of whether it is rendered on the screen"),
/// Hidden does not ("do not render the annotation or allow it to interact with the user"), and
/// `NoView` does ("do not display the annotation on the screen"). Bit 3's third sentence is the fifth row: "If the annotation does not contain
/// any appearance streams this flag shall be ignored", so a widget with no `/AP` and Print clear
/// is constructed and prints. The first check asks only the widgets that print, so only those
/// carry a verdict, and each of those has its value.
#[test]
fn table_167_decides_which_widgets_the_check_asks() {
    let rows: [(u32, bool, bool); 5] = [
        (4, true, true),
        (0, true, false),
        (2 | 4, true, false),
        (32 | 4, true, true),
        (0, false, true),
    ];
    for (flags, stored, prints) in rows {
        let entry = if stored { "/AP << /N 7 0 R >>" } else { "" };
        let page = printed(
            form(
                "",
                "6 0 R",
                "6 0 R",
                &[
                    format!(
                        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (row) /F {flags} \
                         /Rect [20 240 200 270] /P 3 0 R /DA (/Helv 12 Tf 0 g) /V (Shown) \
                         {entry} >>"
                    ),
                    appearance("/Tx BMC BT /Helv 12 Tf 2 10 Td (Shown) Tj ET EMC"),
                ],
            ),
            Vec::new(),
        );
        if prints {
            prints_value(&page, "Shown");
        } else {
            assert!(page.fields.is_empty(), "/F {flags} does not print");
            assert!(page.list.commands().is_empty(), "/F {flags} leaves no mark");
        }
    }
}

/// ISO 32000-2 §12.5.5 makes each appearance a form `XObject` a processor draws, and Table 166 makes
/// `/AP` the place it is; a stamp with none and no construction this program makes is refused,
/// and the sentence names the page and the object (ADR 4337).
#[test]
fn an_annotation_with_no_appearance_is_named_by_page_and_object() {
    let page = printed(
        form(
            "",
            "",
            "6 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Stamp /F {PRINT} /Rect [20 20 120 60] /Name /Draft >>"
            )],
        ),
        Vec::new(),
    );
    let said = saying(&page, "(object 6)");
    assert_eq!(said.len(), 1, "{:?}", page.reports);
    assert!(said[0].starts_with("page 1: "), "{}", said[0]);
}

/// ISO 32000-2 §12.5.5: the appearance stream is what is rendered — an appearance showing
/// text that is not the value is drawn as the file states it, and the job names the field, what
/// it shows and the value (ADR 4338 point 5).
#[test]
fn an_appearance_showing_other_text_is_named() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Value) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT /Helv 12 Tf 2 10 Td (Other) Tj ET EMC"),
            ],
        ),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Different, "{field:?}");
    assert_eq!(field.printed, "Other");
    let said = saying(&page, "field \"name\" (object 6, page 1)");
    assert_eq!(said.len(), 1, "{:?}", page.reports);
    assert!(said[0].contains("\"Value\""), "{}", said[0]);
}

/// ISO 32000-2 §9.3.6, Table 104's rendering mode 3: "Neither fill nor stroke text (invisible)".
/// An appearance that shows the value invisibly has glyphs for a reader to select and no ink on
/// paper, so the check finds the field missing and the job names it — the case a readback alone
/// would pass.
#[test]
fn a_value_shown_invisibly_is_found_missing() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Ghost) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT 3 Tr /Helv 12 Tf 2 10 Td (Ghost) Tj ET EMC"),
            ],
        ),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Missing, "{field:?}");
    assert!(field.is_loss());
    let said = saying(&page, "would print without its value");
    assert_eq!(said.len(), 1, "{:?}", page.reports);
    assert!(said[0].contains("(object 6, page 1)"), "{}", said[0]);
}

/// ISO 32000-2 §8.10.2: a form's `/BBox` clips its content, so a value the appearance placed
/// outside its box is not on the paper. The check reads the glyphs inside the clip and finds
/// none.
#[test]
fn a_value_placed_outside_the_appearance_box_is_found_missing() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Away) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT /Helv 12 Tf 400 10 Td (Away) Tj ET EMC"),
            ],
        ),
        Vec::new(),
    );
    let field = only(&page);
    assert_eq!(field.verdict, Verdict::Missing, "{field:?}");
}

/// pdfium issue 932, "Filled forms are printed blank": a one-page form whose filled fields are
/// widgets, each with the appearance its writer stored, printed. Every value is on the paper —
/// §12.5.3 prints a widget whose Print flag is set, and §12.5.5 draws its appearance — and the
/// job says nothing about any of them.
#[test]
fn pdfium_932s_shape_a_filled_form_prints_every_value() {
    let widget = |name: &str, bottom: u32, value: &str, stream: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /F {PRINT} \
             /Rect [20 {bottom} 200 {}] /P 3 0 R /DA (/Helv 12 Tf 0 g) /V ({value}) \
             /AP << /N {stream} 0 R >> >>",
            bottom + 30
        )
    };
    let shown = |value: &str| {
        appearance(&format!(
            "/Tx BMC BT /Helv 12 Tf 2 10 Td ({value}) Tj ET EMC"
        ))
    };
    let page = printed(
        form(
            "",
            "6 0 R 7 0 R 8 0 R",
            "6 0 R 7 0 R 8 0 R",
            &[
                widget("first", 240, "Ada", 9),
                widget("last", 200, "Lovelace", 10),
                widget("city", 160, "London", 11),
                shown("Ada"),
                shown("Lovelace"),
                shown("London"),
            ],
        ),
        Vec::new(),
    );
    let mut values: Vec<(String, &str, Verdict)> = page
        .fields
        .iter()
        .map(|field| {
            (
                field.field.to_string(),
                field.printed.as_str(),
                field.verdict,
            )
        })
        .collect();
    values.sort_unstable_by(|(left, _, _), (right, _, _)| left.cmp(right));
    assert_eq!(
        values,
        [
            ("city".to_owned(), "London", Verdict::Printed),
            ("first".to_owned(), "Ada", Verdict::Printed),
            ("last".to_owned(), "Lovelace", Verdict::Printed),
        ]
    );
    assert!(saying(&page, "field ").is_empty(), "{:?}", page.reports);
}

/// ADR 4337 point 5's losses of a printed page, as a job asks for them.
fn losses(page: &PrintPage) -> Vec<Loss> {
    page.losses()
        .into_iter()
        .map(|sentence| Loss {
            page: page.page,
            sentence,
        })
        .collect()
}

/// ADR 4337 point 5: a silent job — nobody to ask — refuses a page missing an annotation Table 167
/// prints, by default, and names it; a level the reader states prints it and says so.
#[test]
fn a_silent_job_refuses_an_annotation_it_cannot_draw_unless_told_otherwise() {
    let page = printed(
        form(
            "",
            "",
            "6 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Stamp /F {PRINT} /Rect [20 20 120 60] /Name /Draft >>"
            )],
        ),
        Vec::new(),
    );
    let lost = losses(&page);
    assert_eq!(lost.len(), 1, "{:?}", page.reports);
    assert!(
        lost[0]
            .sentence
            .contains("page 1: a note or mark (object 6)"),
        "{lost:?}"
    );
    assert_eq!(
        decide(lost.clone(), None, Mode::Silent),
        Decision::Refuse(lost.clone())
    );
    assert_eq!(
        decide(lost.clone(), Some(Level::Warn), Mode::Silent),
        Decision::Print {
            said: lost,
            warned: true
        }
    );
}

/// ADR 4337 point 5 over ADR 4340's first check: a field whose appearance shows other text than
/// its value (§12.5.5) is a loss, and a silent job refuses it by default.
#[test]
fn a_silent_job_refuses_a_field_the_first_check_did_not_find() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[
                text_field("name", "/V (Value) /AP << /N 7 0 R >>"),
                appearance("/Tx BMC BT /Helv 12 Tf 2 10 Td (Other) Tj ET EMC"),
            ],
        ),
        Vec::new(),
    );
    let lost = losses(&page);
    assert_eq!(lost.len(), 1, "{:?}", page.reports);
    assert!(
        lost[0]
            .sentence
            .contains("field \"name\" (object 6, page 1)"),
        "{lost:?}"
    );
    assert_eq!(
        decide(lost.clone(), None, Mode::Silent),
        Decision::Refuse(lost)
    );
}

/// A page whose every field printed with its value has no loss, and a silent job prints it.
#[test]
fn a_silent_job_prints_a_page_with_no_loss() {
    let page = printed(
        form("", "6 0 R", "6 0 R", &[text_field("name", "/V (Jane Doe)")]),
        Vec::new(),
    );
    assert_eq!(
        decide(losses(&page), None, Mode::Silent),
        Decision::Print {
            said: Vec::new(),
            warned: false
        }
    );
}

/// Every glyph the page paints, in drawing order: the text paper carries.
fn printed_text(page: &PrintPage) -> String {
    page.glyphs
        .iter()
        .map(|glyph| glyph.text.as_str())
        .collect()
}

/// A viewer with `bytes` open and its first page drawn, before any print.
fn opened(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    settle(&mut viewer, events);
    viewer
}

/// [`opened`]'s viewer with a print job started on it, and page one of the job.
fn printed_from(mut viewer: Viewer) -> Box<PrintPage> {
    let events: Vec<Event> = viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: Some([0.0, 0.0, 595.0, 842.0]),
            scale: 300.0 / 72.0,
            page_scale: 1.0,
        })))
        .collect();
    settle(&mut viewer, events);
    page_one(&viewer)
}

/// ISO 32000-2 §12.5.6.6: a free text annotation "displays text directly on the page", and one the
/// reader adds is the reader's mark, written with an appearance (§12.5.5) that paper draws as the
/// screen does: its text is among the printed page's glyphs and nothing is named lost.
#[test]
fn a_free_text_the_reader_adds_prints_its_text() {
    let mut viewer = opened(form("", "", "", &[]));
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the page on the screen has a geometry");
    };
    let corner = |across: f32, down: f32| {
        (
            geometry.origin.0 + geometry.page.width * across * geometry.scale,
            geometry.origin.1 + geometry.page.height * down * geometry.scale,
        )
    };
    let (from, to) = (corner(0.2, 0.45), corner(0.8, 0.55));
    let events: Vec<Event> = viewer
        .handle(Command::Edit(Edit::FreeText {
            from,
            to,
            colour: [1.0, 0.0, 0.0],
        }))
        .collect();
    settle(&mut viewer, events);
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    let Answer::FreeText { annotation, .. } = viewer.query(Query::FreeTextAt { at: middle }) else {
        panic!("the drag made an annotation under the point");
    };
    let events: Vec<Event> = viewer
        .handle(Command::Edit(Edit::SetFreeText {
            annotation,
            text: "Reviewed".to_owned(),
        }))
        .collect();
    settle(&mut viewer, events);
    let page = printed_from(viewer);
    assert!(
        printed_text(&page).contains("Reviewed"),
        "{:?}",
        printed_text(&page)
    );
    assert_eq!(page.losses(), Vec::<String>::new());
}

/// ISO 32000-2 §7.5.6: a value the reader typed is written by the save as an incremental update,
/// with the appearance §12.7.4.3 constructs; the saved file, opened afresh, prints that value from
/// its own bytes.
#[test]
fn a_field_filled_and_saved_prints_its_value_from_the_saved_file() {
    let mut viewer = opened(form("", "6 0 R", "6 0 R", &[text_field("name", "")]));
    let events: Vec<Event> = viewer
        .handle(Command::Edit(Edit::SetField {
            field: "name".into(),
            value: Entered::Text("Ada Lovelace".to_owned()),
        }))
        .collect();
    settle(&mut viewer, events);
    let saved = viewer
        .handle(Command::Save)
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        })
        .expect("the filled form is saved");
    prints_value(&printed(saved, Vec::new()), "Ada Lovelace");
}

/// ISO 32000-2 Table 227, bit 1 `ReadOnly`: "the user may not change the value of the field" — a
/// statement about editing, not about display, so the field's value prints; and the owner's
/// `on` default for changing it (A1156) touches only the edit.
#[test]
fn a_read_only_field_prints_its_value() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[text_field("name", "/Ff 1 /V (Fixed)")],
        ),
        Vec::new(),
    );
    prints_value(&page, "Fixed");
}

/// ISO 32000-2 Table 167, bit 8 `Locked`: "If set, do not allow the annotation to be deleted or
/// its properties (including position and size) to be modified by the user" — nothing about
/// rendering, so a locked widget with the Print flag prints its value as any other.
#[test]
fn a_locked_widget_prints_its_value() {
    let page = printed(
        form(
            "",
            "6 0 R",
            "6 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F {} /Rect [20 240 200 270] \
                 /P 3 0 R /DA (/Helv 12 Tf 0 g) /V (Kept) >>",
                PRINT | 128
            )],
        ),
        Vec::new(),
    );
    prints_value(&page, "Kept");
}

/// ISO 32000-2 §12.7.5.5: a signature field's widget is drawn by its appearance (§12.5.5), signed
/// or not — the appearance's text is on paper — and an unsigned field with no appearance owes
/// nothing: Table 167's Print flag "shall be ignored" where "the annotation does not contain any
/// appearance streams", and a signature has no variable text for §12.7.4.3 to construct.
#[test]
fn a_signature_widget_prints_its_appearance_and_an_empty_one_owes_nothing() {
    let drawn = printed(
        form(
            "/SigFlags 1",
            "6 0 R",
            "6 0 R",
            &[
                format!(
                    "<< /Type /Annot /Subtype /Widget /FT /Sig /T (signature) /F {PRINT} \
                     /Rect [20 240 200 270] /P 3 0 R /AP << /N 7 0 R >> >>"
                ),
                appearance("BT /Helv 12 Tf 2 10 Td (Signature) Tj ET"),
            ],
        ),
        Vec::new(),
    );
    assert!(
        printed_text(&drawn).contains("Signature"),
        "{:?}",
        printed_text(&drawn)
    );
    assert_eq!(drawn.losses(), Vec::<String>::new());
    let empty = printed(
        form(
            "/SigFlags 1",
            "6 0 R",
            "6 0 R",
            &[format!(
                "<< /Type /Annot /Subtype /Widget /FT /Sig /T (signature) /F {PRINT} \
                 /Rect [20 240 200 270] /P 3 0 R >>"
            )],
        ),
        Vec::new(),
    );
    assert_eq!(empty.losses(), Vec::<String>::new());
}
