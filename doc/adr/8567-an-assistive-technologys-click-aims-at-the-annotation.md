# 8567 — An assistive technology's click aims at the annotation, not at the element's place

Session 3045. Status: **accepted**. Context: review 2481's A03, ADR 0425 (a declared action
answers), ADR 0338 (an element placed by its annotation's rectangle), ADR 8165 (a moved annotation is
where the person put it).

§12.5.1: "when the user activates the annotation by clicking it, it exhibits its associated object".
`Bridge::means` clicked the middle of the element's place, which `viewer_core::places` takes from the
element's own marks first. Three valid files lost the click: a `Link` whose text wraps, with
`/QuadPoints` round each line (the middle is between the lines); a `Link` naming two annotations; and a
`Form` whose caption is marked content (the place is the caption, not the widget).

`AccessibilityNode::annotation_place` now carries where the annotation the element names is: its
`/Rect` as the page shows it, narrowed to the bounding rectangle of its first §12.5.6.5 quadrilateral
where `pdf_model::link::links` reads one, and only where the shown rectangle is the stated one (a moved
link's quadrilaterals are where the file put it). A widget answered without structure carries its own
rectangle. It crosses the confined wire beside `annotation`. `tree::click_places` keys it by the node
the update gives the element, the bridge keeps that list beside the published tree, and a click lands in
its middle; an element with no annotation place is clicked in the middle of its own place as before.
`places` stays the magnifier's union.

Not traced here, as the review said: whether a click outside the viewport is carried out.

Tests: `viewer-core` `headless`'s `a_links_click_place_is_its_first_quadrilateral_not_the_elements_place`,
`viewer-accessibility`'s `a_click_lands_inside_the_annotation_the_element_names` and
`an_annotation_elements_click_place_is_the_annotations_own`, and the panel round trip carrying one.
