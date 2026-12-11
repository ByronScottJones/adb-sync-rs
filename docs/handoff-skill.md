---
name: handoff
description: Finish a branch's documentation. Reads git state, runs the verification commands, removes finished items from HANDOFF.md, writes the CHANGELOG.md entry from the template, updates ENGINEERING.md where behavior changed, stamps the timestamps, checks the documents, and prints a one-line summary. Use at the end of a branch, or when the owner asks for the handoff, the changelog entry, or a session summary.
---

# Handoff

Use this skill in a project that keeps `HANDOFF.md`, `CHANGELOG.md`, and
`ENGINEERING.md` in its root and has `scripts/docs-stamp.sh`,
`docs/changelog-entry-template.md`, and the `make docs/check` target. When the
project also has `docs/handoff-items.toml`, its items are data and this skill's
`scripts/handoff.py` (also kept in the project's `scripts/`) does the mechanical
operations; run it with `--root` set to the project. If any of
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
  review state, or merge state into `HANDOFF.md` or `CHANGELOG.md`.
  `make changelog/status` reads them from git later. `tests/docs.rs` rejects, in
  those two files: any `#<digits>`, `PR <digits>`, or `pull request <digits>`; a
  word that looks like a commit id (7 to 40 hex characters holding a digit and a
  letter); and the phrases "awaiting review", "pending merge", "in flight: pr",
  and "merge commit". It does not catch every wording of review or merge state,
  so keep such state out by hand, even inside a warning.
- Report verification honestly. A command that was not run, or could not run,
  goes under "Not exercised"; it is never recorded as passing.
- Remove a finished item from `HANDOFF.md` in the same branch that finishes it,
  and say so in the changelog entry (`HANDOFF.md` H-N removed).
- Timestamps are ISO 8601 UTC from `scripts/docs-stamp.sh`, never typed by hand.
- One changelog entry per branch. When an entry for the branch already exists,
  correct it; do not add a second one.

## Steps

1. **Read the state.** Start from a clean tree: `git status -sb` should show no
   changes, apart from the documents when an earlier handoff pass is being
   corrected. Run `git fetch origin`, `git branch --show-current`, and
   `git log --oneline origin/main..HEAD`. The base recorded in `- Branch:` is
   `main`, compared against `origin/main`, not a stale local `main`. Read
   `HANDOFF.md`, the newest entry of `CHANGELOG.md`, and the real diff: run
   `git diff --stat origin/main`, then read the diff of every new script and
   document, and for tests read the names of the tests added (a large test diff
   need not be read line by line, and the test count is not reliable from the
   diff, so use the figure the owner or the test run gives). The stat alone
   does not show what new code does. Stop and ask when
   the branch is `main`, when it has no commits ahead of `origin/main` (nothing
   to hand off, or it has already merged), or when the tree holds changes
   unrelated to the work.
2. **Verify.** Run every command in the "Run first" block of `HANDOFF.md`
   section 2; that block is the list, and it wins if this file disagrees (for
   this project it holds fmt, clippy, the tests, the doc tests, `cargo deny
   check`, and `make docs/check`). Record the result of each. Notes:
   - Read the exit status of each command and its `test result` lines. A pipe
     hides the status (and the shell may be zsh, where the array is
     `pipestatus`, not `PIPESTATUS`), so redirect the output to a file under
     `$TMPDIR`, read `$?`, then search the file. In the agent sandbox, Rust
     builds print `xcrun` cache errors that are replayed build-script warnings,
     not failures.
   - `cargo test` can take longer than a default 120 second tool timeout; raise
     the timeout rather than treating a timeout as a failure or a pass.
   - `cargo deny check` exits 0 with the accepted advisories (`ENGINEERING.md`
     DEC-6); record it as "passes, with two accepted advisories".
   - A failure stops the handoff until it is fixed or recorded as a known issue
     with the owner's agreement.
3. **Update `ENGINEERING.md`** where behavior, requirements, interfaces, the
   file table, or the verification plan changed. Where an item named in the spec
   is finished, state the behavior as met and drop the item ID. `make docs/check` finds
   stale item IDs (`tests/docs.rs` compares the spec with the table in
   `HANDOFF.md`); `grep -on 'H-[0-9]*' ENGINEERING.md` shows where they are.
4. **Update `HANDOFF.md`.** When the project has `docs/handoff-items.toml`, do
   the item operations with `handoff.py` (never edit the generated table):
   `remove ID`, `split ID --into TITLE --into TITLE`, `add --title ... --reason
   ... --acceptance ...`, then edit the copied text in the items file and run
   `render`. Each prints the changelog wording and lists the lines that still
   name the item (the order line, decisions, the spec), which you edit by hand.
   Without the items file, edit the table by hand as follows.
   - Remove finished items from the outstanding table, along with their scope
     subsection and any decision that is now settled. A finished item also
     leaves traces to remove, which are found by searching for its ID: the
     section 2 "Resume here" steps, the "Order of the remaining work" line, the
     "Blocked by" cell of other items, section 5 decisions, and section 6 known
     issues.
   - When an item is split or renamed, give each new part the next unused ID
     (never reuse an ID, even a finished one), say so in the changelog entry
     ("H-5 removed; H-10 added"), and retarget every "Blocked by" cell and the
     order line to the new IDs.
   - Add new items, risks, and unverified areas found during the work.
   - Set "In flight" to the branch and what is complete, without review or merge
     state, for example "the branch `feat/x` (what it does). Its work is
     complete and verified." Do not add words such as "awaiting" or "open".
   - The section 6 bullet about this skill is yours to update after a run: say
     when it was last run, what was corrected, and what is still untested, with
     no review or merge state.
   - Update the bullets under "Results last verified" with the results from
     step 2, keeping the standing bullets (the Python and Windows note, the
     `cargo deny` advisories, the `make docs/check` line, the CI note). Do this
     before stamping: step 7 rewrites only the heading line, not the bullets.
5. **Write or correct the changelog entry.** For a new entry in a project with
   the tool, `handoff.py changelog-entry` writes it in template order with the
   timestamp from the clock (it refuses a second entry for the branch); pass
   each field as an option and read the result. Otherwise copy
   `docs/changelog-entry-template.md` to the top of `CHANGELOG.md`, under the
   first `---`, and fill every field. When the branch already has an entry (an
   earlier pass, or hand-written updates), compare it with the real diff from
   step 1 and fix only what is stale or missing, including the `Entry written`
   stamp. Run `scripts/docs-stamp.sh` without `--apply` just before you write or
   change the entry (it prints the time and changes nothing) and use its output;
   `--apply` in step 7 does not touch the changelog.
   Name the `HANDOFF.md` items removed as `H-N removed`. Under "Not exercised"
   state plainly what could not be checked, and consider the usual candidates:
   the feature against real hardware, CI on GitHub, a second operating system,
   Windows, platform-specific code paths that were not compiled or run on this
   host (other operating systems' directories, for example), and any installer
   or script run only against a temporary directory.
6. **Update the user-facing text** (`README.md`, `docs/end-user-guide.md`,
   `docs/developer-guide.md`) only for behavior the user or developer sees.
7. **Stamp and check.** After steps 2 and 4, run `make docs/stamp ARGS=--apply`
   to write the three timestamps, then `make docs/check` (Markdown lint,
   `tests/docs.rs`, `tests/spec.rs`). Confirm the linter's `Linting: N files`
   line shows N above 0. The `Summary: 0 issues in 0 files` line is the normal
   clean result (it counts files with issues), not a sign that nothing ran;
   `make docs/check` itself fails when N is 0, and the cause is then the
   `globs` in `.markdownlint-cli2.jsonc`. Fix what the check reports.
8. **Print the summary.** One line the owner can read: the branch, what changed,
   the verification result, and anything not exercised. Then list the decisions
   the owner has to make, and any place where the steps above were unclear,
   wrong, or skipped, so the skill can be corrected. This is chat output, not
   a file; a caller that asks for a different report format gets that format,
   with these items included.

## What the tests catch

`tests/docs.rs` fails when a document holds a commit id or pull request number,
when a stamp is missing, when `HANDOFF.md` still lists an item the changelog
says was removed, when `ENGINEERING.md` names an item the handoff no longer
lists, or when the changelog template loses a field. `tests/spec.rs` fails when
the specification disagrees with the code. Neither notices a lint run that
checked no files; step 7 does.
