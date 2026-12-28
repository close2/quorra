# 10683 — Point data go with the region

Status: accepted. Session 3431. Review 3428's C06. Clauses: ISO 32000-2 §12.5.6.23, §12.10.5, §12.9 (Table 265), §8.10.2 (Table 93). Extends
finding 2387-Y18's rule for pictures. Code: `redact/viewports.rs`, `redact.rs` (`STALE_FORM_ENTRIES`).

## Context

`/PtData` states values at many places of a map: a height, a depth, a kind of soil. A picture that was cut lost the entry. A page's viewport
and a form may state it as well, and kept it.

## Decision

1. **A form whose box meets a region is written without `/PtData`**, whether or not it lost a mark (ADR 10702).
2. **A viewport whose `/BBox` meets a region is written without it.** The rest of the viewport stays: its name, its box and its scale say
   nothing of a place. A viewport whose box cannot be read meets every region.
3. **Where another page names the same data, a line says that they stay.**

## Not chosen

Taking out the points under the region and no others. Their places are on the earth, and to map them to the page needs the projection that
the measure names, which this program does not compute.

## What it costs

A viewport loses the data of its points outside the region too. The report says which data went.
