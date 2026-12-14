# 7358 — A two-input calculator function under a redaction is guarded in its own input space

Session 2894. Status: **accepted** — the owner's `doc/questions/A2395` item 2: "Option 1 — allow
the `ADR 7358` Type 4 guard around a verbatim copy of the producer's 2-input calculator function
body". Built in session 2906 (ADR 7453 §3). Context: the owner's `doc/questions/A2357` ("redaction is something where we
shouldn't depart"), ADRs 1124, 1363, 2528, 7357. ISO 32000-2 §12.5.6.23, §8.7.4.5.2 (Table 78),
§7.10.1, §7.10.4, §7.10.5.1 to §7.10.5.3.

## 1. The refusal, and why ADR 2528's construction does not reach it

ADR 2528 serves a one-input calculator under a redaction with a stitching function: the region's
parameter spans are served ADR 1124's constant and the spans between them name the producer's own
calculator object, unrewritten. §7.10.4's stitching function has one input, so nothing divides a
function of two. A Type 1 shading's `/Function` is, by Table 78, a function of two inputs and n outputs or
an array of n functions of two inputs and one output, so a calculator under it whose domain the region meets is refused by name
(`a_two_input_calculator_function_under_the_region_is_refused_by_name`), and the row is `departed`.

## 2. What the clauses allow

- §8.7.4.5.2: colour "at every point in the domain is defined by a specified mathematical function",
  the `/Domain` rectangle is the function's input space, `/Matrix` maps it to the target space. So the
  region, mapped back through the CTM at `sh` (or the pattern matrix) and the inverse of `/Matrix`, is
  a convex quadrilateral — or, for a region of several quadrilaterals (Table 195's `/QuadPoints`), a
  union of them — in the function's own `(x, y)`.
- §7.10.5.1: a Type 4 program has "No procedures" and "No variables or names", so it cannot call the
  producer's function object; §7.10.5.2 gives it comparison, boolean and `if`/`ifelse` operators, so a
  program can test an input point against the half-planes of a quadrilateral.
- §7.10.1: a function's `/Range` clips its outputs, which keeps a constant piece inside the space.

## 3. The construction, and the two others priced

**A guard (recommended).** For each 2-in calculator the region meets, write, as an object of its own
where the producer's was one, a Type 4 function with the producer's `/Domain` and `/Range` whose
program is `{ 2 copy <test> { pop pop <ADR 1124's constant> } { <the producer's program body> } ifelse }`:
`<test>` is true where `(x, y)` lies in any quadrilateral of the region (the conjunction of four
half-plane tests per quadrilateral, `or`ed), and the producer's body is carried byte for byte between
its own outer braces. Every point outside the region is the producer's text evaluated at the producer's
input; every point inside is the constant. An array of n 2-in, 1-out functions is guarded one by one.
Not exact where stated, as ADR 2528 states its own: a point within the reader's rounding of an edge may
go either way (measure zero), and the guard grows by four half-plane tests a quadrilateral, held to
the function reader's budget for a program and refused by name past it.

**A clip only.** `sh` drawn under an even-odd clip of its `/BBox` (or the clip in force) with the
region's quadrilaterals: the marks go, but the shading dictionary still evaluates the producer's
program across the region — the trace ADR 2528 removed for one input stays for two. Rejected.

**A lattice of sub-domains.** The `/Domain` cut into rectangles that miss the region, each its own
Type 1 shading naming the producer's function by reference: exact only where the region's edges are
parallel to the domain's axes; elsewhere the cells crossing an edge are either drawn (the trace stays)
or not drawn (content outside the region destroyed, an area rather than a boundary). Rejected.

## 4. The question the guard raises

ADR 2528 kept the producer's program object whole and named it; ADR 1363 refused a rewritten program
as "one this build authored". The guard copies the producer's program text verbatim into a new
program and adds a test that invents no mark — it decides only *whether* the producer's marks are
drawn, as the stitching dictionary does. Whether a verbatim copy behind such a test is on the near side
of the authoring line (CLAUDE.md, "does the operation invent marks?") is the owner's to say before
it is built: `doc/questions/Q2395` item 2, with this ADR as its reading.

## Consequences

- The owner placed the guard on the near side of the authoring line (A2395 item 2), so the
  refusal `a_two_input_calculator_function_under_the_region_is_refused_by_name` asserted is gone;
  the construction is `pdf-transform`'s `redact/located/guard.rs`.
- §12.5.6.23 no longer departs on a two-input calculator function. What remains refused of one is
  a function whose guard cannot be written: no `/Range` to hold a constant, a program that is not
  one braced procedure, a placement with no inverse, more than sixty-four quadrilaterals, or a
  guarded program past the reader's budget — each a defect or a bound, named in the report.
