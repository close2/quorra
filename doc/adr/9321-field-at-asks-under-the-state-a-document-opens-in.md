# 9321 — `field_at` asks under the state a document opens in

Status: accepted. Session 3140. Answers review 2387's Y12. Beside ADRs 3413 and 3414. Clauses: ISO 32000-2
§8.11.4.3, §8.11.3.3, §12.5.3.

## Context

`view::field_at` answers the field under a point "as the file alone states it". It passed no view state, so the
annotation gate read no optional-content configuration at all. A widget on a layer that §8.11.4.3's default
configuration `/D` turns off was a field under the pointer. To `field_at_in_view` under `ViewState::of` it was
not.

## Decision

The file alone is the state a document opens in. `field_at` is `field_at_in_view` under `ViewState::of(document)`,
whose optional content is the `/D` configuration and whose magnification is none, so `NoZoom` moves nothing. That
was the only caller with no view state. `annotations::passes`, `reaches` and `fields::widgets_at` now take
`&ViewState` rather than `Option<&ViewState>`, so no route can ask the gate without a configuration.

Test: `pdf-model` `optional_content::a_widget_on_a_layer_the_default_configuration_turns_off_is_no_field_under_the_pointer`.
