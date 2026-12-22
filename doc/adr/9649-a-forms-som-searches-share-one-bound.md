# 9649 — A form's SOM searches share one bound

Session 3195. Status: **accepted**, built in `crates/xfa-form/src/template/som/names.rs`, `som.rs`, `template/prototype/by_som.rs`, `layout.rs`. Context: review 3173's S05; principle 3.

One SOM expression visited at most `MAX_VISITS` nodes, and nothing held the expressions of a form together: calculations,
kept widgets, break targets and prototype references are each as many as the file writes, so the work was a product.

- **One lookup for many questions.** `Names` answers for one template, keeps each holder's children by name once they are
  listed, and spends from one count, `MAX_LISTED`. The calculation, the validation, the activation and the redaction each
  make one for the form.
- **What happens past it** is said by each: `FormError::OutOfNames` for a script, `Unclearable::TooManyNames` for a
  redaction, whose resource then goes whole; a prototype reference and a layout target are declined for the bound as an
  expression too long is.
- **Siblings.** The layout's break, leader and trailer targets share `MAX_SEARCHED` a layout. A packet's prototype
  references share `MAX_REFERENCED`, and the answer of a search is kept for every level it passed, so twenty thousand
  siblings writing one `use` search their parent once.
- **A counted test** holds each: the visits spent, never a clock.
