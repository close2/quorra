//! XFA 3.3's `config` packet, read for what binding a field's data and validating a form before a
//! save, a submit or a print depend on.
//!
//! These things are read, each where XFA 3.3 places it (ADR 2450):
//!
//! - **Chapter 15's extended mapping rules** (pages 508–509): the `data` element of a `common`
//!   element. Its `transform` elements' `picture` is sequence 14 of page 509's table, the default
//!   bind picture page 527 gives a field whose template states none, for the data elements the
//!   transform's `ref` names. The table's other rules — sequences 1 to 13 — change which data
//!   nodes exist, what they are named and what they hold, so this program, which carries none of
//!   them out, names them rather than binding past them (trap 5).
//! - **Page 1340's `validate`**: the activities before which validations run; `preSave` makes a
//!   save a moment the null test is run at, `prePrint` a print, and the default is `preSubmit`
//!   alone. Its fourth activity, `preExecute`, precedes a request to a web service a form's
//!   `execute` sends, and this program sends none, so it is not read.
//!   Page 1340's note has the Acrobat family look under `acrobat` and fall back to `present`, and
//!   this crate does the same, for a host that presents the form as the Acrobat family does.
//! - **Page 386's `validationMessaging`**: how the messages of a validation are presented.
//! - **Page 919's `relevant`**: the views of the template that are active, taken from `acrobat`
//!   and else from `present` as `validate` is, for the same reason (ADR 9580).
//! - **Pages 530–532's `record` and `range`** (sequences 12 and 13): which data groups are the
//!   records the merge binds in turn, and which of them it processes ([`Records`], ADR 7501).
//!
//! **Every `common` element's `data` is read.** XFA 3.3 places `common` under each application's
//! element (`present`, `acrobat`, …) and says nothing of which one's `data` a reader takes; a rule
//! stated in any of them is a rule some processor carries out over this form's data, so a rule
//! this program does not follow is named wherever it is stated. That is a choice, and the locale
//! reader's first `common` with a `locale` is its precedent (ADR 2414). XFA 3.3 is cited and
//! paraphrased, never quoted (RFC 0011's preamble).

use super::xml::Tree;

/// How a form's validation messages are presented: page 386's `validationMessaging`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Messaging {
    /// Each message on its own: page 386's default.
    #[default]
    Individually,
    /// Every message in one.
    Together,
    /// The first message alone, the others suppressed while their content stays invalid.
    FirstOnly,
    /// No message, the invalid content staying invalid.
    None,
}

/// Which data groups are records: page 531's `record` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RecordRule {
    /// No `record` element: the data loader takes the first, outermost data group in the
    /// document range as the one record (page 136).
    #[default]
    First,
    /// A node level: every data group that many levels below the start node, which is level 0.
    Level(u32),
    /// An element type: the first data group, in document order, whose local name it is, and
    /// every later data group of that name at the same depth (pages 531–532).
    Named(String),
}

/// What a form's `config` packet states about records: which data groups are records (page 531)
/// and which of them are processed (page 530).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Records {
    /// Which data groups are records.
    pub rule: RecordRule,
    /// `range`'s record numbers and number ranges, each inclusive and smallest first; `None`
    /// where the packet states no non-empty `range`, so that every record is processed.
    pub range: Option<Vec<(u64, u64)>>,
}

impl Records {
    /// Whether the record numbered `number`, the first in the document numbered 0, is processed
    /// (page 530).
    #[must_use]
    pub fn processes(&self, number: usize) -> bool {
        let Ok(number) = u64::try_from(number) else {
            return false;
        };
        self.range.as_ref().is_none_or(|range| {
            range
                .iter()
                .any(|&(low, high)| (low..=high).contains(&number))
        })
    }
}

/// Whether the merge re-normalises the Data DOM: page 891's `adjustData`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AdjustData {
    /// `1`, the default: "Coercion of the data is required" — the Data DOM is rearranged to fit
    /// the template's hierarchy after binding (page 891; re-normalisation, pages 203–210).
    #[default]
    Renormalise,
    /// `0`: "Coercion of the data is forbidden" — the Data DOM is altered only by the nodes the
    /// template explicitly references (page 891's last paragraph; page 199).
    Leave,
    /// Content page 891 does not list, or two `common` elements that disagree, as stated.
    Unlisted(String),
}

/// The default bind pictures a `config` packet gives data elements by name: each `transform`'s
/// `ref` and its `picture`, in document order (page 527).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BindPictures(Vec<(String, String)>);

impl BindPictures {
    /// Whether the packet gives any.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The default bind picture page 527 gives a data element named `name`; `None` where no
    /// `transform` names it.
    ///
    /// # Errors
    ///
    /// Two `transform`s naming it with different pictures: the element's reference says that
    /// overlapping transforms are order-sensitive and recommends against them, and states nothing
    /// that orders two pictures, so this program names the field rather than choosing one.
    pub(crate) fn of(&self, name: &str) -> Result<Option<&str>, String> {
        let mut named = self
            .0
            .iter()
            .filter(|(reference, _)| reference == name)
            .map(|(_, picture)| picture.as_str());
        let Some(first) = named.next() else {
            return Ok(None);
        };
        if named.any(|other| other != first) {
            return Err(format!(
                "its XFA config packet gives the data element {name:?} more than one default \
                 bind picture (XFA 3.3 page 527), and nothing there orders them"
            ));
        }
        Ok(Some(first))
    }
}

/// What a form's `config` packet states about its data and its validations.
#[derive(Debug, Clone)]
pub struct Config {
    /// Each `transform`'s `ref` and the default bind picture its `picture` gives, in document
    /// order (page 527).
    pictures: BindPictures,
    /// The extended mapping rules the `data` elements state that this program does not carry
    /// out, by element name (pages 508–509).
    unfollowed: Vec<String>,
    /// Each `record` element's rule, in document order, and each `range` element's list (pages
    /// 530–531); [`Config::read`] reduces them to [`Config::records`].
    record_rules: Vec<RecordRule>,
    ranges: Vec<Vec<(u64, u64)>>,
    /// What [`Config::records`] answers.
    records: Records,
    /// Each `adjustData` element's trimmed content, in document order; [`Config::read`] reduces
    /// them to [`Config::adjust_data`].
    adjust_stated: Vec<String>,
    /// What [`Config::adjust_data`] answers.
    adjust_data: AdjustData,
    /// Whether validations run before a form is saved to a file (page 1340's `preSave`).
    validates_on_save: bool,
    /// Whether validations run before a submit (page 1340's `preSubmit`, the default).
    validates_on_submit: bool,
    /// Whether validations run before a print (page 1340's `prePrint`).
    validates_on_print: bool,
    /// Page 386's option.
    messaging: Messaging,
    /// What [`Config::views`] answers.
    views: Vec<String>,
    /// The text of `config`'s `acrobat`, `acrobat7`, `dynamicRender` element, where it is stated.
    dynamic_render: Option<String>,
}

impl Default for Config {
    /// A form with no `config` packet, which page 1340 has validate before a submit and before
    /// nothing else.
    fn default() -> Self {
        Self {
            pictures: BindPictures::default(),
            unfollowed: Vec::new(),
            record_rules: Vec::new(),
            ranges: Vec::new(),
            records: Records::default(),
            adjust_stated: Vec::new(),
            adjust_data: AdjustData::default(),
            validates_on_save: false,
            validates_on_submit: true,
            validates_on_print: false,
            messaging: Messaging::default(),
            views: Vec::new(),
            dynamic_render: None,
        }
    }
}

impl Config {
    /// Reads the `config` element of `tree`; the defaults where `tree` holds none.
    #[must_use]
    pub fn read(tree: &Tree) -> Self {
        let mut config = Self::default();
        let Some(root) = tree.first("config") else {
            return config;
        };
        let applications: Vec<usize> = tree
            .get(root)
            .map_or_default(|element| element.children.clone());
        for &application in &applications {
            let Some(common) = tree.child(application, "common") else {
                continue;
            };
            if let Some(data) = tree.child(common, "data") {
                config.read_data(tree, data);
            }
            if let Some(text) = tree
                .child(common, "validationMessaging")
                .and_then(|at| tree.get(at))
            {
                config.messaging = match text.text.trim() {
                    "allMessagesTogether" => Messaging::Together,
                    "firstMessageOnly" => Messaging::FirstOnly,
                    "noMessages" => Messaging::None,
                    _ => Messaging::Individually,
                };
            }
        }
        // Page 1340's note: the Acrobat family reads `acrobat`'s `validate`, and `present`'s
        // only where `acrobat` states none. An element stated empty validates before nothing.
        let validate = ["acrobat", "present"].iter().find_map(|name| {
            let application = tree.child(root, name)?;
            tree.get(tree.child(application, "validate")?)
        });
        let lists = |activity: &str| {
            validate.is_some_and(|element| element.text.split_whitespace().any(|a| a == activity))
        };
        // Pages 919 and 926: a list in the `template` of the application's `common`.
        config.views = ["acrobat", "present"]
            .iter()
            .find_map(|name| {
                let common = tree.child(tree.child(root, name)?, "common")?;
                tree.get(tree.child(tree.child(common, "template")?, "relevant")?)
            })
            .map_or_default(|relevant| {
                let views = relevant.text.split_whitespace();
                views.map(str::to_owned).collect()
            });
        config.settle_records();
        config.settle_adjust_data();
        config.validates_on_save = lists("preSave");
        config.validates_on_print = lists("prePrint");
        // Page 1340 makes validating before a submit alone the default, and an element supplied
        // and left empty prevents even that.
        config.validates_on_submit = validate.is_none_or(|_| lists("preSubmit"));
        config.dynamic_render = tree
            .child(root, "acrobat")
            .and_then(|acrobat| tree.child(acrobat, "acrobat7"))
            .and_then(|acrobat7| tree.child(acrobat7, "dynamicRender"))
            .and_then(|at| tree.get(at))
            .map(|element| element.text.trim().to_owned());
        config
    }

    /// One `data` element's rules: each `transform`'s picture, and the name of every rule of page
    /// 509's table this program does not carry out.
    fn read_data(&mut self, tree: &Tree, data: usize) {
        let Some(element) = tree.get(data) else {
            return;
        };
        for &child in &element.children {
            let Some(rule) = tree.get(child) else {
                continue;
            };
            match rule.local.as_str() {
                // Sequences 1, 2 and 3 of page 509's table: the start node, the excluded
                // namespaces and attributes as data values.
                "startNode" | "excludeNS" | "attributes" => {
                    self.unfollowed.push(rule.local.to_string());
                }
                // Sequences 12 and 13, pages 530–531: a node level or an element type, and
                // record numbers and ranges of them, comma-separated. An empty element states
                // neither, and leaves page 136's one record and every record processed.
                "record" | "range" | "adjustData" if rule.text.trim().is_empty() => {}
                // Page 891: whether the merge re-normalises the Data DOM.
                "adjustData" => self.adjust_stated.push(rule.text.trim().to_owned()),
                "record" => match record_rule(rule.text.trim()) {
                    Some(stated) => self.record_rules.push(stated),
                    None => self.unfollowed.push("record".to_owned()),
                },
                "range" => match record_range(rule.text.trim()) {
                    Some(stated) => self.ranges.push(stated),
                    None => self.unfollowed.push("range".to_owned()),
                },
                // Page 903: `forwardOnly` loads a sliding window of records rather than the data
                // all at once, and page 247 has the window decide which global data value and
                // which adjacent record is loaded when a field is bound.
                "incrementalLoad" if rule.text.trim() == "forwardOnly" => {
                    self.unfollowed
                        .push("incrementalLoad's forwardOnly".to_owned());
                }
                // Page 545's XSLT pre- and postprocessing; page 898 makes an empty `uri` mean
                // the processing is not done.
                "xsl" | "outputXSL" => {
                    let stated = tree
                        .child(child, "uri")
                        .and_then(|uri| tree.get(uri))
                        .is_some_and(|uri| !uri.text.trim().is_empty());
                    if stated {
                        self.unfollowed.push(rule.local.to_string());
                    }
                }
                "transform" => {
                    for &part in &rule.children {
                        let Some(part) = tree.get(part) else {
                            continue;
                        };
                        if part.local == "picture" {
                            let picture = part.text.trim();
                            if let (Some(reference), false) =
                                (rule.attribute("ref"), picture.is_empty())
                            {
                                self.pictures
                                    .0
                                    .push((reference.to_owned(), picture.to_owned()));
                            }
                        } else {
                            // Sequences 4 and 6 to 11: presence, rename, nameAttr, whitespace,
                            // ifEmpty and groupParent.
                            self.unfollowed.push(format!("transform's {}", part.local));
                        }
                    }
                }
                // `incrementalLoad`'s default `none`, `window` (read only while loading
                // incrementally, page 903) and `uri` govern when and from where data is loaded,
                // not how an element of it maps, so none of them changes the node a field binds.
                _ => {}
            }
        }
    }

    /// Reduces the `record` and `range` elements every `common`'s `data` states to one rule
    /// each. Two that differ are named as a rule not followed, as two pictures for one element
    /// are ([`BindPictures::of`]): nothing in XFA 3.3 orders the `common` elements.
    fn settle_records(&mut self) {
        let mut rules = std::mem::take(&mut self.record_rules).into_iter();
        if let Some(first) = rules.next() {
            if rules.all(|other| other == first) {
                self.records.rule = first;
            } else {
                self.unfollowed
                    .push("record, stated differently twice".to_owned());
            }
        }
        let mut ranges = std::mem::take(&mut self.ranges).into_iter();
        if let Some(first) = ranges.next() {
            if ranges.all(|other| other == first) {
                self.records.range = Some(first);
            } else {
                self.unfollowed
                    .push("range, stated differently twice".to_owned());
            }
        }
    }

    /// Reduces the `adjustData` elements every `common`'s `data` states to one answer: page
    /// 891's `1` or `0`, the default where none states content, and the content as stated where it
    /// is neither or two disagree — nothing in XFA 3.3 orders the `common` elements.
    fn settle_adjust_data(&mut self) {
        let stated = std::mem::take(&mut self.adjust_stated);
        let Some(first) = stated.first() else {
            return;
        };
        self.adjust_data = if stated.iter().any(|other| other != first) {
            AdjustData::Unlisted(stated.join(" and "))
        } else {
            match first.as_str() {
                "1" => AdjustData::Renormalise,
                "0" => AdjustData::Leave,
                other => AdjustData::Unlisted(other.to_owned()),
            }
        };
    }

    /// Whether the merge re-normalises the Data DOM (page 891's `adjustData`).
    #[must_use]
    pub fn adjust_data(&self) -> &AdjustData {
        &self.adjust_data
    }

    /// Which data groups are records and which are processed (pages 530–531).
    #[must_use]
    pub fn records(&self) -> &Records {
        &self.records
    }

    /// The sentence naming the extended mapping rules this program does not carry out, where
    /// the packet states any.
    #[must_use]
    pub fn unfollowed(&self) -> Option<String> {
        (!self.unfollowed.is_empty()).then(|| {
            format!(
                "its XFA config packet states extended mapping rules (XFA 3.3 chapter 15, pages \
                 508–509) this program does not carry out — {} — so the data node it binds is \
                 not known here",
                self.unfollowed.join(", ")
            )
        })
    }

    /// The default bind pictures the packet gives data elements (page 527).
    #[must_use]
    pub fn bind_pictures(&self) -> &BindPictures {
        &self.pictures
    }

    /// Whether the form asks for its validations before a save (page 1340's `preSave`).
    #[must_use]
    pub fn validates_on_save(&self) -> bool {
        self.validates_on_save
    }

    /// Whether the form asks for its validations before a submit (page 1340's `preSubmit`, which
    /// is also the default where the `config` states no `validate` element).
    #[must_use]
    pub fn validates_on_submit(&self) -> bool {
        self.validates_on_submit
    }

    /// Whether the form asks for its validations before a print (page 1340's `prePrint`).
    #[must_use]
    pub fn validates_on_print(&self) -> bool {
        self.validates_on_print
    }

    /// Page 386's option.
    #[must_use]
    pub fn messaging(&self) -> Messaging {
        self.messaging
    }

    /// The viewnames page 919's `relevant` lists as active; none where it is absent or empty, which
    /// page 69 has include every container.
    #[must_use]
    pub fn views(&self) -> &[String] {
        &self.views
    }

    /// Whether the form is dynamic by the test ISO 14289-1 section 7.15 gives a reader: "locate
    /// the dynamicRender element and compare its value to “required”; if they are equal, then the
    /// form shall be considered dynamic", the element being, by that section's note, the child of
    /// `acrobat7` under `acrobat` under `config`.
    #[must_use]
    pub fn dynamic_render_required(&self) -> bool {
        self.dynamic_render.as_deref() == Some("required")
    }
}

/// A `record` element's content (page 531): a node level, an integer, or an element type, a
/// name. `None` for content that is neither, which is named as a rule not followed.
fn record_rule(text: &str) -> Option<RecordRule> {
    if let Ok(level) = text.parse::<u32>() {
        return Some(RecordRule::Level(level));
    }
    let name_like = text.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && !text.contains(|c: char| c.is_whitespace() || c == '<' || c == '>');
    name_like.then(|| RecordRule::Named(text.to_owned()))
}

/// A `range` element's non-empty content (pages 530–531): comma-separated record numbers and
/// ranges of them, a range two numbers joined by a hyphen in either order. `None` for content
/// that is not such a list.
fn record_range(text: &str) -> Option<Vec<(u64, u64)>> {
    let number = |part: &str| {
        let part = part.trim();
        // Page 530's numbers are base ten digits; `parse` would also take a sign.
        // not a repair: a number past `u64` is no record number this program holds, and the
        //   range it stands in is named as not followed.
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    let mut list = Vec::new();
    for item in text.split(',') {
        let (low, high) = if let Some((a, b)) = item.split_once('-') {
            (number(a)?, number(b)?)
        } else {
            let n = number(item)?;
            (n, n)
        };
        list.push((low.min(high), low.max(high)));
    }
    Some(list)
}

#[cfg(test)]
mod tests {
    use super::{AdjustData, Config, Messaging, RecordRule, Records};
    use crate::xml::parse;

    fn config(text: &str) -> Config {
        Config::read(&parse(text.as_bytes()).expect("well formed"))
    }

    #[test]
    fn the_four_hybrids_configuration_states_no_rule_this_does_not_follow() {
        // The `data` element all four of RFC 0011 section 4's hybrids carry, and their
        // `validate`: no transform, empty XSLT URIs, validation before submitting alone.
        let read = config(
            "<config><acrobat><common><data><adjustData/><xsl><uri/></xsl><outputXSL><uri/>\
             </outputXSL></data></common><validate>preSubmit</validate></acrobat></config>",
        );
        assert_eq!(read.unfollowed(), None);
        assert!(!read.validates_on_save());
        assert!(read.validates_on_submit());
        assert!(!read.validates_on_print());
        assert_eq!(read.bind_pictures().of("prix"), Ok(None));
        assert_eq!(read.messaging(), Messaging::Individually);
    }

    #[test]
    fn a_transform_gives_its_ref_a_default_bind_picture() {
        // XFA 3.3 EXAMPLE 15.24's transform.
        let read = config(
            "<config><present><common><data><transform ref=\"prix\"><picture>$999.99</picture>\
             </transform></data><validationMessaging>allMessagesTogether</validationMessaging>\
             </common><validate>preSubmit preSave</validate></present></config>",
        );
        assert_eq!(read.bind_pictures().of("prix"), Ok(Some("$999.99")));
        assert_eq!(read.bind_pictures().of("price"), Ok(None));
        assert!(read.validates_on_save());
        assert_eq!(read.messaging(), Messaging::Together);
    }

    #[test]
    fn a_form_is_dynamic_where_acrobat7_s_dynamic_render_is_required() {
        // ISO 14289-1 section 7.15's test and its note's path: config, acrobat, acrobat7,
        // dynamicRender.
        let dynamic = config(
            "<config><acrobat><acrobat7><dynamicRender>required</dynamicRender></acrobat7>\
             </acrobat></config>",
        );
        assert!(dynamic.dynamic_render_required());
        for other in [
            "<config><acrobat><acrobat7><dynamicRender>forbidden</dynamicRender></acrobat7>\
             </acrobat></config>",
            "<config><present><acrobat7><dynamicRender>required</dynamicRender></acrobat7>\
             </present></config>",
            "<config><acrobat/></config>",
        ] {
            assert!(!config(other).dynamic_render_required(), "{other}");
        }
        assert!(!Config::default().dynamic_render_required());
    }

    /// Page 1340 lists `prePrint`, validating before the form is printed, beside `preSave` and
    /// `preSubmit`; a form that does not list it, and one with no `validate`, does not validate
    /// before a print.
    #[test]
    fn a_config_that_lists_pre_print_validates_before_a_print() {
        let print = |text: &str| config(text).validates_on_print();
        assert!(print(
            "<config><acrobat><validate>prePrint</validate></acrobat></config>"
        ));
        assert!(print(
            "<config><present><validate>preSubmit prePrint</validate></present></config>"
        ));
        assert!(!print("<config/>"));
        assert!(!print(
            "<config><acrobat><validate>preSave preSubmit</validate></acrobat></config>"
        ));
        assert!(!Config::default().validates_on_print());
    }

    #[test]
    fn acrobat_s_validate_wins_over_present_s() {
        let read = config(
            "<config><present><validate>preSave</validate></present><acrobat><validate/>\
             </acrobat></config>",
        );
        assert!(!read.validates_on_save());
        assert!(!read.validates_on_submit());
    }

    #[test]
    fn a_config_that_states_no_validate_validates_before_a_submit_alone() {
        // Page 1340 makes `preSubmit` the default; an empty element, or one listing other
        // activities, is not.
        let submit = |text: &str| config(text).validates_on_submit();
        assert!(submit("<config/>"));
        assert!(submit("<config><acrobat><common/></acrobat></config>"));
        assert!(submit(
            "<config><acrobat><validate>preSave preSubmit</validate></acrobat></config>"
        ));
        assert!(!submit("<config><acrobat><validate/></acrobat></config>"));
        assert!(!submit(
            "<config><acrobat><validate>preSave</validate></acrobat></config>"
        ));
    }

    #[test]
    fn a_rule_this_does_not_follow_is_named() {
        let read = config(
            "<config><acrobat><common><data><startNode>x</startNode><xsl><uri>a.xsl</uri></xsl>\
             <transform ref=\"a\"><rename>b</rename><picture>9</picture></transform>\
             <transform ref=\"a\"><picture>99</picture></transform></data></common></acrobat>\
             </config>",
        );
        let said = read.unfollowed().expect("rules are stated");
        assert!(
            said.contains("startNode, xsl, transform's rename"),
            "{said}"
        );
        assert!(read.bind_pictures().of("a").is_err());
    }

    /// Pages 530–531: a `record` element is a node level or an element type, and a `range` a
    /// list of record numbers and ranges in either order; both are followed, not named.
    #[test]
    fn record_and_range_are_read() {
        let read = config(
            "<config><present><common><data><record>2</record><range>5, 3-1,9-9</range>\
             </data></common></present></config>",
        );
        assert_eq!(read.unfollowed(), None);
        assert_eq!(read.records().rule, RecordRule::Level(2));
        assert_eq!(read.records().range, Some(vec![(5, 5), (1, 3), (9, 9)]));
        assert!(read.records().processes(2) && !read.records().processes(4));
        let named = config(
            "<config><present><common><data><record>Member</record><range/>\
                            </data></common></present></config>",
        );
        assert_eq!(named.records().rule, RecordRule::Named("Member".to_owned()));
        assert!(
            named.records().processes(1_000_000),
            "an empty range is no list"
        );
    }

    /// Page 891: `adjustData` is `1` by default and where stated so, `0` forbids re-normalising,
    /// and content that is neither, or two `common`s that disagree, is kept as stated.
    #[test]
    fn page_891_adjust_data_is_read() {
        assert_eq!(config("<config/>").adjust_data(), &AdjustData::Renormalise);
        let off = config(
            "<config><present><common><data><adjustData> 0 </adjustData></data></common>\
             </present></config>",
        );
        assert_eq!(off.adjust_data(), &AdjustData::Leave);
        let on = config(
            "<config><present><common><data><adjustData>1</adjustData></data></common>\
             </present></config>",
        );
        assert_eq!(on.adjust_data(), &AdjustData::Renormalise);
        let other = config(
            "<config><present><common><data><adjustData>yes</adjustData></data></common>\
             </present></config>",
        );
        assert_eq!(other.adjust_data(), &AdjustData::Unlisted("yes".to_owned()));
        let two = config(
            "<config><present><common><data><adjustData>1</adjustData></data></common>\
             </present><acrobat><common><data><adjustData>0</adjustData></data></common>\
             </acrobat></config>",
        );
        assert_eq!(
            two.adjust_data(),
            &AdjustData::Unlisted("1 and 0".to_owned())
        );
        assert_eq!(two.unfollowed(), None, "adjustData maps no element");
    }

    /// Content that is neither page 531's level nor its element type, a range that is not page
    /// 530's list, two `common`s stating different records, and page 903's `forwardOnly` window
    /// are each named rather than guessed past.
    #[test]
    fn a_record_rule_not_followed_is_named() {
        let read = config(
            "<config><present><common><data><record>-1</record><range>1-x</range>\
             <incrementalLoad>forwardOnly</incrementalLoad></data></common></present>\
             <acrobat><common><data><record>a</record></data></common></acrobat>\
             <pdf><common><data><record>b</record></data></common></pdf></config>",
        );
        let said = read.unfollowed().expect("rules are stated");
        assert!(
            said.contains(
                "record, range, incrementalLoad's forwardOnly, record, stated differently twice"
            ),
            "{said}"
        );
        assert_eq!(read.records(), &Records::default());
    }
}
