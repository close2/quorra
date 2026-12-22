# 9645 — A field's name is one field in every packet, or the resource goes whole

Session 3195. Status: **accepted**, built in `crates/pdf-model/src/xfa/redaction.rs` and `Template::leaves_out`. Context: review 3194's O01; XFA 3.3 pages 69–70, 96, 101 and 115.

A redaction finds a removed field in the `template`, the `form` packet and the data by one name, `form1[0].A[0]`. An index
counts same-named siblings, so the name is one field in two readings only where both hold the same siblings. The template
is read in the views the configuration's `relevant` lists; the saved `form` packet holds every view. With the first `A`
outside the view, `A[0]` emptied the first `A` of the `form` packet and left the second's value there, reported gone.

- **The rule.** Every reading of the name is asked for the same siblings, and where they differ the resource goes whole:
  part of the template outside the listed views; a step matching another number of nodes in the `form` packet than in the
  template; a step counting the instances of a subform that occurs more than once, which the template states once; and a
  `form` packet whose elements use prototypes.
- **Another instance.** A page area is laid out once a page, so `P[0].F[0]` and `P[1].F[0]` are one template field.
  Emptying the one's default would empty the kept one's, so the resource goes whole and both are named.
- **A nameless field** is named by its class (`#field[0]`, page 96), and a `form` packet holding one the path does not
  reach is refused as a named one is.
- **Rejected**: following the name in each packet under that packet's own views. The `form` packet does not say which
  views it was saved in, so the pairing would be a guess where §12.5.6.23 asks for "all traces".
- **Cost**: a form whose configuration lists a view that leaves anything out loses its XFA resource to any redaction of a
  field. The report says why.
