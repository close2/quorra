# 10159 — Every appearance an annotation holds is judged by a redaction

Status: accepted. Sessions 3314 and 3316. Review 3304 finding C05.
Clauses: ISO 32000-2 §8.11.2.2, §12.5.5, §12.5.6.23. Amends ADR 9960.

## Context

ADR 9960 interprets an annotation as it is shown and as it would be with every layer on. Its other appearance states, its `/R` and `/D`, and
content a membership shows only while a layer is off were never drawn. Where an appearance lies outside `/Rect`, as a `NoRotate` stamp's does
on a turned page, marks of theirs in the region stayed in the file and nothing said so.

§12.5.6.23 has the removal "remove all traces of the specified content".

## Decision

1. **Each appearance stream `/AP` holds is drawn in its turn**, each state of `/N`, `/R` and `/D`, posed as the normal appearance, and the
   annotation goes where any of them marks a region. A stream several states name is drawn once.
2. **A widget is posed as a stamp.** A field's text may be laid out again from its value, and then the stream that is shown is not the
   stream that is stored; a stamp's is drawn as the file has it. So of a widget the stream it shows is among those drawn.
3. **The second view has no optional content configuration at all**, where it had every group on. Nothing is hidden then, whatever a
   membership's `/P` asks. The groups' own states are still the first view's.
4. The annotation goes whole. Taking out one state would leave a control that changes to nothing.

## Consequences

An annotation is interpreted once more for each further stream it holds: a check box commonly twice to four times, a link never. What
could not be drawn of any of them counts towards the report's warning, as before.
