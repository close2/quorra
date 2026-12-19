# Q2569 — May a generated page one show a form whose page one, without scripts, is its own "JavaScript has been disabled" message?

Source: round 3069; ADR 8750; `crates/pdf-model/src/xfa/generated.rs`, `crates/pdf-model/src/xfa/generated/switch.rs`.
Status: **open** — answered when `A2569-may-a-generated-page-one-show-a-form-s-own-scripts-off-message.md` exists beside this file.

## What the round found

ADR 8750 stopped an invisible signature (ISO 32000-2 §12.7.5.5) from holding back a signature widget, and
`doc/pdf.js/test/pdfs/xfa_filled_imm1344e.pdf` now generates its page one whole. Looked at, that page is the form's header,
two buttons, and the form's own red text "JavaScript has been disabled, the form requires JavaScript to validate properly.
Please enable JavaScript through Preferences under the Edit menu and reopen the form.", and nothing else: the form's parts are
shown by its scripts, which do not run at the reader's default level, `off` (`doc/todo/78` section 5). The producer's page
shows the whole form.

The generated page is a correct reading of the template and the data at level `off`, so the switch (ADR 4294,
`switch::shown`) would show it: nothing it holds is declined.

## What the tree does meanwhile

Nothing calls the switch yet. The census counts the page as generated, and the record says what it shows.

## The ask

When page one is generated whole but scripts the reader has not let run would change what it shows, which page does the
window show?

1. **The producer's page, saying why** (recommended): a page that tells the reader to enable scripts is less of the form
   than the page its producer wrote for exactly the processors that do not run them (§K.1); the switch would hold back a
   generated page whose form states an `initialize` or `docReady` script that changes presence, said by name.
2. The generated page, as now: the form is shown as it specifies itself without scripts.
