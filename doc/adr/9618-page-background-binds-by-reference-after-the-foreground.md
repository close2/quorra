# 9618 — Page background binds by reference, after the foreground

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/merge.rs`. Context: review 3169's X09; XFA 3.3 pages
194, 199, 271 and 301.

Everything under a page set was unbound. Page 271 lets a field there be a container for data, where "it has to be
linked to the data by an explicit data reference", and page 301 shows one bound to global data.

- A `dataRef` in page background is followed, and `global` binds global data. A field that states neither stays
  unbound whatever its name is, and no attribute is matched to it.
- **After the foreground.** A page set comes first in most templates, and a reference takes the data value it names. A
  body field of the same name would then have found it taken and stayed empty. Page 271 says that "it is only the layout
  process that assigns page background to the form", so a page set's contents are merged once the rest of the record's
  form is. The values are then shared, as page 349 has a bound node treated like global data.
- **Readers.** A redaction asks whether a kept field displays the value it empties; a page background's field that
  names it does, so the form's data goes whole.
