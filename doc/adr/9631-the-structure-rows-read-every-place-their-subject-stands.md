# 9631 — The structure rows read every place their subject stands

Status: accepted. Session 3192. Review 3172 findings V07, V08, V09, V10, V11, V24. Clauses: ISO 19005-2 sections 5.1,
6.1.8 and 6.1.13; ISO 19005-4 sections 5.1 and 6.1.7; ISO 32000-2 §7.7.3.2, §7.7.3.4, §14.7.2, §14.7.4.

- **Names held to UTF-8** (V07): an element with no `/Type` (Table 355 makes it optional) is read off the structure
  tree; at part 4 a namespace's `/RoleMapNS` is read beside the root's role map; a name written as a reference is
  resolved. Part 2's base standard has no namespaces, so the entry binds nothing there.
- **The CID limit** (V08): a Type 0 font written in a resource dictionary is judged.
- **The page tree** (V09): no clause bounds its depth. A walk stopped by one of its two bounds is a cut
  (`archive/page-tree-depth`, `-nodes`), and no node above the stop is held to the leaves it counts.
- **The root's `/Parent`** (V10): null, or a reference to no object, is an absent entry.
- **Inherited resources** (V11): the walk of content streams the converter's repairs share, and the validator's
  hexadecimal walk, take the page's resources with what §7.7.3.4 has it inherit.
- **The embedded file subclauses can be withdrawn** (V24): their rows judge every specification in the file, and one may
  hang from a form or an image through `/AF` (§14.13.7), so an unreferenced resource can be all that reaches it.
  `withdrawal.rs` said the contrary for both parts.

Tests: `pdf-archive`'s `file_structure_rows`: `the_names_section_6_1_8_binds_are_all_read`,
`a_direct_fonts_cmap_is_held_to_the_cid_limit`, `a_page_tree_past_the_walks_depth_is_a_cut`,
`a_root_whose_parent_is_null_states_none`; `pdf-archive-convert`'s
`a_property_list_of_inherited_resources_is_restated`.
