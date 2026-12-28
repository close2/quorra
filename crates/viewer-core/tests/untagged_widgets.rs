//! An untagged page's annotations, answered as nodes an assistive technology can act on.
//!
//! ADR 1369. A page whose document states no structure tree says so for its text (ADR 0214), and
//! its fields are published all the same: §12.5.1 makes an annotation something "the user
//! activates … by clicking it", and a field is that whether or not the producer tagged the page.
//! What is *not* invented is a reading order — the order is §12.5.1's tab order, which Table 31's
//! `/Tabs` states for the page's annotations — and the name is Table 226's `/TU` where the field
//! states one.
//!
//! One hand-built document, three times: untagged; with a `/StructTreeRoot` whose one `Form` element
//! names the text field and nothing else changed (trap 8); and with a tree naming both fields. A
//! tagged page's annotation that no element names is published after the structure's own nodes, and
//! one an element names is published only as that element (ADR 1381).

#![expect(
    clippy::panic,
    reason = "a test asserts; a failed assertion is the point"
)]

use viewer_core::{Answer, Command, DocumentId, LinkTarget, PageStructure, Query, Viewer};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// Assembles a document from object bodies given as bytes, with object 1 the catalog.
fn assembled(objects: &[&str]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body.as_bytes());
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A form of three fields and a link, with `catalog_extra` added to the catalog and `structure`
/// appended as objects 8 onwards: the structure tree root and its elements, where there are any.
///
/// The page lists the push button first and the text field second, and asks for Table 31's row
/// order: the text field is the higher of the two, so row order puts it first and array order
/// would not. The third widget is Hidden (§12.5.3 bit 2), and the link is not a widget.
fn form(catalog_extra: &str, structure: &[&str]) -> Vec<u8> {
    let catalog = format!(
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] >> \
         {catalog_extra} >>"
    );
    let mut objects: Vec<&str> = vec![
        &catalog,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Tabs /R \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (go) /TU (Place the order) \
         /Rect [10 10 60 30] /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [10 150 190 170] /P 3 0 R \
         /StructParent 0 >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (secret) /F 2 /Rect [10 80 190 100] \
         /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Link /Rect [100 10 150 30] /A << /S /URI /URI (a:b) >> >>",
    ];
    objects.extend_from_slice(structure);
    assembled(&objects)
}

/// Opens a document and asks for the one page's accessibility answer.
fn answered(bytes: Vec<u8>) -> PageStructure {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Accessibility(mut pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the question");
    };
    assert_eq!(pages.len(), 1, "one page on the screen");
    pages.remove(0)
}

/// The untagged page's fields, in the page's tab order, named by `/TU` where one is stated.
#[test]
fn an_untagged_pages_fields_are_answered_in_its_tab_order() {
    let page = answered(form("", &[]));
    assert!(
        page.nodes.is_empty(),
        "no structure is invented for the page (ADR 0214)"
    );
    let said: Vec<(&str, &str)> = page
        .widgets
        .iter()
        .map(|widget| (widget.role.as_str(), widget.name.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("Form", "name"),
            ("Form", "Place the order"),
            ("Link", "a:b")
        ],
        "row order puts the higher field first and the link last; /TU names the button, the link \
         with no /Contents over no text is named by its URI, and the hidden field is not offered"
    );
    let [text, button, _] = page.widgets.as_slice() else {
        panic!("two widgets and a link");
    };
    assert_eq!(
        button.control,
        Some(pdf_model::form::Control::PushButton),
        "Table 229 bit 17 makes it a push button"
    );
    assert_eq!(
        button.annotation,
        Some(pdf_syntax::ObjectId::new(4, 0)),
        "the annotation a click acts on"
    );
    assert!(
        matches!(text.control, Some(pdf_model::form::Control::Text(_))),
        "{:?}",
        text.control
    );
    let place = button.bounds.expect("a widget on the screen has a place");
    assert!(
        place[1] > text.bounds.expect("and so does the other")[1],
        "the button is lower on the screen than the text field: {place:?}"
    );
}

/// An untagged page's links and notes are offered beside its fields (ADR 10055): §12.5.1's click is
/// stated of every annotation. A link is named by its `/Contents` (§14.9.3), else by the text its
/// region covers and by no other text of the page; a note by its `/Contents`; an annotation stating
/// none by its subtype. A popup is its parent's text and is not offered a second time.
#[test]
fn an_untagged_pages_links_and_notes_are_answered_by_name() {
    let content = "BT /F1 10 Tf 10 150 Td (Read) Tj 60 0 Td (the terms) Tj 0 -50 Td (after) Tj ET";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let page = answered(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> \
         /Annots [6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] >>",
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /Annot /Subtype /Link /Rect [65 145 125 162] \
         /A << /S /URI /URI (https://example.org/terms) >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 145 40 162] /Contents (Example) \
         /A << /S /URI /URI (https://example.org) >> >>",
        "<< /Type /Annot /Subtype /Text /Rect [150 150 170 170] /Contents (Check the totals) \
         /Popup 9 0 R >>",
        "<< /Type /Annot /Subtype /Popup /Rect [100 20 190 60] /Parent 8 0 R >>",
        "<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] >>",
    ]));
    let said: Vec<(&str, &str)> = page
        .widgets
        .iter()
        .map(|node| (node.role.as_str(), node.name.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("Link", "the terms"),
            ("Link", "Example"),
            ("Annot", "Check the totals"),
            ("Annot", "Square"),
        ]
    );
    let link = &page.widgets[0];
    assert_eq!(link.annotation, Some(pdf_syntax::ObjectId::new(6, 0)));
    assert_eq!(
        link.standard,
        Ok(pdf_model::structure::StandardType::Link),
        "Table 368's type for what it is"
    );
    assert!(
        link.annotation_place.is_some(),
        "a click has a place to land"
    );
    assert_eq!(
        link.link_target,
        Some(LinkTarget::Uri("https://example.org/terms".to_owned())),
        "and where it leads is known before it lands"
    );
}

/// A page of the links whose entries are `links`, from object 7 on, before another page; and what each
/// does.
fn links_do(links: &[&str]) -> Vec<Option<LinkTarget>> {
    use std::fmt::Write as _;
    let named = links
        .iter()
        .zip(7..)
        .fold(String::new(), |mut out, (_, number)| {
            let _ = write!(out, "{number} 0 R ");
            out
        });
    let page = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{named}] >>");
    let links: Vec<String> = links
        .iter()
        .map(|rest| {
            format!("<< /Type /Annot /Subtype /Link /Rect [10 10 40 40] /Contents (Here) {rest} >>")
        })
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        page.as_str(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>",
        "<< /S /URI /URI (https://example.org) >>",
        "<< >>",
    ];
    objects.extend(links.iter().map(String::as_str));
    answered(assembled(&objects))
        .widgets
        .into_iter()
        .map(|node| node.link_target)
        .collect()
}

/// §12.5.6.5's link leads to a page of this document, an address or another file, and each is said
/// beside the link before it is followed: Table 176's `/Dest`, or what `/A` does. An address that is
/// empty leads nowhere.
#[test]
fn a_link_says_where_it_leads() {
    assert_eq!(
        links_do(&[
            "/Dest [4 0 R /Fit]",
            "/A << /S /GoTo /D [4 0 R /Fit] >>",
            "/A << /S /Named /N /NextPage >>",
            "/A << /S /URI /URI (https://example.org/a\\033b) >>",
            "/A << /S /GoToR /F (other.pdf) /D [0 /Fit] >>",
            "/A << /S /URI /URI () >>",
        ]),
        [
            Some(LinkTarget::Page(1)),
            Some(LinkTarget::Page(1)),
            Some(LinkTarget::Page(1)),
            Some(LinkTarget::Uri("https://example.org/a\u{1b}b".to_owned())),
            Some(LinkTarget::File("other.pdf".to_owned())),
            None,
        ]
    );
}

/// A link that sends the form's data (§12.7.6.2), runs a script (§12.6.4.17), or opens an embedded file
/// (§12.6.4.4) or an article of another file (§12.6.4.7) says so, and one that acts in this document alone
/// is told from one that does nothing.
#[test]
fn a_link_says_what_it_does_besides_leading_somewhere() {
    let file = |name: &str| Some(name.to_owned());
    assert_eq!(
        links_do(&[
            "/A << /S /SubmitForm /F (https://example.org/take) >>",
            "/A << /S /ImportData /F (values.fdf) >>",
            "/A << /S /JavaScript /JS (app.alert\\(1\\)) >>",
            "/A << /S /GoToE /D [0 /Fit] /T << /R /C /N (inner.pdf) >> >>",
            "/A << /S /GoToE /D [0 /Fit] /F (outer.pdf) /T << /R /C /N (inner.pdf) >> >>",
            "/A << /S /Thread /F (news.pdf) /D 0 >>",
            "/A << /S /Thread /D 0 >>",
            "/A << /S /ResetForm >>",
        ]),
        [
            Some(LinkTarget::Submission(
                "https://example.org/take".to_owned()
            )),
            Some(LinkTarget::Import("values.fdf".to_owned())),
            Some(LinkTarget::Script),
            Some(LinkTarget::Embedded(None)),
            Some(LinkTarget::Embedded(file("outer.pdf"))),
            Some(LinkTarget::Article(file("news.pdf"))),
            Some(LinkTarget::Article(None)),
            Some(LinkTarget::Here),
        ]
    );
}

/// §12.6.2: `/Next` is "[t]he next action or sequence of actions that shall be performed after the action
/// represented by this dictionary", so what a link does is all of them, in their order.
#[test]
fn a_link_that_does_more_than_its_first_action_says_so() {
    let address = || LinkTarget::Uri("https://example.org".to_owned());
    let chain = |action: &str, times: usize| {
        let chain = (0..times)
            .map(|at| format!("<< /S /URI /URI (https://example.org/{at}) >> "))
            .collect::<Vec<_>>()
            .concat();
        format!("/A << {action} /Next [{chain}] >>")
    };
    let long = chain("/S /GoTo /D [4 0 R /Fit]", 20);
    let told = links_do(&[
        "/A << /S /GoTo /D [4 0 R /Fit] /Next 5 0 R >>",
        "/A << /S /ResetForm /Next [5 0 R << /S /JavaScript /JS (1) >>] >>",
        "/A << /S /GoTo /D [4 0 R /Fit] /Next << /S /GoTo /D [4 0 R /Fit] >> >>",
        &long,
    ]);
    assert_eq!(
        told[..3],
        [
            Some(LinkTarget::InTurn(vec![LinkTarget::Page(1), address()])),
            Some(LinkTarget::InTurn(vec![
                LinkTarget::Here,
                address(),
                LinkTarget::Script
            ])),
            Some(LinkTarget::Page(1)),
        ]
    );
    let acts = told[3]
        .as_ref()
        .map_or_else(Default::default, LinkTarget::acts);
    assert_eq!(acts.len(), LinkTarget::MOST_TOLD + 1);
    assert_eq!(acts.first(), Some(&LinkTarget::Page(1)));
    assert_eq!(
        acts.last(),
        Some(&LinkTarget::More),
        "that there are more is told"
    );
}

/// The same of a tagged page, whose `Link` element names the annotation by Table 358's object reference
/// (§14.7.5.3): the target is the element's.
#[test]
fn a_tagged_pages_link_element_says_where_it_leads() {
    let page = answered(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 5 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] /StructParents 0 >>",
        "<< /Type /Annot /Subtype /Link /Rect [10 10 40 40] /Contents (Here) /StructParent 1 \
         /A << /S /URI /URI (https://example.org/terms) >> >>",
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree << /Nums [0 [] 1 6 0 R] >> >>",
        "<< /Type /StructElem /S /Link /P 5 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 4 0 R >> >>",
    ]));
    let links: Vec<_> = (page.nodes.iter())
        .filter(|node| node.role == "Link")
        .map(|node| node.link_target.clone())
        .collect();
    assert_eq!(
        links,
        [Some(LinkTarget::Uri(
            "https://example.org/terms".to_owned()
        ))]
    );
}

/// A page of ten thousand links that share the action `action`, whose object 5 is an address of a
/// mebibyte of control characters.
fn ten_thousand_links(action: &str) -> PageStructure {
    let annotations: String = (6..10_006).fold(String::new(), |mut out, at| {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{at} 0 R "));
        out
    });
    let page =
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{annotations}] >>");
    let address = format!("<< /S /URI /URI <{}> >>", "1B".repeat(1 << 20));
    let link = "<< /Type /Annot /Subtype /Link /Rect [10 10 40 40] /Contents (Here) /A 4 0 R >>";
    let mut bodies = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        page.as_str(),
        action,
        address.as_str(),
    ];
    bodies.extend(std::iter::repeat_n(link, 10_000));
    answered(assembled(&bodies))
}

/// The page holds as many of the addresses as there is room for, whole, and says that it was cut.
#[test]
fn ten_thousand_links_over_one_megabyte_hold_a_bounded_number_of_its_bytes() {
    let page = ten_thousand_links(&format!("<< /S /URI /URI <{}> >>", "1B".repeat(1 << 20)));
    let held: usize = page
        .widgets
        .iter()
        .filter_map(|node| match &node.link_target {
            Some(LinkTarget::Uri(uri)) => Some(uri.len()),
            _ => None,
        })
        .sum();
    assert!(held >= 1 << 20, "the first addresses are whole: {held}");
    assert!(held <= 8 << 20, "and there is a bound: {held}");
    assert!(!page.cut.is_whole(), "which is said");
}

/// What is read is bounded as what is held is: each link leads to a page, and performs an address
/// of a mebibyte two hundred times after it, which read for each of them would be two terabytes.
#[test]
fn ten_thousand_links_over_one_chain_read_a_bounded_number_of_its_bytes() {
    let page = ten_thousand_links(&format!(
        "<< /S /GoTo /D [3 0 R /Fit] /Next [{}] >>",
        "5 0 R ".repeat(200)
    ));
    assert!(
        page.widgets.iter().any(|node| node.link_target.is_none()),
        "a link past the allowance leads nowhere that was read"
    );
    assert!(!page.cut.is_whole(), "the page says that it was cut");
}

/// §8.11.2.1: an optional content group is "a collection of graphics that can be made visible or
/// invisible dynamically", so the text of one that is off is not what a person sees a link over: it
/// is no part of the link's name, and is with the group on.
#[test]
fn a_link_is_not_named_by_what_a_layer_hides() {
    let content = "BT /F1 10 Tf 70 150 Td (the) Tj ET /OC /Layer BDC BT /F1 10 Tf 90 150 Td \
                   (secret) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let named = |off: &str| {
        let catalogue = format!(
            "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [7 0 R] /D << {off} >> >> >>"
        );
        let page = answered(assembled(&[
            &catalogue,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> /Properties << /Layer 7 0 R >> >> \
             /Annots [6 0 R] >>",
            &stream,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
            "<< /Type /Annot /Subtype /Link /Rect [65 145 130 162] \
             /A << /S /URI /URI (https://example.org) >> >>",
            "<< /Type /OCG /Name (Layer) >>",
        ]));
        page.widgets[0].name.clone()
    };
    assert_eq!(named("/OFF [7 0 R]"), "the");
    assert_eq!(named(""), "the secret");
}

/// A note a person added in this session is offered by the text they wrote, as it will be once it is
/// saved into `/Annots`.
#[test]
fn a_note_added_here_is_offered_beside_the_pages_own() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: form("", &[]).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Edit(viewer_core::Edit::FreeText {
            from: (150.0, 200.0),
            to: (300.0, 240.0),
            colour: [0.0, 0.0, 0.0],
        }))
        .for_each(drop);
    let note = |viewer: &Viewer| {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("an open document answers the question");
        };
        let offered = &pages[0].widgets;
        let node = offered.iter().find(|node| node.role == "Annot");
        let node = node.unwrap_or_else(|| panic!("the note is offered: {offered:?}"));
        (node.name.clone(), node.annotation)
    };
    let (name, annotation) = note(&viewer);
    assert_eq!(name, "FreeText");
    viewer
        .handle(Command::Edit(viewer_core::Edit::SetFreeText {
            annotation: annotation.expect("the note has an object"),
            text: "Ask".to_owned(),
        }))
        .for_each(drop);
    assert_eq!(note(&viewer).0, "Ask");
}

/// A structure tree whose one `Form` element names the text field through §14.7.5.3's `/OBJR`, and
/// whose parent tree answers that widget's `/StructParent` (§14.7.5.4).
const ONE_FORM: &str = "<< /Type /StructTreeRoot /K 9 0 R /ParentTree << /Nums [0 9 0 R] >> >>";

/// The `Form` element [`ONE_FORM`] holds: the text field, and nothing else of the page.
const TEXT_FIELD_ELEMENT: &str = "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R \
     /K << /Type /OBJR /Obj 5 0 R >> >>";

/// A tagged page whose structure names one widget and leaves the other out: the one it names is
/// its `Form` element and nothing else, and the one it leaves out is still published, by `/TU`, as
/// a widget after the structure's nodes (ADR 1381). Table 368's `Form` "shall be used for each PDF
/// widget annotation that belongs to the real content of the document" binds the producer; the
/// button is still §12.5.1's to click.
#[test]
fn a_tagged_pages_widget_no_element_names_is_still_published() {
    let page = answered(form(
        "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>",
        &[ONE_FORM, TEXT_FIELD_ELEMENT],
    ));
    let named: Vec<Option<pdf_syntax::ObjectId>> =
        page.nodes.iter().map(|node| node.annotation).collect();
    assert_eq!(
        named,
        [Some(pdf_syntax::ObjectId::new(5, 0))],
        "the structure's one element is the text field's Form: {:?}",
        page.nodes
    );
    let said: Vec<(&str, &str, Option<pdf_syntax::ObjectId>)> = page
        .widgets
        .iter()
        .map(|widget| {
            (
                widget.role.as_str(),
                widget.name.as_str(),
                widget.annotation,
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                "Form",
                "Place the order",
                Some(pdf_syntax::ObjectId::new(4, 0))
            ),
            ("Link", "a:b", Some(pdf_syntax::ObjectId::new(7, 0)))
        ],
        "the button and the link no element names are each published once; the text field is not \
         published twice, and the hidden field is not offered"
    );
}

/// The same page with an element for the button and the link too publishes no list: every
/// annotation is an element's, and a list beside them would announce each twice.
#[test]
fn a_tagged_page_whose_structure_names_every_annotation_answers_no_list() {
    let page = answered(form(
        "/StructTreeRoot 8 0 R",
        &[
            "<< /Type /StructTreeRoot /K [9 0 R 10 0 R 11 0 R] \
             /ParentTree << /Nums [0 9 0 R] >> >>",
            TEXT_FIELD_ELEMENT,
            "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 4 0 R >> >>",
            "<< /Type /StructElem /S /Link /P 8 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 7 0 R >> >>",
        ],
    ));
    assert_eq!(page.nodes.len(), 3, "{:?}", page.nodes);
    assert!(page.widgets.is_empty(), "{:?}", page.widgets);
}

/// A `Form` element whose only content is its widget is named, not left empty (ADR 1394).
///
/// Table 355's `/T` is "a text string representing it in human-readable form", stated by the
/// producer on the element itself, so it names the element first; where the element states none,
/// §14.9.3's "[a]n alternative name may be specified for an interactive form field" — `/TU`, which
/// "shall be used in place of the actual field name when an interactive PDF processor identifies
/// the field in a user-interface" — and then §12.7.4.2's fully qualified name are the field's.
#[test]
fn a_form_element_with_no_text_is_named_by_its_title_then_its_field() {
    // No `/T` on either element: the button by its `/TU`, the text field by its qualified name.
    let page = answered(form(
        "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>",
        &[
            "<< /Type /StructTreeRoot /K [9 0 R 10 0 R] /ParentTree << /Nums [0 9 0 R] >> >>",
            TEXT_FIELD_ELEMENT,
            "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 4 0 R >> >>",
        ],
    ));
    let named: Vec<(&str, bool)> = page
        .nodes
        .iter()
        .map(|node| (node.name.as_str(), node.substituted))
        .collect();
    assert_eq!(
        named,
        [("name", false), ("Place the order", false)],
        "/TU where the field states one, the qualified name where it does not; a name is not a \
         substitution, so nothing below the element is withheld"
    );

    // The element's own `/T` is the producer naming the element, and it comes before the field's.
    let page = answered(form(
        "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>",
        &[
            "<< /Type /StructTreeRoot /K [9 0 R 10 0 R] /ParentTree << /Nums [0 9 0 R] >> >>",
            "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /T (Your full name) \
             /K << /Type /OBJR /Obj 5 0 R >> >>",
            "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /T (Order button) \
             /Alt (Send the order now) /K << /Type /OBJR /Obj 4 0 R >> >>",
        ],
    ));
    let named: Vec<(&str, bool)> = page
        .nodes
        .iter()
        .map(|node| (node.name.as_str(), node.substituted))
        .collect();
    assert_eq!(
        named,
        [("Your full name", false), ("Send the order now", true)],
        "the element's /T before the field's names; §14.9.3's /Alt, a substitution, before /T"
    );
}

/// A `Sect` whose content is its children's is named by its title, and an element with text of its
/// own keeps that text (ADR 1405).
///
/// Table 355 defines `/T` for every structure element — "[t]he title of the structure element, a
/// text string representing it in human-readable form" — and its example is a section's: "such as
/// Chapter 1". The element's own text still comes first, so a paragraph that states a title is
/// spoken as what it says.
#[test]
fn a_section_with_no_text_of_its_own_is_named_by_its_title() {
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 150 Td (The first paragraph) Tj ET EMC \
                   /P << /MCID 1 >> BDC BT /F1 12 Tf 20 100 Td (A titled paragraph) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let page = answered(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 >>",
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructTreeRoot /K 7 0 R /ParentTree << /Nums [0 [8 0 R 9 0 R]] >> >>",
        "<< /Type /StructElem /S /Sect /P 6 0 R /T (Chapter 1) /K [8 0 R 9 0 R] >>",
        "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K 0 >>",
        "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /T (Paragraph two) /K 1 >>",
    ]));
    let named: Vec<(&str, &str, bool)> = page
        .nodes
        .iter()
        // Trimmed, because the second paragraph's text begins on a new line and the extraction
        // says so; the line break is not what this test is about.
        .map(|node| (node.role.as_str(), node.name.trim(), node.titled))
        .collect();
    assert_eq!(
        named,
        [
            ("Sect", "Chapter 1", true),
            ("P", "The first paragraph", false),
            ("P", "A titled paragraph", false),
        ],
        "the section by its title; each paragraph by its own text, titled or not"
    );
    assert!(
        page.nodes.iter().all(|node| !node.substituted),
        "a title substitutes for nothing, so both paragraphs are still published"
    );
}

/// A two-page document whose catalog states `catalog_extra` and whose structure tree holds one
/// paragraph: page one's text, reached through its `/StructParents` (§14.7.5.4). Page two draws
/// text of its own and nothing in the tree names it.
fn two_pages(catalog_extra: &str) -> Vec<u8> {
    let first = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 100 Td (Tagged words) Tj ET EMC";
    let second = "BT /F1 12 Tf 20 100 Td (Words nobody tagged) Tj ET";
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>");
    let first_stream = format!("<< /Length {} >>\nstream\n{first}\nendstream", first.len());
    let second_stream = format!(
        "<< /Length {} >>\nstream\n{second}\nendstream",
        second.len()
    );
    assembled(&[
        &catalog,
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R \
         /Resources << /Font << /F1 7 0 R >> >> /StructParents 0 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R \
         /Resources << /Font << /F1 7 0 R >> >> >>",
        &first_stream,
        &second_stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructTreeRoot /K 9 0 R /ParentTree << /Nums [0 [9 0 R]] >> >>",
        "<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K 0 >>",
    ])
}

/// Each page of [`two_pages`], as the viewer answers it after turning to that page.
fn both_pages(bytes: Vec<u8>) -> [PageStructure; 2] {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let mut asked = |index: usize| {
        viewer
            .handle(Command::GoTo(viewer_core::PageTarget::Index(index)))
            .for_each(drop);
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("an open document answers the question");
        };
        pages
            .into_iter()
            .find(|page| page.page == index)
            .unwrap_or_else(|| panic!("page {index} is on the screen"))
    };
    let first = asked(0);
    [first, asked(1)]
}

/// A tagged document's page that its structure reaches nothing on is not answered as untagged
/// (ADR 1393).
///
/// §14.7.2 locates the structure tree root through the catalog's `/StructTreeRoot`, so whether a
/// document states a structure is one fact for all its pages;
/// and §14.8.1's "[a] tagged PDF document shall contain a mark information dictionary" with
/// `/Marked true` is the claim that makes an unreached page the producer's omission.
#[test]
fn a_tagged_documents_unreached_page_is_answered_as_that() {
    let [first, second] = both_pages(two_pages(
        "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>",
    ));
    assert_eq!(first.tagging, viewer_core::Tagging::Reached);
    let said: Vec<(&str, &str)> = first
        .nodes
        .iter()
        .map(|node| (node.role.as_str(), node.name.as_str()))
        .collect();
    assert_eq!(said, [("P", "Tagged words")]);
    assert!(second.nodes.is_empty(), "{:?}", second.nodes);
    assert_eq!(
        second.tagging,
        viewer_core::Tagging::Unreached { marked: true }
    );

    // The same structure without `/MarkInfo`: a structure, and no claim to be a tagged PDF.
    let [_, second] = both_pages(two_pages("/StructTreeRoot 8 0 R"));
    assert_eq!(
        second.tagging,
        viewer_core::Tagging::Unreached { marked: false }
    );

    // And with no structure tree at all, both pages are the untagged answer ADR 0214 states.
    let [first, second] = both_pages(two_pages("/MarkInfo << /Marked true >>"));
    assert_eq!(first.tagging, viewer_core::Tagging::Untagged);
    assert_eq!(second.tagging, viewer_core::Tagging::Untagged);
    assert!(first.nodes.is_empty() && second.nodes.is_empty());
}

/// A text field crosses with §12.7.4.3's value, on an untagged page and as a tagged page's `Form`
/// element alike, and with what a person typed once they have typed (ADR 1489).
///
/// Table 226 makes `/V` the field's value, and a screen reader told nothing about it has been told
/// the field is empty. The value is the view's, as [`viewer_core::FormField::value`] is: the edit
/// log is read, not the file alone.
#[test]
fn a_text_fields_value_crosses_with_its_node() {
    let objects = |structure: bool| -> Vec<u8> {
        let catalog = if structure {
            "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>"
        } else {
            ""
        };
        let tree: &[&str] = if structure {
            &[ONE_FORM, TEXT_FIELD_ELEMENT]
        } else {
            &[]
        };
        let bytes = form(catalog, tree);
        // The text field given a `/V`, and the file assembled again so every offset is its own.
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let bodies: Vec<String> = text
            .split("\nendobj\n")
            .filter_map(|chunk| chunk.split_once(" 0 obj\n").map(|(_, body)| body))
            .map(|body| body.replace("/T (name)", "/T (name) /V (Ada)"))
            .collect();
        let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
        assembled(&bodies)
    };

    let shown =
        |node: &viewer_core::AccessibilityNode| node.value.as_ref().map(|value| value.text.clone());
    let page = answered(objects(false));
    let values: Vec<Option<String>> = page.widgets.iter().map(shown).collect();
    assert_eq!(
        values,
        [Some("Ada".to_owned()), None, None],
        "the text field's /V; a push button and a link hold no text"
    );

    let page = answered(objects(true));
    assert_eq!(page.nodes.len(), 1, "{:?}", page.nodes);
    assert_eq!(
        page.nodes.first().and_then(shown),
        Some("Ada".to_owned()),
        "the Form element naming the widget carries its field's value"
    );

    // Typed into: the answer is the view's.
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: objects(false).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::Edit(viewer_core::Edit::SetField {
            field: "name".into(),
            value: viewer_core::Entered::Text("Grace".to_owned()),
        }))
        .for_each(drop);
    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the question");
    };
    assert_eq!(
        pages
            .first()
            .and_then(|page| page.widgets.first())
            .and_then(shown),
        Some("Grace".to_owned())
    );
}

/// Where §12.7.4.3's layout placed each character of a field, as a node states it (ADR 1501).
///
/// The boxes of one line of `node`'s value, in the order the line is displayed, with the text each
/// covers.
fn placed(node: &viewer_core::AccessibilityNode) -> Vec<(String, [f32; 4])> {
    let mut out = Vec::new();
    for line in &node.value_lines {
        let mut at = 0_usize;
        for character in &line.characters {
            let end = at.saturating_add(character.bytes);
            out.push((
                line.text.get(at..end).unwrap_or_default().to_owned(),
                character.bounds,
            ));
            at = end;
        }
    }
    out
}

/// Whether each box ends where or before the next begins, and all of them lie inside `widget`.
fn left_to_right_inside(boxes: &[(String, [f32; 4])], widget: [f32; 4]) -> bool {
    let inside = boxes.iter().all(|(_, b)| {
        b[0] >= widget[0] - 0.01
            && b[2] <= widget[2] + 0.01
            && b[1] >= widget[1] - 0.01
            && b[3] <= widget[3] + 0.01
            && b[2] > b[0]
    });
    let ordered = boxes
        .windows(2)
        .all(|pair| matches!(pair, [(_, a), (_, b)] if a[2] <= b[0] + 0.01));
    inside && ordered
}

/// A field's characters have places, and the places are the layout's (ADR 1501).
///
/// §12.7.4.3 constructs the appearance from `/DA` and `/V`, and the layout writing it puts each
/// glyph with a `Tm` whose translation the clause hands to the processor — so the boxes are the
/// tree's own facts. `123` in a single-line text field: three boxes, each to the right of the one
/// before and none overlapping it, all inside the widget's rectangle. A value read right to left
/// (U+05D0 U+05D1 U+05D2, stored in reading order) comes in display order, as a page's own readback
/// of a run stored for display does (ADR 1465): its line's text is the three letters reversed by
/// UAX #9's rule L2, still left to right on the page. A comb's characters are its cells. The
/// right-to-left value needs a face covering Hebrew,
/// which a `/DA` naming a font `/DR` lacks is set in from the machine (ADR 1414); a machine
/// offering none draws nothing and is said to.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "needs a face covering Hebrew, which CI installs on Linux only (fonts-dejavu-core)"
)]
fn a_fields_characters_have_places_inside_its_widget() {
    let bytes = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] \
         /DA (/Helv 12 Tf 0 g) >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (digits) /V (123) \
         /Rect [10 150 190 170] /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (letters) /V <FEFF05D005D105D2> \
         /Rect [10 100 190 120] /P 3 0 R >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (cells) /Ff 16777216 /MaxLen 6 /V (abc) \
         /Rect [10 50 190 70] /P 3 0 R >>",
    ]);
    let page = answered(bytes);
    let [digits, letters, cells] = page.widgets.as_slice() else {
        panic!("two fields: {:?}", page.widgets);
    };
    let widget = digits.bounds.expect("the widget is placed");
    let boxes = placed(digits);
    let said: Vec<&str> = boxes.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(said, ["1", "2", "3"], "{boxes:?}");
    assert!(
        left_to_right_inside(&boxes, widget),
        "{boxes:?} in {widget:?}"
    );

    // Table 231 bit 25's comb: each character is the cell it stands in, a sixth of the box inside
    // the border — so the three are as wide as each other, abut, and six of them fit the widget.
    let boxes = placed(cells);
    let widget = cells.bounds.expect("the widget is placed");
    let said: Vec<&str> = boxes.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(said, ["a", "b", "c"], "{boxes:?}");
    let cell = boxes.first().map_or_default(|(_, b)| b[2] - b[0]);
    assert!(
        boxes
            .iter()
            .all(|(_, b)| ((b[2] - b[0]) - cell).abs() < 0.01)
            && boxes
                .windows(2)
                .all(|pair| matches!(pair, [(_, a), (_, b)] if (a[2] - b[0]).abs() < 0.01))
            && cell * 6.0 <= widget[2] - widget[0] + 0.01
            && cell * 6.0 > (widget[2] - widget[0]) * 0.9,
        "{boxes:?} in {widget:?}"
    );
    assert!(
        left_to_right_inside(&boxes, widget),
        "{boxes:?} in {widget:?}"
    );

    let boxes = placed(letters);
    assert!(
        !boxes.is_empty(),
        "no face on this machine covers the Hebrew value: install fonts-dejavu-core"
    );
    let said: String = boxes.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(said, "\u{5d2}\u{5d1}\u{5d0}", "display order: {boxes:?}");
    let widget = letters.bounds.expect("the widget is placed");
    assert!(
        left_to_right_inside(&boxes, widget),
        "{boxes:?} in {widget:?}"
    );
}

/// A tagged page's `Form` element carries its field's places as an untagged widget does: the
/// element is found through §14.7.5.3's object reference, and so are the glyphs (ADR 1501).
#[test]
fn a_form_elements_field_has_places_too() {
    let bytes = form(
        "/StructTreeRoot 8 0 R /MarkInfo << /Marked true >>",
        &[ONE_FORM, TEXT_FIELD_ELEMENT],
    );
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let bodies: Vec<String> = text
        .split("\nendobj\n")
        .filter_map(|chunk| chunk.split_once(" 0 obj\n").map(|(_, body)| body))
        .map(|body| body.replace("/T (name)", "/T (name) /V (Ada) /DA (/Helv 10 Tf 0 g)"))
        .collect();
    let bodies: Vec<&str> = bodies.iter().map(String::as_str).collect();
    let page = answered(assembled(&bodies));
    let element = page.nodes.first().expect("the Form element");
    let boxes = placed(element);
    let said: Vec<&str> = boxes.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(said, ["A", "d", "a"], "{boxes:?}");
    let widget = element.bounds.expect("the element is placed by its widget");
    assert!(
        left_to_right_inside(&boxes, widget),
        "{boxes:?} in {widget:?}"
    );
}

/// A field whose `/DA` font's program will not read still has places for its characters: the
/// layout sets the value in the substitute the font dictionary describes, as the page draws such a
/// font (ADR 3097).
///
/// ISO 32000-2 §9.5 says a font dictionary carries "information that can be used to provide a
/// substitute when the font program is not available", and §9.2.4's NOTE 2 that the widths it
/// stores enable "a PDF processor to determine glyph positioning without having to look inside the
/// font program". The font here is a TrueType font whose `/FontFile2` holds bytes that are no font
/// program, beside its `/Widths` and descriptor; the field is multi-line (Table 231 bit 13) and
/// holds `1`, a line break and `2`, so each digit is a line of its own, inside the widget. The
/// shape is `PDFBOX-3148-2-fuzzed.pdf`'s, which the accessibility census named.
#[test]
fn a_field_set_in_an_unreadable_font_program_has_places_from_its_substitute() {
    let widths = ["600"; 10].join(" ");
    let font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Verdana /Encoding /WinAnsiEncoding \
         /FirstChar 48 /LastChar 57 /Widths [{widths}] /FontDescriptor 7 0 R >>"
    );
    let bytes = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DR << /Font << /Verdana 5 0 R >> >> >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (multiline) /Ff 4096 \
         /DA (/Verdana 12 Tf 0 g) /V (1\\n2) /Rect [10 100 190 170] /P 3 0 R >>",
        &font,
        "<< /Length 16 >>\nstream\nno font program.\nendstream",
        "<< /Type /FontDescriptor /FontName /Verdana /Flags 32 /FontBBox [-560 -303 1447 1051] \
         /ItalicAngle 0 /Ascent 1051 /Descent -303 /CapHeight 727 /StemV 92 /FontFile2 6 0 R >>",
    ]);
    let page = answered(bytes);
    let [field] = page.widgets.as_slice() else {
        panic!("one field: {:?}", page.widgets);
    };
    assert_eq!(
        field.value.as_ref().map(|value| value.text.as_str()),
        Some("1\n2"),
        "the field's /V"
    );
    let lines: Vec<&str> = field
        .value_lines
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(lines, ["1", "2"], "a line each: {:?}", field.value_lines);
    let widget = field.bounds.expect("the widget is placed");
    let boxes = placed(field);
    assert!(
        boxes.iter().all(|(_, b)| b[0] >= widget[0] - 0.01
            && b[2] <= widget[2] + 0.01
            && b[1] >= widget[1] - 0.01
            && b[3] <= widget[3] + 0.01
            && b[2] > b[0]),
        "{boxes:?} in {widget:?}"
    );
    assert!(
        matches!(boxes.as_slice(), [(_, one), (_, two)] if one[1] < two[1] && one[3] < two[3]),
        "the first line above the second on the screen, whose y grows downward: {boxes:?}"
    );
}

/// Opens `bytes` and answers the one page's widgets, after `restrict` if a host sent one.
fn widgets_under(
    bytes: Vec<u8>,
    restrict: Option<viewer_core::RestrictionPolicy>,
) -> Vec<viewer_core::AccessibilityNode> {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    if let Some(policy) = restrict {
        viewer
            .handle(Command::Restrict(viewer_core::RestrictionScope::Window(
                policy,
            )))
            .for_each(drop);
    }
    let Answer::Accessibility(mut pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the question");
    };
    pages.remove(0).widgets
}

/// Table 227's bits 1 and 2 reach the widget's node, and `ReadOnly` only where it still binds the
/// reader (ADR 7407): `/Ff 3` is a field marked read-only and required, and a reader whose level
/// for `ChangeReadOnly` is `off` may fill it, so it is not announced as one they cannot.
#[test]
fn a_fields_read_only_and_required_reach_its_widget() {
    let bytes = assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 3 /T (total) /Rect [10 150 190 170] \
         /P 3 0 R >>",
    ]);
    let [obeyed] = widgets_under(bytes.clone(), None)
        .try_into()
        .unwrap_or_else(|widgets: Vec<_>| panic!("one widget, not {}", widgets.len()));
    assert_eq!(
        obeyed.field_flags,
        viewer_core::FieldFlags {
            read_only: true,
            required: true,
        }
    );
    let lifted = viewer_core::RestrictionPolicy::default().with(
        pdf_model::restriction::Operation::ChangeReadOnly,
        viewer_core::RestrictionLevel::Off,
    );
    let [lifted] = widgets_under(bytes, Some(lifted))
        .try_into()
        .unwrap_or_else(|widgets: Vec<_>| panic!("one widget, not {}", widgets.len()));
    assert_eq!(
        lifted.field_flags,
        viewer_core::FieldFlags {
            read_only: false,
            required: true,
        },
        "the reader lifted bit 1; bit 2 is about the export and stands"
    );
}

/// A tagged page whose `P` holds text and whose `Form` elements name a text field and a push
/// button, the field's annotation stating `field_entries` and the button's `button_entries`.
///
/// The text field is object 5 and its element object 9; a second element, object 10, is a `P`
/// that holds the page's text **and** an object reference to the same kind of field, object 12.
fn a_form_with_a_hidden_field(field_entries: &str, button_entries: &str) -> Vec<u8> {
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 100 Td (Shown words) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let button = format!(
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (go) /Rect [10 10 60 30] \
         /StructParent 3 /P 3 0 R {button_entries} >>"
    );
    let field = format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (first) /V (secret) \
         /Rect [10 150 190 170] /StructParent 1 /P 3 0 R {field_entries} >>"
    );
    let beside = format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (second) /V (hush) \
         /Rect [10 50 190 70] /StructParent 2 /P 3 0 R {field_entries} >>"
    );
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 12 0 R] >> \
         /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R \
         /Resources << /Font << /F1 7 0 R >> >> /StructParents 0 /Annots [4 0 R 5 0 R 12 0 R] >>",
        &button,
        &field,
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructTreeRoot /K [9 0 R 10 0 R 11 0 R] \
         /ParentTree << /Nums [0 [10 0 R] 1 9 0 R 2 10 0 R 3 11 0 R] >> >>",
        "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /T (Your secret) \
         /K << /Type /OBJR /Obj 5 0 R >> >>",
        "<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K [0 << /Type /OBJR /Obj 12 0 R >>] >>",
        "<< /Type /StructElem /S /Form /P 8 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 4 0 R >> >>",
        &beside,
    ])
}

/// Every annotation and every field value a page's tree states, elements and widgets alike.
fn stated(page: &PageStructure) -> Vec<(Option<u32>, Option<String>)> {
    page.nodes
        .iter()
        .chain(&page.widgets)
        .filter(|node| node.annotation.is_some() || node.control.is_some() || node.value.is_some())
        .map(|node| {
            (
                node.annotation.map(|id| id.number),
                node.value.as_ref().map(|value| value.text.clone()),
            )
        })
        .collect()
}

/// A widget the screen does not show is not announced because an element names it (ADR 9757).
///
/// ISO 32000-2 §12.5.3, Table 167, `Hidden`: "do not render the annotation or allow it to interact
/// with the user"; `NoView`: "do not render the annotation on the screen or allow it to interact
/// with the user". The `Form` whose whole content is the widget goes with it, its title included;
/// the paragraph that holds one beside its text keeps the text and nothing of the widget.
#[test]
fn an_elements_widget_the_screen_does_not_show_is_not_announced() {
    // The control: neither flag set, both fields are elements' and carry their values.
    let page = answered(a_form_with_a_hidden_field("", ""));
    assert_eq!(
        stated(&page),
        [
            (Some(5), Some("secret".to_owned())),
            (Some(12), Some("hush".to_owned())),
            (Some(4), None),
        ],
        "{:?}",
        page.nodes
    );

    for flags in ["/F 2", "/F 32"] {
        let page = answered(a_form_with_a_hidden_field(flags, ""));
        assert_eq!(
            stated(&page),
            [(Some(4), None)],
            "{flags}: only the button is on the screen: {:?} {:?}",
            page.nodes,
            page.widgets
        );
        let said: Vec<(&str, &str)> = page
            .nodes
            .iter()
            .map(|node| (node.role.as_str(), node.name.trim()))
            .collect();
        assert_eq!(
            said,
            [("P", "Shown words"), ("Form", "go")],
            "{flags}: the hidden field's element is gone and the paragraph keeps its text"
        );
        assert!(
            page.nodes
                .iter()
                .filter(|node| node.role == "P")
                .all(|node| node.annotation_place.is_none()
                    && node.bounds.is_none()
                    && node.field_flags == viewer_core::FieldFlags::default()),
            "{flags}: {:?}",
            page.nodes
        );
    }
}

/// §12.6.4.11's hide action "hides or shows one or more annotations on the screen by setting or
/// clearing their Hidden flags", so a field it hid leaves the tree and one it showed enters it.
#[test]
fn a_field_a_hide_action_hid_leaves_the_tree_and_one_it_showed_enters_it() {
    let after_the_press = |field: &str, action: &str| {
        let mut viewer = Viewer::new(400, 400, 1.0);
        viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: a_form_with_a_hidden_field(field, action).into(),
                password: None,
                fragment: None,
            })
            .for_each(drop);
        viewer
            .handle(Command::Activate(pdf_syntax::ObjectId::new(4, 0)))
            .for_each(drop);
        let Answer::Accessibility(mut pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("an open document answers the question");
        };
        stated(&pages.remove(0))
    };
    assert_eq!(
        after_the_press("/F 0", "/A << /S /Hide /T [5 0 R 12 0 R] >>"),
        [(Some(4), None)],
        "hidden by the press"
    );
    assert_eq!(
        after_the_press("/F 2", "/A << /S /Hide /T [5 0 R 12 0 R] /H false >>"),
        [
            (Some(5), Some("secret".to_owned())),
            (Some(12), Some("hush".to_owned())),
            (Some(4), None),
        ],
        "shown by the press"
    );
}

/// What takes no part in interaction and is still on the page is still read: Table 167's
/// `ReadOnly` lets the annotation "be rendered or printed" and refuses only the pointer.
#[test]
fn a_read_only_annotation_on_the_screen_keeps_its_description() {
    let stamped = |flags: u32| {
        let stamp = format!(
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 60 30] /F {flags} \
             /Contents (Approved by the board) /P 3 0 R >>"
        );
        answered(assembled(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            &stamp,
            "<< /Type /StructTreeRoot /K 6 0 R >>",
            "<< /Type /StructElem /S /Annot /P 5 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 4 0 R >> >>",
        ]))
    };
    let names = |page: &PageStructure| -> Vec<String> {
        page.nodes.iter().map(|node| node.name.clone()).collect()
    };
    assert_eq!(names(&stamped(64)), ["Approved by the board"]);
    assert!(names(&stamped(2)).is_empty(), "and a hidden one is not");
}

/// A set of three radio buttons whose widgets are objects 5 to 7 and stand on, off, off, and a
/// structure tree whose one element states `element`.
fn a_radio_set_under_one_element(element: &str) -> Vec<u8> {
    let button = |x: u32, state: &str, shown: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [{x} 10 {} 30] /P 3 0 R \
             /AS /{shown} /AP << /N << /{state} 10 0 R /Off 10 0 R >> >> >>",
            x.saturating_add(20)
        )
    };
    let element = format!("<< /Type /StructElem /P 8 0 R /Pg 3 0 R {element} >>");
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 100 Td (Before) Tj ET EMC \
                   /P << /MCID 1 >> BDC BT /F1 12 Tf 20 60 Td (After) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /Lang (de-DE) /AcroForm << /Fields [4 0 R] >> \
         /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 11 0 R \
         /Resources << /Font << /F1 12 0 R >> >> /Annots [5 0 R 6 0 R 7 0 R] >>",
        "<< /FT /Btn /Ff 32768 /T (size) /V /small /Kids [5 0 R 6 0 R 7 0 R] >>",
        &button(10, "small", "small"),
        &button(40, "middle", "Off"),
        &button(70, "large", "Off"),
        "<< /Type /StructTreeRoot /K 9 0 R >>",
        &element,
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream",
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructElem /S /Span /P 9 0 R /Pg 3 0 R /K 1 >>",
    ])
}

/// A node's role, its parent, its annotation and whether its radio button is on.
type Button<'a> = (&'a str, Option<usize>, Option<u32>, Option<bool>);

/// Each node of a page as [`Button`] has it.
fn buttons(page: &PageStructure) -> Vec<Button<'_>> {
    page.nodes
        .iter()
        .map(|node| {
            let on = match node.control {
                Some(pdf_model::form::Control::RadioButton { on, .. }) => Some(on),
                _ => None,
            };
            (
                node.role.as_str(),
                node.parent,
                node.annotation.map(|id| id.number),
                on,
            )
        })
        .collect()
}

/// Every widget an element names is a node, with its own state and its own place to press (ADR
/// 9759). ISO 32000-2 Table 368 has a `Form` "used for each PDF widget annotation that belongs to
/// the real content of the document"; a set of radio buttons under one element breaks that, and
/// each button is still §12.5.1's to click.
#[test]
fn every_widget_one_element_names_is_a_node() {
    let widget = |number: u32| format!("<< /Type /OBJR /Obj {number} 0 R >>");
    let set = [widget(5), widget(6), widget(7)].join(" ");
    let page = answered(a_radio_set_under_one_element(&format!(
        "/S /Form /K [{set}]"
    )));
    assert_eq!(
        buttons(&page),
        [
            ("Form", None, Some(5), Some(true)),
            ("Form", Some(0), Some(6), Some(false)),
            ("Form", Some(0), Some(7), Some(false)),
        ]
    );
    assert!(page.widgets.is_empty(), "{:?}", page.widgets);
    let places: Vec<Option<[f32; 4]>> = page
        .nodes
        .iter()
        .map(|node| node.annotation_place)
        .collect();
    assert!(
        places.iter().all(Option::is_some) && places.first() != places.get(1),
        "{places:?}"
    );

    // Among text and a child element each stands where the `/K` has it, so what is read before
    // and after it is what the producer put there.
    let page = answered(a_radio_set_under_one_element(&format!(
        "/S /P /K [0 {} {} 13 0 R {}]",
        widget(5),
        widget(6),
        widget(7)
    )));
    assert_eq!(
        buttons(&page),
        [
            ("P", None, Some(5), Some(true)),
            ("Form", Some(0), Some(6), Some(false)),
            ("Span", Some(0), None, None),
            ("Form", Some(0), Some(7), Some(false)),
        ]
    );
    let paragraph = page.nodes.first().expect("the paragraph");
    assert_eq!(paragraph.name.trim(), "Before");
    assert_eq!(
        paragraph.interleaving,
        [1, 1, 1],
        "the text, then its children"
    );
}

/// A cell keeps the header its `/Headers` names where a set of buttons in an earlier cell has put
/// nodes of its own between them, the header standing after the cell that names it included (ADR
/// 9759). ISO 32000-2 Table 384 names headers by identifier and asks no order of them.
#[test]
fn a_cell_keeps_a_header_that_stands_after_it_past_a_set_of_buttons() {
    let button = |x: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [{x} 10 {} 30] /P 3 0 R >>",
            x.saturating_add(20)
        )
    };
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 100 Td (12) Tj ET EMC \
                   /P << /MCID 1 >> BDC BT /F1 12 Tf 20 60 Td (Total) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let page = answered(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> \
         /StructTreeRoot 9 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 7 0 R \
         /Resources << /Font << /F1 8 0 R >> >> /Annots [5 0 R 6 0 R] >>",
        "<< /FT /Btn /Ff 32768 /T (size) /Kids [5 0 R 6 0 R] >>",
        &button(10),
        &button(40),
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructTreeRoot /K 10 0 R >>",
        "<< /Type /StructElem /S /Table /P 9 0 R /Pg 3 0 R /K [11 0 R 14 0 R] >>",
        "<< /Type /StructElem /S /TR /P 10 0 R /Pg 3 0 R /K [12 0 R 13 0 R] >>",
        "<< /Type /StructElem /S /TD /P 11 0 R /Pg 3 0 R \
         /K [<< /Type /OBJR /Obj 5 0 R >> << /Type /OBJR /Obj 6 0 R >>] >>",
        "<< /Type /StructElem /S /TD /P 11 0 R /Pg 3 0 R /K 0 \
         /A << /O /Table /Headers [(total)] >> >>",
        "<< /Type /StructElem /S /TR /P 10 0 R /Pg 3 0 R /K 15 0 R >>",
        "<< /Type /StructElem /S /TH /P 14 0 R /Pg 3 0 R /K 1 /ID (total) >>",
    ]));
    let roles: Vec<&str> = page.nodes.iter().map(|node| node.role.as_str()).collect();
    assert_eq!(roles, ["Table", "TR", "TD", "Form", "TD", "TR", "TH"]);
    let cell = page.nodes.get(4).expect("the cell of the number");
    assert_eq!(cell.name.trim(), "12");
    assert_eq!(cell.headers, [6], "the row below, where the answer has it");
}

/// An element's own content is read in the order its `/K` names it, whatever order the page drew
/// it in: ISO 32000-2 §14.8.2.5.1's logical content order is "defined by a depth-first traversal
/// of the document's logical structure" (ADR 9764).
#[test]
fn an_element_is_read_in_the_order_its_kids_state() {
    let page = answered(a_radio_set_under_one_element("/S /P /K [1 0]"));
    let paragraph = page.nodes.first().expect("the paragraph");
    let words: Vec<&str> = paragraph.name.split_whitespace().collect();
    assert_eq!(words, ["After", "Before"]);
    let lines: Vec<&str> = paragraph
        .lines
        .iter()
        .map(|line| line.text.trim())
        .collect();
    assert_eq!(lines, ["After", "Before"]);
}

/// Two items on one baseline, named in the other order than the page drew them in, are two words of
/// one line: the text a caret walks has the space the element's name has (ADRs 9764, 9840).
///
/// `Hello` is 27.3 units wide at 12 points, by Helvetica's widths, so it ends 2.7 short of `World`.
#[test]
fn a_line_read_in_another_order_than_drawn_keeps_its_words_apart() {
    let content = "/P << /MCID 0 >> BDC BT /F1 12 Tf 60 100 Td (World) Tj ET EMC \
                   /P << /MCID 1 >> BDC BT /F1 12 Tf 30 100 Td (Hello) Tj ET EMC";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let page = answered(assembled(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>",
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /StructTreeRoot /K 7 0 R >>",
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [1 0] >>",
    ]));
    let paragraph = page.nodes.first().expect("the paragraph");
    assert_eq!(paragraph.name.trim(), "Hello World");
    let lines: Vec<&str> = paragraph
        .lines
        .iter()
        .map(|line| line.text.trim())
        .collect();
    assert_eq!(lines, ["Hello World"]);
    for line in &paragraph.lines {
        let bytes: usize = line.characters.iter().map(|one| one.bytes).sum();
        assert_eq!(bytes, line.text.len(), "every byte is some character's");
    }
}

/// ISO 32000-2 §14.9.2.3: "The Lang entry in the document catalog dictionary shall specify the
/// default natural language for all text in the document", a field's that no element names
/// included; and Table 166's `/Lang` on the widget overrides it, the empty identifier too, which
/// is a statement that the language is unknown.
#[test]
fn a_widget_no_element_names_is_in_the_documents_language() {
    let of = |catalog: &str, widget: &str| {
        let catalog =
            format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> {catalog} >>");
        let field = format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [10 150 190 170] \
             /P 3 0 R {widget} >>"
        );
        let page = answered(assembled(&[
            &catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            &field,
        ]));
        page.widgets
            .first()
            .expect("the field is on the page")
            .language
            .clone()
    };
    assert_eq!(of("/Lang (de-DE)", "").as_deref(), Some("de-DE"));
    assert_eq!(
        of("/Lang (de-DE)", "/Lang (fr-FR)").as_deref(),
        Some("fr-FR")
    );
    assert_eq!(of("/Lang (de-DE)", "/Lang ()"), None);
    assert_eq!(of("", ""), None);
}

/// A page publishes at most [`viewer_core::StructureCut::OPTIONS`] options, one count for every
/// widget that shows them, and says that it left some out (ADR 9762).
#[test]
fn a_pages_lists_hold_a_bounded_number_of_options_between_them() {
    let options = "(o)".repeat(1024);
    let page_of = |widgets: usize| {
        let kids: Vec<String> = (0..widgets)
            .map(|at| format!("{} 0 R", at.saturating_add(5)))
            .collect();
        let kids = kids.join(" ");
        let field = format!("<< /FT /Ch /T (list) /Opt [{options}] /V (o) /Kids [{kids}] >>");
        let page =
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{kids}] >>");
        let widget =
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [10 10 90 90] /P 3 0 R >>";
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            &page,
            &field,
        ];
        objects.extend(std::iter::repeat_n(widget, widgets));
        answered(assembled(&objects))
    };
    let published = |page: &PageStructure| -> usize {
        page.widgets
            .iter()
            .map(|widget| match &widget.control {
                Some(pdf_model::form::Control::Choice(choice)) => choice.options.len(),
                _ => 0,
            })
            .sum()
    };
    let within = page_of(64);
    assert_eq!(within.widgets.len(), 64);
    assert_eq!(published(&within), 65_536);
    assert!(within.cut.is_whole(), "{:?}", within.cut);
    let past = page_of(80);
    assert_eq!(past.widgets.len(), 80, "every widget is still offered");
    assert_eq!(published(&past), viewer_core::StructureCut::OPTIONS);
    assert!(past.cut.options, "{:?}", past.cut);
}

/// A page publishes at most [`viewer_core::StructureCut::FIELD_TEXT`] bytes of its fields' values,
/// one count for every widget that shows them, each with the places of its characters, and says
/// that it left some out (ADR 9934). A widget an element names and one none names are counted
/// alike.
#[test]
fn a_pages_fields_say_a_bounded_number_of_bytes_between_them() {
    const VALUE: usize = 1 << 13;
    // Each character of the value is one byte but the first, which is two, so the count runs out
    // inside a character where a page's last value is cut.
    let text = format!("\u{e4}{}", "o".repeat(VALUE.saturating_sub(2)));
    let stated = format!("\\344{}", "o".repeat(VALUE.saturating_sub(2)));
    let page_of = |widgets: usize, tagged: bool, before: usize| {
        let of = |first: usize| -> String {
            (0..widgets)
                .map(|at| format!("{} 0 R", at.saturating_add(first)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let kids = of(8);
        let elements = of(widgets.saturating_add(8));
        let structure = if tagged { "/StructTreeRoot 7 0 R" } else { "" };
        let catalog = format!(
            "<< /Type /Catalog /Pages 2 0 R {structure} /AcroForm << /Fields [4 0 R 6 0 R] \
             /DA (/Helv 1 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>"
        );
        let field = format!("<< /FT /Tx /T (long) /V ({stated}) /Kids [{kids}] >>");
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R {kids}] >>"
        );
        // A field whose own value takes `before` bytes of the count first.
        let first = format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (first) /V ({}) /Rect [10 100 90 110] \
             /P 3 0 R >>",
            "a".repeat(before)
        );
        let tree = format!("<< /Type /StructTreeRoot /K [{elements}] >>");
        let mut objects = vec![
            catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
            page,
            field,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
            first,
            tree,
        ];
        objects.extend((0..widgets).map(|_| {
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /Rect [10 10 90 20] /P 3 0 R >>"
                .to_owned()
        }));
        objects.extend((0..widgets).map(|at| {
            format!(
                "<< /Type /StructElem /S /Form /P 7 0 R /Pg 3 0 R /K << /Type /OBJR /Obj {} 0 R \
                 /Pg 3 0 R >> >>",
                at.saturating_add(8)
            )
        }));
        let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
        answered(assembled(&objects))
    };
    let shown = |page: &PageStructure| -> (usize, usize) {
        page.nodes
            .iter()
            .chain(&page.widgets)
            .map(|node| {
                let placed: usize = node.value_lines.iter().map(|line| line.text.len()).sum();
                (
                    node.value.as_ref().map_or(0, |value| value.text.len()),
                    placed,
                )
            })
            .fold((0, 0), |sum, one| {
                (sum.0.saturating_add(one.0), sum.1.saturating_add(one.1))
            })
    };
    let bound = viewer_core::StructureCut::FIELD_TEXT;
    let fits = bound / VALUE;
    for tagged in [false, true] {
        let within = page_of(fits, tagged, 0);
        assert_eq!(within.nodes.len(), if tagged { fits } else { 0 });
        assert_eq!(within.widgets.len(), if tagged { 1 } else { fits + 1 });
        assert_eq!(shown(&within).0, bound);
        assert!(shown(&within).1 > 0, "the characters have places");
        assert!(within.cut.is_whole(), "{:?}", within.cut);

        let past = page_of(fits + 2, tagged, 0);
        assert_eq!(
            past.nodes.len() + past.widgets.len(),
            fits + 3,
            "every widget is still offered"
        );
        assert_eq!(shown(&past).0, bound);
        assert!(shown(&past).1 <= bound);
        assert!(past.cut.field_text, "{:?}", past.cut);
        assert!(!past.cut.options, "{:?}", past.cut);
    }
    // One byte is left for the last value, which begins with a character of two.
    let inside = page_of(fits, false, VALUE - 1);
    let last = inside
        .widgets
        .last()
        .and_then(|widget| widget.value.as_ref())
        .expect("a text field");
    assert_eq!(last.text, "", "no part of a character");
    let whole = inside
        .widgets
        .get(1)
        .and_then(|widget| widget.value.as_ref())
        .expect("a text field");
    assert_eq!(whole.text, text);
    assert!(inside.cut.field_text, "{:?}", inside.cut);
}

/// However many annotations a page has, it answers with no more of them than
/// [`viewer_core::StructureCut::NODES`]: `pdf_model::tab_order` reads fewer. A confined worker's
/// answer past that number is refused, so an honest one must never reach it.
#[test]
fn a_page_answers_with_a_bounded_number_of_annotations() {
    let notes = viewer_core::StructureCut::NODES + 1;
    let annots: Vec<String> = (0..notes)
        .map(|at| format!("{} 0 R", at.saturating_add(4)))
        .collect();
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [{}] >>",
        annots.join(" ")
    );
    let note = "<< /Type /Annot /Subtype /Text /Contents (a) /Rect [10 10 30 30] /P 3 0 R >>";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        &page,
    ];
    objects.extend(std::iter::repeat_n(note, notes));
    let page = answered(assembled(&objects));
    assert!((1..=viewer_core::StructureCut::NODES).contains(&page.widgets.len()));
}
