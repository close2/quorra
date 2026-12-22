//! What a redaction refuses to splice because a removed value would stay behind: a name that is
//! two fields in two packets, a value two fields share, and a value stated where no splice reaches.

use super::tests::hybrid_with_widgets;
use super::{Redacted, Unclearable, redacted};

const ARRAY: &str = "[(template) 5 0 R (datasets) 6 0 R (form) 7 0 R (config) 8 0 R]";

fn template(inside: &str) -> String {
    format!(
        "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
         <subform name=\"form1\">{inside}</subform></template>"
    )
}

fn datasets(data: &str) -> String {
    format!(
        "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
         <form1>{data}</form1></xfa:data></xfa:datasets>"
    )
}

fn form(inside: &str) -> String {
    format!(
        "<form xmlns=\"http://www.xfa.org/schema/xfa-form/2.8/\">\
         <subform name=\"form1\">{inside}</subform></form>"
    )
}

const CONFIG: &str = "<config><present/></config>";

/// The configuration whose template options list the view `v` (XFA 3.3 page 69).
const VIEW_V: &str = "<config><acrobat><common><template><relevant>v</relevant></template>\
                      </common></acrobat></config>";

/// The answer for the field `form1[0].<field>` of the form whose four packets hold `packets`, the
/// widgets being `kids`.
fn answer(packets: [&str; 4], kids: &[&str], field: &str) -> Redacted {
    let [template_, data, form_, config] = packets;
    let packets = [
        template(template_),
        datasets(data),
        form(form_),
        config.to_owned(),
    ];
    let packets: Vec<&str> = packets.iter().map(String::as_str).collect();
    let document = hybrid_with_widgets(ARRAY, &packets, kids);
    redacted(&document, &[format!("form1[0].{field}")]).expect("the form states a resource")
}

fn reason(answer: Redacted) -> Unclearable {
    match answer {
        Redacted::Whole(reason) => reason,
        Redacted::Spliced(streams) => panic!("spliced: {streams:#?}"),
    }
}

fn texts(answer: Redacted) -> String {
    match answer {
        Redacted::Spliced(streams) => streams.into_iter().map(|stream| stream.text).collect(),
        Redacted::Whole(reason) => panic!("whole: {reason}"),
    }
}

fn valued(name: &str, value: &str) -> String {
    format!("<field name=\"{name}\"><value><text>{value}</text></value></field>")
}

/// XFA 3.3 pages 69–70: with the view `v` listed the first `A` "do\[es\] not exist", so `A[0]` is
/// the second in the template and the first in the `form` packet, which holds both. The second
/// field's value would stay in the `form` packet, so the resource goes whole.
#[test]
fn a_view_that_leaves_a_field_out_sends_the_resource_whole() {
    let template = "<field name=\"A\" relevant=\"-v\"/><field name=\"A\"/>";
    let form = format!(
        "<field name=\"A\" relevant=\"-v\"><value><text>one</text></value></field>{}",
        valued("A", "two")
    );
    let packets = |config| [template, "<A>two</A>", form.as_str(), config];
    assert_eq!(
        reason(answer(packets(VIEW_V), &["A[0]"], "A[0]")),
        Unclearable::OutsideViews
    );
    // The view named and nothing outside it: the name is one field's.
    let inside = [
        "<field name=\"A\" relevant=\"v\"/>",
        "<A>two</A>",
        &valued("A", "two"),
        VIEW_V,
    ];
    assert!(!texts(answer(inside, &["A[0]"], "A[0]")).contains("two"));
}

/// Page 101 counts an index among same-named siblings. Where the `form` packet holds as many as
/// the template, each name empties its own field in every packet; where it holds fewer, `A[0]` need
/// not be the first of the template's.
#[test]
fn a_form_packet_with_other_siblings_sends_the_resource_whole() {
    let template = "<field name=\"A\"/><field name=\"A\"/>";
    let data = "<A>one</A><A>two</A>";
    let both = [valued("A", "one"), valued("A", "two")].concat();
    for (field, gone, stays) in [("A[0]", "one", "two"), ("A[1]", "two", "one")] {
        let left = texts(answer(
            [template, data, &both, CONFIG],
            &["A[0]", "A[1]"],
            field,
        ));
        assert!(
            !left.contains(gone) && left.matches(stays).count() == 2,
            "{left}"
        );
    }
    let second_alone = [template, data, &valued("A", "two"), CONFIG];
    assert_eq!(
        reason(answer(second_alone, &["A[0]", "A[1]"], "A[0]")),
        Unclearable::FormCountsDiffer {
            field: "form1[0].A[0]".to_owned()
        }
    );
}

/// Page 115's index counts the instances of a subform that occurs twice, which the template holds
/// once, so `s[1]` is not the template's second `s`.
#[test]
fn a_name_that_counts_instances_sends_the_resource_whole() {
    let template = "<subform name=\"s\"><occur min=\"2\" max=\"2\"/><field name=\"F\"/></subform>\
                    <subform name=\"s\"><field name=\"F\"/></subform>";
    let data = "<s><F>one</F></s><s><F>two</F></s><s><F>three</F></s>";
    assert_eq!(
        reason(answer(
            [template, data, "", CONFIG],
            &["s[1].F[0]"],
            "s[1].F[0]"
        )),
        Unclearable::Repeated {
            field: "form1[0].s[1].F[0]".to_owned()
        }
    );
}

/// A page area is laid out once a page, so `P[1].F[0]` is the same template field as `P[0].F[0]`
/// on another page: emptying the one's default empties the kept one's.
#[test]
fn another_instance_of_the_field_sends_the_resource_whole() {
    let template = format!(
        "<pageSet><pageArea name=\"P\">{}</pageArea></pageSet>",
        valued("F", "secret").replace(
            "</field>",
            "<bind match=\"dataRef\" ref=\"$record.F\"/></field>"
        )
    );
    let kids = ["P[0].F[0]", "P[1].F[0]"];
    assert_eq!(
        reason(answer(
            [&template, "<F>secret</F>", "", CONFIG],
            &kids,
            "P[0].F[0]"
        )),
        Unclearable::OtherInstance {
            field: "form1[0].P[0].F[0]".to_owned(),
            other: "form1[0].P[1].F[0]".to_owned(),
        }
    );
}

/// Page 96: a nameless field is named by its class. A `form` packet that holds one where the path
/// does not lead holds a value the splice would leave.
#[test]
fn a_nameless_field_the_path_misses_sends_the_resource_whole() {
    let form =
        "<subform name=\"moved\"><field><value><text>secret</text></value></field></subform>";
    assert_eq!(
        reason(answer(
            ["<field><bind match=\"none\"/></field>", "", form, CONFIG],
            &["#field[0]"],
            "#field[0]"
        )),
        Unclearable::FormPathMissed {
            field: "form1[0].#field[0]".to_owned()
        }
    );
}

/// Pages 196–197: the long format gives each button a data value inside the group's data group, so
/// a field that binds a button's value shares it with the group, whichever of the two is redacted.
#[test]
fn a_long_format_group_shares_its_buttons_values() {
    let button = |name: &str, on: &str| {
        format!(
            "<field name=\"{name}\"><ui><checkButton shape=\"round\"/></ui>\
             <items><text>{on}</text></items></field>"
        )
    };
    let template = format!(
        "<exclGroup name=\"sex\">{}{}</exclGroup>\
         <field name=\"note\"><bind match=\"dataRef\" ref=\"$record.sex.male\"/></field>\
         <field name=\"beside\"/>",
        button("male", "M"),
        button("female", "W")
    );
    let data = "<sex><male>M</male><female/></sex><beside>kept</beside>";
    let packets = [template.as_str(), data, "", CONFIG];
    let kids = ["sex[0]", "note[0]", "beside[0]"];
    let shared = |field| match reason(answer(packets, &kids, field)) {
        Unclearable::SharedData { other } => other,
        other => panic!("{other}"),
    };
    assert_eq!(shared("sex[0]"), "form1[0].note[0]");
    assert_eq!(shared("note[0]"), "form1[0].sex[0]");
    // A value beside the group is shared with neither.
    let left = texts(answer(packets, &kids, "beside[0]"));
    assert!(
        left.contains("<male>M</male>") && left.contains("<beside></beside>"),
        "{left}"
    );
}

/// A field without a widget holds its value in the `form` packet as any other does (page 262).
#[test]
fn a_field_without_a_widget_shares_its_data_too() {
    let template = "<field name=\"F\"/>\
                    <field name=\"hidden\"><bind match=\"dataRef\" ref=\"$record.F\"/></field>";
    let form = [valued("F", "secret"), valued("hidden", "secret")].concat();
    assert_eq!(
        reason(answer(
            [template, "<F>secret</F>", &form, CONFIG],
            &["F[0]"],
            "F[0]"
        )),
        Unclearable::SharedData {
            other: "form1.hidden".to_owned()
        }
    );
}

/// Text the `form` packet holds and the template does not came from the data or a script; text both
/// hold is the form designer's, which the redaction's page still shows.
#[test]
fn form_packet_text_the_template_does_not_state_is_searched() {
    let draw = |text: &str| format!("<draw><value><text>{text}</text></value></draw>");
    let with = |in_template: &str, in_form: &str| {
        let template = format!("{}<field name=\"F\"/>", draw(in_template));
        let form = format!("{}{}", draw(in_form), valued("F", "secret"));
        answer(
            [&template, "<F>secret</F>", &form, CONFIG],
            &["F[0]"],
            "F[0]",
        )
    };
    assert_eq!(
        reason(with("", "Dear secret,")),
        Unclearable::FormRestates {
            field: "form1[0].F[0]".to_owned(),
            element: "text".to_owned()
        }
    );
    assert!(texts(with("A secret ballot", "A secret ballot")).contains("A secret ballot"));
}

/// A `value` the schema does not allow a second of holds what it holds all the same.
#[test]
fn every_value_element_is_emptied() {
    let twice = "<field name=\"F\"><value><text>secret</text></value>\
                 <value><text>secret</text></value></field>";
    let left = texts(answer([twice, "", twice, CONFIG], &["F[0]"], "F[0]"));
    assert!(!left.contains("secret"), "{left}");
}

/// The value again in data no field binds, in an attribute no field binds, beside the data, and in
/// a comment: each is a trace of the removed content (ISO 32000-2 §12.5.6.23).
#[test]
fn a_value_left_in_the_datasets_packet_sends_the_resource_whole() {
    let field = "form1[0].F[0]".to_owned();
    let with = |data: &str| {
        reason(answer(
            ["<field name=\"F\"/><field name=\"G\"/>", data, "", CONFIG],
            &["F[0]", "G[0]"],
            "F[0]",
        ))
    };
    let unbound = Unclearable::UnboundData {
        field: field.clone(),
    };
    assert_eq!(with("<F>secret</F><copy>secret</copy>"), unbound);
    assert_eq!(with("<F was=\"secret\">secret</F>"), unbound);
    assert_eq!(
        with("<F>secret</F></form1></xfa:data><old>secret</old><xfa:data><form1>"),
        unbound
    );
    assert_eq!(
        with("<F>secret</F><!-- was secret -->"),
        Unclearable::Commented { field }
    );
    // Another field's own value may be the same word.
    let kept = answer(
        [
            "<field name=\"F\"/><field name=\"G\"/>",
            "<F>secret</F><G>secret</G>",
            "",
            CONFIG,
        ],
        &["F[0]", "G[0]"],
        "F[0]",
    );
    assert!(texts(kept).contains("<F></F><G>secret</G>"));
}

/// `variables` holds values a script reads by name (page 374) and may write back.
#[test]
fn a_document_variable_restating_the_value_sends_the_resource_whole() {
    let template = "<variables><text name=\"was\">secret</text></variables><field name=\"F\"/>";
    assert!(matches!(
        reason(answer(
            [template, "<F>secret</F>", "", CONFIG],
            &["F[0]"],
            "F[0]"
        )),
        Unclearable::Restated {
            element: "variables",
            packet: "template",
            ..
        }
    ));
}

/// Every packet that is not spliced is searched, by its text and its attributes, except the two
/// that hold no field's value; the array form's first and last, which are no documents, are too.
#[test]
fn a_value_in_another_packet_sends_the_resource_whole() {
    let with = |name: &str, packet: &str, value: &str| {
        let template = template("<field name=\"F\"/>");
        let data = datasets(&format!("<F>{value}</F>"));
        let xfa = format!(
            "[(preamble) 5 0 R (template) 6 0 R (datasets) 7 0 R ({name}) 8 0 R (postamble) 9 0 R]"
        );
        let packets = [
            "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">",
            &template,
            &data,
            packet,
            "</xdp:xdp>",
        ];
        let document = hybrid_with_widgets(&xfa, &packets, &["F[0]"]);
        redacted(&document, &["form1[0].F[0]".to_owned()]).expect("the form states a resource")
    };
    let holds = |name: &str| Unclearable::OtherPacket {
        field: "form1[0].F[0]".to_owned(),
        packet: name.to_owned(),
    };
    let xfdf = "<xfdf><fields><field name=\"F\"><value>secret</value></field></fields></xfdf>";
    assert_eq!(reason(with("xfdf", xfdf, "secret")), holds("xfdf"));
    let xmp = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><x:d x:title=\"Of secret\"/></x:xmpmeta>";
    assert_eq!(reason(with("xmpmeta", xmp, "secret")), holds("xmpmeta"));
    assert!(texts(with("xmpmeta", xmp, "other")).contains("<F></F>"));
    let pdf = "<pdf><document><chunk>JVBERi0=</chunk></document></pdf>";
    assert_eq!(
        reason(with("pdf", pdf, "secret")),
        Unclearable::Unsearched {
            packet: "pdf".to_owned()
        }
    );
    // An option of the processor is no trace of a field that holds the same digit.
    let config = "<config><present><copies>1</copies></present></config>";
    assert!(texts(with("config", config, "1")).contains("<F></F>"));
}

/// The stream form holds its packets as the children of one element, and is searched the same.
#[test]
fn a_value_in_another_packet_of_the_stream_form_sends_the_resource_whole() {
    let whole = |xfdf: &str| {
        let text = format!(
            "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">{}{}{xfdf}</xdp:xdp>",
            template("<field name=\"F\"/>"),
            datasets("<F>secret</F>")
        );
        let document = hybrid_with_widgets("5 0 R", &[&text], &["F[0]"]);
        redacted(&document, &["form1[0].F[0]".to_owned()]).expect("the form states a resource")
    };
    assert_eq!(
        reason(whole("<xfdf><value>secret</value></xfdf>")),
        Unclearable::OtherPacket {
            field: "form1[0].F[0]".to_owned(),
            packet: "xfdf".to_owned()
        }
    );
    assert!(texts(whole("<xfdf><value>other</value></xfdf>")).contains("<F></F>"));
}
