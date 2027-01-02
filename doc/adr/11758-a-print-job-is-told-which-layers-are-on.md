# 11758 — A print job is told which layers are on

Status: accepted. Clauses: ISO 32000-2 §8.11.4.5.

## Context

A layer switched in the window is a state of the view (ADR 0145), and a saved file does not hold it. A print that reads the document again would
print the layer a person had just put away.

## Decision

`PrintJob::set_layers` takes the state of each group, and the job switches the groups that differ before it begins to print. The groups to put off go
first and the groups to put on after them, so that a radio-button group (Table 99's `/RBGroups`) ends with the one that is on.

The switching is done *before* the print event, as the window's was. §8.11.4.5's `Print` usage then acts on it as it does in the other windows.

The job does not ask about a locked group (Table 99): its state was asked for where the person pressed it.

## Consequences

The protocol to the print worker carries a list more. `quorra-print` has no word for it, and sends none.
