//! How deep a display list's soft masks nest, and the bound on it.
//!
//! A soft mask's group is a list of commands, and any of them may be drawn through a mask of its
//! own (ISO 32000-2 §11.6.5.1 makes the group an ordinary transparency group). A backend evaluates
//! a mask the first time a command names it, so a chain of masks each naming the next is stack
//! depth exactly as a chain of groups is, and a mask that reaches itself never ends.
//!
//! Neither [`crate::MAX_GROUP_DEPTH`]'s own count nor [`crate::group_cost`] sees it: a mask's group
//! is not nested *in* the command that names it, and a mask costs one buffer of the rows it marks,
//! which can be a single row. So the chain is measured from the list, before anything is drawn.
//!
//! # Why one pass over the table is enough
//!
//! [`crate::DisplayList::add_soft_mask`] mints an identifier once the mask's group has been
//! interpreted, so every mask that group names is already in the table: a mask only ever names a
//! **lower** identifier. A list where one does not was not built by that function's callers, and is
//! refused; for every other, a mask's depth is one more than the deepest of the masks before it
//! that its commands name.

use crate::backend::{BackendError, MAX_GROUP_DEPTH};
use crate::display_list::{Command, DisplayList, GroupBlending};
use crate::soft_mask::{SoftMask, SoftMaskId};

/// How many soft masks deep `mask` nests, itself included, where `before` holds that figure for
/// every mask of the table ahead of it.
///
/// # Errors
///
/// [`BackendError::SoftMaskOutOfOrder`] where its commands name itself or a mask after it, and
/// [`BackendError::SoftMasksTooDeep`] past [`MAX_GROUP_DEPTH`].
pub fn mask_depth(mask: &SoftMask, before: &[usize]) -> Result<usize, BackendError> {
    let mut deepest = deepest_named(&mask.commands, before)?;
    if let Some(half) = mask.black.as_ref() {
        deepest = deepest.max(deepest_named(&half.commands, before)?);
    }
    let depth = deepest.saturating_add(1);
    if depth > MAX_GROUP_DEPTH {
        return Err(BackendError::SoftMasksTooDeep {
            depth,
            limit: MAX_GROUP_DEPTH,
        });
    }
    Ok(depth)
}

/// Refuses a list one of whose soft masks reaches itself, names a mask registered after it, or
/// nests past [`MAX_GROUP_DEPTH`].
///
/// [`crate::check_selected_blit`] asks it, which every backend calls before it draws anything.
///
/// # Errors
///
/// As [`mask_depth`].
pub fn check_mask_nesting(list: &DisplayList) -> Result<(), BackendError> {
    let mut nesting = Vec::new();
    for index in 0..list.soft_mask_count() {
        let Some(mask) = u32::try_from(index)
            .ok()
            .map(SoftMaskId::new)
            .and_then(|id| list.soft_mask(id))
        else {
            // `add_soft_mask` keeps the table within what an identifier can address.
            break;
        };
        nesting.push(mask_depth(mask, &nesting)?);
    }
    // The page's own §11.7.2 pair is a second list with a table of its own.
    list.black().map_or(Ok(()), check_mask_nesting)
}

/// The deepest nesting among the masks `commands` name, at any depth of group; zero where they
/// name none.
fn deepest_named(commands: &[Command], before: &[usize]) -> Result<usize, BackendError> {
    let mut deepest = 0;
    for command in commands {
        if let Some(mask) = command.mask() {
            let named = before
                .get(mask.index())
                .ok_or(BackendError::SoftMaskOutOfOrder { mask })?;
            deepest = deepest.max(*named);
        }
        match command {
            Command::Group {
                commands, blending, ..
            } => {
                deepest = deepest.max(deepest_named(commands, before)?);
                if let Some(black) = blending.as_deref().and_then(GroupBlending::black) {
                    deepest = deepest.max(deepest_named(black, before)?);
                }
            }
            Command::Shaped { object, shape } => {
                deepest = deepest.max(deepest_named(std::slice::from_ref(object), before)?);
                deepest = deepest.max(deepest_named(std::slice::from_ref(shape), before)?);
            }
            Command::Fill { .. } | Command::Stroke { .. } | Command::Image { .. } => {}
        }
    }
    Ok(deepest)
}

#[cfg(test)]
mod tests {
    use super::check_mask_nesting;
    use crate::backend::{BackendError, MAX_GROUP_DEPTH};
    use crate::display_list::{Command, DisplayList};
    use crate::geom::Size;
    use crate::paint::BlendMode;
    use crate::soft_mask::{SoftMask, SoftMaskId, SoftMaskKind};

    /// An empty group drawn through `mask`, inside another so that the walk has to descend.
    fn under(mask: Option<SoftMaskId>) -> Command {
        let group = |mask, commands| Command::Group {
            commands,
            alpha: 1.0,
            clip: None,
            mask,
            blend: BlendMode::Normal,
            isolated: true,
            knockout: false,
            alpha_is_shape: false,
            blending: None,
        };
        group(None, vec![group(mask, Vec::new())])
    }

    fn mask_of(commands: Vec<Command>) -> SoftMask {
        SoftMask {
            commands,
            kind: SoftMaskKind::Alpha,
            transfer: None,
            luminance: None,
            black: None,
        }
    }

    /// `count` masks, each drawn through the one before it.
    fn chain(count: usize) -> DisplayList {
        let mut list = DisplayList::new(Size::new(10.0, 10.0));
        let mut deepest = None;
        for _ in 0..count {
            deepest = Some(
                list.add_soft_mask(mask_of(vec![under(deepest)]))
                    .expect("room for a mask"),
            );
        }
        list
    }

    /// The bound itself is admitted, one past it is refused, and a table of any width that nests
    /// nowhere is not a chain.
    #[test]
    fn a_chain_of_masks_is_refused_past_the_bound() {
        assert_eq!(check_mask_nesting(&chain(MAX_GROUP_DEPTH)), Ok(()));
        assert_eq!(
            check_mask_nesting(&chain(MAX_GROUP_DEPTH + 1)),
            Err(BackendError::SoftMasksTooDeep {
                depth: MAX_GROUP_DEPTH + 1,
                limit: MAX_GROUP_DEPTH,
            })
        );
        let mut wide = DisplayList::new(Size::new(10.0, 10.0));
        for _ in 0..MAX_GROUP_DEPTH * 4 {
            wide.add_soft_mask(mask_of(Vec::new()))
                .expect("room for a mask");
        }
        assert_eq!(check_mask_nesting(&wide), Ok(()));
    }

    /// A mask drawn through itself, and one drawn through the mask after it.
    #[test]
    fn a_mask_naming_itself_or_a_later_one_is_refused() {
        for named in [0, 1] {
            let mut list = DisplayList::new(Size::new(10.0, 10.0));
            let mask = SoftMaskId::new(named);
            for commands in [vec![under(Some(mask))], Vec::new()] {
                list.add_soft_mask(mask_of(commands))
                    .expect("room for a mask");
            }
            assert_eq!(
                check_mask_nesting(&list),
                Err(BackendError::SoftMaskOutOfOrder { mask })
            );
        }
    }
}
