# CHANGELOG: adb-sync-rs

Every unit of work, newest first, one entry per branch. Entries hold only what
was known when the work was done; pull request numbers, merge times, and commit
ids are not recorded here and come from git (`make changelog/status` once H-3
in [`HANDOFF.md`](HANDOFF.md) lands). All timestamps are ISO 8601 UTC and mark
when the entry was written.

People: Byron Scott Jones (GitHub `ByronScottJones`; owner, author, reviewer,
and merger). Git aliases: "Byron Scott Jones @ Elsevier" and the
`byronjones-elsevier` noreply address.

---

## chore/agent-guidance: agent files, specification, handoff, and changelog

- Branch: `chore/agent-guidance`, base `main`
- Entry written: 2026-11-17T21:42:42Z
- Worked on by: Byron Scott Jones (owner, reviewer); Claude Sonnet 5.5, via
  Claude Code (author of the review and these documents)
- What it did:
  - Reviewed the project against `~/.agents` and produced a five-phase plan,
    plus a sixth phase for a terminal UI.
  - Added `AGENTS.md` and an `agents/` folder with project snapshots of the
    relevant topic files and the Rust snippets.
  - Added `ENGINEERING.md` (primary specification), `HANDOFF.md`, and this
    file, with backfilled history below.
  - Added `.markdownlint.json`, linked the new documents from `README.md`, and
    updated the guides in `docs/` to route to them.
- Spec and docs: `ENGINEERING.md` created (all sections; REQ-CLI-1 through
  REQ-NFR-4; DEC-1 through DEC-5).
- Verification: Markdown linted with `markdownlint-cli2`. Two claims in the
  specification were checked against the built binary (`--no-color -v` is
  rejected with exit 2; the version string). No Rust code changed, so the build
  and tests were not re-run for this change.
- Notes: The baseline found `clippy -D warnings` failing and `cargo deny check`
  failing; see `HANDOFF.md` H-1 and H-2. Rust tests could not be linked in the
  agent sandbox and are unverified.

---

## add-adb-client: native ADB backend and documentation (backfilled)

- Branch: `add-adb-client`, base `main`
- Backfilled on 2026-11-17T21:42:42Z from repository history; the original
  work was not recorded at the time, so details are summarized from the commit
  messages.
- Worked on by: Byron Scott Jones (author, reviewer, merger); an AI agent (not
  recorded); Copilot Autofix (two review-suggested fixes, shown by commit
  trailers)
- What it did: added the native `adb_client` backend (USB and Wi-Fi) with
  external fallback; documented backing up Android shared storage; replaced
  hard-coded device addresses in examples with placeholders; applied two
  automated pull request review fixes.
- Spec and docs: README and the three guides in `docs/`.
- Verification: not recorded. The README states a live wireless-ADB smoke test
  covered push, pull, excludes, and scoped `--del`.
- Notes: none.

---

## initial-implementation: first Rust adbsync (backfilled, direct to `main`)

- Branch: committed directly to `main`
- Backfilled on 2026-11-17T21:42:42Z from repository history.
- Worked on by: Byron Scott Jones (author); an AI agent (not recorded)
- What it did: created the crate with the CLI, local and Android filesystem
  adapters, the external ADB backend, the Android `ls` parser, the typed sync
  tree, the pure sync planner, and unit tests.
- Spec and docs: README and the guides in `docs/`.
- Verification: not recorded.
- Notes: none.
