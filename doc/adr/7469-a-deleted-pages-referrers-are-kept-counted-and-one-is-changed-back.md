# 7469 — A deleted page's referrers are kept, counted, and one is changed back

Session 2908, an audit round. Status: **accepted**. Rows: §12.3.2.2 and §12.5.6.5 (`implemented`,
unchanged). Context: review 2335's J07; RFC 0002 section 6.1; `doc/questions/A1227`; ADR 4023.

## What held

`update`'s `DeletePage` and `ReplacePage` free the page object (§7.5.6), and every Link `/Dest`,
outline item, named destination and `/OpenAction` that named it became §7.3.10's null with one
warning, that the page's bytes stay in the file. A field whose every widget was on the page stayed
in `/AcroForm /Fields` with its value and no widget. Both held on main as filed.

## Three answers, and the clauses that choose

- **Removing.** An outline item is Table 151's `/Title` as well as a destination; taking it out
  rebuilds the producer's `/Prev`, `/Next` and `/Count` chain to lose a heading a person can still
  read. A link annotation is a mark on a page that stays. Nothing in §12.3.2, §12.3.3 or §12.5.6.5
  asks for either to go.
- **Retargeting.** No clause names a page a destination should move to. A neighbour is a view no
  producer specified, which is an invented mark in all but name.
- **Keeping and reporting.** §7.3.10: "An indirect reference to an undefined object shall not be
  considered an error by a PDF processor; it shall be treated as a reference to the null object."
  The null is legitimate, every reader is told how to read it, and it is what `pages --delete`
  writes for the same page. RFC 0002 section 6.1 owes the warning.

Keeping and reporting is the answer, with **one clause-driven exception**. Table 176's `/PA` is "A
URI action ... formerly associated with this annotation", kept "so that it can be changed back in
case the target page for the go-to action is subsequently deleted". That is this case, named. A
link whose destination named the deleted page and that keeps a URI action there is given it back
as `/A`, `/Dest` removed (the table forbids `/Dest` beside `/A`). The action is the producer's.

## The decision

`pdf_transform::update::referrers` reads the document before the update frees the page: the
destinations of annotations on the pages that stay (`/Dest`, or a go-to `/A`'s `/D`), the outline
walked with a cycle guard, §12.3.2.4's two homes for named destinations (a referrer by name counts
through them), and `/OpenAction`. One warning counts them by kind and names the named destinations.
A second says how many links got their URI action back. A link written directly into `/Annots` is
not an object an update can replace by itself, so it is counted with the nulls and the warning says
so. A third warning names each field whose every widget was on the page, found with the walk
`merge` prunes with (`FormSubset`): fields the pages that stay leave behind and the page alone keeps.

**Pruning those fields is not done here.** A1227's rule is what a rewrite applies. An update
replacing no field would have to rewrite `/Fields` and every ancestor's `/Kids`, a change to the
document's form beyond the edit asked for. The fields are named instead. This is a deliberate
difference from `pages --delete`, and the cost is a field with no widget left in the file, said.
