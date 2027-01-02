# 11802 — What an action hid is hidden on the paper

Status: accepted. Takes the place of the last paragraph of ADR 11757. Clauses: ISO 32000-2 §12.5.3, §12.6.4.11.

## Context

A hide action works "by setting or clearing their Hidden flags", and Table 167's `Hidden` counts on paper as on a screen. The windows that print
through their own viewer do so, because the flag is a state of the view. The Windows window prints through a job that reads the file again, and the file
does not say what an action did. So an annotation that a person had just hidden came out on the paper.

## Decision

`Query::HiddenAnnotations` names each annotation that an action or a script has hidden or shown, with what it is now. `PrintJob::set_hidden` takes the
list, and the job says it to its own viewer (`Printing::Hidden`) before the print begins, as it does with the layers (ADR 11758). What a document's
print event then does, it does to the annotations as the window had them.

The alternative was to write the flags into the bytes that are handed over. Those bytes are what a save would write, and a save does not write a state
of the view.

## Consequences

The messages to a confined viewer and to the print worker carry one thing more each. `quorra-print` has no word for it, and sends none.
