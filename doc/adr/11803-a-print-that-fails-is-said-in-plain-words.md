# 11803 — A print that fails is said in plain words

Status: accepted.

## Context

A job's report ends with the reason that it stopped: "not spooled:" and the name of the Windows call, its message and its number. The Windows window
showed that line to the person who had pressed Print.

## Decision

The window has a sentence for each status a job ends with that says what happened and what can be done: the printer did not take it, the print is too
large, the settings hold it back. The job's own last line is behind *Details* on the same card, and in the window's log with the rest of the report.
`quorra-print` is a command, and its report stays as it is.
