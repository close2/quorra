//! Why a script's question to its form went unanswered, one type per family: a SOM expression
//! handed as a string ([`PathError`]), a property of `$event` ([`EventError`]), and the three
//! questions a script puts to its form ([`FormError`]) — ADR 6565.
//!
//! Each variant's `Display` is the sentence the script is handed, so a runner gives a script the
//! same words whichever variant it holds, and a caller that has something to decide matches the
//! variant instead of reading the words.

use xfa_form::template::Class;

use super::Step;

/// The part of SOM a string handed as an expression uses that this reader does not take, or an
/// expression past [`Step`]'s bounds (XFA 3.3 pages 94–105).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    /// `..`, the descendant separator (page 104).
    #[error("the descendant separator `..` (page 104)")]
    DescendantSeparator,
    /// `.#`, or a leading `#`: the class separator (page 96).
    #[error("the class separator `.#` (page 96)")]
    ClassSeparator,
    /// `.[` or `.(`: a predicate (page 105).
    #[error("a predicate (page 105)")]
    Predicate,
    /// `.*`: every child node, whatever its name (page 100).
    #[error("`.*`, every child node (page 100)")]
    EveryChild,
    /// A backslash that escapes no period and no dash, the two characters page 105 escapes.
    #[error("a backslash that escapes no period or dash (page 105)")]
    EscapedCharacter,
    /// More names than [`Step::MAX_STEPS`].
    #[error("an expression of more than {max} names", max = Step::MAX_STEPS)]
    TooManyNames,
    /// An index whose `[` has no `]` after it.
    #[error("the index of {name} is not closed")]
    UnclosedIndex {
        /// The text before the `[`, as the expression wrote it.
        name: String,
    },
    /// A step with no name: an empty expression, or a separator at either end of one.
    #[error("an empty name")]
    EmptyName,
    /// A name longer than [`Step::MAX_NAME_BYTES`].
    #[error("a name of more than {max} bytes", max = Step::MAX_NAME_BYTES)]
    NameTooLong,
    /// An index that is neither `*` nor a whole number, signed or not (page 94).
    #[error("the index [{index}] is not a number")]
    NotANumber {
        /// The text between the brackets, trimmed.
        index: String,
    },
}

/// Why a property of `$event` may not be read, or may not be given the value a script assigned
/// (XFA 3.3 pages 398–404).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EventError {
    /// A name that is no property of `$event` (pages 402–404).
    #[error("$event.{name}: not a property of $event (XFA 3.3 pages 402–404)")]
    NotAProperty {
        /// The name the script used.
        name: String,
    },
    /// No person's action is being handled, so no property is set (page 398).
    #[error(
        "$event.{name}: no person's action is being handled, so $event has no property set \
         (XFA 3.3 page 398)"
    )]
    NoEvent {
        /// The property.
        name: String,
    },
    /// A property the current event does not set, which a script may not use (page 398).
    #[error(
        "$event.{name}: the {event} event does not set it, and a script may not use a property \
         the current event did not set (XFA 3.3 page 398)"
    )]
    Unset {
        /// The property.
        name: String,
        /// The event being handled, `$event.name`.
        event: String,
    },
    /// `reenter`, which page 403 defines for a field that is no choice list and for a choice
    /// list's `enter` event only.
    #[error(
        "$event.reenter: the {event} event does not set it, since page 403 defines it for a field \
         that is no choice list and for a choice list's enter event (XFA 3.3 pages 398 and 403)"
    )]
    NoReenter {
        /// The event being handled.
        event: String,
    },
    /// `commitKey`, where the window did not say how the value was committed (page 402).
    #[error(
        "$event.commitKey: the window did not say how the value was committed as the focus left \
         the field, so it is not offered (XFA 3.3 page 402)"
    )]
    CommitUntold,
    /// `shift` or `modifier`, where the window did not say which keys it held (page 403).
    #[error(
        "$event.{name}: the window did not say which keys it held during the {event} event, so \
         it is not offered (XFA 3.3 page 403)"
    )]
    HeldUntold {
        /// The property.
        name: String,
        /// The event being handled.
        event: String,
    },
    /// `fullText` or `keyDown`, where the window did not say what the person typed (page 402).
    #[error(
        "$event.{name}: the window did not say what the person typed before the commit, so it \
         is not offered (XFA 3.3 page 402)"
    )]
    TypingUntold {
        /// The property.
        name: String,
    },
    /// `prevText`, `selStart` or `selEnd` read where the window did not say what the field held.
    #[error(
        "$event.{name}: the window did not say what the field held before the entry, so it is \
         not offered"
    )]
    PreviousUntold {
        /// The property.
        name: String,
    },
    /// `cancelAction` assigned where no save, submit or other cancellable action is under way
    /// (pages 398 and 402).
    #[error(
        "$event.cancelAction: no action such as a save or a submit is under way, so the current \
         event did not set it (XFA 3.3 pages 398 and 402)"
    )]
    NothingToCancel,
    /// `cancelAction` assigned a false value: a script may set it and must not clear it (page 402).
    #[error(
        "$event.cancelAction: a script may set it and must not attempt to clear it (XFA 3.3 page \
         402)"
    )]
    CancelCleared,
    /// A property assigned while the event replaces no text, so none of it is writable (page 399).
    #[error(
        "$event.{name}: read-only, since a script may write only change, selStart, selEnd and \
         cancelAction, and only where the event set them (XFA 3.3 page 399)"
    )]
    NotSetHere {
        /// The property.
        name: String,
    },
    /// A property no script may write (page 399).
    #[error(
        "$event.{name}: read-only, since a script may write only change, selStart, selEnd and \
         cancelAction (XFA 3.3 page 399)"
    )]
    ReadOnly {
        /// The property.
        name: String,
    },
    /// `selStart` or `selEnd` assigned something that is no position in `prevText` (page 403).
    #[error("$event.{name}: a position in prevText's {length} characters (XFA 3.3 page 403)")]
    NotAPosition {
        /// The property.
        name: String,
        /// How many characters `prevText` holds.
        length: usize,
    },
    /// `selStart` or `selEnd` assigned where the window did not say what the field held.
    #[error(
        "$event.{name}: the window did not say what the field held before the entry, so there is \
         no span to move"
    )]
    NoSpan {
        /// The property.
        name: String,
    },
    /// `selStart` assigned a position past `selEnd` (page 403).
    #[error("$event.selStart: {at} is past selEnd {end} (XFA 3.3 page 403)")]
    StartPastEnd {
        /// The position assigned.
        at: usize,
        /// `selEnd`.
        end: usize,
    },
    /// `selEnd` assigned a position before `selStart` (page 403).
    #[error("$event.selEnd: {at} is before selStart {start} (XFA 3.3 page 403)")]
    EndBeforeStart {
        /// The position assigned.
        at: usize,
        /// `selStart`.
        start: usize,
    },
}

/// Why a form did not answer one of the three questions a script puts to it: which containers a
/// path names, what one holds, and an assignment (ADR 6565).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormError {
    /// A qualified reference other than `$`, such as `$data` or `!`, whose DOM this form does not
    /// follow (page 114).
    #[error("the qualified reference {name} (page 114) other than $")]
    QualifiedReference {
        /// The reference, as the path's first step names it.
        name: String,
    },
    /// The `parent` property (page 114).
    #[error("the property parent (page 114)")]
    Parent,
    /// A relative index in a qualified reference (page 120).
    #[error("a relative index in a qualified reference, which cannot infer one (page 120)")]
    RelativeIndex,
    /// The names the scripts ask for have taken more looking up than one form is given
    /// ([`xfa_form::template::MAX_LISTED`]).
    #[error("the form's names take more looking up than its scripts are given")]
    OutOfNames,
    /// `$event` itself, an object whose properties a script reads (page 398).
    #[error("$event: an object, of which a script reads a property (XFA 3.3 page 398)")]
    EventObject,
    /// A path continuing past a property of `$event`, which is a value.
    #[error("$event.{property}: a value, which holds nothing named {rest}")]
    EventValue {
        /// The property.
        property: String,
        /// The rest of the path, its names joined by `.`.
        rest: String,
    },
    /// A property of `$event` refused.
    #[error(transparent)]
    Event(#[from] EventError),
    /// The activation's budget of assigned text is spent ([`super::Form::limit_text`]).
    #[error("the activation ran out of room for text")]
    OutOfText,
    /// No container has the number.
    #[error("the form has no such container")]
    NoSuchContainer,
    /// A container that is neither a field nor an exclusion group, which holds no value (page 379).
    #[error("a {} holds no value (page 379)", .class.name())]
    HoldsNoValue {
        /// The container's class.
        class: Class,
    },
    /// The question could not be put: a host reaching its form over a channel of its own, whose
    /// failures are the host's types, says why in its own words. The form itself never answers
    /// with this.
    #[error("{0}")]
    Unasked(String),
}
