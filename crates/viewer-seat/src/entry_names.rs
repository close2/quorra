//! What the entries of a document's information are called in words, wherever a person reads of one.

use pdf_sandbox::untrusted;

/// What an entry or a property is called, in words: the ones people know by theirs, and any other by the
/// name its maker gave it with a space at every new word.
#[must_use]
pub fn spoken(name: &str) -> String {
    match name {
        "Title" | "title" => "Title",
        "Author" | "creator" => "Author",
        "Subject" | "description" => "Subject",
        "Keywords" => "Keywords",
        "Creator" | "CreatorTool" => "Written with",
        "Producer" => "Made into a PDF by",
        "CreationDate" | "CreateDate" => "Made on",
        "ModDate" | "ModifyDate" => "Last changed on",
        "MetadataDate" => "These notes last changed on",
        "Trapped" => "Prepared for overlapping inks",
        "DocumentID" => "The document\u{2019}s number",
        "InstanceID" => "This copy\u{2019}s number",
        "format" => "Kind of file",
        "language" => "Language",
        "rights" => "Rights",
        "subject" => "Subjects",
        "part" => "Archive standard, part",
        "conformance" => "Archive standard, level",
        other => return words_of(other),
    }
    .to_owned()
}

/// `name` with a space before each word its capitals begin, and a capital first.
fn words_of(name: &str) -> String {
    let mut words = String::new();
    let mut before: Option<char> = None;
    for letter in name.chars() {
        match before {
            None => words.extend(letter.to_uppercase()),
            Some(before) => {
                if letter.is_uppercase() && before.is_lowercase() {
                    words.push(' ');
                }
                words.push(if letter == '_' { ' ' } else { letter });
            }
        }
        before = Some(letter);
    }
    untrusted::said(&words, untrusted::SENTENCE_BYTES)
}
