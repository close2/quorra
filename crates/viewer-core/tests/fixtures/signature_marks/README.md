# Files with signatures, and with what only looks like one

Every name, key and certificate in them was made for them and stands for nobody. `generate.py` writes each file object by object and signs the one that is signed with the `openssl`
program; `root.cer` is the certificate of its signer, *Anna Berg*, who made it.

| file | what it is |
|---|---|
| `one-signed-one-drawn` | three pages; Anna Berg signed in a box on the first (ISO 32000-2 §12.7.5.5), and the page itself draws a like box with *Jonas Vale* in it |
| `signed-then-changed` | the first file saved again (§7.5.6): the amount on its first page is 900, and 100 was signed |
| `drawn-only` | two pages; the first draws the box with *Jonas Vale*, and nobody signed |
| `drawn-in-german` | such a box in German, with the name on the phrase's own line |
| `picture-in-an-empty-field` | a signature field without a value whose appearance shows a picture |
| `an-empty-field` | a signature field without a value whose appearance says *Sign here* |
| `speaks-of-signing` | a page with two sentences about signing, and no box |
| `a-stamp` | a stamp annotation (§12.5.6.12) that draws such a box |
