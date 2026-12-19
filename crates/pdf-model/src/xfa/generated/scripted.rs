//! The scripts that would change what a generated page shows had they run: each container in the
//! Form DOM whose `initialize` or `docReady` script sets a `presence` (A2569, ADR 8854).
//!
//! Page one is generated at the reader's level, and at the default, `off`, no script runs
//! (`doc/todo/78` section 5), so every `presence` stays the template's. XFA 3.3 page 408 says the
//! property "may be altered on-the-fly by scripting", and the two events this module reads fire
//! before the page is first shown: page 390's `initialize` "fires after data binding is complete",
//! and page 388's `docReady` "fires before the document is rendered but after data binding". A form
//! that hides or shows its parts from either draws, without scripts, a page its producer did not
//! mean anyone to read; the window then shows the producer's page and says which script held the
//! generated one back ([`super::switch::shown`]).
//!
//! **What "sets a presence" is here is a reading of the script's text, not a run of it.** Running
//! a script the reader's level withholds, to see what it would do, is the thing the level forbids.
//! A script sets a presence where its text, comments aside, assigns to a property named `presence`:
//! the word, not part of a longer name, then `=` that is not `==` (JavaScript's and `FormCalc`'s
//! assignment, the `FormCalc` grammar on page 1060 and ECMA-262's). That reading errs toward the
//! producer's page: an assignment in a branch that would not run still holds the page back. A
//! script that reaches a presence only through a function of a `variables` script object is not
//! seen, because this reader's template does not read script objects (ADR 8854 says so as what is
//! left).

use xfa_form::merge::FormDom;
use xfa_form::template::{Language, Performs, Script, Template};

/// A container whose `initialize` or `docReady` script sets a presence, which the reader's level
/// did not let run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scripted {
    /// The container, by its template name, or by its class where it has none.
    pub container: String,
    /// The event the script belongs to: `initialize` or `docReady`.
    pub activity: &'static str,
}

impl Scripted {
    /// The sentence the window says of it.
    #[must_use]
    pub fn reason(&self) -> String {
        format!(
            "{}'s {} script sets a presence (XFA 3.3 page 408), and the reader's level does not \
             run the form's scripts, so the page the form generates without them is not the page \
             its producer meant to be read; the page its producer wrote is shown",
            self.container, self.activity
        )
    }
}

/// The two events that fire before page one is shown, pages 390 and 388.
const BEFORE_SHOWN: [&str; 2] = ["initialize", "docReady"];

/// Every container in `form` whose `initialize` or `docReady` script sets a presence, each
/// container and event once, in the Form DOM's order.
#[must_use]
pub fn presence_scripts(template: &Template, form: &FormDom) -> Vec<Scripted> {
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for at in 0..form.len() {
        let Some(node) = form.node(at) else {
            continue;
        };
        let Some(container) = template.get(node.template) else {
            continue;
        };
        for event in &container.events {
            let Some(&activity) = BEFORE_SHOWN
                .iter()
                .find(|&&activity| activity == event.activity)
            else {
                continue;
            };
            let Performs::Script(script) = &event.performs else {
                continue;
            };
            if sets_presence(script) && !found.contains(&(node.template, activity)) {
                found.push((node.template, activity));
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(at, activity)| {
            let container = template.get(at)?;
            Some(Scripted {
                // not a repair: a container the template names nothing is said by its class.
                container: container
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("unnamed {}", container.class.name())),
                activity,
            })
        })
        .collect()
}

/// Whether `script`'s text, its comments removed, assigns to a property named `presence`.
fn sets_presence(script: &Script) -> bool {
    let code = uncommented(&script.text, &script.language);
    let bytes = code.as_bytes();
    let word = b"presence";
    let mut from = 0;
    while let Some(found) = code.get(from..).and_then(|rest| rest.find("presence")) {
        let start = from.saturating_add(found);
        let end = start.saturating_add(word.len());
        from = end;
        let before = start.checked_sub(1).and_then(|at| bytes.get(at)).copied();
        if before.is_some_and(identifier) || bytes.get(end).copied().is_some_and(identifier) {
            continue;
        }
        // not a repair: `end` is where a word found in the text ends, so the slice is never empty
        //   for want of bytes; at the text's end it is empty, and no `=` follows.
        let mut rest = bytes.get(end..).unwrap_or_default().iter().copied();
        let next = rest.find(|byte| !byte.is_ascii_whitespace());
        if next == Some(b'=') && rest.next() != Some(b'=') {
            return true;
        }
    }
    false
}

/// Whether `byte` may continue a name in either language: a letter, a digit, `_` or `$`.
fn identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// `text` without its comments: `//` to the line's end in both languages, `FormCalc`'s `;` to the
/// line's end (page 1055) and JavaScript's `/* … */`. A language this reader does not name is read
/// as written.
fn uncommented(text: &str, language: &Language) -> String {
    match language {
        Language::Other(_) => text.to_owned(),
        Language::FormCalc => text.lines().map(cut).collect::<Vec<_>>().join("\n"),
        Language::JavaScript => {
            let mut kept = String::with_capacity(text.len());
            let mut rest = text;
            loop {
                let line = rest.find("//");
                let block = rest.find("/*");
                match (line, block) {
                    (Some(at), block) if block.is_none_or(|block| at < block) => {
                        // not a repair: `at` is where `find` found the comment, inside `rest`; a
                        //   line comment with no line terminator after it runs to the text's end.
                        kept.push_str(rest.get(..at).unwrap_or_default());
                        rest = rest
                            .get(at..)
                            .and_then(|tail| tail.find('\n').and_then(|end| tail.get(end..)))
                            .unwrap_or_default();
                    }
                    (_, Some(at)) => {
                        // not a repair: `at` is inside `rest` as above; a block comment never
                        //   closed holds the rest of the text, so nothing after it is read as code.
                        kept.push_str(rest.get(..at).unwrap_or_default());
                        kept.push(' ');
                        rest = rest
                            .get(at.saturating_add(2)..)
                            .and_then(|tail| {
                                tail.find("*/")
                                    .and_then(|end| tail.get(end.saturating_add(2)..))
                            })
                            // not a repair: an unclosed block comment holds the rest.
                            .unwrap_or_default();
                    }
                    (_, None) => {
                        kept.push_str(rest);
                        break;
                    }
                }
            }
            kept
        }
    }
}

/// A `FormCalc` line up to its comment: the first `;`, or the first `//`.
fn cut(line: &str) -> &str {
    let semicolon = line.find(';');
    let slashes = line.find("//");
    let end = match (semicolon, slashes) {
        (Some(a), Some(b)) => a.min(b),
        (Some(at), None) | (None, Some(at)) => at,
        (None, None) => line.len(),
    };
    // not a repair: `end` is a position `find` gave in `line`, or its length.
    line.get(..end).unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::{Language, Script, sets_presence};

    fn javascript(text: &str) -> Script {
        Script {
            language: Language::JavaScript,
            text: text.to_owned(),
        }
    }

    fn formcalc(text: &str) -> Script {
        Script {
            language: Language::FormCalc,
            text: text.to_owned(),
        }
    }

    /// Page 408's property set by assignment, in each language, and what is not an assignment.
    #[test]
    fn an_assignment_to_presence_is_read_and_a_comparison_is_not() {
        assert!(sets_presence(&javascript("this.presence = \"hidden\";")));
        assert!(sets_presence(&javascript("Part2.presence=\"visible\"")));
        assert!(sets_presence(&formcalc("$.presence = \"invisible\"")));
        assert!(!sets_presence(&javascript(
            "if (this.presence == \"hidden\") {}"
        )));
        assert!(!sets_presence(&javascript("var presenceOld = 1;")));
        assert!(!sets_presence(&javascript("util.setProvince(this);")));
    }

    /// A commented-out assignment runs nowhere, in either language's comments.
    #[test]
    fn a_commented_assignment_is_not_read() {
        assert!(!sets_presence(&javascript(
            "// this.presence = \"hidden\";"
        )));
        assert!(!sets_presence(&javascript(
            "/* this.presence =\n\"hidden\" */ x = 1;"
        )));
        assert!(sets_presence(&javascript(
            "/* note */ this.presence = \"hidden\";"
        )));
        assert!(!sets_presence(&formcalc("; $.presence = \"hidden\"")));
        assert!(!sets_presence(&formcalc(
            "x = 1 // $.presence = \"hidden\""
        )));
    }
}
