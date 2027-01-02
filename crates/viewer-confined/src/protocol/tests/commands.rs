//! The greeting and every command, round-tripped.

use super::*;

#[test]
fn a_greeting_round_trips_and_an_unconfined_one_is_legible() {
    let confinement = Confinement {
        landlock: pdf_sandbox::lockdown::LandlockLevel::Enforced,
        address_space_limit: 4 << 30,
        system_calls: pdf_sandbox::lockdown::SystemCalls::Filtered,
    };
    assert_eq!(
        parse_handshake(&encode_handshake(confinement)),
        Some(confinement)
    );

    let none = Confinement {
        landlock: pdf_sandbox::lockdown::LandlockLevel::Unavailable,
        address_space_limit: 0,
        system_calls: pdf_sandbox::lockdown::SystemCalls::Unfiltered,
    };
    let parsed = parse_handshake(&encode_handshake(none)).unwrap();
    assert!(!parsed.is_enforced());
    assert!(parsed.shortfall().is_some());
}

#[test]
fn a_greeting_from_another_program_is_rejected() {
    let mut noise = [0u8; HANDSHAKE_LEN];
    noise[..8].copy_from_slice(b"usage: p");
    assert_eq!(parse_handshake(&noise), None);
}

/// Every command that crosses, encoded and read back.
///
/// The list is written out rather than generated: a variant added to `viewer-core` makes
/// `encode_command`'s match fail to compile, and this is where somebody then notices that
/// the new one has no round trip.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one entry per command this transport carries, and the count is `viewer-core`'s. \
                  A second list would be a list somebody forgets to add to"
)]
fn every_carried_command_round_trips() {
    let commands = vec![
        Command::Open {
            id: DocumentId(7),
            bytes: b"%PDF-2.0".to_vec().into(),
            password: Some("secret".to_owned().into()),
            fragment: Some("page=3".to_owned()),
        },
        Command::Tick { millis: 16 },
        Command::MemoBudget(0),
        Command::MemoBudget(pdf_model::content::MEMO_BUDGET),
        Command::SequenceBudget(pdf_model::view::MAX_SEQUENCE_TIME),
        Command::SequenceBudget(std::time::Duration::from_secs(60)),
        Command::Close(DocumentId(7)),
        Command::Focus(DocumentId(7)),
        Command::Resize {
            width: 800,
            height: 1000,
            scale: 2.0,
        },
        Command::GoTo(PageTarget::Index(4)),
        Command::GoTo(PageTarget::First),
        Command::GoTo(PageTarget::Last),
        Command::GoTo(PageTarget::Next),
        Command::GoTo(PageTarget::Previous),
        Command::GoTo(PageTarget::Relative(-3)),
        Command::Zoom {
            zoom: Zoom::Scale(1.5),
            at: Some((10.0, 20.0)),
        },
        Command::Zoom {
            zoom: Zoom::FitPage,
            at: None,
        },
        Command::Zoom {
            zoom: Zoom::FitWidth,
            at: None,
        },
        Command::Zoom {
            zoom: Zoom::FitHeight,
            at: None,
        },
        Command::Zoom {
            zoom: Zoom::In,
            at: None,
        },
        Command::Zoom {
            zoom: Zoom::Out,
            at: None,
        },
        Command::Scroll { dx: -1.5, dy: 2.5 },
        // Where the reader is looking, said absolutely: the one command whose value a host
        // does not compose but echoes, so the round trip here is what the restore rests on
        // (ADR 0737).
        Command::View(viewer_core::Viewing {
            page: 7,
            layout: Some(pdf_model::viewer_preferences::PageLayout::TwoColumnRight),
            turned: Some(viewer_core::ViewTurn::ThreeQuarters),
            zoom: Zoom::Scale(2.25),
            scroll: (-1.5, 812.5),
        }),
        Command::View(viewer_core::Viewing {
            page: 0,
            layout: None,
            turned: None,
            zoom: Zoom::FitWidth,
            scroll: (0.0, 0.0),
        }),
        Command::RotateView(viewer_core::RotateView::Left),
        Command::RotateView(viewer_core::RotateView::Right),
        Command::RotateView(viewer_core::RotateView::AsInTheFile),
        // Both steps along the window's history of views (ADR 2805).
        Command::History(viewer_core::Retrace::Back),
        Command::History(viewer_core::Retrace::Forward),
        Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
            RestrictionLevel::Off,
        ))),
        Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
            RestrictionLevel::On,
        ))),
        // The other two of `CLAUDE.md`'s four levels, and the answer that makes the third
        // one a level (ADR 0814).
        Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
            RestrictionLevel::Ask,
        ))),
        // And a level per operation: six bytes rather than one, and a policy that is *not*
        // uniform is what catches a wire that lost the order they go in (ADR 1144).
        Command::Restrict(RestrictionScope::Window(
            RestrictionPolicy::default()
                .with(Operation::Extract, RestrictionLevel::Ask)
                .with(Operation::Annotate, RestrictionLevel::On)
                .with(Operation::Assemble, RestrictionLevel::Warn),
        )),
        // And a *scope* per policy: a document that departs from the window in one operation
        // and in none, because the absence of a departure is a fifth byte value and a wire that
        // lost it would turn *this document follows the window* into a level nobody chose
        // (ADR 1145).
        Command::Restrict(RestrictionScope::Document(
            RestrictionOverride::NONE.with(Operation::Extract, Some(RestrictionLevel::Ask)),
        )),
        Command::Restrict(RestrictionScope::Document(RestrictionOverride::NONE)),
        Command::Copy,
        // §7.6.4.2's bit 3, and all three ends of §8.11.4.5's print operation: a sheet
        // somebody chose, Table 193's "not known" — which is a different answer and not a
        // missing one — and the revert the clause requires (ADR 1180).
        Command::Print(viewer_core::Printing::Start(viewer_core::Sheet {
            media: Some([0.0, 0.0, 595.0, 842.0]),
            scale: 300.0 / 72.0,
            page_scale: 1.0,
        })),
        Command::Print(viewer_core::Printing::Paper(viewer_core::Sheet {
            media: None,
            scale: 150.0 / 72.0,
            page_scale: 0.5,
        })),
        Command::Print(viewer_core::Printing::Finish),
        Command::Print(viewer_core::Printing::OntoPress),
        // §12.8.1's third question: the empty policy every host starts with, and a populated
        // one. Both, because the empty set is not a degenerate case — it is this program's
        // standing answer (ADR 1039) and a wire that lost it would turn *nobody named one*
        // into a store nobody supplied.
        Command::Trust(TrustPolicy::default()),
        Command::Trust(TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                vec![
                    ("root.der".to_owned(), vec![0x30, 0x03, 0x02, 0x01, 0x00]),
                    ("second.pem (certificate 2)".to_owned(), vec![0x30, 0x00]),
                ],
                "/etc/quorra/anchors (--trust-anchors)".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(1_790_812_800),
            ),
            acceptance: Acceptance::UnknownRevocationAccepted,
            lists: pdf_signature::trusted_list::Lists::of(
                vec![(
                    "AT.xml".to_owned(),
                    b"<tsl:TrustServiceStatusList/>".to_vec(),
                )],
                "/etc/quorra/lists (--trusted-lists)".to_owned(),
            )
            // The host's choice, not the default, so that a wire which dropped it would show.
            .under(pdf_signature::trusted_list::Rules::RealTimeRequired),
            // Likewise the host's choice rather than the default (ADR 4011).
            suites: pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted,
        }),
        Command::Restrict(RestrictionScope::Window(RestrictionPolicy::uniform(
            RestrictionLevel::Warn,
        ))),
        Command::Answer {
            document: DocumentId(3),
            proceed: true,
        },
        Command::Answer {
            document: DocumentId(3),
            proceed: false,
        },
        Command::Present(PresentationMode::On),
        Command::Present(PresentationMode::Off),
        Command::Edit(Edit::SetField {
            field: "A.NOM".into(),
            value: Entered::Text("typed".to_owned()),
        }),
        Command::Edit(Edit::SetField {
            field: "A.NOM".into(),
            value: Entered::Cleared,
        }),
        // §12.7.5.4's list box: Table 233 bit 22 permits several items at once, and all three
        // of `Entered`'s shapes cross so that a confined host has no less than an unconfined
        // one (ADR 0248).
        Command::Edit(Edit::SetField {
            field: "A.NOM".into(),
            value: Entered::Chosen(Vec::new()),
        }),
        Command::Edit(Edit::SetField {
            field: "A.NOM".into(),
            value: Entered::Chosen(vec![0, 2, 5]),
        }),
        // §12.7.5.2.4's button, named by its widget (ADR 3311).
        Command::Edit(Edit::SetField {
            field: "A.R".into(),
            value: Entered::Selected(ObjectId::new(12, 0)),
        }),
        // The same button turned with its activation (ADR 10147), on and off.
        Command::Edit(Edit::Turn {
            widget: ObjectId::new(12, 0),
            field: "A.R".into(),
            value: Entered::Selected(ObjectId::new(12, 0)),
            at: Some((12.5, 40.0)),
        }),
        Command::Edit(Edit::Turn {
            widget: ObjectId::new(13, 0),
            field: "A.R".into(),
            value: Entered::Text("Off".to_owned()),
            at: None,
        }),
        Command::Edit(Edit::Markup {
            kind: Markup::Squiggly,
            colour: [1.0, 0.5, 0.0],
        }),
        // §12.5.6.6's two: a rectangle a person drew, and what they typed in it (ADR 0238).
        Command::Edit(Edit::FreeText {
            from: (12.0, 34.0),
            to: (56.0, 78.0),
            colour: [0.7, 0.1, 0.1],
        }),
        Command::Edit(Edit::SetFreeText {
            annotation: ObjectId::new(19, 0),
            text: "Reviewed".to_owned(),
        }),
        // §12.5.6.4's note, retyped in its window (ADR 1726).
        Command::Edit(Edit::SetNoteText {
            annotation: ObjectId::new(20, 0),
            text: "Seen".to_owned(),
        }),
        // §12.5.6.4's note placed, Table 172's reply and §12.5.6.3's state (ADR 8069).
        Command::Edit(Edit::Note {
            at: (90.0, 120.0),
            text: "Check this".to_owned(),
        }),
        Command::Edit(Edit::Reply {
            to: ObjectId::new(21, 0),
            text: "ok".to_owned(),
        }),
        Command::Edit(Edit::State {
            to: ObjectId::new(21, 0),
            state: pdf_model::view::CommentState::NothingIndicated,
        }),
        // An annotation deleted and moved (ADRs 8125, 8126).
        Command::Edit(Edit::Delete {
            annotation: ObjectId::new(21, 0),
        }),
        Command::Edit(Edit::Move {
            annotation: ObjectId::new(21, 0),
            from: (10.0, 20.0),
            to: (-3.5, 40.25),
        }),
        // An annotation resized (ADR 8166).
        Command::Edit(Edit::Resize {
            annotation: ObjectId::new(21, 0),
            from: (5.0, 6.0),
            to: (70.5, -8.25),
        }),
        // §7.11.4's file in both of §7.11.4.1's homes, and out again: the bytes cross whole
        // (ADR 0814).
        Command::Edit(Edit::Attach {
            bytes: b"a,b,c\n".to_vec().into(),
            name: "data.csv".to_owned(),
            description: Some("last quarter".to_owned()),
            mime: Some("text/csv".to_owned()),
            home: AttachHome::Document,
        }),
        Command::Edit(Edit::Attach {
            bytes: Vec::new().into(),
            name: "empty".to_owned(),
            description: None,
            mime: None,
            home: AttachHome::Page { at: (12.5, 34.0) },
        }),
        Command::Edit(Edit::Detach {
            name: "data.csv".to_owned(),
        }),
        Command::Undo,
        Command::BackTo(viewer_core::Moment { edits: 7, acts: 1 }),
        Command::TakeOut(viewer_core::Moment { edits: 3, acts: 0 }),
        Command::ShowChange(viewer_core::Moment { edits: 2, acts: 4 }),
        Command::ShowComment {
            annotation: ObjectId::new(7, 0),
            page: 4999,
        },
        Command::AsSigned(Some(2)),
        Command::AsSigned(None),
        Command::DrawPale(vec![ObjectId::new(7, 0), ObjectId::new(8, 1)]),
        Command::Edit(Edit::Comments {
            annotations: vec![ObjectId::new(7, 0)],
            deed: viewer_core::CommentDeed::Colour([0.0, 0.5, 1.0]),
        }),
        Command::Edit(Edit::Comments {
            annotations: vec![ObjectId::new(7, 0), ObjectId::new(8, 1)],
            deed: viewer_core::CommentDeed::State(pdf_model::view::CommentState::Completed),
        }),
        Command::Edit(Edit::Comments {
            annotations: Vec::new(),
            deed: viewer_core::CommentDeed::Delete,
        }),
        Command::Edit(Edit::Redact {
            at: viewer_core::Marking::Selected,
            fill: pdf_model::view::MarkFill::Black,
        }),
        Command::Edit(Edit::Redact {
            at: viewer_core::Marking::Area {
                from: (1.0, 2.0),
                to: (30.5, 40.0),
            },
            fill: pdf_model::view::MarkFill::White,
        }),
        Command::Edit(Edit::Redact {
            at: viewer_core::Marking::Places {
                words: "Miller".to_owned(),
                places: [viewer_core::Place {
                    page: 12,
                    quads: vec![[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]],
                }]
                .into(),
            },
            fill: pdf_model::view::MarkFill::Grey,
        }),
        Command::Edit(Edit::DiscardRedactions),
        Command::Edit(Edit::Pages {
            which: viewer_core::WhichPages::InFront,
            work: viewer_core::PageWork::Turn(viewer_core::ViewTurn::ThreeQuarters),
        }),
        Command::Edit(Edit::Pages {
            which: viewer_core::WhichPages::These(vec![0, 7, 1000]),
            work: viewer_core::PageWork::Before(12),
        }),
        Command::Edit(Edit::Pages {
            which: viewer_core::WhichPages::These(vec![3]),
            work: viewer_core::PageWork::CopyBefore(4),
        }),
        Command::Edit(Edit::Pages {
            which: viewer_core::WhichPages::These(Vec::new()),
            work: viewer_core::PageWork::Duplicate,
        }),
        Command::Select(Selection::Between {
            from: (1.5, 2.0),
            to: (30.0, 4.0),
        }),
        Command::Redo,
        Command::Extract {
            name: "attachment.txt".to_owned(),
        },
        Command::Save,
        Command::SaveRevocation,
        // ISO 19005's conversion, asked of the worker's policy (ADR 4444).
        Command::Archive(viewer_core::Archiving {
            target: pdf_archive::Target::parse("4f").expect("a target"),
            profile: "at-least-a-scan".to_owned(),
        }),
        // Both of the save-a-copy question's answers (ADR 4331).
        Command::SaveFreshCopy {
            document: DocumentId(3),
            protection: viewer_core::CopyProtection::Carried,
        },
        // The host's word that a save's bytes are on disk (ADR 8415).
        Command::Written {
            document: DocumentId(3),
            save: viewer_core::SaveNumber::new(0x0102_0304_0506_0708),
        },
        // Where among the edits made again the last save was (ADR 9937).
        Command::OnDisk {
            document: DocumentId(3),
        },
        // A document open again in the worker that replaces a dead one (ADR 9939).
        Command::Reopened {
            document: DocumentId(3),
            presented: true,
            scripts: None,
        },
        Command::Reopened {
            document: DocumentId(3),
            presented: false,
            scripts: Some(true),
        },
        Command::SaveFreshCopy {
            document: DocumentId(3),
            protection: viewer_core::CopyProtection::Revision6 {
                user_password: "reader".to_owned().into(),
                owner_password: "keeper".to_owned().into(),
            },
        },
        // What the document says about itself, asked for rather than done by the open
        // (ADR 1044).
        Command::Report,
        Command::Select(Selection::All),
        Command::Select(Selection::None),
        // Annex O's `search` and a find bar's *next*: all three steps and both directions,
        // because a confined host has to be able to drive a search exactly as an unconfined one
        // does (ADR 0250).
        Command::Find(Find::Start {
            needle: "transparency group".to_owned(),
            direction: FindDirection::Forward,
        }),
        Command::Find(Find::Start {
            needle: String::new(),
            direction: FindDirection::Backward,
        }),
        Command::Find(Find::Continue),
        Command::Find(Find::Stop),
        Command::Find(Find::Show {
            page: 7,
            range: (12, 18),
        }),
        Command::Focused(FocusMove::Next),
        Command::Focused(FocusMove::Previous),
        Command::Focused(FocusMove::None),
        Command::CommitField {
            field: "Lines.Price".into(),
            by: viewer_core::Committing::Unstated,
        },
        Command::CommitField {
            field: "Lines.Price".into(),
            by: viewer_core::Committing::Enter,
        },
        Command::OpeningList {
            field: "Lines.Choice".into(),
        },
        Command::OpenedList {
            field: "Lines.Choice".into(),
        },
        Command::CancelField {
            field: "Lines.Price".into(),
        },
        Command::Presented,
        // RFC 0008 section 6.3's level at the one value that crosses, and the ask's answer
        // (ADR 1616).
        Command::Scripts(viewer_core::Scripting::Off),
        // What a page past `MAX_PIXELS` is, both ways (ADR 1944).
        Command::Oversize(viewer_core::Oversize::Refused),
        Command::Oversize(viewer_core::Oversize::Listed),
        Command::AnswerScripts {
            document: DocumentId(4),
            proceed: true,
        },
        // A script's question answered each of the three ways (ADR 1628).
        Command::AnswerScript {
            document: DocumentId(4),
            answer: viewer_core::ScriptAnswer::Pressed(viewer_core::AlertButton::Yes),
        },
        Command::AnswerScript {
            document: DocumentId(4),
            answer: viewer_core::ScriptAnswer::Typed(Some("Ada".to_owned())),
        },
        Command::AnswerScript {
            document: DocumentId(4),
            answer: viewer_core::ScriptAnswer::Typed(None),
        },
        Command::AnswerScript {
            document: DocumentId(4),
            answer: viewer_core::ScriptAnswer::Unanswerable,
        },
        // §12.7.8's answer to a submission and to a fetched import, in each format byte
        // (ADR 2076).
        Command::Respond {
            document: DocumentId(2),
            answers: Answered::Submission,
            source: "http://127.0.0.1:8080/submit".to_owned(),
            format: DataFormat::Fdf,
            bytes: b"%FDF-1.2".to_vec(),
        },
        Command::Respond {
            document: DocumentId(3),
            answers: Answered::Import,
            source: "https://example.org/values.xfdf".to_owned(),
            format: DataFormat::Xfdf,
            bytes: Vec::new(),
        },
        Command::Respond {
            document: DocumentId(4),
            answers: Answered::Submission,
            source: String::new(),
            format: DataFormat::Other,
            bytes: b"<p>thanks</p>".to_vec(),
        },
        // An answer and the question it is to, about the document it names and about none that the
        // number alone could tell (ADR 9837).
        Command::Answer {
            document: DocumentId(5),
            proceed: true,
        }
        .in_answer_to(viewer_core::QuestionNumber::new(u64::MAX)),
        Command::SupplyFor {
            document: DocumentId(5),
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        }
        .in_answer_to(viewer_core::QuestionNumber::new(3)),
        // A submission's end with no form data to import (ADR 2764).
        Command::Unanswered {
            document: DocumentId(5),
        },
        // §12.8.3.4.4's fetched policy copy, under a stated digest with a named specification
        // and under no particular copy with an empty body (ADR 2624).
        Command::PolicyCopy {
            document: DocumentId(6),
            policy: pdf_signature::policy::PublishedPolicy {
                identifier: "2.16.724.1.3.1.1.2.1.9".to_owned(),
                url: "https://sede.060.gob.es/politica_de_firma_anexo_1.pdf".to_owned(),
                commitment: pdf_signature::policy::Commitment::Stated {
                    digest: pdf_signature::cms::Digest::Sha256,
                    value: vec![0x5a; 32],
                },
                specification: Some(pdf_signature::policy::Specification::Uri(
                    "http://127.0.0.1/spec".to_owned(),
                )),
            },
            copy: b"<SignaturePolicy/>".to_vec(),
        },
        Command::PolicyCopy {
            document: DocumentId(6),
            policy: pdf_signature::policy::PublishedPolicy {
                identifier: "1.2.4".to_owned(),
                url: "http://127.0.0.1/q.pdf".to_owned(),
                commitment: pdf_signature::policy::Commitment::NotKnown,
                specification: None,
            },
            copy: Vec::new(),
        },
        // A fetched CRL handed back under the location it came from (ADR 4201).
        Command::RevocationMaterial {
            document: DocumentId(6),
            url: "http://crl.example.test/root.crl".to_owned(),
            material: vec![0x30, 0x03, 0x02, 0x01, 0x00],
        },
        // What a draw of a page the window drew from its marks declined, and a draw that
        // declined nothing (ADR 2290).
        Command::Declined {
            document: DocumentId(5),
            page: 3,
            declined: vec![viewer_core::Declined {
                condition: "two of its edges cross along a common line".to_owned(),
                sentence: "a mark of 3 pieces, 4×5 pixels from (6, 7), was drawn at the \
                           library's sixteenths"
                    .to_owned(),
            }],
        },
        Command::Declined {
            document: DocumentId(5),
            page: 0,
            declined: Vec::new(),
        },
        Command::Activate(ObjectId::new(12, 1)),
        Command::SetGroup {
            group: ObjectId::new(3, 0),
            on: true,
        },
        Command::Pointer {
            at: (4.0, 5.0),
            action: PointerAction::Released,
        },
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: None,
        },
        // §12.6.4.4's Table 204 `/F`: the other purpose, in both of its answers, because a
        // purpose is a number on this wire and a second one is where an encoding drifts.
        Command::Supply {
            purpose: Purpose::TargetRoot,
            bytes: Some(b"%PDF-1.7".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::TargetRoot,
            bytes: None,
        },
        // §12.6.4.3's Table 203 `/F`: the third purpose, on the same argument.
        Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: Some(b"%PDF-2.0".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::RemoteDocument,
            bytes: None,
        },
        // §12.7.8's Table 253 `/F` and §12.6.4.7's Table 209 `/F`: the fourth and fifth, on
        // the same argument (ADR 1239).
        Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(b"%PDF-1.4".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: None,
        },
        Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: Some(b"%PDF-1.3".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::ThreadDocument,
            bytes: None,
        },
        // §12.6.4.6's Table 207 `/F`: the sixth, whose bytes may not be a PDF (ADR 1358).
        Command::Supply {
            purpose: Purpose::LaunchDocument,
            bytes: Some(b"#!/bin/sh".to_vec()),
        },
        Command::Supply {
            purpose: Purpose::LaunchDocument,
            bytes: None,
        },
        // A file supplied to the document that asked, by name, in both of its answers (ADR 9742).
        Command::SupplyFor {
            document: DocumentId(4),
            purpose: Purpose::ImportData,
            bytes: Some(b"%FDF-1.2".to_vec()),
        },
        Command::SupplyFor {
            document: DocumentId(5),
            purpose: Purpose::NamedPage,
            bytes: None,
        },
        // §10.8.3's simulation, in both of its answers: one bit, and a bit is where an
        // encoding that wrote the wrong byte would look like the other answer.
        Command::Separations(true),
        Command::Separations(false),
        // §14.11.2.2's guidelines, in both answers, for the bit's reason above (ADR 2440).
        Command::Guidelines(true),
        Command::Guidelines(false),
        // The reader's arrangement for a document that states none (ADR 11241).
        Command::LayoutWhereUnstated(pdf_model::viewer_preferences::PageLayout::TwoColumnRight),
        // The substitute for a null `/Font` entry, in both answers, for the bit's reason (ADR 2612).
        Command::NullFontSubstitute(true),
        Command::NullFontSubstitute(false),
        Command::PlaysHere(true),
        Command::PlaysHere(false),
        Command::ShowsVideoHere(true),
        Command::ShowsVideoHere(false),
        // What a clip's window of its own can be (ADR 3587).
        Command::OpensMediaWindows(pdf_model::media::Screens {
            windows: true,
            placed: false,
            monitors: [true, false, true, false, true, true, true],
        }),
        Command::OpensMediaWindows(pdf_model::media::Screens::default()),
        // Table 294's `/W` 3 background, and its end (ADR 3407).
        Command::PlayingIn {
            document: DocumentId(4),
            screen: Some(viewer_core::Screen {
                annotation: ObjectId::new(12, 1),
                background: pdf_model::media::Background {
                    colour: [0.25, 0.5, 1.0],
                    opacity: 0.75,
                },
            }),
        },
        Command::PlayingIn {
            document: DocumentId(4),
            screen: None,
        },
        // A clip associated with an annotation taken and left (ADR 3889).
        Command::InHand {
            document: DocumentId(4),
            annotation: ObjectId::new(13, 2),
            in_hand: true,
        },
        Command::InHand {
            document: DocumentId(4),
            annotation: ObjectId::new(13, 2),
            in_hand: false,
        },
        Command::Beside(None),
        Command::Beside(Some(DocumentId(9))),
        Command::OpensElsewhere(DocumentId(9)),
        Command::ReachedBy {
            id: DocumentId(9),
            link: Box::new(pdf_model::action::RemoteGoTo {
                file: pdf_model::action::TargetRoot::File("other.pdf".to_owned()),
                destination: pdf_syntax::Object::Array(
                    vec![
                        pdf_syntax::Object::Integer(3),
                        pdf_syntax::Object::Name(Name::new(b"XYZ".to_vec())),
                        pdf_syntax::Object::Null,
                        pdf_syntax::Object::Real(70.5),
                    ]
                    .into(),
                ),
                structure_destination: None,
                structure_view: None,
                new_window: Some(true),
                act: pdf_model::action::RemoteAct::GoTo,
            }),
        },
        // §8.11.4.4's answers about the reader, in both the shapes that differ on the wire:
        // three lists of names with a language, and the empty answer whose language is
        // *unstated* rather than empty (§14.9.2.2 gives the empty tag its own meaning).
        Command::Audience(pdf_model::optional_content::Audience {
            reader: pdf_model::optional_content::Reader {
                individual: vec!["Alice".to_owned(), "A. Smith".to_owned()],
                title: vec!["Reviewer".to_owned()],
                organisation: vec!["Acme".to_owned()],
            },
            language: Some("es-MX".to_owned()),
        }),
        Command::Audience(pdf_model::optional_content::Audience::NONE),
        // Table 166's `/M`, in the three shapes that differ on the wire: a date with a zone,
        // one whose zone is *unstated* rather than UT (§7.9.4 keeps those apart), and the
        // host that has said nothing at all.
        Command::Clock(Some(pdf_syntax::Date {
            year: 2026,
            month: 9,
            day: 21,
            hour: 14,
            minute: 5,
            second: 30,
            offset: Some(-330),
        })),
        Command::Clock(Some(pdf_syntax::Date {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            offset: None,
        })),
        Command::Clock(None),
        // Table 172's `/T`: a name, and the host that has stated none (ADR 4175).
        Command::Author(Some("Zoë Reader".to_owned())),
        Command::Author(None),
        // ISO 14289-1 section 7.2's language for what the reader types, and none (ADR 4957).
        Command::TypingLanguage(
            pdf_model::view::LanguageTag::stated("de-AT").expect("a language tag"),
        ),
        Command::TypingLanguage(None),
        Command::Recipient(None),
    ];
    for command in &commands {
        let encoded = encode_command(command).unwrap();
        let read = decode_command(&encoded).unwrap();
        assert_eq!(
            format!("{read:?}"),
            format!("{command:?}"),
            "a command changed on the way through"
        );
    }
}

/// A typing language that is not a BCP 47 tag's shape is refused on the way in rather than handed
/// to a save as the reader's language (ISO 32000-2 §14.9.2.2, ADR 4957).
#[test]
fn a_typing_language_of_the_wrong_shape_is_refused() {
    let command = Command::TypingLanguage(
        pdf_model::view::LanguageTag::stated("de-AT").expect("a language tag"),
    );
    let mut encoded = encode_command(&command).unwrap();
    let at = encoded
        .windows(5)
        .position(|window| window == b"de-AT")
        .expect("the tag is on the wire");
    encoded[at + 2] = b' ';
    assert!(matches!(
        decode_command(&encoded),
        Err(ProtocolError::Unbuildable {
            what: "the typing language",
            ..
        })
    ));
}

/// A document open on disk crosses as its length and a descriptor, and decodes to the same
/// file — or refuses by name where the descriptor did not come (ADR 0812).
///
/// The encoder writes no byte of the document, the descriptor is what [`command_descriptor`]
/// hands the transport, and a decoder given one holds the same open file at the same length;
/// given none, it names the field rather than answering with an empty document.
#[test]
#[cfg(unix)]
fn a_document_on_disk_crosses_as_a_descriptor_and_its_length() {
    let directory =
        std::env::temp_dir().join(format!("viewer-confined-wire-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("on-disk.pdf");
    let content = b"%PDF-2.0\n% a document on disk, not a byte of which crosses\n";
    std::fs::write(&path, content).unwrap();

    let on_disk = pdf_syntax::FileBytes::on_disk(&path).unwrap();
    let command = Command::Open {
        id: DocumentId(11),
        bytes: on_disk,
        password: None,
        fragment: Some("page=2".to_owned()),
    };
    let encoded = encode_command(&command).unwrap();
    assert!(
        encoded.len() < content.len(),
        "the document's bytes were written into the frame: {} bytes",
        encoded.len()
    );
    assert!(command_descriptor(&command).is_some());
    assert!(
        command_descriptor(&Command::Tick { millis: 1 }).is_none(),
        "only an open on disk has a descriptor"
    );

    // Without the descriptor: refused by name.
    assert_eq!(
        decode_command(&encoded).unwrap_err(),
        ProtocolError::NoDescriptor {
            what: "a document on disk"
        }
    );

    // Duplicate the exact descriptor selected by the sender, as SCM_RIGHTS does.
    let duplicate = command_descriptor(&command)
        .unwrap()
        .try_clone_to_owned()
        .unwrap();
    let mut descriptors = vec![duplicate];
    let decoded = decode_command_holding(&encoded, &mut descriptors).unwrap();
    assert!(descriptors.is_empty(), "the descriptor was claimed");
    let Command::Open {
        id,
        bytes,
        fragment,
        ..
    } = decoded
    else {
        panic!("an Open decoded as something else");
    };
    assert_eq!(id, DocumentId(11));
    assert_eq!(fragment.as_deref(), Some("page=2"));
    assert!(bytes.is_on_disk());
    assert_eq!(bytes.len(), content.len());
    assert_eq!(bytes.whole().unwrap(), content);

    // Bytes in memory still cross as bytes, and claim no descriptor.
    let in_memory = Command::Open {
        id: DocumentId(12),
        bytes: content.to_vec().into(),
        password: None,
        fragment: None,
    };
    assert!(command_descriptor(&in_memory).is_none());
    let encoded = encode_command(&in_memory).unwrap();
    let mut unclaimed = vec![std::os::fd::OwnedFd::from(
        std::fs::File::open(&path).unwrap(),
    )];
    let decoded = decode_command_holding(&encoded, &mut unclaimed).unwrap();
    assert_eq!(unclaimed.len(), 1, "a descriptor beside bytes is nobody's");
    let Command::Open { bytes, .. } = decoded else {
        panic!("an Open decoded as something else");
    };
    assert!(!bytes.is_on_disk());
    assert_eq!(bytes.whole().unwrap(), content);
    std::fs::remove_dir_all(&directory).unwrap();
}

/// §7.6.4.1's password crosses whole, which the comparison above can no longer see.
///
/// `Command`'s `Debug` compares every field of every variant, and a `viewer_core::Secret`
/// prints how many characters it holds and not which (ADR 0545) — the property that keeps it
/// out of a launch log. That is exactly the property that would let a transport corrupt a
/// password into another of the same length with the test above still green, so the one field
/// the general check went blind to gets its own.
#[test]
fn a_password_crosses_the_transport_unchanged() {
    let command = Command::Open {
        id: DocumentId(7),
        bytes: b"%PDF-2.0".to_vec().into(),
        password: Some("m\u{fc}hsam gew\u{e4}hlt".to_owned().into()),
        fragment: None,
    };
    let read = decode_command(&encode_command(&command).unwrap()).unwrap();
    let Command::Open { password, .. } = read else {
        panic!("an Open decoded as something else");
    };
    assert_eq!(
        password.as_ref().map(viewer_core::Secret::reveal),
        Some("m\u{fc}hsam gew\u{e4}hlt"),
        "the password changed on the way through"
    );
}

/// §7.6.5.1's certificate and key cross whole, both halves, and none crosses as none (ADR 2822).
///
/// For [`a_password_crosses_the_transport_unchanged`]'s reason: a `RecipientSecret` prints two
/// lengths and no byte, so the general comparison could not see a key altered on the wire.
#[test]
fn a_recipient_key_crosses_the_transport_unchanged() {
    let command = Command::Recipient(Some(viewer_core::RecipientSecret::new(
        vec![0x30, 0x03, 0x02, 0x01, 0x05],
        vec![0x30, 0x02, 0x04, 0x00, 0xA5],
    )));
    let read = decode_command(&encode_command(&command).unwrap()).unwrap();
    let Command::Recipient(Some(key)) = read else {
        panic!("a Recipient decoded as something else, or lost its key");
    };
    assert_eq!(key.certificate(), [0x30, 0x03, 0x02, 0x01, 0x05]);
    assert_eq!(key.reveal_key(), [0x30, 0x02, 0x04, 0x00, 0xA5]);
    let none = decode_command(&encode_command(&Command::Recipient(None)).unwrap()).unwrap();
    assert!(matches!(none, Command::Recipient(None)), "{none:?}");
}

/// An answer inside an answer is refused where it is read: a frame of nothing but question numbers
/// would otherwise be one call of the reader for each (ADR 9837).
#[test]
fn an_answer_inside_an_answer_is_refused() {
    let number = viewer_core::QuestionNumber::new(4);
    let nested = Command::Undo.in_answer_to(number).in_answer_to(number);
    let read = decode_command(&encode_command(&nested).unwrap());
    assert!(
        matches!(read, Err(ProtocolError::Unrecognised { .. })),
        "{read:?}"
    );
}
