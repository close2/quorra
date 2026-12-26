//! Every verb makes of a file whose every value is named through a chain of references what it
//! makes of the same file named directly (ADR 10362).
//!
//! ISO 32000-2 §7.3.10, NOTE:
//!
//! > Any object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
//! > object reference. PDF syntax thus permits chains of such objects.
//!
//! and "any object value may be a direct or an indirect reference; the semantics are equivalent", so
//! the two files are one document in two spellings and a verb has no reason to answer them
//! differently. The outputs are compared by what a reader reaches from the
//! trailer, whatever the objects are numbered.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "test code: a fixture that is not what it states stops the test"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_syntax::{Document, Object, ObjectId};
use pdf_transform::attachments::{Action, AttachmentsPlan, OnPage, Payload};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::pages::{Angle, PagesPlan};
use pdf_transform::redact::{OnRefusal, RedactPlan};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::{Edit, InfoEntry, UpdatePlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Source, apply};

/// How much higher the object that is only a reference to an object is numbered.
const LINK: u32 = 50;

/// The packet §14.3.2's stream holds.
const PACKET: &str = "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
    <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
    <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
    <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\
    <pdf:Keywords>old</pdf:Keywords></rdf:Description></rdf:RDF></x:xmpmeta>\
    <?xpacket end=\"w\"?>";

/// Two tagged pages with a form, a signed field, a file, a label range, an outline and a packet,
/// numbered from 1. `note` is what the first page's second annotation is.
fn objects(note: &str) -> Vec<String> {
    let stream = |entries: &str, data: &str| {
        format!(
            "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let page = |annots: &str, key: u8| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R \
             /Resources << /Font << /F1 6 0 R >> >> /Annots {annots} /StructParents {key} >>"
        )
    };
    let paragraph =
        |page: u8| format!("<< /Type /StructElem /S /P /P 14 0 R /Pg {page} 0 R /K 0 >>");
    vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 9 0 R /Names 10 0 R /StructTreeRoot 13 0 R \
         /PageLabels 17 0 R /Outlines 18 0 R /Metadata 30 0 R /MarkInfo << /Marked true >> \
         /Perms << /DocMDP 21 0 R >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page("7 0 R", 0),
        page("[12 0 R]", 1),
        stream(
            "",
            "/P << /MCID 0 >> BDC BT /F1 12 Tf 20 150 Td (words) Tj ET EMC",
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "[8 0 R 19 0 R]".to_owned(),
        "<< /Type /Annot /Subtype /Widget /Rect [20 20 90 40] /F 4 /P 3 0 R /FT /Tx /T (order) \
         /V (typed) /DA (/F1 12 Tf 0 g) >>"
            .to_owned(),
        "<< /Fields 11 0 R /SigFlags 3 /DR << /Font << /F1 6 0 R >> >> /DA (/F1 12 Tf 0 g) >>"
            .to_owned(),
        "<< /EmbeddedFiles 20 0 R /Dests << /Names [(here) [4 0 R /Fit]] >> >>".to_owned(),
        "[8 0 R 12 0 R]".to_owned(),
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 132 /P 4 0 R /FT /Sig /T (signed) \
         /V 21 0 R >>"
            .to_owned(),
        "<< /Type /StructTreeRoot /K 14 0 R /ParentTree 15 0 R /ParentTreeNextKey 2 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 13 0 R /K 22 0 R >>".to_owned(),
        "<< /Nums [0 24 0 R 1 25 0 R] >>".to_owned(),
        paragraph(3),
        "<< /Nums [0 << /S /r >>] >>".to_owned(),
        "<< /Type /Outlines /First 26 0 R /Last 26 0 R /Count 1 >>".to_owned(),
        note.to_owned(),
        "<< /Names [(old.txt) 27 0 R] >>".to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <00> >>".to_owned(),
        "[16 0 R 23 0 R]".to_owned(),
        paragraph(4),
        "[16 0 R]".to_owned(),
        "[23 0 R]".to_owned(),
        "<< /Title (first) /Parent 18 0 R /Dest [3 0 R /Fit] >>".to_owned(),
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 28 0 R >> >>".to_owned(),
        stream("/Type /EmbeddedFile", "old"),
        "<< /Title (before) /Keywords (old) >>".to_owned(),
        stream("/Type /Metadata /Subtype /XML", PACKET),
    ]
}

/// `objects` without the form and its signature, for a verb that takes pages of a second file:
/// a field is not put into another document's form under its own name.
fn without_a_form(objects: &[String]) -> Vec<String> {
    objects
        .iter()
        .map(|object| {
            object
                .replace("/AcroForm 9 0 R ", "")
                .replace("/Perms << /DocMDP 21 0 R >> ", "")
                .replace("/Subtype /Widget", "/Subtype /Square")
        })
        .collect()
}

/// `body` with every reference naming the object that is only a reference to the one it named.
fn through_a_link(body: &str) -> String {
    let words: Vec<&str> = body.split(' ').collect();
    let mut out = Vec::with_capacity(words.len());
    for (at, word) in words.iter().enumerate() {
        let names = words.get(at.saturating_add(1)) == Some(&"0")
            && words
                .get(at.saturating_add(2))
                .is_some_and(|kind| kind.trim_end_matches(']') == "R");
        let digits = word.trim_start_matches('[');
        out.push(match digits.parse::<u32>() {
            Ok(number) if names => format!(
                "{}{}",
                "[".repeat(word.len().saturating_sub(digits.len())),
                number.saturating_add(LINK)
            ),
            _ => (*word).to_owned(),
        });
    }
    out.join(" ")
}

/// The file of `objects`, each named directly, or through one object that is only a reference.
fn file(objects: &[String], chained: bool) -> Vec<u8> {
    let mut placed: BTreeMap<u32, String> = BTreeMap::new();
    for (number, object) in (1..).zip(objects) {
        if chained {
            placed.insert(number, through_a_link(object));
            placed.insert(number.saturating_add(LINK), format!("{number} 0 R"));
        } else {
            placed.insert(number, object.clone());
        }
    }
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::new();
    for (number, object) in &placed {
        writeln!(table, "{number} 1\n{:010} 00000 n ", out.len()).expect("a string takes it");
        writeln!(out, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    let at = out.len();
    let trailer = "/Root 1 0 R /Info 29 0 R";
    let trailer = if chained {
        through_a_link(trailer)
    } else {
        trailer.to_owned()
    };
    write!(
        out,
        "xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size 100 {trailer} \
         /ID [<00112233445566778899aabbccddeeff> <00112233445566778899aabbccddeeff>] >>\n\
         startxref\n{at}\n%%EOF\n"
    )
    .expect("a string takes it");
    let read = Document::open(out.clone().into_bytes()).expect("it opens");
    assert!(!read.xref().recovered_by_scan(), "the table is sound");
    out.into_bytes()
}

/// What a reader reaches from the trailer, objects named by the order they are first met in.
struct Reached<'a> {
    document: &'a Document,
    met: BTreeMap<ObjectId, usize>,
    out: String,
}

impl Reached<'_> {
    fn of(bytes: &[u8]) -> String {
        let document = Document::open(bytes.to_vec()).expect("the output opens");
        let mut reached = Reached {
            document: &document,
            met: BTreeMap::new(),
            out: String::new(),
        };
        for key in ["Root", "Info"] {
            let value = document.trailer().get(key).cloned().unwrap_or(Object::Null);
            writeln!(reached.out, "{key}").expect("a string takes it");
            reached.value(&value, 1);
        }
        reached.out
    }

    fn line(&mut self, depth: usize, text: &str) {
        writeln!(self.out, "{:depth$}{text}", "").expect("a string takes it");
    }

    fn value(&mut self, value: &Object, depth: usize) {
        // Followed one link at a time, as §7.3.10 defines a reference.
        let mut value = value.clone();
        let mut last = None;
        while let Object::Reference(id) = value {
            last = Some(id);
            value = self.document.get(id);
        }
        if let Some(id) = last.filter(|_| value != Object::Null) {
            let next = self.met.len();
            if let Some(earlier) = self.met.get(&id) {
                let earlier = format!("the object met as {earlier}");
                return self.line(depth, &earlier);
            }
            self.met.insert(id, next);
        }
        let inner = depth.saturating_add(1);
        match &value {
            Object::Array(items) => {
                self.line(depth, "[");
                for item in items.iter() {
                    self.value(item, inner);
                }
            }
            Object::Dictionary(dict) => self.dictionary(dict, depth),
            Object::Stream(stream) => {
                self.dictionary(&stream.dict, depth);
                let data = self.document.decoded_stream_data(stream);
                let data = data.map(|data| String::from_utf8_lossy(&data).into_owned());
                self.line(inner, &format!("{data:?}"));
            }
            direct => self.line(depth, &format!("{direct:?}")),
        }
    }

    fn dictionary(&mut self, dict: &pdf_syntax::Dictionary, depth: usize) {
        self.line(depth, "<<");
        let mut entries: Vec<(String, Object)> = dict
            .iter()
            .map(|(key, value)| (key.escaped(), value.clone()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in entries {
            self.line(depth, &key);
            self.value(&value, depth.saturating_add(1));
        }
    }
}

/// Every output of `plan` over the two `sources`, as a reader reaches it.
fn done(plan: &Plan, sources: &[Vec<u8>; 2]) -> Result<Vec<String>, String> {
    let sinks = MemorySinks::new();
    let sources = sources.clone().map(Source::new);
    apply(
        plan,
        &sources,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .map_err(|refusal| refusal.to_string())?;
    // The outputs of a split are written beside one another and finish in any order.
    let mut outputs = sinks.into_outputs();
    outputs.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(outputs
        .iter()
        .map(|(_, bytes)| Reached::of(bytes))
        .collect())
}

/// The first line two readings differ in, with the lines before it.
fn difference(direct: &str, chained: &str) -> String {
    let at = direct
        .lines()
        .zip(chained.lines())
        .position(|(one, other)| one != other)
        .unwrap_or_else(|| direct.lines().count().min(chained.lines().count()));
    let about = |text: &str| {
        text.lines()
            .skip(at.saturating_sub(6))
            .take(12)
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "named directly: {}; through a chain: {}",
        about(direct),
        about(chained)
    )
}

/// The optimisation every verb list ends with, writing to `names`.
fn optimize(names: pdf_transform::pattern::Pattern) -> Plan {
    Plan::Optimize(OptimizePlan {
        source: 0,
        names,
        prune: true,
        object_streams: ObjectStreams::DEFAULT,
        streams: Streams::DEFAULT,
        linearize: false,
        images: None,
    })
}

fn plans() -> Vec<(&'static str, Plan)> {
    let names = || "out-%d.pdf".parse().expect("a pattern");
    let pages = |text: &str| text.parse().expect("a selection");
    let update = |edit| {
        Plan::Update(UpdatePlan {
            source: 0,
            edit,
            names: names(),
        })
    };
    let files = |action| Plan::Attachments(AttachmentsPlan { source: 0, action });
    let attach = |on_page| {
        files(Action::Attach {
            payload: Payload::new(b"new".to_vec()),
            name: "new.txt".to_owned(),
            description: None,
            date: None,
            names: names(),
            on_page,
        })
    };
    let split = |text: &str, pieces| {
        Plan::Split(SplitPlan {
            source: 0,
            pages: pages(text),
            pieces,
            names: names(),
        })
    };
    let input = |source, text: &str| Input {
        source,
        pages: pages(text),
    };
    vec![
        ("delete", update(Edit::DeletePage { page: 1 })),
        ("insert", update(Edit::InsertPages { from: 1, at: 2 })),
        ("replace", update(Edit::ReplacePage { from: 1, page: 1 })),
        (
            "information",
            update(Edit::SetInformation {
                entries: vec![InfoEntry {
                    key: "Keywords".to_owned(),
                    value: Some("new".to_owned()),
                }],
            }),
        ),
        ("attach", attach(None)),
        (
            "attach to a page",
            attach(Some(OnPage {
                page: 1,
                rect: None,
                icon: None,
                language: None,
            })),
        ),
        (
            "remove a file",
            files(Action::Remove {
                name: "old.txt".to_owned(),
                names: names(),
            }),
        ),
        ("split", split("1-end", Pieces::EachPage)),
        ("split whole", split("1-end", Pieces::Groups)),
        (
            "merge",
            Plan::Merge(MergePlan {
                inputs: vec![input(0, "1-end"), input(1, "2")],
                collate: false,
                information: Vec::new(),
                names: names(),
            }),
        ),
        (
            "pages",
            Plan::Pages(PagesPlan {
                source: 0,
                edits: vec![
                    pdf_transform::pages::Edit::Rotate {
                        angle: Angle::Relative(90),
                        pages: pages("1"),
                    },
                    pdf_transform::pages::Edit::Move {
                        pages: pages("2"),
                        to: 1,
                    },
                ],
                names: names(),
            }),
        ),
        ("optimize", optimize(names())),
    ]
}

/// `objects` through each of `plans`, named directly and through a chain, and what differs.
fn differing(objects: &[String], plans: &[(&str, Plan)]) -> Vec<String> {
    let second = without_a_form(objects);
    let sources = |chained| [file(objects, chained), file(&second, chained)];
    let (direct, chained) = (sources(false), sources(true));
    let mut differing = Vec::new();
    for (verb, plan) in plans {
        let expected = done(plan, &direct).unwrap_or_else(|refusal| {
            // The fixture is at fault, and says how.
            panic!("{verb} refuses the file named directly: {refusal}")
        });
        match done(plan, &chained) {
            Err(refusal) => differing.push(format!("{verb}: refused: {refusal}")),
            Ok(outputs) => {
                assert_eq!(outputs.len(), expected.len(), "{verb}");
                for (one, other) in expected.iter().zip(&outputs) {
                    if one != other {
                        differing.push(format!("{verb}: {}", difference(one, other)));
                    }
                }
            }
        }
    }
    differing
}

/// The two spellings of the file itself read as one, so that what the test compares is the verb.
#[test]
fn the_two_spellings_are_one_document() {
    let objects = objects("<< /Type /Annot /Subtype /Text /Rect [5 5 15 15] /Contents (a) >>");
    let (direct, chained) = (file(&objects, false), file(&objects, true));
    assert_eq!(Reached::of(&direct), Reached::of(&chained));
}

#[test]
fn every_verb_reads_through_a_chain_and_keeps_what_it_finds() {
    let objects = objects("<< /Type /Annot /Subtype /Text /Rect [5 5 15 15] /Contents (a) >>");
    let differing = differing(&objects, &plans());
    assert!(
        differing.is_empty(),
        "{} differ:\n{}",
        differing.len(),
        differing.join("\n\n")
    );
}

/// §12.5.6.23 has a redaction "remove all traces of the specified content": what a chain leads to
/// is as much the page's as what it names outright.
#[test]
fn a_redaction_takes_what_a_chain_leads_to() {
    let objects = objects(
        "<< /Type /Annot /Subtype /Redact /Rect [10 10 120 170] \
         /QuadPoints [10 170 120 170 10 10 120 10] >>",
    );
    let plan = Plan::Redact(RedactPlan {
        source: 0,
        names: "out-%d.pdf".parse().expect("a pattern"),
        image_samples: None,
        on_refusal: OnRefusal::WriteNothing,
    });
    let differing = differing(&objects, &[("redact", plan)]);
    assert!(differing.is_empty(), "{}", differing.join("\n\n"));
}

/// What the page's content draws by name is taken as well, whatever chain names it: the image's samples,
/// the form's text, and the program of a font nothing else shows text in, each out of the file whole
/// (§12.5.6.23).
#[test]
fn a_redaction_never_leaves_what_a_chain_of_references_draws() {
    let resources = "/Resources << /Font << /F1 6 0 R >> >>";
    let form = "BT /F1 12 Tf 20 150 Td (zebra) Tj ET";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] {resources} /Length {} >>\nstream\n\
         {form}\nendstream",
        form.len()
    );
    let image = "<< /Type /XObject /Subtype /Image /Width 5 /Height 1 /BitsPerComponent 8 \
                 /ColorSpace /DeviceGray /Length 5 >>\nstream\nzebra\nendstream";
    // An image masked by another, whose samples are the same picture's outline.
    let masked = image.replace("/Length", "/SMask 32 0 R /Length");
    let font = "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Hidden /FirstChar 97 /LastChar 98 \
                /Widths [600 600] /FontDescriptor 32 0 R >>";
    let descriptor = "<< /Type /FontDescriptor /FontName /ABCDEF+Hidden /Flags 32 \
                      /FontBBox [0 0 600 600] /ItalicAngle 0 /Ascent 600 /Descent 0 /CapHeight 600 \
                      /StemV 80 /FontFile2 33 0 R >>";
    let program = "<< /Length 5 >>\nstream\nzebra\nendstream";
    let shown = "BT /Fm 12 Tf 20 150 Td (ab) Tj ET";
    let placed = "q 80 0 0 40 20 110 cm /Fm Do Q";
    for (what, category, content, drawn) in [
        ("a form", "XObject", "/Fm Do", vec![form.as_str()]),
        ("an image", "XObject", placed, vec![image]),
        (
            "an image and its mask",
            "XObject",
            placed,
            vec![masked.as_str(), image],
        ),
        ("a font", "Font", shown, vec![font, descriptor, program]),
    ] {
        let mut objects = objects(
            "<< /Type /Annot /Subtype /Redact /Rect [10 100 120 170] \
             /QuadPoints [10 170 120 170 10 100 120 100] >>",
        );
        let named = format!("/Resources << /{category} << /Fm 31 0 R >> >>");
        objects[2] = objects[2].replace(resources, &named);
        objects[4] = format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        );
        objects.extend(drawn.into_iter().map(str::to_owned));
        // The other page shows none of it.
        objects[3] = objects[3].replace("/Contents 5 0 R", "");
        let plan = || {
            Plan::Redact(RedactPlan {
                source: 0,
                names: "out-%d.pdf".parse().expect("a pattern"),
                image_samples: None,
                on_refusal: OnRefusal::WriteNothing,
            })
        };
        for chained in [false, true] {
            let source = file(&objects, chained);
            let sinks = MemorySinks::new();
            apply(
                &plan(),
                &[Source::new(source)],
                &sinks,
                &Policy::default(),
                &Budget::default(),
            )
            .unwrap_or_else(|refusal| panic!("{what}, chained {chained}: {refusal}"));
            let (_, written) = sinks.into_outputs().remove(0);
            // Every object of the file, reached from its trailer or not.
            let read = Document::open(written).expect("the output opens");
            for number in read.xref().object_numbers() {
                let held = read.get(read.defined_id(number));
                let data = held
                    .as_stream()
                    .and_then(|stream| read.decoded_stream_data(stream));
                let text = data.map(|data| String::from_utf8_lossy(&data).into_owned());
                assert!(
                    !text.is_some_and(|text| text.contains("zebra")),
                    "{what}, chained {chained}: object {number} still holds it"
                );
            }
        }
        let differing = differing(&objects, &[("redact", plan())]);
        assert!(differing.is_empty(), "{what}: {}", differing.join("\n\n"));
    }
}

/// An image placed twice is not the redacted page's alone, whichever objects name it: the other
/// page keeps the picture, and the redacted one's copy loses what the region covered.
#[test]
fn a_redaction_leaves_the_picture_another_page_names_through_a_chain() {
    let resources = "/Resources << /Font << /F1 6 0 R >> >>";
    let mut objects = objects(
        "<< /Type /Annot /Subtype /Redact /Rect [10 100 120 170] \
         /QuadPoints [10 170 120 170 10 100 120 100] >>",
    );
    let named = "/Resources << /XObject << /Fm 31 0 R >> >>";
    for page in [2, 3] {
        objects[page] = objects[page].replace(resources, named);
    }
    let content = "q 80 0 0 40 20 110 cm /Fm Do Q";
    objects[4] = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    objects.push(
        "<< /Type /XObject /Subtype /Image /Width 5 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray /Length 5 >>\nstream\nzebra\nendstream"
            .to_owned(),
    );
    let plan = Plan::Redact(RedactPlan {
        source: 0,
        names: "out-%d.pdf".parse().expect("a pattern"),
        image_samples: None,
        on_refusal: OnRefusal::WriteNothing,
    });
    let source = file(&objects, true);
    let made = done(&plan, &[source.clone(), source]).expect("it is done");
    assert!(
        made[0].contains("zebra"),
        "the second page keeps its picture"
    );
    let differing = differing(&objects, &[("redact", plan)]);
    assert!(differing.is_empty(), "{}", differing.join("\n\n"));
}

/// The node a page leaves empty goes out of its own parent's `/Kids` whichever object names it
/// there (§7.7.3.2: "\[a]n array of indirect references to the immediate children of this node").
#[test]
fn a_node_left_empty_leaves_its_parent_by_whatever_object_names_it() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [6 0 R 5 0 R] >>",
        "<< /Type /Page /Parent 4 0 R /MediaBox [0 0 9 9] >>",
        "<< /Type /Pages /Parent 2 0 R /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
        "4 0 R",
        "<< /Title (before) >>",
    ];
    let mut objects: Vec<String> = objects.iter().map(ToString::to_string).collect();
    objects.resize(29, "null".to_owned());
    let plan = Plan::Update(UpdatePlan {
        source: 0,
        edit: Edit::DeletePage { page: 1 },
        names: "out-%d.pdf".parse().expect("a pattern"),
    });
    let sinks = MemorySinks::new();
    apply(
        &plan,
        &[Source::new(file(&objects, false))],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the page is taken out");
    let (_, written) = sinks.into_outputs().remove(0);
    let read = Document::open(written).expect("the output opens");
    let root = read.get(ObjectId::new(2, 0));
    let kids = read.get_key(root.as_dict().expect("the root"), "Kids");
    let kids: Vec<Option<ObjectId>> = kids
        .as_array()
        .expect("an array")
        .iter()
        .map(Object::as_reference)
        .collect();
    assert_eq!(kids, [Some(ObjectId::new(5, 0))]);
    assert_eq!(read.get(ObjectId::new(4, 0)), Object::Null);
}

/// A page listed twice, once by its own object and once by a reference to it, is taken out of the
/// one place asked about, and keeps its object for the other.
#[test]
fn a_page_listed_twice_by_two_objects_keeps_its_object() {
    let mut objects: Vec<String> = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 3 /Kids [3 0 R 4 0 R 5 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
        "3 0 R",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>",
        "null",
        "<< /Title (before) >>",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    objects.resize(29, "null".to_owned());
    let plan = Plan::Update(UpdatePlan {
        source: 0,
        edit: Edit::DeletePage { page: 1 },
        names: "out-%d.pdf".parse().expect("a pattern"),
    });
    let sinks = MemorySinks::new();
    apply(
        &plan,
        &[Source::new(file(&objects, false))],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the page is taken out");
    let (_, written) = sinks.into_outputs().remove(0);
    let read = Document::open(written).expect("the output opens");
    let pages = pdf_model::Pages::new(&read);
    let left: Vec<Option<ObjectId>> = (0..pages.len())
        .map(|index| pages.get(index).and_then(|page| page.id))
        .collect();
    assert_eq!(left, [Some(ObjectId::new(4, 0)), Some(ObjectId::new(5, 0))]);
    assert!(read.value_of(ObjectId::new(4, 0)).as_dict().is_some());
}
