Status: complete
Given: 2026-12-18, in conversation — transcribed by the round
Owes: make `proto` transparent for prototype references (`use` and `usehref` SOM resolution in `crates/xfa-form/src/template/prototype/by_som.rs`, leaving layout targets and scripts unchanged) and record the spec-silence reading in an ADR (acting round)

> Q2533: agreed but find out if this is a known issue, and evaluate if we should post an issue (similar to other such cases (see answers and the doc/adr folder)

Reading: adopts Q2533's recommendation — *"transparent for prototype references"* — treating `<proto>` as transparent when resolving a `use` or `usehref` SOM expression (while keeping it opaque for layout targets and scripts), recorded as a reading where XFA 3.3 is silent on `proto` and SOM together rather than derived from page 96.

Known-issue check & upstream-issue evaluation (2026-12-18):
- **Known issue:** Not logged in `pdf-association/pdf-issues` (`doc/errata/issues.jsonl` and `comments.jsonl` contain no issues on XFA `<proto>` transparency or `usehref` SOM resolution). In practice, Adobe Designer itself emits `usehref=".#som($template.#subform.designer__stylesheet.<Name>)"` and `use="..."` paths stepping over `<proto>` across real-world forms (as seen in the five census documents), showing that Adobe's own XFA processor passes through `<proto>` for prototype references despite page 96's general transparency rule.
- **Should we post an issue?** **No.** Under this repository's precedent (`A2010`, `A2080`, `A2083`, `A691`, `A1264`, `doc/upstream/README.md`), issues are filed on `pdf-association/pdf-issues` for ISO PDF standards, on `veraPDF/veraPDF-library` for ISO validator/corpus disagreements, or on active software dependencies. XFA 3.3 is an Adobe specification rather than an ISO standard, and XFA is deprecated in ISO 32000-2 (as `pdf-issues#797` explicitly noted when closing an XFA-related ticket as deprecated). There is no active upstream XFA specification tracker to act on this, so documenting the reading locally in an ADR is the right boundary.
