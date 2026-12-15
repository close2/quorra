# 7736 — Actions are pinned to a commit, and a dependency round moves them

Session 2941. Status: **accepted**. Answers 2364-D08. Context: `CLAUDE.md` principle 3, ADR 2374
(the snapshot is published from a completed run).

## The finding

The jobs that build the published binaries ran third-party actions by tag or branch:
`actions/checkout@v5`, `Swatinem/rust-cache@v2`, `dtolnay/rust-toolchain@stable`, and others.
Anyone who can move a tag would be running code inside the release build. The cache action restores
the target directory that a release is linked from. Only the artifact hand-off actions were pinned.
`ci.yml` declared no `permissions`.

## Decision

- **Every `uses:` names a forty-digit commit, with the release it was taken from in a comment**:
  `v5.1.0` for checkout, `v2.9.3` for rust-cache, `v2.1.5` for cargo-deny-action, `v5.4.0` for
  setup-dotnet and `v4.6.2` for upload-artifact. `dtolnay/rust-toolchain` publishes branches, not
  releases, so its two pins name the `stable branch` and `nightly branch` heads they were taken from.
  The pinned commit's `action.yml` keeps that branch's default toolchain, so no `with:` changes.
- **`ci.yml`'s token is `contents: read`.** Nothing in it publishes. `snapshot.yml` keeps its
  job-level grants.
- `tools/conformance/tests/ci_actions.rs` holds both, planted both ways.

## Who moves them

**A `dependency` round**, the kind that already owns the tree's external code. It runs when the
owner or a security advisory asks, when GitHub deprecates a runtime an action uses, or when a
`dependency` round runs for another reason. It reads the action's diff between the two commits
(`gh api repos/<owner>/<repo>/compare/<old>...<new>`), takes the new commit from `gh api
repos/<owner>/<repo>/commits/<tag> --jq .sha`, and writes the release beside it. No bot moves them:
a bot that moves a pin moves it unread, which is the tag's defect again, one step removed.
