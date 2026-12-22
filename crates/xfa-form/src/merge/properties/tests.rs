//! Step 5's rules, each expected value XFA 3.3's own: a worked example, or a rule's sentence
//! applied to the smallest template and data that exercise it, each under its page.

use super::super::{Data, FormDom, Matched, Merge};
use super::{
    BY_CONNECTION, BoundItems, DOT_DOT, ILLEGAL_TARGET, IN_THE_FORM, ITEMS_GRAMMAR,
    MAX_PROPERTY_COPIES, MEMBER_WITHOUT_VALUE, NO_TARGET, NO_VALUE_REF, NOT_ITS_OWN, NOT_ONE_VALUE,
    PAST_THE_BUDGET, Property,
};
use crate::config::Records;
use crate::datasets::Datasets;
use crate::template::Template;
use crate::xml::parse;

/// Merges the template `template` (a root subform and what it holds) with `data` (the inside of
/// `xfa:data`) as one XDP document, so that the config's defaults stand: page 891's `adjustData`
/// `1`, step 4 before step 5.
fn merged(template: &str, data: &str) -> (Template, FormDom) {
    let xdp = format!(
        "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template>{template}</template>\
         <xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
         <xfa:data>{data}</xfa:data></xfa:datasets></xdp:xdp>"
    );
    let tree = parse(xdp.as_bytes()).expect("well formed");
    let root = tree.first("template").expect("a template");
    let template = Template::read(&tree, root);
    let form = FormDom::from_xdp(xdp.as_bytes()).expect("merges");
    (template, form)
}

/// The Form DOM node of the container named `name`, the first.
fn node(template: &Template, form: &FormDom, name: &str) -> usize {
    (0..form.len())
        .find(|&at| {
            form.node(at)
                .and_then(|n| template.get(n.template))
                .and_then(|c| c.name.as_deref())
                == Some(name)
        })
        .unwrap_or_else(|| panic!("{name} is in the Form DOM"))
}

fn copies(template: &Template, form: &FormDom, name: &str) -> Vec<(String, String)> {
    let at = node(template, form, name);
    form.node(at)
        .expect("a node")
        .properties
        .iter()
        .map(|Property { target, value }| (target.clone(), value.clone()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|&(a, b)| (a.to_owned(), b.to_owned()))
        .collect()
}

fn declined(form: &FormDom) -> Vec<&str> {
    form.declined().iter().map(|d| d.reason.as_str()).collect()
}

/// Page 211, Example 4.70: each `setProperty` copies the data value its `ref` names into its
/// parent's `target`, in document order.
#[test]
fn example_4_70_copies_data_into_a_fields_properties() {
    let (template, form) = merged(
        "<subform name=\"Main\"><field name=\"LastName\">\
         <setProperty ref=\"$data.Main.Style.NameFont\" target=\"font.typeface\"/>\
         <setProperty ref=\"$data.Main.Style.NameSize\" target=\"font.size\"/>\
         <setProperty ref=\"$data.Main.Help.LastName\" target=\"assist.toolTip\"/>\
         </field></subform>",
        "<Main><LastName>Brown</LastName><Style><NameFont>Myriad Pro</NameFont>\
         <NameSize>14pt</NameSize></Style><Help><LastName>Family name</LastName></Help></Main>",
    );
    assert_eq!(
        copies(&template, &form, "LastName"),
        pairs(&[
            ("font.typeface", "Myriad Pro"),
            ("font.size", "14pt"),
            ("assist.toolTip", "Family name"),
        ])
    );
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 212: "setProperty processing is a templating process, not a binding process" — the data
/// value copied stays free for the field that binds it by name, and the copying field's own value
/// is its binding's.
#[test]
fn page_212_a_copy_binds_nothing() {
    let (template, form) = merged(
        "<subform name=\"Main\"><field name=\"Y\">\
         <setProperty ref=\"$data.Main.X\" target=\"assist.toolTip\"/></field>\
         <field name=\"X\"/></subform>",
        "<Main><Y>why</Y><X>ex</X></Main>",
    );
    assert_eq!(
        copies(&template, &form, "Y"),
        pairs(&[("assist.toolTip", "ex")])
    );
    let y = form.node(node(&template, &form, "Y")).expect("Y");
    assert_eq!(y.value, Some("why"));
    let x = form.node(node(&template, &form, "X")).expect("X");
    assert_eq!((x.matched, x.value), (Some(Matched::Direct), Some("ex")));
}

/// Page 211: the target is mandatory, may not be `setProperty` or `bindItems` or below either,
/// and is a property of the parent itself, never of an object the parent contains
/// (`#field.rotate`) — each declined by name, nothing copied.
#[test]
fn page_211_a_target_that_is_not_the_parents_own_is_declined() {
    let (template, form) = merged(
        "<subform name=\"Main\">\
         <setProperty ref=\"$data.Main.Val\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"setProperty.ref\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"bindItems\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"#field.rotate\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"Inner.font.size\"/>\
         <field name=\"Inner\"/></subform>",
        "<Main><Val>1</Val></Main>",
    );
    assert_eq!(copies(&template, &form, "Main"), pairs(&[]));
    assert_eq!(declined(&form), [NO_TARGET, ILLEGAL_TARGET, NOT_ITS_OWN]);
}

/// Page 211: `relevant`, `use` and `usehref` are processed early and a bind-related property has
/// no effect on the current merge, so a copy into either changes nothing, and is legal.
#[test]
fn page_211_early_and_bind_related_targets_have_no_effect() {
    let (template, form) = merged(
        "<subform name=\"Main\"><field name=\"F\">\
         <setProperty ref=\"$data.Main.Val\" target=\"relevant\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"use\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"name\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"bind.match\"/>\
         <setProperty ref=\"$data.Main.Val\" target=\"occur.max\"/>\
         </field></subform>",
        "<Main><Val>2</Val></Main>",
    );
    assert_eq!(copies(&template, &form, "F"), pairs(&[]));
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 211: the `ref` may not use `..`; with no `connection` it is evaluated in the context of
/// its container, a Form DOM node, which this merge does not resolve in; a `connection` names a
/// web service's data. Each is declined by name; a qualified `ref`, `$record`'s among them, is
/// followed.
#[test]
fn page_211_a_ref_outside_the_data_is_declined_by_name() {
    let (template, form) = merged(
        "<subform name=\"Main\"><field name=\"F\">\
         <setProperty ref=\"$data..Val\" target=\"assist.toolTip\"/>\
         <setProperty ref=\"Val\" target=\"caption.value.text\"/>\
         <setProperty ref=\"$form.Main.F\" target=\"border.presence\"/>\
         <setProperty ref=\"body.Val\" connection=\"queryDatabase\" target=\"font.size\"/>\
         <setProperty ref=\"$record.Val\" target=\"font.typeface\"/>\
         <setProperty ref=\"!data.Main.Val\" target=\"assist.speak\"/>\
         </field></subform>",
        "<Main><Val>3</Val></Main>",
    );
    assert_eq!(
        copies(&template, &form, "F"),
        pairs(&[("font.typeface", "3"), ("assist.speak", "3")])
    );
    assert_eq!(declined(&form), [DOT_DOT, IN_THE_FORM, BY_CONNECTION]);
}

/// Page 210: "a particular data value node" is copied — a data group, or several nodes, is
/// declined by name; a `ref` naming nothing leaves the property the template's (ADR 7549).
#[test]
fn page_210_one_data_value_is_copied_or_nothing() {
    let (template, form) = merged(
        "<subform name=\"Main\"><field name=\"F\">\
         <setProperty ref=\"$data.Main.G\" target=\"assist.toolTip\"/>\
         <setProperty ref=\"$data.Main.Val[*]\" target=\"font.typeface\"/>\
         <setProperty ref=\"$data.Main.Absent\" target=\"font.size\"/>\
         <setProperty ref=\"$data.Main.Val[1]\" target=\"assist.speak\"/>\
         </field></subform>",
        "<Main><G><W>4</W></G><Val>5</Val><Val>6</Val></Main>",
    );
    assert_eq!(
        copies(&template, &form, "F"),
        pairs(&[("assist.speak", "6")])
    );
    assert_eq!(declined(&form), [NOT_ONE_VALUE]);
}

/// Pages 210–211: step 5 follows step 4, so a data value re-normalisation made (page 210's
/// example: B made holding its field's default `PQ`) is there to copy; an attribute is a data
/// value (page 202) and is copied too.
#[test]
fn page_210_step_5_reads_the_data_step_4_left() {
    let (template, form) = merged(
        "<subform name=\"A\"><field name=\"B\"><value><text>PQ</text></value></field>\
         <field name=\"C\"><setProperty ref=\"$data.A.B\" target=\"assist.toolTip\"/>\
         <setProperty ref=\"$data.A.C.lang\" target=\"locale\"/></field></subform>",
        "<A><C lang=\"de_DE\">XY</C></A>",
    );
    assert_eq!(
        copies(&template, &form, "C"),
        pairs(&[("assist.toolTip", "PQ"), ("locale", "de_DE")])
    );
}

/// Page 211: a draw may hold `setProperty`, and its `value` is its proper target; the copy is
/// kept for each Form DOM node the draw is placed in.
#[test]
fn page_211_a_draws_value_is_copied_where_it_is_placed() {
    let (template, form) = merged(
        "<subform name=\"Main\"><subform name=\"Row\"><occur max=\"2\"/>\
         <draw name=\"Heading\"><setProperty ref=\"$data.Main.Title\" target=\"value\"/></draw>\
         <field name=\"N\"/></subform></subform>",
        "<Main><Title>Totals</Title><Row><N>1</N></Row><Row><N>2</N></Row></Main>",
    );
    let rows: Vec<usize> = (0..form.len())
        .filter(|&at| {
            form.node(at)
                .and_then(|n| template.get(n.template))
                .and_then(|c| c.name.as_deref())
                == Some("Row")
        })
        .collect();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            form.draw_properties(row, 0),
            [Property {
                target: "value".to_owned(),
                value: "Totals".to_owned()
            }]
        );
    }
}

const CARDS: &str = "<ccs><cc uiname=\"Visa\" token=\"VISA\"/>\
     <cc uiname=\"Mastercard\" token=\"MC\"/>\
     <cc uiname=\"American Express\" token=\"AMEX\"/></ccs>";

fn items(template: &Template, form: &FormDom, name: &str) -> Option<BoundItems> {
    form.node(node(template, form, name))
        .expect("a node")
        .items
        .cloned()
}

/// Pages 212–213, Example 4.71: each member of the set `ref` names makes an item, its value from
/// `valueRef` and its label from `labelRef`; the field's own value is bound as before (`MC`).
#[test]
fn example_4_71_bind_items_fills_a_choice_list() {
    let (template, form) = merged(
        "<subform name=\"main\"><field name=\"CardName\">\
         <bindItems ref=\"$data.main.ccs.cc[*]\" labelRef=\"uiname\" valueRef=\"token\"/>\
         <ui><choiceList/></ui></field></subform>",
        &format!("<main>{CARDS}<CardName>MC</CardName></main>"),
    );
    assert_eq!(
        items(&template, &form, "CardName"),
        Some(BoundItems {
            values: vec!["VISA".into(), "MC".into(), "AMEX".into()],
            labels: vec![
                "Visa".into(),
                "Mastercard".into(),
                "American Express".into()
            ],
        })
    );
    let field = form
        .node(node(&template, &form, "CardName"))
        .expect("field");
    assert_eq!(field.value, Some("MC"));
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 212: "If there is no labelRef attribute then the value strings are also used as labels";
/// the old contents of `items` are lost; and with no `connection` the `ref` is evaluated in the
/// context of the data node bound to the field (a multiple-selection list binds a data group).
#[test]
fn page_212_a_relative_ref_without_label_ref_labels_by_value() {
    let (template, form) = merged(
        "<subform name=\"main\"><field name=\"ccs\">\
         <bindItems ref=\"cc[*]\" valueRef=\"token\"/>\
         <items><text>Old</text></items>\
         <ui><choiceList open=\"multiSelect\"/></ui></field></subform>",
        &format!("<main>{CARDS}</main>"),
    );
    let tokens: Vec<String> = vec!["VISA".into(), "MC".into(), "AMEX".into()];
    assert_eq!(
        items(&template, &form, "ccs"),
        Some(BoundItems {
            values: tokens.clone(),
            labels: tokens,
        })
    );
}

/// Page 176: data copied into the Form DOM is converted "into canonical format" by the bind
/// picture, an item's value as the field's own, so that the two are one text where the data is.
#[test]
fn page_176s_bind_picture_reads_the_values_of_bound_items() {
    let (template, form) = merged(
        "<subform name=\"main\"><field name=\"day\">\
         <bindItems ref=\"$data.main.days.d[*]\" valueRef=\"on\"/>\
         <bind><picture>date{DD/MM/YYYY}</picture></bind>\
         <ui><choiceList/></ui></field></subform>",
        "<main><days><d><on>24/12/2004</on></d><d><on>25/12/2004</on></d><d><on>soon</on></d>\
         </days><day>25/12/2004</day></main>",
    );
    let days: Vec<String> = ["2004-12-24", "2004-12-25", "soon"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(
        items(&template, &form, "day"),
        Some(BoundItems {
            values: days.clone(),
            labels: days,
        })
    );
    let field = form.node(node(&template, &form, "day")).expect("field");
    assert_eq!(field.value, Some("2004-12-25"));
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 212: the property "is ignored unless the field has a suitable user interface" — a text
/// field's `bindItems` makes no items and is not declined.
#[test]
fn page_212_bind_items_is_ignored_without_a_suitable_ui() {
    let (template, form) = merged(
        "<subform name=\"main\"><field name=\"CardName\">\
         <bindItems ref=\"$data.main.ccs.cc[*]\" valueRef=\"token\"/>\
         <ui><textEdit/></ui></field></subform>",
        &format!("<main>{CARDS}</main>"),
    );
    assert_eq!(items(&template, &form, "CardName"), None);
    assert!(form.declined().is_empty(), "{:?}", form.declined());
}

/// Page 212: `valueRef` is mandatory; `valueRef` and `labelRef` may contain `..`, which this
/// merge does not follow; a member with no value its `valueRef` names makes no item. Each is
/// declined by name, the first two leaving the template's items.
#[test]
fn page_212_a_binding_this_merge_cannot_make_is_declined_by_name() {
    let (template, form) = merged(
        "<subform name=\"main\">\
         <field name=\"A\"><bindItems ref=\"$data.main.ccs.cc[*]\"/><ui><choiceList/></ui></field>\
         <field name=\"B\"><bindItems ref=\"$data.main.ccs.cc[*]\" valueRef=\"..token\"/>\
         <ui><choiceList/></ui></field>\
         <field name=\"C\"><bindItems ref=\"$data.main.ccs.cc[*]\" valueRef=\"uiname\" \
         labelRef=\"token\"/><ui><choiceList/></ui></field></subform>",
        "<main><ccs><cc uiname=\"Visa\" token=\"VISA\"/><cc token=\"MC\"/></ccs></main>",
    );
    assert_eq!(items(&template, &form, "A"), None);
    assert_eq!(items(&template, &form, "B"), None);
    assert_eq!(
        items(&template, &form, "C"),
        Some(BoundItems {
            values: vec!["Visa".into()],
            labels: vec!["VISA".into()],
        })
    );
    assert_eq!(
        declined(&form),
        [NO_VALUE_REF, ITEMS_GRAMMAR, MEMBER_WITHOUT_VALUE]
    );
}

/// Principle 3: past [`MAX_PROPERTY_COPIES`] step 5 copies nothing more and says so; a merge two
/// short of the bound reads one field's three `setProperty` children no further.
#[test]
fn copies_past_the_budget_are_named_and_not_made() {
    let tree = parse(
        b"<template><subform name=\"Main\"><field name=\"F\">\
          <setProperty ref=\"$data.Main.Val\" target=\"font.typeface\"/>\
          <setProperty ref=\"$data.Main.Val\" target=\"font.size\"/>\
          <setProperty ref=\"$data.Main.Val\" target=\"assist.toolTip\"/>\
          </field></subform></template>",
    )
    .expect("well formed");
    let template = Template::read(&tree, 0);
    let text = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                <xfa:data><Main><Val>7</Val></Main></xfa:data></xfa:datasets>";
    let datasets = Datasets::new(text.to_owned(), parse(text.as_bytes()).expect("XML"), 0);
    let root = datasets.data().expect("xfa:data");
    let data = Data::new(datasets.tree(), root, &Records::default());
    let mut merge = Merge::new(&template, data);
    merge.copies = MAX_PROPERTY_COPIES - 2;
    let form = merge.run().expect("merges");
    assert_eq!(copies(&template, &form, "F"), pairs(&[]));
    assert_eq!(declined(&form), [PAST_THE_BUDGET]);
}
