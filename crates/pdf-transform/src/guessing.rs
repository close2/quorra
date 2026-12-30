//! How long somebody would need to guess a password, said as a time (ADR 11372).
//!
//! **What is reckoned.** The number of guesses that somebody makes who knows how people choose
//! passwords: the favourites first, then words, names, years, dates, rows of keys and repeats, with
//! capitals and with figures in place of letters, and only then letter by letter. The password is cut
//! into such pieces in the way that takes the fewest guesses, so the answer is a floor: nobody is told
//! that a password is better than it is, and a random one may be told that it is worse.
//!
//! **What is assumed.** [`GUESSES_A_SECOND`], and that half of the guesses are made before the right
//! one. No list of words is carried: a run of letters that could be a word is taken for one out of
//! `WORDS`. The program holds a hundred favourites and nothing is read or built at start.

/// How many passwords are tried in a second: a million, which is an assumption and not a
/// measurement of anybody's machines.
///
/// One guess is one run of ISO 32000-2 §7.6.4.3.4's Algorithm 2.B, which this program does in about
/// two thousandths of a second on one processor core. So the assumption is somebody who has two
/// thousand such cores, or the graphics cards that do as much.
pub const GUESSES_A_SECOND: f64 = 1e6;

/// How many words somebody who guesses goes through, names and the words of several languages among
/// them.
const WORDS: f64 = 200_000.0;

/// Past this many characters no guess is reckoned: the standard reads 127 bytes of a password.
const MOST_CHARACTERS: usize = 127;

/// No word, row of keys or day is longer than this; it keeps the reckoning of a long password, which is
/// made at every key, short.
const MOST_IN_A_PIECE: usize = 40;

/// The passwords people choose most, in small letters, the commonest first.
const FAVOURITES: &str = "123456 password 123456789 12345678 qwerty 12345 secret 1234567 111111 \
    123123 abc123 password1 1234567890 000000 iloveyou 1234 qwerty123 1q2w3e4r admin letmein \
    welcome monkey dragon sunshine princess football baseball master shadow superman batman \
    trustno1 hello freedom whatever michael jennifer jordan hunter killer soccer hockey ranger \
    daniel andrew thomas robert charlie george maggie pepper ginger summer winter spring autumn \
    cheese cookie computer internet starwars passw0rd login test guest access flower love lovely \
    ashley nicole jessica passwort hallo schatz geheim sommer berlin passwort1 hallo123 \
    motdepasse azerty bonjour soleil doudou chouchou contrasena hola teamo amor ciao juventus \
    senha matrix mustang phoenix silver orange purple banana chocolate zaq12wsx asdfgh qazwsx \
    qwertz changeme default 654321 666666 777777 888888 121212 112233 1111 0000 pdf adobe";

/// The rows of a keyboard, whose keys are pressed one after the other.
const ROWS: [&str; 6] = [
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm",
    "qwertzuiop",
    "azertyuiop",
    "1234567890",
];

/// The guesses `password` takes, as a power of two: a floor.
#[must_use]
pub fn bits(password: &str) -> f64 {
    let characters: Vec<char> = password.chars().take(MOST_CHARACTERS).collect();
    fewest(&characters, true)
}

/// The fewest guesses for `characters` cut into pieces; `repeats` where a piece may be a repeated
/// one, whose unit is reckoned without looking for repeats in it again.
fn fewest(characters: &[char], repeats: bool) -> f64 {
    let mut best = vec![0.0_f64];
    for end in 1..=characters.len() {
        let mut least = f64::INFINITY;
        for (start, before) in best.iter().enumerate() {
            let Some(piece) = characters.get(start..end) else {
                continue;
            };
            least = least.min(before + of_a_piece(piece, repeats));
        }
        best.push(least);
    }
    best.last().copied().unwrap_or(0.0)
}

/// The guesses one piece takes, by the cheapest thing it could be.
fn of_a_piece(piece: &[char], repeats: bool) -> f64 {
    if let [one] = piece {
        return of_a_character(*one);
    }
    let mut least = f64::INFINITY;
    if piece.len() <= MOST_IN_A_PIECE {
        let plain: String = piece.iter().map(|letter| unmasked(*letter)).collect();
        least = [
            favourite(piece, &plain),
            row(piece),
            word(piece, &plain),
            day(piece),
        ]
        .into_iter()
        .flatten()
        .fold(least, f64::min);
    }
    if repeats {
        // The shortest unit is the cheapest: a longer one holds it more than once.
        let length = piece.len();
        let again = (1..=length / 2)
            .filter(|unit| length.is_multiple_of(*unit))
            .find_map(|unit| {
                let first = piece.get(..unit)?;
                piece
                    .chunks(unit)
                    .all(|other| other == first)
                    .then(|| fewest(first, false) + counted(length.checked_div(unit).unwrap_or(1)))
            });
        least = least.min(again.unwrap_or(f64::INFINITY));
    }
    least
}

/// `many` as a power of two.
fn counted(many: usize) -> f64 {
    f64::from(u32::try_from(many).unwrap_or(u32::MAX)).log2()
}

/// One character, out of those of its kind.
fn of_a_character(character: char) -> f64 {
    let kind: f64 = match character {
        '0'..='9' => 10.0,
        'a'..='z' | 'A'..='Z' => 26.0,
        ' '..='~' => 33.0,
        // A letter of one other alphabet, small or large.
        _ => 60.0,
    };
    kind.log2()
}

/// The small letter somebody wrote as `letter`: `P@ssw0rd` is no new password.
fn unmasked(letter: char) -> char {
    match letter {
        '0' => 'o',
        '1' | '!' => 'i',
        '3' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        '7' => 't',
        _ => letter.to_lowercase().next().unwrap_or(letter),
    }
}

/// What the ways of writing a word add: which letters are large, and which are figures.
fn written(piece: &[char]) -> f64 {
    let large = piece.iter().filter(|letter| letter.is_uppercase()).count();
    let first = piece.first().is_some_and(|letter| letter.is_uppercase());
    let capitals = match large {
        0 => 0.0,
        1 if first => 1.0,
        all if all == piece.len() => 1.0,
        some => counted(piece.len()) * f64::from(u32::try_from(some.min(4)).unwrap_or(4)),
    };
    let masked = piece.iter().any(|letter| !letter.is_alphabetic());
    capitals + if masked { 2.0 } else { 0.0 }
}

/// A favourite, by its place in the list.
fn favourite(piece: &[char], plain: &str) -> Option<f64> {
    let small: String = piece
        .iter()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let mut listed = FAVOURITES.split_ascii_whitespace();
    let at = listed.position(|known| known == small || known == plain)?;
    let as_it_is = piece.iter().collect::<String>() == small;
    Some(
        counted(at.saturating_add(2))
            + if as_it_is {
                0.0
            } else {
                written(piece).max(1.0)
            },
    )
}

/// Three or more keys of a row, or signs that follow each other as `abc` and `987` do.
fn row(piece: &[char]) -> Option<f64> {
    if piece.len() < 3 {
        return None;
    }
    let small: String = piece
        .iter()
        .flat_map(|letter| letter.to_lowercase())
        .collect();
    let backwards: String = small.chars().rev().collect();
    let keys = ROWS
        .iter()
        .any(|keys| keys.contains(&small) || keys.contains(&backwards));
    let follows = |step: i64| {
        piece.array_windows().all(|[one, next]| {
            i64::from(u32::from(*next)).saturating_sub(i64::from(u32::from(*one))) == step
        })
    };
    // Where it begins, which way it goes and how long it is.
    (keys || follows(1) || follows(-1)).then(|| 6.5 + counted(piece.len()))
}

/// A run of letters that could be a word. A word of eight letters is one of [`WORDS`]; each letter
/// more, as of a long word or of two put together, adds what a letter of a language's text does.
fn word(piece: &[char], plain: &str) -> Option<f64> {
    let could_be = piece.len() >= 3 && plain.chars().all(char::is_alphabetic) && is_sayable(plain);
    could_be.then(|| {
        let further = piece.len().saturating_sub(8);
        WORDS.log2() + 2.0 * f64::from(u32::try_from(further).unwrap_or(0)) + written(piece)
    })
}

/// Whether somebody could say `plain`, as far as one sees without a list of words: it has a vowel,
/// no long run without one, and no letter that hardly ever stands before another consonant doing so.
fn is_sayable(plain: &str) -> bool {
    let is_vowel = |letter: char| !letter.is_ascii() || "aeiouy".contains(letter);
    let mut without = 0_usize;
    let mut longest = 0_usize;
    let mut before = ' ';
    for letter in plain.chars() {
        without = if is_vowel(letter) {
            0
        } else {
            without.saturating_add(1)
        };
        longest = longest.max(without);
        let rare = match before {
            'q' => letter != 'u',
            'j' | 'v' => !is_vowel(letter) && !"rlv".contains(letter),
            'x' => !is_vowel(letter) && !"ptch".contains(letter),
            _ => false,
        };
        if rare {
            return false;
        }
        before = letter;
    }
    // Five are in `Angstschweiss` and hardly anywhere else.
    longest < plain.chars().count() && longest <= 5
}

/// A year of the last or this century, or a day of one, in figures with or without signs between.
fn day(piece: &[char]) -> Option<f64> {
    let figures: Vec<u32> = piece.iter().filter_map(|sign| sign.to_digit(10)).collect();
    let between = piece.len().saturating_sub(figures.len());
    let only = piece
        .iter()
        .all(|sign| sign.is_ascii_digit() || ".-/ ".contains(*sign));
    if !only || between > 2 {
        return None;
    }
    let number = |of: &[u32]| {
        of.iter().fold(0_u32, |sum, figure| {
            sum.saturating_mul(10).saturating_add(*figure)
        })
    };
    let is_year = |of: &[u32]| (1900..2100).contains(&number(of));
    let is_day = |one: &[u32], other: &[u32]| {
        let (one, other) = (number(one), number(other));
        one.min(other) >= 1 && one.min(other) <= 12 && one.max(other) <= 31
    };
    let signs = if between == 0 { 0.0 } else { 2.0 };
    let part = |from: usize, to: usize| figures.get(from..to).unwrap_or_default();
    match figures.len() {
        4 if between == 0 && is_year(&figures) => Some(200_f64.log2()),
        6 if is_day(part(0, 2), part(2, 4)) || is_day(part(2, 4), part(4, 6)) => {
            Some((366.0_f64 * 100.0).log2() + signs)
        }
        8 if (is_day(part(0, 2), part(2, 4)) && is_year(part(4, 8)))
            || (is_year(part(0, 4)) && is_day(part(4, 6), part(6, 8))) =>
        {
            Some((366.0_f64 * 200.0).log2() + signs)
        }
        _ => None,
    }
}

/// How long guessing `password` takes, in the words of the sentence *Guessing it takes …*.
#[must_use]
pub fn time(password: &str) -> String {
    const MINUTE: f64 = 60.0;
    const HOUR: f64 = 60.0 * MINUTE;
    const DAY: f64 = 24.0 * HOUR;
    const YEAR: f64 = 365.25 * DAY;
    // Half of the guesses, on average; as a power, so that a long password does not overflow.
    let seconds = (bits(password) - 1.0 - GUESSES_A_SECOND.log2()).exp2();
    let about = |unit: f64, one: &str, many: &str| {
        let count = (seconds / unit).round().max(1.0);
        if count < 2.0 {
            format!("about {one}")
        } else {
            format!("about {count:.0} {many}")
        }
    };
    match seconds {
        few if few < 1.0 => "less than a second".to_owned(),
        few if few < MINUTE => about(1.0, "a second", "seconds"),
        few if few < HOUR => about(MINUTE, "a minute", "minutes"),
        few if few < 2.0 * DAY => about(HOUR, "an hour", "hours"),
        few if few < 60.0 * DAY => about(DAY, "a day", "days"),
        few if few < 2.0 * YEAR => about(YEAR / 12.0, "a month", "months"),
        few if few < 1000.0 * YEAR => about(YEAR, "a year", "years"),
        _ => "more than a thousand years".to_owned(),
    }
}

/// The strength of `password`, as a person reads it where they chose one.
#[must_use]
pub fn sentence(password: &str) -> String {
    let long_enough = bits(password) >= LONG_ENOUGH;
    format!(
        "Somebody with very many computers guesses it in {}.{}",
        time(password),
        if long_enough {
            ""
        } else {
            " Four or five words that do not belong together are better."
        }
    )
}

/// From here on guessing takes some ten years, and no advice is given: 2 to the 49th.
const LONG_ENOUGH: f64 = 49.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// What people choose falls at once, however it is dressed up.
    #[test]
    fn what_everybody_chooses_is_guessed_at_once() {
        for weak in [
            "1234",
            "password",
            "P@ssw0rd",
            "Password1",
            "qwertz",
            "aaaaaaaaaaaa",
            "abcabcabc",
            "1984",
            "24.12.1999",
            "Summer2024",
            "Lena1998",
        ] {
            assert!(
                time(weak) == "less than a second" || time(weak).contains("second"),
                "{weak}: {}, 2^{}",
                time(weak),
                bits(weak)
            );
        }
    }

    /// A longer password is never told to be worse than its beginning, and one that is drawn by lot
    /// is told to last.
    #[test]
    fn length_counts() {
        let long = "correct horse battery staple";
        let mut last = 0.0;
        for end in 1..=long.len() {
            let now = bits(long.get(..end).expect("ASCII"));
            assert!(now + 9.0 >= last, "{end}: {now} after {last}");
            last = now;
        }
        assert_eq!(time(long), "more than a thousand years");
        assert_eq!(time("k7Qm-x9Lp+2vRw"), "more than a thousand years");
        assert_ne!(time("k7Qm-x9"), "more than a thousand years");
        assert!(bits("Gr\u{fc}\u{df}e aus K\u{f6}ln") > 40.0);
    }

    /// The reckoning, for one password by hand: a word that could be one of two hundred thousand, large
    /// or small at its beginning, and a figure out of ten are four million guesses; half of them at a
    /// million a second take two seconds.
    #[test]
    fn the_reckoning_is_the_one_that_is_stated() {
        let guesses = bits("Lampion9").exp2();
        assert!((guesses - 4e6).abs() < 1.0, "{guesses}");
        assert_eq!(time("Lampion9"), "about 2 seconds");
        assert_eq!(bits(""), 0.0);
    }

    /// A password of the longest kind is reckoned too, and one that says the same thing over and over
    /// is not taken for a long one.
    #[test]
    fn a_long_one_is_no_trouble() {
        let long = "\u{5d0}bc 9.".repeat(100);
        assert!(bits(&long).is_finite());
        let twice = "lampion".repeat(18);
        assert!(time(&twice).contains("second"), "{}", time(&twice));
    }
}
