//! The tree an assistive technology is handed, built from what `viewer-core` answers with.
//!
//! Plain data on both sides, so these run on every platform — which is the point of the crate
//! being in two halves. What the *bus* does with the result needs a session bus, so it is not
//! here: `src/bridge.rs`'s own tests hold the half of it that can be asked without one — that a
//! build with no adapter names its shortfall rather than doing nothing — and nothing in this tree
//! drives a real bus.

#![expect(
    clippy::panic,
    reason = "a test asserts; a failed assertion is the point"
)]

use accesskit::{Action, Node, NodeId, Role, TextDirection, Toggled};
use pdf_model::form::{Choice, ChoiceControl, Control, TextControl};
use pdf_model::structure::{
    Checked, FieldRole, HeaderScope, Nonstandard, PrintField, StandardType, TextDecoration,
    TextPosition,
};
use pdf_model::view::ShownValue;
use viewer_accessibility::{DocumentView, PageView, tree};
use viewer_core::{AccessibilityNode, Character, LineAlignment, TextLine};

/// One structure element, as `Query::AccessibilityTree` would answer with it.
///
/// Its type is read in the default namespace, as `Tree::mapped_role` reads an element that states
/// none; a case about another reading states it.
fn element(parent: Option<usize>, role: &str, name: &str) -> AccessibilityNode {
    AccessibilityNode {
        parent,
        role: role.to_owned(),
        standard: StandardType::read(role).ok_or(Nonstandard::Undefined),
        name: name.to_owned(),
        titled: false,
        substituted: false,
        language: None,
        name_languages: Vec::new(),
        quads: Vec::new(),
        header_scope: None,
        cell: None,
        summary: None,
        short: None,
        bounds: None,
        allocation: None,
        artifact: None,
        print_field: None,
        control: None,
        field_flags: viewer_core::FieldFlags::default(),
        value: None,
        value_lines: Vec::new(),
        annotation: None,
        annotation_place: None,
        link_target: None,
        headers: Vec::new(),
        continues_a_list: false,
        continued_from: None,
        interleaving: Vec::new(),
        lines: Vec::new(),
        drawn: None,
        enclosed_a_refusal: false,
        decoration: TextDecoration::None,
        decoration_colour: None,
        position: TextPosition::Normal,
        alignment: None,
        background: None,
    }
}

/// One `Form`, with the §12.7.5 control of the widget its object reference names.
fn form(control: Option<Control>) -> AccessibilityNode {
    AccessibilityNode {
        control,
        ..element(None, "Form", "")
    }
}

/// One `TH`, with the axis Table 384 states or §14.8.5.7 assumes for it.
fn header(parent: Option<usize>, name: &str, scope: Option<HeaderScope>) -> AccessibilityNode {
    AccessibilityNode {
        header_scope: scope,
        cell: None,
        ..element(parent, "TH", name)
    }
}

/// A page with nothing wrong with it and nothing on it.
fn view<'a>(nodes: &'a [AccessibilityNode], reports: &'a [String]) -> PageView<'a> {
    PageView {
        page: 0,
        label: None,
        bounds: [0.0, 0.0, 800.0, 1000.0],
        nodes,
        widgets: &[],
        // What `viewer_core` answers for such a list on a document that states no structure, and
        // on one whose structure reaches the list's elements.
        tagging: if nodes.is_empty() {
            viewer_core::Tagging::Untagged
        } else {
            viewer_core::Tagging::Reached
        },
        reports,
        readback: pdf_model::content::Shortfall::default(),
    }
}

/// The tree for a window showing one page, which is `SinglePage` and most of these tests.
fn built(page: PageView<'_>) -> accesskit::TreeUpdate {
    shown(&[page])
}

/// The tree for a window showing whichever pages are handed to it, which is Table 29's column.
fn shown(pages: &[PageView<'_>]) -> accesskit::TreeUpdate {
    tree::build(&DocumentView {
        window: "a window",
        document: "a document",
        pages: 3,
        viewport: (800.0, 1000.0),
        origin: (0.0, 0.0),
        shown: pages,
    })
}

/// Finds a node by identifier in an update.
fn node(update: &accesskit::TreeUpdate, id: NodeId) -> &Node {
    update
        .nodes
        .iter()
        .find(|(at, _)| *at == id)
        .map_or_else(|| panic!("{id:?} is in the update"), |(_, node)| node)
}

/// Every node named as a child is in the update, and the root is the window.
///
/// `accesskit::TreeUpdate` states the invariant itself — "[i]t is an error for any node in this
/// list to not be either the root or a child of another node" — and the AT-SPI adapter treats
/// the root specially only where its role is `Window`.
#[test]
fn the_root_is_a_window_and_every_child_named_is_present() {
    let nodes = [
        element(None, "P", "the first paragraph"),
        element(Some(0), "Span", "a span inside it"),
    ];
    let update = built(view(&nodes, &[]));
    assert_eq!(update.tree.as_ref().map(|tree| tree.root), Some(NodeId(0)));
    assert_eq!(update.focus, NodeId(0));
    assert_eq!(node(&update, NodeId(0)).role(), Role::Window);
    assert_eq!(node(&update, NodeId(1)).role(), Role::PdfRoot);

    let listed: Vec<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
    for (id, held) in &update.nodes {
        for child in held.children() {
            assert!(
                listed.contains(child),
                "{id:?} names {child:?}, which is not in the update"
            );
        }
    }
    // Every node but the root is somebody's child.
    for (id, _) in &update.nodes {
        if *id == NodeId(0) {
            continue;
        }
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, held)| held.children().contains(id)),
            "{id:?} is in the update and nothing is its parent"
        );
    }
}

/// §14.8.4's types reach the tree as roles, and a heading keeps its level.
#[test]
fn a_pages_elements_arrive_as_roles() {
    let nodes = [
        element(None, "H2", "A heading"),
        element(None, "P", "A paragraph"),
        element(None, "Figure", "a photograph of a bridge"),
    ];
    let update = built(view(&nodes, &[]));
    let heading = node(&update, NodeId(16));
    assert_eq!(heading.role(), Role::Heading);
    assert_eq!(heading.level(), Some(2));
    assert_eq!(heading.label(), Some("A heading"));
    assert_eq!(node(&update, NodeId(17)).role(), Role::Paragraph);
    assert_eq!(node(&update, NodeId(18)).role(), Role::Image);
}

/// ISO 32000-2 §14.8.4.5, Table 366: an `H`'s level is derived from the nesting within its
/// `Document` or `DocumentFragment`, one level per enclosing `Sect` (ADR 7365), while a `Title`,
/// which the same table gives no level, crosses without one.
#[test]
fn an_unnumbered_heading_crosses_at_the_level_its_sections_give_it() {
    let nodes = [
        element(None, "Document", ""),
        element(Some(0), "Title", "The book"),
        element(Some(0), "Sect", ""),
        element(Some(2), "H", "A chapter"),
        element(Some(2), "Sect", ""),
        element(Some(4), "H", "A section of it"),
    ];
    let update = built(view(&nodes, &[]));
    let title = node(&update, NodeId(17));
    assert_eq!(title.role(), Role::Heading);
    assert_eq!(title.level(), None);
    let chapter = node(&update, NodeId(19));
    assert_eq!(chapter.role(), Role::Heading);
    assert_eq!(chapter.level(), Some(1));
    let section = node(&update, NodeId(21));
    assert_eq!(section.role(), Role::Heading);
    assert_eq!(section.level(), Some(2));
    assert_eq!(section.label(), Some("A section of it"));
}

/// A `Sect` named by its Table 355 `/T` is a region a person can be taken to by that name, its
/// children still say what is in it, and a `Sect` without a title and a titled `Div` stay sections
/// (ADR 1405).
#[test]
fn a_titled_section_is_a_region_named_by_its_title() {
    let mut titled = element(None, "Sect", "Chapter 1");
    titled.titled = true;
    let mut division = element(None, "Div", "Sidebar");
    division.titled = true;
    let nodes = [
        titled,
        element(Some(0), "P", "The first paragraph."),
        element(None, "Sect", ""),
        division,
    ];
    let update = built(view(&nodes, &[]));
    let region = node(&update, NodeId(16));
    assert_eq!(region.role(), Role::Region);
    assert_eq!(region.label(), Some("Chapter 1"));
    assert_eq!(
        region.children(),
        [NodeId(17)],
        "a title substitutes nothing"
    );
    assert_eq!(node(&update, NodeId(18)).role(), Role::Section);
    assert_eq!(node(&update, NodeId(19)).role(), Role::Section);
    assert_eq!(node(&update, NodeId(19)).label(), Some("Sidebar"));
}

/// §14.9.3's `/Alt` replaces the element, so what is under it is not published as well.
///
/// > When applied to structure elements, the alternate description text (see 7.9.2.2, "Text
/// > string type") is a complete (or whole) word or phrase substitution for the current element.
///
/// A tree that carried both would have the picture described once by the author and once by
/// whatever text happened to be inside it.
#[test]
fn a_substitution_stops_the_walk() {
    let mut figure = element(None, "Figure", "a bar chart of quarterly revenue");
    figure.substituted = true;
    let nodes = [figure, element(Some(0), "Span", "Q1 Q2 Q3 Q4")];
    let update = built(view(&nodes, &[]));
    assert_eq!(
        node(&update, NodeId(16)).label(),
        Some("a bar chart of quarterly revenue")
    );
    assert_eq!(node(&update, NodeId(16)).children(), []);
    assert!(
        update.nodes.iter().all(|(id, _)| *id != NodeId(17)),
        "the span under a substitution is not published"
    );
}

/// An untagged page says so, which is a statement about the document rather than silence.
#[test]
fn an_untagged_page_says_that_the_document_states_no_structure() {
    let update = built(view(&[], &[]));
    let note = node(&update, NodeId(16));
    assert_eq!(note.role(), Role::Label);
    // A `Role::Label`'s accessible name comes from its *value*: see `tree::say`.
    let label = note.value().unwrap_or_default();
    assert!(label.contains("no logical structure"), "{label}");
    assert!(!label.contains("14.7"), "a person is read words: {label}");
}

/// What the page could not draw is in the tree, item by item.
///
/// The half of this round that is not a mapping: a person who cannot see the page is the one
/// person for whom "the title bar says two items were not drawn" is no answer at all.
#[test]
fn what_the_page_could_not_draw_is_in_the_tree() {
    let reports = [
        "an image using JPXDecode was not drawn".to_owned(),
        "a font could not be loaded, so 24 characters drew nothing".to_owned(),
    ];
    let nodes = [element(None, "P", "some text that did draw")];
    let update = built(view(&nodes, &reports));
    let status = node(&update, NodeId(3));
    assert_eq!(status.role(), Role::Status);
    assert_eq!(status.children().len(), 2);
    assert_eq!(
        node(&update, NodeId(1_000_001)).value(),
        Some("a font could not be loaded, so 24 characters drew nothing")
    );

    // And a page with nothing to report grows no such group.
    let quiet = built(view(&nodes, &[]));
    assert!(quiet.nodes.iter().all(|(id, _)| *id != NodeId(3)));
}

/// What the page could not be *read* as reaches the same group, and is not called a drawing fault.
///
/// **The one population for whom this is not a nicety.** A page whose codes ISO 32000-2 §9.10.2
/// cannot name draws perfectly and speaks short, so every other channel this program has says the
/// page is fine — `Interpretation::is_complete` is true and `Query::Reports` is empty. The
/// sentence has to say the words are missing and must not say the picture is wrong; ADR 0422.
#[test]
fn what_the_page_could_not_be_read_as_is_in_the_tree_and_is_not_a_refusal() {
    let nodes = [element(None, "P", "text that drew and cannot be read")];
    let short = PageView {
        readback: pdf_model::content::Shortfall {
            unnamed: pdf_model::content::UnnamedCodes {
                unlisted_name: 28,
                ..pdf_model::content::UnnamedCodes::default()
            },
            ..pdf_model::content::Shortfall::default()
        },
        ..view(&nodes, &[])
    };
    let update = built(short);
    let status = node(&update, NodeId(3));
    assert_eq!(status.role(), Role::Status);
    assert_eq!(status.children().len(), 1);
    let said = node(&update, NodeId(1_000_000))
        .value()
        .unwrap_or_default()
        .to_owned();
    assert!(said.contains("28"), "{said}");
    assert!(said.contains("cannot be read"), "{said}");
    assert!(
        !said.contains("not drawn"),
        "a code the standard leaves unnameable is not a mark this program failed to make: {said}"
    );

    // A glyph the font describes as empty is a space, and says nothing at all (ADR 0270).
    let spaces = PageView {
        readback: pdf_model::content::Shortfall {
            reaching_a_blank_glyph: 12,
            ..pdf_model::content::Shortfall::default()
        },
        ..view(&nodes, &[])
    };
    let quiet = built(spaces);
    assert!(quiet.nodes.iter().all(|(id, _)| *id != NodeId(3)));
}

/// An element's rectangle covers every quadrilateral it answered with.
#[test]
fn an_elements_bounds_cover_all_of_its_shapes() {
    let mut paragraph = element(None, "P", "two lines");
    paragraph.quads = vec![
        [10.0, 20.0, 110.0, 20.0, 110.0, 32.0, 10.0, 32.0],
        [10.0, 34.0, 90.0, 34.0, 90.0, 46.0, 10.0, 46.0],
    ];
    let nodes = [paragraph];
    let update = built(view(&nodes, &[]));
    let bounds = node(&update, NodeId(16))
        .bounds()
        .expect("it covers the lines");
    assert!((bounds.x0 - 10.0).abs() < 1e-6, "{bounds:?}");
    assert!((bounds.y0 - 20.0).abs() < 1e-6, "{bounds:?}");
    assert!((bounds.x1 - 110.0).abs() < 1e-6, "{bounds:?}");
    assert!((bounds.y1 - 46.0).abs() < 1e-6, "{bounds:?}");
}

/// An element that drew no text is placed by the rectangle its document states.
///
/// §14.8.5.4.3's `/BBox` is "the rectangle that completely encloses its visible content", and a
/// `Figure` is the element it exists for: nothing it draws is text, so `quads` is empty and
/// AccessKit would otherwise be handed a node with no place. Where both are present the measured
/// shapes win, which is [`tree`]'s own order — the picture on the screen is what this program
/// drew, and the attribute is a claim about a layout it has already carried out.
#[test]
fn a_figure_that_drew_no_text_is_placed_by_its_stated_bounds() {
    let mut figure = element(None, "Figure", "a chart of sales");
    figure.bounds = Some([12.0, 24.0, 212.0, 124.0]);
    let mut paragraph = element(None, "P", "a caption");
    paragraph.quads = vec![[10.0, 20.0, 110.0, 20.0, 110.0, 32.0, 10.0, 32.0]];
    paragraph.bounds = Some([0.0, 0.0, 400.0, 400.0]);
    let nodes = [figure, paragraph];
    let update = built(view(&nodes, &[]));

    let placed = node(&update, NodeId(16))
        .bounds()
        .expect("a figure with no shapes still has the rectangle its document states");
    assert!((placed.x0 - 12.0).abs() < 1e-6, "{placed:?}");
    assert!((placed.y0 - 24.0).abs() < 1e-6, "{placed:?}");
    assert!((placed.x1 - 212.0).abs() < 1e-6, "{placed:?}");
    assert!((placed.y1 - 124.0).abs() < 1e-6, "{placed:?}");

    let measured = node(&update, NodeId(17))
        .bounds()
        .expect("a paragraph is placed by what was drawn");
    assert!((measured.x1 - 110.0).abs() < 1e-6, "{measured:?}");
}

/// An element that drew no text and states no `/BBox` is placed by what its content drew.
///
/// §14.8.3.3's content rectangle, which `viewer_core::AccessibilityNode::drawn` carries: "derived
/// from the shape of the enclosed content", for exactly the elements neither of the other two
/// statements answers for. Without it such a node reaches AT-SPI implementing no `Component`
/// interface at all, which is what "no place" looks like from the outside.
///
/// The second half is the ordering, and it is ADR 0301's argument one mark further along: where a
/// producer *also* wrote a rectangle, the marks win, because the attribute is a claim about a
/// layout this program has already carried out. `doc/PDF20_AN001-BPC.pdf` states
/// `[-32768 -32768 32767 32767]` for a figure, which is the shape of that claim going wrong.
///
/// The third is the element that has **both** kinds of mark, and the text does not win (ADR 0768).
/// §14.8.5.4.5 states the derivation for that element too — "[f]or an ILSE that contains a mixture
/// of elements, the height of the content rectangle shall be determined by … finding the extreme
/// top and bottom for all elements" — so a figure whose only text is its caption is not placed on
/// the caption. Over the pdf.js corpus, `doc/corpora/` and `doc/` — 1245 documents, 153 of them
/// tagged — 3032 elements enclose marks reaching outside their text, 1885 of them by more than a
/// tenth of the area (`pdf-model --example element_bounds_census`).
#[test]
fn an_element_with_no_text_and_no_stated_bounds_is_placed_by_what_it_drew() {
    let mut figure = element(None, "Figure", "a chart of sales");
    figure.drawn = Some([12.0, 24.0, 212.0, 124.0]);
    let mut plane = element(
        None,
        "Figure",
        "a figure whose producer wrote the whole plane",
    );
    plane.bounds = Some([0.0, 0.0, 400.0, 400.0]);
    plane.drawn = Some([10.0, 10.0, 30.0, 30.0]);
    // A figure whose caption is its only text and whose picture is drawn beside it: the two
    // together are what the element encloses.
    let mut captioned = element(None, "Figure", "sales, with a caption");
    captioned.quads = vec![[10.0, 20.0, 110.0, 20.0, 110.0, 32.0, 10.0, 32.0]];
    captioned.drawn = Some([10.0, 40.0, 300.0, 240.0]);
    let nodes = [figure, plane, captioned];
    let update = built(view(&nodes, &[]));

    let placed = node(&update, NodeId(16))
        .bounds()
        .expect("a figure with no shapes and no attribute still has what it drew");
    assert!((placed.x0 - 12.0).abs() < 1e-6, "{placed:?}");
    assert!((placed.y1 - 124.0).abs() < 1e-6, "{placed:?}");

    let over_the_claim = node(&update, NodeId(17))
        .bounds()
        .expect("the figure has both statements");
    assert!(
        (over_the_claim.x1 - 30.0).abs() < 1e-6,
        "the marks win over the producer's rectangle: {over_the_claim:?}"
    );

    let mixture = node(&update, NodeId(18))
        .bounds()
        .expect("a figure with a caption is placed by both of them");
    assert!(
        (mixture.x0 - 10.0).abs() < 1e-6
            && (mixture.y0 - 20.0).abs() < 1e-6
            && (mixture.x1 - 300.0).abs() < 1e-6
            && (mixture.y1 - 240.0).abs() < 1e-6,
        "the caption and the picture are both the element's content: {mixture:?}"
    );
}

/// A cell whose only content is a widget places the row and the table above it.
///
/// §14.8.5.4.5 derives a container's content rectangle from the elements it contains — "the sum of
/// the heights of all BLSEs it contains" — so an element whose own sequences marked nothing is
/// placed by what it encloses, however that was placed. The witness this is modelled on is
/// `annotation-text-widget.pdf`, where ten container nodes report the union of their widgets'
/// rectangles, read back off a real AT-SPI bus (ADR 0768).
#[test]
fn a_container_whose_content_marked_nothing_is_placed_by_what_it_encloses() {
    let row = element(None, "TR", "");
    let cell = element(Some(0), "TD", "");
    let mut widget = element(Some(1), "Form", "");
    // §12.5.2's rectangle, the route ADR 0338 gave an element whose content is an annotation.
    widget.bounds = Some([20.0, 30.0, 120.0, 50.0]);
    let nodes = [row, cell, widget];
    let update = built(view(&nodes, &[]));

    for id in [NodeId(16), NodeId(17), NodeId(18)] {
        let placed = node(&update, id)
            .bounds()
            .expect("the widget's rectangle places the cell and the row as well as itself");
        assert!(
            (placed.x0 - 20.0).abs() < 1e-6 && (placed.x1 - 120.0).abs() < 1e-6,
            "{id:?}: {placed:?}"
        );
    }
}

/// §12.4.2's page label names the page where the document states one.
#[test]
fn the_page_is_named_by_its_label_where_there_is_one() {
    let mut labelled = view(&[], &[]);
    labelled.label = Some("iii");
    labelled.page = 2;
    let update = built(labelled);
    let name = node(&update, NodeId(2)).label().unwrap_or_default();
    assert!(name.contains("iii"), "{name}");
    assert!(name.contains("3 of 3"), "{name}");
}

/// A static-text node carries its text where AT-SPI will look for it.
///
/// `accesskit_consumer`'s `label_comes_from_value` is `role == Role::Label` and nothing else, so
/// the one role this mapping uses for text that is only text is also the one whose `label` an
/// assistive technology never reads. Asserted here because it is not visible in the shape of the
/// tree — the first end-to-end run of this bridge put every `Label` on the bus with an empty
/// name (ADR 0214).
#[test]
fn a_static_text_node_puts_its_text_in_the_value() {
    let nodes = [element(None, "Span", "a run of text")];
    let update = built(view(&nodes, &[]));
    let span = node(&update, NodeId(16));
    assert_eq!(span.role(), Role::Label);
    assert_eq!(span.value(), Some("a run of text"));
    assert_eq!(span.label(), None);

    // And a role that is not `Label` keeps its text in the label, which is where that role's
    // name comes from.
    let paragraphs = [element(None, "P", "a paragraph")];
    let update = built(view(&paragraphs, &[]));
    assert_eq!(node(&update, NodeId(16)).label(), Some("a paragraph"));
}

/// A header cell's axis decides its role, and the axis the platform cannot say is said in words.
///
/// ISO 32000-2 §14.8.4.8.3 makes a `TH` a cell "describing one or more rows, columns or rows and
/// columns of the table", and Table 384's `/Scope` is which. AccessKit has a role for two of the
/// three; the third — and a cell whose axis could not be determined at all — are described rather
/// than guessed at, which is what `role.rs` argues.
#[test]
fn a_header_cells_axis_decides_its_role_and_the_rest_is_said_in_words() {
    let nodes = [
        header(None, "Region", Some(HeaderScope::Row)),
        header(None, "2024", Some(HeaderScope::Column)),
        header(None, "corner", Some(HeaderScope::Both)),
        header(None, "loose", None),
    ];
    let update = built(view(&nodes, &[]));

    let row = node(&update, NodeId(16));
    assert_eq!(row.role(), Role::RowHeader);
    assert_eq!(row.description(), None, "nothing was lost");
    assert_eq!(node(&update, NodeId(17)).role(), Role::ColumnHeader);
    assert_eq!(node(&update, NodeId(17)).description(), None);

    // `Both` has no role in AccessKit and none in AT-SPI either, so the loss is stated.
    let both = node(&update, NodeId(18));
    assert_eq!(both.role(), Role::ColumnHeader);
    assert!(
        both.description().is_some_and(|note| note.contains("both")),
        "{:?}",
        both.description()
    );

    // And an axis this reader could not determine says so rather than passing for a column's.
    let unknown = node(&update, NodeId(19));
    assert_eq!(unknown.role(), Role::ColumnHeader);
    assert!(
        unknown
            .description()
            .is_some_and(|note| note.contains("not known")),
        "{:?}",
        unknown.description()
    );
}

/// A host speaks what the reading side resolved and never reads the name again: a foreign
/// namespace's `Table`, which `Tree::mapped_role` answers as no standard type, is published as a
/// group described as that namespace's word — not as a table because the string matches — and a
/// circular role map says so (ADR 2028).
#[test]
fn a_homonym_crosses_as_what_the_tree_resolved() {
    let nodes = [
        AccessibilityNode {
            standard: Err(Nonstandard::Foreign),
            ..element(None, "Table", "")
        },
        AccessibilityNode {
            standard: Err(Nonstandard::Circular),
            ..element(None, "Left", "")
        },
    ];
    let update = built(view(&nodes, &[]));
    let homonym = node(&update, NodeId(16));
    assert_eq!(homonym.role(), Role::Group, "not Role::Table");
    assert!(
        homonym
            .description()
            .is_some_and(|note| note.contains("not a standard structure namespace")),
        "{:?}",
        homonym.description()
    );
    let circular = node(&update, NodeId(17));
    assert!(
        circular
            .description()
            .is_some_and(|note| note.contains("role map returns")),
        "{:?}",
        circular.description()
    );
}

/// §14.8.6.3's `MathML` namespace needs no role map, so a `Formula > math > mi(x)` tree whose
/// `math` and `mi` are in it publishes `math` as the platform's math role and puts no sentence
/// about an unmapped namespace on any of the three nodes; `mi` is named as `MathML`'s word
/// (ADR 8926).
#[test]
fn a_mathml_formula_crosses_as_mathematics_rather_than_as_a_defect() {
    let nodes = [
        element(None, "Formula", ""),
        AccessibilityNode {
            standard: Err(Nonstandard::MathMl),
            ..element(Some(0), "math", "")
        },
        AccessibilityNode {
            standard: Err(Nonstandard::MathMl),
            ..element(Some(1), "mi", "x")
        },
    ];
    let update = built(view(&nodes, &[]));
    let math = node(&update, NodeId(17));
    assert_eq!(math.role(), Role::Math);
    for id in [16, 17, 18] {
        let described = node(&update, NodeId(id)).description();
        assert!(
            !described.is_some_and(|note| note.contains("not a standard structure namespace")),
            "{id}: {described:?}"
        );
    }
    let identifier = node(&update, NodeId(18)).description();
    assert!(
        identifier.is_some_and(|note| note.contains("MathML element mi")),
        "{identifier:?}"
    );
}

/// A cell's header cells reach a person, in the order §14.8.4.8.3 builds them in.
///
/// Table 384's `/Short` says what this is for — "for each table cell the applicable header cells
/// are read to the user in order to allow that user to understand the content of the table cell" —
/// and on this platform the description is the channel that gets there. See `tree::headers` for
/// why it is not the `labelled_by` relation.
#[test]
fn a_cells_header_cells_are_said_in_the_order_the_clause_builds_them() {
    let mut cell = element(None, "TD", "1.4 million");
    cell.headers = vec![1, 2];
    let nodes = [
        cell,
        header(None, "France", Some(HeaderScope::Row)),
        header(None, "Population", Some(HeaderScope::Column)),
    ];
    let update = built(view(&nodes, &[]));
    assert_eq!(
        node(&update, NodeId(16)).description(),
        Some("headers, most specific first: France, Population")
    );

    // A cell with no headers says nothing, and a header cell that lost something to the platform
    // keeps saying it beside its own headers rather than instead of them.
    assert_eq!(node(&update, NodeId(17)).description(), None);
    let mut corner = header(None, "corner", Some(HeaderScope::Both));
    corner.headers = vec![1];
    let both = [corner, header(None, "Region", Some(HeaderScope::Row))];
    let update = built(view(&both, &[]));
    let note = node(&update, NodeId(16)).description().unwrap_or_default();
    assert!(note.contains("both"), "{note}");
    assert!(
        note.contains("headers, most specific first: Region"),
        "{note}"
    );
}

/// A header cell whose words are in a `P` inside it is still said by name.
///
/// Found by reading the tree back off a real bus rather than in a test: `bug2014080.pdf` puts each
/// cell's text in a paragraph within the cell, so every `TH` in it has an empty
/// `AccessibilityNode::name` — which is right, because that field is the element's own text and
/// not its subtree's. A cell *named as a header* is the one place the subtree is what is wanted,
/// because nothing else will descend into it to say the words.
#[test]
fn a_header_cell_whose_text_is_in_a_child_is_still_named() {
    let mut cell = element(None, "TD", "23");
    cell.headers = vec![1];
    let nodes = [
        cell,
        header(None, "", Some(HeaderScope::Column)),
        element(Some(1), "P", "Sydney"),
    ];
    let update = built(view(&nodes, &[]));
    let note = node(&update, NodeId(16)).description().unwrap_or_default();
    assert!(
        note.contains("headers, most specific first: Sydney"),
        "{note}"
    );
}

/// Table 384's `/Summary` reaches a person as the table node's description.
///
/// §14.8.5.7 wrote the entry "[f]or use in non-visual rendering such as speech or braille", and
/// the description is this platform's channel for a sentence *about* an element — the same
/// argument `tree::headers` makes. It does not ride the name, because the name is what the
/// table's own content said and this is what its author said about it.
#[test]
fn a_tables_summary_is_said_in_its_description() {
    let mut table = element(None, "Table", "");
    table.summary = Some("sales by region and quarter".to_owned());
    let nodes = [table];
    let update = built(view(&nodes, &[]));
    let built_table = node(&update, NodeId(16));
    assert_eq!(built_table.role(), Role::Table);
    assert_eq!(
        built_table.description(),
        Some("summary: sales by region and quarter")
    );
}

/// §14.8.5.5's continuation is said to a person and pointed at for a client.
///
/// Three lists: one that continues nothing, one that continues it — which is a document with two
/// `L` elements and other content between them, the shape Table 382's two entries exist for — and
/// one whose predecessor is not on this page, which is what a list split across a page boundary
/// looks like from here.
///
/// Both halves are checked because they carry different facts. The **description** is what a
/// listener hears, and the two sentences differ: a client that can follow the relation is told
/// where to go, and one that cannot is at least told the numbering did not start again. The
/// **relation** runs the other way round from the attribute — `FlowTo` is published on the
/// element the reading leaves — so the list that states nothing is the one that carries it.
#[test]
fn a_list_that_continues_another_says_so_and_points_at_it() {
    let mut second = element(None, "L", "");
    second.continues_a_list = true;
    second.continued_from = Some(0);
    let mut elsewhere = element(None, "L", "");
    elsewhere.continues_a_list = true;
    let nodes = [element(None, "L", ""), second, elsewhere];
    let update = built(view(&nodes, &[]));

    let first = node(&update, NodeId(16));
    assert_eq!(first.role(), Role::List);
    assert_eq!(
        first.flow_to(),
        [NodeId(17)],
        "the reading flows from the earlier list to the one that carries it on"
    );
    assert_eq!(first.description(), None, "and it continues nothing itself");

    let carried_on = node(&update, NodeId(17));
    assert_eq!(
        carried_on.description(),
        Some("a continuation of an earlier list on this page")
    );
    assert!(
        carried_on.flow_to().is_empty(),
        "nothing continues the last list of the run"
    );

    assert_eq!(
        node(&update, NodeId(18)).description(),
        Some("a continuation of an earlier list"),
        "a predecessor on another page is still a continuation worth saying"
    );
}

/// Table 384's `/Short` speaks in the repetition, and the header cell keeps its own content.
///
/// The entry exists for one moment — "[i]t can become cumbersome for a user to repeatedly have
/// to listen to the full contents of a TH structure element" — so it substitutes where the
/// header is repeated in front of a cell it describes, and nowhere else: a person who moves to
/// the header cell itself still hears what it says. The subtree walk is skipped whole, which is
/// what the `P` inside the header is here to pin.
#[test]
fn a_headers_short_form_speaks_in_front_of_the_cells_it_describes() {
    let mut cell = element(None, "TD", "23");
    cell.headers = vec![1];
    let mut th = header(None, "the fiscal year 2023", Some(HeaderScope::Column));
    th.short = Some("FY23".to_owned());
    let nodes = [cell, th, element(Some(1), "P", "restated")];
    let update = built(view(&nodes, &[]));
    let note = node(&update, NodeId(16)).description().unwrap_or_default();
    assert!(
        note.contains("headers, most specific first: FY23"),
        "the stated short form is what the repetition says: {note}"
    );
    assert!(
        !note.contains("restated"),
        "a shortened header's subtree is not walked for the repetition: {note}"
    );
    assert_eq!(
        node(&update, NodeId(17)).label(),
        Some("the fiscal year 2023"),
        "the header cell's own node keeps its full content"
    );
}

/// §14.8.4.7.2's `Form` becomes the control its widget is, with the state a toggling one has.
///
/// Table 368 makes the type one that "[e]ncloses a PDF widget annotation and associated content,
/// if any" — Errata Collection 3's Issue #437 — and requires one per widget: "[i]n a tagged PDF,
/// Form shall be used for each PDF widget annotation that belongs to the real content of the
/// document". So it is a control, and a group was the wrong answer for all 272 of the corpus's.
#[test]
fn a_form_element_becomes_the_control_its_widget_annotation_is() {
    let combo = |combo: bool, editable: bool| {
        Control::Choice(ChoiceControl {
            combo,
            editable,
            ..ChoiceControl::default()
        })
    };
    let text = |multiline: bool, password: bool| {
        Control::Text(TextControl {
            multiline,
            password,
            ..TextControl::default()
        })
    };
    let role = |control: Option<Control>| {
        let nodes = [form(control)];
        node(&built(view(&nodes, &[])), NodeId(16)).role()
    };

    assert_eq!(role(Some(Control::PushButton)), Role::Button);
    assert_eq!(role(Some(Control::CheckBox { on: false })), Role::CheckBox);
    assert_eq!(
        role(Some(Control::RadioButton {
            on: false,
            no_toggle_to_off: false,
            in_unison: false,
        })),
        Role::RadioButton
    );
    assert_eq!(role(Some(text(false, false))), Role::TextInput);
    assert_eq!(role(Some(text(true, false))), Role::MultilineTextInput);
    // Table 231 bit 14 before bit 13: a control that echoed a password because the file also
    // asked for multiple lines is the one mistake here that cannot be taken back.
    assert_eq!(role(Some(text(true, true))), Role::PasswordInput);
    assert_eq!(role(Some(combo(false, false))), Role::ListBox);
    assert_eq!(role(Some(combo(true, false))), Role::ComboBox);
    assert_eq!(role(Some(combo(true, true))), Role::EditableComboBox);

    // §12.7.5.5's signature and a field stating no `/FT` keep the group and say why, which is
    // this crate's rule for every distinction the platform cannot carry.
    for control in [Control::Signature, Control::Unstated] {
        let nodes = [form(Some(control))];
        let built = built(view(&nodes, &[]));
        assert_eq!(node(&built, NodeId(16)).role(), Role::Group);
        assert!(
            node(&built, NodeId(16)).description().is_some(),
            "a loss the platform cannot carry is named rather than silent"
        );
    }
    // And a `Form` this program could not follow to a widget.
    let nodes = [form(None)];
    let built = built(view(&nodes, &[]));
    assert_eq!(node(&built, NodeId(16)).role(), Role::Group);
    assert!(node(&built, NodeId(16)).description().is_some());
}

/// A check box says whether it is ticked, which is half of what the control means.
///
/// §12.7.5.2.3's field "toggles between two states, on and off", and `pdf_model::form` has already
/// resolved which through Table 226's `/V` and this view's own edits — so a box a person has just
/// clicked reaches the bus as clicked.
#[test]
fn a_toggling_button_carries_its_state_and_nothing_else_does() {
    let toggled = |control: Control| {
        let nodes = [form(Some(control))];
        node(&built(view(&nodes, &[])), NodeId(16)).toggled()
    };
    assert_eq!(toggled(Control::CheckBox { on: true }), Some(Toggled::True));
    assert_eq!(
        toggled(Control::CheckBox { on: false }),
        Some(Toggled::False)
    );
    assert_eq!(
        toggled(Control::RadioButton {
            on: true,
            no_toggle_to_off: true,
            in_unison: false,
        }),
        Some(Toggled::True)
    );
    // §12.7.5.3's text field is neither on nor off, and saying `false` would be an answer to a
    // question the clause does not ask.
    assert_eq!(toggled(Control::Text(TextControl::default())), None);
    assert_eq!(toggled(Control::PushButton), None);
    assert_eq!(
        node(
            &built(view(&[element(None, "P", "a paragraph")], &[])),
            NodeId(16)
        )
        .toggled(),
        None
    );
}

/// One paragraph of laid-out text, with each character a `width`-wide box on one baseline.
fn typed(text: &str, origin: (f32, f32), width: f32) -> AccessibilityNode {
    let mut characters = Vec::new();
    for (index, letter) in text.chars().enumerate() {
        let count = u16::try_from(index).unwrap_or(u16::MAX);
        let at = origin.0 + f32::from(count) * width;
        characters.push(Character {
            bytes: letter.len_utf8(),
            bounds: [at, origin.1, at + width, origin.1 + 10.0],
        });
    }
    AccessibilityNode {
        interleaving: Vec::new(),
        lines: vec![TextLine {
            text: text.to_owned(),
            characters,
            languages: Vec::new(),
        }],
        ..element(None, "P", text)
    }
}

/// A paragraph's own text reaches the platform as a run a caret can move through.
///
/// The three arrays are what `org.a11y.atspi.Text` is built out of, and the invariant each of
/// them has to keep is asserted rather than assumed: the lengths sum to the value, the positions
/// are measured from the run's own edge, and there is one of each per character.
#[test]
fn a_paragraphs_own_text_reaches_the_platform_as_a_run() {
    let nodes = [typed("two words", (100.0, 50.0), 6.0)];
    let update = built(view(&nodes, &[]));
    let paragraph = node(&update, NodeId(16));
    assert_eq!(paragraph.role(), Role::Paragraph);
    assert_eq!(paragraph.children(), [NodeId(2_000_000)]);
    let run = node(&update, NodeId(2_000_000));
    assert_eq!(run.role(), Role::TextRun);
    assert_eq!(run.value(), Some("two words"));
    assert_eq!(run.text_direction(), Some(TextDirection::LeftToRight));
    assert_eq!(run.character_lengths().len(), 9);
    assert_eq!(
        usize::from(run.character_lengths().iter().copied().sum::<u8>()),
        "two words".len(),
        "AccessKit requires the lengths to sum to the value's bytes"
    );
    // The run begins at x = 100, so the first character stands at 0 and each is one width along.
    assert_eq!(
        run.character_positions(),
        Some([0.0, 6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 42.0, 48.0].as_slice())
    );
    assert_eq!(run.character_widths().map(<[f32]>::len), Some(9));
    // "two" begins at character 0 and "words" at 4, the space belonging to the word before it.
    assert_eq!(run.word_starts(), [0, 4]);
}

/// A change of language inside a line reaches the platform as a run of its own in that language
/// (ISO 32000-2 §14.9.2.3, ADR 8950).
///
/// `accesskit_atspi_common` publishes a run's language as AT-SPI's `language` text attribute, so
/// the French word is a run stating `fr-FR` and the English around it states nothing and inherits
/// the paragraph's. Before, the line was one run and no node carried `fr-FR`.
#[test]
fn a_change_of_language_inside_a_line_is_a_run_in_that_language() {
    let mut paragraph = typed("good bonjour day", (0.0, 0.0), 5.0);
    paragraph.language = Some("en-GB".to_owned());
    if let Some(line) = paragraph.lines.first_mut() {
        line.languages = vec![
            (0, "en-GB".to_owned()),
            (5, "fr-FR".to_owned()),
            (13, "en-GB".to_owned()),
        ];
    }
    let update = built(view(&[paragraph], &[]));
    let element = node(&update, NodeId(16));
    assert_eq!(element.language(), Some("en-GB"));
    let runs: Vec<(Option<&str>, Option<&str>)> = element
        .children()
        .iter()
        .map(|id| node(&update, *id))
        .map(|run| (run.value(), run.language()))
        .collect();
    assert_eq!(
        runs,
        [
            (Some("good "), Some("en-GB")),
            (Some("bonjour "), Some("fr-FR")),
            (Some("day"), Some("en-GB")),
        ]
    );
    // A line wholly in its element's language stays one run and states none of its own.
    let plain = built(view(&[typed("one language", (0.0, 0.0), 5.0)], &[]));
    let run = node(&plain, NodeId(2_000_000));
    assert_eq!((run.value(), run.language()), (Some("one language"), None));
}

/// Table 380's decoration and position reach the platform on the element's own runs, and only
/// there (ADR 2384).
///
/// `accesskit_consumer` inherits a text decoration down its tree, and §14.8.5.4.4 says
/// `/TextDecorationType` "shall not apply to nested BLSEs" — so the paragraph's node carries
/// nothing and its run carries both, with the stated colour.
#[test]
fn a_decoration_and_a_position_reach_the_platform_on_the_runs() {
    let nodes = [AccessibilityNode {
        decoration: TextDecoration::LineThrough,
        decoration_colour: Some([1.0, 0.0, 0.5]),
        position: TextPosition::Sup,
        ..typed("struck", (0.0, 0.0), 5.0)
    }];
    let update = built(view(&nodes, &[]));
    let paragraph = node(&update, NodeId(16));
    assert_eq!(paragraph.strikethrough(), None);
    assert_eq!(paragraph.vertical_offset(), None);
    let run = node(&update, NodeId(2_000_000));
    let line = run.strikethrough().map(|line| (line.style, line.color));
    assert_eq!(
        line,
        Some((
            accesskit::TextDecorationStyle::Solid,
            accesskit::Color {
                red: 255,
                green: 0,
                blue: 128,
                alpha: 255
            }
        ))
    );
    assert_eq!(run.underline(), None);
    assert_eq!(
        run.vertical_offset(),
        Some(accesskit::VerticalOffset::Superscript)
    );
    let plain = built(view(&[typed("plain", (0.0, 0.0), 5.0)], &[]));
    let run = node(&plain, NodeId(2_000_000));
    assert_eq!((run.underline(), run.vertical_offset()), (None, None));
}

/// Table 379's `/TextAlign`, turned into a page edge by `viewer_core`, reaches the platform on the
/// element's runs and not on its node, as Table 380's decoration does (ADR 3191); an element whose
/// document states no alignment has none set, rather than the cell's `Start` default.
#[test]
fn an_alignment_reaches_the_platform_on_the_runs() {
    let nodes = [AccessibilityNode {
        alignment: Some(LineAlignment::Center),
        ..typed("centred", (0.0, 0.0), 5.0)
    }];
    let update = built(view(&nodes, &[]));
    assert_eq!(node(&update, NodeId(16)).text_align(), None);
    assert_eq!(
        node(&update, NodeId(2_000_000)).text_align(),
        Some(accesskit::TextAlign::Center)
    );
    let plain = built(view(&[typed("plain", (0.0, 0.0), 5.0)], &[]));
    assert_eq!(node(&plain, NodeId(2_000_000)).text_align(), None);
}

/// Table 378's `/BackgroundColor`, as `viewer_core` resolved what shows behind an element's text,
/// reaches the platform on the element's runs, where AT-SPI's `bg-color` is read from, and not on
/// its node; an element under no stated colour has none set (ADR 3278).
#[test]
fn a_background_colour_reaches_the_platform_on_the_runs() {
    let nodes = [AccessibilityNode {
        background: Some([1.0, 0.5, 0.0]),
        ..typed("on yellow", (0.0, 0.0), 5.0)
    }];
    let update = built(view(&nodes, &[]));
    assert_eq!(node(&update, NodeId(16)).background_color(), None);
    assert_eq!(
        node(&update, NodeId(2_000_000)).background_color(),
        Some(accesskit::Color {
            red: 255,
            green: 128,
            blue: 0,
            alpha: 255
        })
    );
    let plain = built(view(&[typed("plain", (0.0, 0.0), 5.0)], &[]));
    assert_eq!(node(&plain, NodeId(2_000_000)).background_color(), None);
}

/// The page is the node that carries the text, and that is a platform's requirement.
///
/// `accesskit_consumer::Node::supports_text_ranges` answers `true` only for a text input or for
/// `Label`, `Document` or `Terminal`, so no §14.8.4 role this crate maps to could carry AT-SPI's
/// `Text` — a `Paragraph` cannot. The page node is this program's own rather than a structure
/// element's, which is why it is the one that may take the role. See `tree`'s documentation.
#[test]
fn the_page_is_the_node_a_caret_moves_through() {
    let nodes = [typed("a line", (0.0, 0.0), 5.0)];
    let update = built(view(&nodes, &[]));
    assert_eq!(node(&update, NodeId(2)).role(), Role::Document);
}

/// A line longer than one run's arrays becomes several runs of one line, joined.
#[test]
fn a_long_line_becomes_runs_that_say_they_are_one_line() {
    let long = "x".repeat(300);
    let nodes = [typed(&long, (0.0, 0.0), 1.0)];
    let update = built(view(&nodes, &[]));
    let first = node(&update, NodeId(2_000_000));
    let second = node(&update, NodeId(2_000_001));
    assert_eq!(first.character_lengths().len(), 255);
    assert_eq!(second.character_lengths().len(), 45);
    assert_eq!(first.next_on_line(), Some(NodeId(2_000_001)));
    assert_eq!(second.previous_on_line(), Some(NodeId(2_000_000)));
}

/// §14.8.2.2's artifact is not somewhere a caret goes, for the reason it is not spoken.
#[test]
fn an_artifact_has_no_run_to_move_through() {
    let artifact = AccessibilityNode {
        role: "Artifact".to_owned(),
        standard: Ok(StandardType::Artifact),
        ..typed("page 7", (0.0, 0.0), 5.0)
    };
    let update = built(view(&[artifact], &[]));
    assert!(
        !update
            .nodes
            .iter()
            .any(|(_, held)| held.role() == Role::TextRun),
        "an artifact's words are not the document's content (ISO 32000-2 §14.8.2.2)"
    );
}

/// Table 385's kind and subtype are what the update says about a node that has no name.
///
/// ISO 32000-2 §14.8.2.2.1 leaves the decision to the consumer — "[a] text-to-speech engine, for
/// instance, may decide not to speak running heads or page numbers when the page is turned" — and
/// a consumer can only decide about what it was told. **This reaches the raw update and no
/// further**: an `Artifact` is a `GenericContainer`, which the AT-SPI adapter's `common_filter`
/// removes with its description, so nothing here shows the sentence reaching a person on a bus. The three elements here are the three
/// answers there are: a folio stating both entries, a footnote rule stating only its type, and a
/// generic artifact stating neither, which the role has already described and which therefore
/// says nothing more.
#[test]
fn an_artifact_says_which_kind_of_artifact_it_is() {
    let folio = AccessibilityNode {
        role: "Artifact".to_owned(),
        artifact: Some(pdf_model::structure::Artifact {
            kind: Some(pdf_model::structure::ArtifactKind::Pagination),
            subtype: Some("PageNum".to_owned()),
            bbox: None,
            attached: [false; 4],
        }),
        ..element(None, "Artifact", "")
    };
    let rule = AccessibilityNode {
        artifact: Some(pdf_model::structure::Artifact {
            kind: Some(pdf_model::structure::ArtifactKind::Layout),
            ..pdf_model::structure::Artifact::default()
        }),
        ..element(None, "Artifact", "")
    };
    let generic = AccessibilityNode {
        artifact: Some(pdf_model::structure::Artifact::default()),
        ..element(None, "Artifact", "")
    };
    let update = built(view(&[folio, rule, generic], &[]));
    assert_eq!(
        node(&update, NodeId(16)).description(),
        Some("pagination artifact of subtype PageNum")
    );
    assert_eq!(
        node(&update, NodeId(17)).description(),
        Some("layout artifact")
    );
    assert_eq!(
        node(&update, NodeId(18)).description(),
        None,
        "a generic artifact is what the role already says, and repeating it is noise"
    );
}

/// Text drawn right to left is measured from the run's right edge, which is where a caret is.
#[test]
fn a_line_that_runs_the_other_way_says_so_and_measures_from_the_other_edge() {
    let mut backwards = typed("abc", (0.0, 0.0), 10.0);
    if let Some(line) = backwards.lines.first_mut() {
        line.characters.reverse();
        line.text = "cba".to_owned();
    }
    let update = built(view(&[backwards], &[]));
    let run = node(&update, NodeId(2_000_000));
    assert_eq!(run.text_direction(), Some(TextDirection::RightToLeft));
    // The character drawn last sits at x = 0 and the run's right edge is at 30, so the three
    // stand 0, 10 and 20 along the direction they are read in.
    assert_eq!(
        run.character_positions(),
        Some([0.0, 10.0, 20.0].as_slice())
    );
}

/// An element with a place says a client may scroll to it; one with none says nothing.
///
/// The condition is the answerable one rather than the plausible one: `Command::Scroll` takes a
/// rectangle, and an element that marked no text and states no Table 379 `/BBox` names none.
#[test]
fn an_element_that_has_a_place_invites_being_scrolled_to() {
    let placed = AccessibilityNode {
        bounds: Some([10.0, 20.0, 30.0, 40.0]),
        ..element(None, "Figure", "a chart")
    };
    let nowhere = element(None, "Div", "");
    let update = built(view(&[placed, nowhere], &[]));
    assert!(node(&update, NodeId(16)).supports_action(Action::ScrollIntoView));
    assert!(!node(&update, NodeId(17)).supports_action(Action::ScrollIntoView));
}

/// An element whose content is an annotation says a client may click it, and a paragraph does not.
///
/// §12.5.1: "[w]hen the user activates the annotation by clicking it, it exhibits its associated
/// object". Table 368 gives three structure types whose content is an annotation, and §14.7.5.3's
/// object reference is how each names one — which is what `AccessibilityNode::annotation` carries.
/// `accesskit_atspi_common` puts `org.a11y.atspi.Action` on a node only where `Action::Click` is
/// declared, so this is the one of the three declarations that decides whether the request can
/// arrive at all.
#[test]
fn an_element_that_is_an_annotation_invites_a_click() {
    let widget = AccessibilityNode {
        annotation: Some(pdf_syntax::ObjectId::new(12, 0)),
        annotation_place: None,
        link_target: None,
        bounds: Some([10.0, 20.0, 30.0, 40.0]),
        ..form(Some(Control::CheckBox { on: false }))
    };
    let update = built(view(&[widget, element(None, "P", "words")], &[]));
    assert!(node(&update, NodeId(16)).supports_action(Action::Click));
    assert!(
        !node(&update, NodeId(17)).supports_action(Action::Click),
        "clicking a paragraph does nothing, so the tree may not invite it"
    );
}

/// The page says a caret may be placed in it, and only where there is text to place one in.
///
/// The same node that carries `org.a11y.atspi.Text` — see this file's `tree` module comment — is
/// where `set_caret_offset` and `set_selection` raise the action, so it is where the declaration
/// belongs. A page whose elements drew no text has no run and declares nothing.
#[test]
fn the_page_invites_a_caret_only_where_there_is_text_to_put_one_in() {
    let with_text = built(view(&[typed("abc", (0.0, 0.0), 10.0)], &[]));
    assert!(node(&with_text, NodeId(2)).supports_action(Action::SetTextSelection));

    let without = built(view(&[element(None, "Figure", "a chart")], &[]));
    assert!(!node(&without, NodeId(2)).supports_action(Action::SetTextSelection));
}

/// A column publishes one page node per page on the screen, and every page keeps its own text.
///
/// **The defect this exists for is a silence.** `Query::AccessibilityTree` answered for the page
/// being shown while a window could hold four, so a screen reader walking a continuous document
/// was handed one page's elements and had no way of learning that three more were in front of the
/// person's eyes. What that looks like on a bus is a document that is one page long.
///
/// Two things are asserted rather than one: that each page is a node of its own with the number a
/// person navigates by, and that no identifier is shared — the second is what would silently put
/// page four's paragraph under page three.
#[test]
fn a_column_publishes_one_page_node_per_page_and_no_identifier_twice() {
    let first = [element(None, "P", "the first page's paragraph")];
    let second = [element(None, "P", "the second page's paragraph")];
    let update = shown(&[
        PageView {
            page: 1,
            bounds: [0.0, 0.0, 800.0, 480.0],
            ..view(&first, &[])
        },
        PageView {
            page: 2,
            bounds: [0.0, 488.0, 800.0, 968.0],
            ..view(&second, &[])
        },
    ]);

    let document = node(&update, NodeId(1));
    assert_eq!(document.role(), Role::PdfRoot);
    assert_eq!(
        document.children().len(),
        2,
        "one page node per page on the screen"
    );
    let named: Vec<String> = document
        .children()
        .iter()
        .map(|child| node(&update, *child).label().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(named, vec!["page 2 of 3", "page 3 of 3"], "{named:?}");

    let mut identifiers: Vec<u64> = update.nodes.iter().map(|(id, _)| id.0).collect();
    let held = identifiers.len();
    identifiers.sort_unstable();
    identifiers.dedup();
    assert_eq!(identifiers.len(), held, "no node is published twice");

    // And each page's paragraph is under that page, which is what a caret moving from the end of
    // one page to the start of the next depends on.
    for (child, words) in document
        .children()
        .iter()
        .zip(["the first page's paragraph", "the second page's paragraph"])
    {
        let page = node(&update, *child);
        let paragraph = page
            .children()
            .first()
            .map(|first| node(&update, *first))
            .expect("the page holds its own paragraph");
        assert_eq!(paragraph.label().unwrap_or_default(), words);
    }
}

/// An untagged page in a column still says it is untagged, beside a tagged one that says nothing.
///
/// Trap 5, in the place a column could break it quietly: §14.7 leaves a producer free to state no
/// structure, and this reader's answer for such a page is one sentence saying so rather than an
/// invented reading order. A screen holding one tagged page and one untagged page has to say both
/// things — and a merged tree, or a page whose empty entry was dropped on the way, would say only
/// the first.
#[test]
fn an_untagged_page_beside_a_tagged_one_still_says_it_is_untagged() {
    let tagged = [element(None, "P", "a paragraph the producer tagged")];
    let update = shown(&[
        PageView {
            page: 0,
            ..view(&tagged, &[])
        },
        PageView {
            page: 1,
            ..view(&[], &[])
        },
    ]);

    let document = node(&update, NodeId(1));
    let [first, second] = document.children() else {
        panic!("two pages are on the screen");
    };
    assert_eq!(
        node(&update, node(&update, *first).children()[0]).label(),
        Some("a paragraph the producer tagged"),
        "the tagged page keeps its own element"
    );
    let untagged = node(&update, node(&update, *second).children()[0]);
    let said = untagged.value().unwrap_or_default();
    assert!(
        said.contains("states no logical structure"),
        "the untagged page says so in this program's own words: {said:?}"
    );
}

/// A tagged document's page that its structure reaches nothing on does not say the document is
/// untagged (ADR 1393).
///
/// ISO 32000-2 §14.7.2 puts the structure tree root in the catalog — "[a]t the root of the
/// hierarchy shall be a dictionary object called the structure tree root" — so a document that
/// states one has stated a logical structure, whatever it says of one page; and §14.8.1's "[a]
/// tagged PDF document shall contain a mark information dictionary" with `/Marked true` is the
/// further claim the sentence names as the producer's. Three silences, three sentences, and the
/// widgets are published after each of them.
#[test]
fn a_tagged_pages_empty_structure_is_not_called_untagged() {
    let widgets = [widget("go", Control::PushButton, 12)];
    let said = |tagging: viewer_core::Tagging| {
        let update = built(PageView {
            widgets: &widgets,
            tagging,
            ..view(&[], &[])
        });
        let page = node(&update, NodeId(2));
        assert_eq!(
            page.children(),
            [NodeId(16), NodeId(100_016)],
            "the sentence, then the widget, whatever the sentence says"
        );
        node(&update, NodeId(16))
            .value()
            .unwrap_or_default()
            .to_owned()
    };

    let marked = said(viewer_core::Tagging::Unreached { marked: true });
    assert!(!marked.contains("states no logical structure"), "{marked}");
    assert!(marked.contains("declares itself tagged"), "{marked}");
    assert!(!marked.contains('\u{a7}'), "{marked}");

    assert!(marked.contains("producer left out"), "{marked}");

    let unmarked = said(viewer_core::Tagging::Unreached { marked: false });
    assert!(
        !unmarked.contains("states no logical structure"),
        "{unmarked}"
    );
    assert!(
        unmarked.contains("states a logical structure"),
        "{unmarked}"
    );
    assert!(
        !unmarked.contains("tagged"),
        "a document without /MarkInfo /Marked true has not claimed §14.8.1: {unmarked}"
    );

    let unread = said(viewer_core::Tagging::Unread);
    assert!(!unread.contains("states no logical structure"), "{unread}");
    assert!(unread.contains("not been read yet"), "{unread}");

    let untagged = said(viewer_core::Tagging::Untagged);
    assert!(
        untagged.contains("states no logical structure"),
        "{untagged}"
    );
}

/// One widget of an untagged page, as `PageStructure::widgets` answers with it.
fn widget(name: &str, control: Control, object: u32) -> AccessibilityNode {
    AccessibilityNode {
        control: Some(control),
        annotation: Some(pdf_syntax::ObjectId::new(object, 0)),
        annotation_place: None,
        link_target: None,
        bounds: Some([100.0, 200.0, 180.0, 230.0]),
        ..element(None, "Form", name)
    }
}

/// An untagged page's fields are controls a client can press, beside the sentence that says the
/// page states no reading order for its text (ADR 1369).
///
/// Table 226's `/TU` is "[a]n alternative field name that shall be used in place of the actual
/// field name wherever the field shall be identified in the user interface", so the name a widget
/// carries is the one the node is announced by; and §12.5.1's "[w]hen the user activates the
/// annotation by clicking it" is the click the node declares, for the reason a `Form` element
/// declares it.
#[test]
fn an_untagged_pages_widgets_are_controls_beside_the_untagged_sentence() {
    let widgets = [
        widget("Submit the order", Control::PushButton, 12),
        widget("I agree", Control::CheckBox { on: true }, 13),
    ];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&[], &[])
    });
    let page = node(&update, NodeId(2));
    assert_eq!(
        page.children(),
        [NodeId(16), NodeId(100_016), NodeId(100_017)],
        "the sentence first, then the widgets in the order they were answered in"
    );
    let said = node(&update, NodeId(16)).value().unwrap_or_default();
    assert!(said.contains("no logical structure"), "{said}");

    let button = node(&update, NodeId(100_016));
    assert_eq!(button.role(), Role::Button);
    assert_eq!(button.label(), Some("Submit the order"));
    assert!(button.supports_action(Action::Click));
    assert!(button.supports_action(Action::ScrollIntoView));
    assert!(button.bounds().is_some());

    let tick = node(&update, NodeId(100_017));
    assert_eq!(tick.role(), Role::CheckBox);
    assert_eq!(tick.toggled(), Some(Toggled::True));
    assert!(tick.supports_action(Action::Click));
}

/// A tagged page's widget that no element names is published **after** the structure's own
/// elements, as a control (ADR 1381): Table 368's "[i]n a tagged PDF, Form shall be used for each
/// PDF widget annotation that belongs to the real content of the document" binds the producer, and
/// where one left a field out the field is still §12.5.1's to click. Its place is after everything
/// the structure states, never one inside a reading order the page did not give it.
#[test]
fn a_tagged_pages_unreached_widget_follows_its_elements() {
    let nodes = [element(None, "P", "a paragraph")];
    let widgets = [widget("go", Control::PushButton, 12)];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&nodes, &[])
    });
    let page = node(&update, NodeId(2));
    assert_eq!(
        page.children(),
        [NodeId(16), NodeId(100_016)],
        "the structure's element first, then the widget no element names"
    );
    let said = node(&update, NodeId(16)).label().unwrap_or_default();
    assert!(
        !said.contains("no logical structure"),
        "a tagged page does not say it is untagged: {said:?}"
    );
    let button = node(&update, NodeId(100_016));
    assert_eq!(button.role(), Role::Button);
    assert_eq!(button.label(), Some("go"));
    assert!(button.supports_action(Action::Click));
}

/// A field with a value, as `viewer_core` answers for one: `Form`, its control and §12.7.4.3's text.
fn filled(control: Control, text: &str, obscured: bool) -> AccessibilityNode {
    AccessibilityNode {
        value: Some(ShownValue {
            text: text.to_owned(),
            obscured,
        }),
        ..widget("A", control, 12)
    }
}

/// A text field's contents reach AT-SPI's `Text` interface (ADR 1489).
///
/// `accesskit_consumer::Node::supports_text_ranges` gives that interface to a text input with a
/// [`Role::TextRun`] below it and to nothing else, and `accesskit_atspi_common` exposes a string
/// `value` through no interface of its own — so the run is what makes the field's text readable,
/// and an empty field still has one, saying it is empty.
#[test]
fn a_text_fields_value_is_a_run_below_the_control() {
    let read = |field: AccessibilityNode| {
        let widgets = [field];
        let update = built(PageView {
            widgets: &widgets,
            ..view(&[], &[])
        });
        let control = node(&update, NodeId(100_016)).clone();
        let runs: Vec<Node> = control
            .children()
            .iter()
            .map(|id| node(&update, *id).clone())
            .collect();
        let page = node(&update, NodeId(2)).clone();
        (control, runs, page)
    };
    let (control, runs, page) = read(filled(Control::Text(TextControl::default()), "1 2", false));
    assert_eq!(control.role(), Role::TextInput);
    assert_eq!(control.label(), Some("A"), "the name is still the field's");
    assert_eq!(control.value(), Some("1 2"));
    assert_eq!(runs.len(), 1, "one run");
    assert_eq!(runs[0].role(), Role::TextRun);
    assert_eq!(runs[0].value(), Some("1 2"));
    assert_eq!(runs[0].character_lengths(), [1, 1, 1]);
    assert_eq!(
        runs[0].bounds(),
        control.bounds(),
        "placed where the widget is"
    );
    assert!(
        page.supports_action(Action::SetTextSelection),
        "the page now carries text a caret can be put in"
    );

    let (_, runs, _) = read(filled(Control::Text(TextControl::default()), "", false));
    assert_eq!(runs[0].value(), Some(""), "an empty field says it is empty");
    // A bare `[]` takes its element type from whichever `PartialEq` impls are in scope, and
    // `serde_json`'s `impl PartialEq<Value> for u8` arrives under feature unification, so the
    // empty array states its element type (ADR 8247).
    assert_eq!(runs[0].character_lengths(), [0_u8; 0]);

    let password = Control::Text(TextControl {
        password: true,
        ..TextControl::default()
    });
    let (control, runs, _) = read(filled(password, "\u{2022}\u{2022}", true));
    assert_eq!(control.role(), Role::PasswordInput);
    assert_eq!(
        runs[0].value(),
        Some("\u{2022}\u{2022}"),
        "Table 231 bit 14's echo, as the field shows it"
    );
    assert_eq!(runs[0].character_lengths(), [3, 3], "bytes, per character");
}

/// A field's characters carry their places, so AT-SPI's `GetCharacterExtents` and
/// `GetOffsetAtPoint` answer on a field as on a paragraph (ADR 1501).
///
/// `viewer_core` hands over where §12.7.4.3's layout placed each glyph; the run below the control is
/// built from those lines exactly as a paragraph's is, so each character has a length, a position
/// from the run's own edge and a width, and the run's rectangle is the union of the characters'.
#[test]
fn a_fields_characters_carry_their_places() {
    let boxes = [
        [20.0, 32.0, 27.0, 44.0],
        [27.0, 32.0, 34.0, 44.0],
        [34.0, 32.0, 41.0, 44.0],
    ];
    let field = AccessibilityNode {
        bounds: Some([12.0, 30.0, 120.0, 46.0]),
        value_lines: vec![TextLine {
            text: "123".to_owned(),
            characters: boxes
                .iter()
                .map(|bounds| Character {
                    bytes: 1,
                    bounds: *bounds,
                })
                .collect(),
            languages: Vec::new(),
        }],
        ..filled(Control::Text(TextControl::default()), "123", false)
    };
    let widgets = [field];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&[], &[])
    });
    let control = node(&update, NodeId(100_016));
    assert_eq!(control.value(), Some("123"));
    let [run] = control.children() else {
        panic!("one run below the control: {:?}", control.children());
    };
    let run = node(&update, *run);
    assert_eq!(run.role(), Role::TextRun);
    assert_eq!(run.value(), Some("123"));
    assert_eq!(run.character_lengths(), [1, 1, 1]);
    assert_eq!(
        run.character_positions(),
        Some([0.0, 7.0, 14.0].as_slice()),
        "each from the run's left edge, left to right"
    );
    assert_eq!(run.character_widths(), Some([7.0, 7.0, 7.0].as_slice()));
    let bounds = run.bounds().expect("the run is placed");
    let widget = control.bounds().expect("the control is placed");
    assert!(
        bounds.x0 >= widget.x0
            && bounds.x1 <= widget.x1
            && bounds.y0 >= widget.y0
            && bounds.y1 <= widget.y1,
        "the characters are inside the widget: {bounds:?} in {widget:?}"
    );
    assert_eq!(run.text_direction(), Some(TextDirection::LeftToRight));
}

/// A field whose layout placed nothing keeps the run that says what it holds, with no places.
#[test]
fn a_field_with_no_places_still_says_what_it_holds() {
    let widgets = [filled(Control::Text(TextControl::default()), "12", false)];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&[], &[])
    });
    let control = node(&update, NodeId(100_016));
    let [run] = control.children() else {
        panic!("one run below the control: {:?}", control.children());
    };
    let run = node(&update, *run);
    assert_eq!(run.value(), Some("12"));
    assert_eq!(run.character_positions(), None);
}

/// A choice field's options are list items, the chosen ones selected, which is what AT-SPI's
/// `Selection` reads off a combo box or a list box (ADR 1489); a combo box's shown text is also its
/// value, and a list box's selection is its value.
#[test]
fn a_choice_fields_options_are_items_and_its_choice_is_selected() {
    let options = ["Red", "Green", "Blue"]
        .map(|label| Choice {
            export: None,
            label: label.to_owned(),
        })
        .to_vec();
    let choice = |combo: bool, editable: bool, selected: Vec<usize>| {
        Control::Choice(ChoiceControl {
            combo,
            editable,
            options: options.clone(),
            selected,
            ..ChoiceControl::default()
        })
    };
    let read = |field: AccessibilityNode| {
        let widgets = [field];
        let update = built(PageView {
            widgets: &widgets,
            ..view(&[], &[])
        });
        let control = node(&update, NodeId(100_016)).clone();
        let below: Vec<Node> = control
            .children()
            .iter()
            .map(|id| node(&update, *id).clone())
            .collect();
        (control, below)
    };

    let (control, below) = read(filled(choice(true, false, vec![2]), "Blue", false));
    assert_eq!(control.role(), Role::ComboBox);
    assert_eq!(control.value(), Some("Blue"));
    let items: Vec<(Option<&str>, Option<bool>)> = below
        .iter()
        .map(|item| (item.label(), item.is_selected()))
        .collect();
    assert_eq!(
        items,
        [
            (Some("Red"), Some(false)),
            (Some("Green"), Some(false)),
            (Some("Blue"), Some(true))
        ]
    );
    assert!(below.iter().all(|item| item.role() == Role::ListBoxOption));

    // An editable combo box is a text input as well: its run comes first, then the items.
    let (control, below) = read(filled(choice(true, true, Vec::new()), "Teal", false));
    assert_eq!(control.role(), Role::EditableComboBox);
    assert_eq!(below[0].role(), Role::TextRun);
    assert_eq!(below[0].value(), Some("Teal"));
    assert_eq!(below.len(), 4);

    // A list box has no text value; what is selected is its value.
    let list = AccessibilityNode {
        control: Some(choice(false, false, vec![0, 1])),
        ..widget("A", Control::PushButton, 12)
    };
    let (control, below) = read(list);
    assert_eq!(control.role(), Role::ListBox);
    assert_eq!(control.value(), None);
    assert_eq!(
        below
            .iter()
            .filter(|item| item.is_selected() == Some(true))
            .count(),
        2
    );
}

/// A page's own runs and a field's run below a widget never share an identifier, though the
/// widget's band is the page's moved past the elements': the field's run continues the page's
/// count (ADR 1489).
#[test]
fn a_fields_run_takes_no_identifier_a_lines_run_took() {
    let mut paragraph = element(None, "P", "ab");
    paragraph.lines = vec![TextLine {
        text: "ab".to_owned(),
        characters: vec![
            Character {
                bytes: 1,
                bounds: [0.0, 0.0, 10.0, 10.0],
            },
            Character {
                bytes: 1,
                bounds: [10.0, 0.0, 20.0, 10.0],
            },
        ],
        languages: Vec::new(),
    }];
    let nodes = [paragraph];
    let widgets = [filled(Control::Text(TextControl::default()), "1", false)];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&nodes, &[])
    });
    let mut ids: Vec<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "no identifier twice");
    let runs = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::TextRun)
        .count();
    assert_eq!(runs, 2, "the paragraph's line and the field's value");
}

/// A viewport that sits beside a panel is placed in the window by the document node's transform,
/// and only there: every node keeps the viewport's bounds, which is what a request resolves
/// against, and a client reads them through the translation (ADR 1516).
#[test]
fn a_viewport_placed_in_its_window_is_the_document_nodes_transform() {
    let nodes = [element(None, "P", "a paragraph")];
    let pages = [view(&nodes, &[])];
    let update = tree::build(&DocumentView {
        window: "a window",
        document: "a document",
        pages: 3,
        viewport: (800.0, 1000.0),
        origin: (376.0, 41.0),
        shown: &pages,
    });
    let (_, document) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::PdfRoot)
        .unwrap_or_else(|| panic!("the update holds the document node"));
    assert_eq!(
        document.transform().map(|placed| placed.as_coeffs()),
        Some([1.0, 0.0, 0.0, 1.0, 376.0, 41.0])
    );
    let bounds = document
        .bounds()
        .unwrap_or_else(|| panic!("the document node has bounds"));
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (0.0, 0.0, 800.0, 1000.0)
    );
    let unplaced = shown(&pages);
    let (_, at_the_origin) = unplaced
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::PdfRoot)
        .unwrap_or_else(|| panic!("the update holds the document node"));
    assert!(at_the_origin.transform().is_none());
}

// Table369 valid Ruby order. Pins the consumer role/text boundary only;
// this synthesized AccessibilityNode input does not certify PDF parsing or layout.
#[test]
fn a_ruby_assembly_keeps_its_base_and_annotation_roles_and_order() {
    let nodes = [
        element(None, "Ruby", ""),
        element(Some(0), "RB", "漢"),
        element(Some(0), "RT", "かん"),
    ];
    let update = built(view(&nodes, &[]));

    let ruby = node(&update, NodeId(16));
    assert_eq!(ruby.role(), Role::Ruby);
    assert_eq!(ruby.children(), [NodeId(17), NodeId(18)]);

    let base = node(&update, NodeId(17));
    assert_eq!(base.role(), Role::Label);
    assert_eq!(base.value(), Some("漢"));

    let annotation = node(&update, NodeId(18));
    assert_eq!(annotation.role(), Role::RubyAnnotation);
    assert_eq!(annotation.label(), Some("かん"));
}

/// One line of drawn text, each character a ten-pixel box along `y`.
fn drawn_line(text: &str, y: f32) -> TextLine {
    let mut x = 0.0_f32;
    let characters = text
        .chars()
        .map(|character| {
            let bounds = [x, y, x + 10.0, y + 12.0];
            x += 10.0;
            Character {
                bytes: character.len_utf8(),
                bounds,
            }
        })
        .collect();
    TextLine {
        text: text.to_owned(),
        characters,
        languages: Vec::new(),
    }
}

/// An untagged page's text crosses as runs directly under the page node, after a sentence saying
/// which order they are in and that the author did not state it as a reading order; no node is put
/// between them and the page (`doc/questions/A1193`, ADR 3993).
#[test]
fn an_untagged_pages_text_is_runs_under_the_page_in_the_order_the_page_draws_it() {
    let drawn = viewer_core::DrawnText {
        order: viewer_core::DrawnOrder::PageContent,
        lines: vec![drawn_line("Later", 100.0), drawn_line("Sooner", 900.0)],
        language: None,
    };
    let update = tree::build_drawn(
        &DocumentView {
            window: "a window",
            document: "a document",
            pages: 1,
            viewport: (800.0, 1000.0),
            origin: (0.0, 0.0),
            shown: &[view(&[], &[])],
        },
        &[Some(&drawn)],
    );
    let page = node(&update, NodeId(2)).clone();
    let below: Vec<Node> = page
        .children()
        .iter()
        .map(|id| node(&update, *id).clone())
        .collect();
    assert_eq!(
        below.len(),
        3,
        "the sentence and one run per line: {below:?}"
    );
    let sentence = below[0].value().unwrap_or_default();
    assert!(sentence.contains("no logical structure"), "{sentence}");
    assert!(
        sentence.contains("the order it was drawn on the page"),
        "{sentence}"
    );
    assert!(!sentence.contains("14.8"), "{sentence}");
    assert!(sentence.contains("did not state"), "{sentence}");
    let runs: Vec<(Role, Option<&str>)> = below[1..]
        .iter()
        .map(|run| (run.role(), run.value()))
        .collect();
    assert_eq!(
        runs,
        [
            (Role::TextRun, Some("Later")),
            (Role::TextRun, Some("Sooner"))
        ]
    );

    // The same page with no text to give says what it said before.
    let silent = built(view(&[], &[]));
    let note = node(&silent, NodeId(16)).value().unwrap_or_default();
    assert!(!note.contains("draws it"), "{note}");
    assert_eq!(node(&silent, NodeId(2)).children().len(), 1);
}

/// Where a thread covers the page, the sentence names §12.4.3's article order instead.
#[test]
fn an_untagged_page_in_article_order_says_so() {
    let drawn = viewer_core::DrawnText {
        order: viewer_core::DrawnOrder::ArticleThreads,
        lines: vec![drawn_line("Sooner", 900.0)],
        language: None,
    };
    let update = tree::build_drawn(
        &DocumentView {
            window: "a window",
            document: "a document",
            pages: 1,
            viewport: (800.0, 1000.0),
            origin: (0.0, 0.0),
            shown: &[view(&[], &[])],
        },
        &[Some(&drawn)],
    );
    let sentence = node(&update, NodeId(16)).value().unwrap_or_default();
    assert!(
        sentence.contains("article threads, bead by bead"),
        "{sentence}"
    );
    assert!(
        sentence.contains("neither is a reading order the author stated"),
        "{sentence}"
    );
}

/// One untagged page holding `drawn`, built.
fn built_drawn(drawn: &viewer_core::DrawnText) -> accesskit::TreeUpdate {
    tree::build_drawn(
        &DocumentView {
            window: "a window",
            document: "a document",
            pages: 1,
            viewport: (800.0, 1000.0),
            origin: (0.0, 0.0),
            shown: &[view(&[], &[])],
        },
        &[Some(drawn)],
    )
}

/// A §14.9.4 `/ActualText` is one character of its line (ADR 2086), and one of three hundred
/// bytes — a paragraph's replacement — is still in the page's text: split into characters of at
/// most 255 bytes, AccessKit's `u8` length, whose lengths sum to the run's value.
#[test]
fn a_replacement_longer_than_a_run_is_still_in_the_pages_text() {
    let replacement = "a".repeat(300);
    let drawn = viewer_core::DrawnText {
        order: viewer_core::DrawnOrder::PageContent,
        lines: vec![TextLine {
            text: replacement.clone(),
            characters: vec![Character {
                bytes: 300,
                bounds: [0.0, 100.0, 300.0, 112.0],
            }],
            languages: Vec::new(),
        }],
        language: None,
    };
    let update = built_drawn(&drawn);
    let runs: Vec<Node> = node(&update, NodeId(2))
        .children()
        .iter()
        .map(|id| node(&update, *id).clone())
        .filter(|run| run.role() == Role::TextRun)
        .collect();
    let text: String = runs.iter().filter_map(Node::value).collect();
    assert_eq!(
        text, replacement,
        "the whole replacement is the page's text"
    );
    for run in &runs {
        let lengths: usize = run
            .character_lengths()
            .iter()
            .copied()
            .map(usize::from)
            .sum();
        assert_eq!(lengths, run.value().unwrap_or_default().len());
    }
}

/// §14.9.2.3: the catalog's `/Lang` is "the default natural language for all text in the
/// document", so an untagged page's text — runs directly under the page node — is in it, and the
/// page node states it for them to inherit (ADR 9192).
#[test]
fn an_untagged_pages_text_carries_the_catalogs_language() {
    let drawn = viewer_core::DrawnText {
        order: viewer_core::DrawnOrder::PageContent,
        lines: vec![drawn_line("Guten Tag", 100.0)],
        language: Some("de".to_owned()),
    };
    let update = built_drawn(&drawn);
    assert_eq!(node(&update, NodeId(2)).language(), Some("de"));

    let unstated = viewer_core::DrawnText {
        language: None,
        ..drawn
    };
    assert_eq!(node(&built_drawn(&unstated), NodeId(2)).language(), None);
}

/// **A tagged document's page its structure does not reach publishes its text too**, after the
/// sentence ADR 1393 gives it and with the same disclaimer an untagged page's carries
/// (`doc/questions/A1675`, extending A1193): §14.8.2.5.1's page content order, or §12.4.3's article
/// order, which the author did not state as a reading order, and no node between the runs and the
/// page. Where the catalog's `/MarkInfo` claims a tagged PDF (§14.8.1), the sentence still says the
/// producer left the page's content out.
#[test]
fn a_tagged_documents_unreached_page_publishes_its_text_in_the_order_the_page_draws_it() {
    for (marked, order, says, disclaims) in [
        (
            true,
            viewer_core::DrawnOrder::PageContent,
            "order it was drawn on the page",
            "did not state",
        ),
        (
            false,
            viewer_core::DrawnOrder::PageContent,
            "order it was drawn on the page",
            "did not state",
        ),
        (
            true,
            viewer_core::DrawnOrder::ArticleThreads,
            "article threads, bead by bead",
            "neither is a reading order the author stated",
        ),
    ] {
        let drawn = viewer_core::DrawnText {
            order,
            lines: vec![drawn_line("Later", 100.0), drawn_line("Sooner", 900.0)],
            language: None,
        };
        let update = tree::build_drawn(
            &DocumentView {
                window: "a window",
                document: "a document",
                pages: 1,
                viewport: (800.0, 1000.0),
                origin: (0.0, 0.0),
                shown: &[PageView {
                    tagging: viewer_core::Tagging::Unreached { marked },
                    ..view(&[], &[])
                }],
            },
            &[Some(&drawn)],
        );
        let page = node(&update, NodeId(2)).clone();
        let below: Vec<Node> = page
            .children()
            .iter()
            .map(|id| node(&update, *id).clone())
            .collect();
        assert_eq!(
            below.len(),
            3,
            "the sentence and one run per line: {below:?}"
        );
        let sentence = below[0].value().unwrap_or_default();
        // ADR 1393's sentence comes first and is unchanged: it is about the document.
        assert!(
            !sentence.contains("states no logical structure"),
            "{sentence}"
        );
        assert_eq!(
            sentence.contains("left out of its structure"),
            marked,
            "{sentence}"
        );
        assert!(sentence.contains(says), "{sentence}");
        assert!(sentence.contains(disclaims), "{sentence}");
        let runs: Vec<(Role, Option<&str>)> = below[1..]
            .iter()
            .map(|run| (run.role(), run.value()))
            .collect();
        assert_eq!(
            runs,
            [
                (Role::TextRun, Some("Later")),
                (Role::TextRun, Some("Sooner"))
            ]
        );
        assert!(page.supports_action(Action::SetTextSelection));
    }
}

/// Every string an update carries, with the node it is on: label, value, description and language.
fn strings(update: &accesskit::TreeUpdate) -> Vec<(NodeId, String)> {
    let mut out = Vec::new();
    for (id, built) in &update.nodes {
        for text in [
            built.label(),
            built.value(),
            built.description(),
            built.language(),
        ]
        .into_iter()
        .flatten()
        {
            out.push((*id, text.to_owned()));
        }
    }
    out
}

/// **An `Artifact` element's descendants are not published**, and nothing of them is spoken.
///
/// ISO 32000-2 Table 375, `Artifact`: a processor of tagged PDF "should normally ignore any content
/// items and structure elements that are direct or indirect descendants of an Artifact structure
/// element", and §14.8.2.2.1 says artifacts included in the tree "shall not be considered real
/// content". Table 375's own example is line numbers, which is the `P` "12" here.
#[test]
fn an_artifact_elements_descendants_are_not_published() {
    let mut numbered = typed("12", (10.0, 10.0), 6.0);
    numbered.parent = Some(2);
    let nodes = [
        element(None, "Document", ""),
        AccessibilityNode {
            parent: Some(0),
            ..typed("Body", (100.0, 10.0), 6.0)
        },
        element(Some(0), "Artifact", ""),
        numbered,
    ];
    let update = built(view(&nodes, &[]));
    let said: Vec<_> = strings(&update)
        .into_iter()
        .filter(|(_, text)| text.contains("12"))
        .collect();
    assert!(
        said.is_empty(),
        "the artifact's paragraph is spoken: {said:?}"
    );
    assert!(
        strings(&update).iter().any(|(_, text)| text == "Body"),
        "the real content still is"
    );
}

/// A header cell's spoken name leaves out an `Artifact` below it, for Table 375's reason.
#[test]
fn a_header_cells_spoken_name_leaves_out_an_artifact_below_it() {
    let mut cell = element(None, "TD", "23");
    cell.headers = vec![1];
    let nodes = [
        cell,
        header(None, "Sydney", Some(HeaderScope::Column)),
        element(Some(1), "Artifact", ""),
        element(Some(2), "Span", "*"),
    ];
    let update = built(view(&nodes, &[]));
    let note = node(&update, NodeId(16)).description().unwrap_or_default();
    assert!(note.contains("Sydney"), "{note}");
    assert!(!note.contains('*'), "{note}");
}

/// **No string the update carries holds a NUL**, which the D-Bus specification forbids in a
/// `STRING`, and a run's character lengths still sum to its value's length.
///
/// ISO 32000-2 §7.9.2.2's text strings keep U+0000 in their UTF-16BE and UTF-8 forms, so a
/// document's own names reach this crate with one; the bus is the boundary they may not cross as
/// they are.
#[test]
fn no_string_in_the_update_carries_a_nul() {
    let options: Vec<Choice> = ["one\u{0}", "two"]
        .iter()
        .map(|label| Choice {
            export: None,
            label: (*label).to_owned(),
        })
        .collect();
    let mut table = element(None, "Table", "");
    table.summary = Some("sum\u{0}mary".to_owned());
    table.language = Some("en\u{0}".to_owned());
    let widgets = [AccessibilityNode {
        control: Some(Control::Choice(ChoiceControl {
            options,
            selected: vec![0],
            ..ChoiceControl::default()
        })),
        ..element(None, "Form", "list\u{0}")
    }];
    let nodes = [
        element(None, "P", "a\u{0}b"),
        table,
        typed("x\u{0}y", (10.0, 10.0), 6.0),
    ];
    let reports = ["a report naming \u{0}".to_owned()];
    let page = PageView {
        label: Some("i\u{0}v"),
        widgets: &widgets,
        ..view(&nodes, &reports)
    };
    let update = tree::build(&DocumentView {
        window: "a\u{0}window",
        document: "a\u{0}document",
        pages: 3,
        viewport: (800.0, 1000.0),
        origin: (0.0, 0.0),
        shown: &[page],
    });
    let carrying: Vec<_> = strings(&update)
        .into_iter()
        .filter(|(_, text)| text.contains('\0'))
        .collect();
    assert!(carrying.is_empty(), "{carrying:?}");
    for (id, built) in &update.nodes {
        if let Some(value) = built.value()
            && !built.character_lengths().is_empty()
        {
            let sum: usize = built
                .character_lengths()
                .iter()
                .map(|&n| usize::from(n))
                .sum();
            assert_eq!(sum, value.len(), "{id:?}'s lengths against {value:?}");
        }
    }
    assert!(
        strings(&update)
            .iter()
            .any(|(_, text)| text.contains("cannot be handed to a screen reader")),
        "the replacement is said: {:?}",
        strings(&update)
    );
}

/// A substitution speaks for an element's content and not for what that content lets a person do.
///
/// §14.9.3 makes `/Alt` "a complete (or whole) word or phrase substitution for the current
/// element", so the span below the paragraph is not spoken twice — but a check box and a link
/// below it are things a person acts on, and a tree that dropped them left a field reachable by
/// no route on the bus (ADR 7406). They are published after what the substitution says, as its
/// children; what an `Artifact` silenced stays silent (§14.8.4.8.7).
#[test]
fn a_substitution_keeps_what_a_person_can_act_on_below_it() {
    let mut paragraph = element(None, "P", "tick to agree, or read the terms");
    paragraph.substituted = true;
    let check_box = AccessibilityNode {
        control: Some(Control::CheckBox { on: false }),
        annotation: Some(pdf_syntax::ObjectId::new(7, 0)),
        annotation_place: None,
        link_target: None,
        ..element(Some(1), "Form", "")
    };
    let link = AccessibilityNode {
        annotation: Some(pdf_syntax::ObjectId::new(8, 0)),
        annotation_place: None,
        link_target: None,
        ..element(Some(0), "Link", "the terms")
    };
    let silenced = AccessibilityNode {
        control: Some(Control::PushButton),
        annotation: Some(pdf_syntax::ObjectId::new(9, 0)),
        annotation_place: None,
        link_target: None,
        ..element(Some(4), "Form", "")
    };
    let nodes = [
        paragraph,
        element(Some(0), "Span", "tick to agree"),
        check_box,
        link,
        element(Some(0), "Artifact", ""),
        silenced,
    ];
    let update = built(view(&nodes, &[]));
    assert_eq!(
        node(&update, NodeId(16)).children(),
        [NodeId(18), NodeId(19)],
        "the check box and the link hang from the substituted paragraph, in the structure's order"
    );
    assert_eq!(node(&update, NodeId(18)).role(), Role::CheckBox);
    assert!(node(&update, NodeId(18)).supports_action(Action::Click));
    assert!(node(&update, NodeId(19)).supports_action(Action::Click));
    for unspoken in [17, 20, 21] {
        assert!(
            update.nodes.iter().all(|(id, _)| *id != NodeId(unspoken)),
            "node {unspoken} is text the substitution spoke for, or below an Artifact"
        );
    }
}

/// A field's Table 227 `ReadOnly` and `Required` reach the platform, and an element without them
/// claims neither (ADR 7407).
#[test]
fn a_fields_read_only_and_required_flags_are_published() {
    let flagged = |read_only: bool, required: bool| {
        let nodes = [AccessibilityNode {
            field_flags: viewer_core::FieldFlags {
                read_only,
                required,
            },
            ..form(Some(Control::Text(TextControl::default())))
        }];
        let update = built(view(&nodes, &[]));
        let field = node(&update, NodeId(16));
        (field.is_read_only(), field.is_required())
    };
    assert_eq!(flagged(true, true), (true, true));
    assert_eq!(flagged(true, false), (true, false));
    assert_eq!(flagged(false, true), (false, true));
    assert_eq!(flagged(false, false), (false, false));
}

/// Each element that names a placed annotation has a click place, keyed by the node the update
/// gives it, and that node is the one that declares the click (ADR 8567).
///
/// A `Link` whose marks are two lines is placed by their union; the annotation's place is the
/// first line's quadrilateral, which is where §12.5.1's click on the annotation lands. A
/// paragraph names no annotation and has none.
#[test]
fn an_annotation_elements_click_place_is_the_annotations_own() {
    let mut link = element(None, "Link", "a link across two lines");
    link.quads = vec![
        [10.0, 20.0, 110.0, 20.0, 110.0, 40.0, 10.0, 40.0],
        [10.0, 60.0, 130.0, 60.0, 130.0, 80.0, 10.0, 80.0],
    ];
    link.annotation = Some(pdf_syntax::ObjectId::new(12, 0));
    link.annotation_place = Some([10.0, 20.0, 110.0, 40.0]);
    let paragraph = element(None, "P", "a paragraph");
    let nodes = [link, paragraph];
    let pages = [view(&nodes, &[])];
    let document = DocumentView {
        window: "a window",
        document: "a document",
        pages: 3,
        viewport: (800.0, 1000.0),
        origin: (0.0, 0.0),
        shown: &pages,
    };
    let update = tree::build(&document);
    let clicks = tree::click_places(&document);
    let [(id, place)] = clicks.as_slice() else {
        panic!("one element names an annotation: {clicks:?}");
    };
    assert_eq!(*place, [10.0, 20.0, 110.0, 40.0]);
    assert!(
        node(&update, *id).supports_action(Action::Click),
        "the node the place is keyed by is the link's"
    );
}

/// Where a link leads is published before it is followed (ADR 10606): an address in the property
/// AT-SPI's `Hyperlink` answers from, what reorders or hides text escaped and the length bounded, and
/// a page or a file as a sentence.
#[test]
fn a_link_publishes_where_it_leads() {
    let led = |target: viewer_core::LinkTarget| {
        let nodes = [AccessibilityNode {
            annotation: Some(pdf_syntax::ObjectId::new(12, 0)),
            link_target: Some(target),
            ..element(None, "Link", "the terms")
        }];
        let update = built(view(&nodes, &[]));
        let link = node(&update, NodeId(16));
        assert_eq!(link.role(), Role::Link);
        (
            link.url().map(str::to_owned),
            link.description().map(str::to_owned),
        )
    };
    let address = |uri: &str| led(viewer_core::LinkTarget::Uri(uri.to_owned()));
    assert_eq!(
        address("https://example.org"),
        (Some("https://example.org".to_owned()), None)
    );
    assert_eq!(
        address("https://evil.example/\u{202e}moc.knab\0")
            .0
            .as_deref(),
        Some(r"https://evil.example/\u{202e}moc.knab\u{0}")
    );
    let long = address(&"\u{1b}".repeat(1 << 20)).0.unwrap_or_default();
    assert!(long.len() <= viewer_host::untrusted::SENTENCE_BYTES);
    assert!(long.ends_with('…'));
    assert_eq!(
        led(viewer_core::LinkTarget::Page(4)),
        (None, Some("leads to page 5".to_owned()))
    );
    assert_eq!(
        led(viewer_core::LinkTarget::File("a\nb.pdf".to_owned())),
        (None, Some(r#"leads to the file "a\nb.pdf""#.to_owned()))
    );
}

/// What a link does is told whole and in its order (ADR 10718), and a name that reads like a sentence of
/// this program stands between marks it cannot close.
#[test]
fn a_links_description_tells_every_act_and_marks_the_documents_words() {
    use viewer_core::LinkTarget;

    let led = |target: LinkTarget| {
        let nodes = [AccessibilityNode {
            annotation: Some(pdf_syntax::ObjectId::new(12, 0)),
            link_target: Some(target),
            ..element(None, "Link", "the terms")
        }];
        let update = built(view(&nodes, &[]));
        let link = node(&update, NodeId(16));
        (
            link.url().map(str::to_owned),
            link.description().map(str::to_owned),
        )
    };
    let text = |text: &str| text.to_owned();
    assert_eq!(
        led(LinkTarget::File(text("terms.pdf; leads to page 5"))).1,
        Some(text(r#"leads to the file "terms.pdf; leads to page 5""#))
    );
    assert_eq!(
        led(LinkTarget::File(text("a\"; leads to page 5, \u{201d}b"))).1,
        Some(text(
            r#"leads to the file "a\u{22}; leads to page 5, \u{201d}b""#
        ))
    );
    let long = led(LinkTarget::File("x\"".repeat(1 << 20)))
        .1
        .unwrap_or_default();
    assert!(long.len() < viewer_host::untrusted::SENTENCE_BYTES + 40);
    assert_eq!(long.matches('"').count(), 2, "neither mark is cut off");
    assert!(long.ends_with("left out of its middle)"), "{long}");
    assert_eq!(
        led(LinkTarget::InTurn(vec![
            LinkTarget::Page(2),
            LinkTarget::Uri(text("https://example.org")),
            LinkTarget::Submission(text("https://example.org/take")),
            LinkTarget::Script,
            LinkTarget::More,
        ])),
        (
            Some(text("https://example.org")),
            Some(text(
                "leads to page 3, then leads to \"https://example.org\", then sends what is filled in here to \
                 \"https://example.org/take\", then runs a script of this document where that is allowed, then \
                 does more than is told here"
            ))
        )
    );
    for (target, said) in [
        (
            LinkTarget::Embedded(None),
            "leads to a file embedded with this document",
        ),
        (
            LinkTarget::Article(Some(text("news.pdf"))),
            "leads to an article in the file \"news.pdf\"",
        ),
        (LinkTarget::Here, "does something in this document"),
    ] {
        assert_eq!(led(target), (None, Some(text(said))));
    }
}

/// The node §12.5.1's focus is on takes the tree's, among the elements and among the annotations
/// no element reaches; a focus the tree publishes no node for leaves it with the window (ADR
/// 10055). `accesskit::TreeUpdate::focus` is what the adapter raises AT-SPI's focus event from.
#[test]
fn the_focused_annotations_node_takes_the_trees_focus() {
    let annotated = |role: &str, number: u32| AccessibilityNode {
        annotation: Some(pdf_syntax::ObjectId::new(number, 0)),
        annotation_place: Some([10.0, 20.0, 110.0, 40.0]),
        ..element(None, role, "named")
    };
    let nodes = [element(None, "P", "a paragraph"), annotated("Form", 12)];
    let widgets = [annotated("Link", 13)];
    let pages = [PageView {
        widgets: &widgets,
        ..view(&nodes, &[])
    }];
    let document = DocumentView {
        window: "a window",
        document: "a document",
        pages: 3,
        viewport: (800.0, 1000.0),
        origin: (0.0, 0.0),
        shown: &pages,
    };
    let on = |number: Option<u32>| {
        let noted = [tree::PageNotes {
            focused: number.map(|number| pdf_syntax::ObjectId::new(number, 0)),
            ..tree::PageNotes::default()
        }];
        let update = tree::build_noted(&document, &noted);
        (update.focus, node(&update, update.focus).role())
    };
    let clicks: Vec<NodeId> = tree::click_places(&document)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let [element, unreached] = clicks.as_slice() else {
        panic!("both annotations have a place to click: {clicks:?}");
    };
    assert_eq!(on(Some(12)).0, *element);
    assert_eq!(on(Some(13)), (*unreached, Role::Link));
    assert_eq!(on(Some(14)), (NodeId(0), Role::Window));
    assert_eq!(on(None), (NodeId(0), Role::Window));
}

/// A page whose structure a bound cut says so in its status group, one item per bound, and a
/// disagreement between the two chains is said as a recovery (ADR 8974).
#[test]
fn a_page_read_in_part_says_where_it_was_cut() {
    let nodes = [element(None, "P", "the first of many paragraphs")];
    let noted = [tree::PageNotes {
        drawn: None,
        cut: viewer_core::StructureCut {
            nodes: true,
            recovered: true,
            ..viewer_core::StructureCut::default()
        },
        focused: None,
    }];
    let update = tree::build_noted(
        &DocumentView {
            window: "a window",
            document: "a document",
            pages: 3,
            viewport: (800.0, 1000.0),
            origin: (0.0, 0.0),
            shown: &[view(&nodes, &[])],
        },
        &noted,
    );
    let status = node(&update, NodeId(3));
    assert_eq!(status.role(), Role::Status);
    assert_eq!(status.children().len(), 2, "one item per bound that bit");
    let cut = node(&update, NodeId(1_000_000))
        .value()
        .unwrap_or_default()
        .to_owned();
    assert!(cut.contains("8192"), "the bound is named: {cut}");
    assert!(cut.contains("only the first"), "{cut}");
    let recovered = node(&update, NodeId(1_000_001))
        .value()
        .unwrap_or_default()
        .to_owned();
    assert!(recovered.contains("disagree"), "{recovered}");
    assert!(
        !recovered.contains("not read"),
        "a recovery is not worded as a refusal: {recovered}"
    );

    // A page read whole grows no such group.
    let whole = tree::build_noted(
        &DocumentView {
            window: "a window",
            document: "a document",
            pages: 3,
            viewport: (800.0, 1000.0),
            origin: (0.0, 0.0),
            shown: &[view(&nodes, &[])],
        },
        &[tree::PageNotes::default()],
    );
    assert!(whole.nodes.iter().all(|(id, _)| *id != NodeId(3)));
}

/// A form that was flattened or made to be printed is announced as the fields it shows, which
/// cannot be changed: ISO 32000-2 §14.8.5.6 has "form field roles and values in a non-interactive
/// form field … defined using a `PrintField` attribute on respective `Form` elements" (ADR 9763).
#[test]
fn a_printed_field_is_announced_as_the_field_it_was() {
    let field = |text: &str, role: Option<FieldRole>, checked: Checked, name: Option<&str>| {
        let nodes = [AccessibilityNode {
            print_field: Some(PrintField {
                role,
                checked,
                description: name.map(str::to_owned),
            }),
            ..element(None, "Form", text)
        }];
        node(&built(view(&nodes, &[])), NodeId(16)).clone()
    };

    let married = field("", Some(FieldRole::CheckBox), Checked::On, Some("Married"));
    assert_eq!(married.role(), Role::CheckBox);
    assert_eq!(married.toggled(), Some(Toggled::True));
    assert!(married.is_read_only());
    assert_eq!(married.label(), Some("Married"));
    assert_eq!(married.description(), None, "nothing of it is unknown");
    assert!(
        !married.supports_action(Action::Click),
        "there is no field to click"
    );

    // The mark a box is drawn with is not its name's place to be lost.
    let ticked = field(
        "X",
        Some(FieldRole::RadioButton),
        Checked::Neutral,
        Some("Single"),
    );
    assert_eq!(ticked.role(), Role::RadioButton);
    assert_eq!(ticked.toggled(), Some(Toggled::Mixed), "neither on nor off");
    assert_eq!(ticked.label(), Some("X"));
    assert_eq!(ticked.description(), Some("field: Single"));

    // Table 383: "the text that is the value of the field shall be the content of the Form
    // structure element".
    let written = field(
        "Ada",
        Some(FieldRole::TextValue),
        Checked::Off,
        Some("First name"),
    );
    assert_eq!(written.role(), Role::TextInput);
    assert_eq!(written.label(), Some("First name"));
    assert_eq!(written.value(), Some("Ada"));
    assert_eq!(
        written.toggled(),
        None,
        "a text field is neither on nor off"
    );

    // The table's default role is none, and a state alone does not say whose it is.
    let unknown = field("", None, Checked::On, Some("Something"));
    assert_eq!(unknown.role(), Role::Group);
    assert_eq!(unknown.toggled(), None);
}

/// A page's widgets that share one long list make no more option nodes than the page's bound, and
/// the page says that some were left out (ADR 9762).
#[test]
fn a_shared_list_makes_a_bounded_number_of_nodes() {
    let option = Choice {
        export: None,
        label: "o".to_owned(),
    };
    let list = Control::Choice(ChoiceControl {
        options: vec![option; 4096],
        selected: vec![1],
        ..ChoiceControl::default()
    });
    let options = |widgets: usize| {
        let nodes: Vec<AccessibilityNode> =
            (0..widgets).map(|_| form(Some(list.clone()))).collect();
        let update = built(view(&nodes, &[]));
        let held = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::ListBoxOption)
            .count();
        let lists = update
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::ListBox)
            .count();
        let said = update.nodes.iter().any(|(_, node)| {
            node.value()
                .is_some_and(|text| text.contains("65536 choices"))
        });
        (lists, held, said)
    };
    assert_eq!(options(16), (16, 65_536, false));
    assert_eq!(options(64), (64, 65_536, true));
}

/// Review 3174's H12: the headers of a page's cells are a product of what the file states, and
/// what is said of them is not. Each of 400 cells names all 400 headers, each of a kilobyte and a
/// half: said whole that is a quarter of a gigabyte. What is left out is counted, and it is the
/// end of the list, which the clause's order makes the most general.
#[test]
fn what_a_page_of_cells_says_of_its_headers_is_bounded_and_the_cut_is_said() {
    let count = 400;
    let nodes: Vec<AccessibilityNode> = (0..count)
        .map(|at| {
            let mut cell = header(None, "long", Some(HeaderScope::Column));
            cell.short = Some(format!("{at:03} {}", "é".repeat(750)));
            cell.headers = (0..count).collect();
            cell
        })
        .collect();
    let update = built(view(&nodes, &[]));
    let said: Vec<&str> = (0..count)
        .filter_map(|at| {
            node(&update, NodeId(16 + u64::try_from(at).expect("small"))).description()
        })
        .collect();
    assert_eq!(said.len(), count);
    let summed: usize = said.iter().map(|said| said.len()).sum();
    assert!(summed <= count * (4 * 1024 + 64), "{summed} bytes are said");
    let one = said[0];
    assert!(
        one.starts_with("headers, most specific first: 000 é") && one.contains("…, 001 é"),
        "{one}"
    );
    assert!(one.ends_with("…, and 397 more"), "{one}");
}

/// Headers inside headers each hold all the text below them, so each is read no further than what
/// is said of it.
#[test]
fn a_header_of_headers_is_said_no_longer_than_one() {
    let mut nodes: Vec<AccessibilityNode> = (0..300_usize)
        .map(|at| header(at.checked_sub(1), "twelve bytes", Some(HeaderScope::Row)))
        .collect();
    let mut cell = element(None, "TD", "1.4 million");
    cell.headers = vec![0, 298, 299];
    nodes.push(cell);
    let update = built(view(&nodes, &[]));
    let said = node(&update, NodeId(16 + 300))
        .description()
        .expect("the cell's headers");
    let (outer, inner) = said.split_once("…, ").expect("the outermost is cut");
    assert!(outer.len() <= 1024 + 64, "{} bytes", outer.len());
    assert_eq!(inner, "twelve bytes twelve bytes, twelve bytes");
}

/// However many reports a page's answer holds, no two nodes have one identifier: a platform's
/// adapter panics on a child named twice. The ones past the first are said as a number.
#[test]
fn a_flood_of_reports_leaves_every_identifier_its_own() {
    let reports = vec!["not drawn".to_owned(); 1_000_100];
    let nodes = [typed("words", (0.0, 0.0), 10.0)];
    let update = built(view(&nodes, &reports));
    let mut ids: Vec<u64> = update.nodes.iter().map(|(id, _)| id.0).collect();
    ids.sort_unstable();
    let all = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), all);
    let said = node(&update, NodeId(3)).children().len();
    assert_eq!(said, 1001);
    assert_eq!(
        node(&update, NodeId(1_001_000)).value(),
        Some("and 999100 more like these")
    );
}

/// The most a page answers with, elements and annotations each: every identifier is one node's.
#[test]
fn the_fullest_page_leaves_every_identifier_its_own() {
    let most = viewer_core::StructureCut::NODES;
    let nodes = vec![typed("words", (0.0, 0.0), 10.0); most];
    let widgets = vec![form(None); most];
    let update = built(PageView {
        widgets: &widgets,
        ..view(&nodes, &["not drawn".to_owned()])
    });
    let mut ids: Vec<u64> = update.nodes.iter().map(|(id, _)| id.0).collect();
    ids.sort_unstable();
    let all = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), all);
}
