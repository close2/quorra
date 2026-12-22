//! The terms of a SOM expression: its text between the periods that separate objects.
//!
//! A name may itself hold a period or a dash, and page 105 writes `My\.childs-toy` for such a
//! one: "One or more escape characters must be used to distinguish a period used in a name from a
//! period used as an object separator". Every reader of an expression splits it here, so that no
//! two of them read one name as different steps.

use std::borrow::Cow;

/// A backslash that escapes neither a period nor a dash, the two characters page 105 gives a
/// meaning of their own in an expression and in a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrayEscape;

/// The terms of `expression`, each with its escapes taken out: `My\.childs-toy` is one term, the
/// name `My.childs-toy` (page 105). An index stays on its term, and an empty term is given as one,
/// for the caller to name.
///
/// # Errors
///
/// [`StrayEscape`] for a backslash that escapes no period and no dash.
pub fn terms(expression: &str) -> Result<Vec<Cow<'_, str>>, StrayEscape> {
    if !expression.contains('\\') {
        return Ok(expression.split('.').map(Cow::Borrowed).collect());
    }
    let mut terms = Vec::new();
    let mut term = String::new();
    let mut escaping = false;
    for character in expression.chars() {
        match character {
            '\\' => escaping = true,
            '.' | '-' if escaping => {
                term.push(character);
                escaping = false;
            }
            _ if escaping => return Err(StrayEscape),
            '.' => terms.push(Cow::Owned(std::mem::take(&mut term))),
            _ => term.push(character),
        }
    }
    if escaping {
        return Err(StrayEscape);
    }
    terms.push(Cow::Owned(term));
    Ok(terms)
}

#[cfg(test)]
mod tests {
    use super::{StrayEscape, terms};

    /// Page 105, Example 3.27, with one escape character and with two.
    #[test]
    fn an_escaped_period_is_of_its_name() {
        assert_eq!(
            terms(r"form.My\.childs-toy[1]").expect("read"),
            ["form", "My.childs-toy[1]"]
        );
        assert_eq!(
            terms(r"form.My\\.childs\-toy").expect("read"),
            ["form", "My.childs-toy"]
        );
        assert_eq!(terms("a.b").expect("read"), ["a", "b"]);
        assert_eq!(terms(r"a\b"), Err(StrayEscape));
        assert_eq!(terms("a\\"), Err(StrayEscape));
    }
}
