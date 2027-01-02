use super::*;

use pdf_archive::Level;

const TWO_B: Target = Target::Two(Level::B);

#[test]
fn every_fact_is_read_back_as_it_was_written() {
    let facts = [
        Fact::Lost {
            loss: Loss::EmbeddedFile,
            count: 3,
            pages: vec![1, 12],
        },
        Fact::Lost {
            loss: Loss::Encryption,
            count: 1,
            pages: Vec::new(),
        },
        Fact::Stands {
            site: "signatures/one".to_owned(),
            places: 2,
            pages: vec![4],
            losses: Losses::one(Loss::NameCut).with(Loss::NameRenamed),
            says: "ISO 19005-2 section 6.4: a rule".to_owned(),
        },
        Fact::Admits {
            site: "signatures/one".to_owned(),
            answer: Answer::Lose(Losses::one(Loss::SignatureAssertion)),
        },
        Fact::Admits {
            site: "a/b".to_owned(),
            answer: Answer::PageAtTheEnd,
        },
        Fact::Admits {
            site: "a/b".to_owned(),
            answer: Answer::PictureOfThePage,
        },
        Fact::Admits {
            site: String::new(),
            answer: Answer::PicturesOfAllPages,
        },
    ];
    for fact in facts {
        let line = fact.line();
        assert!(!line.contains('\n'), "{line}");
        assert_eq!(Fact::read(&line), Some(fact), "{line}");
    }
    for no_fact in [
        "",
        "lost",
        "lost\tno such loss\t1\t",
        "stands\ta\tb",
        "PDF/A-2b",
    ] {
        assert_eq!(Fact::read(no_fact), None, "{no_fact}");
    }
}

/// Each loss is said in words of its own, as a sentence or the beginning of one, without the standard's
/// names, and the one for many says how many wherever the count can be more than one.
#[test]
fn every_loss_is_said_in_a_few_words() {
    for loss in Loss::ALL {
        let short = loss.in_short();
        for sentence in [short.stands, short.means] {
            assert!(sentence.ends_with('.'), "{}: {sentence}", loss.word());
        }
        for count in [1, 7] {
            let lost = short.lost(count);
            assert!(!lost.ends_with('.') && !lost.contains('{'), "{lost}");
            assert!(lost.len() < 80, "{lost}");
        }
        let all = format!("{} {} {}", short.stands, short.lost(7), short.means);
        for word in ["ISO", "annotation", "stream", "dictionary", "/", "glyph"] {
            assert!(!all.contains(word), "{}: {word}", loss.word());
        }
    }
}

/// The answers go in the place of what the profile says at their site, for one target too, and into
/// `[profile]`; every shipped profile is read with them, and nothing else of it changes.
#[test]
fn answers_are_written_into_every_shipped_profile() {
    let site = "signatures/no-digital-signature-reference-dictionary-digest-keys".to_owned();
    let site = sites(TWO_B)
        .into_iter()
        .find(|one| one.built_discard == Some(Losses::one(Loss::SignatureAssertion)))
        .map_or(site, |one| one.requirement.to_owned());
    let answers = [
        (
            site.clone(),
            Answer::Lose(Losses::one(Loss::SignatureAssertion)),
        ),
        (String::new(), Answer::PicturesOfAllPages),
    ];
    for shipped in crate::profiles::SHIPPED {
        let text = with_answers(shipped.text, "mine", &answers);
        let read = Configuration::read(&text, TWO_B)
            .unwrap_or_else(|error| panic!("{}: {error}\n{text}", shipped.name));
        assert!(
            read.authorisations(TWO_B).document_as_images,
            "{}",
            shipped.name
        );
        assert_eq!(text.matches(&format!("[site.\"{site}\"")).count(), 1);
        assert!(text.contains("try = [\"discard:signature-assertion\"]"));
        assert!(!text.contains(&format!("name = \"{}\"", shipped.name)));
    }
}
