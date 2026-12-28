# 10717 — A certified form's data rest on the fields the form leads to

Status: accepted. Session 3447. Finding 3445-C01. Clauses: ISO 32000-2 §12.7.3 (Table 224), §12.7.4.1 (Table 226), §12.7.4.2, §12.7.5.2.4 (Table 230),
§12.7.5.4, §12.8.2.2.2 (Table 257), §K.2. Amends ADR 10602.

## Context

ADR 10602 makes a certified form's data packet again from the values its fields hold, and takes the update for filling in where the bytes are
the same. The values were read from every object an update wrote that looks like a field. A person who may only fill in could add an object
that no page shows and no form names, give it the name of a field and a value, and write a packet with that value. An XFA reader shows the
packet, the page shows the field, and the program said that a field had been filled in.

## Decision

1. The fields are those the form leads to: a walk from Table 224's `/Fields` down Table 226's `/Kids`. A kid without a `/T` is a widget of
   the field, not a field (§12.7.4.2).
2. A field is **in doubt** where the file says two things of it: two fields hold it, it names another parent than the one that holds it or
   none, or its name is no string. What is below a field in doubt is in doubt.
3. A value is the field's own or the nearest above it, and one that a widget states for itself counts for what that widget shows. Several
   fields of one name, and several widgets of one field, must say the same (§12.7.4.2 asks fields of one name for one type, one
   value and one default value).
4. A value is read by the field's type: a text string for text, an option for a choice, a state for a button. A button's state stands for the
   export value of the widgets that have it, in the order of `/Kids`, and only where the same widgets had it in the signed revision.
5. Where one data value is bound to two fields and one of them changed, both must say what the data say.
6. Where the value of a field that an update changed is in doubt, or an update changed a value of a field outside the form, nothing is made
   again and the packet is reported as an unranked change. Doubt always ends there: a wrong report costs a person a look, a wrong silence
   costs them the certification.

## What was tried, and what the program said and says

| The update | Before | Now |
|---|---|---|
| a stray object with a field's name and another value, and data that say it | filling in | reported |
| a second field of the same name in the form with another value | filling in | reported |
| a field that never was in `/Fields`, with data of its value | filling in | reported |
| a field taken out of `/Fields` | reported | reported |
| a kid that names another parent than the one holding it | filling in | reported |
| a kid that names no parent | reported | reported |
| a widget with a `/V` of its own that differs from its field's | filling in | reported |
| two fields bound to one data value, one of them changed | filling in | reported |
| a button's state moved to another widget, so that its export value is another | filling in | reported |
| a text field whose value is a stream or a name | filling in, the value passed over | reported |
| a value inherited from a parent the update wrote | reported | filling in |
| a radio button chosen, whose widgets stand in `/Kids` in another order than their object numbers | reported | filling in |
| a stray object beside the data of the form's own fields | reported | filling in, as it is beside any update |
| the value in an object stream | filling in | filling in; it is the field's value like any other |
| a widget whose `/AP` draws another text than `/V` says | not told | not told |

The last row is the same with and without data. This comparison reads no text out of an appearance, and an appearance written with a value is
filling in at `/P` 2. What a producer may draw there has no rule to be held to, since §12.7.4.3 leaves the layout to whoever writes it.

## Not chosen

*Reading fields through the pages' widgets as well.* The program's own save does find a field that `/Fields` omits. An interactive form's fields
are what `/Fields` leads to, and a certifier who left one out did not offer it for filling in.

## Consequences

Tests: `crates/pdf-model/tests/xfa_certified_form.rs` holds every row but the last.

Two saves this program makes itself are now reported: the value of a field that `/Fields` omits, and one of two fields that share a data value,
since the save leaves the other field's `/V` as it was. The second is a fault of the save (§K.2 asks for consistent values), and the report is right.
A choice moved between two options with the same label, after data exist, is reported as well.
