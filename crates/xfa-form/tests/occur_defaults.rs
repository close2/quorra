//! `occur`'s defaults on the one template XFA 3.3 itself prints where its two readings part: page
//! 338's Example 9.4, the dynamic purchase order.
//!
//! The text gives an absent `max` two values. Page 786 says it defaults to the `min`'s value, and
//! pages 263, 340, 341 and 357 build on that (Example 9.17's `<occur min="3"/>` makes three
//! instances); page 338's prose says the nameless subform around `DeliveryInstructions`, whose
//! `occur` states `min="0"` alone, a default maximum of one. ADR 3917 takes the majority,
//! so that subform's maximum is 0 and the optional section page 338 describes is never copied
//! into the Form DOM. These tests hold that outcome, so a change of reading is a visible test
//! change; ADR 7190 records what the two readings change and what they do not.

#![expect(
    clippy::expect_used,
    reason = "a test's own fixtures are well formed; a failure to read one is the test failing"
)]

use xfa_form::datasets::Datasets;
use xfa_form::merge::{FormDom, MergeOptions};
use xfa_form::template::Template;
use xfa_form::xml::parse;

/// Example 9.4's template with its decorative elements and ellipses left out, the
/// `DeliveryInstructions` subform's `occur` as `occur_of_the_optional_section` gives it.
fn example_9_4(occur_of_the_optional_section: &str) -> String {
    format!(
        "<template><subform name=\"PO\" layout=\"position\">\
         <pageSet><pageArea name=\"P\"/></pageSet>\
         <field name=\"Date\"/><field name=\"ReqNum\"/><field name=\"VendorCode\"/>\
         <field name=\"VendorName\"/><field name=\"VendorAddress\"/>\
         <subform layout=\"tb\">\
         <subform name=\"Detail\" layout=\"position\"><occur max=\"-1\"/>\
         <field name=\"Item\"/><field name=\"Qty\"/><field name=\"Desc\"/>\
         <field name=\"Units\"/><field name=\"UnitPrice\"/><field name=\"TotalPrice\"/>\
         </subform>\
         <subform layout=\"position\">\
         <field name=\"SubTotal\"/><field name=\"Tax\"/><field name=\"Total\"/>\
         </subform>\
         <subform layout=\"position\">{occur_of_the_optional_section}\
         <field name=\"DeliveryInstructions\"/></subform>\
         </subform></subform></template>"
    )
}

/// A purchase order whose data carries delivery instructions, the case the optional section
/// exists for.
const ORDER: &str = "<po><Date>01/01/04</Date><ReqNum>1</ReqNum><VendorCode>V</VendorCode>\
     <Detail><Item>A</Item><Qty>2</Qty></Detail>\
     <SubTotal>2</SubTotal><Tax>0</Tax><Total>2</Total>\
     <DeliveryInstructions>Leave at the back door</DeliveryInstructions></po>";

fn merged(template: &str, data: &str) -> (FormDom, String) {
    let template_tree = parse(template.as_bytes()).expect("the template is XML");
    let template = Template::read(&template_tree, 0);
    let text = format!(
        "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
         <xfa:data>{data}</xfa:data></xfa:datasets>"
    );
    let data_tree = parse(text.as_bytes()).expect("the data is XML");
    let datasets = Datasets::new(text, data_tree, 0);
    let form =
        FormDom::merge(&template, Some(&datasets), &MergeOptions::default()).expect("merges");
    let outline = form.outline(&template);
    (form, outline)
}

/// Whether the merge declined to make an instance of a nameless subform for its contents'
/// indirect matches (pages 346–347), the one construction that could bring the section in.
fn declined_the_section(form: &FormDom) -> bool {
    form.declined()
        .iter()
        .any(|d| d.container == "subform" && d.reason.contains("indirect matches"))
}

/// Page 338's `<occur min="0"/>` under ADR 3917's reading: `max` takes `min`'s 0 (page 786), so
/// the section is never instantiated and its field never binds the instructions the data holds,
/// though page 338 calls it optional with a maximum of one. Nothing is declined: under this
/// reading there is no further instance to make. The rest of the order merges.
#[test]
fn page_338s_optional_section_under_the_majority_reading() {
    let (form, outline) = merged(&example_9_4("<occur min=\"0\"/>"), ORDER);
    assert!(
        !outline.contains("DeliveryInstructions"),
        "no instance of the section, so no field:\n{outline}"
    );
    assert!(!declined_the_section(&form), "{:?}", form.declined());
    assert!(outline.contains("Detail[0] (Direct)"), "{outline}");
    assert!(outline.contains("Total[0] = \"2\""), "{outline}");
}

/// The same template with page 338's stated maximum written out, `<occur min="0" max="1"/>`.
/// The section is transparent to binding (page 193), so past its minimum of 0 an instance could
/// come only from its field's indirect match, which this merge declines out loud. The Form DOM
/// is therefore the same under both readings; what they change is whether that decline is owed.
#[test]
fn page_338s_section_with_its_maximum_written_is_declined_not_made() {
    let (form, outline) = merged(&example_9_4("<occur min=\"0\" max=\"1\"/>"), ORDER);
    assert!(!outline.contains("DeliveryInstructions"), "{outline}");
    assert!(declined_the_section(&form), "{:?}", form.declined());
}
