# 9577 — Item tags, end tags and prefixes in rich text

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/rich_text/markup.rs`. Context: review 3173's S09,
S18 and S19; XFA 3.3 pages 1187, 1189 and 1217; ADR 3621.

- **An empty item keeps its tag.** The tag waited for the next paragraph, so an item holding nothing gave its number
  to the item after it. It is written in a paragraph of its own when the item ends or an item inside it begins.
- **An end tag that names another element, or none open, and an element never closed** are not well-formed XML. The
  text is still read, each end tag closing the innermost element, and the repair is noted as malformed markup.
- **A prefix is the namespace it is bound to**, in the scope that binds it. `xfa:` is bound where nothing binds it,
  because field values are fragments whose declaration stood on an element that is not kept. An element with no
  prefix is read as XHTML whatever the default namespace: a choice, since fragments often state none.
- **What is dropped is said**: text in an element of a prefix nothing declares, past the depth bound, or past the
  bound on pieces is named among what was not applied. Page 1187's own rule for markup the chapter does not name
  stays silent.
