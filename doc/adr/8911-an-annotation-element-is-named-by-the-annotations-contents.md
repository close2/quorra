# 8911 — An annotation element is named by the annotation's `/Contents`, after its title and its field

Session 3089. Status: **accepted, built** (`viewer-core`'s `accessibility.rs` `finish`, `Readback::contents`;
`viewer/accessibility.rs` `annotation_contents`). Review 2325 finding Y08; ADRs 1394 (a `Form` element
is named by its field), 1405 (an element with no text is named by its `/T`).

## The decision

ISO 32000-2 §14.9.3:

> For annotation types that normally display text, the Contents entry of the annotation dictionary
> shall be used as the source for an alternate description. For annotation types that do not display
> text, a Contents entry may be included to specify an alternate description.

An element with no text of its own and no `/Alt` or `/E` is named, in order, by its Table 355 `/T`, by
the field of a widget it references (Table 226's `/TU`, else the qualified name), and then by the
`/Contents` of an annotation it references. The text is read as this view shows it: what a person
retyped into the annotation where they did, else the file's entry as a §7.9.2.2 text string. An empty
entry names nothing.

**After the title**, because Table 355's `/T` is stated on the element itself. **After the field**,
because §14.9.3 makes `/TU` what an interface identifies a field by, and a widget's `/Contents` is not
the field's name. **For every subtype**, not only those that display text: the clause's second sentence
lets any annotation state one as its description, so a `Link` element with no text of its own (an
icon link) is named by its `/Contents` too.

The order is a choice among names the clause ranks nowhere against each other. The ranking above keeps
the element's own statement first and the referenced object's second.
