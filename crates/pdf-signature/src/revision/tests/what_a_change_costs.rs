//! The comparison of two revisions reads each entry the file states once, whatever the file names
//! twice. Every count here is of entries read ([`steps`]), so none depends on the machine.

use std::fmt::Write as _;

use super::super::steps;
use super::what_reads_otherwise::{packed, signed_with_a_stream, under_a_table_stream};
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

/// The catalog after an update that added `count` fields from `first` on to the form.
fn with_fields(first: u32, count: u32) -> (u32, String) {
    let fields = format!("[5 0 R {}]", references(first, count));
    (1, CATALOG.replace("[5 0 R]", &fields))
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
    let mut objects = vec![with_fields(10, 1)];
    for number in 10..18_u32 {
        let field = if number == 10 { "/FT /Sig /T (a)" } else { "" };
        let kids = format!("{} 0 R ", number + 1).repeat(30);
        objects.push((number, format!("<< {field} /Kids [{kids}] >>")));
    }
    objects.push((18, "<< >>".to_owned()));
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
    let (read, comparison) = counted(updated(signed(CATALOG, page, &[]), &objects));
    assert!(read <= 6 * 240, "{read} entries read for 240 kids stated");
    assert!(matches!(
        comparison.against(Modification::FormFillingAndAnnotation),
        Judgement::NotPermitted { .. }
    ));
}

/// Signature fields an update added that all name one `/Kids` array of as many kids.
#[test]
fn a_kids_array_many_added_fields_share_is_read_once() {
    grows_with_the_file("added fields sharing their kids", |count| {
        let mut objects = vec![
            with_fields(7 + count, count),
            (6, format!("[{}]", references(7, count))),
        ];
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

/// The fields below one that states their value, an array whose every member an update wrote again.
#[test]
fn a_value_many_fields_inherit_is_followed_once_for_all_of_them() {
    grows_with_the_file("fields that take one value from above", |count| {
        let catalog = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
        let kids = references(7, count);
        let values = references(7 + count, count);
        let mut extra = vec![format!("<< /FT /Ch /T (a) /V [{values}] /Kids [{kids}] >>")];
        extra.extend((0..count).map(|index| format!("<< /T (f{index}) /Parent 6 0 R >>")));
        extra.extend((0..count).map(|_| "(one)".to_owned()));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let members: Vec<(u32, String)> = (7 + count..7 + 2 * count)
            .map(|number| (number, "(another)".to_owned()))
            .collect();
        let bytes = updated(signed(&catalog, page, &extra), &members);
        let last = format!("a.f{}", count - 1);
        let (_, comparison) = counted(bytes.clone());
        steps::taken();
        let judged = comparison.against_transform(&transform(FieldSelection::Include(vec![last])));
        let read = steps::taken();
        let objects = u64::from(count);
        assert_eq!(judged, Ok(FieldJudgement::CoveredFieldChanged { objects }));
        assert!(read <= u64::from(count) * 20, "{read} for {count}");
        bytes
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
            with_fields(8 + count, count),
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

/// The same of signature fields the signed file left empty, whose appearance is held against what
/// it was: the answer for the dictionary they share is found once.
#[test]
fn an_appearance_dictionary_many_filled_signature_fields_share_is_read_once() {
    grows_with_the_file("empty fields given one timestamp", |count| {
        let mut extra = vec![format!("<< {} >>", named(7, count))];
        extra.extend((0..count).map(|_| APPEARANCE.to_owned()));
        let field = |value: &str| {
            format!("<< /FT /Sig /T (t) /Rect [0 0 9 9] {value} /AP << /N 6 0 R >> >>")
        };
        extra.extend((0..count).map(|_| field("")));
        let stamp = 7 + 2 * count;
        let mut objects = vec![(
            stamp,
            "<< /Type /DocTimeStamp /ByteRange [0 1 2 3] /Contents <0badcafe> >>".to_owned(),
        )];
        objects
            .extend((7 + count..stamp).map(|number| (number, field(&format!("/V {stamp} 0 R")))));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        updated(signed(CATALOG, page, &extra), &objects)
    });
}

/// **An array of certificates that every signature of a store names is read once** (Table 262's
/// `/Cert`), as is one entry that many of them share.
#[test]
fn an_array_many_entries_of_a_store_share_is_read_once() {
    for shared in ["<< /Cert 8 0 R >>", "7 0 R"] {
        grows_with_the_file("a store whose entries share an array", |count| {
            let mut entries = String::new();
            for index in 0..count {
                let _ = write!(entries, "/K{index} {shared} ");
            }
            let catalog = CATALOG.replace("/AcroForm", "/DSS 6 0 R /AcroForm");
            let certificate = "<< /Length 0 >>\nstream\n\nendstream";
            let mut objects = vec![
                (1, catalog),
                (6, format!("<< /VRI << {entries} >> >>")),
                (8, format!("[{}]", references(9, count))),
            ];
            objects.extend((9..9 + count).map(|number| (number, certificate.to_owned())));
            if shared == "7 0 R" {
                objects.push((7, "<< /Cert 8 0 R >>".to_owned()));
            }
            let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
            let bytes = updated(signed(CATALOG, page, &[]), &objects);
            let judgement = counted(bytes.clone()).1.against(Modification::None);
            assert!(matches!(judgement, Judgement::WithinWhatIsPermitted { .. }));
            bytes
        });
    }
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

/// **Resources that every added page and every template names are compared as far as the
/// allowance.** Each page is held against each template, and the last template is the one all the
/// pages are, so without a bound the file's three counts are multiplied.
#[test]
fn resources_added_pages_and_templates_share_are_compared_as_far_as_the_allowance() {
    let count = 30_u32;
    let size = usize::try_from(count).expect("a small count");
    // 6 is the content, 7 the resources, 8 the name tree and the templates follow it.
    let of = |more: &str| format!("/MediaBox [0 0 10 10] /Contents 6 0 R /Resources 7 0 R {more}");
    let file = || {
        let mut names = String::new();
        let mut extra = vec![
            "<< /Length 4 >>\nstream\n0 g \nendstream".to_owned(),
            format!("<< /Font << {} >> >>", named(5_000, 200)),
        ];
        let mut templates = Vec::new();
        for index in 0..count {
            let _ = write!(names, "(t{index:03}) {} 0 R ", 9 + index);
            // What only the last lacks sorts it apart after everything shared was compared.
            let more = if index + 1 == count { "" } else { "/Zz 1" };
            templates.push(format!("<< /Type /Template {} >>", of(more)));
        }
        extra.push(format!("<< /Names [{names}] >>"));
        extra.extend(templates);
        let catalog = CATALOG.replacen(
            "/Pages 2 0 R",
            "/Pages 2 0 R /Names << /Templates 8 0 R >>",
            1,
        );
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let kids = format!(
            "<< /Type /Pages /Count {} /Kids [3 0 R {}] >>",
            count + 1,
            references(100, count)
        );
        let mut objects = vec![(2, kids)];
        objects.extend((100..).take(size).map(|number| {
            (
                number,
                format!("<< /Type /Page /Parent 2 0 R {} >>", of("")),
            )
        }));
        updated(signed(&catalog, page, &extra), &objects)
    };
    let (_, comparison) = counted(file());
    assert!(matches!(
        comparison.against(Modification::FormFilling),
        Judgement::WithinWhatIsPermitted { .. }
    ));
    // One page beside thirty templates of two hundred resources is some six thousand entries.
    let given = |units: u64| super::super::allowance::GIVEN.with(|given| given.replace(units));
    let before = given(64 * 20_000);
    let (_, comparison) = counted(file());
    given(before);
    assert!(matches!(
        comparison.against(Modification::FormFilling),
        Judgement::NotPermitted { .. }
    ));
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

/// **Streams that lie inside one another each hold the rest of the file**, and past the file's own
/// size what they hold is not read out (ADR 9959). Each states its `/Length` as an object of its
/// own, so none is known unchanged by its place.
#[test]
fn streams_that_lie_inside_one_another_are_not_read_out_each() {
    let nested = |count: usize| {
        let mut out = String::from("%PDF-1.7\n");
        let mut table = String::from("0 1\n0000000000 65535 f \n");
        let mut write_one = |out: &mut String, number: usize, body: &str| {
            let _ = write!(table, "{number} 1\n{:010} 00000 n \n", out.len());
            let _ = write!(out, "{number:05} 0 obj\n{body}");
        };
        for (number, body) in [
            (1, CATALOG),
            (2, "<< /Type /Pages /Count 1 /Kids [3 0 R] >>"),
            (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>"),
            (4, SIGNATURE),
            (
                5,
                "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
            ),
        ] {
            write_one(&mut out, number, &format!("{body}\nendobj\n"));
        }
        let header = |at: usize| format!("<< /Length {:05} 0 R >>\nstream\n", 20_000 + at);
        let width = "00000 0 obj\n".len() + header(0).len();
        for at in 0..count {
            write_one(&mut out, 100 + at, &header(at));
        }
        out.push_str("data\nendstream\nendobj\n");
        for at in 0..count {
            let length = (count - 1 - at) * width + "data".len();
            write_one(&mut out, 20_000 + at, &format!("{length}\nendobj\n"));
        }
        let at = out.len();
        let _ = write!(
            out,
            "xref\n{table}trailer\n<< /Size 40000 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        let mut bytes = out.into_bytes();
        fill_in_the_range(&mut bytes);
        update(&mut bytes, &[(90, "null")], &[], 1);
        let document = Document::open(bytes).expect("a valid file");
        let signature = signatures(&document).remove(0);
        steps::taken();
        steps::opened();
        let answer = Comparison::of(&signature, &document).map(|_| ());
        assert!(steps::opened() < 5, "the file's own size ends it");
        (steps::taken(), answer)
    };
    let (_, alone) = nested(1);
    assert!(alone.is_ok(), "one stream lies in no other: {alone:?}");
    let ((once, _), (twice, answer)) = (nested(400), nested(800));
    assert!(matches!(answer, Err(NotComparable::NotReadOneWay)));
    assert!(
        twice <= once.saturating_mul(3),
        "{once} for 400, {twice} for 800"
    );
}

/// **What a reader holds of a file is its object streams too**: their members are no streams, and
/// what they were decoded to is kept with them (§7.5.7). A stream that comes to more than one pair
/// of readers may hold is held by one pair and not by the next.
#[test]
fn an_object_stream_expanded_counts_as_held() {
    for (padding, pairs) in [(10, 1), (80_000, 3)] {
        let data = format!("30 0 31 4 (a) (b) {}", " ".repeat(padding));
        let stream = format!(
            "<< /Type /ObjStm /N 2 /First 70 0 R /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        );
        let mut bytes = signed_with_a_stream(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            &[
                (70, "10"),
                (71, "<< /Length 70 0 R >>\nstream\n0123456789\nendstream"),
            ],
            &[30, 31],
            &stream,
        );
        under_a_table_stream(&mut bytes, &[(90, "null")], &[], "");
        steps::opened();
        let (_, comparison) = counted(bytes);
        assert_eq!(comparison.changes().redefined.count, 0);
        assert_eq!(steps::opened(), pairs, "{padding} bytes of padding");
    }
}

/// **An element's declarations are looked up and not walked** (review 3356 C04). One element may
/// declare as many prefixes as a packet has room for, and each is asked against those before it; a
/// prefix declared twice is still found.
#[test]
fn the_declarations_of_one_element_are_each_looked_up_once() {
    let declaring = |count: u32, more: &str| {
        let mut out =
            String::from("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"");
        for prefix in 0..count {
            let _ = write!(out, " xmlns:p{prefix}=\"a:\"");
        }
        let _ = write!(out, "{more}/>");
        out.into_bytes()
    };
    let read = |octets: &[u8]| {
        steps::taken();
        let packet = super::super::packet::Packet::read(octets);
        (steps::taken(), packet.is_some())
    };
    let ((once, _), (twice, is_read)) =
        (read(&declaring(20_000, "")), read(&declaring(40_000, "")));
    assert!(is_read);
    assert!(
        once >= 20_000 && twice <= 100_000,
        "{once} for 20 000, {twice} for 40 000"
    );
    let (_, is_read) = read(&declaring(20_000, " xmlns:p7=\"b:\""));
    assert!(!is_read, "one declared twice is not followed");
}

/// **The states a declaration is looked for in are bounded by what opening them reads** (review 3362
/// C12). Each state's cross-reference chain is as long as the updates before it, and every signature
/// of the file is compared by itself. A declaration made with its store long ago is found through
/// sixty updates of the catalog, and in a file of hundreds the search ends at the bound and the
/// declaration is a change.
#[test]
fn the_states_a_declaration_is_looked_for_in_are_bounded_by_their_sections() {
    let after = |updates: usize| {
        let declared = "/DSS 30 0 R /Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel 5 >> >> \
                        /AcroForm";
        let catalog = CATALOG.replace("/AcroForm", declared);
        let first = signed(
            CATALOG,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            &[],
        );
        let store = [
            (1, catalog.clone()),
            (30, "<< /Type /DSS /Certs [31 0 R] >>".to_owned()),
            (31, "<< /Length 4 >>\nstream\nDER.\nendstream".to_owned()),
        ];
        let mut bytes = updated(first, &store);
        for _ in 0..updates {
            bytes = updated(bytes, &[(1, catalog.clone())]);
        }
        steps::opened();
        let (_, comparison) = counted(bytes);
        (steps::opened(), comparison)
    };
    let (opened, found) = after(60);
    assert_eq!((opened, found.declares_an_extension()), (60, true));
    let (opened, sought) = after(400);
    assert!(opened < 12, "{opened} states of some four hundred sections");
    assert!(!sought.declares_an_extension());
    // It stopped looking and found nothing against the declaration, so no level says that the
    // signature is invalidated.
    for level in [
        Modification::FormFilling,
        Modification::FormFillingAndAnnotation,
    ] {
        let judgement = sought.against(level);
        assert!(
            matches!(judgement, Judgement::NotClassified { .. }),
            "{level:?}: {judgement:?}"
        );
    }
    let kinds = sought.kinds();
    assert!(
        kinds
            .iter()
            .any(|(kind, _)| *kind == super::super::Kind::DeclarationNotFollowed),
        "{kinds:?}"
    );
}

/// A list whose every item an update chose, its value in the opposite order.
#[test]
fn the_items_of_a_list_are_looked_for_once_each() {
    grows_with_the_file("items chosen in a list", |count| {
        let texts = |order: &mut dyn Iterator<Item = u32>| {
            order.fold(String::new(), |mut out, index| {
                let _ = write!(out, "(item {index}) ");
                out
            })
        };
        let list = format!(
            "/FT /Ch /Ff 2097152 /T (a) /Rect [0 0 5 5] /Opt [{}]",
            texts(&mut (0..count))
        );
        let indices = (0..count).fold(String::new(), |mut out, index| {
            let _ = write!(out, "{index} ");
            out
        });
        let now = format!(
            "<< {list} /V [{}] /I [{indices}] >>",
            texts(&mut (0..count).rev())
        );
        let catalog = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let bytes = updated(
            signed(&catalog, page, &[format!("<< {list} >>")]),
            &[(6, now)],
        );
        let judgement = counted(bytes.clone()).1.against(Modification::FormFilling);
        assert!(
            matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
            "{judgement:?}"
        );
        bytes
    });
}

/// Fields that all name one value, one list of the items chosen and one of the options; and rich text
/// fields that all name one value and one rich text of as many paragraphs.
#[test]
fn a_value_many_fields_share_is_read_once() {
    for rich in [false, true] {
        grows_with_the_file("fields sharing what they hold", |count| {
            let field = if rich {
                "/FT /Tx /Ff 33554432 /T (a) /Rect [0 0 5 5]"
            } else {
                "/FT /Ch /Ff 2097152 /T (a) /Rect [0 0 5 5] /Opt 6 0 R"
            };
            let items = |each: &dyn Fn(u32) -> String| (0..count).map(each).collect::<String>();
            let options = format!("[{}]", items(&|index| format!("(item {index}) ")));
            let catalog = CATALOG.replace("[5 0 R]", &format!("[5 0 R {}]", references(7, count)));
            let mut extra = vec![options.clone()];
            extra.extend((0..count).map(|_| format!("<< {field} >>")));
            let (value, said) = if rich {
                let words = items(&|index| format!("<p>{index}</p>"));
                (
                    format!("({})", items(&|index| index.to_string())),
                    format!("(<body>{words}</body>)"),
                )
            } else {
                (
                    options,
                    format!("[{}]", items(&|index| format!("{index} "))),
                )
            };
            let (value_at, said_at) = (7 + count, 8 + count);
            let mut objects = vec![(value_at, value), (said_at, said)];
            let key = if rich { "RV" } else { "I" };
            objects.extend((7..7 + count).map(|number| {
                let filled = format!("<< {field} /V {value_at} 0 R /{key} {said_at} 0 R >>");
                (number, filled)
            }));
            let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
            let bytes = updated(signed(&catalog, page, &extra), &objects);
            let judgement = counted(bytes.clone()).1.against(Modification::FormFilling);
            assert!(
                matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
                "{judgement:?}"
            );
            bytes
        });
    }
}

/// Check boxes an update filled in, all naming one `/Kids` array of as many widgets.
#[test]
fn a_kids_array_many_filled_buttons_share_is_read_once() {
    grows_with_the_file("check boxes sharing their kids", |count| {
        let field = "/FT /Btn /T (a) /Kids 6 0 R";
        let catalog = CATALOG.replace(
            "[5 0 R]",
            &format!("[5 0 R {}]", references(7 + count, count)),
        );
        let mut extra = vec![format!("[{}]", references(7, count))];
        extra.extend((0..count).map(|index| {
            let parent = 7 + count + index;
            format!("<< /Subtype /Widget /Rect [0 0 5 5] /AS /Off /Parent {parent} 0 R >>")
        }));
        extra.extend((0..count).map(|_| format!("<< {field} >>")));
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let objects: Vec<(u32, String)> = (7 + count..7 + 2 * count)
            .map(|number| (number, format!("<< {field} /V /Off >>")))
            .collect();
        updated(signed(&catalog, page, &extra), &objects)
    });
}

/// Fields that all have one item of one shared list, whose names are as long as there are fields; and
/// check boxes that all name one value as long.
#[test]
fn a_long_name_many_fields_share_is_read_once() {
    for button in [false, true] {
        grows_with_the_file("fields sharing a long name", |count| {
            let long = "n".repeat(usize::try_from(count).expect("a small count") * 4096);
            let (shared, field, filled) = if button {
                (
                    format!("({long})"),
                    "/FT /Btn /AS /Off /AP << /N << /Yes 6 0 R /Off 6 0 R >> >>",
                    "/V 6 0 R",
                )
            } else {
                (
                    format!("[[(x) ({long})]]"),
                    "/FT /Ch /Opt 6 0 R",
                    "/V (x) /I [0]",
                )
            };
            let widget = format!("{field} /T (a) /Rect [0 0 5 5]");
            let catalog = CATALOG.replace("[5 0 R]", &format!("[5 0 R {}]", references(7, count)));
            let mut extra = vec![shared];
            extra.extend((0..count).map(|_| format!("<< {widget} >>")));
            let objects: Vec<(u32, String)> = (7..7 + count)
                .map(|number| (number, format!("<< {widget} {filled} >>")))
                .collect();
            let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
            let bytes = updated(signed(&catalog, page, &extra), &objects);
            let judgement = counted(bytes.clone()).1.against(Modification::FormFilling);
            assert!(
                matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
                "{judgement:?}"
            );
            bytes
        });
    }
}

/// `bytes` with the newest entry of each object of `numbers`, whose text there begins with `begins`, one
/// byte off.
fn led_one_byte_off(bytes: Vec<u8>, numbers: std::ops::Range<u32>, begins: &str) -> Vec<u8> {
    let mut text = String::from_utf8(bytes).expect("ascii");
    for number in numbers {
        let header = format!("\n{number} 0 obj\n{begins}");
        let before = text.rfind(&header).expect("the object");
        let at = before.saturating_add(1);
        let off = format!("{:010} 00000 n", at.saturating_add(1));
        text = text.replace(&format!("{at:010} 00000 n"), &off);
    }
    text.into_bytes()
}

/// **What looks like a header is looked for once for all the objects found away from their entries**
/// (review 3454 C06). An update that begins with places where a comment may part an `obj` from its
/// numbers, each of which may be any object's, and writes as many objects again with every entry off;
/// and one that writes an object stream so, behind as many writings of its number as it has members.
#[test]
fn places_that_may_be_any_objects_are_not_walked_for_each_object() {
    let page = |count: u32| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Kept [{}] >>",
            references(10, count)
        )
    };
    grows_with_the_file("objects off their entries after comments", |count| {
        let mut extra = vec!["null".to_owned(); 4];
        extra.extend((0..count).map(|_| "(a)".to_owned()));
        let mut bytes = signed(CATALOG, &page(count), &extra);
        for _ in 0..count * 10 {
            bytes.extend_from_slice(b"%\nobj");
        }
        bytes.push(b'\n');
        let again: Vec<(u32, String)> = (10..10 + count)
            .map(|number| (number, "(a)".to_owned()))
            .collect();
        let bytes = led_one_byte_off(updated(bytes, &again), 10..10 + count, "(a)");
        let comparison = counted(bytes.clone()).1;
        assert!(matches!(
            comparison.against(Modification::None),
            Judgement::WithinWhatIsPermitted { .. }
        ));
        bytes
    });
    // Thirty members, and two thousand writings of their stream's number.
    let numbers: Vec<u32> = (10..40).collect();
    let members: Vec<(u32, &str)> = numbers.iter().map(|&number| (number, "(a)")).collect();
    let stream = packed(&members, "");
    let mut bytes = signed_with_a_stream(&page(30), &[], &numbers, &stream);
    bytes.extend_from_slice("50 0 obj 1 endobj\n".repeat(2_000).as_bytes());
    let entries: Vec<(u32, u8, usize, u32)> = (0..)
        .zip(&numbers)
        .map(|(index, &number)| (number, 2, 50, index))
        .collect();
    under_a_table_stream(&mut bytes, &[(50, &stream)], &entries, "");
    let text = String::from_utf8(bytes).expect("ascii");
    let at = text.rfind("50 0 obj\n<<").expect("the stream");
    let text = text.replace(
        &format!("01{at:08x}"),
        &format!("01{:08x}", at.saturating_add(1)),
    );
    let (read, comparison) = counted(text.into_bytes());
    assert!(matches!(
        comparison.against(Modification::None),
        Judgement::WithinWhatIsPermitted { .. }
    ));
    assert!(read <= 3 * 2_000, "{read} entries read for 2,000 headers");
}
