//! The colour operators: §8.6's spaces, `sc`/`scn`, and device-space resolution.
//!
//! What belongs here is how an operator's operands become a [`Color`] in the graphics
//! state — the spaces themselves are `crate::colour`'s. §8.6.5.9's black point setting and
//! §14.11.5's output intent are read here because they change what those operands mean.

use pdf_render::Color;
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use crate::black_generation::BlackGeneration;
use crate::colour::{
    ColourSpace, Compositing, Conversion, ConversionContext, GreyReading, Reading, Separations,
};
use crate::icc::{A2b, Rendering};
use crate::refusal::{Refusals, Told};

use super::document_memo::ProfileKey;
use super::icc_spaces::Heard;
use super::named_spaces::{NamedSpace, Under};
use super::overprint::ProcessTints;
use super::report::Unsupported;
use super::run::{name_at, number_at};
use super::{GraphicsState, Interpreter};

/// What Table 57's `/UseBlackPtComp` says, per ISO 32000-2 §8.6.5.9.
///
/// This is the *entry's* value and nothing else. The rendering intent that can override it is
/// [`Intent`], and the two are combined by `GraphicsState::black_point_under` at the moment an
/// object is painted, because §8.6.5.9 states the override as a property of an object rather than
/// as something one operator does to another:
///
/// > If the current render intent of an object is AbsColorimetric then the value of
/// > UseBlackPtComp shall be treated as OFF .
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlackPoint {
    /// `/UseBlackPtComp ON`.
    On,
    /// `/UseBlackPtComp OFF`.
    Off,
    /// `/UseBlackPtComp Default`, which the specification leaves to the processor.
    Default,
}

impl BlackPoint {
    /// Whether to compensate. `Default` does, which is this processor's determination.
    pub(super) fn applies(self) -> bool {
        self != Self::Off
    }
}

/// A rendering intent, per ISO 32000-2 §8.6.5.8 Table 69.
///
/// Each of the four decides something. All four decide which of a profile's "to CIE"
/// transforms a colour goes through — [`Intent::a2b`] is that mapping and `crate::icc::A2b`
/// carries it — and the fourth, `AbsoluteColorimetric`, is also the one §8.6.5.9 makes turn
/// black point compensation off. They are kept apart rather than collapsed into "absolute or not"
/// because §8.6.5.9's override is stated over *the current render intent of an object* and an
/// object's intent is a parameter in its own right. Collapsed, a `ri` of any other name
/// would silently switch black point compensation back on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Intent {
    /// Table 69's `AbsoluteColorimetric`: the one name whose transform is a derivation rather
    /// than a tag, and the one §8.6.5.9 makes turn black point compensation off.
    Absolute,
    /// Table 69's `RelativeColorimetric`, which Table 51 also makes the initial value and
    /// which §8.6.5.8 makes the answer to a name this processor does not recognise.
    ///
    /// **Table 51 and not 52**: the rendering intent is one of §8.4.1's device-*independent*
    /// parameters, and Table 52 is the device-dependent list — flatness, smoothness,
    /// overprint and the rest.
    Relative,
    /// Table 69's `Saturation`.
    Saturation,
    /// Table 69's `Perceptual`.
    Perceptual,
}

impl Intent {
    /// The intent a name selects.
    ///
    /// Table 69 "lists the standard rendering intents that shall be recognised", and §8.6.5.8
    /// disposes of every other name in one sentence:
    ///
    /// > If a PDF processor does not recognise the specified name, it shall use the
    /// > RelativeColorimetric intent by default.
    ///
    /// The name tested is Table 69's. §8.6.5.9 spells the same intent `AbsColorimetric` in its
    /// own prose, and a *file* states what Table 69 defines, so the short spelling is a name
    /// this processor does not recognise and the sentence above sends it to `Relative`.
    pub(super) fn read(name: &[u8]) -> Self {
        match name {
            b"AbsoluteColorimetric" => Self::Absolute,
            b"Saturation" => Self::Saturation,
            b"Perceptual" => Self::Perceptual,
            _ => Self::Relative,
        }
    }

    /// Which of an ICC profile's "to CIE" transforms this intent selects.
    ///
    /// Four names onto four transforms, three of them tags and one a derivation from the
    /// second: `crate::icc::A2b`'s own documentation carries the two clauses that make the
    /// mapping the standard's, and the media white point that tells the two colorimetric
    /// intents apart.
    pub(super) fn a2b(self) -> A2b {
        match self {
            Self::Absolute => A2b::Absolute,
            Self::Relative => A2b::Colorimetric,
            Self::Saturation => A2b::Saturation,
            Self::Perceptual => A2b::Perceptual,
        }
    }
}

impl Interpreter<'_> {
    /// Converts a colour for whatever is being composited into.
    ///
    /// [`convert`] carries the arithmetic. This exists so that the interpreter's own
    /// `compositing` is read in one place: an operator's colour, an image's samples and a
    /// shading's ramp all have to reach the raster in the same quantity, and the other two
    /// take the same value through `crate::image` and `crate::shading`.
    pub(super) fn colour(
        &mut self,
        space: &ColourSpace,
        values: &[f32],
        state: &GraphicsState,
    ) -> Color {
        convert(
            space,
            values,
            state.rendering(),
            (&self.compositing, &self.spots_beside),
            // §11.7.5.3 names a `DeviceCMYK` group, and an `ICCBased` one is not (ADR 2170):
            // the same condition `Conversion::black_generation_in_force` states.
            state
                .black_generation()
                .filter(|_| self.cmyk_group.is_none()),
        )
    }

    /// A solid source is converted in the context of its paint, including a stencil image.
    /// [`SolidSource`] names the families retained; the others paint the colour converted at
    /// selection, and pattern bindings take precedence.
    pub(super) fn solid_colour(&mut self, state: &GraphicsState, fill: bool) -> Color {
        if let Some(tint) = &state.pattern_tint {
            return tint.paint(self, fill);
        }
        let (source, converted) = if fill {
            (state.fill_source.as_ref(), state.fill)
        } else {
            (state.stroke_source.as_ref(), state.stroke_colour)
        };
        let Some(source) = source else {
            return converted;
        };
        self.solid_paint(
            source,
            state.rendering(),
            state.black_generation.as_ref(),
            fill,
        )
    }

    /// Ordinary RGB and bound RGB tints share the existing two full-context slots.
    pub(super) fn rgb_paint(
        &mut self,
        values: [f32; 3],
        rendering: Rendering,
        generation: Option<&std::sync::Arc<BlackGeneration>>,
        fill: bool,
    ) -> Color {
        self.solid_paint(&SolidSource::Rgb(values), rendering, generation, fill)
    }

    /// Source identity and current target context are separate dependencies of solid paint.
    fn solid_paint(
        &mut self,
        source: &SolidSource,
        rendering: Rendering,
        generation: Option<&std::sync::Arc<BlackGeneration>>,
        fill: bool,
    ) -> Color {
        let context = ConversionContext {
            into: &self.compositing,
            rendering,
            output_intent: profile_of(self.output_intent.as_ref()),
            cmyk_group: profile_of(self.cmyk_group.as_ref()),
            black_generation: generation,
            separations: self.separations(),
            spots: &self.spots_beside,
            grey: self.grey,
        };
        self.solid_colours.paint(context, source, fill)
    }

    /// How an object painted under `state` converts its colours.
    ///
    /// Image samples, shading ramps and mesh vertices convert later in `crate::image`,
    /// `crate::shading` and `crate::mesh`, so the parameters in force travel with them.
    /// Solid RGB paint also retains this context when remembering a converted colour.
    /// §11.7.5.3 is the clause that says which parameters those are — "\[t]he rendering intent,
    /// black-generation, undercolour-removal and black point compensation parameters control
    /// certain colour conversions … they may need to be applied earlier than the actual
    /// rendering of colour onto the page".
    pub(super) fn conversion(&self, state: &GraphicsState) -> Conversion {
        self.conversion_under(state.rendering())
            .under_black_generation(state.black_generation.clone())
    }

    /// As [`Interpreter::conversion`], for colours whose black point setting is not the current
    /// state's.
    ///
    /// One caller: a shading pattern's definition, which §11.6.7 evaluates under the graphics
    /// state the content stream *began* with rather than the one the `scn` or the mark is in.
    /// Split out rather than inlined there so that the compositing target is still read in one
    /// place — see [`Interpreter::colour`].
    pub(super) fn conversion_under(&self, rendering: Rendering) -> Conversion {
        // The page's §14.11.5 intent goes with the target and the black point, because the
        // three routes named above parse their own `/ColorSpace` after this interpreter has
        // handed the work over, and a device space parsed without the intent is the assumed
        // press beside a fill drawn through the document's own (ADR 1008).
        Conversion::new(self.compositing.clone(), rendering)
            .under_output_intent(self.output_intent.as_ref())
            .under_grey(self.grey)
            .within_cmyk_group(self.cmyk_group.as_ref())
            .under_separations(self.separations())
            .beside(self.spots_beside.clone())
    }

    /// What an operator's colour space is read under here: the page's §14.11.5 intent, §11.7.2's
    /// redefinition of `DeviceCMYK` in the group being painted, and §10.8.3's simulation. One
    /// construction for `cs` and for `g`, `rg` and `k`, so that the two routes ADR 1001 makes one
    /// colour cannot be read under two readings.
    pub(super) fn reading(&self) -> Reading<'_> {
        Reading::new(self.output_intent.as_ref())
            .under_grey(self.grey)
            .within_cmyk_group(self.cmyk_group.as_ref())
            .under_separations(self.separations())
    }

    /// The reading of the `DeviceCMYK` family `space` is, or holds as a component, where it is
    /// selected here, for a source painted later under [`read_where_painted`] (ADR 2276).
    pub(super) fn device_cmyk_selected(&self, space: &ColourSpace) -> Option<ColourSpace> {
        let readings = self.device_cmyk_readings();
        if readings.reads(space) {
            Some(space.clone())
        } else {
            readings.held_by(space).cloned()
        }
    }

    /// The two allocations `DeviceCMYK` is read as here, for [`SolidSource::selected`].
    fn device_cmyk_readings(&self) -> DeviceCmykReadings<'_> {
        DeviceCmykReadings {
            group: profile_of(self.cmyk_group.as_ref()),
            intent: profile_of(self.output_intent.as_ref()),
        }
    }

    /// The profile identity of [`Interpreter::cmyk_group`], which [`Interpreter::icc_spaces`] is
    /// keyed by beside the object: an `ICCBased` space whose profile does not parse is its
    /// `/Alternate`, and an alternate of `/DeviceCMYK` is redefined inside such a group, so the
    /// one object read inside and outside it can be two spaces (ADR 2012).
    pub(super) fn cmyk_group_identity(&self) -> Option<u128> {
        self.cmyk_group
            .as_ref()
            .and_then(ColourSpace::profile_identity)
    }

    /// A page or group `/CS` entry parsed against no resource dictionary, as
    /// `transparency::press::press_for_entry` parses it, remembered in [`Interpreter::icc_spaces`] where
    /// it is `[/ICCBased <stream>]` and its profile parsed: a group is painted at each of its
    /// `Do`s, and a profile is what costs to read (ADR 1813). Only a parsed profile is
    /// remembered, because it alone is the same space under every reading.
    ///
    /// What the reading had to say is said here, whichever reading came first (ADR 10476).
    pub(super) fn blending_space_of(&mut self, entry: &Object) -> Option<ColourSpace> {
        let named = "a transparency group's /CS";
        let stated = Stated::of(entry);
        let key = stated.map(|stated| (stated.id(), self.cmyk_group_identity()));
        if let Some(key) = key
            && let Some(Heard {
                space: space @ ColourSpace::Icc { .. },
                told,
            }) = self.remembered_space(key)
        {
            self.note_refused_named(named, &told);
            return Some(space);
        }
        let refusals = Refusals::new();
        let space = ColourSpace::parse_under(
            self.document,
            entry,
            &Dictionary::new(),
            Reading::new(None).reporting_to(&refusals),
        );
        let told = refusals.take();
        self.note_refused_named(named, &told);
        if let (Some(stated), Some(key), Some(parsed @ ColourSpace::Icc { .. })) =
            (stated, key, space.as_ref())
            && stated.is_icc_based(self.document)
        {
            self.remember_space(key, parsed, told);
        }
        space
    }

    /// Says what reading the `/CS` of a page's or a group's attributes has to say, where it is an
    /// array: a name is a device space, which no file can damage. The compositing reads the entry for
    /// itself, in functions that hold no report.
    pub(super) fn hear_blending_space(&mut self, entry: &Object) {
        if matches!(self.document.resolve(entry), Object::Array(_)) {
            let _space = self.blending_space_of(entry);
        }
    }

    /// The space [`Interpreter::icc_spaces`] holds under `key`, or else the one an earlier page
    /// of this document parsed under it, which is then held here too.
    ///
    /// The open document's memo holds only a space whose profile parsed, which is the same space
    /// on every page (`DocumentMemo::keep_profile` says why an `/Alternate` is not), so a page
    /// turned to reads a profile its predecessor read once (review 2327 H02, ADR 3999).
    fn remembered_space(&mut self, key: (ObjectId, Option<u128>)) -> Option<Heard> {
        if let Some(heard) = self.icc_spaces.get(&key) {
            return Some(heard.clone());
        }
        let memo = self.across?.memo();
        let (space, told) = memo.profile(self.document, ProfileKey::Space(key.0, key.1))?;
        let heard = Heard { space, told };
        self.icc_spaces.keep(key, heard.clone());
        Some(heard)
    }

    /// Holds `space` in [`Interpreter::icc_spaces`] under `key`, and in the open document's memo
    /// where its profile parsed, each with what reading it `told`.
    fn remember_space(
        &mut self,
        key: (ObjectId, Option<u128>),
        space: &ColourSpace,
        told: Vec<Told>,
    ) {
        if let Some(fonts) = self.across {
            let key = ProfileKey::Space(key.0, key.1);
            fonts.memo().keep_profile(self.document, key, space, &told);
        }
        let space = space.clone();
        self.icc_spaces.keep(key, Heard { space, told });
    }

    /// §10.8.3's separation simulation as the reader of this interpretation asked for it.
    ///
    /// The clause conditions itself on a person's request — "\[i]f it is important for the
    /// colours of the display for a PDF, on a device that normally would not be used to
    /// produce separations, to more closely match those produced when using separations" — and
    /// no document states one, so the answer comes from the view state and from nowhere else
    /// (ADR 1228, ADR 1229).
    pub(super) fn separations(&self) -> Separations {
        if self.view.separation_simulation() {
            Separations::Simulated
        } else {
            Separations::Alternate
        }
    }

    /// Records, for the page's separation, the spot colourants a mark in `space` paints that
    /// have no plane on this run.
    ///
    /// Asked per painting operator, for each part it paints — a path's fill and stroke, a
    /// show-text operator's glyphs, an image mask — which is the condition's own grain: a
    /// colourant the page names and no mark paints costs nothing, and one a mark paints reverts to
    /// its alternate colour space there (§11.7.3's second bullet) and is named for it. Once per
    /// operator rather than per glyph, and inlined, so that every run without spot planes — every
    /// run a backend draws — pays one discriminant test per operator. ADR 1311 section 5.
    ///
    /// `pattern` is the part's pattern where its colour is one. A shading pattern's colours are in
    /// the shading's own Table 77 `/ColorSpace` rather than in the part's `Pattern` space, so its
    /// colourants are asked of that space; a tiling pattern's cell is a content stream whose own
    /// operators ask for themselves.
    #[inline]
    pub(super) fn note_colourants_without_a_plane(
        &mut self,
        space: &ColourSpace,
        pattern: Option<&super::pattern::PatternPaint>,
    ) {
        if !self.of_the_intent.is_empty() {
            self.hear_the_intent_of_a_paint(space, pattern);
        }
        if let Compositing::Subtractive(_, _, spots) = &self.compositing
            && !spots.is_empty()
        {
            self.record_colourants_without_a_plane(space);
            if let Some(super::pattern::PatternPaint::Shading(shading)) = pattern {
                let (object, resources) = shading.stated_space();
                self.note_shading_colourants_without_a_plane(object, resources);
            }
        }
    }

    /// Says what there is to say of the page's output intent where it decides a colour of `space`,
    /// which is being painted (§14.11.5, ADR 10523).
    pub(super) fn hear_the_intent(&mut self, space: &ColourSpace) {
        if self.of_the_intent.is_empty() {
            return;
        }
        let told = self.what_the_intent_says_of(space);
        self.note_refused_named(OF_THE_INTENT, &told);
    }

    /// What there is to say of the page's output intent where a colour of `space` is painted.
    fn what_the_intent_says_of(&self, space: &ColourSpace) -> Vec<Told> {
        self.of_the_intent
            .iter()
            .filter(|news| space.an_intent_decides(news.components, self.output_intent.as_ref()))
            .map(|news| news.told)
            .collect()
    }

    /// The same for one part of a painting operator, whose colours are in `space` or, where its
    /// colour is a pattern, in the pattern's.
    ///
    /// Inside an uncoloured cell or glyph nothing is asked: the colour poured through it is the
    /// pattern's underlying one, or the text's, and was asked where it was painted from.
    #[inline(never)]
    fn hear_the_intent_of_a_paint(
        &mut self,
        space: &ColourSpace,
        pattern: Option<&super::pattern::PatternPaint>,
    ) {
        if self.uncoloured {
            return;
        }
        match pattern {
            None => self.hear_the_intent(space),
            Some(super::pattern::PatternPaint::Shading(shading)) => {
                let (object, resources) = shading.stated_space();
                self.hear_the_intent_of_a_shading(object, resources);
            }
            // A coloured cell's own operators ask for themselves.
            Some(super::pattern::PatternPaint::Tiling(_)) => {}
        }
    }

    /// The same for a mark whose colours are in the `/ColorSpace` `dict` states.
    ///
    /// The answer is remembered by that entry (`super::named_spaces`), because the space is read to ask
    /// and an image is drawn as often as its page says, while its samples are converted once.
    fn hear_the_intent_of_an_entry(&mut self, dict: &Dictionary, resources: &Dictionary) {
        if self.of_the_intent.is_empty() || self.uncoloured {
            return;
        }
        let Some(entry) = dict.get("ColorSpace") else {
            return;
        };
        let under = Under::of(
            self.output_intent.as_ref(),
            self.cmyk_group.as_ref(),
            self.grey,
            self.separations(),
        );
        let remembered = under
            .as_ref()
            .and_then(|under| self.named_spaces.of_the_intent(resources, under, entry));
        // not a repair: what is not remembered of a space is asked of it here.
        let told = remembered.unwrap_or_else(|| {
            #[cfg(test)]
            super::named_spaces::tests::count_a_read();
            let stated = self.document.resolve(entry);
            // not a repair: a space that is not read is reported where the image or shading is built.
            let space = ColourSpace::parse_under(self.document, &stated, resources, self.reading());
            let told: std::sync::Arc<[Told]> = space
                .map_or_else(Vec::new, |space| self.what_the_intent_says_of(&space))
                .into();
            if let Some(under) = &under {
                self.named_spaces.keep_of_the_intent(
                    resources,
                    under,
                    entry.clone(),
                    std::sync::Arc::clone(&told),
                );
            }
            told
        });
        self.note_refused_named(OF_THE_INTENT, &told);
    }

    /// The same for a shading as a resource names it.
    fn hear_the_intent_of_a_shading(&mut self, shading: &Object, resources: &Dictionary) {
        if self.of_the_intent.is_empty() {
            return;
        }
        match self.document.resolve(shading) {
            Object::Dictionary(dict) => self.hear_the_intent_of_an_entry(&dict, resources),
            Object::Stream(stream) => self.hear_the_intent_of_an_entry(&stream.dict, resources),
            // not a repair: a shading that is neither is reported where it is built.
            _ => {}
        }
    }

    /// The same for a page's or an isolated group's `/CS`: one of `DeviceCMYK` is composited in the
    /// press the intent describes (§11.4.7), unless a default or a CMYK group around it answers.
    pub(super) fn hear_the_intent_as_a_press(&mut self, entry: &Object, resources: &Dictionary) {
        if self.of_the_intent.is_empty() || self.cmyk_group.is_some() {
            return;
        }
        let none = Dictionary::new();
        if !matches!(
            ColourSpace::parse(self.document, entry, &none),
            Some(ColourSpace::Cmyk)
        ) {
            return;
        }
        let device = Object::Name(Name::new(b"DeviceCMYK".to_vec()));
        if let Some(space) = ColourSpace::parse(self.document, &device, resources) {
            self.hear_the_intent(&space);
        }
    }

    /// [`Interpreter::note_colourants_without_a_plane`]'s cold half.
    #[inline(never)]
    fn record_colourants_without_a_plane(&mut self, space: &ColourSpace) {
        let named = self.compositing.spots().without_a_plane(space);
        self.without_a_plane.extend(named);
    }

    /// The same, for a mark whose colours are in a space of its own rather than the graphics
    /// state's: an image's §8.9.5.1 Table 87 `/ColorSpace`, and a shading's §8.7.4.3 Table 77
    /// `/ColorSpace` for `sh` and for a shading pattern.
    ///
    /// Both are parsed past the interpreter, in `crate::image` and `crate::shading`, which is
    /// why the interpreter reads the entry again here — and only where the page named a
    /// colourant past the planes, so that every other run, separated or not, parses nothing
    /// more than it did. A space that does not parse names no colourant; the image or the
    /// shading reports it where it is built.
    pub(super) fn note_stated_colourants_without_a_plane(
        &mut self,
        dict: &Dictionary,
        resources: &Dictionary,
    ) {
        self.hear_the_intent_of_an_entry(dict, resources);
        if self.compositing.spots().has_colourants_without_a_plane() {
            let stated = self.document.get_key(dict, "ColorSpace");
            if let Some(space) = ColourSpace::parse(self.document, &stated, resources) {
                self.record_colourants_without_a_plane(&space);
            }
        }
    }

    /// [`Interpreter::note_colourants_without_a_plane`] for an image that was drawn: a stencil's
    /// colourants are the fill colour's — §8.9.6.2's stencil "does not specify colours" — and any
    /// other image's are its own Table 87 `/ColorSpace`'s (ADR 8038).
    pub(super) fn note_image_colourants(
        &mut self,
        stencil: bool,
        dict: &Dictionary,
        resources: &Dictionary,
        state: &GraphicsState,
    ) {
        if stencil {
            self.note_colourants_without_a_plane(&state.fill_space, None);
        } else {
            self.note_stated_colourants_without_a_plane(dict, resources);
        }
    }

    /// [`Interpreter::note_stated_colourants_without_a_plane`] for a shading as a resource
    /// names it: a dictionary for types 1 to 3, a stream for the meshes (§8.7.4.5.1).
    pub(super) fn note_shading_colourants_without_a_plane(
        &mut self,
        shading: &Object,
        resources: &Dictionary,
    ) {
        if !self.compositing.spots().has_colourants_without_a_plane() {
            self.hear_the_intent_of_a_shading(shading, resources);
            return;
        }
        match self.document.resolve(shading) {
            Object::Dictionary(dict) => {
                self.note_stated_colourants_without_a_plane(&dict, resources);
            }
            Object::Stream(stream) => {
                self.note_stated_colourants_without_a_plane(&stream.dict, resources);
            }
            // not a repair: a shading that is neither names no colourant, and `sh` or the
            // pattern reports it where it is built.
            _ => {}
        }
    }

    /// Whether this run carries one of §10.8.3's spot planes (ADR 1311).
    pub(super) fn on_a_spot_plane(&self) -> bool {
        matches!(
            self.compositing,
            Compositing::Subtractive(crate::colour::Plane::Spot(_), ..)
        )
    }

    /// What an isolated group composites in, with the simulated device's spot colourants
    /// passing through it.
    ///
    /// §11.7.3 gives a group two ways to treat a spot colour and this tree takes the first:
    ///
    /// > The group shall maintain a separate colour value for each spot colour component,
    /// > independently of the group's colour space. In effect, the spot colour passes directly
    /// > through the group hierarchy to the device, with no colour conversions performed.
    /// > However, it shall still be subject to blending and compositing with other objects that
    /// > use the same spot colour.
    ///
    /// So on a spot plane the group's `/CS` changes nothing — the plane is composited through it
    /// as it stands, which is `None` here — and on a process plane the group's own space is
    /// [`Interpreter::group_compositing`]'s answer, whatever its component count: the device's
    /// spot colourants ride beside it on [`Interpreter::spots_beside`], so a spot mark inside a
    /// `/DeviceRGB` group paints the group's process components white and its own plane its tint
    /// (ADR 1329).
    ///
    /// **What the group does change on a spot plane is which names are the device's.** §11.7.3
    /// has a `Separation` or `DeviceN` naming a process colourant revert "\[i]f any other colour
    /// space has been specified for the group", and the process plane asks that of the group's
    /// space; the spot plane, drawing the same group in its own compositing, is told the same
    /// answer through [`crate::colour::DeviceSpots::outside_native`], so a `DeviceN` naming
    /// `Cyan` beside a spot colourant reverts on every plane or on none.
    pub(super) fn spot_group_compositing(
        &mut self,
        group: &super::transparency::TransparencyGroup,
        resources: &Dictionary,
        rendering: Rendering,
        changed: bool,
        tint_source: bool,
    ) -> Option<Compositing> {
        if self.on_a_spot_plane() {
            if self
                .group_compositing(group, resources, rendering, changed, tint_source)
                .is_some()
                && let Compositing::Subtractive(plane, press, spots) = &self.compositing
            {
                self.compositing = Compositing::Subtractive(
                    *plane,
                    std::sync::Arc::clone(press),
                    spots.outside_native(),
                );
            }
            return None;
        }
        self.group_compositing(group, resources, rendering, changed, tint_source)
    }

    /// Sets a colour space, which decides how the operands of `sc`/`scn` are read.
    ///
    /// The space itself is kept rather than only its component count, so that `Separation`
    /// and `DeviceN` colours go through their tint transform and `Indexed` ones through
    /// their table. Reading them by component count alone treats a single ink tint as a
    /// grey level, which is a plausible and wrong colour.
    pub(super) fn set_colour_space(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        state: &mut GraphicsState,
        fill: bool,
    ) {
        let Some(name) = name_at(operands, 0) else {
            return;
        };

        let entry = self.resource_entry(resources, "ColorSpace", &name);

        // A name this dictionary has been asked for before, first because it is the common case and
        // the cheapest: no `ICCBased` space is held here, so the table below still answers for those.
        // Only a name the table states is asked for: a device family's own name costs no parse.
        let under = entry.as_ref().and_then(|_| {
            Under::of(
                self.output_intent.as_ref(),
                self.cmyk_group.as_ref(),
                self.grey,
                self.separations(),
            )
        });
        let named = || format!("/{}", String::from_utf8_lossy(name.as_bytes()));
        if let Some(under) = &under
            && let Some(NamedSpace {
                space,
                initial,
                told,
            }) = self.named_spaces.get(resources, under, &name).cloned()
        {
            if let Some(told) = told {
                self.note_refused_named(&named(), &told);
            }
            self.take_colour_space(space, &initial, state, fill, false);
            return;
        }

        // An `ICCBased` space whose profile is used is remembered by its stream, whatever dictionary
        // names it: see [`Interpreter::icc_spaces`].
        // **The table is asked before the shape is tested**, and the order is the whole cost
        // argument: a hit is one map lookup, and [`is_icc_based`] — which resolves the array
        // and so copies it — runs once per *distinct* object rather than once per operator.
        //
        // **Both ways a resource dictionary states the array are remembered** — behind a
        // reference, and written in place as `/Cs1 [/ICCBased 5 0 R]` — because the second is
        // as much a pure function of its stream as the first. Remembering only the first left
        // the owner's `demo_heavy_engineering_A1.pdf` reading its profile again at each of its
        // 1 288 210 `CS` operators: 17.7 G of its 68.7 G interpretation instructions (25.7%,
        // 13.4 G of them `icc::Profile::parse`) under `examples/callgrind_interpret`. ADR 1813.
        let stated = entry.as_ref().and_then(Stated::of);
        if let Some(id) = stated.map(Stated::id)
            && let Some(Heard { space, told }) =
                self.remembered_space((id, self.cmyk_group_identity()))
        {
            if !told.is_empty() {
                self.note_refused_named(&named(), &told);
            }
            let initial = space.initial_colour();
            self.take_colour_space(space, &initial, state, fill, true);
            return;
        }

        // What the colour layer refused on the way is left in `refusals` and noted below, once
        // per resource and reason by the report's own set (review 2495's L08, ADR 5958).
        let refusals = Refusals::new();
        #[cfg(test)]
        super::named_spaces::tests::count_a_read();
        let space = ColourSpace::parse_under(
            self.document,
            &Object::Name(name.clone()),
            resources,
            self.reading().reporting_to(&refusals),
        );
        let told = refusals.take();
        if !told.is_empty() {
            self.note_refused_named(&named(), &told);
        }
        // Where the profile is not used, Table 65's alternate is drawn, and what a device space
        // there means is the dictionary's to say (§8.6.5.6): such a space is held by its name, as
        // any other is (ADR 10525).
        let of_a_profile = matches!(space, Some(ColourSpace::Icc { .. }))
            && stated.is_some_and(|stated| stated.is_icc_based(self.document));
        if let (Some(stated), Some(parsed)) = (stated, space.as_ref())
            && of_a_profile
        {
            self.remember_space(
                (stated.id(), self.cmyk_group_identity()),
                parsed,
                told.clone(),
            );
        }
        // §8.6.8's initial colour is the *selected* family's, which a default or an output
        // intent standing in for a device family does not change: `initial_colour_of` says why.
        let (space, initial) = if let Some(space) = space {
            let initial =
                space.initial_colour_of(self.document, &Object::Name(name.clone()), resources);
            if let Some(under) = &under
                && !of_a_profile
            {
                let read = NamedSpace {
                    space: space.clone(),
                    initial: initial.clone(),
                    told: (!told.is_empty()).then(|| told.into()),
                };
                self.named_spaces.keep(resources, under, name, read);
            }
            (space, initial)
        } else {
            // Not one of §8.6's spaces as far as this reader can tell, so nothing says what its
            // numbers are: they are read as `DeviceGray`, and the page says so.
            self.note(Unsupported::ColourSpace {
                name: named(),
                refusal: None,
            });
            let space = ColourSpace::Gray;
            let initial = space.initial_colour();
            (space, initial)
        };

        self.take_colour_space(space, &initial, state, fill, false);
    }

    /// Notes what the colour layer refused reading the `/ColorSpace` that `holder`'s dictionary
    /// states — an image's or a shading's — as [`Interpreter::set_colour_space`] notes a `cs`
    /// operand's, one entry per name and reason (review 2495's L08, ADRs 5958 and 6009).
    ///
    /// Named by the resource name where the entry is one, which is the name a `cs` of the same
    /// space is noted under, and otherwise by `label`, the object that states it.
    pub(super) fn note_refused_space(&mut self, holder: &Object, label: &str, refused: &[Told]) {
        if refused.is_empty() {
            return;
        }
        let entry = match self.document.resolve(holder) {
            Object::Dictionary(dict) => self.document.get_key(&dict, "ColorSpace"),
            Object::Stream(stream) => self.document.get_key(&stream.dict, "ColorSpace"),
            _ => Object::Null,
        };
        let name = match &entry {
            Object::Name(name) => format!("/{}", String::from_utf8_lossy(name.as_bytes())),
            _ => format!("{label}'s /ColorSpace"),
        };
        self.note_refused_named(&name, refused);
    }

    /// An image's refusals, under the resource name an inline image's `/CS` gave where it gave
    /// one (`crate::inline_image::Scan::colour_space_resource`), and otherwise as
    /// [`Self::note_refused_space`] names them from the image's own dictionary (ADR 6174).
    pub(super) fn note_refused_image_space(
        &mut self,
        stream: &std::sync::Arc<pdf_syntax::Stream>,
        (label, space_resource): (&str, Option<&Name>),
        refused: &[Told],
    ) {
        match space_resource {
            Some(resource) => self.note_refused_named(
                &format!("/{}", String::from_utf8_lossy(resource.as_bytes())),
                refused,
            ),
            None => self.note_refused_space(
                &Object::Stream(std::sync::Arc::clone(stream)),
                label,
                refused,
            ),
        }
    }

    /// The same, under a name the caller already has: an inline image's resource, which its
    /// expanded dictionary no longer states (ADR 6174).
    ///
    /// A repair is not a refusal: the space is drawn, and the class is said beside the page's
    /// other tolerances ([`Interpreter::say_repair`]'s report half; the colour layer has put it on
    /// the document's channel itself, ADR 10418).
    pub(super) fn note_refused_named(&mut self, name: &str, refused: &[Told]) {
        for told in refused {
            match told {
                Told::Refused(refusal) => self.note(Unsupported::ColourSpace {
                    name: name.to_owned(),
                    refusal: Some(*refusal),
                }),
                Told::Repaired(class) => self.unsupported.repair(class),
            }
        }
    }

    /// Puts a space into the graphics state, with §8.6.8's initial colour.
    ///
    /// Split out of [`Interpreter::set_colour_space`] so that a space answered from
    /// [`Interpreter::icc_spaces`] and one parsed on the spot take exactly the same path: a
    /// memo that skipped this would set the space and leave the *previous* space's colour, and
    /// the clause is explicit that it must not.
    ///
    /// `remembered` is a space [`Interpreter::icc_spaces`] answered, whose allocation a group's
    /// own space may share, so only the output intent's is evidence that it is the `DeviceCMYK`
    /// family ([`DeviceCmykReadings`]); a parsed `ICCBased` profile is a fresh allocation and
    /// reads as the family only where its `/Alternate` stood in for it.
    fn take_colour_space(
        &mut self,
        space: ColourSpace,
        initial: &[f32],
        state: &mut GraphicsState,
        fill: bool,
        remembered: bool,
    ) {
        // §8.6.8: `cs` and `CS` "shall also set the current colour to its initial value,
        // which depends on the colour space". Omitting this leaves the previous space's
        // colour in place, which shows up as content painted in the wrong colour — and the
        // initial value is *not* simply black: `ColourSpace::initial_colour` carries the
        // clause's five cases, of which a `Separation`'s full ink and an `Indexed` space's
        // entry 0 are the two that are usually some other colour entirely, and
        // `ColourSpace::initial_colour_of` the selected device family's where a default or an
        // output intent stands in for it.
        //
        // A `Pattern` space is the sixth case and has no components: its initial colour "shall
        // be a pattern object that causes nothing to be painted", which is a fully transparent
        // paint here, and the pattern the previous `scn` set has to go with it.
        let colour = if initial.is_empty() {
            Color::TRANSPARENT
        } else {
            self.colour(&space, initial, state)
        };
        let readings = if remembered {
            self.device_cmyk_readings().intent_only()
        } else {
            self.device_cmyk_readings()
        };
        let source = SolidSource::selected(&space, initial, readings);
        self.seed_solid_colour(state, fill, source.as_ref(), colour);
        if fill {
            state.fill_source = source;
            state.fill_tints = cmyk_tints(&space, initial);
            state.fill_space = space;
            state.fill = colour;
            state.fill_pattern = None;
        } else {
            state.stroke_source = source;
            state.stroke_tints = cmyk_tints(&space, initial);
            state.stroke_space = space;
            state.stroke_colour = colour;
            state.stroke_pattern = None;
        }
    }

    /// Sets a colour from `sc`/`scn` operands, interpreting them by component count.
    pub(super) fn set_colour(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        state: &mut GraphicsState,
        fill: bool,
    ) {
        // A trailing name means a pattern rather than a colour.
        if let Some(name) = operands.iter().find_map(Object::as_name) {
            // Numeric operands alongside the name are the colour an *uncoloured* tiling
            // pattern is poured through, in the pattern's underlying space.
            let tint: Vec<f32> = (0..operands.len())
                .filter_map(|index| number_at(operands, index))
                .collect();
            let pattern = self.pattern(name, resources, &tint, state, fill);
            if fill {
                state.fill_pattern = pattern;
                state.fill_tints = None;
            } else {
                state.stroke_pattern = pattern;
                state.stroke_tints = None;
            }
            return;
        }

        // §8.6.8 of `SCN` and `scn` in a `Pattern` space: "name shall be the name of an entry
        // in the Pattern subdictionary of the current resource dictionary", and §8.7.1 says
        // such a space uses "pattern objects as the equivalent of colour values instead of the
        // numeric component values used with other spaces". Numbers with no name therefore
        // select no pattern and name no colour — not one in the underlying space, which is the
        // colour an uncoloured pattern is poured through *with* its name, and not the black a
        // `Pattern` space's conversion falls back on. The colour in force stays, which is
        // [`Unsupported::ColourOperands`]'s answer to operands that state no colour, and the page
        // says so (ADR 3450).
        let selected = if fill {
            &state.fill_space
        } else {
            &state.stroke_space
        };
        if matches!(selected, ColourSpace::Pattern { .. }) {
            let given = (0..operands.len())
                .filter(|index| number_at(operands, *index).is_some())
                .count();
            if given > 0 {
                self.note(Unsupported::PatternOperands {
                    stroking: !fill,
                    given,
                });
            }
            return;
        }

        // Setting an ordinary colour clears any pattern the space had selected.
        if fill {
            state.fill_pattern = None;
        } else {
            state.stroke_pattern = None;
        }

        let space = if fill {
            &state.fill_space
        } else {
            &state.stroke_space
        };
        let values: Vec<f32> = (0..operands.len())
            .filter_map(|index| number_at(operands, index))
            .collect();

        // Whether the selection of the current space read it as the `DeviceCMYK` family
        // (`take_colour_space`), which a whole `ICCBased` space cannot say of itself.
        let selected_as_family = matches!(
            if fill {
                &state.fill_source
            } else {
                &state.stroke_source
            },
            Some(SolidSource::Cmyk(_))
        );
        // Where the operand count disagrees with the declared space, the operands win:
        // producers get `/CS` wrong more often than they get the operand count wrong, and
        // a device space with a matching component count is the likeliest intent — the
        // device space *as this page defines it*, so that the recovery lands on the same
        // colour the matching `g`, `rg` or `k` would have.
        // The space the operands were actually read in, which is the current colour space
        // §11.7.4.3 NOTE 2 means and is not always the one `cs` selected — see the recovery
        // above. [`Interpreter::overprint_blend`] asks §8.6.7's question of it.
        let (colour, read_in, named_profile) = match (values.len(), space.components()) {
            (0, _) => return,
            (given, expected) if given == expected => {
                let space = space.clone();
                let named_profile = matches!(space, ColourSpace::Icc { .. }) && !selected_as_family;
                (self.colour(&space, &values, state), space, named_profile)
            }
            (given @ (1 | 3 | 4), _) => {
                // §8.6.8's count is the current space's; a device space with this many is this
                // reader's reading of the producer's intent, logged as such (ADR 3541).
                self.record_repair(&crate::repair::COLOUR_OPERANDS_DO_NOT_FIT_THE_SPACE);
                let family = match given {
                    1 => "DeviceGray",
                    3 => "DeviceRGB",
                    _ => "DeviceCMYK",
                };
                let space = self.device_space(family, resources);
                (self.colour(&space, &values, state), space, false)
            }
            (given, takes) => {
                self.record_repair(&crate::repair::COLOUR_OPERANDS_DO_NOT_FIT_THE_SPACE);
                self.note(Unsupported::ColourOperands {
                    stroking: !fill,
                    given,
                    takes,
                });
                return;
            }
        };

        let tints = cmyk_tints(&read_in, &values);
        let readings = if named_profile {
            DeviceCmykReadings::default()
        } else {
            self.device_cmyk_readings()
        };
        let source = SolidSource::selected_owned(read_in, &values, readings);
        self.seed_solid_colour(state, fill, source.as_ref(), colour);
        if fill {
            state.fill = colour;
            state.fill_source = source;
            state.fill_tints = tints;
        } else {
            state.stroke_colour = colour;
            state.stroke_source = source;
            state.stroke_tints = tints;
        }
    }

    /// Resolves a device colour space to what the document says it means.
    ///
    /// The ranking — §8.6.5.6's default, then §14.11.5's output intent, then the device space
    /// itself — is `ColourSpace::device_family`'s, and it is the same function `cs` reaches
    /// through `ColourSpace::parse_with_output_intent`, so an operator that sets a device space
    /// and a colour together and one that names the space first cannot be two conversions:
    /// `1 0 0 0 k` and `/DeviceCMYK cs 1 0 0 0 scn` are one colour on a page with an output
    /// intent (ADR 1001).
    ///
    /// A `/Default` entry that is refused or repaired is said under the family's name, the entry
    /// `cs` with that name would make, so a page that does both says it once (ADR 10524).
    pub(super) fn device_space(&mut self, name: &str, resources: &Dictionary) -> ColourSpace {
        let named = Object::Name(Name::new(name.as_bytes().to_vec()));
        let refusals = Refusals::new();
        // not a repair: a caller's own name for a device space, not an entry the file states.
        let space = ColourSpace::parse_under(
            self.document,
            &named,
            resources,
            self.reading().reporting_to(&refusals),
        )
        // not a repair: a family name always resolves, so this answers only a caller naming
        // something that is not one — a device space rather than a panic, for a name this function
        // is never handed.
        .unwrap_or(match name {
            "DeviceGray" => ColourSpace::Gray,
            "DeviceCMYK" => ColourSpace::Cmyk,
            _ => ColourSpace::Rgb,
        });
        let told = refusals.take();
        if !told.is_empty() {
            self.note_refused_named(&format!("/{name}"), &told);
        }
        space
    }
}

impl Interpreter<'_> {
    /// Assigns a colour to the fill or stroke slot, along with the space that set it.
    ///
    /// `g`, `rg` and `k` set a device space and a colour in one operator, so they replace
    /// whatever `cs` had selected — including a pattern.
    pub(super) fn assign_colour(
        &mut self,
        state: &mut GraphicsState,
        fill: bool,
        colour: Color,
        space: ColourSpace,
        values: &[f32],
    ) {
        let source = SolidSource::selected(&space, values, self.device_cmyk_readings());
        self.seed_solid_colour(state, fill, source.as_ref(), colour);
        let tints = cmyk_tints(&space, values);
        if fill {
            state.fill = colour;
            state.fill_source = source;
            state.fill_space = space;
            state.fill_pattern = None;
            state.fill_tints = tints;
        } else {
            state.stroke_colour = colour;
            state.stroke_source = source;
            state.stroke_space = space;
            state.stroke_pattern = None;
            state.stroke_tints = tints;
        }
    }

    fn seed_solid_colour(
        &mut self,
        state: &GraphicsState,
        fill: bool,
        source: Option<&SolidSource>,
        colour: Color,
    ) {
        if let Some(source) = source {
            let held = SolidColour {
                conversion: self.conversion(state),
                source: source.clone(),
                colour,
            };
            if fill {
                self.solid_colours.fill = Some(held);
            } else {
                self.solid_colours.stroke = Some(held);
            }
        }
    }
}

/// §8.6.7's "tint value defined within the PDF file", where the current colour is a
/// `DeviceCMYK` one the content stream stated directly, or one in a four-component `ICCBased`
/// space that §8.6.5.7's implicit conversion makes `DeviceCMYK` on a press of its own profile.
///
/// `None` is every other case, and each is a case Table 146 answers with `C_s` in all three of
/// its columns. Only its first row — "DeviceCMYK , specified directly, not in a sampled image"
/// — has an `OP true, OPM 1` cell that is not the source colour, and §8.6.7 draws the same
/// boundary in words: non-zero overprint mode "shall apply only to painting operations that
/// use the current colour in the graphics state when the current colour space is DeviceCMYK",
/// and "shall not, however, apply to the painting of images or shadings".
///
/// **A `Separation` or `DeviceN` that reverts to a `DeviceCMYK` alternate is this case**, and
/// the alternate's four components are the tints. §11.7.4.3 NOTE 2 says which space the
/// condition is asked of:
///
/// > In the previous descriptions, the term current colour space refers to the colour space
/// > used for a painting operation. This can be specified by the current colour space
/// > parameter in the graphics state (see 8.6.2, "Colour values"), implicitly by colour
/// > operators such as rg (8.6.8, "Colour operators"), or by the ColorSpace entry of an image
/// > XObject (8.9.5, "Image dictionaries"). In the case of an Indexed space, it refers to the
/// > base colour space (see 8.6.6.3, "Indexed colour spaces"); likewise for Separation and
/// > DeviceN spaces that revert to their alternate colour space, as described under 8.6.6.4,
/// > "Separation colour spaces" and 8.6.6.5, "DeviceN colour spaces".
///
/// A [`ColourSpace::Separation`] here is precisely such a space — the variants that do not
/// revert are `AllColourants`, `NoColourant` and `Simulated` — so its alternate is the current
/// colour space the first bullet and §8.6.7 both name, and the zero test is asked of the four
/// numbers that alternate receives. §8.6.7's EXAMPLE is what settles it rather than any
/// inference: under `OP true` and `OPM 1` it makes `0.2 0.3 0.0 1.0 k` *equivalent* to
/// `0.2 0.3 1.0 scn` in a `DeviceN` whose alternate is `DeviceCMYK`, and two operators the
/// clause calls equivalent may not take different blend functions. §8.6.7's other sentence
/// bounds the same reading from the other side: determination of whether a tint is zero
/// "shall be made on the tint value defined within the PDF file, before quantisation into a
/// device tint value for the output device" — a floating-point requirement about *precision*,
/// which the tint transform's output satisfies. ADR 1241, amending ADR 1157.
///
/// A [`ColourSpace::Indexed`] is the NOTE's first case: its base is the current colour space,
/// and the four numbers the first bullet tests are the table entry the index selects —
/// `ColourSpace::entry_of`, the same lookup that colours the mark — so `0 sc` over a
/// `DeviceCMYK` table whose entry 0 is `0.9 0 0 0` is the colour `0.9 0 0 0 k` is. An
/// `Indexed` base may itself be a `Separation` or `DeviceN` space that reverts (§8.6.6.3), and
/// the recursion asks that one the same question (ADR 3449).
#[expect(
    clippy::doc_markdown,
    reason = "the table cell and the clause sentences above are quotations, and a quotation \
              may not gain backticks"
)]
fn cmyk_tints(space: &ColourSpace, values: &[f32]) -> Option<ProcessTints> {
    match space {
        // not a repair: an operand-count check that yields no tints, not a default substituted.
        ColourSpace::Cmyk => <[f32; 4]>::try_from(values).ok().map(ProcessTints::device),
        // §8.6.5.7's implicit conversion, which is the press's to decide when the colour is
        // painted: `ProcessTints::on` (ADR 1996).
        ColourSpace::Icc { profile } if profile.channels() == 4 => <[f32; 4]>::try_from(values)
            .ok()
            .map(|tints| ProcessTints::in_profile(tints, profile.identity())),
        // `DeviceGray` read as the intent's black ink is still `DeviceGray` to §8.6.7, whose
        // nonzero mode applies "only ... when the current colour space is DeviceCMYK (or is
        // implicitly converted to DeviceCMYK", and §8.6.5.7's implicit conversion is of
        // CIE-based spaces: the four inks it becomes all take the mark (ADR 2758).
        space if space.is_grey_as_intent_black() => None,
        // [`reverts_to_cmyk`] is asked first so that the tint transform is evaluated only
        // where its answer is the one the first bullet needs. This runs beside every `sc`,
        // `scn` and `cs`, and the transform is a function the operator has already evaluated
        // once for its colour; a page painting in a `Separation` over any other alternate
        // pays a discriminant test rather than a second evaluation.
        ColourSpace::Separation {
            alternate, tints, ..
        } if reverts_to_cmyk(alternate) => cmyk_tints(alternate, &tints.eval(values)),
        ColourSpace::Indexed { base, .. } if reverts_to_cmyk(base) => {
            cmyk_tints(base, &space.entry_of(values))
        }
        _ => None,
    }
}

/// Whether a space is `DeviceCMYK`, or reverts to it, without evaluating anything.
///
/// The condition [`cmyk_tints`] is about, asked on discriminants alone.
fn reverts_to_cmyk(space: &ColourSpace) -> bool {
    match space {
        ColourSpace::Cmyk => true,
        ColourSpace::Icc { profile } => profile.channels() == 4,
        ColourSpace::Separation { alternate, .. } => reverts_to_cmyk(alternate),
        ColourSpace::Indexed { base, .. } => reverts_to_cmyk(base),
        _ => false,
    }
}

/// Converts a colour, honouring the graphics state's black point setting.
///
/// Inside a `/Luminosity` mask group whose blending space is subtractive, what is painted is
/// the ink §10.4.2.3 weighs rather than the colour — as a grey, so that
/// `pdf_render::SoftMask::value` reads it back through §10.4.2.2's own formula and gets the
/// number this put there. Two properties make that exact rather than approximate, and both are
/// the clause's:
///
/// - `ColourSpace::ink` is **linear** in a subtractive space's components, and source-over
///   compositing is affine in each component, so mixing greys is mixing the components the
///   clause would have mixed. §10.4.2.3's `min` is the one non-linear step and it is applied
///   after the mixing, by the mask's own transfer table, where the clause puts it.
/// - The three weights sum to 1.0, so the grey of a grey is that grey.
///
/// One line, because the decision is `crate::colour`'s: an image's samples and a shading's
/// ramp take the same route and there is one function for all three (ADR 0220). `into` is what
/// is composited into and the spot colourants §10.8.3's simulated device carries beside it
/// (`Compositing::paint_beside`, ADR 1329).
pub(super) fn convert(
    space: &ColourSpace,
    values: &[f32],
    rendering: Rendering,
    (into, spots): (&Compositing, &crate::colour::DeviceSpots),
    generation: Option<&BlackGeneration>,
) -> Color {
    into.paint_beside(spots, space, values, rendering, generation)
}

/// What a report calls the output intent whose profile was not used, in a resource name's place.
pub(super) const OF_THE_INTENT: &str = "the output intent's /DestOutputProfile";

/// Reads the colour space the output intent in force for this page describes.
///
/// The selection — the page's array before the catalog's, the first intent with a readable
/// profile — is §14.11.5's, and it lives in [`crate::output_intent::selected`] so that a print
/// naming the document's press names the one this page was drawn through (ADR 1932).
pub(super) fn output_intent_space(
    document: &Document,
    page: Option<&Dictionary>,
) -> Option<ColourSpace> {
    crate::output_intent::selected(document, page).map(|selected| selected.space)
}

/// [`output_intent_space`] together with what `DeviceGray` means beside it, from one selection:
/// the interpreter's two answers about the page's intent, which §10.3.2 and §14.11.5 tie
/// together under a CMYK intent in either view (`crate::output_intent::grey_reading`, ADR 2765).
/// What reading the profile had to say is in `told`, for the page to say where the intent decides a
/// colour it paints (ADRs 10477, 10523).
///
/// `simulated` is whether the run is drawn for §10.8.3's simulation, whose device, with no
/// four-component intent, is the assumed inks (`simulated_press`): a CMYK device, so §10.3.2's
/// sentence makes a grey that press's black ink alone there as well (ADR 3655). The screen
/// view of such a page keeps this reader's grey, which no clause moves.
pub(super) fn output_intent_reading(
    document: &Document,
    page: Option<&Dictionary>,
    simulated: bool,
    across: Option<&super::FontCache>,
    told: &mut Vec<crate::output_intent::News>,
) -> (Option<ColourSpace>, GreyReading) {
    let selected = crate::output_intent::selected_remembering(document, page, across, told);
    let grey = match &selected {
        Some(selected) => crate::output_intent::grey_reading(selected),
        None => GreyReading::Device,
    };
    let grey = match grey {
        GreyReading::Device if simulated => GreyReading::AssumedInksBlack,
        grey => grey,
    };
    (selected.map(|selected| selected.space), grey)
}

/// The object that identifies a colour space a resource dictionary states, where one can.
///
/// [`Interpreter::icc_spaces`] is keyed by it. Two objects can be that identity, and they cannot
/// be confused in one table because no object is both an array and a stream: the array itself
/// where the entry refers to it, and the profile stream where the entry *is* the array.
#[derive(Debug, Clone, Copy)]
enum Stated {
    /// `/Cs1 7 0 R`: the object the entry refers to, which is `[/ICCBased <stream>]` or is
    /// not — [`is_icc_based`] asks, once, when it is first parsed.
    Referred(ObjectId),
    /// `/Cs1 [/ICCBased 5 0 R]`: the profile stream, which is all the array says.
    Profile(ObjectId),
}

impl Stated {
    /// The identity of `entry`, a resource dictionary's `/ColorSpace` entry, if it has one.
    fn of(entry: &Object) -> Option<Self> {
        match entry {
            Object::Reference(id) => Some(Self::Referred(*id)),
            Object::Array(items) => match &items[..] {
                [Object::Name(family), Object::Reference(stream), ..]
                    if family.as_bytes() == b"ICCBased" =>
                {
                    Some(Self::Profile(*stream))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The key it is remembered under.
    fn id(self) -> ObjectId {
        match self {
            Self::Referred(id) | Self::Profile(id) => id,
        }
    }

    /// Whether the space it identifies is `[/ICCBased <stream>]`; the profile form already is.
    fn is_icc_based(self, document: &Document) -> bool {
        match self {
            Self::Referred(id) => is_icc_based(document, id),
            Self::Profile(_) => true,
        }
    }
}

/// Whether this object is `[/ICCBased <stream>]` — §8.6.5.5's one-element array form.
///
/// The test [`Interpreter::icc_spaces`] needs, and it is deliberately narrow: it says that the
/// space's whole content is the stream, so where the stream's profile is used the resource
/// dictionary in force cannot change what it means. Resolving the array is cheap — an array of two
/// objects — and the profile behind it is what costs.
fn is_icc_based(document: &Document, id: ObjectId) -> bool {
    document
        .get(id)
        .as_array()
        .and_then(<[Object]>::first)
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"ICCBased")
}

/// The ordinary source families whose current paint parameters are retained here.
///
/// The three device families stay inline; an ICC selection owns its profile and bounded
/// components so q/Q and nested streams share immutable input without resolving a resource
/// name again. `DeviceGray` and `DeviceCMYK` are inline because `g` and `k` are the
/// commonest selections in print files, and because a colour inherited into a group of
/// another space converts there: §11.6.6 converts source colours into the group's space,
/// §10.4.2.3 gives `0 1 0 0 k` grey 105 in a `DeviceGray` group, and the colour converted
/// at selection was the device's magenta (ADR 2264).
///
/// `Cmyk` is the `DeviceCMYK` *family*, which no default stood in for, and it is read as a
/// space where it is painted rather than where it was selected: ISO 32000-2 §11.7.2 —
///
/// > If an isolated transparency group or page has an ICCBased 'CMYK' colour space ,
/// > DeviceCMYK shall be redefined within the transparency group to be the same as the
/// > blending colour space
///
/// — makes the family a property of the group a colour is painted in, so `0 1 0 1 k` resolved
/// to §14.11.5's output intent on the page is the group's own `0 1 0 1` inside such a group
/// (ADR 2276). A selection the family was read for — the device, the intent or the group —
/// is kept as `Cmyk`, and a whole space holding the family keeps which reading it held
/// ([`SpaceSource`]).
///
/// What the inline device families cost is ADR 2265's paired measurement over whole
/// interpretations of 20 000 marks: a repeated `g` or `k` paint about 4 ns a mark, a selection
/// 24–30 ns, a restore 15–24 ns; an `Indexed` entry over `DeviceCMYK` about 40 ns a selection,
/// and over a `Separation`, whose base space a selection clones, about 72 ns.
/// `Separation`, `DeviceN` and the calibrated and Lab spaces keep the resolved space itself,
/// because their conversion is owed at the paint: ISO 32000-2 §8.6.6.4 has the tint
/// transform called "\[d]uring subsequent painting operations", and §11.7.5.3's first bullet
/// gives a CIE-based colour the intent "in effect in the graphics state at the time of the
/// painting operation", into whatever group that operation paints (ADR 2248).
#[derive(Debug, Clone)]
pub(super) enum SolidSource {
    Gray(f32),
    Rgb([f32; 3]),
    Cmyk([f32; 4]),
    Icc(std::rc::Rc<IccSource>),
    Space(std::rc::Rc<SpaceSource>),
}

/// A selection whose conversion reads its whole space: a tint transform, a `DeviceN`'s
/// colourant names for a spot plane, or a CIE-based space's parameters.
///
/// Compared by allocation rather than by value (ADR 2249): a `Function` has no identity to
/// compare, and the memo holds its own `Rc`, so an allocation it compares against cannot be
/// reused while it is held. A selection of equal values is a new allocation, which its own
/// selection-time conversion seeds; what is lost is only a hit after a restore.
///
/// What it costs is ADR 2249's paired measurement over whole interpretations: a selection
/// about 20–60 ns a mark more, the upper figure a sampled tint transform's, and a restored
/// source after another took the slot about 70–90 ns, the price ADR 2235 paid for `Indexed`.
#[derive(Debug)]
pub(super) struct SpaceSource {
    space: ColourSpace,
    values: Box<[f32]>,
    /// The space `DeviceCMYK` was read as where this was selected, where `space` holds the
    /// family — an `Indexed` base, a tint transform's alternate, §10.8.3's process space — and
    /// which the paint reads again where it is (ADR 2276).
    device_cmyk: Option<ColourSpace>,
}

/// An `ICCBased` selection, or an `Indexed` one's decoded entry over an immediate `ICCBased`
/// base, retained with its profile so that its conversion follows the paint's context.
///
/// What it costs is two paired measurements over whole interpretations of 20 000 marks: an
/// ordinary direct selection restored after another took the slot pays about 70–94 ns a mark,
/// 20–21 % on those fixtures (ADR 2223), and an `Indexed` entry, profile or table restored the
/// same way about 76–109 ns, 6–20 % (ADR 2235). Accepted for §11.7.5.3's current-state
/// correctness; `black_generation_order --icc-cost` runs the populations.
#[derive(Debug)]
pub(super) struct IccSource {
    profile: std::sync::Arc<crate::icc::Profile>,
    values: IccValues,
}

/// The component counts admitted by the resolved ICC profile reader.
#[derive(Debug)]
enum IccValues {
    One([f32; 1]),
    Three([f32; 3]),
    Four([f32; 4]),
}

impl IccValues {
    fn as_slice(&self) -> &[f32] {
        match self {
            Self::One(values) => values,
            Self::Three(values) => values,
            Self::Four(values) => values,
        }
    }
}

impl SolidSource {
    /// [`SolidSource::selected`] for a space the caller no longer needs, which a family that
    /// keeps its whole space takes without the clone a borrowed one costs: `sc` and `scn` run
    /// once per colour, and a sampled tint transform is a table.
    fn selected_owned(
        space: ColourSpace,
        values: &[f32],
        readings: DeviceCmykReadings<'_>,
    ) -> Option<Self> {
        if keeps_whole_space(&space, values) {
            Some(Self::whole_space(space, values, readings))
        } else {
            Self::selected(&space, values, readings)
        }
    }

    fn whole_space(space: ColourSpace, values: &[f32], readings: DeviceCmykReadings<'_>) -> Self {
        let device_cmyk = readings.held_by(&space).cloned();
        Self::Space(std::rc::Rc::new(SpaceSource {
            space,
            values: values.into(),
            device_cmyk,
        }))
    }

    /// The source `values` in `space` paint from, where its family is one kept here;
    /// `readings` are the allocations `DeviceCMYK` was read as at this selection.
    fn selected(
        space: &ColourSpace,
        values: &[f32],
        readings: DeviceCmykReadings<'_>,
    ) -> Option<Self> {
        if keeps_whole_space(space, values) {
            return Some(Self::whole_space(space.clone(), values, readings));
        }
        match space {
            ColourSpace::Gray => match *values {
                [grey] => Some(Self::Gray(grey)),
                _ => None,
            },
            // not a repair: an operand-count check that yields no colour, not a default
            // substituted.
            ColourSpace::Rgb => values.try_into().ok().map(Self::Rgb),
            // The family itself, however this selection read it (§11.7.2, ADR 2276).
            ColourSpace::Cmyk | ColourSpace::Icc { .. } if readings.reads(space) => {
                values.try_into().ok().map(Self::Cmyk)
            }
            // Retain the decoded entry, not the declared index or its resource name: §8.6.6.3
            // rounds and clamps through `entry_of`, and the entry is then a selection in the
            // base, which follows the base's own current-context route (ADRs 2234, 2264).
            ColourSpace::Indexed { base, .. } => {
                Self::selected(base, &space.entry_of(values), readings)
            }
            ColourSpace::Icc { profile } if values.len() == profile.channels() => {
                let values = match *values {
                    [a] => IccValues::One([a]),
                    [a, b, c] => IccValues::Three([a, b, c]),
                    [a, b, c, d] => IccValues::Four([a, b, c, d]),
                    _ => return None,
                };
                Some(Self::Icc(std::rc::Rc::new(IccSource {
                    profile: profile.clone(),
                    values,
                })))
            }
            _ => None,
        }
    }

    /// The profile and the components of an `ICCBased` selection, for a print job that sends
    /// the document's own values (ADR 4619); `None` for every other family, an `ICCBased` space
    /// read as §11.7.2's group `DeviceCMYK` included, since that selection is held as `Cmyk`.
    pub(super) fn icc(&self) -> Option<(&std::sync::Arc<crate::icc::Profile>, &[f32])> {
        match self {
            Self::Icc(source) => Some((&source.profile, source.values.as_slice())),
            _ => None,
        }
    }

    /// The components of a selection held as the `DeviceCMYK` family, for a print job that sends
    /// them under the output intent's profile the oracle drew them through (ADR 4621); `None` for
    /// every other family.
    pub(super) fn device_cmyk(&self) -> Option<&[f32]> {
        match self {
            Self::Cmyk(values) => Some(values),
            _ => None,
        }
    }

    fn matches(&self, other: &Self) -> bool {
        // The device families compare by value: their conversion reads the family, the
        // operands and the context the memo already keys, and no object, so two equal
        // selections paint alike in every context and a restore keeps its hit (ADR 2265).
        match (self, other) {
            (Self::Gray(left), Self::Gray(right)) => left.to_bits() == right.to_bits(),
            (Self::Rgb(left), Self::Rgb(right)) => {
                left.map(f32::to_bits) == right.map(f32::to_bits)
            }
            (Self::Cmyk(left), Self::Cmyk(right)) => {
                left.map(f32::to_bits) == right.map(f32::to_bits)
            }
            (Self::Icc(left), Self::Icc(right)) => {
                left.profile.identity() == right.profile.identity()
                    && left.values.as_slice().iter().map(|v| v.to_bits()).eq(right
                        .values
                        .as_slice()
                        .iter()
                        .map(|v| v.to_bits()))
            }
            (Self::Space(left), Self::Space(right)) => std::rc::Rc::ptr_eq(left, right),
            _ => false,
        }
    }

    /// Whether the two are one colour of one space, whatever is painted with it. Unlike
    /// [`Self::matches`], which a memo asks at every mark, this reads two selections of a whole
    /// space apart by what they hold.
    pub(super) fn is_that_of(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Space(left), Self::Space(right)) => {
                std::rc::Rc::ptr_eq(left, right)
                    || (left.values == right.values
                        && left.space.is_that_of(&right.space)
                        && are_one_space(left.device_cmyk.as_ref(), right.device_cmyk.as_ref()))
            }
            _ => self.matches(other),
        }
    }

    fn paint(&self, conversion: &Conversion) -> Color {
        match self {
            Self::Gray(grey) => conversion.paint(&ColourSpace::Gray, &[*grey]),
            Self::Rgb(values) => conversion.paint(&ColourSpace::Rgb, values),
            Self::Cmyk(values) => conversion.paint(&device_cmyk_at(conversion), values),
            Self::Icc(source) => conversion.paint(
                &ColourSpace::Icc {
                    profile: source.profile.clone(),
                },
                source.values.as_slice(),
            ),
            Self::Space(source) => {
                let read =
                    read_where_painted(conversion, &source.space, source.device_cmyk.as_ref());
                // not a repair: the space this reader read the colour in, not a value the file
                // states.
                conversion.paint(read.as_ref().unwrap_or(&source.space), &source.values)
            }
        }
    }
}

/// Whether two readings of the `DeviceCMYK` family, where a space holds it, are one.
pub(super) fn are_one_space(one: Option<&ColourSpace>, two: Option<&ColourSpace>) -> bool {
    match (one, two) {
        (None, None) => true,
        (Some(one), Some(two)) => one.is_that_of(two),
        _ => false,
    }
}

/// The allocations `DeviceCMYK` can have been read as where a colour was selected: the
/// `ICCBased` CMYK group space ISO 32000-2 §11.7.2 redefines the family to, and §14.11.5's
/// output intent — each the very profile `ColourSpace::device_family` hands out for the
/// family, plus `ColourSpace::Cmyk`, the family read on the device.
///
/// Compared by allocation, which is exact because the family's reading is the only way those
/// two allocations reach a selected space: a default, an `Indexed` base, a tint transform's
/// alternate or a resource stating `ICCBased` is a profile parsed afresh, and an `ICCBased`
/// whose profile fails is read as its `/Alternate`, which may be the family (ADR 2012). The one
/// exception is a space [`Interpreter::icc_spaces`] remembers, whose allocation a group's own
/// space may share; it is asked about the output intent alone (ADR 2277).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct DeviceCmykReadings<'a> {
    group: Option<&'a std::sync::Arc<crate::icc::Profile>>,
    intent: Option<&'a std::sync::Arc<crate::icc::Profile>>,
}

impl DeviceCmykReadings<'_> {
    /// The same readings less the group's, for a space whose allocation a group may share.
    fn intent_only(self) -> Self {
        Self {
            group: None,
            ..self
        }
    }

    /// Whether `space` is the `DeviceCMYK` family as this selection read it.
    fn reads(self, space: &ColourSpace) -> bool {
        match space {
            ColourSpace::Cmyk => true,
            ColourSpace::Icc { profile } => {
                profile.channels() == 4
                    && [self.group, self.intent]
                        .into_iter()
                        .flatten()
                        .any(|read| std::sync::Arc::ptr_eq(read, profile))
            }
            _ => false,
        }
    }

    /// The reading of the family `space` holds as a component — an `Indexed` base, a tint
    /// transform's alternate (a `DeviceN`'s process space included), §10.8.3's process space
    /// or a colourant's own space — if it holds one.
    fn held_by<'s>(self, space: &'s ColourSpace) -> Option<&'s ColourSpace> {
        let component = |inner: &'s ColourSpace| {
            if self.reads(inner) {
                Some(inner)
            } else {
                self.held_by(inner)
            }
        };
        match space {
            ColourSpace::Indexed { base, .. } => component(base),
            ColourSpace::Separation { alternate, .. } => component(alternate),
            ColourSpace::Simulated { process, spots, .. } => process
                .as_deref()
                .into_iter()
                .chain(spots.iter().flatten())
                .find_map(component),
            _ => None,
        }
    }
}

/// Whether a selection is one [`SpaceSource`] carries: a `Separation` or `DeviceN` that
/// reverts to its alternate, its §10.8.3 simulation, `/All`, and the three CIE-based families
/// without a profile. `/None` paints nothing in any context; an `Indexed` entry over one of
/// these bases is a selection in the base and is carried here too (ADR 2264).
fn keeps_whole_space(space: &ColourSpace, values: &[f32]) -> bool {
    matches!(
        space,
        ColourSpace::Separation { .. }
            | ColourSpace::Simulated { .. }
            | ColourSpace::AllColourants
            | ColourSpace::CalGray { .. }
            | ColourSpace::CalRgb { .. }
            | ColourSpace::Lab { .. }
    ) && values.len() == space.components()
}

/// Two bounded memos of pre-alpha paint, keyed by every existing conversion dependency.
///
/// Resolving a retained source at the paint rather than at its selection is what ADR 2198
/// accepted and priced: paired whole interpretations of 5 000 fills read median ratios of
/// 1.085 for ordinary RGB, 1.039 and 1.044 for default and stated `DeviceCMYK`, and 1.016 for
/// RGB alternating in a CMYK target — about 17–42 ns a paint, interpretation included.
/// `black_generation_order --cost` runs the four populations.
#[derive(Debug, Default)]
pub(super) struct SolidColours {
    fill: Option<SolidColour>,
    stroke: Option<SolidColour>,
}

/// Keeping the conversion also keeps its identity-bearing profiles and functions alive.
#[derive(Debug)]
struct SolidColour {
    conversion: Conversion,
    source: SolidSource,
    colour: Color,
}

impl SolidColours {
    fn paint(&mut self, context: ConversionContext<'_>, source: &SolidSource, fill: bool) -> Color {
        let slot = if fill {
            &mut self.fill
        } else {
            &mut self.stroke
        };
        if let Some(held) = slot
            && held.source.matches(source)
            && context.matches(&held.conversion)
        {
            return held.colour;
        }
        let conversion = context.to_conversion();
        let colour = source.paint(&conversion);
        *slot = Some(SolidColour {
            conversion,
            source: source.clone(),
            colour,
        });
        colour
    }
}

/// `DeviceCMYK` read where a colour is painted: §11.7.2's group space inside an `ICCBased`
/// CMYK group, §14.11.5's output intent outside one, and the device without either — the
/// ranking `ColourSpace::device_family` reads a selection by, less §8.6.5.6's default, which
/// was decided at the selection (ADR 2276). Spelt out rather than asked of the parser because
/// an uncoloured pattern's tint has no memo and asks it at every mark; the controls in
/// `tests/icc_paint_context/cmyk_redefinition.rs` compare the two rankings, a colour inherited
/// against the same colour selected where it is painted.
fn device_cmyk_at(conversion: &Conversion) -> ColourSpace {
    conversion
        .cmyk_group()
        .or_else(|| {
            conversion
                .output_intent()
                .filter(|intent| intent.components() == 4)
        })
        // not a repair: this reader's choice of CMYK space when no output intent is set, not a
        // value the file states.
        .unwrap_or(ColourSpace::Cmyk)
}

/// The space a colour selected in `space`, holding `selected`'s reading of the `DeviceCMYK`
/// family, is painted in under `conversion`, where that differs from `space`; `None` where the
/// selection held no reading of the family or the paint reads it the same way.
pub(super) fn read_where_painted(
    conversion: &Conversion,
    space: &ColourSpace,
    selected: Option<&ColourSpace>,
) -> Option<ColourSpace> {
    let selected = selected?;
    let painted = device_cmyk_at(conversion);
    if same_reading(selected, &painted) {
        None
    } else if same_reading(space, selected) {
        Some(painted)
    } else {
        read_family_as(space, selected, &painted)
    }
}

/// Whether two readings of the `DeviceCMYK` family are one: the device's, or one allocation.
fn same_reading(left: &ColourSpace, right: &ColourSpace) -> bool {
    match (left, right) {
        (ColourSpace::Cmyk, ColourSpace::Cmyk) => true,
        (ColourSpace::Icc { profile: left }, ColourSpace::Icc { profile: right }) => {
            std::sync::Arc::ptr_eq(left, right)
        }
        _ => false,
    }
}

/// `space` with each component that is `selected`'s reading of the `DeviceCMYK` family read
/// as `painted` instead; `None` where it holds none.
fn read_family_as(
    space: &ColourSpace,
    selected: &ColourSpace,
    painted: &ColourSpace,
) -> Option<ColourSpace> {
    let component = |inner: &ColourSpace| -> Option<ColourSpace> {
        if same_reading(inner, selected) {
            Some(painted.clone())
        } else {
            read_family_as(inner, selected, painted)
        }
    };
    match space {
        ColourSpace::Indexed { base, lookup, high } => {
            component(base).map(|base| ColourSpace::Indexed {
                base: Box::new(base),
                lookup: lookup.clone(),
                high: *high,
            })
        }
        ColourSpace::Separation {
            inputs,
            names,
            alternate,
            tints,
        } => component(alternate).map(|alternate| ColourSpace::Separation {
            inputs: *inputs,
            names: names.clone(),
            alternate: Box::new(alternate),
            tints: tints.clone(),
        }),
        ColourSpace::Simulated {
            names,
            process,
            spots,
        } => {
            let new_process = process.as_deref().map(component);
            let new_spots: Vec<Option<ColourSpace>> = spots
                .iter()
                .map(|spot| spot.as_ref().and_then(component))
                .collect();
            let changed = new_process.as_ref().is_some_and(Option::is_some)
                || new_spots.iter().any(Option::is_some);
            changed.then(|| ColourSpace::Simulated {
                names: names.clone(),
                process: match (new_process, process) {
                    (Some(Some(read)), _) => Some(Box::new(read)),
                    (_, kept) => kept.clone(),
                },
                spots: new_spots
                    .into_iter()
                    .zip(spots)
                    .map(|(read, kept)| read.or_else(|| kept.clone()))
                    .collect(),
            })
        }
        _ => None,
    }
}

/// Profiles are the identity-bearing part of an output intent or CMYK group.
fn profile_of(space: Option<&ColourSpace>) -> Option<&std::sync::Arc<crate::icc::Profile>> {
    match space {
        Some(ColourSpace::Icc { profile }) => Some(profile),
        _ => None,
    }
}
