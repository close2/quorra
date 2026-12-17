# 8229 — A draw's image edit widget and its default UI

Session 3003. Status: **accepted**. Context: ADR 7742, which drew a draw's text widgets and ADR
7781's barcode and declined every other widget a draw's `ui` holds by name. It reads XFA 3.3 pages
54, 490–491, 673, 753 and 877, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 877: when the `ui`'s container "could be a draw element, or ... a field element with its
access property set to nonInteractive ... the ui element merely controls the manner in which the
content is presented". Page 491: "When an image edit widget is not selected, it presents the image
specified as the field's value." Page 753: an `imageEdit` holds a `border` and a `margin`. Page
877: "Including the defaultUi property delegates the decision about what widget to use to the XFA
application"; page 673: its depiction "is determined by examining the default data for the field",
and a `defaultUi` holds an `extras` and nothing else. Pages 490–491 list the associations "\[a]s a
minimum the XFA processor should make": `boolean` a `checkButton`; `date`, `date-time` and `time` a
`dateTimeEdit`; `decimal`, `float` and `integer` a `numericEdit`; `image` an `imageEdit`; `text` a
`textEdit`. (`doc/md/XFA-3_3.md` lost the table's rows after the page break; the PDF holds them.)

## The construction

- **The census first.** Every one of the 764 page-877 declines of round 2999's census held one of
  two widgets: `imageEdit` (403) and `defaultUi` (365).
- **`imageEdit`**: a draw whose value is an image, or nothing, is drawn as an `imageEdit` field is:
  the widget's own border about the region, its image inside the widget's margin (page 54), the
  construction `layout::framed` already gives a field.
- **`defaultUi`**: `layout::default_widget` chooses the widget by the value's element through the
  table, and the draw is then drawn through that widget. A `defaultUi` holds no border or margin,
  so the widget chosen frames nothing. An empty value has no type; whichever widget presents it
  frames nothing, so a `textEdit` stands for it — a choice, stated as one.

## What is still declined, by name

A `defaultUi` over a geometric figure or rich text, which the table pairs with no widget and page
877 leaves to the application: drawn as itself, through no widget (363 objects; every one is drawn
as before). A `defaultUi` over a `boolean`: its check box needs an on value, and a draw holds no
`items` to state one (page 759). An `imageEdit` over a value that is no image: page 491 says only
that the widget presents an image. A draw's `checkButton`, `choiceList`, `button`, `signature` and
`passwordEdit` keep the old decline; neither census holds one.
