# 9696 — A filed annotation is in a standard namespace

Session 3209. Status: **accepted**, built in `crates/pdf-model/src/pdfua/filing.rs` (`namespace_beside`,
`out_of_fixed_groupings`). Answers review 3199's D14.

## Context

An annotation added to a tagged document is filed as an `Annot`, `Link` or `Form` element beside the page's content (ADR
4358). The element took its parent's `/NS`, on the ground that Table 368's three types are in both standard namespaces. A
PDF/UA-2 file may tag its content in the producer's own namespace, whose `/RoleMapNS` maps the names that producer used.
`Annot` there is a name nothing defines. §14.8.6.2 asks that "all structure elements shall be in at least one of the
standard structure namespaces or in a namespace identified in 14.8.6.3", so the save broke the rule and kept the claim.

The same inheritance put an `Annot` in the `MathML` namespace, among a formula's rows.

## Decision

1. A parent in one of the two standard namespaces, by its `/NS` or by stating none, is followed as before.
2. Under any other parent the element states PDF 2.0's namespace: the dictionary the root's `/Namespaces` lists, or a new
   one added to that array in the same update.
3. A `MathML` parent is climbed out of, as a table's row is, so the element sits in the `Formula` around the `math`.

The producer's `/RoleMapNS` is not extended with an `Annot` entry: that would change what the producer's own vocabulary
says, where §14.8.6.2 lets elements of several namespaces stand in one tree.

## Not done

A `math` element directly under the root, which ISO 14289-2 section 8.2.5.29.1 already forbids, takes the note as its own
child: a sibling would be a second child of the root (ADR 4888). A producer's namespace whose map does define `Annot` is
not consulted; the standard name says the same in one step.
