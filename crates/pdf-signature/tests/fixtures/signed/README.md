# Signed files made for tests

Every name, key and certificate in them was made for them and stands for nobody. `root.cer` is the root the signers have their certificates from, but for *Signer Stranger*, whose
root is another. The page says *Test agreement: the amount is 100 euro.* Each step below is an update appended to the file (ISO 32000-2 §7.5.6), and each signature covers the whole
file as it stood then, but for its own value.

The eighteen numbered files were made on 28 December 2026 with pyHanko:

| file | what was done, in order |
|---|---|
| 01 | One, Two and Three signed |
| 02 | 01, then *100* written over with *900* in the first part of the file |
| 03 | One, Two (with the reason *I agree to 100*) and Three signed, then *100* in that reason written over with *900* |
| 04 | One, Stranger and Three signed |
| 05 | One signed, then the page's content was replaced by one that says *900* |
| 06 | One certified a form, allowing filling in (`/P` 2); the field was filled in; Two signed |
| 07 | One certified, allowing nothing (`/P` 1); the page's content was replaced |
| 08 | One certified, allowing comments (`/P` 3); a comment was put over the amount |
| 09 | signed with a certificate for the year 2023 |
| 10 | signed with a certificate withdrawn on 1 June 2026; the list that says so was added |
| 11 | Two signed, with a `/Name` that says somebody else |
| 12 | One signed with SHA-1 |
| 13 | One signed, with a time stamp inside the signature |
| 14 | as 13, then the material for checking it later, then a time stamp of the document |
| 15 | 03, then the page's content was replaced |
| 16 | One signed, then a comment was put over the amount |
| 17 | a signature field was added, and nobody signed |
| 18 | One and Two signed, then an update took the second field out of the form and the page |

`generate.py` makes the other five with the `openssl` program: a certificate its own holder made, one issued for another use (its root is `other-task-root.cer`, which is itself), a range that
leaves out the amount, one that stops before the cross-reference table of its own save, and one under a certificate for an RSA key of 2048 bits that holds from 1 June 2026 to
31 December 2028 (`until-2028-root.cer`, which is itself). The certificates of the numbered files' signers hold from 2025 to the end of 2034, but for those the table says otherwise of.
