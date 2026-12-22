# 9580 — A template is read in the views its configuration lists

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/template/views.rs` and `config.rs`
(`Config::views`). Context: review 3169's X14; XFA 3.3 pages 69–70, 170, 919 and 926.

An element whose `relevant` leaves the active views is not in the Template DOM, "so that as far as the XFA processor is
concerned it and its content do not exist" (page 69). It is left out before prototypes are resolved, page 170's
order, for the elements chapter 17 gives the property to. An empty list includes
everything, and no document the census of `doc/todo/78` reads lists a view.

- **Page 69's steps decide, not page 70's table.** The table excludes a container marked `-print` from the view
  `manager`, which it does not name, and includes one marked `-print manager` in the same view. No rule on single
  viewnames gives both. The steps are complete, and each element's own `relevant` entry in chapter 17 agrees with them.
- **Whose list.** Each application has its own `common`. `acrobat`'s is taken, else `present`'s, a choice following
  page 1340's note on `validate`.
- **The program adds no view of its own.** It is on a screen and may print, and nothing in XFA 3.3 names either view;
  the names are the template author's.
- **Redaction reads a saved `form` packet in every view**: a value outside the view is still in the file.
