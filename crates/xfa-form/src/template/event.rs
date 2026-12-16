//! An `event` that submits the form or calls a web service instead of running a script: two of
//! XFA 3.3 page 703's one-of properties, `submit` and `execute`, as the template states them.
//!
//! What a host does with them is the host's: this workspace's host states a `submit` as its own
//! format's submission in `pdf_model::xfa`, and calls no web service (ADR 2738). This module reads
//! them and decides nothing about either.

use crate::xml::{Element, Tree};

/// An `event`'s `submit` property (XFA 3.3 pages 858–861), as the template states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submit {
    /// Its `format`, trimmed; `xdp` where it states none, the value page 858 underlines, which
    /// page 597 says is the one an omitted attribute takes.
    pub format: String,
    /// Its `target`, trimmed, where it states a non-blank one.
    pub target: Option<String>,
    /// Its `textEncoding`, trimmed, where it states a non-blank one.
    pub text_encoding: Option<String>,
    /// Whether it holds a `signData` child (page 858), which page 453's step 3 performs.
    pub signs: bool,
    /// Whether it holds an `encrypt` or an `encryptData` child (page 858), which page 453's
    /// step 4 performs.
    pub encrypts: bool,
    /// Its `embedPDF` (page 858): `1` embeds the document in an `xdp` body's `pdf` packet; `0`,
    /// the underlined default, does not.
    pub embed_pdf: bool,
    /// Its `xdpContent` (page 861), read.
    pub xdp_content: Content,
}

impl Submit {
    /// Reads the `submit` element at `at`.
    #[must_use]
    pub fn read(tree: &Tree, at: usize, submit: &Element) -> Self {
        let stated = |name: &str| {
            submit
                .attribute(name)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Self {
            // not a repair: XFA 3.3 page 858 defaults an absent submit format to xdp.
            format: stated("format").unwrap_or_else(|| "xdp".to_owned()),
            target: stated("target"),
            text_encoding: stated("textEncoding"),
            signs: tree.child(at, "signData").is_some(),
            encrypts: tree.child(at, "encrypt").is_some()
                || tree.child(at, "encryptData").is_some(),
            embed_pdf: stated("embedPDF").as_deref() == Some("1"),
            xdp_content: Content::read(submit.attribute("xdpContent")),
        }
    }
}

/// Which packets an `xdp` body holds: page 861's `xdpContent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// `*`: every packet is submitted to the host.
    All,
    /// The elements whose tags match any of the listed ones are submitted to the host, by local
    /// name.
    Tags(Vec<String>),
}

impl Content {
    /// Reads `xdpContent`: its tags, separated by white space; `*` for every packet; and, where it
    /// is omitted or blank, `datasets pdf xfdf` (the module's choice).
    pub fn read(stated: Option<&str>) -> Self {
        // not a repair: an omitted property states nothing, and a blank one reads as the
        //   omitted one; both take the module's default below (this function's doc).
        let tags: Vec<String> = stated
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if tags.iter().any(|tag| tag == "*") {
            Self::All
        } else if tags.is_empty() {
            Self::Tags(["datasets", "pdf", "xfdf"].map(str::to_owned).to_vec())
        } else {
            Self::Tags(tags)
        }
    }

    /// Whether the packet of this local name is submitted.
    #[must_use]
    pub fn holds(&self, local: &str) -> bool {
        match self {
            Self::All => true,
            Self::Tags(tags) => tags.iter().any(|tag| tag == local),
        }
    }
}

/// An `event`'s `execute` property (XFA 3.3 pages 722–723), as far as a client reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Execute {
    /// Its `connection`, trimmed: the name of the connection in the `connectionSet` packet.
    pub connection: String,
    /// Whether its `runAt` is `server`, which page 722 tells a client to ignore. Page 722
    /// underlines `client` as the default.
    pub server_only: bool,
}

impl Execute {
    /// Reads the `execute` element `execute`.
    pub fn read(execute: &Element) -> Self {
        Self {
            connection: execute
                .attribute("connection")
                .map_or_default(str::trim)
                .to_owned(),
            server_only: execute
                .attribute("runAt")
                .is_some_and(|run_at| run_at.trim() == "server"),
        }
    }

    /// The sentence saying why the client does not invoke the service, or `None` where page 722
    /// tells it to ignore the `execute`, which does nothing and is not reported.
    #[must_use]
    pub fn unperformed(&self) -> Option<String> {
        if self.server_only {
            return None;
        }
        Some(if self.connection.is_empty() {
            "names no connection, which page 722 makes an error".to_owned()
        } else {
            format!(
                "calls the web service of the connection {} (page 722), which this reader does \
                 not call",
                self.connection
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Content;

    /// Page 861: tags separated by white space, `*` for all; an omitted value is the first one the
    /// page lists (the module's choice).
    #[test]
    fn xdp_content_is_read_as_page_861_lists_it() {
        assert_eq!(
            Content::read(None),
            Content::Tags(vec!["datasets".into(), "pdf".into(), "xfdf".into()])
        );
        assert_eq!(
            Content::read(Some(" pdf  datasets template ")),
            Content::Tags(vec!["pdf".into(), "datasets".into(), "template".into()])
        );
        assert_eq!(Content::read(Some("*")), Content::All);
    }
}
