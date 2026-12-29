# 11180 — A field an update left showing other words than its value is said

Status: accepted. Session 3478. Finding 3378-N01. Extends ADRs 10441 and 10469 from buttons to fields of words. Clauses: ISO 32000-2
§12.7.4.3, §12.7.5.3, §12.7.5.4, §12.8.2.2.2. Code: `crates/pdf-model/src/shown_value.rs`, `Comparison::fields_touched` in
`crates/pdf-signature/src/revision.rs`, `modifications` in `crates/viewer-core/src/notes.rs`.

## The question

Level 2 of a certification permits filling in a form, and filling in writes the value and the appearance beside it. Nothing ties the two
together in the file: an update may write `/V (100)` and an appearance that shows 900. Both changes are permitted, the signature is
whole, and the person reads 900. How is that found without accusing the many honest files whose appearances are drawn by programs of
every kind?

## Decision

1. **The words are read back from the appearance itself.** Each widget is drawn alone, as the page draws it, and its text is compared
   with what the field's value says: letters without white space, a ligature as the letters it joins, an accent apart from its letter,
   right-to-left text as its letters in any order. A list box is asked whether the items chosen are among those shown, and a
   combo box for the text its value is shown by.
2. **Only what the update made is said.** The fields asked are those the changed objects belong to. One that already differed in the
   signed revision is the signer's, who saw it.
3. **It is said and refuses nothing.** The signature's report names the field, its value and what it shows, for the first eight fields
   and a count of the rest. A field with a format action shows its value in another form on purpose, and the sentence says so.
4. **What is not known is not said.** A password is never asked. A widget whose text cannot be read, or whose turn comes after 1024
   widgets or a million operators, is counted as not compared.
5. **Each widget is asked by its own type.** Two fields may share a name, and one of them be a signature.

## What it does not find

Letters drawn as shapes or as a picture, and a font whose table of characters says another letter than it draws. The words a machine
reads are then the value's, and only an eye sees the others.

## Evidence

Over 1345 signed files, 481 widgets were asked: 480 show their value. The one other was a signature that shares its name with a text
field, which is decision 5; the count was not made again after it.

Test: `a_field_an_update_left_showing_other_words_than_its_value_is_said`.
