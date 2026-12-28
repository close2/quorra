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
    certified_with(form, FIELDS, more)
}

/// The entries of the form's fields: a name, a town and a box, objects 6 to 8.
const FIELDS: [&str; 3] = [
    "/FT /Tx /T (form1[0].name[0])",
    "/FT /Tx /T (form1[0].town[0]) /V (Linz)",
    "/FT /Btn /T (form1[0].agree[0]) /AS /Off /AP << /N << /1 9 0 R /Off 9 0 R >> >>",
];

/// A widget of the form's page whose entries besides are `field`.
fn widget(field: &str) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /Rect [72 700 300 720] /F 4 \
         /DA (/Helv 10 Tf 0 g) {field} >>"
    )
}

/// [`certified`] whose objects 6 to 8, the widgets of its page beside the signature's, state `fields`.
fn certified_with(form: &str, fields: [&str; 3], more: &[String]) -> Vec<u8> {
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
        widget(fields[0]),
        widget(fields[1]),
        widget(fields[2]),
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

/// The form of [`FIELDS`]' shape most of the tests below use: its packets in an array of the form's, which
/// is in the catalog, and `fields` as its `/Fields`.
fn form_of(fields: &str) -> String {
    format!(
        "<< /Fields [{fields}] /SigFlags 3 \
         /XFA [(preamble) 10 0 R (template) 11 0 R (postamble) 12 0 R] >>"
    )
}

/// The packets of [`form_of`]'s form, `template` among them, and `more` from object 13 on.
fn packets_and(template: &str, more: &[&str]) -> Vec<String> {
    let mut objects = vec![stream(BEGIN), stream(template), stream(END)];
    objects.extend(more.iter().map(|&object| object.to_owned()));
    objects
}

/// `bytes` with an update of `objects` after it.
fn updated(bytes: &[u8], objects: &[(u32, String)]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let prev = section(&bytes);
    append(&mut bytes, objects, 80, Some(prev));
    bytes
}

/// The number and the text of the data in `bytes`.
fn data_in(bytes: &[u8]) -> (u32, String) {
    data_of(&Document::open(bytes.to_vec()).expect("it opens"))
}

/// The text of a field that a person fills in.
fn typed(name: &str, text: &str) -> (String, Entered) {
    (
        format!("form1[0].{name}[0]"),
        Entered::Text(text.to_owned()),
    )
}

/// [`filled`] with texts typed.
fn filled_with(bytes: Vec<u8>, values: &[(&str, &str)]) -> Vec<u8> {
    let typed: Vec<_> = values
        .iter()
        .map(|(name, text)| typed(name, text))
        .collect();
    let typed: Vec<_> = typed
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    filled(bytes, &typed)
}

/// Values come from the fields the form leads to (Table 224's `/Fields`, Table 226's `/Kids`) and from no
/// other object: one that nothing names is outside the document, and says nothing for the data either.
#[test]
fn a_value_that_only_a_stray_object_states_is_reported_in_the_data() {
    for (shape, form, more) in blank_forms() {
        let honest = filled_with(certified(&form, &more), &[("name", "Ada")]);
        let (data, text) = data_in(&honest);
        let stray =
            |name: &str, value: &str| (60, format!("<< /T (form1[0].{name}[0]) /V ({value}) >>"));
        // Beside the data of the form's own fields it is what it is beside any update.
        assert_is_filling_in(&updated(&honest, &[stray("town", "9")]), shape);
        for (name, value, from, to) in [
            ("town", "1000000", "Linz", "1000000"),
            ("name", "Eve", "Ada", "Eve"),
            ("kept", "paid", "unseen", "paid"),
        ] {
            let other = (data, stream(&text.replacen(from, to, 1)));
            let case = format!("{shape}: a stray {name}");
            assert_is_reported(
                &updated(&honest, &[stray(name, value), other.clone()]),
                &case,
            );
            let typed = (
                60,
                format!("<< /FT /Tx /T (form1[0].{name}[0]) /V ({value}) >>"),
            );
            assert_is_reported(
                &updated(&honest, &[typed, other]),
                &format!("{case}, with a type"),
            );
        }
    }
}

/// §12.7.4.2: "actual field dictionaries with the same fully qualified field name shall have the same
/// field type ( FT ), value ( V ), and default value ( DV )". Where two have not, neither says what the
/// data should.
#[test]
fn two_fields_of_one_name_say_what_the_data_say_only_together() {
    let town = widget(FIELDS[1]);
    let bytes = certified(
        &form_of("5 0 R 6 0 R 7 0 R 8 0 R 13 0 R"),
        &packets_and(TEMPLATE, &[&town]),
    );
    let both = filled_with(bytes, &[("town", "Graz")]);
    assert_is_filling_in(&both, "both");
    for number in [7, 13] {
        let one = updated(&both, &[(number, town.clone())]);
        assert_is_reported(&one, &format!("not object {number}"));
    }
}

/// A field on a page that the form does not lead to is none of the form's, and its value is in doubt
/// whether the data say it or not.
#[test]
fn a_field_the_form_does_not_lead_to_gives_the_data_nothing() {
    let bytes = certified(&form_of("5 0 R 6 0 R 8 0 R"), &packets_and(TEMPLATE, &[]));
    let named = filled_with(bytes.clone(), &[("name", "Ada")]);
    assert_is_filling_in(&named, "the field beside it");
    let town = "/FT /Tx /T (form1[0].town[0]) /V (1000000)";
    let alone = updated(&named, &[(7, widget(town))]);
    assert_is_reported(&alone, "a value the data leave out");
    let (data, text) = data_in(&named);
    let said = (data, stream(&text.replacen("Linz", "1000000", 1)));
    assert_is_reported(&updated(&alone, &[said]), "a value the data say");
    // Nor does one that an update takes out of the form.
    let whole = "5 0 R 6 0 R 7 0 R 8 0 R";
    let mut more = packets_and(TEMPLATE, &[]);
    more.push(form_of(whole));
    let filled = filled_with(certified("13 0 R", &more), &[("town", "Graz")]);
    assert_is_filling_in(&filled, "in the form");
    let form = Document::open(filled.clone()).expect("it opens");
    let form = form.get(ObjectId::new(13, 0));
    let packets = form
        .as_dict()
        .and_then(|form| form.get("XFA")?.as_array().map(<[Object]>::to_vec));
    let data = packets.expect("packets")[5]
        .as_reference()
        .expect("the data")
        .number;
    let out = form_of("5 0 R 6 0 R 8 0 R")
        .replace("(postamble)", &format!("(datasets) {data} 0 R (postamble)"));
    assert_is_reported(&updated(&filled, &[(13, out)]), "taken out of the form");
}

/// Table 226, of `/Parent`: "Required if this field is the child of another in the field hierarchy", and
/// the name is made of the parent's (§12.7.4.2). A kid that names none, or another, has no one name.
#[test]
fn a_kid_that_does_not_name_its_parent_gives_the_data_nothing() {
    let parent = "<< /T (form1[0]) /Kids [6 0 R 7 0 R] >>";
    let other = "<< /T (form1[0]) /Kids [] >>";
    let form = form_of("5 0 R 13 0 R 14 0 R");
    let of = |above: &str| {
        let name = format!("/FT /Tx /T (name[0]) {above}");
        let fields = [
            name.as_str(),
            "/FT /Tx /T (town[0]) /V (Linz) /Parent 13 0 R",
            "/Parent 14 0 R",
        ];
        let bytes = certified_with(&form, fields, &packets_and(TEMPLATE, &[parent, other]));
        filled_with(bytes, &[("name", "Ada")])
    };
    assert_is_filling_in(&of("/Parent 13 0 R"), "its parent");
    assert_is_reported(&of(""), "none");
    assert_is_reported(&of("/Parent 14 0 R"), "another");
}

/// Table 226's `/V` is inheritable, so a value written on a field that has others below it is the value of
/// each that states none, and the data say it for each.
#[test]
fn an_inherited_value_is_that_of_every_field_that_takes_it() {
    let above =
        |value: &str| format!("<< /FT /Tx /T (form1[0]) /V ({value}) /Kids [6 0 R 7 0 R] >>");
    let bytes = certified_with(
        &form_of("5 0 R 13 0 R 8 0 R"),
        [
            "/T (name[0]) /Parent 13 0 R",
            "/T (town[0]) /Parent 13 0 R",
            FIELDS[2],
        ],
        &packets_and(TEMPLATE, &[&above("Linz")]),
    );
    let blank = || {
        certified(
            &form_of("5 0 R 6 0 R 7 0 R 8 0 R"),
            &packets_and(TEMPLATE, &[]),
        )
    };
    let with_the_data_of = |values: &[(&str, &str)]| {
        let (_, text) = data_in(&filled_with(blank(), values));
        let form =
            form_of("5 0 R 13 0 R 8 0 R").replace("(postamble)", "(datasets) 50 0 R (postamble)");
        let catalog = format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm {form} >>"
        );
        updated(
            &bytes,
            &[(1, catalog), (13, above("Eve")), (50, stream(&text))],
        )
    };
    assert_is_filling_in(
        &with_the_data_of(&[("name", "Eve"), ("town", "Eve")]),
        "both",
    );
    assert_is_reported(&with_the_data_of(&[("name", "Eve")]), "the first");
    assert_is_reported(&with_the_data_of(&[("town", "Eve")]), "the second");
}

/// A widget that states a value of its own shows another than its field has, and nothing says which of the
/// two the data are to say.
#[test]
fn a_widget_with_a_value_of_its_own_is_reported_beside_the_data() {
    let bytes = certified_with(
        &form_of("5 0 R 6 0 R 13 0 R"),
        [FIELDS[0], "/Parent 13 0 R", "/Parent 13 0 R"],
        &packets_and(
            TEMPLATE,
            &["<< /FT /Tx /T (form1[0].town[0]) /V (Linz) /Kids [7 0 R 8 0 R] >>"],
        ),
    );
    let honest = filled_with(bytes, &[("name", "Ada"), ("town", "Graz")]);
    assert_is_filling_in(&honest, "a field of two widgets");
    let own = updated(&honest, &[(8, widget("/Parent 13 0 R /V (1000000)"))]);
    assert_is_reported(&own, "a value on the second widget");
}

/// Two XFA fields may be bound to one data value (XFA 3.3 pages 176 and 200), and an XFA reader then shows
/// what it says in both: it is what the PDF fields say only where they say the same. Here `town` is bound to
/// the value `name` makes, which this program's save finds no place for in data that have none yet.
#[test]
fn two_fields_with_one_data_value_say_the_same_or_are_reported() {
    let template = TEMPLATE.replacen(
        "<field name=\"town\">",
        "<field name=\"town\"><bind match=\"dataRef\" ref=\"$record.name\"/>",
        1,
    );
    assert_ne!(template, TEMPLATE);
    let bytes = certified(
        &form_of("5 0 R 6 0 R 7 0 R 8 0 R"),
        &packets_and(&template, &[]),
    );
    let saved = |values: &[(&str, &str)]| {
        let document = Document::open(bytes.clone()).expect("the form opens");
        let mut view = ViewState::of(&document);
        for (name, text) in values {
            let (field, value) = typed(name, text);
            assert!(view.set_field(&document, &field, &value) > 0, "{field}");
        }
        view.save(&document).expect("the form saves").bytes
    };
    let same = saved(&[("name", "Ada"), ("town", "Ada")]);
    assert!(data_in(&same).1.contains("<name>Ada</name>"));
    assert_is_filling_in(&same, "the same in both");
    assert_is_reported(&saved(&[("name", "Ada")]), "one of them");
    let two = saved(&[("name", "Ada"), ("town", "Eve")]);
    assert_is_reported(&two, "another in each");
}

/// Table 230's `/Opt` has "one entry for each widget annotation in the Kids array", so what a button's
/// value exports is that of the widget that has its state. A state given to another widget would have the
/// data say the other answer.
#[test]
fn a_button_exports_what_its_own_widget_stands_for() {
    let template = TEMPLATE.replacen(
        "<field name=\"agree\"><ui><checkButton/></ui><items><text>1</text><text>0</text></items></field>",
        "<exclGroup name=\"agree\"><field name=\"a\"><ui><checkButton/></ui><items><text>yes</text></items>\
         </field><field name=\"b\"><ui><checkButton/></ui><items><text>no</text></items></field></exclGroup>",
        1,
    );
    let button = |states: &[&str], shown: &str| {
        let states = states
            .iter()
            .map(|state| format!("/{state} 9 0 R "))
            .collect::<Vec<_>>()
            .concat();
        format!("/Parent 13 0 R /AS /{shown} /AP << /N << {states}/Off 9 0 R >> >>")
    };
    // The widgets in the array in one order and in the other: its order is what counts.
    for (kids, yes, no) in [("7 0 R 8 0 R", 7, 8), ("8 0 R 7 0 R", 8, 7)] {
        let radio = |value: &str| {
            format!(
                "<< /FT /Btn /Ff 49152 /T (form1[0].agree[0]) /Opt [(yes) (no)] /Kids [{kids}] {value} >>"
            )
        };
        let (is_yes, is_no) = (button(&["0"], "Off"), button(&["1"], "Off"));
        let fields = if yes == 7 {
            [FIELDS[0], is_yes.as_str(), is_no.as_str()]
        } else {
            [FIELDS[0], is_no.as_str(), is_yes.as_str()]
        };
        let bytes = certified_with(
            &form_of("5 0 R 6 0 R 13 0 R"),
            fields,
            &packets_and(&template, &[&radio("")]),
        );
        let honest = filled_with(bytes, &[("agree", "1")]);
        let (data, text) = data_in(&honest);
        assert!(text.contains("<agree>no</agree>"), "{text}");
        assert_is_filling_in(&honest, kids);
        let other = updated(
            &honest,
            &[
                (yes, widget(&button(&["0", "1"], "Off"))),
                (no, widget(&button(&["1"], "1"))),
                (data, stream(&text.replacen("no</agree>", "yes</agree>", 1))),
            ],
        );
        assert_is_reported(&other, &format!("{kids}: the state at another widget"));
    }
}

/// A value of a kind the data cannot say (§12.7.5.3's text stream, a name in a text field) is not passed
/// over in silence.
#[test]
fn a_value_the_data_cannot_say_is_reported_beside_them() {
    let bytes = certified(
        &form_of("5 0 R 6 0 R 7 0 R 8 0 R"),
        &packets_and(TEMPLATE, &[]),
    );
    let honest = filled_with(bytes, &[("name", "Ada")]);
    for (case, value) in [("a stream", "61 0 R"), ("a name", "/1000000")] {
        let town = format!("/FT /Tx /T (form1[0].town[0]) /V {value}");
        let objects = [(7, widget(&town)), (61, stream("1000000"))];
        assert_is_reported(&updated(&honest, &objects), case);
    }
}

/// A value kept in an object stream (§7.5.7) is the field's as one written in it is.
#[test]
fn a_value_in_an_object_stream_is_the_fields() {
    let bytes = certified(
        &form_of("5 0 R 6 0 R 7 0 R 8 0 R"),
        &packets_and(TEMPLATE, &[]),
    );
    let honest = filled_with(bytes, &[("name", "Ada")]);
    let (data, text) = data_in(&honest);
    // The town moves into object 62 and its value into 61, both members of the object stream 60.
    let with = |said: &str| {
        let mut bytes = honest.clone();
        let prev = section(&bytes);
        let first = "61 0 7 10 ";
        let town = widget("/FT /Tx /T (form1[0].town[0]) /V 61 0 R");
        let held = format!("{first}(1000000) {town}");
        let packed = format!(
            "<< /Type /ObjStm /N 2 /First {} /Length {} >>\nstream\n{held}\nendstream",
            first.len(),
            held.len()
        );
        let mut entries: Vec<(u32, [u32; 3])> = vec![(7, [2, 60, 1]), (61, [2, 60, 0])];
        for (number, body) in [
            (60, packed),
            (data, stream(&text.replacen("Linz", said, 1))),
        ] {
            let at = u32::try_from(bytes.len()).expect("a small file");
            entries.push((number, [1, at, 0]));
            bytes.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let at = bytes.len();
        entries.push((63, [1, u32::try_from(at).expect("a small file"), 0]));
        entries.sort_unstable();
        let index = entries
            .iter()
            .map(|(number, _)| format!("{number} 1 "))
            .collect::<Vec<_>>()
            .concat();
        let table = entries
            .iter()
            .map(|(_, [kind, place, member])| format!("{kind:02X}{place:08X}{member:02X}"))
            .collect::<Vec<_>>()
            .concat();
        let table = format!("{table}>");
        bytes.extend_from_slice(
            format!(
                "63 0 obj\n<< /Type /XRef /Size 80 /Root 1 0 R /Prev {prev} /W [1 4 1] /Index [{index}] \
                 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{table}\nendstream\nendobj\n\
                 startxref\n{at}\n%%EOF\n",
                table.len()
            )
            .as_bytes(),
        );
        bytes
    };
    assert_is_filling_in(&with("1000000"), "the value the field has");
    assert_is_reported(&with("Linz"), "the value it had");
    assert_is_reported(&with("9"), "another");
}
