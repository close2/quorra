# 9701 — What was signed is read from the signed revision, and a change is ranked by what it changed

Status: accepted. Session 3210. Review 3201 findings T01, T02, T05, T06, T07, T08, T10. Clauses: ISO 32000-2 §7.5.6,
§12.7.4.1, §12.7.7, §12.8.1, §12.8.2.2.2.

## Context

The verifier read a signature's certification, lock, rights and reason from the current file, and fell back to the
signed revision where both compared. An update that wrote the signature dictionary again without `/Reference`, and
dropped `/Perms`, therefore took the certification off and the answer was *valid*. A changed object was ranked by the
update's own copy of it: a page's content stream rewritten with `/Type /DocTimeStamp`, or named by a filled field's
`/AP`, was carved out or permitted.

## Decision

**Where the two revisions cannot be compared, the answer says so and is not valid. What was signed is what the signed
revision says, and what an update changed is what that object was there.**

1. **The signer's statements are read from the signed prefix alone** (`revision::signed_revision`,
   `signature::as_stated_in`), whether or not it can be put beside the current file. Two dictionaries are one signature
   where the value and the bytes covered are the same. A later copy that says something else is said to be one.
2. **Bytes after the range that were not compared withhold the word for every signature**
   (`Later::NotCompared`, and `Later::NotExamined` where no transform is stated). A range over the whole file has none.
3. **A redefined object is ranked by its state in the signed revision and by every way that revision reaches it**
   (`revision/reach.rs`). What a page draws is never a field, an annotation, a signature or validation material; an
   appearance is one only where nothing but the fields or annotations that claim it reach it. The update's word decides
   alone only for an object it added and the signed revision never named.
4. **The trailer's `/Info` and `/Encrypt` are compared**, and a difference is an unclassified change: §7.5.6 has the
   added trailer repeat every entry. **`/ID` is not**, against the finding. §14.4 makes it say which file this is, not
   what the document holds. Its first half "shall not change when the PDF file is updated", and dozens of the corpora's signed files
   carry a second signature whose writer replaced both halves: ranking it would refuse those for their identifier alone.
5. **An instantiated page is its template**: content, filters, resources, boxes, rotation and unit, the signed kids in
   their order and each new one once.
6. **`/FT` is inherited where signatures are collected**, as Table 226 has it.

## Consequences

An approval signature on a file whose later update cannot be read no longer reads *valid*. That includes a file that
opens only with a user password: the signed prefix is opened with none. Carrying the key across needs an entry point in
`pdf-syntax` that is not there, and the answer names the reason. No fixture's or corpus signature's pinned answer moved.
An object stream an update adds is unclassified, as before.
