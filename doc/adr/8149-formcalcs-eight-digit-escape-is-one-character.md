# 8149 — FormCalc's eight-digit escape is one character

Session 2993. Status: **accepted**. Finding 2480-F06. Context: XFA 3.3 pages 1054–1055 (productions 2, 7 and 8),
`crates/pdf-formcalc/src/lex.rs`.

## What was wrong

`\U0001F600` was read as the four-digit escape `\U0001` followed by the text `F600`: the string a script wrote became
another one, and nothing said so. The reason given was that production 2's set stops at U+FFFD, so the eight-digit form
names a character outside it.

## Reading

Production 7 defines `EscapedCharacter` as a doubled quote, `\U` and four hexadecimal digits, or `\U` and eight. Page
1054 scans the source "repeatedly taking the longest possible sequence of characters as the next input element", so
where eight hexadecimal digits follow `\U` the escape is all eight. Production 2 bounds the characters a source is
written in; production 8 offers `EscapedCharacter` beside `Character`, as the way to write what a source character
cannot carry, and the prose calls the escape a way to express "any Unicode character". The escape's value is therefore
the character it names, outside the Basic Multilingual Plane included. Splitting it is a reading the text does not
offer.

## Decision

- `\U` followed by eight hexadecimal digits is one escape. A value past U+10FFFF names no character and is refused as
  `LexError::NoCharacter`. A surrogate keeps the four-digit form's treatment, the replacement character.
- `\U` followed by four to seven digits is the four-digit escape and the rest is text.
- `\u`, the spelling page 1055's prose gives ("\u followed by four hexadecimal digits", six characters), is always four
  digits: production 7 spells only `\U` with eight.

## Test

`chapter_25.rs`'s `an_eight_digit_escape_is_one_character`.
