//! Events, viewer to host: their discriminants, encode and decode, and Table 164's transition.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use pdf_model::navigation::{Dimension, Direction, Motion, Style, Transition};
use pdf_model::submission::{Format, Method, Submission};
use pdf_render::{Point, Rect};
use pdf_syntax::Name;
use viewer_core::{Event, Extraction, Found, Purpose};

use super::edit::{operation_code, operation_of};
use super::error::{ProtocolError, Uncarried};
use super::links::{read_link, write_link};
use super::published_policy::{read_published, write_published};
use super::script_dialogues::{read_script_question, write_script_question};
use super::wire::{Reader, Writer};

/// Event discriminants. One per variant of [`viewer_core::Event`] that crosses.
mod event_kind {
    pub(in crate::protocol) const OPENED: u8 = 1;
    pub(in crate::protocol) const OPEN_FAILED: u8 = 2;
    pub(in crate::protocol) const PASSWORD_REQUIRED: u8 = 3;
    pub(in crate::protocol) const CLOSED: u8 = 4;
    pub(in crate::protocol) const PAGE_CHANGED: u8 = 5;
    pub(in crate::protocol) const DAMAGE: u8 = 6;
    pub(in crate::protocol) const OPEN_URI: u8 = 7;
    pub(in crate::protocol) const NEEDS_FILE: u8 = 8;
    pub(in crate::protocol) const TRANSITION: u8 = 9;
    pub(in crate::protocol) const DIRTY: u8 = 10;
    pub(in crate::protocol) const SAVED: u8 = 11;
    pub(in crate::protocol) const EXTRACTED: u8 = 12;
    pub(in crate::protocol) const REFUSED: u8 = 13;
    pub(in crate::protocol) const REPORTED: u8 = 14;
    pub(in crate::protocol) const SEARCHED: u8 = 15;
    // The *ask* and *warn* levels' events, and the attachment list moving. ADR 0814.
    pub(in crate::protocol) const ASKING: u8 = 16;
    pub(in crate::protocol) const WARNED: u8 = 17;
    pub(in crate::protocol) const ATTACHMENTS_CHANGED: u8 = 18;
    /// §12.7.6.2's composed submission, for a host with a network. ADR 1062.
    pub(in crate::protocol) const SUBMIT: u8 = 19;
    /// `Command::Copy` granted, with §14.8.2.5's two orders of the text. ADR 1144.
    pub(in crate::protocol) const COPIED: u8 = 20;
    // The grant `PRINT` asked for: this document is interpreted for paper until the operation
    // ends. It crosses because the window process is the one with a printer and the worker is
    // the one with the document (ADR 1180).
    pub(in crate::protocol) const PRINTING: u8 = 21;
    // RFC 0008 section 6.3's one question per document, which crosses for `ASKING`'s reason: the
    // worker holds the view and the window holds the person (ADR 1616).
    pub(in crate::protocol) const ASKING_TO_RUN_SCRIPTS: u8 = 22;
    // RFC 0008 section 4.2's `app.alert` and `app.response`, which cross for `ASKING`'s reason: a
    // script that asks runs beside the view, and the window holds the person (ADR 1628).
    pub(in crate::protocol) const SCRIPT_ASKING: u8 = 23;
    // The question `SCRIPT_ASKING` put, withdrawn when its wait ran out (ADR 1643). This window
    // answers every question at once, so it is the arm a newer worker's event lands in.
    pub(in crate::protocol) const SCRIPT_QUESTION_WITHDRAWN: u8 = 24;
    // `app.beep`'s sound, which crosses for `SCRIPT_ASKING`'s reason: the script runs beside the
    // view, and the window holds the speaker (ADR 1702).
    pub(in crate::protocol) const BEEP: u8 = 25;
    // §12.8.3.4.4's published policy copies, which cross because the worker reads the signature
    // and the window holds the network level and the person (ADR 1738).
    pub(in crate::protocol) const SIGNATURE_POLICIES_PUBLISHED: u8 = 26;
    // A script's console request, which crosses for `BEEP`'s reason: the window holds the console
    // (ADR 1771).
    pub(in crate::protocol) const CONSOLE: u8 = 27;
    // §13.2.4.2's clip handed over, which crosses for `EXTRACTED`'s reason: the window is the host
    // that would start a player (ADR 1961).
    pub(in crate::protocol) const MEDIA: u8 = 28;
    // The grant of a drop-down list's opening, which the worker gives once the list's `preOpen`
    // has run there (XFA 3.3 page 392; ADR 2791).
    pub(in crate::protocol) const LIST_OPENS: u8 = 29;
    // §7.6.5.1's prompt, for `PASSWORD_REQUIRED`'s reason (ADR 2822).
    pub(in crate::protocol) const RECIPIENT_REQUIRED: u8 = 30;
    // §12.6.4.14's stop, pause or resume, which crosses for `MEDIA`'s reason: the window holds the
    // player the rendition is associated in (ADR 3433).
    pub(in crate::protocol) const OPERATE_MEDIA: u8 = 31;
    // §13.4's poster retrieved from the movie file, which crosses for `MEDIA`'s reason: the window
    // holds the media worker that decodes its picture (ADR 3609).
    pub(in crate::protocol) const POSTER: u8 = 32;
    // ADR 4172's refusal with the copy it offers, and the copy, which cross for `SAVED`'s reason:
    // the window holds the file system (ADR 4219).
    pub(in crate::protocol) const FRESH_COPY_OFFERED: u8 = 33;
    pub(in crate::protocol) const FRESH_COPY: u8 = 34;
    // The grant of ISO 19005's conversion. Its bytes do not cross: the window holds the file the
    // worker was given, and the conversion reads it there in `quorra-transform-worker` (ADR 4444).
    pub(in crate::protocol) const ARCHIVING: u8 = 35;
    /// The list of layers or a state in it moved. ADR 9769.
    pub(in crate::protocol) const LAYERS_CHANGED: u8 = 36;
    // A save of a document on disk, which crosses as what the update appends: the window opened
    // the file, so none of it crosses back (ADR 10158).
    pub(in crate::protocol) const APPENDED: u8 = 37;
    /// An undo or a redo that crossed no edit of a person's (ADR 10167).
    pub(in crate::protocol) const PASSED_NO_EDIT: u8 = 38;
    /// `Event::HeldInPlace`.
    pub(in crate::protocol) const HELD_IN_PLACE: u8 = 39;
    /// The pages are in another order, or are others. ADR 11675.
    pub(in crate::protocol) const PAGES_REARRANGED: u8 = 40;
    /// A file a link names opens in another worker. ADR 11718.
    pub(in crate::protocol) const REACHED_ELSEWHERE: u8 = 41;
}

/// Encodes one event.
///
/// # Errors
///
/// [`Uncarried`] for [`Event::NeedsRender`], which the confined process answers itself.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
pub(super) fn encode_event(event: &Event) -> Result<Vec<u8>, Uncarried> {
    use event_kind as k;

    let mut writer = Writer::new();
    match event {
        Event::Opened { document, pages } => {
            writer.u8(k::OPENED).document(*document).usize(*pages);
        }
        Event::OpenFailed { document, reason } => {
            writer.u8(k::OPEN_FAILED).document(*document).str(reason);
        }
        Event::PasswordRequired { document } => {
            writer.u8(k::PASSWORD_REQUIRED).document(*document);
        }
        Event::RecipientRequired { document } => {
            writer.u8(k::RECIPIENT_REQUIRED).document(*document);
        }
        Event::Closed(document) => {
            writer.u8(k::CLOSED).document(*document);
        }
        Event::PageChanged {
            document,
            index,
            label,
            of,
            section,
        } => {
            writer
                .u8(k::PAGE_CHANGED)
                .document(*document)
                .usize(*index)
                .option_str(label.as_deref())
                .usize(*of)
                .option_str(section.as_deref());
        }
        Event::Damage(rect) => {
            writer
                .u8(k::DAMAGE)
                .f32(rect.min.x)
                .f32(rect.min.y)
                .f32(rect.max.x)
                .f32(rect.max.y);
        }
        Event::OpenUri { document, uri } => {
            writer.u8(k::OPEN_URI).document(*document).str(uri);
        }
        // §12.7.6.2. `owed` does not cross: `interact::perform` has already put every sentence
        // of it into an `Event::Reported`, and carrying the same words twice would have a host
        // print them twice.
        Event::Submit {
            document,
            submission,
        } => {
            writer
                .u8(k::SUBMIT)
                .document(*document)
                .str(&submission.url)
                .u8(match submission.method {
                    Method::Get => 0,
                    Method::Post => 1,
                })
                .u8(match submission.format {
                    Format::Fdf => 0,
                    Format::HtmlForm => 1,
                    Format::Pdf => 2,
                    Format::Xfdf => 3,
                    Format::Xdp => 4,
                    Format::Xml => 5,
                })
                // §12.7.5.3 makes the media type a function of the submission rather than of the
                // format, so it crosses as itself: a `multipart/form-data` carries RFC 2046
                // section 5.1.1's boundary parameter, which no enumerator can stand for.
                .str(&submission.media_type)
                .usize(submission.fields)
                .bytes(&submission.body);
        }
        Event::NeedsFile {
            document,
            purpose,
            name,
            beside,
            number,
        } => {
            writer
                .u8(k::NEEDS_FILE)
                .document(*document)
                .u8(match purpose {
                    Purpose::ImportData => 0,
                    Purpose::TargetRoot => 1,
                    Purpose::RemoteDocument => 2,
                    Purpose::NamedPage => 3,
                    Purpose::ThreadDocument => 4,
                    Purpose::LaunchDocument => 5,
                })
                .str(name)
                .bool(*beside)
                .u64(number.get());
        }
        Event::Transition {
            document,
            transition,
        } => {
            writer.u8(k::TRANSITION).document(*document);
            encode_transition(&mut writer, transition);
        }
        Event::Dirty { document, dirty } => {
            writer.u8(k::DIRTY).document(*document).bool(*dirty);
        }
        Event::Searched {
            document,
            found,
            remaining,
            wrapped,
        } => {
            writer.u8(k::SEARCHED).document(*document);
            match found {
                Some(found) => {
                    writer
                        .u8(1)
                        .usize(found.page)
                        .usize(found.range.0)
                        .usize(found.range.1);
                }
                None => {
                    writer.u8(0);
                }
            }
            writer.usize(*remaining).bool(*wrapped);
        }
        Event::Saved {
            document,
            save,
            bytes,
        } => {
            writer
                .u8(k::SAVED)
                .document(*document)
                .save(*save)
                .bytes(bytes);
        }
        Event::Appended {
            document,
            save,
            update,
        } => {
            writer
                .u8(k::APPENDED)
                .document(*document)
                .save(*save)
                .usize(update.prefix.length)
                .bytes(&update.prefix.digest)
                .bytes(&update.section);
        }
        Event::FreshCopyOffered {
            document,
            refusal,
            carried,
        } => {
            writer
                .u8(k::FRESH_COPY_OFFERED)
                .document(*document)
                .str(refusal);
            // The document's own cipher, which the host names beside revision 6 (ADR 4331).
            match carried {
                None => writer.u8(0),
                Some(viewer_core::HandlerCipher::Rc4 { key_bits }) => {
                    writer.u8(1).u32(u32::from(*key_bits))
                }
                Some(viewer_core::HandlerCipher::Aes128) => writer.u8(2),
                Some(viewer_core::HandlerCipher::Aes256) => writer.u8(3),
            };
        }
        Event::FreshCopy {
            document,
            save,
            bytes,
        } => {
            writer
                .u8(k::FRESH_COPY)
                .document(*document)
                .save(*save)
                .bytes(bytes);
        }
        Event::Extracted {
            document,
            asked,
            name,
            bytes,
            fragment,
        } => {
            writer
                .u8(k::EXTRACTED)
                .document(*document)
                // What asked for the file, which decides whether the host on the other side of
                // this pipe may write it without a person: Annex O's `ef` is a URI's sentence, a
                // click on an annotation is an offer, and a choice in the files panel is a
                // person's (ADR 4032). One byte, and the decode below refuses any other value
                // rather than guessing at the safer one.
                .u8(match asked {
                    Extraction::Asked => 0,
                    Extraction::Fragment => 1,
                    Extraction::Activated => 2,
                })
                .str(name)
                .bytes(bytes)
                // §O.2.1's remaining parameters, which travel with the file: a host that opens
                // these bytes as a document hands them straight back as `Command::Open`'s
                // fragment, and one on the far side of a pipe needs them as much as one in the
                // same process (ADR 0431).
                .option_str(fragment.as_deref());
        }
        Event::Copied {
            document,
            logical,
            page_order,
        } => {
            writer
                .u8(k::COPIED)
                .document(*document)
                .option_str(logical.as_deref())
                .str(page_order);
        }
        Event::ListOpens { document, field } => {
            writer.u8(k::LIST_OPENS).document(*document);
            super::panels::encode_qualified(&mut writer, field);
        }
        Event::Printing {
            document,
            pages,
            fidelity,
            scaling_held,
        } => {
            // §7.6.4.2's bit 12 as a byte: 0 faithful, 1 degraded. A grant the window process
            // needs before it opens a dialogue, because one of the two things it decides is
            // which destinations that dialogue may offer (ADR 1203).
            writer
                .u8(k::PRINTING)
                .document(*document)
                .usize(*pages)
                .u8(match fidelity {
                    viewer_core::Fidelity::Faithful => 0,
                    viewer_core::Fidelity::Degraded => 1,
                })
                // §12.2's `/Enforce` as the reader's level answered it (ADR 2840).
                .bool(*scaling_held);
        }
        Event::Refused {
            document,
            operation,
            notes,
        } => {
            writer
                .u8(k::REFUSED)
                .document(*document)
                .u8(operation_code(*operation))
                .strings(notes);
        }
        Event::Asking {
            document,
            operation,
            notes,
            number,
        } => {
            writer
                .u8(k::ASKING)
                .document(*document)
                .u8(operation_code(*operation))
                .strings(notes)
                .u64(number.get());
        }
        Event::Warned {
            document,
            operation,
            notes,
        } => {
            writer
                .u8(k::WARNED)
                .document(*document)
                .u8(operation_code(*operation))
                .strings(notes);
        }
        Event::PagesRearranged {
            document,
            went,
            led,
        } => {
            writer
                .u8(k::PAGES_REARRANGED)
                .document(*document)
                .usize(went.len());
            for place in went {
                writer.option_usize(*place);
            }
            writer
                .usize(led.links)
                .usize(led.bookmarks)
                .usize(led.on.len());
            for page in &led.on {
                writer.usize(*page);
            }
        }
        Event::ReachedElsewhere {
            document,
            into,
            link,
        } => {
            writer
                .u8(k::REACHED_ELSEWHERE)
                .document(*document)
                .document(*into);
            write_link(&mut writer, link)?;
        }
        Event::AttachmentsChanged { document } => {
            writer.u8(k::ATTACHMENTS_CHANGED).document(*document);
        }
        Event::PassedNoEdit { document } => {
            writer.u8(k::PASSED_NO_EDIT).document(*document);
        }
        Event::HeldInPlace { document, by } => {
            writer.u8(k::HELD_IN_PLACE).document(*document);
            match by {
                viewer_core::HeldBy::Later(at) => writer.u8(0).u32(at.edits).u32(at.acts),
                viewer_core::HeldBy::AScript => writer.u8(1),
                viewer_core::HeldBy::ItsReach => writer.u8(2),
                viewer_core::HeldBy::NoChange => writer.u8(3),
                viewer_core::HeldBy::Gone => writer.u8(4),
            };
        }
        Event::LayersChanged { document } => {
            writer.u8(k::LAYERS_CHANGED).document(*document);
        }
        Event::AskingToRunScripts {
            document,
            script,
            first_line,
            number,
        } => {
            writer
                .u8(k::ASKING_TO_RUN_SCRIPTS)
                .document(*document)
                .str(script)
                .str(first_line)
                .u64(number.get());
        }
        Event::ScriptAsking {
            document,
            question,
            number,
        } => {
            writer
                .u8(k::SCRIPT_ASKING)
                .document(*document)
                .u64(number.get());
            write_script_question(&mut writer, question);
        }
        Event::ScriptQuestionWithdrawn { document } => {
            writer.u8(k::SCRIPT_QUESTION_WITHDRAWN).document(*document);
        }
        Event::Beep { document, sound } => {
            let tag = pdf_model::view::Sound::ALL
                .iter()
                .position(|held| held == sound)
                .and_then(|index| u8::try_from(index).ok())
                .unwrap_or(u8::MAX);
            writer.u8(k::BEEP).document(*document).u8(tag);
        }
        Event::Media {
            document,
            content_type,
            media,
            sound,
        } => {
            writer
                .u8(k::MEDIA)
                .document(*document)
                .option_str(content_type.as_deref());
            match media {
                viewer_core::Media::Embedded { name, bytes } => {
                    writer.u8(0).str(name).bytes(bytes);
                }
                viewer_core::Media::Url(url) => {
                    writer.u8(1).str(url);
                }
                viewer_core::Media::File(name) => {
                    writer.u8(2).str(name);
                }
            }
            write_sound(&mut writer, sound.as_deref());
        }
        Event::OperateMedia {
            document,
            annotation,
            operation,
        } => {
            writer
                .u8(k::OPERATE_MEDIA)
                .document(*document)
                .object(*annotation)
                .u8(operation.op());
        }
        Event::Poster {
            document,
            annotation,
            movie,
            fit,
            quarter_turns,
        } => {
            writer
                .u8(k::POSTER)
                .document(*document)
                .object(*annotation)
                .bytes(movie)
                .u8(fit.value())
                .u8(*quarter_turns);
        }
        Event::Console { document, request } => {
            let command = match request.command {
                pdf_model::view::ConsoleCommand::Show => 0,
                pdf_model::view::ConsoleCommand::Hide => 1,
                pdf_model::view::ConsoleCommand::Clear => 2,
            };
            writer
                .u8(k::CONSOLE)
                .document(*document)
                .u8(command)
                .u64(u64::try_from(request.at).unwrap_or(u64::MAX));
        }
        Event::SignaturePoliciesPublished { document, policies } => {
            writer
                .u8(k::SIGNATURE_POLICIES_PUBLISHED)
                .document(*document)
                .usize(policies.len());
            for policy in policies {
                write_published(&mut writer, policy);
            }
        }
        Event::Reported {
            document,
            page,
            notes,
        } => {
            writer.u8(k::REPORTED).document(*document);
            match page {
                Some(page) => {
                    writer.u8(1).usize(*page);
                }
                None => {
                    writer.u8(0);
                }
            }
            writer.strings(notes);
        }
        Event::Archiving {
            document, asked, ..
        } => {
            writer
                .u8(k::ARCHIVING)
                .document(*document)
                .str(&super::archiving_word(asked.target))
                .str(&asked.profile);
        }
        Event::NeedsRender(_) => {
            return Err(Uncarried {
                message: "Event::NeedsRender",
                reason: "the confined process rasterises what it interprets, so the host is sent \
                         the pixels rather than the display list",
                cause: None,
            });
        }
    }
    Ok(writer.finish())
}

/// Reads one event.
///
/// # Errors
///
/// [`ProtocolError`] where a field is truncated, a discriminant is not one this build defines,
/// or bytes are left over.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of a `viewer-core` enum, and the count is that enum's. Splitting it would put half the vocabulary in another function and lose the property the whole module rests on: the compiler naming the variant nobody handled"
)]
fn read_event(reader: &mut Reader<'_>) -> Result<Event, ProtocolError> {
    use event_kind as k;

    let what = "an event";
    let event = match reader.u8(what)? {
        k::OPENED => Event::Opened {
            document: reader.document(what)?,
            pages: reader.pages("a page count")?,
        },
        k::OPEN_FAILED => Event::OpenFailed {
            document: reader.document(what)?,
            reason: reader.string("a reason")?,
        },
        k::PASSWORD_REQUIRED => Event::PasswordRequired {
            document: reader.document(what)?,
        },
        k::RECIPIENT_REQUIRED => Event::RecipientRequired {
            document: reader.document(what)?,
        },
        k::CLOSED => Event::Closed(reader.document(what)?),
        k::PAGE_CHANGED => Event::PageChanged {
            document: reader.document(what)?,
            index: reader.usize("a page index")?,
            label: reader.option_string("a page label")?,
            of: reader.pages("a page count")?,
            section: reader.option_string("an outline section")?,
        },
        k::DAMAGE => Event::Damage(Rect {
            min: Point::new(reader.f32("a rectangle")?, reader.f32("a rectangle")?),
            max: Point::new(reader.f32("a rectangle")?, reader.f32("a rectangle")?),
        }),
        k::SUBMIT => Event::Submit {
            document: reader.document(what)?,
            submission: Box::new(Submission {
                url: reader.string("a submission's URL")?,
                method: match reader.u8("a submission's method")? {
                    0 => Method::Get,
                    1 => Method::Post,
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "a submission's method",
                            value: u32::from(value),
                        });
                    }
                },
                format: match reader.u8("a submission's format")? {
                    0 => Format::Fdf,
                    1 => Format::HtmlForm,
                    2 => Format::Pdf,
                    3 => Format::Xfdf,
                    4 => Format::Xdp,
                    5 => Format::Xml,
                    value => {
                        return Err(ProtocolError::Unrecognised {
                            what: "a submission's format",
                            value: u32::from(value),
                        });
                    }
                },
                media_type: reader.string("a submission's media type")?,
                fields: reader.usize("a submission's field count")?,
                body: reader.owned_bytes("a submission's body")?,
                owed: Vec::new(),
            }),
        },
        k::OPEN_URI => Event::OpenUri {
            document: reader.document(what)?,
            uri: reader.string("a URI")?,
        },
        k::NEEDS_FILE => Event::NeedsFile {
            document: reader.document(what)?,
            purpose: match reader.u8("a purpose")? {
                0 => Purpose::ImportData,
                1 => Purpose::TargetRoot,
                2 => Purpose::RemoteDocument,
                3 => Purpose::NamedPage,
                4 => Purpose::ThreadDocument,
                5 => Purpose::LaunchDocument,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a purpose",
                        value: u32::from(value),
                    });
                }
            },
            name: reader.string("a file specification's name")?,
            beside: reader.bool("whether the file opens beside")?,
            number: viewer_core::QuestionNumber::new(reader.u64("a question's number")?),
        },
        k::TRANSITION => Event::Transition {
            document: reader.document(what)?,
            transition: decode_transition(reader)?,
        },
        k::SEARCHED => Event::Searched {
            document: reader.document("a document")?,
            found: match reader.u8("whether a search found anything")? {
                0 => None,
                1 => Some(Found {
                    page: reader.usize("a page index")?,
                    range: (
                        reader.usize("a match's first offset")?,
                        reader.usize("a match's last offset")?,
                    ),
                }),
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a search result",
                        value: other.into(),
                    });
                }
            },
            remaining: reader.pages("how many pages are left to search")?,
            wrapped: reader.bool("whether the search wrapped")?,
        },
        k::DIRTY => Event::Dirty {
            document: reader.document(what)?,
            dirty: reader.bool("a dirty flag")?,
        },
        k::SAVED => Event::Saved {
            document: reader.document(what)?,
            save: reader.save()?,
            bytes: reader.owned_bytes("a saved file")?,
        },
        k::APPENDED => {
            let document = reader.document(what)?;
            let save = reader.save()?;
            let length = reader.usize("the length of the file an update follows")?;
            let digest = reader.bytes("the digest of the file an update follows")?;
            Event::Appended {
                document,
                save,
                update: viewer_core::Appended {
                    prefix: viewer_core::Prefix {
                        length,
                        // A width: a digest is 32 bytes, and what is not is the one refusal.
                        digest: digest.try_into().map_err(|_| ProtocolError::Unrecognised {
                            what: "a digest's length",
                            value: u32::try_from(digest.len()).unwrap_or(u32::MAX),
                        })?,
                    },
                    section: reader.owned_bytes("what an update appends")?,
                },
            }
        }
        k::FRESH_COPY_OFFERED => Event::FreshCopyOffered {
            document: reader.document(what)?,
            refusal: reader.string("an update's refusal")?,
            carried: match reader.u8("a document's own cipher")? {
                0 => None,
                1 => {
                    let bits = reader.u32("an RC4 key's length")?;
                    // Past a `u16`'s width is the one refusal; the value is carried.
                    let key_bits =
                        u16::try_from(bits).map_err(|_| ProtocolError::Unrecognised {
                            what: "an RC4 key's length",
                            value: bits,
                        })?;
                    Some(viewer_core::HandlerCipher::Rc4 { key_bits })
                }
                2 => Some(viewer_core::HandlerCipher::Aes128),
                3 => Some(viewer_core::HandlerCipher::Aes256),
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a document's own cipher",
                        value: u32::from(other),
                    });
                }
            },
        },
        // The bytes stay on the worker's side, and this one holds an empty handle in their place:
        // the window converts the file it opened itself, by its own path (ADR 4444).
        k::ARCHIVING => Event::Archiving {
            document: reader.document(what)?,
            asked: viewer_core::Archiving {
                target: super::archiving_target(&reader.string("an archive's target")?)?,
                profile: reader.string("an archive's profile")?,
            },
            bytes: Vec::new().into(),
        },
        k::FRESH_COPY => Event::FreshCopy {
            document: reader.document(what)?,
            save: reader.save()?,
            bytes: reader.owned_bytes("a fresh copy")?,
        },
        k::EXTRACTED => Event::Extracted {
            document: reader.document(what)?,
            asked: match reader.u8("what asked for an attachment")? {
                0 => Extraction::Asked,
                1 => Extraction::Fragment,
                2 => Extraction::Activated,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "what asked for an attachment",
                        value: u32::from(value),
                    });
                }
            },
            name: reader.string("an attachment's name")?,
            bytes: reader.owned_bytes("an attachment")?,
            fragment: reader.option_string("a fragment identifier")?,
        },
        k::COPIED => Event::Copied {
            document: reader.document(what)?,
            logical: reader.option_string("§14.8.2.5's logical content order")?,
            page_order: reader.string("the selected text")?,
        },
        k::LIST_OPENS => Event::ListOpens {
            document: reader.document(what)?,
            field: super::panels::decode_qualified(reader)?,
        },
        k::PRINTING => Event::Printing {
            document: reader.document(what)?,
            pages: reader.pages("how many pages a print operation has")?,
            fidelity: match reader.u8("what Table 22 bit 12 left of a print job")? {
                0 => viewer_core::Fidelity::Faithful,
                1 => viewer_core::Fidelity::Degraded,
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "what Table 22 bit 12 left of a print job",
                        value: u32::from(value),
                    });
                }
            },
            scaling_held: reader.bool("whether a print's scaling is held to the document's")?,
        },
        k::REFUSED => Event::Refused {
            document: reader.document(what)?,
            operation: operation_of(reader)?,
            notes: reader.strings("a refusal's notes")?,
        },
        k::ASKING => Event::Asking {
            document: reader.document(what)?,
            operation: operation_of(reader)?,
            notes: reader.strings("a question's notes")?,
            number: viewer_core::QuestionNumber::new(reader.u64("a question's number")?),
        },
        k::WARNED => Event::Warned {
            document: reader.document(what)?,
            operation: operation_of(reader)?,
            notes: reader.strings("a warning's notes")?,
        },
        k::PAGES_REARRANGED => Event::PagesRearranged {
            document: reader.document(what)?,
            went: reader.list("where the pages went", |reader| {
                reader.option_usize("where a page went")
            })?,
            led: viewer_core::LedThere {
                links: reader.usize("how many links led there")?,
                bookmarks: reader.usize("how many bookmarks led there")?,
                on: reader.list("the pages those links are on", |reader| {
                    reader.usize("a page with a link")
                })?,
            },
        },
        k::REACHED_ELSEWHERE => Event::ReachedElsewhere {
            document: reader.document(what)?,
            into: reader.document("the name a link's file opens under")?,
            link: Box::new(read_link(reader)?),
        },
        k::ATTACHMENTS_CHANGED => Event::AttachmentsChanged {
            document: reader.document(what)?,
        },
        k::PASSED_NO_EDIT => Event::PassedNoEdit {
            document: reader.document(what)?,
        },
        k::HELD_IN_PLACE => Event::HeldInPlace {
            document: reader.document(what)?,
            by: match reader.u8("what holds an entry")? {
                0 => viewer_core::HeldBy::Later(super::moment(reader)?),
                1 => viewer_core::HeldBy::AScript,
                2 => viewer_core::HeldBy::ItsReach,
                3 => viewer_core::HeldBy::NoChange,
                4 => viewer_core::HeldBy::Gone,
                tag => {
                    return Err(ProtocolError::Unrecognised {
                        what: "what holds an entry",
                        value: u32::from(tag),
                    });
                }
            },
        },
        k::LAYERS_CHANGED => Event::LayersChanged {
            document: reader.document(what)?,
        },
        k::ASKING_TO_RUN_SCRIPTS => Event::AskingToRunScripts {
            document: reader.document(what)?,
            script: reader.string("the script a question names")?,
            first_line: reader.string("a script's first line")?,
            number: viewer_core::QuestionNumber::new(reader.u64("a question's number")?),
        },
        k::SCRIPT_ASKING => Event::ScriptAsking {
            document: reader.document(what)?,
            number: viewer_core::QuestionNumber::new(reader.u64("a question's number")?),
            question: read_script_question(reader)?,
        },
        k::SCRIPT_QUESTION_WITHDRAWN => Event::ScriptQuestionWithdrawn {
            document: reader.document(what)?,
        },
        k::BEEP => {
            let document = reader.document(what)?;
            let tag = reader.u8("a sound")?;
            Event::Beep {
                document,
                sound: pdf_model::view::Sound::ALL
                    .get(usize::from(tag))
                    .copied()
                    .ok_or(ProtocolError::Unrecognised {
                        what: "a sound",
                        value: u32::from(tag),
                    })?,
            }
        }
        k::CONSOLE => {
            let document = reader.document(what)?;
            let tag = reader.u8("a console request")?;
            let command = match tag {
                0 => pdf_model::view::ConsoleCommand::Show,
                1 => pdf_model::view::ConsoleCommand::Hide,
                2 => pdf_model::view::ConsoleCommand::Clear,
                _ => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a console request",
                        value: u32::from(tag),
                    });
                }
            };
            let at =
                usize::try_from(reader.u64("a console request's place")?).unwrap_or(usize::MAX);
            Event::Console {
                document,
                request: pdf_model::view::ConsoleRequest { command, at },
            }
        }
        k::POSTER => {
            let document = reader.document(what)?;
            let annotation = reader.object("the movie annotation a poster is drawn in")?;
            let movie = reader.owned_bytes("a poster's movie file")?;
            let fit = reader.u8("a poster's fit")?;
            let quarter_turns = quarter_turns(reader.u8("a poster's quarter turns")?)?;
            Event::Poster {
                document,
                annotation,
                movie,
                fit: pdf_model::media::Fit::of_value(i64::from(fit)).ok_or(
                    ProtocolError::Unrecognised {
                        what: "a poster's fit",
                        value: u32::from(fit),
                    },
                )?,
                quarter_turns,
            }
        }
        k::OPERATE_MEDIA => {
            let document = reader.document(what)?;
            let annotation = reader.object("the screen annotation a rendition operation names")?;
            let operation = match reader.u8("a rendition operation's /OP")? {
                1 => viewer_core::MediaOperation::Stop,
                2 => viewer_core::MediaOperation::Pause,
                3 => viewer_core::MediaOperation::Resume,
                other => {
                    return Err(ProtocolError::Unrecognised {
                        what: "a rendition operation's /OP",
                        value: u32::from(other),
                    });
                }
            };
            Event::OperateMedia {
                document,
                annotation,
                operation,
            }
        }
        k::MEDIA => {
            let document = reader.document(what)?;
            let content_type = reader.option_string("a media clip's content type")?;
            let media = match reader.u8("where a media clip's data is")? {
                0 => viewer_core::Media::Embedded {
                    name: reader.string("a media clip's name")?,
                    bytes: reader.owned_bytes("a media clip")?,
                },
                1 => viewer_core::Media::Url(reader.string("a media clip's URL")?),
                2 => viewer_core::Media::File(reader.string("a media clip's file")?),
                value => {
                    return Err(ProtocolError::Unrecognised {
                        what: "where a media clip's data is",
                        value: u32::from(value),
                    });
                }
            };
            let sound = read_sound(reader)?;
            Event::Media {
                document,
                content_type,
                media,
                sound,
            }
        }
        k::SIGNATURE_POLICIES_PUBLISHED => Event::SignaturePoliciesPublished {
            document: reader.document(what)?,
            policies: reader.list("a signature's published policies", read_published)?,
        },
        k::REPORTED => Event::Reported {
            document: reader.document(what)?,
            page: if reader.bool("a page number")? {
                Some(reader.usize("a page number")?)
            } else {
                None
            },
            notes: reader.strings("a report's notes")?,
        },
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    };
    reader.end(what)?;
    Ok(event)
}

/// One event that is a message of its own.
#[cfg(test)]
pub(super) fn decode_event(bytes: &[u8]) -> Result<Event, ProtocolError> {
    read_event(&mut Reader::new(bytes))
}

/// Encodes everything one command caused, as one payload.
///
/// # Errors
///
/// [`Uncarried`] where one of the events does not cross. The whole answer fails rather than the
/// one event being dropped: a host given three of four events would have no way to know.
pub(crate) fn encode_events(events: &[Event]) -> Result<Vec<u8>, Uncarried> {
    let mut writer = Writer::new();
    writer.usize(events.len());
    for event in events {
        writer.bytes(&encode_event(event)?);
    }
    Ok(writer.finish())
}

/// Reads everything one command caused.
///
/// # Errors
///
/// [`ProtocolError`] where a field is truncated or a discriminant is not one this build defines.
pub(crate) fn decode_events(bytes: &[u8]) -> Result<Vec<Event>, ProtocolError> {
    let what = "a run of events";
    let mut reader = Reader::new(bytes);
    let events = reader.list(what, |reader| {
        let event = reader.bytes(what)?;
        reader.inside(event, read_event)
    })?;
    reader.end(what)?;
    Ok(events)
}

/// Encodes Table 164's transition, whole.
fn encode_transition(writer: &mut Writer, transition: &Transition) {
    match &transition.style {
        Style::Split => writer.u8(0),
        Style::Blinds => writer.u8(1),
        Style::Box => writer.u8(2),
        Style::Wipe => writer.u8(3),
        Style::Dissolve => writer.u8(4),
        Style::Glitter => writer.u8(5),
        Style::Replace => writer.u8(6),
        Style::Fly => writer.u8(7),
        Style::Push => writer.u8(8),
        Style::Cover => writer.u8(9),
        Style::Uncover => writer.u8(10),
        Style::Fade => writer.u8(11),
        Style::Unrecognised(name) => writer.u8(12).bytes(&name.0),
    };
    writer
        .f32(transition.duration)
        .u8(match transition.dimension {
            Dimension::Horizontal => 0,
            Dimension::Vertical => 1,
        })
        .u8(match transition.motion {
            Motion::Inward => 0,
            Motion::Outward => 1,
        });
    match transition.direction {
        Direction::Degrees(degrees) => writer.u8(0).f32(degrees),
        Direction::None => writer.u8(1),
    };
    writer.f32(transition.scale).bool(transition.opaque);
}

/// Reads Table 164's transition.
fn decode_transition(reader: &mut Reader<'_>) -> Result<Transition, ProtocolError> {
    let what = "a transition style";
    let style = match reader.u8(what)? {
        0 => Style::Split,
        1 => Style::Blinds,
        2 => Style::Box,
        3 => Style::Wipe,
        4 => Style::Dissolve,
        5 => Style::Glitter,
        6 => Style::Replace,
        7 => Style::Fly,
        8 => Style::Push,
        9 => Style::Cover,
        10 => Style::Uncover,
        11 => Style::Fade,
        12 => Style::Unrecognised(Name::new(
            reader.bytes("a transition style's name")?.to_vec(),
        )),
        value => {
            return Err(ProtocolError::Unrecognised {
                what,
                value: u32::from(value),
            });
        }
    };
    let duration = reader.f32("a transition's duration")?;
    let dimension = match reader.u8("a transition's dimension")? {
        0 => Dimension::Horizontal,
        1 => Dimension::Vertical,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a transition's dimension",
                value: u32::from(value),
            });
        }
    };
    let motion = match reader.u8("a transition's motion")? {
        0 => Motion::Inward,
        1 => Motion::Outward,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a transition's motion",
                value: u32::from(value),
            });
        }
    };
    let direction = match reader.u8("a transition's direction")? {
        0 => Direction::Degrees(reader.f32("a transition's direction")?),
        1 => Direction::None,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a transition's direction",
                value: u32::from(value),
            });
        }
    };
    Ok(Transition {
        style,
        duration,
        dimension,
        motion,
        direction,
        scale: reader.f32("a transition's scale")?,
        opaque: reader.bool("a transition's opacity")?,
    })
}

/// Table 305's encodings, in the order this wire numbers them.
const ENCODINGS: [pdf_model::media::Encoding; 4] = [
    pdf_model::media::Encoding::Raw,
    pdf_model::media::Encoding::Signed,
    pdf_model::media::Encoding::MuLaw,
    pdf_model::media::Encoding::ALaw,
];

/// A sound beside [`Event::Media`]'s clip: a byte saying which kind — none, a sound object's own
/// samples with Table 305's four entries (ADR 3301), a RIFF WAVE file (ADR 3350) or an MP4 file of
/// sound alone (ADR 3384) — then its bytes and §13.2.5's play parameters.
fn write_sound(writer: &mut Writer, sound: Option<&viewer_core::SoundData>) {
    let Some(sound) = sound else {
        writer.u8(0);
        return;
    };
    let (format, data) = match &sound.recording {
        viewer_core::Recording::Samples { format, data } => (format, data),
        viewer_core::Recording::Wave(file) => {
            writer.u8(2).bytes(file);
            write_playing(writer, &sound.playing);
            write_screen(writer, sound.screen.as_ref());
            write_rendition(writer, sound.rendition);
            write_window(writer, sound.window.as_ref());
            return;
        }
        viewer_core::Recording::Mp4(file) => {
            writer.u8(3).bytes(file);
            write_playing(writer, &sound.playing);
            write_screen(writer, sound.screen.as_ref());
            write_rendition(writer, sound.rendition);
            write_window(writer, sound.window.as_ref());
            return;
        }
        // A clip with pictures, judged for a host that shows video (ADR 3538).
        viewer_core::Recording::Mp4Video(file) => {
            writer.u8(4).bytes(file);
            write_playing(writer, &sound.playing);
            write_screen(writer, sound.screen.as_ref());
            write_rendition(writer, sound.rendition);
            write_window(writer, sound.window.as_ref());
            return;
        }
    };
    // [`ENCODINGS`]' order, matched exhaustively so that an encoding added to Table 305's reader
    // cannot cross this wire unnumbered.
    let encoding = match format.encoding {
        pdf_model::media::Encoding::Raw => 0,
        pdf_model::media::Encoding::Signed => 1,
        pdf_model::media::Encoding::MuLaw => 2,
        pdf_model::media::Encoding::ALaw => 3,
    };
    writer
        .u8(1)
        .u32(format.rate)
        .u32(u32::from(format.channels))
        .u8(format.bits)
        .u8(encoding)
        .bytes(data);
    write_playing(writer, &sound.playing);
    write_screen(writer, sound.screen.as_ref());
    write_rendition(writer, sound.rendition);
    write_window(writer, sound.window.as_ref());
}

/// §13.2.5's play parameters beside a sound's samples (ADR 3341): the level, the duration's kind
/// and seconds, the repeat count, the three flags, and §13.2.4.3's section — its beginning, then
/// its end or a negative number for the clip's own end (ADR 3398), Table 291's `/F` as its
/// integer (ADR 3553), Table 306's quarter turns (ADR 3817), whether Table 307's negative
/// `/Rate` plays the movie backward (ADR 3837) and whether its `/Mode` `Palindrome` alternates the
/// passes' direction (ADR 3842).
fn write_playing(writer: &mut Writer, playing: &pdf_model::media::Playing) {
    use pdf_model::media::SimpleDuration;
    let (kind, seconds) = match playing.duration {
        SimpleDuration::Intrinsic => (0, 0.0),
        SimpleDuration::Infinite => (1, 0.0),
        SimpleDuration::Seconds(seconds) => (2, seconds),
    };
    writer
        .f64(playing.level)
        .u8(kind)
        .f64(seconds)
        .f64(playing.repeat)
        .bool(playing.auto_play)
        .bool(playing.synchronous)
        .bool(playing.mix)
        .f64(playing.section.begin)
        .f64(playing.section.end.unwrap_or(-1.0))
        .u8(playing.fit.value())
        .bool(playing.controls)
        .u8(playing.quarter_turns)
        .bool(playing.backward)
        .bool(playing.palindrome);
}

/// Table 306's `/Rotate` as `pdf_model::media::Playing::quarter_turns` promises it: 0 to 3.
fn quarter_turns(turns: u8) -> Result<u8, ProtocolError> {
    if turns < 4 {
        Ok(turns)
    } else {
        Err(ProtocolError::Unrecognised {
            what: "a clip's clockwise quarter turns",
            value: u32::from(turns),
        })
    }
}

/// [`write_playing`]'s other half. The confined side is the less trusted one, so each number is
/// held to what `pdf_model::media::Playing` promises — finite and never negative — before a player
/// does arithmetic with it.
fn read_playing(reader: &mut Reader<'_>) -> Result<pdf_model::media::Playing, ProtocolError> {
    use pdf_model::media::SimpleDuration;
    let unsigned = |value: f64, what: &'static str| {
        if value.is_finite() && value >= 0.0 {
            Ok(value)
        } else {
            Err(ProtocolError::Unbuildable {
                what,
                why: "it is not a finite number at or above zero",
            })
        }
    };
    let level = unsigned(reader.f64("a sound's level")?, "a sound's level")?;
    let kind = reader.u8("a sound's duration")?;
    let seconds = unsigned(reader.f64("a sound's duration")?, "a sound's duration")?;
    let duration = match kind {
        0 => SimpleDuration::Intrinsic,
        1 => SimpleDuration::Infinite,
        2 => SimpleDuration::Seconds(seconds),
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "a sound's duration",
                value: u32::from(other),
            });
        }
    };
    let repeat = unsigned(
        reader.f64("a sound's repeat count")?,
        "a sound's repeat count",
    )?;
    Ok(pdf_model::media::Playing {
        level,
        duration,
        repeat,
        auto_play: reader.bool("whether a sound plays at once")?,
        synchronous: reader.bool("whether a sound plays synchronously")?,
        mix: reader.bool("whether a sound is mixed")?,
        section: pdf_model::media::Section {
            begin: unsigned(
                reader.f64("where a sound's section begins")?,
                "where a sound's section begins",
            )?,
            end: match reader.f64("where a sound's section ends")? {
                // A negative number marks the clip's own end.
                end if end < 0.0 => None,
                end => Some(unsigned(end, "where a sound's section ends")?),
            },
        },
        fit: {
            let fit = reader.u8("a clip's fit")?;
            pdf_model::media::Fit::of_value(i64::from(fit)).ok_or(ProtocolError::Unrecognised {
                what: "a clip's fit",
                value: u32::from(fit),
            })?
        },
        controls: reader.bool("whether a clip shows a controller bar")?,
        quarter_turns: quarter_turns(reader.u8("a clip's clockwise quarter turns")?)?,
        backward: reader.bool("whether a movie is played backward")?,
        palindrome: reader.bool("whether a movie's passes alternate their direction")?,
    })
}

/// Where a sound plays on its page (ADR 3407): a byte saying whether, then the screen annotation
/// and Table 294's background — three colour components and an opacity.
pub(super) fn write_screen(writer: &mut Writer, screen: Option<&viewer_core::Screen>) {
    let Some(screen) = screen else {
        writer.u8(0);
        return;
    };
    let [r, g, b] = screen.background.colour;
    writer
        .u8(1)
        .object(screen.annotation)
        .f32(r)
        .f32(g)
        .f32(b)
        .f32(screen.background.opacity);
}

/// [`write_screen`]'s other half; a component or an opacity outside `0.0..=1.0`, which Table 294
/// does not admit and the core never sends, is refused.
pub(super) fn read_screen(
    reader: &mut Reader<'_>,
) -> Result<Option<viewer_core::Screen>, ProtocolError> {
    match reader.u8("whether a sound plays in a screen annotation")? {
        0 => return Ok(None),
        1 => {}
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "whether a sound plays in a screen annotation",
                value: u32::from(other),
            });
        }
    }
    let annotation = reader.object("the screen annotation a sound plays in")?;
    let mut unit = |what: &'static str| -> Result<f32, ProtocolError> {
        let value = reader.f32(what)?;
        if (0.0..=1.0).contains(&value) {
            Ok(value)
        } else {
            Err(ProtocolError::Unrecognised {
                what,
                value: value.to_bits(),
            })
        }
    };
    let colour = [
        unit("a screen background's red")?,
        unit("a screen background's green")?,
        unit("a screen background's blue")?,
    ];
    let opacity = unit("a screen background's opacity")?;
    Ok(Some(viewer_core::Screen {
        annotation,
        background: pdf_model::media::Background { colour, opacity },
    }))
}

/// Table 294's floating or full-screen window for a clip's pictures (ADR 3585): a byte saying
/// none, a floating window or a full screen; for a floating window Table 295's size, its four
/// numbered entries, its two flags and its title; then §13.2.7.5's monitor specifier and the
/// background colour.
fn write_window(writer: &mut Writer, window: Option<&pdf_model::media::Window>) {
    use pdf_model::media::{Offscreen, Relative, Resize, WindowKind};
    let Some(window) = window else {
        writer.u8(0);
        return;
    };
    match &window.kind {
        WindowKind::Floating(floating) => {
            let relative = match floating.relative {
                Relative::Document => 0,
                Relative::ApplicationWindow => 1,
                Relative::Desktop => 2,
                Relative::Monitor => 3,
            };
            let offscreen = match floating.offscreen {
                Offscreen::Ignore => 0,
                Offscreen::OnScreen => 1,
                Offscreen::NonViable => 2,
            };
            let resize = match floating.resize {
                Resize::Fixed => 0,
                Resize::KeepingAspect => 1,
                Resize::Free => 2,
            };
            writer
                .u8(1)
                .u32(floating.size.0)
                .u32(floating.size.1)
                .u8(relative)
                .u8(floating.position.value())
                .u8(offscreen)
                .u8(resize)
                .bool(floating.title_bar)
                .bool(floating.user_close)
                .option_str(floating.title.as_deref())
                .bool(floating.held_within.is_some());
            if let Some((right, down)) = floating.held_within {
                writer.i64(i64::from(right)).i64(i64::from(down));
            }
        }
        WindowKind::FullScreen => {
            writer.u8(2);
        }
    }
    let [r, g, b] = window.colour;
    writer.u8(window.monitor.value()).f32(r).f32(g).f32(b);
}

/// [`write_window`]'s other half; a value Table 294, 295 or 304 does not list, which the core
/// never sends, is refused.
fn read_window(reader: &mut Reader<'_>) -> Result<Option<pdf_model::media::Window>, ProtocolError> {
    use pdf_model::media::{
        Floating, MonitorSpecifier, Offscreen, Position, Relative, Resize, Window, WindowKind,
    };
    let unrecognised = |what: &'static str, value: u8| ProtocolError::Unrecognised {
        what,
        value: u32::from(value),
    };
    // An offset the core wrote from an `i32`; a wider one is not its message.
    // Past an `i32`'s width is the one refusal, and no such value fits the field's `u32`.
    let offset = |value: i64| {
        i32::try_from(value).map_err(|_| ProtocolError::Unrecognised {
            what: "a floating window's offset",
            value: u32::MAX,
        })
    };
    let kind = match reader.u8("a clip's window")? {
        0 => return Ok(None),
        1 => {
            let size = (
                reader.u32("a floating window's width")?,
                reader.u32("a floating window's height")?,
            );
            let relative = match reader.u8("a floating window's /RT")? {
                0 => Relative::Document,
                1 => Relative::ApplicationWindow,
                2 => Relative::Desktop,
                3 => Relative::Monitor,
                other => return Err(unrecognised("a floating window's /RT", other)),
            };
            let position = reader.u8("a floating window's /P")?;
            let position = Position::of_value(i64::from(position))
                .ok_or_else(|| unrecognised("a floating window's /P", position))?;
            let offscreen = match reader.u8("a floating window's /O")? {
                0 => Offscreen::Ignore,
                1 => Offscreen::OnScreen,
                2 => Offscreen::NonViable,
                other => return Err(unrecognised("a floating window's /O", other)),
            };
            let resize = match reader.u8("a floating window's /R")? {
                0 => Resize::Fixed,
                1 => Resize::KeepingAspect,
                2 => Resize::Free,
                other => return Err(unrecognised("a floating window's /R", other)),
            };
            WindowKind::Floating(Floating {
                size,
                relative,
                position,
                offscreen,
                title_bar: reader.bool("a floating window's /T")?,
                user_close: reader.bool("a floating window's /UC")?,
                resize,
                title: reader.option_string("a floating window's /TT")?,
                held_within: if reader.bool("whether a floating window is held within")? {
                    Some((
                        offset(reader.i64("a floating window's rightward offset")?)?,
                        offset(reader.i64("a floating window's downward offset")?)?,
                    ))
                } else {
                    None
                },
            })
        }
        2 => WindowKind::FullScreen,
        other => return Err(unrecognised("a clip's window", other)),
    };
    let monitor = reader.u8("a window's monitor specifier")?;
    let monitor = MonitorSpecifier::of_value(i64::from(monitor))
        .ok_or_else(|| unrecognised("a window's monitor specifier", monitor))?;
    let colour = [
        reader.f32("a window's background red")?,
        reader.f32("a window's background green")?,
        reader.f32("a window's background blue")?,
    ];
    if colour.iter().any(|value| !(0.0..=1.0).contains(value)) {
        return Err(ProtocolError::Unrecognised {
            what: "a window's background colour",
            value: 0,
        });
    }
    Ok(Some(Window {
        kind,
        monitor,
        colour,
    }))
}

/// The screen annotation a rendition action associated a sound with (ADR 3433): a byte saying
/// whether, then the annotation, whether the action was Table 218's `/OP` 4, and whether a rich
/// media snapshot stands in place of the clip's pictures (ADR 4080).
fn write_rendition(writer: &mut Writer, rendition: Option<viewer_core::Associated>) {
    match rendition {
        None => {
            writer.u8(0);
        }
        Some(associated) => {
            writer
                .u8(1)
                .object(associated.annotation)
                .u8(u8::from(associated.or_resume))
                .u8(u8::from(associated.snapshot));
        }
    }
}

/// [`write_rendition`]'s other half.
fn read_rendition(
    reader: &mut Reader<'_>,
) -> Result<Option<viewer_core::Associated>, ProtocolError> {
    match reader.u8("whether a sound is associated with a screen annotation")? {
        0 => return Ok(None),
        1 => {}
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "whether a sound is associated with a screen annotation",
                value: u32::from(other),
            });
        }
    }
    let annotation = reader.object("the screen annotation a sound is associated with")?;
    let or_resume = match reader.u8("whether a rendition resumes the one associated")? {
        0 => false,
        1 => true,
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "whether a rendition resumes the one associated",
                value: u32::from(other),
            });
        }
    };
    let snapshot = match reader.u8("whether a rich media snapshot stands in place of a clip")? {
        0 => false,
        1 => true,
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "whether a rich media snapshot stands in place of a clip",
                value: u32::from(other),
            });
        }
    };
    Ok(Some(viewer_core::Associated {
        annotation,
        or_resume,
        snapshot,
    }))
}

/// [`write_sound`]'s other half.
fn read_sound(
    reader: &mut Reader<'_>,
) -> Result<Option<Box<viewer_core::SoundData>>, ProtocolError> {
    match reader.u8("whether a media clip carries a sound")? {
        0 => return Ok(None),
        1 => {}
        2 => {
            return Ok(Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Wave(reader.owned_bytes("a sound's WAVE file")?),
                playing: read_playing(reader)?,
                screen: read_screen(reader)?,
                rendition: read_rendition(reader)?,
                window: read_window(reader)?,
            })));
        }
        3 => {
            return Ok(Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Mp4(reader.owned_bytes("a sound's MP4 file")?),
                playing: read_playing(reader)?,
                screen: read_screen(reader)?,
                rendition: read_rendition(reader)?,
                window: read_window(reader)?,
            })));
        }
        4 => {
            return Ok(Some(Box::new(viewer_core::SoundData {
                recording: viewer_core::Recording::Mp4Video(
                    reader.owned_bytes("a video clip's MP4 file")?,
                ),
                playing: read_playing(reader)?,
                screen: read_screen(reader)?,
                rendition: read_rendition(reader)?,
                window: read_window(reader)?,
            })));
        }
        other => {
            return Err(ProtocolError::Unrecognised {
                what: "the kind of a media clip's sound",
                value: u32::from(other),
            });
        }
    }
    let rate = reader.u32("a sound's rate")?;
    let channels = reader.u32("a sound's channels")?;
    // Past a `u16`'s width is the one refusal; the value is carried.
    let channels = u16::try_from(channels).map_err(|_| ProtocolError::Unrecognised {
        what: "a sound's channels",
        value: channels,
    })?;
    let bits = reader.u8("a sound's bits per sample")?;
    let code = reader.u8("a sound's encoding")?;
    let encoding = *ENCODINGS
        .get(usize::from(code))
        .ok_or(ProtocolError::Unrecognised {
            what: "a sound's encoding",
            value: u32::from(code),
        })?;
    Ok(Some(Box::new(viewer_core::SoundData {
        recording: viewer_core::Recording::Samples {
            format: pdf_model::media::SampleFormat {
                rate,
                channels,
                bits,
                encoding,
            },
            data: reader.owned_bytes("a sound's samples")?,
        },
        playing: read_playing(reader)?,
        screen: read_screen(reader)?,
        rendition: read_rendition(reader)?,
        window: read_window(reader)?,
    })))
}
