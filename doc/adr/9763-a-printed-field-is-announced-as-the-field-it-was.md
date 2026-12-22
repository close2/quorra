# 9763 — A printed field is announced as the field it was

Status: accepted. Answers review 3215's A07. Carries on ADR 2978 and departs from it on where `/Desc` goes.
Clause: ISO 32000-2 §14.8.5.6.

`AccessibilityNode::print_field` carried Table 383's attributes to every host and no host read them. A flattened,
ticked check box was announced as a group, with a note saying that "which control it is is not known", on a page whose
file says exactly which control it was.

**The platform tree maps them.** `role::printed` is asked for a `Form` element that names no widget:

| `/Role` | role | state |
|---|---|---|
| `rb` | radio button | `/Checked` |
| `cb` | check box | `/Checked` |
| `pb` | button | none |
| `tv` | text input | none |
| `lb` | list box | none |

`on` and `off` are the platform's two states and `neutral` is its third, mixed. Every such node is read-only and gets
no action from this mapping. An element whose widget is on the page keeps the widget's answer: the clause defines the
attributes for "form field roles and values in a non-interactive form field". A `/Checked` without a `/Role` states no
control, because Table 383's default role is "None specified", so that element stays a described group.

**Where `/Desc` goes.** It is "[t]he alternate name of the field", so it is the accessible name where nothing else is:
where the element has no text of its own, and for `tv` and `lb`, whose own text is not a name but the value ("[t]he
text that is the value of the field shall be the content of the Form structure element"); that text is then the node's
value. Applying the sentence to `lb` too is a choice, since the table says it of `tv` alone. Otherwise, and always where
the file states an `/Alt`, `/E` or `/ActualText` for the element, the name is left as it is and `/Desc` is in the
description after the word `field:`. ADR 2978 sent it to the description in every case, which left a check box with no
text without a name.

The viewer-core node is unchanged, so the other hosts still receive the attributes as they are.
