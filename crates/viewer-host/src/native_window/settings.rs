//! A setting that changes, in the windows on [`NativeWindow`]: from the dialogue, from what is read
//! once page one is up, and from another window (ADR 11346).

use viewer_core::{Answer, Command, Query};

use super::NativeWindow;
use crate::kept_settings::{Name, Value};
use crate::settings_dialogue::{Given, Page, Which, answered, chosen_for_the_document};
use crate::{Chose, Scope};

/// [`NativeWindow::settings_pages`].
pub(super) fn pages(window: &mut (impl NativeWindow + ?Sized), which: Which) -> Vec<Page> {
    read_the_rest(window);
    let state = window.state();
    match which {
        Which::Settings => crate::settings_dialogue::pages(&state.keeper, |_| None),
        Which::ThisDocument => crate::settings_dialogue::of_the_document(state.restrictions),
    }
}

/// [`NativeWindow::setting_given`].
pub(super) fn given(
    window: &mut (impl NativeWindow + ?Sized),
    which: Which,
    name: Name,
    given: Given<'_>,
) -> Result<(), String> {
    match which {
        Which::Settings => {
            let value = answered(name, given)?;
            if let Some(fixed) = window.state().keeper.fixed(name) {
                return Err(fixed.sentence());
            }
            if window.state().keeper.value(name) != value {
                chosen(window, value);
            }
        }
        Which::ThisDocument => {
            let restrictions = window.state().restrictions;
            if let Some(chose) = chosen_for_the_document(restrictions, name, given) {
                window.level_chosen(chose);
                // The page is still the one of the document it was put up over.
                window.levels_offered();
            }
        }
    }
    Ok(())
}

/// The person chose `value`: it holds here and is kept.
fn chosen(window: &mut (impl NativeWindow + ?Sized), value: Value) {
    holds(window, &value);
    window.keep(value);
}

/// [`NativeWindow::page_as_delivered`].
pub(super) fn as_delivered(window: &mut (impl NativeWindow + ?Sized), which: Which, page: usize) {
    let Some(page) = pages(window, which).into_iter().nth(page) else {
        return;
    };
    for row in page.rows {
        match which {
            Which::Settings => {
                let keeper = &window.state().keeper;
                let value = keeper.given(row.name);
                if row.fixed.is_none() && keeper.value(row.name) != value {
                    chosen(window, value);
                }
            }
            Which::ThisDocument => {
                // A document asks what another one is asked where nothing of its own stands.
                let _ = given(window, which, row.name, Given::Word(0));
            }
        }
    }
}

/// `value` is this window's from now on, wherever it comes from. Nothing is kept.
pub(super) fn holds(window: &mut (impl NativeWindow + ?Sized), value: &Value) {
    let state = window.state_mut();
    let mut commands = state.preferences.take(value);
    match value {
        // The window's size is the person's hand on its edge; the rest the preferences took.
        Value::WindowSize(..)
        | Value::Author(_)
        | Value::Typing(_)
        | Value::Language(_)
        | Value::Memory(_) => {}
        Value::Tools(form) => {
            if state.tools.form != *form {
                crate::ribbon::change_form(&mut state.tools, *form);
            }
        }
        Value::PageLayout(layout) => return lays_out(window, *layout),
        Value::Save(to) => state.look.save = *to,
        Value::RememberFiles(remember) => return super::remembering::stands(window, *remember),
        Value::EarlierText(on) => state.look.earlier_text_known = !on,
        Value::FontSubstitute(on) => {
            state.null_font_substitute = *on;
            commands.push(Command::NullFontSubstitute(*on));
        }
        Value::Restriction(operation, level) => commands.push(state.restrictions.chose(Chose {
            scope: Scope::Window,
            operation: *operation,
            level: Some(*level),
        })),
        Value::Act(level) => {
            state.restrictions.set(*level);
            commands.extend(crate::told(*level));
        }
        Value::Anchors(folder) => {
            state.trusting.trust_anchors.clone_from(folder);
            return read_whom_to_believe(window);
        }
        Value::Lists(folder) => {
            state.trusting.trusted_lists.clone_from(folder);
            return read_whom_to_believe(window);
        }
        Value::UnknownRevocation(accepted) => {
            state.trusting.accept_unknown_revocation = *accepted;
            return read_whom_to_believe(window);
        }
    }
    for command in commands {
        window.dispatch(command);
    }
}

/// The arrangement of documents that state none is `layout`, the one in front among them.
fn lays_out(
    window: &mut (impl NativeWindow + ?Sized),
    layout: pdf_model::viewer_preferences::PageLayout,
) {
    let opened_in = |window: &mut _| match NativeWindow::state(window).viewer.query(Query::Opening)
    {
        Answer::Opening(opening) => Some(opening.layout),
        _ => None,
    };
    let before = opened_in(window);
    window.state_mut().look.layout = Some(layout);
    window.dispatch(Command::LayoutWhereUnstated(layout));
    // The answer follows the person's word only where the document states nothing (ADR 11241).
    if before.is_some() && opened_in(window) != before {
        window.state_mut().showing.layout = layout;
        window.dispatch(Command::Layout(layout));
    }
}

/// Whom to believe is read from its folders beside the window, and taken in when it is there
/// ([`trust_was_read`]).
fn read_whom_to_believe(window: &mut (impl NativeWindow + ?Sized)) {
    let first = !window.state().looking();
    let state = window.state_mut();
    if let Err(said) = state.refresher.read_again(state.trusting.clone(), None) {
        window.say(&said);
    } else if first {
        window.look_for_answers();
    }
}

/// Whom to believe has been read: every verdict is worded from it afresh (ADR 2886), unless it was read
/// under words that are no longer this window's, whose own reading is still to come.
pub(super) fn trust_was_read(
    window: &mut (impl NativeWindow + ?Sized),
    read: crate::trusted_list_fetch::Refreshed,
) {
    if read.trusting == window.state().trusting {
        window.dispatch(Command::Trust(read.trust));
        let document = window.state().documents.focused();
        window.use_kept_answers(document);
        let state = window.state_mut();
        let name = state.documents.label_of(document);
        crate::issuers::signatures_anew(
            &mut state.messages,
            &state.signed_changes,
            &state.viewer,
            document,
            &name,
        );
    } else if window.state().refresher.interval().is_none() {
        read_whom_to_believe(window);
    }
}

/// What page one did not need of the settings, taken in once: page one is up, or a save or the dialogue
/// came before it ([`crate::kept_settings::Keeper::the_rest`]).
pub(super) fn read_the_rest(window: &mut (impl NativeWindow + ?Sized)) {
    let (news, said) = window.state_mut().keeper.the_rest();
    for value in &news {
        holds(window, value);
    }
    for said in said {
        window.note(&said);
    }
}

/// Page one is up: from now on this window hears what another one changes.
pub(super) fn listens(window: &mut (impl NativeWindow + ?Sized)) {
    let state = window.state();
    let Some(folder) = state.keeper.folder().map(std::path::Path::to_path_buf) else {
        return;
    };
    if state.hears_settings {
        return;
    }
    let Some(heard) = window.hears_the_settings() else {
        return;
    };
    window.state_mut().hears_settings = true;
    if let Err(why) = crate::kept_settings::watch::watch(folder, heard) {
        window.note(&format!(
            "what another window changes of the settings is not heard here: {why}"
        ));
    }
}
