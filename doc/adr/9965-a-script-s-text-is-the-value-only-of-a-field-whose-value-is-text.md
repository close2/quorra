# 9965 — A script's text is the value only of a field whose value is text

Status: accepted. Session 3271, reading `pdf-script-worker` and the script host after audit 3270. Clauses: ISO 32000-2
§12.7.5.2.2, §12.7.5.3, §12.7.5.5.

## Context

`Field.value = …` in a script, or the value a calculation, a format or a commit script answers, reaches
the edit log through one function, `write_text`, as a text string for the field's `/V`. Two fields hold
something a text string is not:

- **A signature field.** ISO 32000-2 §12.7.5.5 makes it one "that contains a digital signature", and
  the same clause has its value be the signature dictionary. A text written there takes the signature off the
  file the person saves. A push button beside it has no value at all: §12.7.5.2.2, "it shall not use the V
  and DV entries in the field dictionary".
- **A file-select field.** §12.7.5.3 has its text be the pathname of the file whose contents are
  submitted. The file a person chose is held beside the edit log. Where a script wrote another pathname,
  or a commit was refused, or the person took the choice back, the page showed one name and the submission
  carried the other file.

## Decision

- `write_text` writes nothing into a signature field or a push button, and says so in the script reports.
  The script goes on: what it asked for is refused, as a value for a field being typed into is.
- The file goes with its pathname. Whatever replaces the text with another text, and whatever puts back
  what the field showed before, forgets the file. A commit that leaves the text as it was keeps it.

## Consequences

- A script's own view of the field, inside the run that wrote it, still answers the text it wrote; the
  next run reads the document's.
- A field script that rewrites the pathname it commits loses the file, and the person chooses again. The
  other answer would submit a file under a name the person did not give it.
- `resetForm` still takes a signature field's `/V` away, as §12.7.6.3 asks of every field it names; that a
  script may do it unasked is recorded in the round's findings and not decided here.
