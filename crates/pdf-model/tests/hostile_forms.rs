//! What a hostile forms-data file can make the reader do, each case run alone in a child process
//! under a processor-time bound (review 2498's harness C8, ADR 4325).
//!
//! The finding is review 2496's B12: XFDF 3.0's `<fields>` and `<field>` elements nest, and an
//! unnamed one adds no name to a field's path, so `MAX_FIELD_DEPTH` never sees it. Closing a
//! `<value>` searched every open element for the field it belongs to, so a million unnamed
//! `<fields>` around a million values was a million million steps in the host, on an import.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture's object numbers are small sums"
)]

use std::fmt::Write as _;
use std::time::Duration;

use crate::hostile_shapes::{self, Bounds};

/// A hundred thousand nested `<fields>` around one unnamed `<field>` holding a hundred thousand
/// empty `<value>`s: read within its processor time, and the nesting cut is named on `owed`.
#[test]
fn deeply_nested_unnamed_fields_are_read_in_bounded_time_and_cut_by_name() {
    const DEPTH: usize = 100_000;
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(5), usize::MAX), || {
            let mut xfdf = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <xfdf xmlns=\"http://ns.adobe.com/xfdf/\">",
            );
            xfdf.push_str(&"<fields>".repeat(DEPTH));
            xfdf.push_str("<field>");
            xfdf.push_str(&"<value></value>".repeat(DEPTH));
            xfdf.push_str("</field>");
            xfdf.push_str(&"</fields>".repeat(DEPTH));
            xfdf.push_str("</xfdf>");
            let data = pdf_model::xfdf::read(xfdf.as_bytes());
            let owed = data.map(|data| data.owed);
            assert!(
                owed.as_ref()
                    .is_ok_and(|owed| owed.iter().any(|line| line.contains("deeper"))),
                "the nesting past the bound is named: {owed:?}"
            );
        });
    outcome.assert_within_bounds();
}

/// The control: a named field inside a few unnamed `<fields>` still receives its value.
#[test]
fn a_named_field_inside_unnamed_fields_still_receives_its_value() {
    let xfdf = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                <xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><fields><fields>\
                <field name=\"a\"><fields><value>kept</value></fields></field>\
                </fields></fields></xfdf>";
    let data = pdf_model::xfdf::read(xfdf.as_bytes()).expect("well-formed XFDF");
    let field = data
        .fields
        .iter()
        .find(|field| field.name == "a")
        .expect("the named field is read");
    assert!(
        field.value.is_some(),
        "its value reaches it through an unnamed element"
    );
}

/// Review 2496's B02: an FDF `/Fields` tree of a hundred nameless nodes, each naming the next
/// twice in its `/Kids`. No node states a `/T`, so a bound counting named fields never fired and
/// the walk took 2^100 paths in the host, on an import. Walked once per node, it ends at the depth
/// bound, and that cut is named on `owed` and recorded on the file's channel.
#[test]
fn a_nameless_field_tree_named_twice_a_level_is_walked_once_and_cut_by_name() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(5), usize::MAX), || {
            let mut objects = vec![b"<< /FDF << /Fields [2 0 R] >> >>".to_vec()];
            objects.extend(hostile_shapes::chain(2, 100, |_, next| match next {
                Some(next) => format!("<< /Kids [{next} 0 R {next} 0 R] >>").into_bytes(),
                None => b"<< >>".to_vec(),
            }));
            let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
                .expect("the file opens");
            let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
            assert!(data.fields.is_empty(), "no node names a field");
            assert!(
                data.owed.iter().any(|line| line.contains("nested deeper")),
                "the depth cut is named: {:?}",
                data.owed
            );
            let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
            assert_eq!(cuts, ["model/fdf-field-tree-depth"]);
        });
    outcome.assert_within_bounds();
}

/// Ten seconds of processor time and 256 MiB live at once, counted: four times what one shared
/// value and a handle per field takes, and gibibytes below a copy of it per field.
fn counted() -> Bounds {
    Bounds::new(Duration::from_secs(10), 256 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    )
}

/// A page with one widget, object 5, at the bottom of a chain of fields numbered from 6 whose
/// top is `top` and whose every link is `link(number, child)`; returns the file.
fn under_a_chain(levels: usize, top: &str, link: impl Fn(usize, usize) -> String) -> Vec<u8> {
    let first = 6;
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{first} 0 R] >> >>")
            .into_bytes(),
        b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_vec(),
        b"<< >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources 3 0 R /Annots [5 0 R] >>"
            .to_vec(),
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] /Parent {} 0 R >>",
            first + levels - 1
        )
        .into_bytes(),
    ];
    for level in 0..levels {
        let number = first + level;
        let child = if level + 1 == levels { 5 } else { number + 1 };
        let parent = if level == 0 {
            top.to_owned()
        } else {
            format!("/Parent {} 0 R", number - 1)
        };
        objects.push(format!("<< {parent} {} >>", link(number, child)).into_bytes());
    }
    hostile_shapes::file(&objects, 1, "")
}

/// 2496-B07: §12.7.4.1's inheritance down a chain of 4096 fields, whose top states an inline `/V`
/// of 2^16 integers. Each level resolves its inheritable entries over its parent's, and each did
/// so over a copy of the parent's — `/V` included — so the chain held 4096 copies of the array.
/// Shared values make each level's copy one of handles; the chain stays unbounded (ADR 2448).
#[test]
fn an_inherited_value_is_shared_down_a_chain_not_copied_per_level() {
    let value = (0..1 << 16)
        .map(|item| format!("{item} "))
        .collect::<Vec<_>>()
        .concat();
    let top = format!("/FT /Tx /T (top) /V [{value}]");
    let bytes = under_a_chain(4096, &top, |_, child| format!("/Kids [{child} 0 R]"));
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let view = pdf_model::view::ViewState::of(&document);
        let fields = pdf_model::form::fields(&document, &page, &view);
        assert_eq!(fields.len(), 1, "the one widget is one field");
    });
    println!("B07: peak {:?} bytes", outcome.peak);
    outcome.assert_within_bounds();
}

/// 2496-B08: one parent whose `/Kids` names 2^16 widgets, every widget also listed in `/Fields`.
/// The table's walk read each listed widget's ancestry by copying its parent, `/Kids` and all,
/// so 2^16 entries copied 2^16 kids each — 2^32 objects, in the host. A shared parent is a
/// handle per entry.
#[test]
fn a_parent_named_by_every_listed_widget_is_read_in_place() {
    const WIDGETS: usize = 1 << 16;
    let kids = (0..WIDGETS)
        .map(|index| format!("{} 0 R", 4 + index))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{kids}] >> >>").into_bytes(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        format!("<< /FT /Btn /T (group) /Kids [{kids}] >>").into_bytes(),
    ];
    objects
        .extend((0..WIDGETS).map(|_| {
            b"<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] /Parent 3 0 R >>".to_vec()
        }));
    let bytes = hostile_shapes::file(&objects, 1, "");
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let table = pdf_model::view::widgets_by_field_name(&document);
        assert_eq!(
            table.get("group").map(Vec::len),
            Some(WIDGETS),
            "every widget is the group's"
        );
    });
    println!("B08: peak {:?} bytes", outcome.peak);
    outcome.assert_within_bounds();
}

/// 2496-B01: a `/Fields` chain of 4096 fields, every one's `/T` the same indirect string of
/// 64 KiB, each field's `/Kids` its next field and one widget stating no `/T`. §12.7.4.2 makes a
/// field's fully qualified name its parent's, a PERIOD and its own partial name, so the widget at
/// depth `d` is named by `d` copies of the string: kept as text per widget, the table held about
/// 4096² / 2 × 64 KiB, half a tebibyte. A name kept as a link to its parent's is one link per field,
/// and the tree stays unbounded (A1744, ADR 2448): 64 MiB, counted, is the claim of each test on
/// the chain, and [`HANG_GUARD`] of processor time the guard against a body that never ends
/// (ADR 5021).
/// The number of fields in 2496-B01's chain, and the bytes of the one partial name they share.
const LEVELS: usize = 4096;
const PARTIAL: usize = 64 << 10;
/// The processor time past which a child on the chain is a body that never ends, not a slow one.
const HANG_GUARD: Duration = Duration::from_secs(30);

/// 2496-B01's chain: object 3 a string of [`PARTIAL`] bytes, and from object 4 [`LEVELS`] fields
/// each `/T 3 0 R`, each followed by its widget, which states no `/T`; each field's `/Kids` its
/// widget and the next field. With `page`, the last object is a page whose `/Annots` lists every
/// widget from the top of the chain down; with `printed` as well, each field holds the value `v`
/// and each widget sets Table 167's Print flag, so a print check reads every one.
fn long_partial_chain(page: bool, printed: bool) -> Vec<u8> {
    let first = 4;
    let page_number = first + 2 * LEVELS;
    let pages = if page {
        format!("<< /Type /Pages /Kids [{page_number} 0 R] /Count 1 >>")
    } else {
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned()
    };
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{first} 0 R] >> >>")
            .into_bytes(),
        pages.into_bytes(),
        format!("({})", "a".repeat(PARTIAL)).into_bytes(),
    ];
    for level in 0..LEVELS {
        let field = first + 2 * level;
        let parent = if level == 0 {
            String::new()
        } else {
            format!("/Parent {} 0 R", field - 2)
        };
        let kids = if level + 1 == LEVELS {
            format!("[{} 0 R]", field + 1)
        } else {
            format!("[{} 0 R {} 0 R]", field + 2, field + 1)
        };
        let (value, flags) = if printed {
            ("/V (v)", "/F 4")
        } else {
            ("", "")
        };
        objects.push(format!("<< /FT /Tx /T 3 0 R {value} {parent} /Kids {kids} >>").into_bytes());
        objects.push(
            format!(
                "<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] {flags} /Parent {field} 0 R >>"
            )
            .into_bytes(),
        );
    }
    if page {
        let widgets: Vec<String> = (0..LEVELS)
            .map(|level| format!("{} 0 R", first + 2 * level + 1))
            .collect();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{}] >>",
                widgets.join(" ")
            )
            .into_bytes(),
        );
    }
    hostile_shapes::file(&objects, 1, "")
}

#[test]
fn a_deep_chain_of_long_partial_names_is_one_link_per_field() {
    let bytes = long_partial_chain(false, false);
    let bounds = Bounds::new(HANG_GUARD, 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let table = pdf_model::view::widgets_by_field_name(&document);
        assert_eq!(table.len(), LEVELS, "one field a level, one widget each");
        assert_eq!(
            table.get(&"a".repeat(PARTIAL)).map(Vec::len),
            Some(1),
            "the top field's name is its own partial name"
        );
    });
    println!(
        "B01: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// 2496-B01 on a page: the chain's 4096 widgets listed in one page's `/Annots`, and the page's
/// fields described for a host (`form::fields`). Each field's name crosses as a link, as the table
/// holds it, and its text is made where a host shows it; made for every field here, the
/// description held 4096² / 2 × 64 KiB of names. The bounds are the table's own.
#[test]
fn a_page_of_the_deep_chains_widgets_names_each_field_by_one_link() {
    let bytes = long_partial_chain(true, false);
    let bounds = Bounds::new(HANG_GUARD, 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let view = pdf_model::view::ViewState::of(&document);
        let fields = pdf_model::form::fields(&document, &page, &view);
        assert_eq!(fields.len(), LEVELS, "one field a level, one widget each");
        assert_eq!(
            fields[0].name.qualified,
            "a".repeat(PARTIAL),
            "the top field's name is its own partial name"
        );
        assert_eq!(
            fields[LEVELS - 1].name.qualified.len(),
            LEVELS * (PARTIAL + 1) - 1,
            "the bottom field's name joins every level's"
        );
    });
    println!(
        "B01 on a page: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// 2496-B01 printed: every field of the chain holds a value and every widget prints, so the print
/// verdict (ADR 4340's first check) reads all 4096 and names each one. Each name is the field
/// tree's link, its text made where a verdict is shown (ADR 4761); made for every field here, the
/// list held 4096² / 2 × 64 KiB of names. Every field is still named, and its name joins every
/// level's: RFC 0017 §0's "never omit" is about the check reading every field, and it does.
#[test]
fn the_print_verdict_names_each_field_of_the_deep_chain_by_one_link() {
    let bytes = long_partial_chain(true, true);
    let bounds = Bounds::new(HANG_GUARD, 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = pdf_model::view::ViewState::of(&document);
        view.set_purpose(pdf_model::optional_content::Purpose::Print);
        let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
        let fields = pdf_model::printed::check(&document, &page, &view, &interpretation);
        assert_eq!(
            fields.len(),
            LEVELS,
            "every field the page prints is checked"
        );
        for (level, field) in fields.iter().enumerate() {
            assert_eq!(
                field.field.link().len(),
                (level + 1) * (PARTIAL + 1) - 1,
                "field {level} is named, joining every level above it"
            );
        }
        assert_eq!(
            fields[0].field,
            "a".repeat(PARTIAL).as_str(),
            "the top field's name is its own partial name"
        );
    });
    println!(
        "B01 printed: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// The fields an FDF file may list in all (`forms_data::MAX_FIELDS`), over its `/Fields`, its
/// templates' and its embedded files' together.
const FDF_FIELDS: usize = 65536;

/// `n` one-letter-or-more field dictionaries, written directly into one array.
fn direct_fields(n: usize) -> String {
    let mut array = String::from("[");
    for index in 0..n {
        let _ = write!(array, "<< /T (f{index}) >> ");
    }
    array.push(']');
    array
}

/// Review 2496's B03: 64 pages each naming one `/Templates` array of 64 templates, each naming one
/// `/Fields` array of 2^16 fields. Bounded per tree, that was 2^28 fields from a file of a few
/// hundred kilobytes; bounded per file it is 2^16, the cut named on `owed` and on the channel.
/// Planted at 64 x 64 rather than the audit's 4096 x 4096, which is the same defect at a size a
/// shared machine's counted allocator refuses in seconds rather than after gibibytes.
#[test]
fn templates_naming_one_fields_array_share_the_files_field_allowance() {
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let pages = hostile_shapes::references(3, 64);
        let objects = vec![
            format!("<< /FDF << /Pages [{pages}] >> >>").into_bytes(),
            b"null".to_vec(),
            b"<< /Templates 4 0 R >>".to_vec(),
            format!("[{}]", hostile_shapes::references(5, 64)).into_bytes(),
            b"<< /TRef << /Name (t) >> /Fields 6 0 R >>".to_vec(),
            direct_fields(FDF_FIELDS).into_bytes(),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        let listed: usize = data
            .pages
            .iter()
            .flat_map(|page| &page.templates)
            .map(|template| template.fields.len())
            .sum();
        assert_eq!(listed, FDF_FIELDS, "the file's fields, once");
        assert!(
            data.owed
                .iter()
                .any(|line| line.contains("fields past the allowance")),
            "the cut is named: {:?}",
            data.owed
        );
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-fields"]);
    });
    outcome.assert_within_bounds();
}

/// B03's second half: an FDF file of one field more than the reader lists. The fields up to the
/// allowance are read, and the one past it is said rather than dropped in silence.
#[test]
fn a_field_past_the_files_allowance_is_named() {
    let objects = vec![
        b"<< /FDF << /Fields 2 0 R >> >>".to_vec(),
        direct_fields(FDF_FIELDS + 1).into_bytes(),
    ];
    let document =
        pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens");
    let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
    assert_eq!(data.fields.len(), FDF_FIELDS);
    assert!(
        data.owed
            .iter()
            .any(|line| line.contains("fields past the allowance")),
        "the cut is named: {:?}",
        data.owed
    );
    let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["model/fdf-fields"]);
}

/// Review 2496's B04: one field whose `/Opt` names one 1 MiB string 100 000 times. Decoded per
/// element that was 100 GiB from a file under 3 MiB; charged to the file's text allowance before
/// each decode, it stops at 16 MiB, keeps every element's place, and names the cut.
#[test]
fn options_naming_one_long_string_are_charged_before_they_are_decoded() {
    const ELEMENTS: usize = 100_000;
    let bounds = Bounds::new(Duration::from_secs(10), 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let string = format!("({})", "a".repeat(1 << 20));
        let objects = vec![
            b"<< /FDF << /Fields [2 0 R] >> >>".to_vec(),
            format!(
                "<< /T (choice) /Opt [{}] >>",
                hostile_shapes::references(3, ELEMENTS)
            )
            .into_bytes(),
            string.into_bytes(),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        let options = data.fields[0].options.as_ref().expect("the /Opt is read");
        assert_eq!(options.len(), ELEMENTS, "every element keeps its place");
        assert!(
            data.owed
                .iter()
                .any(|line| line.contains("/Opt entries past the allowance")),
            "the cut is named: {:?}",
            data.owed
        );
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-text-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// 2496-B10: a §12.7.5.2.4 radio set of 20 000 widgets on one page, the first half answering to
/// the on state `/b` and the second to `/a`, and a value this reader replaced naming `/a`. Table
/// 229's bit 26 being clear turns on only the first button answering to the name; each widget
/// holding `/a` searched the kids before it for that first one, past every `/b`, so a draw
/// resolved 5 × 10^7 kids. The first holder of each state is read once per set (ADR 5925).
#[test]
fn a_radio_set_drawn_with_a_replaced_value_asks_each_kid_once() {
    const WIDGETS: usize = 20_000;
    let first = 6;
    let kids = (0..WIDGETS)
        .map(|index| format!("{} 0 R", first + index))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".to_vec(),
        b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_vec(),
        format!("<< /FT /Btn /Ff 49152 /T (group) /V /Off /Kids [{kids}] >>").into_bytes(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> /Annots [{kids}] >>"
        )
        .into_bytes(),
        hostile_shapes::stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b""),
    ];
    objects.extend((0..WIDGETS).map(|index| {
        let on = if index < WIDGETS / 2 { "b" } else { "a" };
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] /Parent 3 0 R \
             /AP << /N << /{on} 5 0 R /Off 5 0 R >> >> >>"
        )
        .into_bytes()
    }));
    let bytes = hostile_shapes::file(&objects, 1, "");
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = pdf_model::view::ViewState::of(&document);
        let replaced = view.set_field(
            &document,
            "group",
            &pdf_model::view::Entered::Text("a".to_owned()),
        );
        assert!(replaced > 0, "the value reaches the set");
        let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
        drop(interpretation);
    });
    println!("B10: processor {:?}", outcome.processor);
    outcome.assert_within_bounds();
}

/// 2496-B10's shape through a direct `/Parent`: the same set of 20 000 widgets, each naming its
/// field by a direct copy of the field's dictionary whose `/Kids` is one indirect array. Table 226
/// lets `/Parent` be written in place, so the set's kids are not the widget's own bytes but one
/// shared object, and a first-holder walk per widget resolved 5 × 10^7 kids from a file linear in
/// the set. The memo is keyed by the `/Kids` array itself where it is written as a reference.
#[test]
fn a_radio_set_named_through_direct_parents_asks_each_kid_once() {
    const WIDGETS: usize = 20_000;
    let first = 7;
    let kids = (0..WIDGETS)
        .map(|index| format!("{} 0 R", first + index))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".to_vec(),
        b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_vec(),
        b"<< /FT /Btn /Ff 49152 /T (group) /V /Off /Kids 6 0 R >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << >> /Annots [{kids}] >>"
        )
        .into_bytes(),
        hostile_shapes::stream("/Type /XObject /Subtype /Form /BBox [0 0 1 1]", b""),
        format!("[{kids}]").into_bytes(),
    ];
    objects.extend((0..WIDGETS).map(|index| {
        let on = if index < WIDGETS / 2 { "b" } else { "a" };
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] \
             /Parent << /FT /Btn /Ff 49152 /T (group) /Kids 6 0 R >> \
             /AP << /N << /{on} 5 0 R /Off 5 0 R >> >> >>"
        )
        .into_bytes()
    }));
    let bytes = hostile_shapes::file(&objects, 1, "");
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = pdf_model::view::ViewState::of(&document);
        let replaced = view.set_field(
            &document,
            "group",
            &pdf_model::view::Entered::Text("a".to_owned()),
        );
        assert!(replaced > 0, "the value reaches the set");
        let started = std::time::Instant::now();
        let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
        eprintln!("B10 direct: drawn in {:?}", started.elapsed());
        drop(interpretation);
    });
    print!("{}", outcome.stderr);
    println!("B10 direct: processor {:?}", outcome.processor);
    outcome.assert_within_bounds();
}

/// 2496-B15: a comb field of `/MaxLen` 16 384 holding 16 384 characters, hit at its right edge
/// and at its left. Table 231 bit 25 puts one character in each cell, and the hit went back from a
/// cell to a code by recounting the drawn characters before each boundary in turn, so the right
/// edge cost 1.3 × 10^8 steps that the left edge did not. The count is a prefix sum read once
/// (ADR 5927), and the two hits cost the same layout.
#[test]
fn a_hit_at_the_end_of_a_long_comb_costs_what_a_hit_at_its_start_does() {
    const CELLS: usize = 16_384;
    let value = "x".repeat(CELLS);
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /DA (/Helv 1 Tf 0 g) >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 20000 100] /Annots [4 0 R] >>".to_vec(),
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 16384 20] /FT /Tx /Ff 16777216 \
             /MaxLen {CELLS} /T (comb) /V ({value}) /DA (/Helv 1 Tf 0 g) >>"
        )
        .into_bytes(),
    ];
    let bytes = hostile_shapes::file(&objects, 1, "");
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(bytes).expect("the table is exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let view = pdf_model::view::ViewState::of(&document);
        let hit = |x: f32| {
            let started = std::time::Instant::now();
            let offset = view.offset_at(&document, &page, (10.0, 10.0), (x, 10.0));
            (offset, started.elapsed())
        };
        let (start, at_start) = hit(0.0);
        let (end, at_end) = hit(16_384.0);
        eprintln!("B15: start {at_start:?}, end {at_end:?}");
        assert_eq!(start, Some(0), "the left edge is the value's start");
        assert_eq!(end, Some(CELLS), "the right edge is the value's end");
        assert!(
            at_end < at_start * 3 + Duration::from_millis(20),
            "the right edge cost {at_end:?} against the left edge's {at_start:?}"
        );
    });
    print!("{}", outcome.stderr);
    outcome.assert_within_bounds();
}

/// Review 2496's B13 (ADR 6119): 2048 FDF fields all named `x`, each naming one shared `/Opt` of
/// 64 strings, matched to a document whose field `x` has 64 widgets. §12.7.8.3.2 matches each
/// field to every widget of its name, and each pair copied the field's `/Opt`: 131 072 copies of
/// 4 KiB of text, about 760 MB from a file of a few kilobytes. Priced before a pair is built, the
/// values are refused whole and the cut is named.
#[test]
fn fields_of_one_name_matched_to_many_widgets_are_priced_before_they_are_copied() {
    const FIELDS: usize = 2048;
    const WIDGETS: u32 = 64;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let mut options = String::new();
        for index in 0..64 {
            let _ = write!(options, "({index:064}) ");
        }
        let fields = "<< /T (x) /Opt 3 0 R >> ".repeat(FIELDS);
        let objects = vec![
            b"<< /FDF << /Fields 2 0 R >> >>".to_vec(),
            format!("[{fields}]").into_bytes(),
            format!("[{options}]").into_bytes(),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        assert_eq!(data.fields.len(), FIELDS, "every field is read");
        let widgets: pdf_model::view::FieldTable = [(
            "x".to_owned(),
            (10..10 + WIDGETS)
                .map(|number| pdf_syntax::ObjectId::new(number, 0))
                .collect(),
        )]
        .into_iter()
        .collect();
        let matched = pdf_model::forms_data::match_to_document(
            &data,
            &widgets,
            &mut pdf_model::forms_data::Matching::of(&document),
        );
        assert!(matched.pairs.is_empty(), "no value is imported in part");
        assert_eq!(
            matched.cut.map(|cut| cut.bound.name),
            Some("model/fdf-matched-bytes")
        );
    });
    outcome.assert_within_bounds();
}

/// The control: one field of each name matched to its widgets is imported.
#[test]
fn a_field_matched_to_each_of_its_widgets_is_imported() {
    let objects = vec![b"<< /FDF << /Fields [<< /T (x) /V (v) /Opt [(a) (b)] >>] >> >>".to_vec()];
    let document =
        pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens");
    let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
    let widgets: pdf_model::view::FieldTable = [(
        "x".to_owned(),
        (10..74)
            .map(|number| pdf_syntax::ObjectId::new(number, 0))
            .collect(),
    )]
    .into_iter()
    .collect();
    let matched = pdf_model::forms_data::match_to_document(
        &data,
        &widgets,
        &mut pdf_model::forms_data::Matching::of(&document),
    );
    assert_eq!(matched.pairs.len(), 64);
    assert!(matched.cut.is_none());
}

/// The same product through a template: 2048 dictionaries of Table 252's `/Fields` stating a value
/// of a field `a` with 512 fields below it, each of which would inherit it. The list is priced as
/// the file's own is, whether `/Rename` leaves the values to the document's fields or gives them to
/// the template's copies, and the template named a second time says nothing twice.
#[test]
fn a_templates_fields_are_priced_before_they_are_matched() {
    const FIELDS: usize = 2048;
    const WIDGETS: u32 = 512;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let mut kids = String::new();
        for index in 0..WIDGETS {
            let _ = write!(kids, "{} 0 R ", 6 + index);
        }
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> \
              /Names << /Templates << /Names [(t) 4 0 R] >> >> >>"
                .to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            format!("<< /Type /Template /MediaBox [0 0 100 100] /Annots [{kids}] >>").into_bytes(),
            format!("<< /FT /Tx /T (a) /Kids [{kids}] >>").into_bytes(),
        ];
        for index in 0..WIDGETS {
            objects.push(
                format!(
                    "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /Parent 5 0 R /T (k{index}) >>"
                )
                .into_bytes(),
            );
        }
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the document opens");
        for rename in [false, true] {
            let objects = vec![
                b"<< /FDF << /Pages [<< /Templates [2 0 R 2 0 R] >>] >> >>".to_vec(),
                format!("<< /TRef << /Name (t) >> /Rename {rename} /Fields 3 0 R >>").into_bytes(),
                format!("[{}]", "<< /T (a) /V (x) >> ".repeat(FIELDS)).into_bytes(),
            ];
            let file = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
                .expect("the file opens");
            let data = pdf_model::forms_data::FormsData::read(&file).expect("an FDF file");
            let mut view = pdf_model::view::ViewState::of(&document);
            let imported = view.import(&document, &data);
            assert_eq!(imported.widgets, 0, "/Rename {rename}");
            let named = imported
                .refused
                .iter()
                .filter(|line| line.contains("model/fdf-matched-bytes"))
                .count();
            assert_eq!(named, 1, "/Rename {rename}: {:?}", imported.refused);
        }
    });
    outcome.assert_within_bounds();
}

/// One allowance for the whole import: a list of three fifths of it is matched, a second of the
/// same size is refused with the cut, and a third, however small, is not matched and says nothing.
#[test]
fn the_lists_of_one_import_share_one_allowance() {
    use pdf_model::forms_data::{FormsData, Import, MAX_MATCHED_BYTES, Matching, match_fields};
    const WIDGETS: usize = 256;
    let share = usize::try_from(MAX_MATCHED_BYTES).expect("64 MiB") / 5 * 3;
    let count = share / (WIDGETS * size_of::<Import>());
    let objects = vec![
        format!(
            "<< /FDF << /Fields [{}] >> >>",
            "<< /T (x) /V (v) >> ".repeat(count)
        )
        .into_bytes(),
    ];
    let document =
        pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens");
    let data = FormsData::read(&document).expect("an FDF file");
    let widgets: pdf_model::view::FieldTable = [(
        "x".to_owned(),
        (10..)
            .take(WIDGETS)
            .map(|number| pdf_syntax::ObjectId::new(number, 0))
            .collect(),
    )]
    .into_iter()
    .collect();
    let mut held = Matching::of(&document);
    let first = match_fields(&data.fields, &widgets, &mut held);
    assert_eq!(first.pairs.len(), count * WIDGETS);
    assert!(first.cut.is_none() && !held.is_cut());
    let second = match_fields(&data.fields, &widgets, &mut held);
    assert!(second.pairs.is_empty() && held.is_cut());
    assert_eq!(
        second.cut.map(|cut| cut.bound.name),
        Some("model/fdf-matched-bytes")
    );
    let third = match_fields(&data.fields[..1], &widgets, &mut held);
    assert!(third.pairs.is_empty() && third.cut.is_none());
}

/// Integers in the array the tests below name from many places: 200 kB of file, and 2.4 MB a copy.
const SHARED_INTEGERS: usize = 100_000;

/// **Every element of a copy is charged, however deep it lies.** A thousand fields each naming one
/// object: a value holding a long array inside another, the same under a key of an action and of an
/// appearance, a megabyte of rich text, and a megabyte the file's `/Encoding` has rewritten. Each
/// field's is a copy of its own, a gigabyte or more in all from a file of a few hundred kilobytes.
/// The copies stop at the file's allowance, the cut is named once, the field past it says what it
/// lost, and every field is still listed.
#[test]
fn copies_of_one_object_are_charged_element_by_element() {
    const FIELDS: usize = 1000;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let numbers = "0 ".repeat(SHARED_INTEGERS);
        let text = format!("({})", "a".repeat(1 << 20));
        for (key, shared, encoding) in [
            ("/V", format!("[[{numbers}]]"), ""),
            ("/A", format!("<< /S /GoTo /D [[{numbers}]] >>"), ""),
            ("/AP", format!("<< /N << /X [{numbers}] >> >>"), ""),
            ("/RV", text.clone(), ""),
            ("/V", text, "/Encoding /utf_8"),
        ] {
            let objects = vec![
                format!("<< /FDF << {encoding} /Fields 2 0 R >> >>").into_bytes(),
                format!("[{}]", format!("<< /T (x) {key} 3 0 R >> ").repeat(FIELDS)).into_bytes(),
                shared.into_bytes(),
            ];
            let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
                .expect("the file opens");
            let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
            assert_eq!(data.fields.len(), FIELDS, "{key}: every field is listed");
            let holds = |field: &pdf_model::forms_data::FdfField| {
                field.value.is_some()
                    || field.actions.is_some()
                    || field.appearance.is_some()
                    || field.rich_value.is_some()
            };
            let (first, last) = (&data.fields[0], &data.fields[FIELDS - 1]);
            assert!(holds(first), "{key}: {:?}", first.owed);
            assert!(!holds(last), "{key}: the last field holds no copy");
            assert!(
                last.owed.iter().any(|line| line.starts_with(key)),
                "{key}: {:?}",
                last.owed
            );
            let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
            assert_eq!(cuts, ["model/fdf-copied-bytes"], "{key}");
            assert!(
                data.owed.iter().any(|line| line.contains("not copied")),
                "{key}: {:?}",
                data.owed
            );
        }
    });
    outcome.assert_within_bounds();
}

/// The same for the annotations of §12.7.8.3.4, which are copied whole: one dictionary listed a
/// thousand times. Those past the allowance keep their page and state no dictionary.
#[test]
fn annotations_naming_one_object_share_the_files_copies() {
    const ANNOTATIONS: usize = 1000;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let numbers = "0 ".repeat(SHARED_INTEGERS);
        let objects = vec![
            format!(
                "<< /FDF << /Annots [{}] >> >>",
                hostile_shapes::references(2, ANNOTATIONS)
            )
            .into_bytes(),
            format!("<< /Subtype /Ink /Page 0 /Rect [0 0 9 9] /InkList [[{numbers}]] >>")
                .into_bytes(),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        assert_eq!(data.annotations.len(), ANNOTATIONS);
        assert!(data.annotations[0].dictionary.is_some());
        let last = &data.annotations[ANNOTATIONS - 1];
        assert!(last.dictionary.is_none() && last.page == Some(0));
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-copied-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// And for the pages of a second file (Table 253's `/F`): two hundred template pages whose
/// annotations name one long array, which is copied for each page because an annotation is of one
/// (Table 166's `/P`). The pages that fit are added and each of the others is named.
#[test]
fn pages_of_a_supplied_file_share_its_copies() {
    supplied_pages_naming_one_array(
        "/Annots [<< /Type /Annot /Subtype /Square /Rect [0 0 9 9] /X 4 0 R >>]",
        false,
    );
}

/// What the pages draw with is copied once however many name it, so two hundred pages of one
/// array in their resources all fit (ADR 10082).
#[test]
fn resources_pages_of_a_supplied_file_share_are_copied_once() {
    supplied_pages_naming_one_array("/Resources << /Properties << /P << /X 4 0 R >> >> >>", true);
}

/// Supplies two hundred template pages, each stating `entry`, whose object 4 is one long array.
#[expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a failure"
)]
fn supplied_pages_naming_one_array(entry: &'static str, all_fit: bool) {
    const PAGES: usize = 200;
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let document = pdf_syntax::Document::open(hostile_shapes::file(
            &[
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            ],
            1,
            "",
        ))
        .expect("the document opens");

        let mut names = String::new();
        let mut templates = String::new();
        for index in 0..PAGES {
            let _ = write!(names, "(p{index:03}) {} 0 R ", 5 + index);
            let _ = write!(
                templates,
                "<< /Templates [<< /TRef << /F (lib.pdf) /Name (p{index:03}) >> >>] >> "
            );
        }
        let mut objects = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [{names}] >> >> >>"
            )
            .into_bytes(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            format!("[{}]", "0 ".repeat(SHARED_INTEGERS)).into_bytes(),
        ];
        for _ in 0..PAGES {
            objects.push(
                format!("<< /Type /Template /MediaBox [0 0 100 100] {entry} >>").into_bytes(),
            );
        }
        let library = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the library opens");
        let file = pdf_syntax::Document::open(hostile_shapes::file(
            &[format!("<< /FDF << /Pages [{templates}] >> >>").into_bytes()],
            1,
            "",
        ))
        .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&file).expect("an FDF file");
        let mut view = pdf_model::view::ViewState::of(&document);
        view.import(&document, &data);
        let supplied = view.supply_named_pages(&document, "lib.pdf", &library);
        if all_fit {
            assert_eq!(supplied.pages, PAGES, "{:?}", supplied.refused);
            return;
        }
        assert!(
            supplied.pages > 0 && supplied.pages < PAGES,
            "{} pages",
            supplied.pages
        );
        assert_eq!(supplied.refused.len(), PAGES - supplied.pages);
        let cuts: Vec<_> = library.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-copied-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// The fields of a second file's template share the supply's allowance: four thousand widgets
/// under one chain of a thousand fields, each naming one megabyte of default appearance, which is
/// read for each of them. The template is refused whole, by the supply's own cut (ADR 10082).
#[test]
fn the_fields_of_a_supplied_page_are_charged_for_what_they_share() {
    const WIDGETS: usize = 4000;
    const DEPTH: usize = 1000;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let document = pdf_syntax::Document::open(hostile_shapes::file(
            &[
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            ],
            1,
            "",
        ))
        .expect("the document opens");
        let first = 7 + DEPTH;
        let widgets: String = (0..WIDGETS).fold(String::new(), |mut out, index| {
            let _ = write!(out, "{} 0 R ", first + index);
            out
        });
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] >> \
              /Names << /Templates << /Names [(p) 4 0 R] >> >> >>"
                .to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            format!("<< /Type /Template /MediaBox [0 0 100 100] /Annots [{widgets}] >>")
                .into_bytes(),
            format!("({})", " ".repeat(1 << 20)).into_bytes(),
            b"null".to_vec(),
        ];
        for level in 0..DEPTH {
            let parent = if level == 0 {
                String::new()
            } else {
                format!("/Parent {} 0 R", 6 + level)
            };
            objects.push(
                format!("<< /T (a) /FT /Tx {parent} /Kids [{} 0 R] >>", 8 + level).into_bytes(),
            );
        }
        for _ in 0..WIDGETS {
            objects.push(
                format!(
                    "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /DA 5 0 R \
                     /Parent {} 0 R >>",
                    first - 1
                )
                .into_bytes(),
            );
        }
        let library = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the library opens");
        let file = pdf_syntax::Document::open(hostile_shapes::file(
            &[
                b"<< /FDF << /Pages [<< /Templates [<< /TRef << /F (lib.pdf) /Name (p) >> >>] >>] \
                  >> >>"
                    .to_vec(),
            ],
            1,
            "",
        ))
        .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&file).expect("an FDF file");
        let mut view = pdf_model::view::ViewState::of(&document);
        view.import(&document, &data);
        let supplied = view.supply_named_pages(&document, "lib.pdf", &library);
        assert_eq!((supplied.pages, supplied.refused.len()), (0, 1));
        assert!(view.supplement().is_none());
        let cuts: Vec<_> = library.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-copied-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// A megabyte of text string that comes to nothing: §7.9.2.2.2's language escape sequences, one
/// after another, behind §7.9.2.2.1's UTF-8 marker. Each states a language and is no character of
/// the text.
fn text_of_escapes_alone() -> Vec<u8> {
    let mut text = b"\xEF\xBB\xBF".to_vec();
    while text.len() < 1 << 20 {
        text.extend_from_slice(b"\x1Ben\x1B");
    }
    text
}

/// [`text_of_escapes_alone`] as a literal string of a file, or as the data of a stream.
fn escapes_as(stream: bool) -> Vec<u8> {
    let text = text_of_escapes_alone();
    if stream {
        let mut object = format!("<< /Length {} >>\nstream\n", text.len()).into_bytes();
        object.extend_from_slice(&text);
        object.extend_from_slice(b"\nendstream");
        object
    } else {
        [b"(".as_slice(), &text, b")"].concat()
    }
}

/// **A text is charged for what it is decoded from.** A thousand fields each naming one megabyte
/// of escape sequences as its rich text: each
/// decodes the megabyte and holds nothing, so a charge of what is held is no charge and the file
/// buys a gibibyte of decoding with a thousand short fields. The one cut is the count: the file's
/// copies ran out, which they do only where the bytes were charged (ADR 9928).
#[test]
fn text_that_decodes_to_nothing_is_charged_for_its_bytes() {
    text_that_decodes_to_nothing("/RV 3 0 R", false);
}

/// The same, where the rich text is a stream.
#[test]
fn a_stream_of_text_that_decodes_to_nothing_is_charged_for_its_bytes() {
    text_that_decodes_to_nothing("/RV 3 0 R", true);
}

/// The same, where the text is the name of a page an appearance is taken from.
#[test]
fn a_page_name_that_decodes_to_nothing_is_charged_for_its_bytes() {
    text_that_decodes_to_nothing("/APRef << /N << /Name 3 0 R >> >>", false);
}

/// Reads a file of a thousand fields stating `entry`, whose object 3 is a megabyte of escape
/// sequences, as a stream where `stream` says so.
#[expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a failure"
)]
fn text_that_decodes_to_nothing(entry: &'static str, stream: bool) {
    const FIELDS: usize = 1000;
    let outcome = hostile_shapes::in_a_child(counted(), move || {
        let objects = vec![
            b"<< /FDF << /Fields 2 0 R >> >>".to_vec(),
            format!("[{}]", format!("<< /T (x) {entry} >> ").repeat(FIELDS)).into_bytes(),
            escapes_as(stream),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        assert_eq!(data.fields.len(), FIELDS, "every field is listed");
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-copied-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// The same for the page names of a file's templates, which are charged to the file's text as its
/// fields' names are: a thousand templates naming one megabyte stop at 16 MiB of it, and the cut
/// is named.
#[test]
fn template_page_names_are_charged_to_the_files_text() {
    const TEMPLATES: usize = 1000;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let template = "<< /TRef << /Name 2 0 R >> >> ";
        let objects = vec![
            format!(
                "<< /FDF << /Pages [<< /Templates [{}] >>] >> >>",
                template.repeat(TEMPLATES)
            )
            .into_bytes(),
            format!("({})", "a".repeat(1 << 20)).into_bytes(),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        assert_eq!(data.pages[0].templates.len(), 16, "16 MiB of names");
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-text-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// A supplied page that cannot be used costs what it was decoded from. Two hundred template pages
/// name one megabyte of content and, after it, a stream no filter here decodes, so each page is
/// refused for content it lacks once the megabyte has been decoded for it. The supply's copies run
/// out, and no page past them is decoded.
#[test]
fn a_supplied_page_refused_for_its_content_is_charged_for_what_was_decoded() {
    const PAGES: usize = 200;
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let document = pdf_syntax::Document::open(hostile_shapes::file(
            &[
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            ],
            1,
            "",
        ))
        .expect("the document opens");
        let mut names = String::new();
        let mut templates = String::new();
        for index in 0..PAGES {
            let _ = write!(names, "(p{index:03}) {} 0 R ", 6 + index);
            let _ = write!(
                templates,
                "<< /Templates [<< /TRef << /F (lib.pdf) /Name (p{index:03}) >> >>] >> "
            );
        }
        let content = " ".repeat(1 << 20);
        let mut objects = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [{names}] >> >> >>"
            )
            .into_bytes(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_vec(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
            b"<< /Length 1 /Filter /NoSuchFilter >>\nstream\nx\nendstream".to_vec(),
        ];
        for _ in 0..PAGES {
            objects.push(
                b"<< /Type /Template /MediaBox [0 0 100 100] /Contents [4 0 R 5 0 R] >>".to_vec(),
            );
        }
        let library = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the library opens");
        let file = pdf_syntax::Document::open(hostile_shapes::file(
            &[format!("<< /FDF << /Pages [{templates}] >> >>").into_bytes()],
            1,
            "",
        ))
        .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&file).expect("an FDF file");
        let mut view = pdf_model::view::ViewState::of(&document);
        view.import(&document, &data);
        let supplied = view.supply_named_pages(&document, "lib.pdf", &library);
        assert_eq!((supplied.pages, supplied.refused.len()), (0, PAGES));
        let cuts: Vec<_> = library.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-copied-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// A stream of 300 MiB of spaces after `text`, held in a few hundred kilobytes: more than a child
/// may hold decoded, and less than the reader's own limit for one stream.
#[expect(
    clippy::expect_used,
    reason = "test code: writing to a vector does not fail"
)]
fn a_stream_of_much_space(text: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut deflated = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    deflated.write_all(text).expect("the text is written");
    let spaces = vec![b' '; 1 << 16];
    for _ in 0..(300 << 20) / spaces.len() {
        deflated.write_all(&spaces).expect("the spaces are written");
    }
    let data = deflated.finish().expect("the stream is written");
    let mut object = format!(
        "<< /Type /EmbeddedFile /Filter /FlateDecode /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    object.extend_from_slice(&data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// **A stream is decoded no further than what it may be charged.** One embedded forms data file and
/// one script before the import, each a stream of 300 MiB in a few hundred kilobytes: neither is
/// held whole to be refused by its length afterwards, and each is named (ADR 9928).
#[test]
fn an_embedded_file_and_a_script_are_decoded_no_further_than_they_may_be_long() {
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let objects = vec![
            b"<< /FDF << /Fields [<< /T (a) /V (x) >>] /JavaScript << /Before 3 0 R >> \
              /EmbeddedFDFs [<< /Type /Filespec /F (in.fdf) /EF << /F 2 0 R >> >>] >> >>"
                .to_vec(),
            a_stream_of_much_space(b"%FDF-1.2\n"),
            a_stream_of_much_space(b"ran();"),
        ];
        let document = pdf_syntax::Document::open(hostile_shapes::file(&objects, 1, ""))
            .expect("the file opens");
        let data = pdf_model::forms_data::FormsData::read(&document).expect("an FDF file");
        assert_eq!(data.fields.len(), 1, "the file's own field is read");
        assert_eq!(data.embedded.len(), 0, "the long one is not read");
        let named = |entry: &str| data.owed.iter().any(|line| line.contains(entry));
        assert!(named("/JavaScript"), "{:?}", data.owed);
        let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["model/fdf-embedded-bytes"]);
    });
    outcome.assert_within_bounds();
}

/// A runner that runs nothing, so that a script is read for it.
#[derive(Debug)]
struct Idle;

impl pdf_model::view::ScriptRunner for Idle {
    fn run(&self, _event: &pdf_model::view::ScriptEvent<'_>) -> pdf_model::view::ScriptResult {
        pdf_model::view::ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// The same of a field's own script, which a commit asks for: read as one call of the library where
/// no scripts run, and as text for the runner where they do.
#[test]
fn a_fields_script_is_decoded_no_further_than_a_script_may_be_long() {
    let outcome = hostile_shapes::in_a_child(counted(), || {
        let document = pdf_syntax::Document::open(hostile_shapes::file(
            &[
                b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>".to_vec(),
                b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (a) /Rect [0 0 50 10] /P 3 0 R \
                  /AA << /V << /S /JavaScript /JS 5 0 R >> >> >>"
                    .to_vec(),
                a_stream_of_much_space(b"ran();"),
            ],
            1,
            "",
        ))
        .expect("the document opens");
        let runner = std::sync::Arc::new(Idle) as std::sync::Arc<dyn pdf_model::view::ScriptRunner>;
        for runner in [None, Some(runner)] {
            let mut view = pdf_model::view::ViewState::of(&document);
            view.run_scripts_with(runner);
            view.set_field(
                &document,
                "a",
                &pdf_model::view::Entered::Text("typed".to_owned()),
            );
            view.commit_field(&document, "a");
            let said = view.script_reports();
            assert!(
                said.iter()
                    .any(|line| line.contains("a script this tier does not run")),
                "{said:?}"
            );
        }
    });
    outcome.assert_within_bounds();
}
