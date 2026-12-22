# 9687 — A shading drawn as samples fills every mark a fill is made of

Session 3207. Status: **accepted**, built in `render-cpu` (`fill`, `shading`).
Clauses: ISO 32000-2 §10.7.4, §8.7.4.1, §8.7.4.3.

The processor split a filled path into its area, the marks of the subpaths that have none (§10.7.4: "This ensures that
no shape ever disappears") and the bands of the parts thinner than a pixel can hold — after it had chosen a route by
the paint. A mesh, a radial shading whose circles make a cone, and any shading with a `/Background` or an `/AntiAlias`
took a route of their own before the split and filled the path as stated. `10 50.5 80 0 re f` was a line in a colour
or an ordinary gradient and nothing at all in those.

**Now the path is split first and the paint is a brush.** `shading::Samples` is the evaluated raster and where it lies
on the surface; its shader is positioned on the surface rather than in the path's space, and every portion of the fill
is painted with it. The clause speaks of the shape, so the shape is decided before the paint is asked.

**Kept.** An ordinary area painted with samples goes through the same scan as before, so its pixels do not move. A
shading that evaluates to nothing on the target paints nothing.

**Not done here.** A *stroke* painted with a cone's radial still goes to the library's two-point gradient; that is a
question about the colour inside the mark and not about whether it is there.

**Cost.** The samples are evaluated once per fill as before. A path with no collapsed or thin part takes the split's
early answers.

Tests: `render-cpu::zero_area_shading`.
