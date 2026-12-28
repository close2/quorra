# 10834 — A form is built on the page, from the lines that are already there

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.5.6.19, §12.7.3, §12.7.4.2, §12.7.4.3, §12.7.5, §14.9.3. Uses 10833.

## Context

**Elsewhere.** *Prepare a form*: the program makes fields where it sees lines and boxes, over the whole file [A-form]; Tungsten calls it *Form Typer*
[T-fields]; a bar with the kinds, a click on the page, a name; a list of all fields on the side; a dialogue for one field. *Create multiple copies*,
down and across, with a preview [A-fields]. PDF-XChange also has date, picture and bar code fields and needs its larger licence [X-forms]. Nitro and
Foxit much the same [N-fields] [F-manual].

**How it goes wrong.** *A copy with the same name fills in by itself*, which is a feature for a name at the top of each page and a riddle for a row of
figures. A field called *Text17* is read aloud as that. The form looks finished and prints badly, as text does not stand on its line.

**Better in a specialised tool.** Makers of forms for the web: one designs and tries in the same view.

**Ours.** Fields are filled, their looks made for every kind (`crates/pdf-model/src/variable_text.rs`), names, export values and limits kept to. None
is made. A recogniser of lines and boxes: none.

## Decision

1. ***Build a form*** in the Form heading. Fields show their names. The bar has text, tick, one of several, choice, date, button, signature. **A
   switch *Try it*** fills as a reader would, and back; what was tried is thrown away.
2. **A click on a drawn line or box** makes a field that fits it: the text on the line, a tick in the box. A click elsewhere takes the size used last.
   That is recognition, but where one points, one at a time and right.
3. **Name and what is read aloud** come from the words to the left or above, shown for change: *First name*. One entry for both unless one opens
   *more*.
4. ***Propose fields for this page*** does 2 for all lines as pale fields with ticks. Not run unasked.
5. **Copies**: Alt and drag; *Row of these…* down and across, with the picture on the page, named *Amount.1* to *Amount.12*. A copy gets a **new**
   name; *same value as* is a tick that says what it does.
6. **The bar of a field**: needed, how it looks, one line or more, how many signs, kind of value (number, date, address), who may see. The other
   settings of the clauses in a list with a search box, no tabs.
7. The list of fields is the Things panel's filter. Fields take part in 10833 whole.
8. Written with appearances and without `/NeedAppearances`.

**Systems.** None.

**Beneath.** A builder for each of seven kinds; one for the look is there. **Size:** 6 rounds, 2 for 2 and 4.

**Scope.** A field is an annotation with a dictionary. "No layout engine" is not touched. The sentence says "a field filled"; *a field added* would
have to be said.

**Left to the owner.** That word, and whether building forms is what this program is for; signing 3460 needs the signature field in any case.

**In charge.** This ADR for building a form, found fields among it: *Propose fields for this page* is the maps' *Find the fields*. ADR 10960 keeps
typing on a form without fields.

## Not chosen

*Turning a whole document into a form on opening the tool*, as Acrobat does [A-form]: a wrong field on page 40 is found by whoever fills it. *XFA*:
excluded.
