# 8447 — An unfollowed prototype reference holds the generated page back

Session 3030. Status: **accepted**. Context: the template reading records every prototype reference
it does not follow (`Template::prototypes_unfollowed`, pages 226–229), and the element keeps only
what it states itself. Nothing read that record. With pair kerning set (ADR 8445), two census forms
(`xfa_bug1716816`, `xfa_bug1721600`) were generated whole: their draws name their styles as
`usehref=".#som($template.#subform.designer__stylesheet.a_Para_Bold)"`, and without them they were
set in the default Courier at no width, their text running across each other and off the page —
drawn as complete, which it was not.

## What the pages state

Page 226: a prototype supplies the properties the referencing element does not state; page 573
(`usehref`): "an URL, followed by '#', followed by either an XML ID or by som(SOM_expr)". An element
whose reference is not followed therefore lacks properties the form states.

## Decision

The layout declines each unfollowed reference by its text, once however many elements name it, so
`switch::shown` shows the producer's page and says why. No default stands in for a property the
form states elsewhere.

## Left

`.#som(...)` names the current document (a relative URL of `.`) and the reading classifies it as an
external document; resolving a `som(...)` fragment in the current template is the slice that
would draw these forms.
