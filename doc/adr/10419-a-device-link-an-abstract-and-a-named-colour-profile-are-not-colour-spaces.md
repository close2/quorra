# 10419 — A device link, an abstract and a named-colour profile are not colour spaces

Status: accepted. Session 3376. Finding 2344-I08. ISO 32000-2 §8.6.5.5; ICC.1:2022 clauses 8.6 to 8.9.

Code: `Profile::parse_reporting` (`crates/pdf-colour/src/icc.rs`), class `colour/icc-device-class`.

## Context

The header's device class was never read. In a device link the tag this reader takes a colour through runs to a second device's
components, and in an abstract profile from the connection space to itself. Both were evaluated as though they ran from the space's own
components to the connection space, which gives a colour, and not one the file states.

## Decision

**The four classes Table 67 admits are read** (input, display, output and colour space), and **the three others ICC.1 defines are
refused**, so that Table 65's `/Alternate`, or the device space of `/N`, is drawn.

**A field that names no class at all is read by what the tags are, and said.** Such a header says nothing about the tables, so there is
no reason to take them for something else, and everything else about the profile is checked as for any other. Refusing would lose a
profile that is whole but for four bytes.

## What it costs

A page that used a device link as a colour space changes colour, to its alternate's.
