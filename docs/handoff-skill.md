---
name: handoff
description: Finish a branch's documentation. Reads git state, runs the verification commands, removes finished items from HANDOFF.md, writes the CHANGELOG.md entry from the template, updates ENGINEERING.md where behavior changed, stamps the timestamps, checks the documents, and prints a one-line summary. Use at the end of a branch, or when the owner asks for the handoff, the changelog entry, or a session summary.
---

# Handoff

Use this skill in a project that keeps `HANDOFF.md`, `CHANGELOG.md`, and
`ENGINEERING.md` in its root and has `scripts/docs-stamp.sh`,
`docs/changelog-entry-template.md`, and the `make docs/check` target. If any of
these are missing, the project has not adopted the tooling: say so, and offer
to copy the bundled `scripts/docs-stamp.sh` and
`templates/changelog-entry-template.md` from this skill's folder instead of
improvising.

The skill replaces the large hand-written edit across `ENGINEERING.md`,
`HANDOFF.md`, `CHANGELOG.md`, and usually `README.md` and a guide. The agent
supplies only the facts; the scripts and the template supply the rest.

## Rules

- Write only inside the project. Do not commit or push unless the owner asks.
- Record only facts known now. Never write commit ids, pull request numbers,
  review state, or merge state into `HANDOFF.md` or `CHANGELOG.md`. `tests/docs.rs`
  rejects them, even inside a warning. `make changelog/status` reads them from
  git later.
- Report verification honestly. A command that was not run, or could not run,
  goes under "Not exercised"; it is never recorded as passing.
- Remove a finished item from `HANDOFF.md` in the same branch that finishes it,
  and say so in the changelog entry (`HANDOFF.md` H-N removed).
- Timestamps are ISO 8601 UTC from `scripts/docs-stamp.sh`, never typed by hand.

## Steps

1. **Read the state.** Run `git status -sb`, `git branch --show-current`, and
   `git log --oneline origin/main..HEAD`. Read `HANDOFF.md`, the newest entry of
   `CHANGELOG.md`, and `git diff --stat origin/main`. Stop and ask if the branch
   is `main` or the tree has changes unrelated to the work.
2. **Verify.** Run, and record the result of each:

   ```sh
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace --all-targets --all-features
   cargo test --workspace --doc --all-features
   cargo deny check
   ```

   A failure stops the handoff until it is fixed or recorded as a known issue
   with the owner's agreement.
3. **Update `ENGINEERING.md`** where behavior, requirements, interfaces, the
   file table, or the verification plan changed. Where an item named in the spec
   is finished, state the behavior as met and drop the item ID.
4. **Update `HANDOFF.md`.**
   - Remove finished items from the outstanding table, along with their scope
     subsection and any decision that is now settled.
   - Add new items, risks, and unverified areas found during the work.
   - Set "In flight" to the branch and what is complete, without review or merge
     state.
   - Replace the "Results last verified" bullets with the results from step 2.
5. **Write the changelog entry.** Copy `docs/changelog-entry-template.md` to the
   top of `CHANGELOG.md`, under the first `---`, and fill every field. Take
   `Entry written` from `scripts/docs-stamp.sh`. Name the `HANDOFF.md` items
   removed as `H-N removed`.
6. **Update the user-facing text** (`README.md`, `docs/end-user-guide.md`,
   `docs/developer-guide.md`) only for behavior the user or developer sees.
7. **Stamp and check.** After step 2, run `make docs/stamp ARGS=--apply` to write
   the three timestamps, then `make docs/check` (Markdown lint, `tests/docs.rs`,
   `tests/spec.rs`). Fix what it reports.
8. **Print the summary.** One line the owner can read: the branch, what changed,
   the verification result, and anything not exercised. Then list the decisions
   the owner has to make.

## What the tests catch

`tests/docs.rs` fails when a document holds a commit id or pull request number,
when a stamp is missing, when `HANDOFF.md` still lists an item the changelog
says was removed, when `ENGINEERING.md` names an item the handoff no longer
lists, or when the changelog template loses a field. `tests/spec.rs` fails when
the specification disagrees with the code.
