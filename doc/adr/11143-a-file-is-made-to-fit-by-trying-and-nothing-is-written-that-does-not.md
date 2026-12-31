# 11143 — A file is made to fit by trying, and nothing is written that does not

Status: accepted and built on the command line. Session 3477. Builds `--at-most` of points 5 and 7 of ADR 11056. The window is not built.

## Context

A portal takes 10 MB. ADR 11056 wants the least loss that reaches it. What a loss saves is not known before it is made.

## Decision

1. **`optimize --at-most 10MB`** rewrites in memory and writes the first that fits: without loss; then with the numbers of paths shortened
   (ADR 11561), which every later try keeps; then `downsample=300,above=450,quality=85`, what a good printer shows; `200,300,80`, an office
   printer; `150,225,80`, a screen; `110,165,70`, the least ADR 11056 calls readable. Every step is `--paths shorten` or a setting of `--images`, so a person can give it again and get the same bytes.
2. **Colour is never taken, and no page is drawn, by itself.** With `--draw-heavy` beside it the pages are drawn in every try, since that was asked for.
3. **Each try is said** with its size, the last being what was written.
4. **Where none fits nothing is written**, and it says how near the nearest came. The status is **10**, in the one table of ADR 11065; 9 is that ADR's for a check. It is not 4: the document is not
   declined, and the same call with a larger size works.
5. **Bounded.** Six rewrites at most, two where the file holds no picture, one where it holds no path either. The pages are read for their pictures once and drawn once. Of a rewrite no more is kept than what was asked
   for; past that it is only counted.
6. `kB` and `MB` are thousands and millions, as this program writes sizes. Who means 1024 gets a little less than is allowed, never more.

## What it costs

ISO 32000-2, 19.2 MB, all five tries, before the numbers of paths were one: 61 s.

## Not chosen

- *Searching between the steps* for the setting that just fits: every try is a whole rewrite, and nobody sees the difference between 150 and 163 dots.
- *Writing the nearest all the same*: the portal refuses it, and a script would take it for done.
- *Taking dots only from the largest pictures*: one page would be soft beside sharp ones, and nobody could say why.
