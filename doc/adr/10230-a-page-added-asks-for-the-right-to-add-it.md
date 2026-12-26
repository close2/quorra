# 10230 — A page added asks for the right to add it

Sessions 3331 and 3333. Status: **accepted**. Extends ADR 2995. Context: ISO 32000-2 §12.8.2.3 (Table 258),
§12.7.7, §12.7.8.3.3; ADRs 0159, 2995, 6110, 10082; findings 3329-C07 and 3332-C05.
Code: `crates/pdf-model/src/view/writing.rs` (`ViewState::operations`, `withdrawn_usage_rights`).
Test: `crates/pdf-model/tests/forms_data.rs`.

## The problem

§12.8.2.3 says that a processor that modifies a file "in excess of the rights that are granted by
that signature, should remove that signature prior to writing the newly modified PDF". The save
asked for the rights to fill in, to save, and to change annotations. A save that adds pages asked
for nothing more, left the signature standing, and this program's own reading of the file then said
that its rights had been exceeded.

## The decision

- **A page added asks for `/Form` `SpawnTemplate`**, which "\[p]ermits new pages to be instantiated
  from named page templates". That is what an import does, and Table 258 does not ask which file the
  template was in.
- **A page that holds a widget asks for `/Form` `Add` as well**, which "\[p]ermits the user to add
  form fields to the document". The saved form has fields it did not have, a copy's as much as a
  brought one's. Taking the first right to include the second was considered: the table names both
  and says of neither that it includes the other, and where a right is in doubt the signature is
  withdrawn rather than left over a file nobody signed.
- **A page that holds any other annotation asks for `/Annots` `Create`**, once for all of them: a
  link or a note on the page is an annotation the file did not have, and this program's own reading
  of the saved file counts it as one made.

## Consequences

- A producer who grants `SpawnTemplate` for a template with fields and does not grant `Add` finds
  the signature withdrawn. The file is saved as it would have been; what it loses is a statement no
  processor but the producer's own acts on.
- Where Table 258's `/P` is false, "any possible restriction may be ignored", and nothing changes.
