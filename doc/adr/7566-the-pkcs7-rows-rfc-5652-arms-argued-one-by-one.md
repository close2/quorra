# 7566 — The PKCS #7 row's RFC 5652 arms, argued one by one

Session 2920, an archive round. Status: **accepted and built** (`crates/pdf-archive/src/table/interaction/pkcs7.rs`'s
`Held`; `pdf_archive::tolerance`'s five new constants). ADRs 7509, 7037; `doc/questions/A2355`.

ADR 7509 annotated the signing-algorithm arm and listed RFC 5652's other additions as the next candidates, each to
be argued separately. These are the readings. The verdict is unchanged everywhere: every arm still fails the row.

## The clauses

- **ISO 32000-2:2020 12.8.3.3.1**: "The CMS object shall conform to Internet RFC 5652". The same clause says the
  object should contain "One or more Internet RFC 5755 attribute certificates associated with the signer
  certificate ( PDF 1.7 )".
- **ISO 32000-1:2008 12.8.3.3.1**, PDF/A-2's base standard. It names both RFC 3852 and RFC 2315 as what the object
  conforms to, and recommends RFC 3281 attribute certificates associated with the signer certificate (PDF 1.7).
- **RFC 5652** (paraphrased). Section 5.1 assigns `SignedData`'s version: 5 for an `other` certificate or
  revocation entry, 4 for a version 2 attribute certificate, 3 for a version 1 attribute certificate, a version 3
  `SignerInfo` or content other than data, and 1 otherwise. Section 5.3 assigns `SignerInfo` version 1 to
  `issuerAndSerialNumber` and version 3 to `subjectKeyIdentifier`, and every implementation must accept both.
  Section 10.2.2 calls ACv1 obsolete and says it should not be used. Sections 10.2.1 and 10.2.2 admit `other`
  formats without reservation.
- **veraPDF** does not check Annex B.1's PKCS #7 sentence (Q2355). That applies to every arm equally.

## The governing condition

The 12.8.3.3.1 evidence is that **the value is RFC 5652's object**. An arm is tolerated only where the value
states the version that RFC 5652 assigns to what it holds. A `SignedData` of version 1 that holds a v2 attribute
certificate is neither RFC 2315's object nor RFC 5652's. It is reported unannotated, and its sentence says so. The
version is read first and judged last (`Held::verdict`). Every tolerated departure is held until the whole value has
been read, so a later malformation is reported instead (`a_tolerated_addition_never_shelters_another_departure`).

## The arms

| arm | annotated | why |
|---|---|---|
| `v2AttrCert [2]` under version 4 | **yes**, `ATTRIBUTE_CERTIFICATE` | both base standards recommend the signer's attribute certificates, and RFC 5652 puts an RFC 3281/5755 one there |
| `other [3]` certificate under version 5 | **yes**, `OTHER_CERTIFICATE_FORMAT` | RFC 5652 admits it without reservation, and the 12.8.3.3.1 sentence and veraPDF apply |
| `other [1]` revocation information under version 5 | **yes**, `OTHER_REVOCATION_INFORMATION` | the same; OCSP is RFC 5652's own example |
| `subjectKeyIdentifier [0]` under `SignerInfo` 3 and `SignedData` 3 | **yes**, `SUBJECT_KEY_IDENTIFIER` | section 5.3's form, which every RFC 5652 implementation must accept |
| `SignedData` 3, 4 or 5, equal to section 5.1's assignment | **yes**, `SIGNED_DATA_VERSION` | reported only where no addition caused it, which leaves only content other than data |
| any of the above under another version | no | neither RFC's object |
| `v1AttrCert [1]` | **no** | RFC 5652 itself calls it obsolete and says it should not be used; neither base standard names ACv1 |
| `SignedData` 0, 2, 6 and above, or `SignerInfo` other than 1 and 3 | no | not RFC 5652's either |
| `eContent` `OCTET STRING` for a type other than data | **no** | both editions' `adbe.pkcs7.detached` encapsulates nothing, and `adbe.pkcs7.sha1` encapsulates `Data`, so the base standard forbids the very case |
| the arms that both RFCs state (attribute shape, `authenticatedAttributes`) | no | not a difference between the RFCs at all |

## Consequences

A signature reports one finding, the first departure in reading order. A tolerated departure is reported only
where every departure found is tolerated. Where several are, an addition is reported before the version it moved,
which is reported before a signing scheme. The finding's tolerance is the one for the sentence it carries.
