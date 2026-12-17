//! The properties chapter 17 gives each node a SOM expression can stand on: its attributes and
//! the elements it may hold at most once, which page 97 makes reachable by "the same syntax as
//! elements" and page 98 ranks below an explicitly named child.
//!
//! The lists are the "Properties:" blocks of chapter 17's syntax summaries, at the page each
//! comment names. A subform's `pageSet` is left out: it is a container of its own, matched by
//! name or by `#pageSet`. The scripting properties a host adds (`rawValue`, `isNull`, …) are
//! not here: page 98 holds "It is beyond the scope of this specification to describe the
//! properties possessed by different nodes in different DOMs", so a step naming one is one the
//! template holds nothing for. `parent` is page 103's and is read where a step is followed.

/// Each class's properties, by its class name ([`super::Tree::class`]).
const PROPERTIES: [(&str, &[&str]); 9] = [
    // Page 841.
    (
        "subform",
        &[
            "access",
            "allowMacro",
            "anchorType",
            "assist",
            "bind",
            "bookend",
            "border",
            "break",
            "calculate",
            "colSpan",
            "columnWidths",
            "desc",
            "extras",
            "h",
            "hAlign",
            "id",
            "keep",
            "layout",
            "locale",
            "margin",
            "maxH",
            "maxW",
            "mergeMode",
            "minH",
            "minW",
            "name",
            "occur",
            "overflow",
            "para",
            "presence",
            "relevant",
            "restoreState",
            "scope",
            "traversal",
            "use",
            "usehref",
            "validate",
            "variables",
            "w",
            "x",
            "y",
        ],
    ),
    // Page 851.
    (
        "subformSet",
        &[
            "bookend", "break", "desc", "extras", "id", "name", "occur", "overflow", "relation",
            "relevant", "use", "usehref",
        ],
    ),
    // Page 726.
    (
        "field",
        &[
            "access",
            "accessKey",
            "anchorType",
            "assist",
            "bind",
            "border",
            "calculate",
            "caption",
            "colSpan",
            "desc",
            "extras",
            "font",
            "format",
            "h",
            "hAlign",
            "id",
            "keep",
            "locale",
            "margin",
            "maxH",
            "maxW",
            "minH",
            "minW",
            "name",
            "para",
            "presence",
            "relevant",
            "rotate",
            "traversal",
            "ui",
            "use",
            "usehref",
            "validate",
            "value",
            "w",
            "x",
            "y",
        ],
    ),
    // Page 714.
    (
        "exclGroup",
        &[
            "access",
            "accessKey",
            "anchorType",
            "assist",
            "bind",
            "border",
            "calculate",
            "caption",
            "colSpan",
            "desc",
            "extras",
            "h",
            "hAlign",
            "id",
            "layout",
            "margin",
            "maxH",
            "maxW",
            "minH",
            "minW",
            "name",
            "para",
            "presence",
            "relevant",
            "traversal",
            "use",
            "usehref",
            "validate",
            "w",
            "x",
            "y",
        ],
    ),
    // Page 606.
    (
        "area",
        &[
            "colSpan", "desc", "extras", "id", "name", "relevant", "use", "usehref", "x", "y",
        ],
    ),
    // Page 797.
    (
        "pageSet",
        &[
            "duplexImposition",
            "extras",
            "id",
            "name",
            "occur",
            "relation",
            "relevant",
            "use",
            "usehref",
        ],
    ),
    // Page 793.
    (
        "pageArea",
        &[
            "blankOrNotBlank",
            "desc",
            "extras",
            "id",
            "initialNumber",
            "medium",
            "name",
            "numbered",
            "occur",
            "oddOrEven",
            "pagePosition",
            "relevant",
            "use",
            "usehref",
        ],
    ),
    // Page 680.
    (
        "draw",
        &[
            "anchorType",
            "assist",
            "border",
            "caption",
            "colSpan",
            "desc",
            "extras",
            "font",
            "h",
            "hAlign",
            "id",
            "keep",
            "locale",
            "margin",
            "maxH",
            "maxW",
            "minH",
            "minW",
            "name",
            "para",
            "presence",
            "relevant",
            "rotate",
            "traversal",
            "ui",
            "use",
            "usehref",
            "value",
            "w",
            "x",
            "y",
        ],
    ),
    // Page 661.
    (
        "contentArea",
        &[
            "desc", "extras", "h", "id", "name", "relevant", "use", "usehref", "w", "x", "y",
        ],
    ),
];

/// Whether `name` is a property chapter 17 gives a node of the class `class`.
pub(super) fn is_property(class: &str, name: &str) -> bool {
    PROPERTIES
        .iter()
        .find(|&&(own, _)| own == class)
        .is_some_and(|&(_, names)| names.contains(&name))
}
