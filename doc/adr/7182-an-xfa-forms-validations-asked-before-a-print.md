# 7182 — An XFA form's validations asked before a print

Session 2872. Status: **accepted**, built in `crates/xfa-form/src/config.rs` (`Config::validates_on_print`),
`crates/pdf-model/src/xfa/validate.rs` (`Occasion::Print`, `before_print`), `crates/pdf-model/src/xfa.rs`
(`PrintValidations`, `before_print`, `Resource::before_print`), `crates/pdf-model/src/restriction.rs`
(`Restriction::PrintInvalid`), `crates/pdf-model/src/xfa/calculate/activate.rs` and
`crates/viewer-core/src/viewer/printing.rs` (`begin_printing`). Context: review 2318 finding X13; ADRs 2450, 2475, 2777;
XFA 3.3 pages 382, 384–386, 396 and 1340; `CLAUDE.md` principle 3's restriction levels.

## What page 1340 asks

The config's `validate` element lists the activities validations run before: `preSubmit` (the default), `prePrint`,
`preExecute` and `preSave`. For every activity but a save, a failure at the level `error` cancels the pending action,
and a warning or a success lets it go ahead. The reader read `preSave` and `preSubmit` only, so a form asking to be
valid before it is printed was printed without one test run.

## How a print asks it

`prePrint` is read beside the other two. Where it is listed, a print runs the null, datatype and format tests over
every field by the value the view shows, after the `prePrint` scripts have settled so that what they wrote is tested,
and the activation runs every container's script test, as a submit does. The format test runs before a print as
before a submit: a save leaves it to the write, which reports it, and a print writes nothing.

Each message is reported (page 383), at every level. A failure at `error` — a null test whose `nullTest` is `error`,
a datatype test (page 386 fails it at `error` always), a format test whose `formatTest` is `error`, or a test that
cannot be run, as `erring_at_close` counts one — is **`Restriction::PrintInvalid`**, asserted against
`Operation::Print` beside a `prePrint` script's `PrintCancelled`, and the reader's level decides: `off` prints, `warn`
prints and says so, `ask` holds it, `on` prints nothing and says why. The cancellation is the document declining its
reader's print, which principle 3 makes the reader's to switch off; a refusal that could not become a question is the
shape that rule forbids. A submit names its failures to the host's submit policy instead (ADR 2475); a print has no
such policy, and its level is the one place a host already supplies.

A form this program does not lay out (Table 29's `/NeedsRendering`, or page 333's test) that lists `prePrint` is
named as not validated, as a submit names it; a resource that does not read cannot say whether it lists `prePrint`,
and that is named too.

## `preExecute`

It precedes a request a form's `execute` sends to a WSDL web service, and this program sends none, so it is not read.
That is a statement about this program, not a silence of the text.
