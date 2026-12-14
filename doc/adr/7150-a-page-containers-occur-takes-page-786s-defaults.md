# 7150 — A page container's `occur` takes page 786's defaults, and makes no form dynamic

Session 2868. Status: **accepted** and **built**. Finding 2318-X04. Context: XFA 3.3 pages 263, 298,
333, 786; ADRs 2380, 3917. Code: `crates/xfa-form/src/template.rs` (`Occur::absent`, `Occur::read`,
`Template::dynamic`).

## Context

`Occur::read` gave every container a subform's defaults: an absent `min` 1, an absent `max` the `min`.
Page 786 gives two classes others:

> If the enclosing container is  a subform element  or subformSet element the default is 1.  However if the enclosing container is  a pageArea element or a pageSet element the default is 0.

and, of `max`, which "defaults to the value of the min property", where no `min` is stated, "if the
enclosing container is a pageArea element or a pageSet element the default is -1". Page 298 says the
same of a page container with no `occur` at all: it "allows itself to replicate without limit".
`Template::dynamic` then applied page 333's test to every container, while page 333 decides it "at
the level of individual subforms" and adds subform sets. A static form whose `pageArea` spelled out
page 786's own default, `<occur max="-1"/>`, was called dynamic, and a save refused its XFA data.

## Decision

1. **Defaults by class.** A `pageArea` or `pageSet` with no `occur`, or with an `occur` stating no
   bound, has `min` 0 and no `max`. A stated `min` is still what an absent `max` takes, for every
   class, as page 786's first sentence says. Page 786 gives `initial` "no meaning" for a page container;
   it is left at `min`, and nothing reads it there. A subform's defaults are ADR 3917's, unchanged.
2. **Page 333 tests subforms.** `dynamic()` reads the `occur` of a `subform` alone, beside its
   `subformSet` test; page 263 says a page container's occurrence limits control how many times it is
   copied "into the Layout DOM during layout", which is pagination and not what page 333 tests.

## Consequences

- Tests: `xfa-form` `template::a_page_areas_occur_takes_page_786s_defaults`,
  `a_page_areas_occur_does_not_make_a_form_dynamic`.
- No layout changes and no Form DOM changes: the merge copies a page container once whatever its
  `occur` (`merge.rs`, `repeatable`), and the static layout lays the first `pageSet`'s first `pageArea`
  and reads no `occur`. What changes is the classification: a template whose only varying `occur` is a
  page container's is now static, so its save, submission tests, scripts and redaction go ahead where
  they refused. The audit's census found no corpus file of that shape.
