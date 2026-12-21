# 9423 — A redaction asks the interpreter to enter a hidden form hidden, rather than skip it

Session 3153. Status: **accepted, built** (`pdf-model`'s `ViewState::enter_hidden_forms` and
`Interpreter::entered_hidden`; `pdf-transform`'s `redact::interpret_allowed`). Context: review
2324 finding D14; ADRs 5557, 7821; ISO 32000-2 §8.11.3.1, §8.11.3.2, §8.11.3.3, §12.5.6.23.

## The question

The redaction walk enters every form `XObject` a page draws, and is held to the interpreter by a
count of the codes each placed. §8.11.3.1 lets a processor skip a form whose `/OC` is off, or one
invoked inside a marked-content sequence whose group is off, and the interpreter does, so a hidden
form holding text anywhere on the page made the two counts disagree and the whole page was refused:
loud, so no leak, but a page with a hidden text layer could not be redacted at all.

## The decision

- **A host setting, as ADR 7821's mask text is**: `ViewState::enter_hidden_forms(true)` makes the
  interpreter enter such a form with its hidden count raised, exactly as a hidden section's content
  runs — every code placed in the text layer as hidden, no mark made. An image is never entered.
  `false` until a host says so; the viewer never does, so the page it draws and the work it does are
  unchanged.
- **The redaction asks for it**, so a hidden form's codes are counted and cut as a hidden section's
  already were (ADR 5557): a layer is a reader's setting, and the codes are in the file.

## What it costs

Nothing on any page drawn: the setting is the redaction's. A redaction of a page with hidden forms
now interprets them, which it read anyway in its own walk.
