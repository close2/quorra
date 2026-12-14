# 7341 — A script that restates a removed field's value: XFA's goes whole, an AcroForm action's refuses

Session 2892, an audit round. Status: **accepted**. Rows: §12.5.6.23 (`departed`), §K.2 (`implemented`).
Context: review 2324's D10; ADR 3725 (what else carries what the region held); ADR 3789 (a removed
field's value leaves the XFA packets, or `/XFA` goes whole); ADR 6566.

## The finding

A redaction that removes a field's widget drops the field's `/V`, `/RV` and `/DV`, and empties the
XFA data value, `form` value and template default the field binds. A script that restates the value
was never read. An XFA `initialize` event's `this.rawValue = "…"`, or another field's `/AA /C`
calculation that assigns the value, writes the value back when a reader that runs scripts opens the
file. A `caption` or `assist` that spells it shows it beside the field. The values were not search
runs either, so a copy of a field's value elsewhere was not named, though a copy of the page's
removed text was.

## The decision

1. **The values join the search.** The text strings a removed widget's field, or a field above it,
   states as `/V` or `/DV` are added to the runs `traces::survivors` reads every unchanged object
   for. A copy elsewhere is named in a `Warning`, as ADR 3725 names a copy of the region's text.
   A name is not taken: a button's on state names an appearance state that every kept widget's
   `/AP` names as well.
2. **XFA: the resource goes whole.** `pdf_model::xfa::redacted` reads every `script`, `caption`
   and `assist` of the template and `form` packets for each removed value: the text of each place
   it empties, plus the field's `/V` and `/DV`. One that spells a value answers
   `Unclearable::Restated`, and `/XFA` is written without the resource, said as a `Departure`.
   Cutting the script out of the packet was the other construction. It is not taken. A script is
   a program, and removing one statement, or one event, changes what the rest of it does. ADR 3789
   already sends the resource whole wherever its places cannot be found with certainty. `items` is
   not read: it lists the options the field offers, like the `/Opt` the redaction keeps (2324-D03).
3. **AcroForm: the redaction is refused.** `traces::restating_scripts` walks the catalog's closure,
   skipping each annotation the removal takes. It reads every `/JS` it finds, as a text string or
   a decoded stream: §12.6.4.17's JavaScript action and §12.6.4.14's rendition action both state
   one. A `/JS` that spells a removed value refuses the redaction before anything is written. The
   refusal names the action by its path and never quotes the value. Writing the file with the
   action emptied was the other construction. It would mean restating whichever indirect object
   holds the action directly: a field, a page's `/AA`, the catalog's `/OpenAction`, a name-tree
   leaf. It would also silently change a document-level program's behaviour. A refusal is what
   the clause's "remove all traces" leaves when the removal is not built, and it is said.

## The cost

A match is a word-bounded, case-blind match of the literal. It cannot tell an assignment from a
comparison or a comment, so a script that merely mentions the value refuses too. That direction
leaks nothing. A computed value (`"SEC" + "RETX"`) is not found. The finding asks for the literal,
and no reading of a program short of running it finds every value it can produce. A value of one
common word (`Yes`, `1`) sends more XFA resources whole and refuses more AcroForm redactions. The
refusal says which script, and the reader can remove that script by other means first.
