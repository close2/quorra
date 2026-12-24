# 9949 — What an object is, the signed revision says by what reaches it

Status: accepted. Session 3268. Audit 3266 findings C01, C07 and C08. Clauses: ISO 32000-2 §12.8.2.2.2, §12.5.6.19.
Corrects one sentence of ADR 9893.

## Context

Table 257 permits "filling in forms" at level 2 and annotation changes at level 3. ADR 9893 asked, before a changed
object was ranked an annotation, whether an annotation was all the signed revision used it for. The same question was
not asked before an object was ranked a field, a signature or a document timestamp: there a key the object carries
decided. A layer configuration that carries `/FT` was a field filled in; a square that carries `/FT /Sig` and names a
dictionary calling itself a `/DocTimeStamp` was validation data, disregarded at level 1.

ADR 9893 also says that an honest annotation "is reached by those entries and by no other". It read that off the
standard, and the list was short: a marked-content reference's `/StmOwn` (Table 357) names the annotation that owns a
stream.

## Decision

1. **The question is asked once, before any answer that calls a changed object an annotation, a field, a signature
   field or a timestamp's field.** Where the signed revision reaches it by anything but a place such an object stands
   in, or an entry the standard names one by, the change is unclassified and no level permits it.
2. **A value is asked likewise.** A new signature's or timestamp's dictionary is one only where nothing but a `/V`
   reached its number in the signed revision. A value is never a member an array of fields or annotations may gain.
3. **A field merged with an annotation is one only where that annotation is a widget.** §12.5.6.19 allows the merger
   with no other, so a stamp that states `/FT` is a stamp.
4. **The list of entries was read again from the standard's tables**, each one whose value is an annotation or a
   field. Added: Table 357's `/StmOwn`, Table 324's `/3DA`, and the `/S` by which a 3D measurement names its
   projection annotation (§13.6.7.4). Where another table spells a different entry with the same key, the dictionary
   decides: `/T` names a field in a hide action (Table 214) and not in a target dictionary (Table 205) or a bead
   (Table 163).
5. **`/P` and `/Parent` are read by where they stand.** A widget's `/P` names a page and a rendition's `/P` its play
   parameters; both are uses. A page's `/Parent` gives it entries, so what it names is drawn.
6. `/Stm` marks what it names as used for something else, and is not followed: it says in which stream an identifier
   is counted.

## Not chosen

Refusing an object that carries keys of two kinds, whatever reaches it: an honest merged field and widget does.

## Consequences

An honest fill of a field that a marked-content reference names is permitted again. A producer's own entry that names a
field or an annotation, which the standard does not define, now makes a change to that object unclassified. The census
of signed files (ADR 9829) says whether any file at hand states one, and is owed before this is merged.
