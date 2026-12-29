use std::collections::BTreeSet;

use viewer_host::menu::ENTRIES;

use super::*;

/// How many tabs there are, found as a caller finds it.
fn tabs() -> u32 {
    (0..99)
        .find(|at| RibbonTextKind::TabName.at(*at, 0).is_none())
        .expect("the tabs end")
}

/// The groups of a tab, found the same way.
fn groups_of(tab: u32) -> usize {
    (0..99)
        .find(|at| RibbonTextKind::GroupName.at(tab, *at).is_none())
        .expect("the groups end")
}

/// A C caller that reads every list meets every row of its menus, *Save a Copy…* among them, so its
/// window needs no menu bar beside the ribbon.
#[test]
fn every_row_of_the_menus_is_somewhere_in_the_ribbon() {
    let rows = menu::rows();
    let mut met = BTreeSet::new();
    let mut take = |list, tab, group| {
        for (kind, row) in places(list, tab, group).expect("a list") {
            match kind {
                PlaceKind::Command => {
                    met.insert(row);
                }
                PlaceKind::Menu => {
                    let within = rows[row].within.expect("the first row of a submenu");
                    let of_it = rows.iter().enumerate();
                    met.extend(
                        of_it
                            .filter(|(_, entry)| entry.within == Some(within))
                            .map(|(at, _)| at),
                    );
                }
                _ => {}
            }
        }
    };
    take(RibbonKind::Line, 0, 0);
    take(RibbonKind::File, 0, 0);
    for tab in 0..tabs() {
        for group in 0..groups_of(tab) {
            take(RibbonKind::Whole, tab, group);
        }
    }
    let missing: Vec<_> = (0..rows.len())
        .filter(|row| !met.contains(row))
        .map(|row| rows[row].label)
        .collect();
    assert!(missing.is_empty(), "nowhere in the ribbon: {missing:?}");
    assert_eq!(rows.len(), ENTRIES.len() + 1);
}

/// *Save a Copy…* stands beneath *Save*, once, where the menu bar has it.
#[test]
fn the_file_menu_has_the_copy_beneath_save() {
    let file = places(RibbonKind::File, 0, 0).expect("the menu");
    let labels: Vec<_> = file
        .iter()
        .filter(|(kind, _)| *kind == PlaceKind::Command)
        .map(|(_, row)| menu::rows()[*row].label)
        .collect();
    let copy: Vec<_> = (0..labels.len())
        .filter(|at| labels[*at] == SAVE_A_COPY.label)
        .collect();
    assert_eq!(copy.len(), 1, "{labels:?}");
    assert_eq!(labels[copy[0] - 1], "Save");
}

/// Each letter of a tab is there once and reaches something of that tab; past the last there is
/// none, nor in a tab there is none of.
#[test]
fn the_letters_reach_what_stands_in_the_tab() {
    for tab in 0..tabs() {
        let mut given = BTreeSet::new();
        for index in 0.. {
            let Some((letter, kind, about)) = letter(tab, index) else {
                break;
            };
            assert!(given.insert(letter), "{letter} twice in tab {tab}");
            match kind {
                ReachKind::Group => assert!(about < groups_of(tab)),
                ReachKind::Command | ReachKind::Menu => {
                    let there = (0..groups_of(tab)).any(|group| {
                        [RibbonKind::Large, RibbonKind::Small]
                            .into_iter()
                            .filter_map(|list| places(list, tab, group))
                            .flatten()
                            .any(|(_, row)| row == about)
                    });
                    assert!(there, "{letter} of tab {tab} reaches nothing in it");
                }
            }
        }
        assert!(!given.is_empty());
    }
    assert_eq!(letter(tabs(), 0), None);
    assert_eq!(places(RibbonKind::Large, tabs(), 0), None);
}

/// A caller without a document steps through the ribbon as a window does: the open tab folds it, the
/// next stands over the page, and Escape's step or a command puts it away.
#[test]
fn the_ribbon_steps_the_same_without_a_window() {
    let mut tools = RibbonState::first();
    tools.form = Form::Large;
    let said = step(&mut tools, RibbonStep::PressTab, 0).expect("a tab");
    assert!(said.is_some_and(|said| said.contains("Ctrl+F1")));
    assert_eq!(RibbonState::of(tools).body, 1);
    step(&mut tools, RibbonStep::PressTab, 1).expect("a tab");
    let over = RibbonState::of(tools);
    assert_eq!((over.tab, over.body), (1, 2));
    step(&mut tools, RibbonStep::PutAway, 0).expect("no tab is read");
    assert_eq!(RibbonState::of(tools).body, 1);
    step(&mut tools, RibbonStep::Fold, 0).expect("no tab is read");
    assert_eq!(RibbonState::of(tools).body, 0);
    step(&mut tools, RibbonStep::ReachTab, 1).expect("a tab");
    assert_eq!(RibbonState::of(tools).body, 0, "an arrow never folds");
    let past = step(&mut tools, RibbonStep::PressTab, tabs());
    assert_eq!(past, Err(Status::OutOfRange));

    // And a window goes on from there.
    let mut other = RibbonState::first();
    over.put(&mut other).expect("a state");
    assert_eq!(RibbonState::of(other), over);
    let wrong = RibbonState { body: 3, ..over };
    assert_eq!(wrong.put(&mut other), Err(Status::OutOfRange));
}

/// The window of Windows itself begins with the ribbon (ADR 11127 point 6), every other caller with
/// the row.
#[test]
fn the_first_form_is_the_system_s() {
    let first = RibbonState::of(RibbonState::first());
    assert_eq!(first.form, u32::from(cfg!(windows)));
    assert_eq!((first.tab, first.body), (0, 0));
}

/// Widths no window has are answered, and the shapes are one for each group.
#[test]
fn impossible_widths_are_answered() {
    let widths = [i32::MAX; 9];
    assert_eq!(fit(&widths, 100, i32::MAX).len(), 3);
    let line = places(RibbonKind::Line, 0, 0).expect("the line").len();
    let (one, stays) = fit_line(&vec![-5; line], i32::MIN, 900);
    assert!(!one);
    assert_eq!(stays, vec![1; line]);
}
