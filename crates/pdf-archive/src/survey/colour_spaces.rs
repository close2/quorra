//! A colour space selected by name or by a device-colour operator, and the default space a family resolves to.

use crate::finding::Where;
use pdf_syntax::Dictionary;
use pdf_syntax::Name;
use pdf_syntax::Object;

use super::{
    Cmyk, Context, DeviceFamily, MissingProfile, Route, Selected, SpaceKind, State, ThroughDefault,
    Walk, classify, icc_profile, is_pattern, reaches_process_cmyk, resolve_space,
};

/// What a report calls the site of a `cs` or `CS` operator.
pub(super) const SELECTED_BY_NAME: &str = "a colour space operator";

impl Walk<'_> {
    /// A device colour operator — `g`, `rg`, `k` and their stroking twins — which selects its
    /// family's space and a colour in it at once (§8.6.8).
    pub(super) fn set_device_colour(
        &mut self,
        family: DeviceFamily,
        stroking: bool,
        state: &mut State,
        context: &Context<'_>,
    ) {
        // §8.6.8 has the operator ignored in an uncoloured cell and after a `d1` (§9.6.4's Table
        // 111: "any use of such operators shall be ignored"), so it selects nothing and uses no
        // device space; the state stays as the stream was given it.
        if state.uncoloured {
            return;
        }
        self.record_colour(
            (family, Route::Direct),
            context,
            "a colour operator",
            state.blending.kind,
        );
        let cmyk = if family == DeviceFamily::Cmyk {
            process_or_remapped(context)
        } else {
            Cmyk::Neither
        };
        if stroking {
            state.stroke = Selected::Plain;
            state.stroke_cmyk = cmyk;
        } else {
            state.fill = Selected::Plain;
            state.fill_cmyk = cmyk;
        }
    }

    /// A `cs` or `CS` operator, which selects a colour space by name.
    ///
    /// §8.6.8 lets the operand be one of the four family names outright; anything else is a key
    /// into the `/ColorSpace` subdictionary of the resources in force, and a key that reaches
    /// nothing is a resource the stream referenced and its resources did not define.
    pub(super) fn set_space(
        &mut self,
        name: &[u8],
        stroking: bool,
        state: &mut State,
        context: &Context<'_>,
    ) {
        // Ignored where colour operators are, for `set_device_colour`'s reason.
        if state.uncoloured {
            return;
        }
        let object = Object::Name(Name::new(name.to_vec()));
        let resolved = if pdf_model::colour::reserved(name) {
            object
        } else {
            match self.look_up("ColorSpace", name, context, context.what) {
                Some(entry) => resolve_space(self.document, &entry, context.resources, 0),
                None => return,
            }
        };
        let selected = if is_pattern(self.document, &resolved) {
            Selected::Pattern
        } else if let Some(missing) = resolved
            .as_array()
            .and_then(|items| MissingProfile::of(self.document, items))
        {
            Selected::WithoutAProfile(missing)
        } else {
            Selected::Plain
        };
        let profile = icc_profile(self.document, &resolved, context.resources, 0);
        let cmyk = if profile
            .as_ref()
            .is_some_and(|profile| profile.family == Some(DeviceFamily::Cmyk))
        {
            Cmyk::Icc
        } else if reaches_process_cmyk(self.document, &resolved, 0) {
            process_or_remapped(context)
        } else {
            Cmyk::Neither
        };
        if stroking {
            state.stroke = selected;
            state.stroke_cmyk = cmyk;
        } else {
            state.fill = selected;
            state.fill_cmyk = cmyk;
        }
        let place = Where::page(context.page);
        self.record_space(
            &resolved,
            &place,
            context,
            SELECTED_BY_NAME,
            state.blending.kind,
            state.blending.profile.as_ref(),
        );
    }

    /// §8.6.5.6's default colour space for one family, as the resources in force state it.
    pub(super) fn default_space(
        &self,
        resources: &Dictionary,
        family: DeviceFamily,
    ) -> Option<SpaceKind> {
        let table = self.document.get_key(resources, "ColorSpace");
        let stated = table.as_dict()?.get(family.default_key())?.clone();
        let stated = self.document.resolve(&stated);
        Some(classify(self.document, &stated, resources, 0))
    }
}

/// A selection that reaches `DeviceCMYK`, as ISO 32000-2 §8.6.5.6 makes it in the resources in force.
///
/// "When a device colour space is selected", the clause checks the current resource dictionary's
/// `/ColorSpace` for `/DefaultCMYK` and uses its value "as the colour space for the operation
/// currently being performed", and the same holds for `DeviceCMYK` as a `Pattern`'s underlying
/// space, an `Indexed` base or a selected alternate — the routes [`reaches_process_cmyk`]
/// follows. A default that is an `ICCBased` CMYK space therefore makes the mark an `ICCBased` one;
/// any other default (a `DeviceN` one) leaves it what it was for the overprint mode's purposes.
fn process_or_remapped(context: &Context<'_>) -> Cmyk {
    let default = context.defaults[DeviceFamily::Cmyk.index()];
    let icc =
        |kind: Option<SpaceKind>| kind == Some(SpaceKind::Independent(Some(DeviceFamily::Cmyk)));
    if icc(default.explicit) {
        Cmyk::Remapped(ThroughDefault::ExplicitlyAssociated)
    } else if icc(default.in_force) {
        Cmyk::Remapped(ThroughDefault::Inherited)
    } else {
        Cmyk::Process
    }
}
