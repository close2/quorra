# 9158 — `util.printd` reads an XFA picture clause through the form's own writer

Session 3120. Status: **accepted, built** (`xfa-form`'s `picture::format_untyped`; `pdf-model`'s
`aform::print_xfa_picture` and `Refusal::XfaPicture`, `XfaPictureUnwritten`, `XfaYear`; `pdf-script`'s
`engine::bridge::print_date`; tests `pdf-script` `tests/members.rs`
`printd_reads_an_xfa_picture_clause` and
`printd_refuses_an_unwritable_xfa_picture_and_a_value_that_is_no_date_by_name`). Review 2483's J08.
Context: ADRs 1615, 2434, 2545; `doc/scope-ratifications.md` § JavaScript; A286.

## The question

`util.printd(cFormat, oDate, bXFAPicture)` refused its third argument because "Annex K permits a
processor not to implement XFA". That stopped being true of this tree: `xfa-form` reads and writes
XFA 3.3's picture clauses (chapter 26, ADR 2434), and `pdf-model` already depends on it. So the
refusal gave a reason about the tree that no longer holds, for a call Adobe's reference documents
with examples.

## The decision

- **The picture is in scope.** The JavaScript exclusion keeps out "XFA under Annex K" — the XFA
  form's own script model, the `xfa` object and `dynamicXFAForm`. `printd`'s XFA picture is none of
  that: it writes a string from a date the script holds, and it reaches nothing of any form. It is
  `util`'s library, as `printd`'s own picture language is. The two `surface.rs` rows now give the
  exclusion as their reason, in place of Annex K's permission.
- **One writer.** `print_xfa_picture` turns the moment into XFA's canonical date-time,
  `YYYY-MM-DDTHH:MM:SS` with no zone. `xfa-form`'s `format_untyped` then writes it, and that is the
  writer a form's `format` picture uses. Chapter 25's `Format` has a date clause write the date and
  a time clause the time. No template states a value type, so the category is inferred from the
  symbols (page 1157). The locale is page 153's: the configuration's, else `en_US`.
- **No `localeSet`, and what that refuses is named.** The script realm holds no XFA packet, so the
  picture is written against an empty `LocaleSet`. A symbol whose output is one of the locale's
  names (a month or day name, a meridiem, an era) is refused with `xfa-form`'s own sentence, and so
  is every symbol that reader does not read. Locale-free symbols are written. A year outside
  0–9999 is refused, because XFA's canonical year has four digits. A numbered format is written as
  before whatever the third argument says, since it is not a picture.

## Cost

Three refusal variants and one public function in each of two crates. The reference's own example,
`date(fr){DD MMMM, YYYY}`, is refused because it asks for French month names. Reaching the
document's `localeSet` from the realm would answer it, through the form realm (ADR 2545), which
carries a form's packets. Until then the refusal says which name was missing.
