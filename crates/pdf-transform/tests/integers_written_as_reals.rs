//! A verb reads an integer the producer wrote as a real where the reader does.
//!
//! ISO 32000-2 §7.3.3 tells a writer that "[a] real number shall not be present when an integer is
//! expected", and a reader of this program takes one of integral value as the integer it spells
//! (ADR 9716). So a page shows and speaks what `/PatternType 1.0`, `/MCID 0.0` and `/K [0.0]`
//! name, and a verb that read them as nothing would leave in the file what the page still shows,
//! or carry a key into a tree where it names another document's element (ADR 9927). Every
//! fixture here is written twice, with integers and with reals, and the two are one document.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

mod support;

use pdf_syntax::tree::{TreeKey, lookup_unresolved, number_pairs};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::redact::{OnRefusal, RedactPlan};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::{Edit, UpdatePlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};

/// What the region holds and the output may not.
const SECRET: &str = "SECRETX";

/// How a fixture writes each of its integers.
#[derive(Clone, Copy, Debug)]
enum Written {
    /// `1`, as §7.3.3 asks.
    Integer,
    /// `1.0`.
    Real,
}

impl Written {
    const BOTH: [Self; 2] = [Self::Integer, Self::Real];

    /// `value` as this fixture writes it.
    fn number(self, value: u8) -> String {
        match self {
            Self::Integer => value.to_string(),
            Self::Real => format!("{value}.0"),
        }
    }
}

/// A stream object with its `/Length` stated.
fn stream(entries: &str, data: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// The one output `plan` writes, or what it said of writing none.
fn run(plan: &Plan, sources: &[&[u8]]) -> Result<Vec<u8>, String> {
    let sinks = MemorySinks::new();
    let sources: Vec<Source> = sources
        .iter()
        .map(|bytes| Source::new(bytes.to_vec()))
        .collect();
    let report = apply(
        plan,
        &sources,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .map_err(|refusal| refusal.to_string())?;
    let mut outputs = sinks.into_outputs();
    if outputs.is_empty() {
        return Err(format!("{report:?}"));
    }
    Ok(outputs.remove(0).1)
}

/// `bytes` with their redactions applied.
fn redact(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let plan = Plan::Redact(RedactPlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        image_samples: None,
        on_refusal: OnRefusal::WriteNothing,
    });
    run(&plan, &[bytes])
}

/// The objects of `bytes` a string or a decoded stream of which holds `text`.
fn holding(bytes: &[u8], text: &str) -> Vec<u32> {
    fn states(object: &Object, text: &[u8]) -> bool {
        let held = |bytes: &[u8]| bytes.windows(text.len()).any(|window| window == text);
        match object {
            Object::String(string) => held(string),
            Object::Array(items) => items.iter().any(|item| states(item, text)),
            Object::Dictionary(dict) => dict.iter().any(|(_, value)| states(value, text)),
            Object::Stream(stream) => stream.dict.iter().any(|(_, value)| states(value, text)),
            _ => false,
        }
    }
    let read = Document::open(bytes.to_vec()).expect("the output opens");
    (1..200)
        .filter(|&number| {
            let object = read.get(ObjectId {
                number,
                generation: 0,
            });
            let decoded = object
                .as_stream()
                .and_then(|stream| read.decoded_stream_data(stream));
            states(&object, text.as_bytes())
                || decoded.is_some_and(|data| {
                    data.windows(text.len())
                        .any(|window| window == text.as_bytes())
                })
        })
        .collect()
}

/// A tagged page of one line, which the region covers, and one of whose element's entries
/// describes it.
fn tagged_line(written: Written, named: bool) -> Vec<u8> {
    let zero = written.number(0);
    let list = format!("<< /MCID {zero} >>");
    let (operand, properties) = if named {
        (
            "/Line".to_owned(),
            format!("/Properties << /Line {list} >>"),
        )
    } else {
        (list, String::new())
    };
    support::file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [8 0 R] \
             /StructParents {zero} /Resources << /Font << /F1 5 0 R >> {properties} >> >>"
        ),
        stream(
            "",
            &format!("/P {operand} BDC BT /F1 12 Tf 20 100 Td (a line) Tj ET EMC"),
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Type /StructTreeRoot /K [7 0 R] /ParentTree << /Nums [{zero} [7 0 R]] >> >>"),
        format!(
            "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [{zero}] /ID (kept) \
             /Alt ({SECRET}) >>"
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 90 190 120] >>".to_owned(),
    ])
}

/// §12.5.6.23: applying a redaction "shall remove all traces of the specified content", and what an
/// element says of a sequence that went is one of them. The sequence and the element name each
/// other by one identifier, so it is read the same way at both ends and in both of §14.6.2's forms.
#[test]
fn an_element_named_by_a_real_loses_what_it_said_of_the_line() {
    for written in Written::BOTH {
        for named in [false, true] {
            let source = tagged_line(written, named);
            assert_eq!(holding(&source, SECRET), [7], "the fixture states it once");
            let out = redact(&source).expect("the redaction applies");
            assert_eq!(
                holding(&out, SECRET),
                [0; 0],
                "{written:?}, property list named: {named}"
            );
        }
    }
}

/// A page whose rectangle, which the region covers, is painted in a tiling pattern of
/// `/PatternType` `kind`, whose cell shows the secret.
fn painted_in(kind: &str) -> Vec<u8> {
    support::file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Annots [7 0 R] \
         /Resources << /Pattern << /P1 6 0 R >> >> >>"
            .to_owned(),
        stream("", "/Pattern cs /P1 scn 20 90 100 30 re f"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        stream(
            &format!(
                "/Type /Pattern /PatternType {kind} /PaintType 1 /TilingType 1 \
                 /BBox [0 0 100 30] /XStep 100 /YStep 30 /Matrix [1 0 0 1 20 90] \
                 /Resources << /Font << /F1 5 0 R >> >>"
            ),
            &format!("BT /F1 12 Tf 5 10 Td ({SECRET}) Tj ET"),
        ),
        "<< /Type /Annot /Subtype /Redact /Rect [10 80 190 130] >>".to_owned(),
    ])
}

/// The page shows the cell of a pattern whose type is written `1.0`, so the removal looks into it
/// and refuses the text it does not edit there, as it does where the type is written `1`; and a
/// type neither Table 74 nor Table 75 states is one it cannot look into, which it says.
#[test]
fn a_pattern_whose_type_is_a_real_is_looked_into_and_an_unknown_one_refused() {
    for written in Written::BOTH {
        let source = painted_in(&written.number(1));
        assert_eq!(holding(&source, SECRET), [6], "the fixture states it once");
        let said = redact(&source).expect_err("the cell's text is under the region");
        assert!(said.contains("its cell shows text"), "{written:?}: {said}");
    }
    let said = redact(&painted_in("7")).expect_err("nothing is written");
    assert!(said.contains("/PatternType 7"), "{said}");
}

/// A tagged page with a marked sequence, a link and a form that holds a sequence of its own, each
/// naming its entry of the parent tree by a key; `whose` begins every element's `/T`.
fn keyed(written: Written, whose: &str) -> Vec<u8> {
    // Not the order a new tree is numbered in, so that a key left as it was names another element.
    let [link, form, page] = [0, 1, 2].map(|key| written.number(key));
    let zero = written.number(0);
    support::file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 13 0 R] /Count 2 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Annots [6 0 R] /StructParents {page} /Resources << /XObject << /Fm 10 0 R >> >> >>"
        ),
        stream("", "/P << /MCID 0 >> BDC 0 0 10 10 re f EMC /Fm Do"),
        "<< /Type /StructTreeRoot /K [7 0 R] /ParentTree 9 0 R /ParentTreeNextKey 3 >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /StructParent {link} \
             /A << /S /URI /URI (https://example.org/) >> >>"
        ),
        format!(
            "<< /Type /StructElem /S /Document /P 5 0 R /T ({whose} document) \
             /K [8 0 R 11 0 R 12 0 R] >>"
        ),
        format!(
            "<< /Type /StructElem /S /Link /P 7 0 R /T ({whose} link) /Pg 3 0 R \
             /K [<< /Type /OBJR /Obj 6 0 R >>] >>"
        ),
        "<< /Nums [0 8 0 R 1 [12 0 R] 2 [11 0 R]] >>".to_owned(),
        stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << >> \
                 /StructParents {form}"
            ),
            "/P << /MCID 0 >> BDC 20 20 10 10 re f EMC",
        ),
        format!("<< /Type /StructElem /S /P /P 7 0 R /T ({whose} page) /Pg 3 0 R /K [{zero}] >>"),
        format!(
            "<< /Type /StructElem /S /P /P 7 0 R /T ({whose} form) /Pg 3 0 R \
             /K [<< /Type /MCR /Stm 10 0 R /MCID {zero} >>] >>"
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_owned(),
    ])
}

/// The `/T` of the element each keyed thing of `bytes`' pages names through the parent tree: the
/// page's own sequence, the form's, then the link, page after page; a page with none is skipped.
fn named_elements(bytes: &[u8]) -> Vec<String> {
    let read = Document::open(bytes.to_vec()).expect("the output opens");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let tree = root
        .as_dict()
        .map_or(Object::Null, |root| read.get_key(root, "ParentTree"));
    let title = |dict: &Dictionary, key: &str| -> String {
        let Some(key) = read.get_key(dict, key).as_integral() else {
            return "no key".to_owned();
        };
        let entry = tree.as_dict().and_then(|tree| {
            lookup_unresolved(tree, &TreeKey::Number(key), &|value| read.resolve(value))
        });
        let element = match entry.map(|entry| read.resolve(&entry)) {
            Some(Object::Array(items)) => items.first().map(|item| read.resolve(item)),
            other => other,
        };
        element
            .as_ref()
            .and_then(Object::as_dict)
            .map(|element| read.get_key(element, "T"))
            .and_then(|title| {
                title
                    .as_string()
                    .map(|title| String::from_utf8_lossy(title).into_owned())
            })
            .unwrap_or_else(|| "no element".to_owned())
    };
    let mut out = Vec::new();
    for page in support::page_dictionaries(&read) {
        let Object::Array(annotations) = read.get_key(&page, "Annots") else {
            continue;
        };
        out.push(title(&page, "StructParents"));
        let resources = read.get_key(&page, "Resources");
        let forms = read.get_key(resources.as_dict().expect("resources"), "XObject");
        let form = read.get_key(forms.as_dict().expect("a table"), "Fm");
        out.push(title(
            &form.as_stream().expect("the form").dict,
            "StructParents",
        ));
        let link = read.resolve(&annotations[0]);
        out.push(title(link.as_dict().expect("the link"), "StructParent"));
    }
    out
}

/// The first page of the source at `source`.
fn input(source: usize) -> Input {
    Input {
        source,
        pages: "1".parse().expect("a selection"),
    }
}

/// §14.7.5.4's Table 359 makes each key "[t]he integer key of this object's entry in the
/// structural parent tree", and a verb that writes a new tree writes each key anew. One read as no
/// key would cross as it was, into a tree where its number is another object's.
#[test]
fn a_key_written_as_a_real_is_renumbered_with_the_tree() {
    let of = |whose: &str| ["page", "form", "link"].map(|part| format!("{whose} {part}"));
    let both = [of("first"), of("second")].concat();
    for written in Written::BOTH {
        let (first, second) = (keyed(written, "first"), keyed(written, "second"));
        assert_eq!(named_elements(&second), of("second"), "the fixture");

        let merge = Plan::Merge(MergePlan {
            inputs: vec![input(0), input(1)],
            collate: false,
            information: Vec::new(),
            names: "merged.pdf".parse().expect("a pattern"),
        });
        let merged = run(&merge, &[&first, &second]).expect("it merges");
        assert_eq!(named_elements(&merged), both, "merged, {written:?}");

        let split = Plan::Split(SplitPlan {
            source: 0,
            pages: "1".parse().expect("a selection"),
            pieces: Pieces::EachPage,
            names: "piece-%d.pdf".parse().expect("a pattern"),
        });
        let piece = run(&split, &[&second]).expect("it splits");
        assert_eq!(named_elements(&piece), of("second"), "split, {written:?}");

        let insert = Plan::Update(UpdatePlan {
            source: 0,
            edit: Edit::InsertPages { from: 1, at: 3 },
            names: "out.pdf".parse().expect("a pattern"),
        });
        let inserted = run(&insert, &[&first, &second]).expect("it inserts");
        assert_eq!(named_elements(&inserted), both, "inserted, {written:?}");
    }
}

/// A page that goes takes its entries of the parent tree with it, whichever way its key and its
/// annotations' are written.
#[test]
fn a_deleted_page_takes_the_entries_its_keys_name() {
    let left = Written::BOTH.map(|written| {
        let delete = Plan::Update(UpdatePlan {
            source: 0,
            edit: Edit::DeletePage { page: 1 },
            names: "out.pdf".parse().expect("a pattern"),
        });
        let out = run(&delete, &[&keyed(written, "first")]).expect("it deletes");
        let read = Document::open(out).expect("the output opens");
        let catalog = read.catalog().expect("a catalog");
        let root = read.get_key(&catalog, "StructTreeRoot");
        let root = root.as_dict().expect("a root");
        let tree = read.get_key(root, "ParentTree");
        let keys: Vec<i64> = tree
            .as_dict()
            .map_or_else(Vec::new, |tree| {
                number_pairs(tree, &|value| read.resolve(value))
            })
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        keys
    });
    assert!(
        !left[0].contains(&0) && !left[0].contains(&2),
        "its link's entry and the page's go: {left:?}"
    );
    assert_eq!(left[0], left[1]);
}

/// A form's `/Q`, and one field that inherits it.
fn centred(quadding: &str, name: &str) -> Vec<u8> {
    support::file_of(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /Q {quadding} \
             /DA (/Helv 0 Tf 0 g) >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Annots [4 0 R] >>"
            .to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /Rect [10 10 90 30] /P 3 0 R >>"
        ),
    ])
}

/// §12.7.4.3's `/Q` is inherited from the form, and a merged document has one form: where two
/// sources' defaults differ, each source's fields state their own.
#[test]
fn a_form_default_written_as_a_real_is_kept_for_its_fields() {
    let merge = Plan::Merge(MergePlan {
        inputs: vec![input(0), input(1)],
        collate: false,
        information: Vec::new(),
        names: "merged.pdf".parse().expect("a pattern"),
    });
    for written in Written::BOTH {
        for (first, second) in [(1, 0), (0, 1)] {
            let sources = [
                centred(&written.number(first), "one"),
                centred(&written.number(second), "two"),
            ];
            let merged = run(&merge, &[&sources[0], &sources[1]]).expect("it merges");
            let read = Document::open(merged).expect("the output opens");
            let catalog = read.catalog().expect("a catalog");
            let form = read.get_key(&catalog, "AcroForm");
            let form = form.as_dict().expect("a form");
            let Object::Array(fields) = read.get_key(form, "Fields") else {
                unreachable!("Table 224 makes /Fields an array");
            };
            let quadding: Vec<i64> = fields
                .iter()
                .map(|field| {
                    let field = read.resolve(field);
                    let own = read.get_key(field.as_dict().expect("a field"), "Q");
                    own.as_integral()
                        .or_else(|| read.get_key(form, "Q").as_integral())
                        .unwrap_or(0)
                })
                .collect();
            assert_eq!(
                quadding,
                [i64::from(first), i64::from(second)],
                "{written:?}"
            );
        }
    }
}
