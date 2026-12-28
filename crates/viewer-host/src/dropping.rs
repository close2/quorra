//! A file dropped on a window, turned into the path [`crate::open_chosen`] opens.
//!
//! A drop is a third way a person names a document, beside the chooser and the command line, and
//! it ends where those end: in [`crate::Arrivals`] and then [`crate::open_chosen`], the one place a
//! path a person named becomes bytes (ADR 1275). What this adds is the one question a drop asks
//! that a chooser does not: **is what was dropped a file on this machine at all?** A toolkit hands
//! a drop over as a URI list, and a link dragged out of a browser is as much a drop as a file
//! dragged out of a file manager. This reader opens the first and refuses the second by name,
//! because fetching a URL it was handed is a transmission nobody allowed — `CLAUDE.md` principle 3
//! names TLS only "for a transmission a person allowed" — and the person who wants the file can
//! fetch it and drop that (review 2392-Q12, ADR 4149).
//!
//! RFC 8089 is what a `file` URI is: an authority that is empty or `localhost` names this machine,
//! and any other names another one, which is refused for the same reason a URL is. The same file
//! spelled another way is refused by the same sentence (review 2501-I06, ADR 9051): a Windows UNC
//! path (`\\server\share\x.pdf`, or `\\?\UNC\server\share\x.pdf`), and RFC 8089 appendix E.3.2's
//! `file:////server/share/x.pdf`, an empty authority followed by the UNC string — each makes this
//! machine connect to the named host to read it.

use std::path::{Path, PathBuf};

/// The path a drop of `uri` names, or the sentence that refuses it.
///
/// Takes either a URI, as `text/uri-list` carries one, or an absolute path, as a toolkit that has
/// already resolved the drop gives one.
///
/// # Errors
///
/// The sentence to say to the person: the drop is an address this reader would have to fetch, a
/// file on another machine, or no absolute path.
pub fn dropped(uri: &str) -> Result<PathBuf, String> {
    let uri = uri.trim();
    if let Some(rest) = strip_scheme(uri, "file") {
        return local_file(&said(uri), rest);
    }
    if Path::new(uri).is_absolute() {
        return dropped_path(Path::new(uri));
    }
    let shown = said(uri);
    match scheme_of(uri) {
        Some(scheme) => Err(format!(
            "{shown} was dropped, and it is a {scheme} address rather than a file on this machine: \
             this reader opens what is dropped and fetches nothing it is handed, so save the \
             document and drop the file"
        )),
        None => Err(format!(
            "{shown} was dropped, and it names no file by an absolute path, so there is nothing to \
             open"
        )),
    }
}

/// What was dropped as a sentence may say it: a name another program handed over, escaped and
/// bounded (ADR 10413).
fn said(dropped: &str) -> String {
    crate::untrusted::said(dropped, crate::untrusted::SENTENCE_BYTES)
}

/// The path a toolkit that resolves a drop itself handed over — `winit`'s `DroppedFile` is one —
/// held to the same rule: an absolute path on this machine.
///
/// # Errors
///
/// The sentence to say to the person, for a path that is not absolute or that names a file on
/// another machine.
pub fn dropped_path(path: &Path) -> Result<PathBuf, String> {
    if let Some(server) = unc_server(path) {
        Err(on_another_machine(
            &said(&path.display().to_string()),
            &server,
        ))
    } else if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Err(format!(
            "{} was dropped, and it names no file by an absolute path, so there is nothing to open",
            said(&path.display().to_string())
        ))
    }
}

/// The path of a `file:` URI whose part after the scheme is `rest`.
fn local_file(uri: &str, rest: &str) -> Result<PathBuf, String> {
    // `file:///path` and `file://localhost/path` are this machine; `file:/path` has no authority
    // at all, which RFC 8089 section 2 allows and also means this machine.
    let path = match rest.strip_prefix("//") {
        Some(authority_and_path) => {
            let slash = authority_and_path
                .find('/')
                .unwrap_or(authority_and_path.len());
            let (authority, path) = authority_and_path.split_at(slash);
            if !(authority.is_empty() || authority.eq_ignore_ascii_case("localhost")) {
                return Err(on_another_machine(uri, authority));
            }
            // RFC 8089 appendix E.3.2: an empty authority followed by `//server/share/…` is the
            // UNC string written into the path, a file on `server` whatever the platform.
            if let Some(unc) = path.strip_prefix("//") {
                let server = unc.split('/').next().unwrap_or_default();
                return Err(on_another_machine(uri, server));
            }
            path
        }
        None => rest,
    };
    // A query or a fragment is no part of a file's name.
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let octets = percent_decoded(path)
        .ok_or_else(|| format!("{uri} was dropped, and its path holds a malformed % escape"))?;
    if octets.contains(&0) {
        return Err(format!(
            "{uri} was dropped, and its path holds a NUL octet, which no file name holds"
        ));
    }
    let decoded = path_of(uri, octets)?;
    if let Some(server) = unc_server(&decoded) {
        return Err(on_another_machine(uri, &server));
    }
    if !decoded.is_absolute() {
        return Err(format!(
            "{uri} was dropped, and it names no file by an absolute path, so there is nothing to \
             open"
        ));
    }
    Ok(decoded)
}

/// The path a `file:` URI's decoded octets name on Unix, where a file name is any octets but NUL
/// and the solidus: a name a file manager wrote as Latin-1 or Shift-JIS escapes is the name the
/// chooser and the command line open, so it is taken as it stands rather than held to UTF-8
/// (review 2470's V15, ADR 9200).
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "one signature for both platforms: the twin below refuses a name that is not UTF-8"
)]
fn path_of(_uri: &str, octets: Vec<u8>) -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStringExt;
    Ok(PathBuf::from(std::ffi::OsString::from_vec(octets)))
}

/// Elsewhere a name is Unicode — on Windows, UTF-16 — and a `file:` URI carries it as UTF-8
/// escapes, so octets that are not UTF-8 name no file this system can hold.
#[cfg(not(unix))]
fn path_of(uri: &str, octets: Vec<u8>) -> Result<PathBuf, String> {
    let text = String::from_utf8(octets).map_err(|_| {
        format!(
            "{uri} was dropped, and its name's octets are not UTF-8, so it names no file on this \
             system"
        )
    })?;
    Ok(PathBuf::from(on_this_platform(text)))
}

/// The sentence that refuses `dropped`, a file on the machine `server`.
fn on_another_machine(dropped: &str, server: &str) -> String {
    format!(
        "{dropped} was dropped, and it is a file on the machine {server} rather than on this one: \
         this reader opens only a file on this machine"
    )
}

/// The server a Windows UNC path names (`\\server\share\…`, or its verbatim spelling
/// `\\?\UNC\server\share\…`), or `None` for any other path. Only Windows reads a path so, and
/// [`Path::components`] answers a UNC prefix only there.
fn unc_server(path: &Path) -> Option<String> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => {
                Some(server.to_string_lossy().into_owned())
            }
            _ => None,
        },
        _ => None,
    }
}

/// `file:///C:/x` is `C:\x` on Windows, where the leading solidus is the URI's and not the path's.
#[cfg(windows)]
fn on_this_platform(path: String) -> String {
    let drive = |rest: &str| {
        let mut characters = rest.chars();
        characters.next().is_some_and(|c| c.is_ascii_alphabetic()) && characters.next() == Some(':')
    };
    match path.strip_prefix('/') {
        Some(rest) if drive(rest) => rest.to_owned(),
        _ => path,
    }
}

/// Elsewhere the path is the URI's path as it stands.
#[cfg(not(any(windows, unix)))]
const fn on_this_platform(path: String) -> String {
    path
}

/// The rest of `uri` after `scheme:`, compared as RFC 3986 section 3.1 compares a scheme:
/// without case.
fn strip_scheme<'a>(uri: &'a str, scheme: &str) -> Option<&'a str> {
    let (head, rest) = uri.split_once(':')?;
    head.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// RFC 3986 section 3.1's scheme of `uri`, where it has one: a letter, then letters, digits, `+`,
/// `-` or `.`, then a colon. A single letter is a Windows drive rather than a scheme.
fn scheme_of(uri: &str) -> Option<&str> {
    let (scheme, _) = uri.split_once(':')?;
    let mut characters = scheme.chars();
    let first = characters.next()?;
    let well_formed = first.is_ascii_alphabetic()
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    (well_formed && scheme.len() > 1).then_some(scheme)
}

/// RFC 3986 section 2.1's percent-encoding undone, as the octets it names, or `None` for a
/// malformed escape.
fn percent_decoded(text: &str) -> Option<Vec<u8>> {
    let mut decoded = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            // Two hexadecimal digits are at most 255, which a byte holds.
            decoded.push(u8::try_from(high.checked_mul(16)?.checked_add(low)?).ok()?);
        } else {
            decoded.push(byte);
        }
    }
    Some(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn a_local_file_uri_is_its_path() {
        assert_eq!(
            dropped("file:///home/a%20b/x.pdf"),
            Ok(PathBuf::from("/home/a b/x.pdf"))
        );
        assert_eq!(
            dropped("FILE://localhost/tmp/y.pdf\r"),
            Ok(PathBuf::from("/tmp/y.pdf"))
        );
        assert_eq!(dropped("file:/tmp/z.pdf"), Ok(PathBuf::from("/tmp/z.pdf")));
        assert_eq!(dropped("/tmp/w.pdf"), Ok(PathBuf::from("/tmp/w.pdf")));
    }

    /// Review 2470's V15, ADR 9200: on Unix a name is octets, so a Latin-1 name a file manager
    /// sent as `%E9` is the file it names, not a refusal; a NUL octet is no name at all.
    #[cfg(unix)]
    #[test]
    fn a_file_uri_whose_name_is_not_utf_8_is_its_path_on_unix() {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(
            dropped("file:///tmp/caf%E9.pdf"),
            Ok(PathBuf::from(std::ffi::OsStr::from_bytes(
                b"/tmp/caf\xe9.pdf"
            )))
        );
        assert!(dropped("file:///tmp/a%00b.pdf").is_err());
    }

    #[test]
    fn an_address_this_reader_would_fetch_is_refused_by_name() {
        for uri in [
            "https://example.com/x.pdf",
            "http://example.com/x.pdf",
            "ftp://example.com/x.pdf",
            "smb://server/share/x.pdf",
        ] {
            let refused = dropped(uri).expect_err(uri);
            assert!(refused.contains("fetches nothing"), "{refused}");
        }
        let remote = dropped("file://server/share/x.pdf").expect_err("another machine");
        assert!(remote.contains("the machine server"), "{remote}");
        // RFC 8089 appendix E.3.2's spelling of the same file (review 2501-I06).
        let unc = dropped("file:////server/share/x.pdf").expect_err("another machine");
        assert!(unc.contains("the machine server"), "{unc}");
        assert!(dropped("x.pdf").is_err());
        assert!(dropped("file:///bad%zzname").is_err());
    }

    /// A UNC path is a file on another machine on Windows, refused as `file://server/` is,
    /// whether it arrives as text or as a toolkit's path; a verbatim local path is not one
    /// (review 2501-I06).
    #[cfg(windows)]
    #[test]
    fn a_unc_path_is_refused_as_a_file_on_another_machine() {
        for refused in [
            dropped(r"\\server\share\x.pdf"),
            dropped_path(Path::new(r"\\server\share\x.pdf")),
            dropped_path(Path::new(r"\\?\UNC\server\share\x.pdf")),
        ] {
            let refused = refused.expect_err("another machine");
            assert!(refused.contains("the machine server"), "{refused}");
        }
        assert_eq!(
            dropped_path(Path::new(r"\\?\C:\x.pdf")),
            Ok(PathBuf::from(r"\\?\C:\x.pdf"))
        );
    }
}
