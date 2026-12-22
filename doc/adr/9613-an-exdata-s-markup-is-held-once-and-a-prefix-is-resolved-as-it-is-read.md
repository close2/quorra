# 9613 — An `exData`'s markup is held once, and a prefix is resolved as it is read

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/xml.rs`. Context: review 3173's S01 and S06.

- **Markup.** The reader kept an owned copy of the text between the tags of every `exData`, so one inside another was
  held once for itself and once in each `exData` around it: 256 levels of a 32 MiB packet. The outermost's content is
  now held once, and an inner one is a range of it. An `exData` holding no element is its text and keeps no copy.
- **Prefixes.** The namespace of an attribute's prefix was looked up when it was asked for, over every declaration of
  every ancestor. It is resolved while the packet is read, where the declarations in scope are a stack for each
  prefix, so a lookup looks at one. The reader keeps the answer for attributes that have a prefix and for no other.
- **A sibling.** Extracting one element with the declarations it inherits removed each shadowed declaration by a pass
  over all of them. A set of the prefixes met makes it one pass.
