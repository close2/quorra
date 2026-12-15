//! Part 1's table, list and table of contents elements, placed and filled as ISO 32000-1:2008,
//! 14.8.4 describes them (ADR 4642).
//!
//! ISO 14289-1 section 7.1 asks that all real content be tagged as ISO 32000-1:2008, 14.8 defines,
//! section 7.5 that table headers be tagged by its Table 337, and section 7.6 that lists be tagged
//! by its section 14.8.4.3.3 and Table 336, each list item an `LI`. The three tables describe
//! each element by what it is a part of and what it is made of, and this module reads every such
//! description that is stated without a "should":
//!
//! - **tables** (14.8.4.3.4, whose opening sentence makes Table 337's types the ones to organise a
//!   table with): a `Table` holds either one or more `TR`, or an optional `THead` followed by one
//!   or more `TBody` and an optional `TFoot` — one of each optional group at most, never the two
//!   forms mixed — and may hold one `Caption` as its first or last child; `THead`, `TBody` and
//!   `TFoot` are groups of rows inside a `Table` and hold `TR` alone; a `TR` is a row of a table or
//!   of a row group and holds `TH` and `TD` alone; `TH` and `TD` are cells of a `TR`;
//! - **lists** (Table 336): an `LI` is a member of an `L` and holds `Lbl` and `LBody` alone; an
//!   `LBody` is the content of an `LI`. What an `L` holds — an optional `Caption` then one or more
//!   `LI` — is a "should" in the table's own words, so it is not a requirement and is not read;
//! - **tables of contents** (Table 333): a `TOC` is made up of `TOCI` and nested `TOC` and nothing
//!   else, the table naming no `Caption` among them; a `TOCI` is a member of a `TOC` and its
//!   children are `Lbl`, `Reference`, `NonStruct`, `P` and `TOC`;
//! - **grouping elements and the root** (14.8.4.2, ADR 4886): "Grouping elements shall be used
//!   solely to group other structure elements; they are not directly associated with content
//!   items", so a type of Table 333 that holds a marked-content sequence or an object reference as
//!   its own child is reported; and the structure tree root "shall have only one child in its K
//!   (kids) array".
//!
//! Nothing beyond these is read, and that is ISO 32000-1's own word: 14.8.4.3.5 says "Tagged PDF
//! does not enforce any strict rules regarding the order and nesting of elements using the
//! standard structure types", so no containment table binds part 1 (ADR 4886).
//!
//! A type is read after §14.8.6.2's role mapping. The children read are structure elements: the
//! tables state their children as structure types, which a content item does not have, and an
//! element whose type maps to no standard one is section 7.1's role-map breach, not one of these,
//! so it is neither a child to judge nor a parent to judge by. `THead` before `TBody` is read from
//! "followed by"; where a `TFoot` stands among the `TBody` the table's sentence does not fix, and
//! it is not read. `NonStruct` is an element like any other here: Table 333 lists it as a `TOCI`
//! child by name, which a type the tables could see through would not need.

use crate::structure::{Child, StandardType, Tree};
use pdf_syntax::Document;

use super::Unmet;
use crate::tolerance::{Evidence, Tolerance};

/// An element's place in the walk: its type, and the types of the element children seen so far.
struct Open {
    /// `None` where the type maps to no standard one.
    role: Option<StandardType>,
    /// Each element child's type, in order.
    children: Vec<Option<StandardType>>,
}

/// Every breach this module's reading finds in part 1's structure tree, each kind once.
pub(super) fn nesting(document: &Document, unmet: &mut Vec<Unmet>) {
    let Some(tree) = Tree::of(document) else {
        return;
    };
    let mut open: Vec<Open> = Vec::new();
    let mut top_level = 0_usize;
    for (depth, child) in tree.walk(document).items {
        while open.len() > depth {
            if let Some(done) = open.pop() {
                children(&done, unmet);
            }
        }
        if depth == 0 {
            top_level = top_level.saturating_add(1);
        }
        let Child::Element(element) = child else {
            if let Some(name) = open
                .last()
                .and_then(|parent| parent.role.as_ref())
                .and_then(grouping)
            {
                breach(name, HOLDS_CONTENT, unmet);
            }
            continue;
        };
        let role = tree.standard_role(document, &element);
        match open.last_mut() {
            Some(parent) => {
                if let (Some(role), Some(of)) = (&role, &parent.role) {
                    placed(role, Some(of), unmet);
                }
                parent.children.push(role.clone());
            }
            None => {
                if let Some(role) = &role {
                    placed(role, None, unmet);
                }
            }
        }
        open.push(Open {
            role,
            children: Vec::new(),
        });
    }
    while let Some(done) = open.pop() {
        children(&done, unmet);
    }
    if top_level > 1 {
        breach("StructTreeRoot", NOT_ONE_TOP_LEVEL, unmet);
    }
}

/// What a grouping element that holds a content item breaches: ISO 32000-1:2008, 14.8.4.2.
pub(super) const HOLDS_CONTENT: &str =
    "holds a content item, though a grouping element groups structure elements alone";

/// The ecosystem's tolerance of the [`HOLDS_CONTENT`] arm's finding where the grouping element is
/// `element`: `Caption` and `BlockQuote` alone (ADR 7598).
///
/// **The finding stands.** Part 1 binds ISO 32000-1:2008 by edition, and `doc/questions/A2083`
/// keeps ADR 4886's reading of its Table 333 as printed; what this adds is that the rest of the PDF
/// world presents the content all the same, which is evidence about the ecosystem and never a
/// reading of the part (ADR 7509).
pub(super) fn tolerance(element: &str, breach: &str) -> Option<&'static Tolerance> {
    if breach != HOLDS_CONTENT {
        return None;
    }
    match element {
        "Caption" => Some(&CAPTION_HOLDING_CONTENT),
        "BlockQuote" => Some(&BLOCKQUOTE_HOLDING_CONTENT),
        _ => None,
    }
}

/// What assistive technology does with either element's own content, as recorded.
const PRESENTED: Evidence = Evidence::AssistiveTechnology(
    "presents a Caption's or a BlockQuote's content held directly, as the feedback on \
     pdf-association/pdf-issues#873 states (doc/questions/A2355's amendment)",
);

/// veraPDF's part in both: its PDF/UA-1 profile reads no such rule.
const VERAPDF: Evidence = Evidence::Validator {
    name: "veraPDF",
    because: "its PDF/UA-1 profile has no rule on a grouping element's own content (ADR 4886, \
              doc/questions/Q2083)",
};

/// A part 1 `Caption` holding a content item directly.
const CAPTION_HOLDING_CONTENT: Tolerance = Tolerance {
    tolerated: "a Caption holding a content item directly, which ISO 32000-1:2008 14.8.4.2 forbids \
                a grouping element of its Table 333",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 14.8.4.8.4, Table 372: a Caption's category is Grouping or Block \
             (PDF 2.0)",
        ),
        PRESENTED,
        VERAPDF,
    ],
    argued_in: "ADR 7598",
};

/// A part 1 `BlockQuote` holding a content item directly.
const BLOCKQUOTE_HOLDING_CONTENT: Tolerance = Tolerance {
    tolerated: "a BlockQuote holding a content item directly, which ISO 32000-1:2008 14.8.4.2 \
                forbids a grouping element of its Table 333",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 14.8.4.4, Table 365: BlockQuote is not among the grouping types, and \
             Annex M keeps it in the PDF 1.7 namespace alone (PDF 2.0)",
        ),
        PRESENTED,
        VERAPDF,
    ],
    argued_in: "ADR 7598",
};

/// What a structure tree root with more than one child breaches: ISO 32000-1:2008, 14.8.4.2. A
/// root with none is not reported: Table 322 makes its `/K` optional, so an empty tree is one the
/// base standard admits (ADR 4886).
pub(super) const NOT_ONE_TOP_LEVEL: &str = "has more than one top-level element";

/// The type's name where ISO 32000-1:2008 Table 333 makes it a grouping element; `None` for every
/// other type.
fn grouping(role: &StandardType) -> Option<&'static str> {
    use StandardType as T;
    Some(match role {
        T::Document => "Document",
        T::Part => "Part",
        T::Article => "Art",
        T::Section => "Sect",
        T::Division => "Div",
        T::BlockQuote => "BlockQuote",
        T::Caption => "Caption",
        T::TableOfContents => "TOC",
        T::TableOfContentsItem => "TOCI",
        T::Index => "Index",
        T::NonStructural => "NonStruct",
        T::Private => "Private",
        _ => return None,
    })
}

/// Records `breach` of `element` once.
fn breach(element: &'static str, breach: &'static str, unmet: &mut Vec<Unmet>) {
    let found = Unmet::Nesting { element, breach };
    if !unmet.contains(&found) {
        unmet.push(found);
    }
}

/// The parent rules: `parent` is `None` for the structure tree root.
fn placed(role: &StandardType, parent: Option<&StandardType>, unmet: &mut Vec<Unmet>) {
    use StandardType as T;
    let (element, within, allowed): (&'static str, &'static str, &[StandardType]) = match role {
        T::TableRow => (
            "TR",
            "is not inside a Table, THead, TBody or TFoot",
            &[T::Table, T::TableHead, T::TableBody, T::TableFoot],
        ),
        T::TableHead => ("THead", "is not a child of a Table", &[T::Table]),
        T::TableBody => ("TBody", "is not a child of a Table", &[T::Table]),
        T::TableFoot => ("TFoot", "is not a child of a Table", &[T::Table]),
        T::TableHeader => ("TH", "is not a child of a TR", &[T::TableRow]),
        T::TableData => ("TD", "is not a child of a TR", &[T::TableRow]),
        T::ListItem => ("LI", "is not a child of an L", &[T::List]),
        T::ListItemBody => ("LBody", "is not a child of an LI", &[T::ListItem]),
        T::TableOfContentsItem => ("TOCI", "is not a child of a TOC", &[T::TableOfContents]),
        _ => return,
    };
    if !parent.is_some_and(|parent| allowed.contains(parent)) {
        breach(element, within, unmet);
    }
}

/// The children rules, read once an element's last child has been seen.
fn children(done: &Open, unmet: &mut Vec<Unmet>) {
    use StandardType as T;
    let Some(role) = &done.role else {
        return;
    };
    // A child whose type maps to no standard one is judged by its own rule, not by these.
    let known: Vec<&StandardType> = done.children.iter().flatten().collect();
    let only = |element: &'static str, what: &'static str, allowed: &[StandardType]| {
        known
            .iter()
            .any(|child| !allowed.contains(child))
            .then_some((element, what))
    };
    let found = match role {
        T::Table => table(&known),
        T::TableRow => only(
            "TR",
            "holds a child that is not a TH or a TD",
            &[T::TableHeader, T::TableData],
        ),
        T::TableHead => only("THead", "holds a child that is not a TR", &[T::TableRow]),
        T::TableBody => only("TBody", "holds a child that is not a TR", &[T::TableRow]),
        T::TableFoot => only("TFoot", "holds a child that is not a TR", &[T::TableRow]),
        T::ListItem => only(
            "LI",
            "holds a child that is not an Lbl or an LBody",
            &[T::Label, T::ListItemBody],
        ),
        T::TableOfContents => only(
            "TOC",
            "holds a child that is not a TOC or a TOCI",
            &[T::TableOfContents, T::TableOfContentsItem],
        ),
        T::TableOfContentsItem => only(
            "TOCI",
            "holds a child that is not an Lbl, a Reference, a NonStruct, a P or a TOC",
            &[
                T::Label,
                T::Reference,
                T::NonStructural,
                T::Paragraph,
                T::TableOfContents,
            ],
        ),
        _ => None,
    };
    if let Some((element, what)) = found {
        breach(element, what, unmet);
    }
}

/// Table 337's `Table`: one `Caption` at most, first or last; and between, one or more `TR`, or
/// an optional `THead`, one or more `TBody` and an optional `TFoot`.
fn table(known: &[&StandardType]) -> Option<(&'static str, &'static str)> {
    use StandardType as T;
    let captions = known.iter().filter(|child| ***child == T::Caption).count();
    if captions > 1 {
        return Some(("Table", "holds more than one Caption"));
    }
    let mut rows = known.to_vec();
    if captions == 1 {
        if rows.first().is_some_and(|child| **child == T::Caption) {
            rows.remove(0);
        } else if rows.last().is_some_and(|child| **child == T::Caption) {
            rows.pop();
        } else {
            return Some((
                "Table",
                "holds a Caption that is neither its first nor its last child",
            ));
        }
    }
    let count = |of: &StandardType| rows.iter().filter(|child| **child == of).count();
    let (row, head, body, foot) = (
        count(&T::TableRow),
        count(&T::TableHead),
        count(&T::TableBody),
        count(&T::TableFoot),
    );
    if row
        .saturating_add(head)
        .saturating_add(body)
        .saturating_add(foot)
        != rows.len()
    {
        return Some((
            "Table",
            "holds a child that is not a TR, a THead, a TBody, a TFoot or a Caption",
        ));
    }
    if row > 0 && head.saturating_add(body).saturating_add(foot) > 0 {
        return Some(("Table", "holds both rows and row groups"));
    }
    if head > 1 {
        return Some(("Table", "holds more than one THead"));
    }
    if foot > 1 {
        return Some(("Table", "holds more than one TFoot"));
    }
    if row == 0 && body == 0 {
        return Some(("Table", "holds no TR and no TBody"));
    }
    let at = |of: &StandardType| rows.iter().position(|child| *child == of);
    if at(&T::TableHead).is_some_and(|head| at(&T::TableBody).is_some_and(|body| body < head)) {
        return Some(("Table", "holds a THead after a TBody"));
    }
    None
}
