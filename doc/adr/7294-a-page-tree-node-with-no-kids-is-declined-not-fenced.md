# 7294 — A page tree node with no Kids is declined, not fenced

Session 2886. Status: **accepted**, built in `crates/pdf-archive-convert/src/decision/files_and_structure.rs`,
`config.rs` (`Site::answered_by_profile`) and `quorra-transform`'s `--remedy-sites`. Answers review 2320's L05. Context:
ADRs 2444, 2502, 2669. Test: `pdf-archive-convert`
`archive::recovered::an_intermediate_node_with_no_kids_is_declined_in_the_census_and_rebuilt_under_state_every_loss`.

## The question

`file-structure/page-tree-node-kids-is-an-array` was `Because::TheFence`, whose contract is that nothing later in the
project closes it. Yet the verb declines such a source with `Refusal::Reconstructed`, and `rebuild_a_declined_structure`
writes it out as the structure this viewer recovered wherever the profile takes `recovered-structure` (ADR 2502). Four of
the shipped profiles take it (`as-shown`, `as-if-printed`, `no-data-loss`, `state-every-loss`). The census, the `--remedy-sites` line ("not built yet") and the catalogue all described a
refusal that those profiles lift.

## The decision

The row is `Because::Declined`: the conversion could be carried out, and the operator's configuration has not taken the
loss that does it. Like `--no-substitute`, the answer changes the moment the key is taken, and no other target helps. Its
sentence names the key. It is not made a `Loses` remedy, because `recovered-structure` is a profile key and no site's
(ADR 2502): a site answer here would be a second way to grant one loss, and it would reach the two other declines that
share it. `Site::answered_by_profile` carries the profile key's sentence into `--remedy-sites`, which prints it and counts
the site as built. `page-tree-holds-a-page-it-counts` stays `TheFence`: A775 refuses it under every profile.
