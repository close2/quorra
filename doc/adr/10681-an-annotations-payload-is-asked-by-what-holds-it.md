# 10681 — An annotation's payload is asked by what holds it

Status: accepted. Session 3431. Review 3428's C04. Clauses: ISO 32000-2 §12.5.6.23, §12.5.6.15 to §12.5.6.18, §12.6.3, §12.6.4.9, §12.6.4.14,
§13.6.2, §13.7.2. Extends ADR 3725. Code: `redact/traces.rs` (`Taken`, `carried_payloads`).

## Context

What an annotation that the region took holds, a file, a sound, a film, may be written all the same because something else names it, and the
report then names it. The annotations asked about were those that are objects, and the entries were found by the `/Subtype`. 3D artwork was
not among them, nor what an additional action plays, nor anything of an annotation written in `/Annots` itself.

## Decision

1. **One list has every annotation taken** (`Taken`), an object or not, and each question about their contents goes over it: payloads,
   associated files, field values and the words to search for.
2. **An entry is read for what it holds and not for the annotation's `/Subtype`:** `/FS`, `/Sound`, `/Movie`, `/3DD`, `/RichMediaContent`, and
   what `/A` and each action of `/AA` play, a rendition or a sound.
3. **An annotation that is no object is named by its page.**

## What it costs

XFA packets are still brought into line only for widgets that are objects. A widget with no object cannot be a field's kid, and its field is
found by the `/Parent` it states.
