//! A certified form that is filled in and saved by this program, compared with what was signed.
//!
//! ISO 32000-2 §12.8.2.2.2, Table 257, `/P` 2:
//!
//! > Permitted changes shall be filling in forms, instantiating page templates, and signing; other
//! > changes shall invalidate the signature.
//!
//! and §K.2, of the same act:
//!
//! > The XFA field values shall be consistent with the corresponding V entries of the PDF field
//! > objects.
//!
//! So the data that the first save of a blank form writes are part of filling it in, and data that
//! say anything the fields do not say are another change (ADR 10602).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a test's failure is its purpose, its offsets are those of the few kilobytes it \
              writes, and these helpers run outside #[test] bodies"
)]

use std::fmt::Write as _;

use pdf_model::view::{Entered, ViewState};
use pdf_signature::revision::{Comparison, Judgement};
use pdf_signature::signature::{Modification, signatures};
use pdf_syntax::{Document, Object, ObjectId};

const BEGIN: &str = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">";
const END: &str = "</xdp:xdp>";
const DATASETS: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"/>";
/// The form's template: a field for a name, a box, a list, and a field that no PDF field shows.
const TEMPLATE: &str = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
    <subform name=\"form1\">\
    <field name=\"name\"><ui><textEdit/></ui></field>\
    <field name=\"town\"><ui><textEdit/></ui><value><text>Linz</text></value></field>\
    <field name=\"agree\"><ui><checkButton/></ui><items><text>1</text><text>0</text></items></field>\
    <field name=\"kept\"><ui><textEdit/></ui><value><text>unseen</text></value></field>\
    </subform></template>";

fn stream(text: &str) -> String {
    format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len())
}

/// Appends an update of `objects` to `bytes`, or writes the first revision where that is empty.
fn append(bytes: &mut Vec<u8>, objects: &[(u32, String)], size: u32, prev: Option<usize>) {
    let mut out = String::new();
    let mut table = String::new();
    for (number, body) in objects {
        let at = bytes.len() + out.len();
        let _ = write!(table, "{number} 1\n{at:010} 00000 n \n");
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let at = bytes.len() + out.len();
    let prev = prev.map_or_else(String::new, |prev| format!(" /Prev {prev}"));
    let _ = write!(
        out,
        "xref\n0 1\n0000000000 65535 f \n{table}trailer\n<< /Size {size} /Root 1 0 R{prev} >>\n\
         startxref\n{at}\n%%EOF\n"
    );
    bytes.extend_from_slice(out.as_bytes());
}

/// Where `needle` stands last in `bytes`.
fn last(bytes: &[u8], needle: &[u8]) -> usize {
    bytes
        .windows(needle.len())
        .rposition(|window| window == needle)
        .expect("the text is there")
}

/// The offset the last `startxref` states.
fn section(bytes: &[u8]) -> usize {
    let at = last(bytes, b"startxref\n") + b"startxref\n".len();
    let digits: Vec<u8> = bytes[at..]
        .iter()
        .copied()
        .take_while(u8::is_ascii_digit)
        .collect();
    String::from_utf8(digits)
        .expect("digits")
        .parse()
        .expect("an offset")
}

/// A form certified at level 2 whose `/AcroForm` is `form`, its own objects from 10 on.
fn certified(form: &str, more: &[String]) -> Vec<u8> {
    let widget = |field: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [72 700 300 720] /F 4 \
             /DA (/Helv 10 Tf 0 g) {field} >>"
        )
    };
    let mut objects: Vec<String> = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm {form} >>"),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 9 0 R \
         /Annots [5 0 R 6 0 R 7 0 R 8 0 R] >>"
            .to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
         /Contents <00112233445566778899aabbccddeeff> /Reference [<< /Type /SigRef \
         /TransformMethod /DocMDP /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>] >>"
            .to_owned(),
        widget("/FT /Sig /T (Signature1) /V 4 0 R"),
        widget("/FT /Tx /T (form1[0].name[0])"),
        widget("/FT /Tx /T (form1[0].town[0]) /V (Linz)"),
        widget("/FT /Btn /T (form1[0].agree[0]) /AS /Off /AP << /N << /1 9 0 R /Off 9 0 R >> >>"),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    ];
    objects.extend_from_slice(more);
    let objects: Vec<(u32, String)> = (1..).zip(objects).collect();
    let size = u32::try_from(objects.len()).expect("few") + 1;
    let mut bytes = b"%PDF-1.7\n".to_vec();
    append(&mut bytes, &objects, size, None);
    let start = last(&bytes, b"/Contents <0011") + "/Contents ".len();
    let end = start + "<00112233445566778899aabbccddeeff>".len();
    let at = last(&bytes, b"/ByteRange [") + "/ByteRange [".len();
    let range = format!("{:010} {start:010} {end:010} {:010}", 0, bytes.len() - end);
    bytes.splice(at..at + range.len(), range.into_bytes());
    bytes
}

/// `bytes` with `fields` filled in and saved by this program.
fn filled(bytes: Vec<u8>, fields: &[(&str, Entered)]) -> Vec<u8> {
    let document = Document::open(bytes).expect("the form opens");
    let mut view = ViewState::of(&document);
    for (field, value) in fields {
        assert!(view.set_field(&document, field, value) > 0, "{field}");
    }
    let written = view.save(&document).expect("the form saves");
    assert!(written.xfa_unkept.is_empty(), "{:?}", written.xfa_unkept);
    written.bytes
}

/// What the change since the certification is, at the level it states.
fn judged(bytes: &[u8]) -> (Judgement, String) {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let signature = signatures(&document).remove(0);
    let comparison = Comparison::of(&signature, &document).expect("two comparable states");
    (
        comparison.against(Modification::FormFilling),
        format!("{:?}", comparison.kinds()),
    )
}

/// Asserts that the change is filling in, and `true` was not said of anything else.
fn assert_is_filling_in(bytes: &[u8], case: &str) {
    let (judgement, kinds) = judged(bytes);
    assert!(
        matches!(judgement, Judgement::WithinWhatIsPermitted { .. }),
        "{case}: {judgement:?} {kinds}"
    );
}

/// Asserts that something of the change is reported as no filling in.
fn assert_is_reported(bytes: &[u8], case: &str) {
    let (judgement, kinds) = judged(bytes);
    assert!(
        matches!(
            judgement,
            Judgement::NotPermitted { .. } | Judgement::NotClassified { .. }
        ),
        "{case}: {judgement:?} {kinds}"
    );
}

/// The shapes a blank form's `/XFA` may have (§K.2), by name: the `/AcroForm` and the objects from 10
/// on, of which 10 to 12 are the packets of an array.
fn blank_forms() -> Vec<(&'static str, String, Vec<String>)> {
    let packets = "[(preamble) 10 0 R (template) 11 0 R (postamble) 12 0 R]";
    let three = [stream(BEGIN), stream(TEMPLATE), stream(END)];
    let form =
        |xfa: &str| format!("<< /Fields [5 0 R 6 0 R 7 0 R 8 0 R] /SigFlags 3 /XFA {xfa} >>");
    let with = |more: String| three.iter().cloned().chain([more]).collect::<Vec<_>>();
    vec![
        ("in the catalog", form(packets), three.to_vec()),
        ("in the form", "13 0 R".to_owned(), with(form(packets))),
        (
            "in an array of its own",
            form("13 0 R"),
            with(packets.to_owned()),
        ),
        (
            "a packet with no data",
            form("[(xdp:xdp) 10 0 R (template) 11 0 R (datasets) 13 0 R (/xdp:xdp) 12 0 R]"),
            with(stream(DATASETS)),
        ),
        (
            "one stream",
            form("10 0 R"),
            vec![stream(&format!("{BEGIN}{TEMPLATE}{END}"))],
        ),
    ]
}

/// Filling in a certified blank form and saving it, once and again, is filling in, whatever kind of
/// field it is.
#[test]
fn this_programs_save_of_a_certified_blank_form_is_filling_in() {
    let name = |text: &str| ("form1[0].name[0]", Entered::Text(text.to_owned()));
    for (shape, form, more) in blank_forms() {
        let once = filled(certified(&form, &more), &[name("Ada & <co>")]);
        assert_is_filling_in(&once, shape);
        let again = filled(
            once,
            &[
                name("Bo"),
                ("form1[0].agree[0]", Entered::Text("1".to_owned())),
            ],
        );
        assert_is_filling_in(&again, &format!("{shape}, saved again"));
        let back = filled(again, &[("form1[0].agree[0]", Entered::Cleared)]);
        assert_is_filling_in(&back, &format!("{shape}, unticked"));
    }
}

/// The object number of the form's data, and their text, as this program wrote them.
fn data_of(document: &Document) -> (u32, String) {
    let resource = pdf_model::xfa::Resource::read(document)
        .expect("a resource")
        .expect("it reads");
    let object = document.value_of(resource.datasets_stream);
    let data = document.decoded_stream_data(object.as_stream().expect("a stream"));
    let text = String::from_utf8(data.expect("it decodes").to_vec()).expect("text");
    (resource.datasets_stream.number, text)
}

/// Nothing but the data of what was filled in passes with it: each case takes this program's own save,
/// which is filling in, and adds one change of somebody else's.
#[test]
fn a_change_beside_the_data_of_a_certified_form_is_reported() {
    for (shape, form, more) in blank_forms() {
        let entered = [("form1[0].name[0]", Entered::Text("Ada".to_owned()))];
        let honest = filled(certified(&form, &more), &entered);
        assert_is_filling_in(&honest, shape);
        let document = Document::open(honest.clone()).expect("it opens");
        let (data, text) = data_of(&document);
        let with = |objects: &[(u32, String)]| {
            let mut bytes = honest.clone();
            let prev = section(&bytes);
            append(&mut bytes, objects, 60, Some(prev));
            bytes
        };
        let report = |case: &str, objects: &[(u32, String)]| {
            assert_is_reported(&with(objects), &format!("{shape}: {case}"));
        };
        // The save's own bytes written again are the save's own.
        assert_is_filling_in(&with(&[(data, stream(&text))]), shape);
        let change = |from: &str, to: &str| {
            assert!(text.contains(from), "{shape}: {from} in {text}");
            [(data, stream(&text.replacen(from, to, 1)))]
        };
        report("another value", &change("Ada", "Eve"));
        report(
            "a value of a field no page shows",
            &change("unseen", "paid"),
        );
        report(
            "a value no field has",
            &change("<name>", "<sum>9</sum><name>"),
        );
        report("a comment", &change("<name>", "<!-- paid --><name>"));
        report("an attribute", &change("<name>", "<name paid=\"1\">"));
        report("a second record", &change("</form1>", "</form1><form1/>"));
        report("no value", &change("<name>Ada</name>", ""));
        report(
            "text of its own between the values",
            &change("<name>", "paid<name>"),
        );
        // What the stream says besides its bytes.
        let named = stream(&text).replacen("<<", "<< /AP << /N 9 0 R >>", 1);
        report("an entry of the stream's", &[(data, named)]);
        report("no stream", &[(data, "null".to_owned())]);
        // The field moves on, and the data stay.
        let widget = document.get(ObjectId::new(6, 0));
        let widget = widget.as_dict().expect("a widget");
        assert_eq!(widget.get("V"), Some(&Object::String(b"Ada"[..].into())));
        report(
            "another value in the field",
            &[(
                6,
                "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [72 700 300 720] /F 4 \
                 /DA (/Helv 10 Tf 0 g) /FT /Tx /T (form1[0].name[0]) /V (Eve) >>"
                    .to_owned(),
            )],
        );
        // The data named for another use as well.
        report(
            "the data as a page's content",
            &[(
                3,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {data} 0 R \
                     /Annots [5 0 R 6 0 R 7 0 R 8 0 R] >>"
                ),
            )],
        );
        if shape != "one stream" {
            let other = stream(&TEMPLATE.replace("unseen", "paid"));
            report("another template", &[(11, other)]);
        }
    }
}

/// What the array of packets becomes is asked entry by entry: a packet that is not the data, the data
/// in another place, a packet left out or named otherwise.
#[test]
fn another_change_of_a_certified_forms_packets_is_reported() {
    let packets = "[(preamble) 10 0 R (template) 11 0 R (postamble) 12 0 R]";
    let form = "<< /Fields [5 0 R 6 0 R 7 0 R 8 0 R] /SigFlags 3 /XFA 13 0 R >>";
    let more = [
        stream(BEGIN),
        stream(TEMPLATE),
        stream(END),
        packets.to_owned(),
    ];
    let entered = [("form1[0].name[0]", Entered::Text("Ada".to_owned()))];
    let honest = filled(certified(form, &more), &entered);
    let document = Document::open(honest.clone()).expect("it opens");
    let (data, _) = data_of(&document);
    let after = |array: &str, more: &[(u32, String)]| {
        let mut bytes = honest.clone();
        let prev = section(&bytes);
        let mut objects = vec![(13, array.to_owned())];
        objects.extend_from_slice(more);
        append(&mut bytes, &objects, 60, Some(prev));
        bytes
    };
    let own =
        format!("[(preamble) 10 0 R (template) 11 0 R (datasets) {data} 0 R (postamble) 12 0 R]");
    assert_is_filling_in(&after(&own, &[]), "the array as the save has it");
    // What was signed stands, and a field was filled in.
    assert_is_filling_in(&after(packets, &[]), "the array as it was signed");
    let packet = [(50, stream("<form checksum=\"x\"/>"))];
    let other = [(50, stream(TEMPLATE))];
    for (case, array, more) in [
        (
            "the data after the end tag",
            format!(
                "[(preamble) 10 0 R (template) 11 0 R (postamble) 12 0 R (datasets) {data} 0 R]"
            ),
            &[][..],
        ),
        (
            "the data first",
            format!(
                "[(datasets) {data} 0 R (preamble) 10 0 R (template) 11 0 R (postamble) 12 0 R]"
            ),
            &[],
        ),
        (
            "the data twice",
            own.replace("(postamble)", &format!("(datasets) {data} 0 R (postamble)")),
            &[],
        ),
        (
            "a packet more",
            own.replace("(postamble)", "(form) 50 0 R (postamble)"),
            &packet,
        ),
        (
            "another object as the template",
            own.replace("11 0 R", "50 0 R"),
            &other,
        ),
        ("another name", own.replace("preamble", "xfdf"), &[]),
        ("no array", format!("{data} 0 R"), &[]),
        ("nothing", "null".to_owned(), &[]),
    ] {
        assert_is_reported(&after(&array, more), case);
    }
}

/// A form that was signed with data in it is saved as before, and its change is reported as before:
/// what the signer saw in it is replaced, and this comparison does not judge that (ADR 10602).
#[test]
fn a_form_signed_with_data_in_it_is_still_reported() {
    let data = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
                <form1><name>Eva</name></form1></xfa:data></xfa:datasets>";
    let form = "<< /Fields [5 0 R 6 0 R 7 0 R 8 0 R] /SigFlags 3 /XFA [(xdp:xdp) 10 0 R \
                (template) 11 0 R (datasets) 13 0 R (/xdp:xdp) 12 0 R] >>";
    let more = [stream(BEGIN), stream(TEMPLATE), stream(END), stream(data)];
    let entered = [("form1[0].name[0]", Entered::Text("Ada".to_owned()))];
    assert_is_reported(&filled(certified(form, &more), &entered), "data that stood");
}
