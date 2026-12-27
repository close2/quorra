//! Whose address a question is about: the host, on a line of its own before anything else (ADR 10555).
//!
//! An address says where it goes in its middle, and says what it likes on both sides. ISO 32000-2
//! §12.6.4.8's URI may begin with user information (RFC 3986 section 3.2.1), so
//! `https://www.bank.example:443@evil.example/` begins with a bank's name and goes somewhere else; and one
//! of many lines has its host where a small window leaves lines out. So the host is taken out and said
//! first, in the words of the question, which every window and the C interface put as they are.
//!
//! **A host is named only where every reader of the address finds the same one.** What opens a link is
//! another program, and a browser reads what RFC 3986 does not allow in a way of its own: a backslash ends
//! the authority, a tab is dropped, a percent-escape in a host is undone. An address with any of these is
//! said to name no host that can be told, which is a reason to say no, and never a name that may be wrong.

use super::shown_in_a_question;

/// The most hosts one line names, of a question about several addresses.
const MOST_HOSTS: usize = 12;

/// Where an address goes.
#[derive(Debug, PartialEq, Eq)]
enum Goes {
    /// To this host, an IPv6 one in its brackets.
    To {
        /// The host as written.
        host: String,
        /// Whether user information stands before it.
        user: bool,
    },
    /// Nowhere by itself: a message is begun in this machine's mail program.
    Mail,
    /// It cannot be told.
    Unclear,
}

/// Where `address` goes, by RFC 3986 section 3.2:
///
/// ```text
/// authority   = [ userinfo "@" ] host [ ":" port ]
/// ```
fn goes(address: &str) -> Goes {
    let Some(scheme) = super::scheme_of(address) else {
        return Goes::Unclear;
    };
    if scheme == "mailto" {
        return Goes::Mail;
    }
    let authority = address
        .get(scheme.len()..)
        .and_then(|rest| rest.strip_prefix("://"))
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .unwrap_or_default();
    let (user, place) = match authority.split_once('@') {
        Some((_, place)) => (true, place),
        None => (false, authority),
    };
    // The user information is the one part `submit` does not check, because it takes none.
    let spoils = |character: char| character == '\\' || character.is_control();
    if authority.contains(spoils) {
        return Goes::Unclear;
    }
    match crate::submit::checked_authority(&format!("{scheme}://{place}")) {
        Ok((host, _)) => Goes::To {
            host: host.to_owned(),
            user,
        },
        Err(_) => Goes::Unclear,
    }
}

/// `reasons`, the part of a question that shows `address`, under the line that says where it goes.
pub(crate) fn under_its_host(address: &str, reasons: &str) -> String {
    let whose = match goes(address) {
        Goes::To { host, user } => format!(
            "The host this goes to: {}{}",
            shown_in_a_question(&host),
            if user {
                "\nWhat stands before the @ in the address is a user name, and not where it goes."
            } else {
                ""
            }
        ),
        Goes::Mail => {
            "This goes to no host: it begins a message in this machine's mail program, which \
                       shows whom it is to."
                .to_owned()
        }
        Goes::Unclear => {
            "Which host this goes to cannot be told, because the address is not written as \
                          one is (RFC 3986 section 3.2)."
                .to_owned()
        }
    };
    format!("{whose}\n{reasons}")
}

/// The same of several addresses: each host once, in the order they come.
pub(crate) fn under_their_hosts(addresses: &[String], reasons: &str) -> String {
    let mut hosts: Vec<String> = Vec::new();
    let mut known = std::collections::BTreeSet::new();
    let mut unclear: usize = 0;
    for address in addresses {
        match goes(address) {
            Goes::To { host, .. } => {
                let host = host.to_ascii_lowercase();
                if known.insert(host.clone()) {
                    hosts.push(host);
                }
            }
            Goes::Mail | Goes::Unclear => unclear = unclear.saturating_add(1),
        }
    }
    let mut said: Vec<String> = hosts
        .iter()
        .take(MOST_HOSTS)
        .map(|host| shown_in_a_question(host))
        .collect();
    let beyond = hosts.len().saturating_sub(MOST_HOSTS);
    if beyond > 0 {
        said.push(format!("{beyond} more"));
    }
    if unclear > 0 {
        said.push(format!("{unclear} that cannot be told"));
    }
    if said.is_empty() {
        return reasons.to_owned();
    }
    format!(
        "The hosts the document's addresses go to: {}\n{reasons}",
        said.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::{Goes, goes, under_its_host, under_their_hosts};

    /// The host of an address, or `None` where it cannot be told.
    fn host(address: &str) -> Option<(String, bool)> {
        match goes(address) {
            Goes::To { host, user } => Some((host, user)),
            Goes::Mail | Goes::Unclear => None,
        }
    }

    /// RFC 3986 section 3.2: the host stands between the user information and the port, and ends at the
    /// first slash, question mark or number sign.
    #[test]
    fn the_host_is_between_the_user_and_the_port() {
        let at = |host: &str, user: bool| Some((host.to_owned(), user));
        assert_eq!(host("https://example.org"), at("example.org", false));
        assert_eq!(host("HTTP://example.org:80/a@b"), at("example.org", false));
        assert_eq!(host("https://example.org?x@y"), at("example.org", false));
        assert_eq!(
            host("https://www.bank.example:443@evil.example/www.bank.example"),
            at("evil.example", true)
        );
        assert_eq!(host("https://[::1]:8080/"), at("[::1]", false));
        assert_eq!(goes("mailto:a@example.org"), Goes::Mail);
    }

    /// What a browser and RFC 3986 read differently names no host: a backslash, which a browser takes
    /// for a slash, so that the first of these goes to `evil.example`; a second at sign; a control
    /// character, which it drops; an escape, which it undoes; no two slashes, which it does not miss.
    #[test]
    fn an_address_read_in_two_ways_names_no_host() {
        for address in [
            "https://evil.example\\@www.bank.example/",
            "https://a@evil.example@www.bank.example/",
            "https://evil.exa\tmple/",
            "https://us\ner@evil.example/",
            "https://%65vil.example/",
            "https:evil.example",
            "https:/evil.example/",
            "https:///evil.example/",
            "https://b\u{430}nk.example/",
            "nothing",
        ] {
            assert_eq!(goes(address), Goes::Unclear, "{address}");
        }
        let long = format!(
            "https://www.bank.example.{}.evil.example/",
            "a.".repeat(200)
        );
        assert_eq!(goes(&long), Goes::Unclear, "no name is that long");
    }

    /// Finding 3404-C05: the host is the question's first line, and what hides it is said to.
    #[test]
    fn the_host_is_the_first_line() {
        let said = under_its_host("https://www.bank.example:1@evil.example/a", "Open it?");
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(
            lines[0],
            "The host this goes to: \u{2068}evil.example\u{2069}"
        );
        assert!(lines[1].contains("a user name"), "{said}");
        assert_eq!(lines[2], "Open it?");
    }

    /// Several addresses name each host once.
    #[test]
    fn several_addresses_name_each_host_once() {
        let addresses = ["http://A.example/1", "http://a.example/2", "http:b"].map(str::to_owned);
        assert_eq!(
            under_their_hosts(&addresses, "Fetch them?"),
            "The hosts the document's addresses go to: \u{2068}a.example\u{2069}, 1 that cannot be told\nFetch them?"
        );
        assert_eq!(under_their_hosts(&[], "Fetch them?"), "Fetch them?");
    }
}
