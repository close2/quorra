# Q2533 — Does a prototype reference's SOM expression see through a `proto`?

Source: round 3032; ADR 8461; `crates/xfa-form/src/template/prototype/by_som.rs`.
Status: **open** — answered when `A2533-does-a-prototype-references-som-expression-see-through-a-proto.md` exists beside this file.

## What the round found

Adobe Designer writes a form's styles as prototypes inside a `proto` of the root subform and names each by a SOM
expression that steps over the `proto`:

```xml
<subform name="topmostSubform"> … <proto><subform name="designer__stylesheet"><draw name="a_Para_Bold" …/>…
<draw usehref=".#som($template.#subform.designer__stylesheet.a_Para_Bold)" …/>
<hyphenation use="designer__defaultHyphenation.para.hyphenation"/>   <!-- the field is in Kug101's proto -->
```

XFA 3.3 states how the expression is read, and by its words it names nothing:

- page 227: a `usehref`'s expression "is resolved in the context of the root XFA node, xfa"; page 360: "the using object
  supplies the context" (the `use`);
- page 96: "Transparency is limited to nameable objects in the Form and Template DOMs." The `proto` element has no
  attributes at all (page 809), so it is not nameable, and is no transparent node; page 97 reaches it by its tag, as
  `$template.topmostSubform.proto[1].designer__stylesheet` would.

So `$template.#subform.designer__stylesheet` matches no child of `topmostSubform`, page 226's "successful reference" does
not occur, and the draws would be set in application defaults (Courier, no width: round 3030 drew this and it ran off
the page). Nothing in chapters 3 or 6 says a `proto` is passed through, and nothing says it is not other than page 96's
sentence; page 225 says only that a `proto` member "plays no part in the form except when it is referenced".

In the linked census, three documents are held by this alone — `xfa_bug1716816` and `xfa_bug1721600` (39 references
each), `xfa_issue13633` (one) — and two more name their styles the same way (`xfa_issue13611`, 7;
`xfa_candidate_petitions`, 8; each also held by something else).

## What the tree does meanwhile

Reads page 96 as written: a `proto` is opaque. An expression that names its element only through one is resolved a second
time with every `proto` transparent, purely to say so, and the reference is not followed, with the reason "names an
element only through a `proto`, which page 96 makes no transparent node (doc/questions/Q2533)". The page is held back
(ADR 8447), so the producer's own drawing is shown.

## The ask

**Opaque** — keep page 96's reading; these forms stay held. Or **transparent for prototype references** — a
`proto` is passed through as though it were a nameless subform when a `use` or `usehref` expression is resolved (only
there: a layout target or a script still cannot see into one). The second is one line (`Run::name`'s `proto` arm) and a
change of this file's reason; it would be recorded as a reading where the specification is silent on `proto` and SOM
together, not as derived from page 96.

Recommendation: **transparent for prototype references**. Page 96's sentence is about nameless containers a script should
not have to name; page 225 puts prototypes in a `proto` precisely to be referenced, and Designer, whose forms are most of
those that use prototypes, writes every such expression over the `proto` (this is evidence about what the forms mean,
never the definition of the reading).
