//! XFA 3.3's template, read as far as binding a field to its data and writing that data needs.
//!
//! The template is the packet that describes the form's characteristics — its fields, its
//! calculations, its validations and its formatting (XFA 3.3 chapter 2). This module reads its
//! containers — `subform`, `subformSet`, `field`, `exclGroup`, `area`, `pageSet`, `pageArea` —
//! with each one's name, its `scope`, its `bind`, its `ui`, its `items`, its `occur`, its
//! `value`'s type, its `locale`, the pictures of its `ui`, `bind` and `validate` and its
//! `validate`'s tests and messages, the script and `override` of its `calculate` and its `event`
//! elements' activity and script, `submit` or `execute` (ADRs 2396, 2414, 2450, 2506, 2738); its
//! `value`'s content, the default page 182 initialises a field with; and, for the layout, its box
//! model, `font`, `para`, `caption`, `checkButton` and `format` picture (ADR 4278). The packet is
//! read with its prototype references followed first, as page 225 resolves them at load (ADR
//! 4407).
//!
//! Two questions are answered from it. **Which container an `AcroForm` field is**: XFA 3.3 chapter
//! 2, *Field Names* (pages 72–73), makes an XFAF form's PDF field name a SOM expression pointing
//! at the field element, and chapter 3, *Reference by Class* and *Transparent Nodes* (pages
//! 94–96), is the part of that grammar the expression uses. **Which data node the container binds
//! to**: chapter 4, *Basic Data Binding to Produce the XFA Form DOM* (pages 171–215) — a direct
//! match by name and by index among same-named siblings, through the transparent nodes page 193
//! lists. Both, and the layout's targets, are SOM expressions, which the `som` module resolves
//! (chapter 3, pages 86–121; ADR 8253). XFA 3.3 is cited and paraphrased, never quoted (RFC
//! 0011's preamble).

mod drawing;
mod event;
mod geometry;
mod pagination;
mod prototype;
mod som;
mod views;

pub use drawing::{
    Aspect, Barcode, Border, Cap, Comb, Corner, DataPrep, Edge, Figure, Fill, Hand, Hatch,
    ImageContent, Mark, Outline, Pen, Rgb, Shade, Shape, Slope, Stroke, TextLocation, Toward,
    Transfer, Widget,
};
pub use event::{Content, Execute, Submit};
pub(crate) use geometry::MAX_TYPEFACE;
pub use geometry::{
    Anchor, BoxModel, Caption, CheckButton, ContentArea, Decoration, Draw, Fixed, Font, HAlign,
    LetterSpacing, Line, Margin, Medium, Member, Para, Placement, Strategy, VAlign, measurement,
};
pub use pagination::{
    Blank, Break, BreakTo, Keep, Keeping, Leaders, PagePosition, Pagination, Paging, Parity,
};
pub use prototype::Unfollowed;
pub use som::{
    Construct, FormSomNode, Located, MAX_EXPRESSION, MAX_LISTED, MAX_SEARCHED, MAX_STEPS,
    MAX_VISITS, Names, SomNode, StrayEscape, Unresolved, terms,
};

use std::collections::BTreeMap;

use crate::merge::MergeMode;
use crate::xml::{Element, Tree};

/// What reading a template read past, for a caller that holds the packet's container to record:
/// the reader holds no document, so the caller, which does, records each where the packet is
/// (ADR 3621). In this program `pdf_model::xfa` records each as a repair class at the stream, by
/// an exhaustive match, so a reading added here is a class added there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noted {
    /// An attribute that does not read as the value its grammar gives it — an `occur` bound, a
    /// `fracDigits` or a `leadDigits`, a measurement, an `anchorType`, a `rotate`, a font's size,
    /// a `color`'s `value`, a `scriptTest` and the like — was read as absent, the grammar's
    /// default standing in its place.
    AttributeUnusable,
    /// A `contentArea` stating no `w` or no `h`, which page 264 makes mandatory, was given its
    /// minimum or zero in its place: page 265's recovery from a template that breaks a
    /// "mandatory", and so a reading of something the template does not say.
    ContentAreaSizeAbsent,
}

/// The container classes this module reads, by their element names in XFA 3.3's template grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `subform`.
    Subform,
    /// `subformSet`, which page 333 makes the mark of a dynamic form.
    SubformSet,
    /// `field`.
    Field,
    /// `exclGroup`, a set of buttons of which one at most is on.
    ExclGroup,
    /// `area`, which page 193 makes transparent to binding even when it is named.
    Area,
    /// `pageSet`.
    PageSet,
    /// `pageArea`, a master page.
    PageArea,
}

impl Class {
    /// The class an element names, if it is one of the containers.
    fn of(local: &str) -> Option<Self> {
        Some(match local {
            "subform" => Self::Subform,
            "subformSet" => Self::SubformSet,
            "field" => Self::Field,
            "exclGroup" => Self::ExclGroup,
            "area" => Self::Area,
            "pageSet" => Self::PageSet,
            "pageArea" => Self::PageArea,
            _ => return None,
        })
    }

    /// The name `#class` spells this class with (chapter 3, *Reference by Class*).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Subform => "subform",
            Self::SubformSet => "subformSet",
            Self::Field => "field",
            Self::ExclGroup => "exclGroup",
            Self::Area => "area",
            Self::PageSet => "pageSet",
            Self::PageArea => "pageArea",
        }
    }
}

/// A container's `bind match`, the four values chapter 4 page 176 lists; `once` is the default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Bind {
    /// `once`: the normal matching rules.
    Once,
    /// `none`: bound to no data node.
    None,
    /// `global`: the field's data may be outside the record.
    Global,
    /// `dataRef`, with the SOM expression its `ref` names.
    DataRef(String),
}

/// A container's `occur` (XFA 3.3 pages 263 and 339–345 for a `subform` or `subformSet`, pages
/// 294–302 for a `pageArea` or `pageSet`, the element at page 786).
///
/// **A subform's defaults are a reading, because the text gives two.** Page 339 opens by giving
/// every missing attribute of a present element the default 1, and page 786 gives `initial` a
/// default of 1; pages 263, 340, 341 and 357 say `max` and `initial` duplicate `min`, and page
/// 357's Example 9.17 is built on it. The majority, and the one with a worked example, is taken:
/// an absent `min` is 1, an absent `max` and an absent `initial` are the `min` (ADR 3917).
///
/// **A page container's defaults are page 786's other ones**, and the text gives them once
/// (ADR 7150). Of `min`, "if the enclosing container is a pageArea element or a pageSet element
/// the default is 0"; of `max`, which "defaults to the value of the min property", where `min` is
/// absent, "if the enclosing container is a pageArea element or a pageSet element the default is
/// -1".
///
/// Page 298 says the same of a page container with no `occur` at all, which "allows itself to
/// replicate without limit". Page 786 gives `initial` "no meaning" there, and it is left at `min`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Occur {
    /// The fewest instances a non-empty merge makes at one place (page 343).
    pub(crate) min: u32,
    /// The most a non-empty merge makes at one place; `None` for page 341's -1, no limit.
    pub(crate) max: Option<u32>,
    /// How many an empty merge makes (page 339).
    pub(crate) initial: u32,
    /// Whether the container states an `occur` element: a leader or trailer subform that does
    /// not is laid down without limit (page 326's Example 8.46).
    pub(crate) stated: bool,
}

impl Occur {
    /// A `class` container's bounds where it has no `occur` element: page 339's three 1s for a
    /// subform, page 298's unlimited replication from none for a `pageArea` or `pageSet`.
    fn absent(class: Class) -> Self {
        if Self::paginates(class) {
            Self {
                min: 0,
                max: None,
                initial: 0,
                stated: false,
            }
        } else {
            Self {
                min: 1,
                max: Some(1),
                initial: 1,
                stated: false,
            }
        }
    }

    /// Whether page 786 gives `class` the page containers' defaults rather than a subform's.
    fn paginates(class: Class) -> bool {
        matches!(class, Class::PageArea | Class::PageSet)
    }

    /// Reads a `class` container's `occur` element. A bound that does not read as the integer
    /// page 786 gives it — a `min` or `initial` below zero, a `max` below -1 — is read as absent
    /// and noted.
    fn read(occur: &Element, class: Class, noted: &mut Vec<Noted>) -> Self {
        let mut bound = |name: &str| -> Option<i64> {
            let value = occur.attribute(name)?;
            let read = value.trim().parse::<i64>().ok().filter(|&n| {
                // Page 341 lets `max` alone be -1; the others are non-negative integers.
                n >= if name == "max" { -1 } else { 0 }
            });
            if read.is_none() {
                note(noted, Noted::AttributeUnusable);
            }
            read
        };
        let saturate = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
        let stated_min = bound("min").map(saturate);
        let absent = Self::absent(class);
        let min = stated_min.unwrap_or(absent.min);
        let max = match bound("max") {
            Some(-1) => None,
            Some(n) => Some(saturate(n)),
            // Page 786: `max` "defaults to the value of the min property", and to the class's
            // own default only "[i]n the absence of a min property".
            None if stated_min.is_some() => Some(min),
            None => absent.max,
        };
        let initial = bound("initial").map_or(min, saturate);
        Self {
            min,
            max,
            initial,
            stated: true,
        }
    }

    /// Whether the bounds differ or are unbounded, page 333's dynamic subform.
    pub(crate) fn varies(self) -> bool {
        self.max != Some(self.min)
    }
}

/// A container's `presence` (XFA 3.3 pages 67–68), which page 68 says leaves data binding
/// alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Presence {
    /// `visible`, the default the `subform` element gives first (page 841).
    #[default]
    Visible,
    /// `hidden`: takes no space and is not drawn, but calculates.
    Hidden,
    /// `invisible`: takes its space and is not drawn.
    Invisible,
    /// `inactive`: hidden, and its calculations, validations and events do not run.
    Inactive,
}

impl Presence {
    fn of(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("hidden") => Self::Hidden,
            Some("invisible") => Self::Invisible,
            Some("inactive") => Self::Inactive,
            // The default, which a value the grammar does not list falls back to as well.
            _ => Self::Visible,
        }
    }

    /// The presence a container inside a container whose presence is `outer` takes part with:
    /// the more restrictive of the two. Page 68: "When an outer container contains inner
    /// containers, and the outer container has a presence value that restricts its behavior,
    /// the inner containers inherit the outer container’s restricted behavior regardless of
    /// their presence values." Its table orders the values by the phases each takes part in —
    /// `visible` all five, `invisible` binding, automation and layout, `hidden` binding and
    /// automation, `inactive` binding alone — so each restricts every one before it.
    #[must_use]
    pub fn within(self, outer: Self) -> Self {
        if outer.phases() < self.phases() {
            outer
        } else {
            self
        }
    }

    /// How many of page 68's five phases a container with this presence takes part in.
    fn phases(self) -> u8 {
        match self {
            Self::Visible => 5,
            Self::Invisible => 3,
            Self::Hidden => 2,
            Self::Inactive => 1,
        }
    }
}

/// A `subformSet`'s `relation` (XFA 3.3 pages 349–353; the attribute at page 851 lists
/// `ordered` first, its default).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Relation {
    /// Every member, in template order, as a nameless subform would hold them.
    #[default]
    Ordered,
    /// The member whose data comes first, and only it.
    Choice,
    /// Every member, those that match data first and in data order.
    Unordered,
}

impl Relation {
    fn of(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("choice") => Self::Choice,
            Some("unordered") => Self::Unordered,
            _ => Self::Ordered,
        }
    }
}

/// A container's picture clauses: the `picture` of its `ui` (the edit pattern), its `bind` (the
/// data pattern) and its `validate`, as XFA 3.3 page 161's table names them.
#[derive(Debug, Clone, Default)]
pub struct Pictures {
    pub(crate) edit: Option<String>,
    /// Its `format`'s `picture`: the output pattern a field is displayed through (page 164,
    /// Rule 3; page 745).
    pub format: Option<String>,
    pub(crate) bind: Option<String>,
    /// Its `validate`'s `picture`, which the format test reads (page 880).
    pub validate: Option<String>,
    /// Its `validate`'s `formatTest` (page 880).
    pub(crate) format_test: FormatTest,
    /// Its `validate`'s `nullTest` (pages 880–881).
    pub null_test: NullTest,
    /// Its `validate`'s `scriptTest` (page 881).
    pub script_test: ScriptTest,
    /// Its `validate`'s `message` texts, each by the test its `name` gives it — `nullTest`,
    /// `formatTest` or `scriptTest` (page 383) — and the form designer's words for that test.
    pub(crate) messages: Vec<(String, String)>,
}

impl Pictures {
    /// The form designer's message for `test` (page 383), where the `validate` element gives one.
    #[must_use]
    pub fn message(&self, test: &str) -> Option<&str> {
        self.messages
            .iter()
            .find(|(name, _)| name == test)
            .map(|(_, text)| text.as_str())
    }
}

/// A `validate` element's `nullTest` (XFA 3.3 pages 880–881, the levels of page 384).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NullTest {
    /// No null test: page 881's default, an empty field being acceptable.
    #[default]
    Disabled,
    /// An empty value is warned about, and the person may dismiss or override it (page 384).
    Warning,
    /// An empty value makes the container invalid (page 384).
    Error,
}

/// A `validate` element's `scriptTest` (XFA 3.3 page 881, the levels of page 385).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScriptTest {
    /// A value the script reports erroneous is refused: page 881's default.
    #[default]
    Error,
    /// A value the script reports erroneous is warned about, and the person may proceed.
    Warning,
    /// No script test.
    Disabled,
}

/// A `validate` element's `formatTest` (XFA 3.3 page 880, the levels of pages 384–385).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum FormatTest {
    /// A value the picture cannot format is warned about, and the person may override it: page
    /// 880's default.
    #[default]
    Warning,
    /// No format test.
    Disabled,
    /// A value the picture cannot format is refused.
    Error,
}

/// The digits a `decimal` element allows on either side of its radix point (XFA 3.3 page 671).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digits {
    /// `fracDigits`: the most digits after the point; page 671's default is 2 and `-1`, read here
    /// as `None`, allows any number.
    pub fraction: Option<usize>,
    /// `leadDigits`: the most digits before the point; page 671's default, `-1`, read here as
    /// `None`, retains however many there are.
    pub lead: Option<usize>,
}

impl Default for Digits {
    fn default() -> Self {
        Self {
            fraction: Some(2),
            lead: None,
        }
    }
}

impl Digits {
    /// The limits `element` states, the defaults for one it does not or states badly: `-1` is
    /// page 671's no limit, and a value that is no integer or is below `-1` is read as absent and
    /// noted as [`Noted::AttributeUnusable`].
    fn of(element: &Element, noted: &mut Vec<Noted>) -> Self {
        let mut bound = |name: &str, default: Option<usize>| {
            let Some(text) = element.attribute(name) else {
                // not a repair: page 671 states both defaults, which `Digits::default` holds.
                return default;
            };
            match text.trim().parse::<i64>() {
                Ok(-1) => None,
                // not a repair: a negative limit is matched just above and below, so the
                // conversion fails on none.
                Ok(limit) if limit >= 0 => usize::try_from(limit).ok(),
                _ => {
                    note(noted, Noted::AttributeUnusable);
                    default
                }
            }
        };
        let default = Self::default();
        Self {
            fraction: bound("fracDigits", default.fraction),
            lead: bound("leadDigits", default.lead),
        }
    }
}

/// The language of a script, by its `contentType` (XFA 3.3 page 412: absent means `FormCalc`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Language {
    /// No `contentType`, or `application/x-formcalc`: chapter 25's language.
    FormCalc,
    /// `application/x-javascript`.
    JavaScript,
    /// Any other `contentType`, as written.
    Other(String),
}

impl Language {
    /// The language a `script` element's `contentType` attribute names.
    fn of(content_type: Option<&str>) -> Self {
        match content_type.map(str::trim) {
            None | Some("" | "application/x-formcalc") => Self::FormCalc,
            Some("application/x-javascript") => Self::JavaScript,
            Some(other) => Self::Other(other.to_owned()),
        }
    }
}

/// The `script` of a container's `calculate` element.
#[derive(Debug, Clone)]
pub struct Script {
    /// Its language.
    pub language: Language,
    /// Its text, as the template states it.
    pub text: String,
}

/// A named script object: a `script` element a subform's `variables` holds (XFA 3.3 pages 376–377).
///
/// Page 376: "XFA allows variables (defined using the variables element) to define named script
/// objects." Their properties and methods are referenced as `object.property` and
/// `object.method()`. The `variables` object is transparent (page
/// 95), so a script object is named as though it were a child of the subform holding it, and a
/// script reaches it by that name from the subform or any container under it (page 375's search up
/// the ancestors). Page 377: "Scripts can only reference script document variables if they have
/// the same contentType."
#[derive(Debug, Clone)]
pub struct ScriptObject {
    /// Its `name`, by which a script calls its functions.
    pub name: String,
    /// Its text and language.
    pub script: Script,
}

/// What a `calculate` element's `override` lets a person do to the calculated value (XFA 3.3
/// pages 641–642).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Override {
    /// The calculation is switched off, whatever anyone does.
    Disabled,
    /// The calculation is on and a person's attempt to set the value is an error, so the
    /// calculated value stands. The default where a `calculate` element states none.
    Error,
    /// The calculated value is mandatory and a person's attempt to set it is ignored.
    Ignore,
    /// The calculated value is recommended: a person may override it after a warning.
    Warning,
}

impl Override {
    /// The value an `override` attribute states; an absent one or one outside the four takes
    /// page 641's default for a `calculate` element that is written, `error`.
    fn of(attribute: Option<&str>) -> Self {
        match attribute.map(str::trim) {
            Some("disabled") => Self::Disabled,
            Some("ignore") => Self::Ignore,
            Some("warning") => Self::Warning,
            _ => Self::Error,
        }
    }
}

/// What one of a container's `event` elements does when it fires (XFA 3.3 pages 390–391, 703,
/// 706–707, 1539).
#[derive(Debug, Clone)]
pub struct Event {
    /// The `activity` it fires on.
    pub activity: String,
    /// The object its `ref` names as the one that generates the event (page 706).
    pub bound: Bound,
    /// Whether its `listen` is `refAndDescendents`, so that it also hears the event on every
    /// object its `ref` contains (page 387). Page 706 gives the default as `refOnly`.
    pub listens: bool,
    /// What it does.
    pub performs: Performs,
}

/// The object an event's `ref` names (XFA 3.3 pages 706–707): the container holding it, which is
/// the default, one of the two objects whose events this reader raises, or another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    /// `$`, or no `ref`: the container the event belongs to.
    Own,
    /// `$form` or `xfa.form`, the Form DOM, whose `ready` fires once the merge, its calculations
    /// and its validations are done (page 388).
    Form,
    /// `$host` or `xfa.host`, the application, whose `docReady` fires after the Form DOM's `ready`
    /// and before the document is rendered (pages 387–388 and 704).
    Host,
    /// `$layout` or `xfa.layout`, the Layout DOM (page 91's table), whose `ready` fires "when the
    /// layout is complete but rendering has not yet begun" (page 388; ADR 2783).
    Layout,
    /// Any other SOM expression — `$data`, another container — as the event states it: the
    /// inverted notation of page 404, which this reader does not follow.
    Other(String),
}

impl Bound {
    /// Reads a `ref` attribute's text.
    fn of(reference: Option<&str>) -> Self {
        match reference.map(str::trim) {
            None | Some("$") => Self::Own,
            Some("$form" | "xfa.form") => Self::Form,
            Some("$host" | "xfa.host") => Self::Host,
            Some("$layout" | "xfa.layout") => Self::Layout,
            Some(other) => Self::Other(other.to_owned()),
        }
    }
}

/// Page 703's one-of properties of an `event`: the one it states.
#[derive(Debug, Clone)]
pub enum Performs {
    /// A non-blank `script`, which a runner runs.
    Script(Script),
    /// A `submit`, which a host carries out as a submit-form action (ADR 2738).
    Submit(Submit),
    /// An `execute`, which calls a web service this reader does not call (ADR 2738).
    Execute(Execute),
    /// `encryptData` or `signData`, by its element name: a property this reader does not
    /// perform, kept so that an event stating one is reported where it fires rather than passing
    /// as an event that does nothing.
    Unperformed(&'static str),
}

/// Whether the `template` element asks for the choice-list events of the versions before XFA 2.4
/// (pages 392–393).
///
/// Page 392 requires 2.4's behaviour whenever the schema the template specifies is 2.4 or above,
/// so a template whose namespace names an earlier version has the earlier behaviour. A template of
/// a later schema has it only through the `originalXFAVersion` processing instruction: where its
/// first parameter, a namespace URI, names a version before 2.4 and another parameter is
/// `LegacyEventModel:1`, page 393 follows the earlier behaviour, and otherwise 2.4's. A namespace
/// that names no version is read as the current schema's, since nothing says it is older.
fn legacy_event_model(template: &Element) -> bool {
    let before_2_4 = |uri: &str| schema_version(uri).is_some_and(|version| version < (2, 4));
    if template.attribute("xmlns").is_some_and(before_2_4) {
        return true;
    }
    template
        .instructions
        .iter()
        .filter(|(target, _)| target == "originalXFAVersion")
        .any(|(_, content)| {
            let mut parameters = content.split_whitespace();
            parameters.next().is_some_and(before_2_4)
                && parameters.any(|parameter| parameter == "LegacyEventModel:1")
        })
}

/// The `(major, minor)` version an XFA template namespace URI names, as page 393's
/// `http://www.xfa.org/schema/xfa-template/2.1/` names 2.1.
fn schema_version(uri: &str) -> Option<(u32, u32)> {
    let (_, tail) = uri.split_once("xfa-template/")?;
    let version = tail.trim_end_matches('/');
    let (major, minor) = version.split_once('.')?;
    // not a repair: a URI naming no version is declined (None); `before_2_4` then answers
    //   false and nothing is read as an older version.
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Whether a field supports rich text, in the two words page 403 gives `$event`'s content types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// The field supports rich text.
    AllowRichText,
    /// It does not, and markup in its data is passed through rather than interpreted.
    PlainTextOnly,
}

impl Entry {
    /// The word page 403 gives it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::AllowRichText => "allowRichText",
            Self::PlainTextOnly => "plainTextOnly",
        }
    }
}

/// One container of the template.
#[derive(Debug, Clone)]
pub struct Container {
    /// Which container it is.
    pub class: Class,
    /// Its `name`; `None` where it states none, which page 193 makes it transparent for.
    pub name: Option<String>,
    /// Whether it states `scope="none"`, the named subform page 194 treats as nameless.
    pub(crate) scope_none: bool,
    /// Its `bind`.
    pub(crate) bind: Bind,
    /// The element its `ui` holds — `textEdit`, `checkButton`, `choiceList`, … — with the
    /// `choiceList`'s `open` beside it.
    pub ui: Option<(String, Option<String>)>,
    /// Its `items` elements, each with whether it states `save="1"`, and their values in order.
    pub items: Vec<(bool, Vec<String>)>,
    /// Whether its `value` holds an `exData` that is not `text/plain`: rich text, whose data is
    /// markup.
    pub(crate) rich: bool,
    /// What that `exData` holds: the default page 182 initialises the field with where the data
    /// does not fill it (page 45's Example 2.13).
    pub(crate) rich_default: RichDefault,
    /// Whether a person may enter rich text into it: its `ui`'s `textEdit`'s `allowRichText`
    /// (page 865), which is 0 where it is not stated and the `textEdit` holds no `exData`, and 1
    /// where it holds one. The schema gives `textEdit` no `exData` child, so a template that does
    /// not state the attribute allows none (ADR 2726). Plain for every other `ui`.
    pub entry: Entry,
    /// Whether its text may span lines: its `ui`'s `textEdit`'s `multiLine` (page 866), which is
    /// 0 in a field where it is not stated, and so for every other `ui` and a field without one.
    pub multi_line: bool,
    /// The element its `value` holds — `text`, `integer`, `decimal`, `float`, `date`, `time`,
    /// `dateTime`, … — the content type chapter 4's Rules 2A and 4 (pages 164–165) read.
    pub value_type: Option<String>,
    /// The content of its `value`'s element, where it states any and it is not rich text: the
    /// default page 182 initialises a field with wherever the data does not fill it.
    pub default: Option<String>,
    /// The digits its `value`'s `decimal` allows (page 671).
    pub digits: Digits,
    /// Its `locale`, page 1153's second source of the prevailing locale.
    pub(crate) locale: Option<String>,
    /// Its picture clauses.
    pub pictures: Pictures,
    /// Its `occur` (pages 263, 294–302 and 339–345); page 786's defaults for its class where it
    /// states none.
    pub(crate) occur: Occur,
    /// Its `presence` as the template states it (page 67), which no script has changed.
    pub(crate) presence: Presence,
    /// A `subformSet`'s `relation` (page 349); `ordered` for every other container.
    pub(crate) relation: Relation,
    /// Its `calculate`'s script, where it holds a non-blank one (page 379).
    pub calculation: Option<Script>,
    /// Its `calculate`'s `override` (page 641).
    pub calc_override: Override,
    /// Its `validate`'s script, where it holds a non-blank one: the script test of page 382.
    pub validation: Option<Script>,
    /// Its `event` elements that hold a non-blank script, in document order.
    pub events: Vec<Event>,
    /// The container it is in; `None` for a top-level subform.
    pub parent: Option<usize>,
    /// Its own containers, in document order.
    pub children: Vec<usize>,
    /// Its box model (pages 49–51 and 264–268), which the layout reads.
    pub box_model: BoxModel,
    /// The font its text is set in (page 741).
    pub font: Font,
    /// Its `para` (page 800).
    pub para: Para,
    /// Its `caption` (pages 643–645), where it has one: a field's, a draw's or an exclusion
    /// group's.
    pub caption: Option<Caption>,
    /// Its `ui`'s `checkButton`, where it holds one (page 650).
    pub check_button: Option<CheckButton>,
    /// Its `ui`'s widget's own border and margin (page 54), where its `ui` holds a widget.
    pub widget: Option<Widget>,
    /// Its `ui`'s `barcode`, where it holds one (pages 611–622).
    pub barcode: Option<Barcode>,
    /// Its `ui`'s `passwordEdit`'s `passwordChar`, where its `ui` holds one: the character shown
    /// in place of each of its value's (page 805), `*` where it states none.
    pub password_char: Option<char>,
    /// The `image` its `value` holds, where it holds one (pages 750–751): an `imageEdit` field's
    /// default, whose attributes say how the field's image value is read and placed.
    pub image: Option<ImageContent>,
    /// A `pageArea`'s `medium`, where it states a size (pages 780–781); `None` for every other
    /// container.
    pub medium: Option<Medium>,
    /// What it says about pages: its `id`, `keep` and breaks, and a page set's or page area's
    /// strategy and qualifications (pages 269–270 and 291–314).
    pub paging: Paging,
    /// What it holds that the layout places, in document order: its containers, its `draw`s and,
    /// for a `pageArea`, its `contentArea`s.
    pub members: Vec<Member>,
    /// The element of the packet it was read from, which a writer that empties its `value`
    /// splices at (ADR 3789).
    pub element: usize,
    /// Its `setProperty` children, in document order: a field's, an exclusion group's or a
    /// subform's (XFA 3.3 page 211).
    pub(crate) set_properties: Vec<SetProperty>,
    /// A field's `bindItems` (page 212); `None` for every other container.
    pub(crate) bind_items: Option<BindItems>,
    /// The named script objects its `variables` holds, in document order: a subform's (pages
    /// 376–377); empty for every other container.
    pub script_objects: Vec<ScriptObject>,
}

/// A `setProperty` (XFA 3.3 pages 210–212): a property of the object it sits in, which the
/// merge's step 5 copies a data value into ([`crate::merge`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetProperty {
    /// Its `ref`, the SOM expression naming the data value; empty where it states none.
    pub(crate) reference: String,
    /// Its `connection`, where it states a non-blank one: a web service's, not the Data DOM's.
    pub(crate) connection: Option<String>,
    /// Its `target`, the property copied into, a mandatory attribute (page 211); `None` where
    /// it states none.
    pub(crate) target: Option<String>,
}

impl SetProperty {
    /// Reads the `setProperty` element `element`.
    pub(crate) fn read(element: &Element) -> Self {
        Self {
            // not a repair: an absent `ref` is carried as the empty expression, which step 5
            //   declines by name; no reference is invented.
            reference: element.attribute("ref").unwrap_or("").trim().to_owned(),
            connection: stated(element, "connection"),
            target: stated(element, "target"),
        }
    }
}

/// A field's `bindItems` (XFA 3.3 page 212): the data nodes its `items` are made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindItems {
    /// Its `ref`, the SOM expression naming the set of data nodes; empty where it states none.
    pub(crate) reference: String,
    /// Its `connection`, where it states a non-blank one.
    pub(crate) connection: Option<String>,
    /// Its `valueRef`, mandatory (page 212); `None` where it states none.
    pub(crate) value_ref: Option<String>,
    /// Its `labelRef`, where it states one.
    pub(crate) label_ref: Option<String>,
}

/// The attribute `name` of `element`, trimmed, where it is stated and not blank.
fn stated(element: &Element, name: &str) -> Option<String> {
    element
        .attribute(name)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

impl Container {
    /// Whether it is a drop-down choice list, the one field page 392's `preOpen` and `postOpen`
    /// apply to: a field whose `ui` holds a `choiceList` whose `open` is `userControl`, the
    /// property's default, or `onEntry` (page 653). A list displayed `always` or for
    /// `multiSelect` never drops down.
    #[must_use]
    pub fn drops_down(&self) -> bool {
        self.class == Class::Field
            && matches!(
                &self.ui,
                Some((ui, open)) if ui == "choiceList"
                    && matches!(open.as_deref(), None | Some("userControl" | "onEntry"))
            )
    }

    /// Whether binding passes through this container as though it were not there and its
    /// children were its parent's (chapter 4 pages 193–194): a nameless subform, field or
    /// exclusion group that makes no explicit data reference, a subform stating `scope="none"`,
    /// and an area whatever its name.
    ///
    /// **A subform stating `bind match="none"` is taken as transparent too, and that is a reading
    /// rather than a sentence.** Page 176 says such a node binds to no data node and says nothing
    /// of its children; the only examples (chapter 9, pages 358–359) wrap bound subforms in one,
    /// and the children go on binding by name in the wrapper's parent. The one hybrid in the
    /// corpora that states it, `bug1815476.pdf`, carries a `datasets` packet whose values sit
    /// directly under the root's data group, which is that reading's evidence and not its source
    /// (ADR 2396).
    pub(crate) fn transparent_to_binding(&self) -> bool {
        match self.class {
            Class::Area | Class::SubformSet => true,
            Class::Subform => {
                self.scope_none
                    || self.bind == Bind::None
                    || (self.name.is_none() && !matches!(self.bind, Bind::DataRef(_)))
            }
            Class::Field | Class::ExclGroup => {
                self.name.is_none() && !matches!(self.bind, Bind::DataRef(_))
            }
            Class::PageSet | Class::PageArea => false,
        }
    }
}

/// A template's containers.
#[derive(Debug, Clone)]
pub struct Template {
    /// The form's containers, then those of its `proto` elements from [`Self::body`] on.
    containers: Vec<Container>,
    /// How many of `containers` are the form's: a `proto`'s content takes no part in the form
    /// except where something refers to it (page 225), so it is read after them, out of every
    /// walk of the form, for a layout's leaders and trailers (page 322).
    body: usize,
    draws: Vec<Draw>,
    content_areas: Vec<ContentArea>,
    roots: Vec<usize>,
    /// The first container of each `id` a container states, the form's before a `proto`'s: a
    /// form's targets name them once for each object that states one, so that a walk of the
    /// containers for each would cost their product (ADR 9891).
    by_id: BTreeMap<String, usize>,
    /// The container each draw and each content area is a member of, for a SOM expression that
    /// climbs from one by `parent` (page 103): it may climb at each of its steps, and a packet
    /// holds any number of expressions (ADR 9891).
    holders: BTreeMap<SomNode, usize>,
    /// Whether a choice list follows the event model of the versions before XFA 2.4 (pages
    /// 392–393), [`legacy_event_model`]'s answer.
    legacy_events: bool,
    /// The prototype references the reading did not follow (pages 226–229).
    unfollowed: Vec<Unfollowed>,
    /// Whether one of those is a container's or an `occur`'s, which page 333's test reads.
    unfollowed_shape: bool,
    /// Whether any element took what it holds from a prototype (page 229).
    prototyped: bool,
    /// The root subform's `mergeMode` (pages 172 and 847), which a writer binding through the
    /// merge hands it ([`crate::datasets::Datasets::keep`]).
    merge_mode: MergeMode,
}

/// Where a container's data is, by the binding chapter 4 states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Binding {
    /// A direct match: the data node at this path of `(name, index)` steps below the record, the
    /// data group the root subform binds whatever its name (chapter 4 page 182).
    Direct(Vec<(String, usize)>),
    /// `bind match="global"`: the direct match where there is one, else a data value of this
    /// name outside the record (chapter 6, pages 246–247). A field in page background has no
    /// direct match (page 271), which `None` says.
    Global(Option<Vec<(String, usize)>>, String),
    /// An explicit data reference, as a path below the record or below `xfa:data`.
    Explicit {
        /// The steps.
        steps: Vec<(String, usize)>,
        /// Whether they start at `xfa:data` (`$data`) rather than at the record (`$record`).
        from_data: bool,
    },
    /// `bind match="none"`: the template binds this container to nothing.
    Nothing,
}

/// Why a container's data could not be found by the part of chapter 4 this module reads.
pub type Unbindable = &'static str;

impl Template {
    /// Reads the template under `root`, the `template` element of a packet, for a caller that
    /// records nothing of what the reading noted ([`Self::read_noting`] answers that too).
    #[must_use]
    pub fn read(tree: &Tree, root: usize) -> Self {
        Self::read_noting(tree, root).0
    }

    /// Reads the template under `root`, the `template` element of a packet, with the classes of
    /// repair the reading made: the reader holds no document, so its caller, which does, records
    /// them (ADR 3621).
    ///
    /// Page 225 resolves prototype references as the Template DOM loads, so the template is read
    /// from its packet with every reference this reader follows followed (the `prototype`
    /// module); the element of every container the packet holds keeps its index in `tree`.
    ///
    /// Every element is read, as where the configuration names no view; [`Self::read_in_views`]
    /// reads the views it names.
    #[must_use]
    pub fn read_noting(tree: &Tree, root: usize) -> (Self, Vec<Noted>) {
        Self::read_in_views(tree, root, &[])
    }

    /// [`Self::read_noting`] of a form whose configuration lists `views` as its active ones
    /// ([`crate::config::Config::views`]): an element whose `relevant` leaves them is not in the
    /// template (pages 69–70), nor is a prototype outside them there to refer to (page 170).
    #[must_use]
    pub fn read_in_views(tree: &Tree, root: usize, views: &[String]) -> (Self, Vec<Noted>) {
        let included = views::included(tree, root, views);
        let resolved = prototype::resolve(&included, root);
        let tree = resolved.tree.as_ref();
        let mut noted = Vec::new();
        let mut template = Self {
            containers: Vec::new(),
            body: 0,
            draws: Vec::new(),
            content_areas: Vec::new(),
            roots: Vec::new(),
            by_id: BTreeMap::new(),
            holders: BTreeMap::new(),
            legacy_events: tree.get(root).is_some_and(legacy_event_model),
            unfollowed: resolved.unfollowed,
            unfollowed_shape: resolved.unfollowed_shape,
            prototyped: resolved.followed,
            merge_mode: MergeMode::read(tree, root),
        };
        let mut protos = Vec::new();
        template.read_elements(tree, &[root], &mut protos, false, &mut noted);
        template.body = template.containers.len();
        // A `proto` inside a `proto` is met as its holder is read, and read after it.
        let mut next = 0;
        while let Some(&proto) = protos.get(next) {
            next = next.saturating_add(1);
            template.read_elements(tree, &[proto], &mut protos, true, &mut noted);
        }
        for (at, container) in template.containers.iter().enumerate() {
            for member in &container.members {
                let node = match *member {
                    Member::Container(_) => continue,
                    Member::Draw(draw) => SomNode::Draw(draw),
                    Member::ContentArea(area) => SomNode::ContentArea(area),
                };
                template.holders.insert(node, at);
            }
            if let Some(id) = &container.paging.id
                && !template.by_id.contains_key(id)
            {
                template.by_id.insert(id.clone(), at);
            }
        }
        (template, noted)
    }

    /// Whether the active `views` leave anything of the template under `root` out of what
    /// [`Self::read_in_views`] reads: a name's index then counts other nodes there than in a
    /// packet that holds every one.
    #[must_use]
    pub fn leaves_out(tree: &Tree, root: usize, views: &[String]) -> bool {
        matches!(
            views::included(tree, root, views),
            std::borrow::Cow::Owned(_)
        )
    }

    /// Reads the containers and members under each element of `holders`, in document order. A
    /// `proto` met is put on `protos` rather than read; `in_proto` reads a `proto`'s own content,
    /// whose top-level containers are no roots of the form.
    fn read_elements(
        &mut self,
        tree: &Tree,
        holders: &[usize],
        protos: &mut Vec<usize>,
        in_proto: bool,
        noted: &mut Vec<Noted>,
    ) {
        let template = self;
        let mut pending: Vec<(usize, Option<usize>)> = Vec::new();
        for element in holders.iter().rev().filter_map(|&at| tree.get(at)) {
            pending.extend(element.children.iter().rev().map(|&child| (child, None)));
        }
        // An explicit stack in document order, so a hostile template's depth costs a vector and
        // not the call stack; `xml::MAX_DEPTH` has already bounded it.
        while let Some((index, parent)) = pending.pop() {
            let Some(element) = tree.get(index) else {
                continue;
            };
            if element.local == "proto" {
                protos.push(index);
                continue;
            }
            let Some(class) = Class::of(&element.local) else {
                template.read_member(tree, index, element, parent, noted);
                continue;
            };
            let at = template.containers.len();
            let mut container = Container {
                class,
                name: element
                    .attribute("name")
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned),
                scope_none: element.attribute("scope") == Some("none"),
                bind: Bind::Once,
                ui: None,
                items: Vec::new(),
                rich: false,
                rich_default: RichDefault::Null,
                entry: Entry::PlainTextOnly,
                multi_line: false,
                value_type: None,
                default: None,
                digits: Digits::default(),
                locale: element
                    .attribute("locale")
                    .filter(|locale| !locale.trim().is_empty())
                    .map(str::to_owned),
                pictures: Pictures::default(),
                occur: Occur::absent(class),
                presence: Presence::of(element.attribute("presence")),
                relation: Relation::of(element.attribute("relation")),
                calculation: None,
                calc_override: Override::Error,
                validation: None,
                events: Vec::new(),
                parent,
                children: Vec::new(),
                element: index,
                box_model: BoxModel::read(tree, index, element, noted),
                font: Font::read(tree, index, noted),
                para: Para::read(tree, index, noted),
                caption: if matches!(class, Class::Field | Class::ExclGroup) {
                    Caption::read(tree, index, noted)
                } else {
                    None
                },
                check_button: None,
                widget: None,
                barcode: None,
                password_char: None,
                image: None,
                medium: if class == Class::PageArea {
                    Medium::read(tree, index, noted)
                } else {
                    None
                },
                paging: Paging::read(tree, index, element),
                members: Vec::new(),
                set_properties: Vec::new(),
                bind_items: None,
                script_objects: Vec::new(),
            };
            read_properties(&mut container, tree, element, noted);
            read_script_objects(&mut container, tree, element);
            match parent.and_then(|parent| template.containers.get_mut(parent)) {
                Some(parent) => {
                    parent.children.push(at);
                    parent.members.push(Member::Container(at));
                }
                None if !in_proto => template.roots.push(at),
                None => {}
            }
            template.containers.push(container);
            pending.extend(
                element
                    .children
                    .iter()
                    .rev()
                    .map(|&child| (child, Some(at))),
            );
        }
    }

    /// Reads the element at `index` into its container's members where it is a `draw`, or a
    /// `contentArea` of a `pageArea`; any other element that is no container is a property, read
    /// with its container.
    fn read_member(
        &mut self,
        tree: &Tree,
        index: usize,
        element: &Element,
        parent: Option<usize>,
        noted: &mut Vec<Noted>,
    ) {
        let Some(holder) = parent.and_then(|parent| self.containers.get(parent)) else {
            return;
        };
        let member = match element.local.as_str() {
            "draw" => {
                let at = self.draws.len();
                self.draws.push(Draw::read(tree, index, element, noted));
                Member::Draw(at)
            }
            // Page 661 places a `contentArea` in a `pageArea` alone.
            "contentArea" if holder.class == Class::PageArea => {
                let at = self.content_areas.len();
                self.content_areas
                    .push(ContentArea::read(tree, index, element, noted));
                Member::ContentArea(at)
            }
            _ => return,
        };
        if let Some(holder) = parent.and_then(|parent| self.containers.get_mut(parent)) {
            holder.members.push(member);
        }
    }

    /// The `draw` at `index` of the template's list, which [`Member::Draw`] names.
    #[must_use]
    pub fn draw(&self, index: usize) -> Option<&Draw> {
        self.draws.get(index)
    }

    /// The `contentArea` at `index` of the template's list, which [`Member::ContentArea`] names.
    #[must_use]
    pub fn content_area(&self, index: usize) -> Option<&ContentArea> {
        self.content_areas.get(index)
    }

    /// The `locale` the container at `index` states or inherits from the nearest container
    /// above it that states one (page 1153's second source; page 153's EXAMPLE 4.33).
    pub(crate) fn locale(&self, index: usize) -> Option<&str> {
        let mut at = Some(index);
        while let Some(container) = at.and_then(|i| self.containers.get(i)) {
            if let Some(locale) = &container.locale {
                return Some(locale);
            }
            at = container.parent;
        }
        None
    }

    /// Whether a choice list's selection commit fires the events of the versions before XFA 2.4
    /// rather than 2.4's (pages 392–393): an `exit` at each commit and no `enter` between two.
    #[must_use]
    pub fn legacy_events(&self) -> bool {
        self.legacy_events
    }

    /// The top-level containers, the root subform among them, in document order.
    pub(crate) fn roots(&self) -> &[usize] {
        &self.roots
    }

    /// How many containers the form holds, from index zero: those of a `proto` lie past them,
    /// reached only by [`Self::subform_by_id`].
    #[must_use]
    pub fn container_count(&self) -> usize {
        self.body
    }

    /// How many containers the template holds, those of its `proto` elements among them.
    pub(crate) fn every_container(&self) -> usize {
        self.containers.len()
    }

    /// The subform whose `id` is `id`, the form's first and then a `proto`'s, which a leader's or
    /// a trailer's `#` target names (pages 314–326): `None` where no container has that `id`, and
    /// `Err` with the class of the container that has it where that is no subform.
    ///
    /// # Errors
    ///
    /// The container with that `id` is no subform (page 323).
    pub fn subform_by_id(&self, id: &str) -> Result<Option<usize>, Class> {
        let Some(at) = self.container_by_id(id) else {
            return Ok(None);
        };
        match self.containers.get(at).map(|c| c.class) {
            Some(Class::Subform) | None => Ok(Some(at)),
            Some(class) => Err(class),
        }
    }

    /// The container whose `id` is `id`, the form's first and then a `proto`'s.
    pub(crate) fn container_by_id(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    /// The container at an index this template handed out.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Container> {
        self.containers.get(index)
    }

    /// Whether the container at `index` is of the page background: a `pageSet`, a `pageArea`, or
    /// a container inside one, which page 388's note has the layout process assign to the form
    /// only after the Form DOM's `ready` has fired (ADR 2783). The walk up is bounded by the
    /// number of containers, so a parent chain that loops ends.
    #[must_use]
    pub fn in_page_background(&self, index: usize) -> bool {
        let mut at = Some(index);
        for _ in 0..=self.containers.len() {
            let Some(container) = at.and_then(|at| self.containers.get(at)) else {
                return false;
            };
            if matches!(container.class, Class::PageSet | Class::PageArea) {
                return true;
            }
            at = container.parent;
        }
        false
    }

    /// Whether the container at `index` can display a data value: a field or an exclusion group,
    /// and of those in page background only one "linked to the data by an explicit data
    /// reference" (page 271) or a field that binds to global data (page 301).
    #[must_use]
    pub fn displays_data(&self, index: usize) -> bool {
        self.get(index).is_some_and(|container| {
            matches!(container.class, Class::Field | Class::ExclGroup)
                && (matches!(container.bind, Bind::DataRef(_))
                    || (container.bind == Bind::Global && container.class == Class::Field)
                    || !self.in_page_background(index))
        })
    }

    /// Why this template is not an XFAF form's, if it is not: page 333's test, a `subformSet`
    /// or a subform's `occur` whose bounds differ or are unbounded (ADR 2380). Table 29's
    /// `/NeedsRendering` is the catalog's, and the caller reads it.
    ///
    /// Page 333 decides it "at the level of individual subforms", so a `pageArea`'s or a
    /// `pageSet`'s `occur`, which page 263 says controls how many times it is copied "into the
    /// Layout DOM during layout", makes no form dynamic: page 786's own default for one is
    /// unbounded (ADR 7150).
    #[must_use]
    pub fn dynamic(&self) -> Option<&'static str> {
        // not a repair: `body` counts containers already read, so the range is never past them.
        let form = self.containers.get(..self.body).unwrap_or_default();
        if form.iter().any(|c| c.class == Class::SubformSet) {
            return Some("its template holds a subformSet");
        }
        if form
            .iter()
            .any(|c| c.class == Class::Subform && c.occur.varies())
        {
            return Some("its template lets a container occur a varying number of times");
        }
        if self.unfollowed_shape {
            return Some(
                "a container or an occur of its template takes a prototype this reader does not \
                 follow (pages 226-229), so what page 333 tests is not known",
            );
        }
        None
    }

    /// The prototype references the reading did not follow, each with its reason (pages
    /// 226–229): each element keeps only what it states itself.
    #[must_use]
    pub fn prototypes_unfollowed(&self) -> &[Unfollowed] {
        &self.unfollowed
    }

    /// Whether any element of the template took what it holds from a prototype (page 229): a
    /// container's element may then hold less than the container is, the rest copied from
    /// elsewhere in the packet.
    #[must_use]
    pub fn prototyped(&self) -> bool {
        self.prototyped
    }

    /// The root subform's `mergeMode`, as [`MergeMode::read`] reads it.
    #[must_use]
    pub fn merge_mode(&self) -> &MergeMode {
        &self.merge_mode
    }

    /// Whether any container states a bind picture, which its data is read by (page 176).
    #[must_use]
    pub fn states_a_bind_picture(&self) -> bool {
        self.containers.iter().any(|c| c.pictures.bind.is_some())
    }

    /// The containers with a `calculate` script, in document order (the order the containers
    /// are read in).
    #[must_use]
    pub fn calculating(&self) -> Vec<usize> {
        (0..self.body)
            .filter(|&at| self.get(at).is_some_and(|c| c.calculation.is_some()))
            .collect()
    }

    /// Where the container at `target` binds, by chapter 4's direct match.
    ///
    /// # Errors
    ///
    /// [`Unbindable`], a sentence naming the construction this module does not follow.
    pub(crate) fn binding(&self, target: usize) -> Result<Binding, Unbindable> {
        let container = self
            .get(target)
            .ok_or("the template has no such container")?;
        if !matches!(container.class, Class::Field | Class::ExclGroup) {
            return Err("it names a template node that is not a field or an exclusion group");
        }
        let mut chain = Vec::new();
        let mut parent = container.parent;
        while let Some(at) = parent {
            chain.push(at);
            parent = self.get(at).and_then(|c| c.parent);
        }
        chain.reverse();
        // The first of the chain is the root subform, which binds the record whatever its name.
        let mut steps = Vec::new();
        let mut scope = chain.first().copied();
        let background = self.in_page_background(target);
        if background && !self.displays_data(target) {
            return Err(
                "it is on a master page and states no data reference, so nothing is \
                        matched to it (page 271)",
            );
        }
        for &ancestor in chain.iter().skip(1) {
            let Some(node) = self.get(ancestor) else {
                continue;
            };
            match node.class {
                Class::ExclGroup if !node.transparent_to_binding() => {
                    return Err(
                        "it is a button of a named exclusion group, whose value is the group's",
                    );
                }
                _ if node.transparent_to_binding() => {}
                // A container in page background binds only by a reference of its own, so its
                // contents stand in the scope the page set does.
                _ if background && matches!(node.bind, Bind::Once | Bind::None) => {}
                _ => {
                    if node.bind != Bind::Once {
                        return Err("it is inside a subform bound by an explicit data reference");
                    }
                    let name = node
                        .name
                        .clone()
                        .ok_or("a nameless subform binds nothing")?;
                    steps.push((name.clone(), self.index_in_scope(scope, ancestor, &name)));
                    scope = Some(ancestor);
                }
            }
        }
        match &container.bind {
            Bind::None => Ok(Binding::Nothing),
            Bind::DataRef(reference) => explicit(reference, &steps),
            Bind::Once | Bind::Global => {
                let name = container
                    .name
                    .clone()
                    .ok_or("it is nameless and states no data reference, so it binds nothing")?;
                if background {
                    return Ok(Binding::Global(None, name));
                }
                steps.push((name.clone(), self.index_in_scope(scope, target, &name)));
                Ok(if container.bind == Bind::Global {
                    Binding::Global(Some(steps), name)
                } else {
                    Binding::Direct(steps)
                })
            }
        }
    }

    /// How many containers named `name` bind normally in `scope` before `target`, binding's
    /// view of the scope: its transparent containers looked through (page 193) and its master
    /// pages left out. Page 195 pairs same-named siblings by this index.
    fn index_in_scope(&self, scope: Option<usize>, target: usize, name: &str) -> usize {
        let children = match scope.and_then(|scope| self.get(scope)) {
            Some(scope) => scope.children.clone(),
            None => self.roots.clone(),
        };
        let mut seen = 0;
        let mut pending: Vec<usize> = children.into_iter().rev().collect();
        while let Some(at) = pending.pop() {
            if at == target {
                return seen;
            }
            let Some(container) = self.get(at) else {
                continue;
            };
            if matches!(container.class, Class::PageSet | Class::PageArea) {
                continue;
            }
            if container.transparent_to_binding() {
                pending.extend(container.children.iter().rev());
            } else if container.name.as_deref() == Some(name)
                && matches!(container.bind, Bind::Once | Bind::Global)
            {
                seen = seen.saturating_add(1);
            }
        }
        seen
    }
}

/// The properties of one container element — its `bind`, `ui`, `items`, `value`, `validate` and
/// `occur` — read into `container`.
/// The `ui` element `ui`, at `at`, of `container`: the element it holds, with a `choiceList`'s
/// `open`, whether a `textEdit` allows rich text (page 865), a `checkButton`'s size, shape and mark
/// (page 650), and the widget's own border and margin (page 54).
fn read_ui(
    container: &mut Container,
    tree: &Tree,
    (at, ui): (usize, &Element),
    properties: &[usize],
    noted: &mut Vec<Noted>,
) {
    container.check_button = tree
        .child(at, "checkButton")
        .map(|button| CheckButton::read(tree, button, noted));
    container.widget = Widget::of_ui(tree, at, properties, noted);
    container.barcode = tree
        .child(at, "barcode")
        .and_then(|barcode| tree.get(barcode))
        .map(|barcode| Barcode::of(barcode, noted));
    let Some(kind) = ui
        .children
        .iter()
        .filter_map(|&kind| tree.get(kind))
        .find(|kind| kind.local != "extras" && kind.local != "picture")
    else {
        return;
    };
    // Page 805: the character echoed for each of a password's, an asterisk by default; the
    // first character of what is written, the property being "a single character".
    // not a repair: page 805 states the default.
    container.password_char = (kind.local == "passwordEdit").then(|| {
        kind.attribute("passwordChar")
            .and_then(|written| written.chars().next())
            .unwrap_or('*')
    });
    container.ui = Some((
        kind.local.to_string(),
        kind.attribute("open").map(str::to_owned),
    ));
    let rich = kind.local == "textEdit"
        && match kind.attribute("allowRichText") {
            Some(stated) => stated == "1",
            None => kind
                .children
                .iter()
                .filter_map(|&child| tree.get(child))
                .any(|child| child.local == "exData"),
        };
    container.multi_line =
        kind.local == "textEdit" && kind.attribute("multiLine").map(str::trim) == Some("1");
    container.entry = if rich {
        Entry::AllowRichText
    } else {
        Entry::PlainTextOnly
    };
}

/// What a rich field's `value`'s `exData` holds (page 708), the default page 182 initialises it
/// with (ADR 8174).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RichDefault {
    /// No content at all. Page 708: "When no data content is provided, the data content may be
    /// interpreted as representing a null value", which a field shows as nothing.
    Null,
    /// The markup of an `exData` of `text/html`, as the packet writes it (pages 217 and 708).
    Markup(String),
    /// Content of another type, or of `text/html` that is not markup: page 708 defines
    /// `text/plain` alone, and leaves "other text types" implementation-defined.
    Unread,
}

/// Whether the `value` at `value` holds an `exData`, and what (page 708): an `exData` of
/// `text/plain` is "\[u]nadorned text", the field's plain default; any other is rich text.
fn read_ex_data(container: &mut Container, tree: &Tree, value: usize) {
    container.rich = false;
    container.rich_default = RichDefault::Null;
    let Some((at, ex_data)) = tree
        .child(value, "exData")
        .and_then(|at| Some((at, tree.get(at)?)))
    else {
        return;
    };
    let content_type = ex_data.attribute("contentType").map(str::trim);
    if content_type == Some("text/plain") {
        return;
    }
    container.rich = true;
    let markup = tree.markup(at).filter(|written| !written.trim().is_empty());
    container.rich_default = match (content_type, markup) {
        (Some("text/html"), Some(written)) => RichDefault::Markup(written.to_owned()),
        (_, None) => RichDefault::Null,
        (_, Some(_)) => RichDefault::Unread,
    };
}

fn read_properties(
    container: &mut Container,
    tree: &Tree,
    element: &Element,
    noted: &mut Vec<Noted>,
) {
    for &child in &element.children {
        let Some(property) = tree.get(child) else {
            continue;
        };
        match property.local.as_str() {
            "bind" => {
                container.pictures.bind = picture(tree, child);
                container.bind = match property.attribute("match") {
                    Some("none") => Bind::None,
                    Some("global") => Bind::Global,
                    Some("dataRef") => {
                        // not a repair: an absent `ref` is carried as the empty expression, which
                        //   `explicit` refuses as unbindable; no reference is invented.
                        Bind::DataRef(property.attribute("ref").unwrap_or("").to_owned())
                    }
                    _ => Bind::Once,
                };
            }
            "ui" => {
                container.pictures.edit = picture(tree, child);
                read_ui(container, tree, (child, property), &element.children, noted);
            }
            "format" => container.pictures.format = picture(tree, child),
            "items" => {
                let values = property
                    .children
                    .iter()
                    .filter_map(|&item| tree.get(item))
                    .map(|item| item.text.clone())
                    .collect();
                container
                    .items
                    .push((property.attribute("save") == Some("1"), values));
            }
            "value" => {
                read_ex_data(container, tree, child);
                let kind = property.children.first().and_then(|&kind| tree.get(kind));
                container.value_type = kind.map(|kind| kind.local.to_string());
                // Page 182's default; rich text's markup is not a value this reader sets.
                container.default = kind
                    .filter(|kind| !container.rich && !kind.text.is_empty())
                    .map(|kind| kind.text.clone());
                container.digits = kind.map_or_default(|kind| Digits::of(kind, noted));
                container.image = kind
                    .filter(|kind| kind.local == "image")
                    .map(|image| ImageContent::of(image, noted));
            }
            "validate" => {
                container.pictures.validate = picture(tree, child);
                container.pictures.format_test = match level(property, "formatTest", noted) {
                    Some(Level::Disabled) => FormatTest::Disabled,
                    Some(Level::Error) => FormatTest::Error,
                    Some(Level::Warning) | None => FormatTest::Warning,
                };
                container.pictures.script_test = match level(property, "scriptTest", noted) {
                    Some(Level::Warning) => ScriptTest::Warning,
                    Some(Level::Disabled) => ScriptTest::Disabled,
                    Some(Level::Error) | None => ScriptTest::Error,
                };
                container.validation = script_of(tree, child);
                container.pictures.null_test = match level(property, "nullTest", noted) {
                    Some(Level::Warning) => NullTest::Warning,
                    Some(Level::Error) => NullTest::Error,
                    Some(Level::Disabled) | None => NullTest::Disabled,
                };
                container.pictures.messages = tree
                    .child(child, "message")
                    .and_then(|message| tree.get(message))
                    .map_or_default(|message| {
                        message
                            .children
                            .iter()
                            .filter_map(|&text| tree.get(text))
                            .filter_map(|text| {
                                let said = text.text.split_whitespace().collect::<Vec<_>>();
                                Some((text.attribute("name")?.to_owned(), said.join(" ")))
                            })
                            .filter(|(_, said)| !said.is_empty())
                            .collect()
                    });
            }
            "event" => read_event(container, tree, child, property),
            "calculate" => read_calculate(container, tree, child, property),
            "occur" => container.occur = Occur::read(property, container.class, noted),
            // Page 211: a field, an exclusion group or a subform may hold any number.
            "setProperty"
                if matches!(
                    container.class,
                    Class::Field | Class::ExclGroup | Class::Subform
                ) =>
            {
                container.set_properties.push(SetProperty::read(property));
            }
            // Page 212: it is always legal for a field to have one; the template grammar gives
            // no other container one.
            "bindItems" if container.class == Class::Field => {
                container.bind_items = Some(BindItems {
                    // not a repair: an absent `ref` is carried as the empty expression, which
                    //   step 5 declines by name.
                    reference: property.attribute("ref").unwrap_or("").trim().to_owned(),
                    connection: stated(property, "connection"),
                    value_ref: stated(property, "valueRef"),
                    label_ref: stated(property, "labelRef"),
                });
            }
            _ => {}
        }
    }
}

/// What an `event` element does, where it states a non-blank `script` or one of page 703's
/// other one-of properties (XFA 3.3 pages 390–391 and 703), with the object its `ref` binds it to
/// and its `listen` (pages 387 and 706). An event stating none does nothing and is not kept.
fn read_event(container: &mut Container, tree: &Tree, child: usize, event: &Element) {
    /// Page 703's one-of properties this reader does not perform at all.
    const UNPERFORMED: [&str; 2] = ["encryptData", "signData"];
    let script = tree
        .child(child, "script")
        .and_then(|script| tree.get(script))
        .filter(|script| !script.text.trim().is_empty());
    let performs = if let Some(script) = script {
        Performs::Script(Script {
            language: Language::of(script.attribute("contentType")),
            text: script.text.clone(),
        })
    } else {
        let element = |name: &str| {
            tree.child(child, name)
                .and_then(|at| Some((at, tree.get(at)?)))
        };
        if let Some((at, submit)) = element("submit") {
            Performs::Submit(Submit::read(tree, at, submit))
        } else if let Some((_, execute)) = element("execute") {
            Performs::Execute(Execute::read(execute))
        } else {
            match UNPERFORMED
                .into_iter()
                .find(|name| tree.child(child, name).is_some())
            {
                Some(name) => Performs::Unperformed(name),
                None => return,
            }
        }
    };
    container.events.push(Event {
        // not a repair: page 703 underlines `click` in the element's syntax, and page 597's key
        // says "[u]nderlined words indicate the default value. The application uses this value if
        // the attribute is omitted."
        activity: event.attribute("activity").unwrap_or("click").to_owned(),
        bound: Bound::of(event.attribute("ref")),
        listens: event
            .attribute("listen")
            .is_some_and(|listen| listen.trim() == "refAndDescendents"),
        performs,
    });
}

/// A `calculate` element's `override` and its `script`, where it holds a non-blank one (XFA 3.3
/// pages 379 and 641).
fn read_calculate(container: &mut Container, tree: &Tree, child: usize, calculate: &Element) {
    container.calc_override = Override::of(calculate.attribute("override"));
    container.calculation = script_of(tree, child);
}

/// Each `script` a subform's `variables` holds that states a name and non-blank text: the named
/// script objects of XFA 3.3 pages 376–377. A nameless one can be reached by no reference, so it
/// is not kept, and a `variables`' other document variables (boilerplate, image references) are
/// not scripts. Page 376 gives `variables` to a subform alone.
fn read_script_objects(container: &mut Container, tree: &Tree, element: &Element) {
    if container.class != Class::Subform {
        return;
    }
    let held = element.children.iter().filter_map(|&child| {
        tree.get(child)
            .filter(|variables| variables.local == "variables")
    });
    for &child in held.flat_map(|variables| variables.children.iter()) {
        let Some(script) = tree.get(child) else {
            continue;
        };
        if script.local != "script" || script.text.trim().is_empty() {
            continue;
        }
        let Some(name) = script
            .attribute("name")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        container.script_objects.push(ScriptObject {
            name: name.to_owned(),
            script: Script {
                language: Language::of(script.attribute("contentType")),
                text: script.text.clone(),
            },
        });
    }
}

/// The `script` element under the automation element `property`, where it holds a non-blank one.
fn script_of(tree: &Tree, property: usize) -> Option<Script> {
    tree.child(property, "script")
        .and_then(|script| tree.get(script))
        .filter(|script| !script.text.trim().is_empty())
        .map(|script| Script {
            language: Language::of(script.attribute("contentType")),
            text: script.text.clone(),
        })
}

/// The text of the `picture` element under `property`, where it states a non-empty one.
fn picture(tree: &Tree, property: usize) -> Option<String> {
    let at = tree.child(property, "picture")?;
    let text = tree.get(at)?.text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// One of the three response levels a `validate` element's `nullTest`, `formatTest` and
/// `scriptTest` take (XFA 3.3 pages 384–385, 880–881).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Disabled,
    Warning,
    Error,
}

/// The level `validate`'s attribute `name` states, or `None` where it states none, so that the
/// caller puts its own default (page 880 for `formatTest`, page 881 for the other two) in its
/// place. Page 385 spells `scriptTest`'s middle level `warn`, where the reference grammar on page
/// 881 and every other test spell it `warning`: the two pages disagree, a template written by
/// either one means the same level, so both spellings read as [`Level::Warning`] for every test.
/// A value neither page lists is noted as [`Noted::AttributeUnusable`] and read as absent.
fn level(validate: &Element, name: &str, noted: &mut Vec<Noted>) -> Option<Level> {
    let stated = validate.attribute(name)?;
    match stated.trim() {
        "disabled" => Some(Level::Disabled),
        "warning" | "warn" => Some(Level::Warning),
        "error" => Some(Level::Error),
        _ => {
            note(noted, Noted::AttributeUnusable);
            None
        }
    }
}

/// Adds `class` to `noted` once.
#[cold]
fn note(noted: &mut Vec<Noted>, class: Noted) {
    if !noted.contains(&class) {
        noted.push(class);
    }
}

/// A `dataRef`'s SOM expression as a path: `$record.` or `$data.` followed by names with
/// optional indices, or `$.` relative to the data group the container's scope binds (chapter 4,
/// *Explicit Data References*, pages 199–200). Anything else — `..`, `*`, a `#class` — is not
/// followed, because page 200 makes node creation fail or multiply under it.
fn explicit(reference: &str, scope: &[(String, usize)]) -> Result<Binding, Unbindable> {
    let refused: Unbindable = "its data reference uses SOM grammar this module does not follow";
    let (from_data, mut steps, rest) = if let Some(rest) = reference.strip_prefix("$record.") {
        (false, Vec::new(), rest)
    } else if let Some(rest) = reference.strip_prefix("$data.") {
        (true, Vec::new(), rest)
    } else if let Some(rest) = reference.strip_prefix("$.") {
        (false, scope.to_vec(), rest)
    } else {
        return Err(refused);
    };
    for step in terms(rest).map_err(|_| refused)? {
        let (name, index) = match step.split_once('[') {
            Some((name, index)) => (
                // not a repair: a step whose index is not a number is refused as unresolvable;
                // nothing is substituted.
                name,
                index
                    .strip_suffix(']')
                    .and_then(|index| index.trim().parse().ok())
                    .ok_or(refused)?,
            ),
            None => (step.as_ref(), 0),
        };
        if name.is_empty() || name.starts_with('#') || name.contains('*') {
            return Err(refused);
        }
        steps.push((name.to_owned(), index));
    }
    Ok(Binding::Explicit { steps, from_data })
}

#[cfg(test)]
mod tests {
    use super::{Binding, Template};
    use crate::xml::parse;

    fn template(text: &str) -> Template {
        let tree = parse(text.as_bytes()).expect("well formed");
        Template::read(&tree, 0)
    }

    /// Chapter 2's Example 2.21: same-named fields in one subform are told apart by index, and
    /// the name with a leading `form` points where the name without one does.
    #[test]
    fn example_2_21_names_each_row_by_its_index() {
        let t = template(
            "<template><subform name=\"PurchaseOrder\"><subform name=\"Items\">\
             <field name=\"PartNo\"/><field name=\"Price\"/>\
             <field name=\"PartNo\"/><field name=\"Price\"/></subform></subform></template>",
        );
        let second = t
            .resolve("form.PurchaseOrder.Items.PartNo[1]")
            .expect("resolves");
        assert_eq!(
            t.resolve("PurchaseOrder[0].Items[0].PartNo[1]"),
            Some(second)
        );
        assert_eq!(
            t.binding(second),
            Ok(Binding::Direct(vec![
                ("Items".to_owned(), 0),
                ("PartNo".to_owned(), 1)
            ]))
        );
    }

    /// Page 193's Example 4.58: a nameless subform is transparent, so the field it wraps binds
    /// where it would without it — and `#subform[0]` still reaches it by class.
    #[test]
    fn a_nameless_subform_is_transparent_to_binding() {
        let t = template(
            "<template><subform name=\"registration\"><field name=\"first\"/>\
             <subform><field name=\"city\"/></subform></subform></template>",
        );
        let city = t
            .resolve("registration[0].#subform[0].city[0]")
            .expect("resolves");
        assert_eq!(t.resolve("registration.city"), Some(city));
        assert_eq!(
            t.binding(city),
            Ok(Binding::Direct(vec![("city".to_owned(), 0)]))
        );
    }

    /// `match="none"` binds the field to nothing; an unreferenced field on a master page and a button of a
    /// named exclusion group are said, not guessed at.
    #[test]
    fn what_binds_nothing_is_told_apart_from_what_is_not_followed() {
        let t = template(
            "<template><subform name=\"r\"><pageSet><pageArea name=\"p\">\
             <field name=\"onMaster\"/>\
             <field name=\"linked\"><bind match=\"dataRef\" ref=\"$.x\"/></field>\
             <field name=\"global\"><bind match=\"global\"/></field></pageArea></pageSet>\
             <field name=\"button\"><bind match=\"none\"/></field>\
             <exclGroup name=\"g\"><field name=\"on\"/></exclGroup></subform></template>",
        );
        let button = t.resolve("r.button").expect("button");
        assert_eq!(t.binding(button), Ok(Binding::Nothing));
        let master = t.resolve("r.#pageSet[0].p.onMaster").expect("master");
        assert!(t.binding(master).is_err());
        assert!(!t.displays_data(master));
        // Page 271's explicit reference and page 301's global data are what binds one there.
        let linked = t.resolve("r.#pageSet[0].p.linked").expect("linked");
        assert_eq!(
            t.binding(linked),
            Ok(Binding::Explicit {
                steps: vec![("x".to_owned(), 0)],
                from_data: false
            })
        );
        let global = t.resolve("r.#pageSet[0].p.global").expect("global");
        assert_eq!(
            t.binding(global),
            Ok(Binding::Global(None, "global".to_owned()))
        );
        assert!(t.displays_data(linked) && t.displays_data(global));
        let member = t.resolve("r.g.on").expect("member");
        assert!(t.binding(member).is_err());
        let group = t.resolve("r.g").expect("group");
        assert_eq!(
            t.binding(group),
            Ok(Binding::Direct(vec![("g".to_owned(), 0)]))
        );
    }

    /// Page 333's two marks of a dynamic template.
    #[test]
    fn a_varying_occurrence_or_a_subform_set_is_dynamic() {
        let fixed = template(
            "<template><subform name=\"r\"><occur min=\"1\" max=\"1\"/></subform></template>",
        );
        assert_eq!(fixed.dynamic(), None);
        // An absent `max` duplicates the `min` (*Repeating Elements using Occurrence Limits*).
        let three =
            template("<template><subform name=\"r\"><occur min=\"3\"/></subform></template>");
        assert_eq!(three.dynamic(), None);
        let varying =
            template("<template><subform name=\"r\"><occur max=\"-1\"/></subform></template>");
        assert!(varying.dynamic().is_some());
        let set = template("<template><subform name=\"r\"><subformSet/></subform></template>");
        assert!(set.dynamic().is_some());
    }

    /// Page 338's Example 9.4 writes `<occur min="0"/>` on the nameless subform around
    /// `DeliveryInstructions` and calls it optional with a default maximum of one. Page 786 gives
    /// an absent `max` the `min`'s value, and ADR 3917 takes that: the subform
    /// reads `max` 0, so it does not vary and makes no template dynamic, where page 338's sentence
    /// would make it vary between 0 and 1 (ADR 7190).
    #[test]
    fn page_338s_optional_section_reads_a_maximum_of_its_minimum() {
        let t = template(
            "<template><subform name=\"PO\"><subform layout=\"tb\">\
             <subform layout=\"position\"><occur min=\"0\"/>\
             <field name=\"DeliveryInstructions\"/></subform></subform></subform></template>",
        );
        let section = t.get(2).expect("the section is read");
        assert_eq!(
            section.occur,
            super::Occur {
                min: 0,
                max: Some(0),
                initial: 0,
                stated: true,
            }
        );
        assert_eq!(t.dynamic(), None);
    }

    /// Page 786's defaults for a page container: an absent `min` is 0, and an absent `max` with
    /// it is -1, no limit; page 298 gives a page container with no `occur` the same. A stated
    /// `min` is still what an absent `max` takes, as page 786 says `max` "defaults to the value of
    /// the min property". A subform beside them keeps its own default of 1.
    #[test]
    fn a_page_areas_occur_takes_page_786s_defaults() {
        let t = template(
            "<template><subform name=\"r\"><pageSet><pageArea name=\"p\"><occur/></pageArea>\
             <pageArea name=\"q\"/><pageArea name=\"m\"><occur min=\"2\"/></pageArea></pageSet>\
             <subform name=\"s\"><occur/></subform></subform></template>",
        );
        let occur = |index: usize| t.get(index).expect("the container is read").occur;
        let unlimited = super::Occur {
            min: 0,
            max: None,
            initial: 0,
            stated: false,
        };
        assert_eq!(occur(1), unlimited, "the pageSet, with no occur");
        assert_eq!(
            occur(2),
            super::Occur {
                stated: true,
                ..unlimited
            },
            "the pageArea with an empty occur"
        );
        assert_eq!(occur(3), unlimited, "the pageArea with no occur");
        assert_eq!(
            occur(4),
            super::Occur {
                min: 2,
                max: Some(2),
                initial: 2,
                stated: true,
            },
            "the pageArea whose occur states min alone"
        );
        assert_eq!(
            occur(5),
            super::Occur {
                min: 1,
                max: Some(1),
                initial: 1,
                stated: true,
            },
            "the subform with an empty occur"
        );
    }

    /// Page 333 decides static or dynamic "at the level of individual subforms": a static subform
    /// tree whose `pageArea` spells out page 786's own default, `<occur max="-1"/>`, or bounds its
    /// pages unequally, is not a dynamic form.
    #[test]
    fn a_page_areas_occur_does_not_make_a_form_dynamic() {
        let spelled = template(
            "<template><subform name=\"r\"><pageSet><pageArea name=\"p\"><occur max=\"-1\"/>\
             </pageArea></pageSet><field name=\"f\"/></subform></template>",
        );
        assert_eq!(spelled.dynamic(), None);
        let bounded = template(
            "<template><subform name=\"r\"><pageSet><occur min=\"1\" max=\"3\"/><pageArea \
             name=\"p\"/></pageSet><field name=\"f\"/></subform></template>",
        );
        assert_eq!(bounded.dynamic(), None);
    }

    /// Page 227, Example 6.4: a field's `font` that uses the prototype `#HELV-RED` is red 10pt
    /// Helvetica regular, the prototype's attributes and its `fill` inherited (2489-Z06).
    #[test]
    fn example_6_4_a_font_prototype_is_used() {
        let t = template(
            "<template><subform name=\"r\"><proto><font id=\"HELV-RED\" typeface=\"Helvetica\" \
             size=\"10pt\" weight=\"normal\" posture=\"normal\"><fill><color value=\"255,0,0\"/>\
             </fill></font></proto><field name=\"f\"><font use=\"#HELV-RED\"/></field>\
             </subform></template>",
        );
        let field = t.get(1).expect("the field is read");
        assert_eq!(field.font.typeface, "Helvetica");
        assert!((field.font.size - 10.0).abs() < 1e-9);
        assert_eq!(field.font.colour, [255, 0, 0]);
    }

    /// Page 333 reads the template after its prototypes are resolved (page 225: at load), so a
    /// subform whose varying `occur` is its prototype's is dynamic (2489-Z06).
    #[test]
    fn a_prototype_s_varying_occur_makes_the_template_dynamic() {
        let t = template(
            "<template><subform name=\"r\"><proto><subform id=\"P\"><occur max=\"-1\"/>\
             </subform></proto><subform name=\"s\" use=\"#P\"/></subform></template>",
        );
        assert!(t.dynamic().is_some());
    }

    /// An `occur` bound or a `decimal`'s digits that are no integer are read as the grammar's
    /// default and noted for the caller to log; a template stating integers notes nothing.
    #[test]
    fn a_bound_that_is_no_integer_is_noted() {
        let read = |text: &str| {
            let tree = parse(text.as_bytes()).expect("well formed");
            Template::read_noting(&tree, 0).1
        };
        assert_eq!(
            read(
                "<template><subform name=\"r\"><occur min=\"2\" max=\"-1\"/></subform></template>"
            ),
            []
        );
        let noted = read("<template><subform name=\"r\"><occur min=\"two\"/></subform></template>");
        assert!(noted.contains(&super::Noted::AttributeUnusable));
        let noted = read(
            "<template><field name=\"f\"><value><decimal fracDigits=\"-4\"/></value></field>\
             </template>",
        );
        assert_eq!(noted.len(), 1);
    }

    /// Page 385 spells `scriptTest`'s middle level `warn`, page 881 spells it `warning`: a
    /// template written by either page reads as the warning level.
    #[test]
    fn script_test_warn_is_page_385s_warning() {
        for spelling in ["warn", "warning"] {
            let t = template(&format!(
                "<template><field name=\"f\"><validate scriptTest=\"{spelling}\"/></field>\
                 </template>"
            ));
            let field = t.get(0).expect("the field is read");
            assert_eq!(field.pictures.script_test, super::ScriptTest::Warning);
        }
    }

    /// A test level neither page 385 nor page 881 lists is read as the default and noted, as an
    /// unusable `occur` is; a listed level notes nothing.
    #[test]
    fn an_unlisted_test_level_is_noted() {
        let read = |text: &str| {
            let tree = parse(text.as_bytes()).expect("well formed");
            Template::read_noting(&tree, 0)
        };
        let (t, noted) = read(
            "<template><field name=\"f\"><validate scriptTest=\"bogus\" nullTest=\"error\"/>\
             </field></template>",
        );
        assert!(noted.contains(&super::Noted::AttributeUnusable));
        let field = t.get(0).expect("the field is read");
        assert_eq!(field.pictures.script_test, super::ScriptTest::Error);
        assert_eq!(field.pictures.null_test, super::NullTest::Error);
        let (_, noted) = read(
            "<template><field name=\"f\"><validate scriptTest=\"disabled\" \
             formatTest=\"error\" nullTest=\"warning\"/></field></template>",
        );
        assert_eq!(noted, []);
    }

    /// Page 703 underlines `click` in the event element's syntax, so an event that states no
    /// `activity` fires on a click.
    #[test]
    fn an_event_without_an_activity_fires_on_a_click() {
        let t = template(
            "<template><field name=\"f\"><event ref=\"$\"><script>1</script></event></field>\
             </template>",
        );
        let field = t.get(0).expect("the field is read");
        assert_eq!(
            field.events.first().map(|event| event.activity.as_str()),
            Some("click")
        );
    }

    /// Example 10.4 (XFA 3.3 page 377): the `variables` of `form1` define the script object
    /// `foo`, kept by name with its language; a nameless `script` and a `text` variable are not
    /// script objects.
    #[test]
    fn example_10_4_s_script_object_is_read_by_name() {
        let t = template(
            "<template><subform name=\"form1\"><variables>\
             <script name=\"foo\" contentType=\"application/x-javascript\">var a = 0;\
             function sum(val1,val2) { return (val1 + val2) * this.factor; }</script>\
             <script>var lost = 1;</script><text name=\"CompanyName\">AnyCo</text>\
             </variables><field name=\"f1\"/></subform></template>",
        );
        let form1 = t.get(0).expect("the subform is read");
        let names: Vec<&str> = form1
            .script_objects
            .iter()
            .map(|object| object.name.as_str())
            .collect();
        assert_eq!(names, ["foo"]);
        assert!(
            form1
                .script_objects
                .iter()
                .all(|object| object.script.language == super::Language::JavaScript)
        );
        let field = t.get(1).expect("the field is read");
        assert!(field.script_objects.is_empty());
    }
}
