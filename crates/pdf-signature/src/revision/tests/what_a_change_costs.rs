//! The comparison of two revisions reads each entry the file states once, whatever the file names
//! twice. Every count here is of entries read ([`steps`]), so none depends on the machine.

use std::fmt::Write as _;

use super::super::steps;
use super::*;

/// The entries the comparison of `bytes` with what its first signature signed reads, beside it.
fn counted(bytes: Vec<u8>) -> (u64, Comparison) {
    let document = Document::open(bytes).expect("a valid file");
    let found = signatures(&document);
    let first = found.first().expect("the certification signature");
    steps::taken();
    let comparison = Comparison::of(first, &document).expect("two comparable states");
    (steps::taken(), comparison)
}

/// A signed file whose catalog and page are the ones given, `extra` numbered from 6.
fn signed(catalog: &str, page: &str, extra: &[String]) -> Vec<u8> {
    let mut objects = vec![
        catalog,
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        page,
        SIGNATURE,
        "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
    ];
    objects.extend(extra.iter().map(String::as_str));
    signed_objects(&objects, "")
}

/// `bytes` after one update writing `objects`.
fn updated(mut bytes: Vec<u8>, objects: &[(u32, String)]) -> Vec<u8> {
    let objects: Vec<(u32, &str)> = objects
        .iter()
        .map(|(number, body)| (*number, body.as_str()))
        .collect();
    update(&mut bytes, &objects, &[], 1);
    bytes
}

/// References to `count` objects from `first` on.
fn references(first: u32, count: u32) -> String {
    let mut out = String::new();
    for number in (first..).take(usize::try_from(count).expect("a small count")) {
        let _ = write!(out, "{number} 0 R ");
    }
    out
}

/// Entries `/S0`, `/S1` and on, naming `count` objects from `first` on.
fn named(first: u32, count: u32) -> String {
    let mut out = String::new();
    for index in 0..count {
        let _ = write!(out, "/S{index} {} 0 R ", first.saturating_add(index));
    }
    out
}

/// Asserts that a file twice as large costs twice as much to compare, and not four times.
fn grows_with_the_file(what: &str, of_size: impl Fn(u32) -> Vec<u8>) {
    let (once, _) = counted(of_size(100));
    let (twice, _) = counted(of_size(200));
    assert!(
        once >= 100 && twice.saturating_mul(2) <= once.saturating_mul(5),
        "{what}: {once} entries read for 100, {twice} for 200"
    );
}

/// **An added signature field's `/Kids` name each kid as often as they like, and each is entered
/// once.** Nine objects whose arrays name the next one thirty times are thirty to the eighth power
/// of paths and nine objects.
#[test]
fn kids_named_thirty_times_over_are_each_entered_once() {
    let mut objects = Vec::new();
    for number in 10..18_u32 {
        let field = if number == 10 { "/FT /Sig /T (a)" } else { "" };
        let kids = format!("{} 0 R ", number + 1).repeat(30);
        objects.push((number, format!("<< {field} /Kids [{kids}] >>")));
    }
    objects.push((18, "<< >>".to_owned()));
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let (read, comparison) = counted(updated(signed(CATALOG, page, &[]), &objects));
    assert!(read <= 1_000, "{read} entries read for 240 kids stated");
    assert!(matches!(
        comparison.against(Modification::FormFillingAndAnnotation),
        Judgement::NotPermitted { .. }
    ));
}

/// Signature fields an update added that all name one `/Kids` array of as many kids.
#[test]
fn a_kids_array_many_added_fields_share_is_read_once() {
    grows_with_the_file("added fields sharing their kids", |count| {
        let mut objects = vec![(6, format!("[{}]", references(7, count)))];
        objects.extend((7..7 + count).map(|number| (number, "<< /T (kid) >>".to_owned())));
        objects.extend((7 + count..7 + 2 * count).map(|number| {
            let field = "<< /FT /Sig /T (a) /Kids 6 0 R >>";
            (number, field.to_owned())
        }));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        updated(signed(CATALOG, page, &[]), &objects)
    });
}

/// The fields of a form that all draw with one appearance, whose every font an update redefined.
#[test]
fn what_fields_share_is_followed_once_for_all_of_them() {
    grows_with_the_file("fonts of a shared appearance", |count| {
        let catalog = format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R {}] >> >>",
            references(10, count)
        );
        let mut extra = vec!["null".to_owned(); 3];
        extra.push(format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 \
             /Resources << /Font << {} >> >> >>\nstream\n\nendstream",
            named(10 + count, count)
        ));
        for index in 0..count {
            extra.push(format!("<< /FT /Tx /T (f{index}) /AP << /N 9 0 R >> >>"));
        }
        for _ in 0..count {
            extra.push("<< /Type /Font /BaseFont /Helvetica >>".to_owned());
        }
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let fonts: Vec<(u32, String)> = (10 + count..10 + 2 * count)
            .map(|number| (number, "<< /Type /Font /BaseFont /Symbol >>".to_owned()))
            .collect();
        updated(signed(&catalog, page, &extra), &fonts)
    });
}

/// A page whose `/Annots` an update extended with as many annotations as it had.
#[test]
fn an_array_extended_is_compared_member_by_member() {
    grows_with_the_file("annotations added to a page", |count| {
        let page = |held: u32| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{}] >>",
                references(6, held)
            )
        };
        let note = "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>".to_owned();
        let extra = vec![note.clone(); usize::try_from(count).expect("a small count")];
        let mut objects = vec![(3, page(2 * count))];
        objects.extend((6 + count..6 + 2 * count).map(|number| (number, note.clone())));
        updated(signed(CATALOG, &page(count), &extra), &objects)
    });
}

/// A page tree node an update extended with as many instantiated pages as it had.
#[test]
fn a_page_tree_node_extended_is_compared_kid_by_kid() {
    grows_with_the_file("pages added to a node", |count| {
        let node = |held: u32| {
            format!(
                "<< /Type /Pages /Count {held} /Kids [{}] >>",
                references(8, held)
            )
        };
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>";
        let mut extra = vec![TEMPLATE, TEMPLATE_CONTENT];
        extra.resize(2 + usize::try_from(count).expect("a small count"), page);
        let bytes = signed_file_over(CATALOG_WITH_A_TEMPLATE, &node(count), SIGNATURE, &extra);
        let mut objects = vec![(2, node(2 * count))];
        objects.extend((8 + count..8 + 2 * count).map(|number| (number, page.to_owned())));
        updated(bytes, &objects)
    });
}

/// The annotations of a page that all name one appearance dictionary of as many states: as the
/// signer left them, and with every one of them modified.
#[test]
fn an_appearance_dictionary_many_annotations_share_is_read_once() {
    for modified in [false, true] {
        grows_with_the_file("annotations sharing an appearance dictionary", |count| {
            let note = |flags: u32| {
                format!(
                    "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] /F {flags} /AP << /N 7 0 R >> >>"
                )
            };
            let size = usize::try_from(count).expect("a small count");
            let mut extra = vec!["null".to_owned(), format!("<< {} >>", named(8, count))];
            extra.extend(vec![APPEARANCE.to_owned(); size]);
            extra.extend(vec![note(0); size]);
            let page = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{}] >>",
                references(8 + count, count)
            );
            let objects: Vec<(u32, String)> = if modified {
                (8 + count..8 + 2 * count)
                    .map(|number| (number, note(4)))
                    .collect()
            } else {
                vec![(6, "(nothing)".to_owned())]
            };
            updated(signed(CATALOG, &page, &extra), &objects)
        });
    }
}

/// Timestamp fields an update added, all showing one appearance dictionary of as many states.
#[test]
fn an_appearance_dictionary_many_timestamps_share_is_read_once() {
    grows_with_the_file("timestamp fields sharing an appearance", |count| {
        let mut objects = vec![
            (
                6,
                "<< /Type /DocTimeStamp /ByteRange [0 1 2 3] /Contents <0badcafe> >>".to_owned(),
            ),
            (7, format!("<< {} >>", named(8, count))),
        ];
        objects.extend((8..8 + count).map(|number| (number, APPEARANCE.to_owned())));
        objects.extend((8 + count..8 + 2 * count).map(|number| {
            let field = "<< /FT /Sig /T (t) /V 6 0 R /AP << /N 7 0 R >> >>";
            (number, field.to_owned())
        }));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        updated(signed(CATALOG, page, &[]), &objects)
    });
}

/// **Arrays many changed pages share are read as far as the comparison's allowance, and what is
/// left unread is refused.** Each of the pages drops an annotation from the one array they all
/// named, and what every page lost is a question of its own.
#[test]
fn an_array_many_changed_pages_share_is_read_as_far_as_the_allowance() {
    let count = 60_u32;
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots 6 0 R >>";
    let note = "<< /Type /Annot /Subtype /Square /Rect [0 0 5 5] >>".to_owned();
    let size = usize::try_from(count).expect("a small count");
    let file = || {
        let mut extra = vec![format!("[{}]", references(7, count))];
        extra.extend(vec![note.clone(); size]);
        extra.extend(vec![page.to_owned(); size]);
        let kids = format!(
            "<< /Type /Pages /Count {} /Kids [3 0 R {}] >>",
            count + 1,
            references(7 + count, count)
        );
        let mut objects = vec![
            CATALOG,
            kids.as_str(),
            page,
            SIGNATURE,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        ];
        objects.extend(extra.iter().map(String::as_str));
        let bytes = signed_objects(&objects, "");
        let changed = page.replace("6 0 R", &format!("[{}]", references(8, count - 1)));
        let objects: Vec<(u32, String)> = (7 + count..7 + 2 * count)
            .map(|number| (number, changed.clone()))
            .collect();
        updated(bytes, &objects)
    };
    let (whole, comparison) = counted(file());
    assert!(matches!(
        comparison.against(Modification::FormFillingAndAnnotation),
        Judgement::WithinWhatIsPermitted { .. }
    ));
    let given = |units: u64| super::super::allowance::GIVEN.with(|given| given.replace(units));
    let before = given(64 * 1_000);
    let (part, comparison) = counted(file());
    given(before);
    assert!(matches!(
        comparison.against(Modification::FormFillingAndAnnotation),
        Judgement::NotPermitted { .. }
    ));
    assert!(part + 4_000 < whole, "{part} entries read of {whole}");
}

/// Many fields of the form that name one `/Kids` array of as many kids.
#[test]
fn a_kids_array_many_fields_of_the_form_share_is_read_once() {
    grows_with_the_file("fields of the form sharing their kids", |count| {
        let catalog = format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
             /AcroForm << /Fields [5 0 R {}] >> >>",
            references(7 + count, count)
        );
        let mut extra = vec![format!("[{}]", references(7, count))];
        extra.extend((0..count).map(|_| "<< /T (kid) >>".to_owned()));
        extra.extend((0..count).map(|_| "<< /FT /Tx /T (a) /Kids 6 0 R >>".to_owned()));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        updated(
            signed(&catalog, page, &extra),
            &[(7, "<< /T (kid) /V (v) >>".to_owned())],
        )
    });
}

/// **A field's name holds its parent's, so what all of them hold is bounded** (§12.7.4.2). Two
/// thousand kids below one name of ten thousand bytes would be twenty million.
#[test]
fn names_that_repeat_a_long_one_are_a_cut() {
    let of = |length: usize| {
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R 6 0 R] >> >>";
        let kids = "<< /T (k) >> ".repeat(2_000);
        let extra = vec![format!(
            "<< /FT /Tx /T ({}) /Kids [{kids}] >>",
            "n".repeat(length)
        )];
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let file = updated(
            signed(catalog, page, &extra),
            &[(7, "(nothing)".to_owned())],
        );
        counted(file).1.form_was_cut()
    };
    assert!(!of(100));
    assert!(of(10_000));
}
