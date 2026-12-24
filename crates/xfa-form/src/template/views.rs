//! The views a template is read in (XFA 3.3 pages 69–70): an element whose `relevant` attribute
//! leaves the active views is "removed from the XFA Template DOM so that as far as the XFA
//! processor is concerned it and its content do not exist".
//!
//! Page 170 copies only the elements of the current view into the Template DOM and resolves
//! prototypes after, so the exclusion comes before the `prototype` module reads the packet: a
//! prototype outside the view is one no reference finds.
//!
//! **The steps of page 69 decide, not the table of page 70.** The table's rows for `-print` and
//! `-manager` exclude a container from views its attribute does not name (`-print` where the
//! configuration lists `manager`) and its `-print manager` row then includes one in the same view,
//! which no rule on single viewnames gives. The numbered steps are complete and agree with every
//! element's own `relevant` property, so a `-` excludes from the views it names and no other
//! (ADR 9580).

use std::borrow::Cow;
use std::collections::HashSet;

use crate::xml::{Element, Tree};

/// The template elements chapter 17 gives a `relevant` property; on any other it is an attribute
/// the schema does not know, which page 170 leaves out of the Template DOM.
const HOLDERS: [&str; 11] = [
    "area",
    "border",
    "contentArea",
    "draw",
    "exclGroup",
    "field",
    "pageArea",
    "pageSet",
    "subform",
    "subformSet",
    "value",
];

/// `tree` without the elements under `root` that are outside `views`, the views the configuration
/// lists: `tree` itself where it lists none (page 69's step 1) or none is outside. An element left
/// out keeps its index, held by no parent.
pub(super) fn included<'t>(tree: &'t Tree, root: usize, views: &[String]) -> Cow<'t, Tree> {
    let mut tree = Cow::Borrowed(tree);
    if views.is_empty() {
        return tree;
    }
    // Both lists are the packet's, as long as it likes, and each name of one asks among the other.
    let views: HashSet<&str> = views.iter().map(String::as_str).collect();
    let mut pending = vec![root];
    while let Some(at) = pending.pop() {
        let Some(element) = tree.get(at) else {
            continue;
        };
        let kept: Vec<usize> = element
            .children
            .iter()
            .copied()
            .filter(|&child| {
                tree.get(child)
                    .is_none_or(|child| is_included(child, &views))
            })
            .collect();
        if kept.len() != element.children.len()
            && let Some(element) = tree.to_mut().elements.get_mut(at)
        {
            element.children.clone_from(&kept);
        }
        pending.extend(kept);
    }
    tree
}

/// Page 69's steps 2 and 3: whether every viewname of the element's `relevant` holds, one with no
/// sign or a `+` naming a listed view and one with a `-` naming none.
fn is_included(element: &Element, views: &HashSet<&str>) -> bool {
    if !HOLDERS.contains(&element.local.as_str()) {
        return true;
    }
    element.attribute("relevant").is_none_or(|relevant| {
        relevant.split_whitespace().all(|name| {
            match name.strip_prefix('-') {
                Some(excluded) => !views.contains(excluded),
                // not a repair: chapter 17 has a viewname with no sign mean the same as one with `+`.
                None => views.contains(name.strip_prefix('+').unwrap_or(name)),
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::template::{Class, Template};
    use crate::xml::parse;

    /// The names of the fields `template` keeps where the configuration's `relevant` is `views`.
    fn kept(views: &str, template: &str) -> Vec<String> {
        let packet = format!(
            "<xdp><config><present><common><template><relevant>{views}</relevant></template>\
             </common></present></config><template>{template}</template></xdp>"
        );
        let tree = parse(packet.as_bytes()).expect("well formed");
        let root = tree.child(0, "template").expect("a template");
        let (template, _) = Template::read_in_views(&tree, root, Config::read(&tree).views());
        template
            .containers
            .iter()
            .filter(|container| container.class == Class::Field)
            .filter_map(|container| container.name.clone())
            .collect()
    }

    /// Page 69's steps, over page 70's eight attributes and five configurations: a view named and
    /// not listed excludes, one named with a `-` and listed excludes, and an empty list or an
    /// empty attribute includes. Chapter 17's `+` is the same as no sign.
    #[test]
    fn page_69s_steps_decide_which_containers_are_in_the_template() {
        let fields = "<subform><field name=\"print\" relevant=\"print\"/>\
                      <field name=\"manager\" relevant=\"+manager\"/>\
                      <field name=\"-print\" relevant=\"-print\"/>\
                      <field name=\"-manager\" relevant=\"-manager\"/>\
                      <field name=\"print -manager\" relevant=\"print -manager\"/>\
                      <field name=\"-print manager\" relevant=\"-print manager\"/>\
                      <field name=\"-print -manager\" relevant=\"-print -manager\"/>\
                      <field name=\"none\" relevant=\"\"/></subform>";
        assert_eq!(
            kept("print", fields),
            ["print", "-manager", "print -manager", "none"]
        );
        assert_eq!(
            kept("manager", fields),
            ["manager", "-print", "-print manager", "none"]
        );
        assert_eq!(kept("manager print", fields), ["print", "manager", "none"]);
        assert_eq!(
            kept("summary", fields),
            ["-print", "-manager", "-print -manager", "none"]
        );
        assert_eq!(kept(" ", fields).len(), 8);
    }

    /// "it and its content do not exist": what an excluded subform holds goes with it, and page
    /// 170 resolves prototypes after the exclusion, so a prototype outside the view gives its
    /// referrer nothing.
    #[test]
    fn an_excluded_container_takes_its_content_and_is_no_prototype() {
        let template = "<subform><subform relevant=\"-print\"><field name=\"within\"/></subform>\
                        <subform relevant=\"print\"><field name=\"beside\"/></subform>\
                        <proto><subform id=\"P\" relevant=\"screen\"><field name=\"given\"/>\
                        </subform></proto><subform use=\"#P\"/></subform>";
        assert_eq!(kept("print", template), ["beside"]);
        assert_eq!(kept("screen", template), ["within", "given", "given"]);
    }
}
