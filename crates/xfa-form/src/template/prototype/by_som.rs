//! A prototype reference written as a SOM expression (XFA 3.3 pages 226–227): a `use` that does
//! not start with `#`, and a `usehref` whose fragment is `som(expression)`, each resolved over the
//! template packet as it is written.
//!
//! **The context.** Page 227 resolves a `usehref`'s expression "in the context of the root XFA
//! node, xfa", whose child `template` is the packet; page 360 says of SOM expressions in general
//! that "the using object supplies the context" of a prototype reference, which is the only
//! context the chapter gives a `use`. So a `use` is read as a script's expression would be from
//! the element that makes it: unqualified, by page 114's search from it; `$`, from it.
//!
//! **The tree.** Every element of the packet is a node, and chapter 3 names them. A nameable
//! element ([`NAMEABLE`]: those whose chapter 17 syntax states a `name` attribute) is named by its
//! `name` (page 93), a `traverse` by its `operation` (page 94); an element that is not nameable
//! is reached by its tag, "the same syntax as elements" (page 97, `$config.present.copies`). A
//! nameable element left unnamed is transparent, its children taken as its parent's (page 94),
//! and so are an `area` and a `variables` whatever they state (pages 95–96). `#class` matches
//! among an element's own children (page 96). A `proto` is not nameable, and "Transparency is
//! limited to nameable objects in the Form and Template DOMs" (page 96): its members are reached
//! by a step naming the `proto` (`$template.root.proto.font`), never as its subform's own
//! children. Where an expression names an element only through a `proto`, the reason says so
//! ([`THROUGH_PROTO`], `doc/questions/Q2533`).
//!
//! **Indexes.** An unstated index is `[0]` in a qualified expression (page 119). In an
//! unqualified one pages 115–119 infer it from the using element's own full name; this resolver
//! does not, and declines a name matching several there, where page 226 asks the reference for
//! "a single element". `[*]`, predicates, `..` and relative indexes are declined as the layout's
//! resolver declines them (`super::super::som`), and the same bounds hold: [`MAX_EXPRESSION`]
//! bytes, [`MAX_STEPS`] steps, [`MAX_VISITS`] nodes visited.
//!
//! [`MAX_EXPRESSION`]: super::super::som::MAX_EXPRESSION
//! [`MAX_STEPS`]: super::super::som::MAX_STEPS

use super::super::som::{Construct, Index, MAX_VISITS, Start, Step, Unresolved, parse};
use crate::xml::Tree;

/// The template elements chapter 17 gives a `name` attribute, each the subject of a syntax
/// summary stating `name="cdata"` (pages 590–896): the elements chapter 3 calls nameable.
const NAMEABLE: [&str; 30] = [
    "area",
    "boolean",
    "certificate",
    "contentArea",
    "date",
    "dateTime",
    "decimal",
    "draw",
    "event",
    "exData",
    "exObject",
    "exclGroup",
    "extras",
    "field",
    "filter",
    "float",
    "image",
    "integer",
    "items",
    "manifest",
    "oid",
    "pageArea",
    "pageSet",
    "reason",
    "script",
    "subform",
    "subformSet",
    "subjectDN",
    "text",
    "time",
];

/// The reason a reference is not followed where it names an element only through a `proto`.
pub(super) const THROUGH_PROTO: &str = "the SOM expression names an element only through a \
     `proto`, which page 96 makes no transparent node (doc/questions/Q2533)";

/// Where a reference's expression is resolved from.
#[derive(Debug, Clone, Copy)]
pub(super) enum Context {
    /// A `usehref`'s: the root XFA node, `xfa` (page 227).
    Xfa,
    /// A `use`'s: the using element (page 360).
    Using(usize),
}

/// The packet as chapter 3's grammar reads it, for one resolution.
pub(super) struct Packet<'t> {
    tree: &'t Tree,
    /// The `template` element.
    root: usize,
    /// Each element's parent.
    parents: Vec<Option<usize>>,
}

impl<'t> Packet<'t> {
    pub(super) fn new(tree: &'t Tree, root: usize) -> Self {
        Self {
            tree,
            root,
            parents: tree.parents(),
        }
    }

    /// The element `expression` names from `context`; else `None` where it names no element,
    /// read as written and with every `proto` passed through, or why it is not followed. An
    /// expression naming nothing as written is resolved again with every `proto` transparent, so
    /// that one reaching its element only through a `proto` is said as such ([`THROUGH_PROTO`]).
    pub(super) fn resolve(
        &self,
        context: Context,
        expression: &str,
    ) -> Result<usize, Option<&'static str>> {
        match self.resolve_with(context, expression, false) {
            Ok(found) => Ok(found),
            Err(Unresolved::Nothing) => match self.resolve_with(context, expression, true) {
                Err(Unresolved::Nothing) => Err(None),
                // Through a `proto` it names one, or a construction declined there: either way
                // the form may state what the reference would inherit.
                Ok(_) | Err(Unresolved::Declined(_)) => Err(Some(THROUGH_PROTO)),
            },
            Err(Unresolved::Declined(construct)) => Err(Some(crate::som_declined!(
                construct,
                "the SOM expression uses ",
                ", which this reader does not follow for a prototype"
            ))),
        }
    }

    fn resolve_with(
        &self,
        context: Context,
        expression: &str,
        proto_transparent: bool,
    ) -> Result<usize, Unresolved> {
        let (start, steps) = parse(expression)?;
        let mut run = Run {
            packet: self,
            proto_transparent,
            visits: MAX_VISITS,
        };
        match (start, context) {
            // The Form DOM is made from the template after its prototypes are resolved (page
            // 225), and page 226 asks for an element "located in the template packet".
            (Start::Top { instances: true }, _) => Err(Unresolved::Declined(Construct::AnotherDom)),
            (Start::Top { instances: false }, _) => run.walk(self.root, &steps, true),
            // From `xfa`, whose children are the packets: the first step names `template`, or
            // another DOM.
            (Start::Here | Start::Scope, Context::Xfa) => {
                let Some((first, rest)) = steps.split_first() else {
                    return Err(Unresolved::Nothing);
                };
                if first.name != "template"
                    || !matches!(first.index, Index::Unstated | Index::At(0))
                {
                    return Err(Unresolved::Declined(Construct::AnotherDom));
                }
                run.walk(self.root, rest, true)
            }
            (Start::Here, Context::Using(at)) => run.walk(at, &steps, true),
            (Start::Scope, Context::Using(at)) => run.scope(at, &steps),
        }
    }
}

/// One resolution's walk over a [`Packet`].
struct Run<'p, 't> {
    packet: &'p Packet<'t>,
    /// Whether a `proto` is passed through as a transparent node: only to say why an expression
    /// names nothing ([`THROUGH_PROTO`]).
    proto_transparent: bool,
    /// The visits left (principle 3).
    visits: usize,
}

impl Run<'_, '_> {
    fn spend(&mut self) -> Result<(), Unresolved> {
        self.visits = self
            .visits
            .checked_sub(1)
            .ok_or(Unresolved::Declined(Construct::Bound))?;
        Ok(())
    }

    /// Page 114's search for an unqualified expression from the using element `at`: its
    /// children, then each ancestor's children up to the template's, the first level where the
    /// first step matches deciding; a later step that matches nothing fails the whole.
    fn scope(&mut self, at: usize, steps: &[Step<'_>]) -> Result<usize, Unresolved> {
        let Some((first, rest)) = steps.split_first() else {
            return Err(Unresolved::Nothing);
        };
        let mut level = Some(at);
        while let Some(here) = level {
            let found = self.matching(here, *first)?;
            if !found.is_empty() {
                let next = choose(&found, first.index, false)?;
                return self.walk(next, rest, false);
            }
            if here == self.packet.root {
                break;
            }
            level = self.packet.parents.get(here).copied().flatten();
        }
        Err(Unresolved::Nothing)
    }

    /// `steps` followed down from `at`, each naming a child of the last.
    fn walk(
        &mut self,
        mut at: usize,
        steps: &[Step<'_>],
        qualified: bool,
    ) -> Result<usize, Unresolved> {
        for &step in steps {
            let found = self.matching(at, step)?;
            if found.is_empty() && !step.class && step.name == "parent" {
                // Page 103: `parent` climbs one level; above the template is `xfa`, no element
                // of the packet.
                if at == self.packet.root {
                    return Err(Unresolved::Nothing);
                }
                at = self
                    .packet
                    .parents
                    .get(at)
                    .copied()
                    .flatten()
                    .ok_or(Unresolved::Nothing)?;
                continue;
            }
            at = choose(&found, step.index, qualified)?;
        }
        Ok(at)
    }

    /// The children of `parent` that `step` matches, in document order.
    fn matching(&mut self, parent: usize, step: Step<'_>) -> Result<Vec<usize>, Unresolved> {
        let tree = self.packet.tree;
        let children = tree
            .get(parent)
            .map_or_default(|element| element.children.clone());
        let mut found = Vec::new();
        if step.class {
            for child in children {
                self.spend()?;
                if tree
                    .get(child)
                    .is_some_and(|element| element.local == step.name)
                {
                    found.push(child);
                }
            }
            return Ok(found);
        }
        // An explicit stack, last child on top, so that a deep run of transparent elements costs
        // a vector and not the call stack.
        let mut pending: Vec<usize> = children.into_iter().rev().collect();
        while let Some(node) = pending.pop() {
            self.spend()?;
            let Some(element) = tree.get(node) else {
                continue;
            };
            match self.name(node) {
                Some(own) => {
                    if own == step.name {
                        found.push(node);
                    }
                }
                None => pending.extend(element.children.iter().rev()),
            }
        }
        Ok(found)
    }

    /// The name a step sees `node` by, `None` where it is transparent (pages 93–97).
    fn name(&self, node: usize) -> Option<&str> {
        let element = self.packet.tree.get(node)?;
        let local = element.local.as_str();
        match local {
            "area" | "variables" => None,
            "proto" if self.proto_transparent => None,
            // not a repair: page 94 names a `traverse` by its `operation`, whose absence is the
            //   property's default, `next`.
            "traverse" => Some(element.attribute("operation").unwrap_or("next")),
            _ if NAMEABLE.contains(&local) => {
                element.attribute("name").filter(|name| !name.is_empty())
            }
            _ => Some(local),
        }
    }
}

/// The one node of `found` that `index` selects.
fn choose(found: &[usize], index: Index, qualified: bool) -> Result<usize, Unresolved> {
    let at = match index {
        Index::Unstated if qualified || found.len() <= 1 => 0,
        Index::Unstated => return Err(Unresolved::Declined(Construct::InferredIndex)),
        Index::At(at) => at,
        Index::Relative { .. } => return Err(Unresolved::Declined(Construct::RelativeIndex)),
    };
    found.get(at).copied().ok_or(Unresolved::Nothing)
}

#[cfg(test)]
mod tests {
    //! Each expected answer is XFA 3.3's: pages 226–227 for the reference, chapter 3 for the
    //! expression, each case under its page.

    use super::super::{Unfollowed, resolve};
    use super::THROUGH_PROTO;
    use crate::xml::{Tree, parse};

    fn resolved(text: &str) -> (Tree, Vec<Unfollowed>) {
        let tree = parse(text.as_bytes()).expect("well formed");
        let out = resolve(&tree, 0);
        (out.tree.into_owned(), out.unfollowed)
    }

    /// The attribute `attribute` of the first child `child` of the first element named `name`.
    fn inherited(tree: &Tree, name: &str, child: &str, attribute: &str) -> Option<String> {
        let element = tree
            .elements
            .iter()
            .find(|element| element.attribute("name") == Some(name))?;
        element
            .children
            .iter()
            .filter_map(|&at| tree.get(at))
            .find(|element| element.local == child)?
            .attribute(attribute)
            .map(str::to_owned)
    }

    /// Page 227: `#som(expression)` with no URI, or with `.`, names this document, resolved from
    /// `xfa`; a qualified expression's unstated index is `[0]` (page 119), and a nameless subform
    /// is looked through (page 94).
    #[test]
    fn a_usehref_by_som_names_this_document() {
        for usehref in [
            "#som($template.top.styles.bold)",
            ".#som($template.#subform.styles.bold)",
            "#som(xfa.template.top.bold)",
        ] {
            let (tree, unfollowed) = resolved(&format!(
                "<template><subform name=\"top\"><subform><subform name=\"styles\"><draw \
                 name=\"bold\"><font weight=\"bold\"/></draw></subform></subform><draw name=\"d\" \
                 usehref=\"{usehref}\"/><subform name=\"bold\"/></subform></template>"
            ));
            let expected = (!usehref.contains("xfa.")).then(|| "bold".to_owned());
            assert_eq!(
                inherited(&tree, "d", "font", "weight"),
                expected,
                "{usehref}"
            );
            // `xfa.template.top.bold` names the subform, of another type than the draw.
            assert_eq!(
                unfollowed.len(),
                usize::from(usehref.contains("xfa.")),
                "{usehref}"
            );
        }
    }

    /// Page 96: a `proto` is not nameable, so it is no transparent node; page 97 reaches it by its
    /// tag. An expression over it names nothing as written, and is said as reaching its element
    /// only through a `proto` (Q2533).
    #[test]
    fn a_proto_is_reached_by_its_tag() {
        let text = |usehref: &str| {
            format!(
                "<template><subform name=\"top\"><proto/><proto><subform name=\"sheet\"><draw \
                 name=\"bold\"><font weight=\"bold\"/></draw></subform></proto><draw name=\"d\" \
                 usehref=\"{usehref}\"/></subform></template>"
            )
        };
        let (tree, unfollowed) = resolved(&text(".#som($template.#subform.proto[1].sheet.bold)"));
        assert_eq!(
            inherited(&tree, "d", "font", "weight").as_deref(),
            Some("bold")
        );
        assert!(unfollowed.is_empty(), "{unfollowed:?}");
        let (tree, unfollowed) = resolved(&text(".#som($template.#subform.sheet.bold)"));
        assert_eq!(inherited(&tree, "d", "font", "weight"), None);
        assert_eq!(
            unfollowed
                .iter()
                .map(|u| (u.reason, u.names_nothing))
                .collect::<Vec<_>>(),
            [(THROUGH_PROTO, false)]
        );
    }

    /// Page 360: "the using object supplies the context" of a `use`; page 114's search climbs from
    /// it, level by level, and an element that is not nameable is reached by its tag (page 97).
    #[test]
    fn a_use_by_som_is_searched_for_from_the_using_element() {
        let (tree, unfollowed) = resolved(
            "<template><subform name=\"top\"><field name=\"h\"><para><hyphenation \
             hyphenate=\"1\"/></para></field><subform name=\"s\"><draw name=\"d\"><para \
             marginLeft=\"1pt\"><hyphenation use=\"h.para.hyphenation\"/></para></draw>\
             </subform></subform></template>",
        );
        assert!(unfollowed.is_empty(), "{unfollowed:?}");
        let para = tree
            .elements
            .iter()
            .position(|element| element.attribute("marginLeft").is_some())
            .expect("the draw's para");
        let hyphenation = tree.child(para, "hyphenation").and_then(|at| tree.get(at));
        assert_eq!(
            hyphenation.and_then(|element| element.attribute("hyphenate")),
            Some("1")
        );
    }

    /// Pages 226 and 229: a reference into this document that names no element is no successful
    /// reference, and the element is left to the application's defaults, which the form
    /// specifies (ADR 8462); every other reason is not so.
    #[test]
    fn what_names_nothing_is_marked() {
        let (_, unfollowed) = resolved(
            "<template><subform name=\"top\"><field name=\"f\"/><field name=\"f\"/><draw \
             name=\"a\" use=\"missing.para\"/><draw name=\"b\" use=\"#missing\"/><draw name=\"c\" \
             use=\"f\"/><draw name=\"e\" usehref=\"other.xdp#som($template.top.f)\"/><draw \
             name=\"g\" use=\"$form.top.f\"/><draw name=\"h\" use=\"top..f\"/><draw name=\"i\" \
             use=\"$template.top.f\"/></subform></template>",
        );
        let marked: Vec<_> = unfollowed
            .iter()
            .map(|u| (u.reference.as_str(), u.names_nothing))
            .collect();
        assert_eq!(
            marked,
            [
                ("missing.para", true),
                ("#missing", true),
                // Two fields `f` and no index: page 115 would infer one, which is not followed.
                ("f", false),
                ("other.xdp#som($template.top.f)", false),
                ("$form.top.f", false),
                ("top..f", false),
                // `[0]` names the first field, of another type than the draw.
                ("$template.top.f", false),
            ]
        );
    }

    /// Page 229, Example 6.8, by SOM: a child naming its own parent is a loop, and is said.
    #[test]
    fn a_loop_by_som_is_said() {
        let (_, unfollowed) = resolved(
            "<template><subform name=\"top\"><subform name=\"c\"><subform name=\"n\" \
             use=\"$template.top.c\"/></subform></subform></template>",
        );
        assert!(
            unfollowed.iter().any(|u| u.reason.contains("loop")),
            "{unfollowed:?}"
        );
    }
}
