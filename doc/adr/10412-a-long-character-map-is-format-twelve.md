# 10412 — A printed font's character map says its true length

Status: accepted. Session 3373. Review 3174 finding H21.

## Context

The XPS writer builds a `cmap` for a face that has none that serves. It wrote format 4, whose length is a sixteen-bit number.
A map of many separate characters is longer than that, and the length was cut to the largest the field holds. A consumer that
believes it reads a table that ends inside its own arrays.

## Decision

Format 4 is written while its length fits. A longer map is format 12, under platform 3 and encoding 10, which OpenType
defines for the full repertoire and whose length is thirty-two bits. The characters are kept in order as they arrive, so
building the map is not quadratic in them.

## Consequences

Every length written is the table's. An ordinary face prints the bytes it printed before.
