# Handoff skill: issues and brief for a separate session

This is a brief for a session that works in `~/.agents`, not in this project. It
records what two real runs of the `handoff` skill found, what is already fixed
in this repository's draft, and what is still open, so the skill can be made
generic and reliable for every coding project. Nothing here changes the code of
`adb-sync-rs`.

## Where things are

- The skill draft and its history: `docs/handoff-skill.md` in this repository.
  It is installed as `~/.agents/skills/handoff/SKILL.md` by
  `scripts/install-handoff-skill.sh`, together with `scripts/docs-stamp.sh` and
  `docs/changelog-entry-template.md`. The agent sandbox cannot write `~/.agents`,
  so the owner runs the installer.
- The document standard the skill serves: `~/.agents/coding.md`, section
  "Project Specification, Handoff, and Changelog" (`ENGINEERING.md`,
  `HANDOFF.md`, `CHANGELOG.md`, the changelog entry template, ISO 8601 UTC
  stamps, and no commit ids, pull request numbers, or merge state in the
  living documents).
- The project's checks that the skill leans on: `tests/docs.rs`,
  `tests/spec.rs`, `make docs/check`, `make docs/stamp`.

The draft is not generic yet. It names this project's commands (`cargo ...`,
`make docs/check`), its files, its `H-N` item IDs, and what `tests/docs.rs`
rejects. A skill for every project needs those to come from the project, not
from the skill.

## Evidence so far

| Run | Subagent tokens | Time | Findings reported |
| --- | --- | --- | --- |
| First, on the branch that added the skill | about 65,000 | 72 seconds | 14 |
| Second, on the configuration branch | about 72,000 | 78 seconds | 13 |

- A baseline was then measured once by replaying the documents of one finished
  branch (a small code change with an item split) in three copies, each agent
  told the verification had passed:

  | Method | Subagent tokens | Tool calls | Time |
  | --- | --- | --- | --- |
  | By hand | 82,229 | 13 | 78 seconds |
  | `handoff` skill | 69,393 | 17 | 68 seconds |
  | Skill draft plus `scripts/handoff.py` | 78,189 | 14 | 77 seconds |

  One run each, so the differences are within noise: no token saving is shown
  for the skill or for the tool. The claim that hand-written document updates
  are the biggest recurring token cost came from memory, not from a count, and
  is not supported. The cost is mostly reading the documents and writing prose.
- The debugging cost of the skill itself (writing, fixing, and re-running it) is
  not in those figures.
- The first run found a real bug in the project: the Markdown lint checked zero
  files and still passed.

## Findings

Status: **fixed** means the repository draft was corrected in prose;
**tool** means the failure is mechanical and a deterministic tool should do it;
**open** means nothing has been done.

### First run

| Finding | Status |
| --- | --- |
| No path for a branch whose documents were already updated by hand (fix what is stale, keep one entry per branch) | fixed |
| `Entry written` stamp not refreshed when an existing entry is corrected | fixed; also **tool** |
| `git diff --stat` does not show what new scripts and tests do | fixed |
| Vague stop condition for "unrelated changes" in the tree | fixed (clean tree expected) |
| Base branch unclear; no `git fetch` | fixed |
| Sandbox `xcrun` noise, pipe status, and test timeouts not mentioned | fixed |
| A green lint with zero files was trusted | fixed in the project (`make docs/check` fails on zero files) and in the skill |
| "Results last verified" bullets and the stamp could disagree; order unstated | fixed |
| No guidance for `cargo deny` with accepted advisories | fixed |
| No checklist of usual "Not exercised" candidates | fixed |
| Empty case (no commits ahead of `origin/main`) undefined | fixed |
| No command to find stale item IDs | fixed; also **tool** |
| The banned phrases of `tests/docs.rs` were not listed | fixed (project-specific) |
| Where the summary and decisions go was unstated | fixed |

### Second run

| Finding | Status |
| --- | --- |
| Step 7 said "0 issues in 0 files" means nothing was checked; that is the normal clean summary, and only `Linting: N files` shows the count | fixed |
| `--apply` does not stamp the changelog entry; order of writing the entry and stamping unclear | fixed; also **tool** |
| The skill's verification list and the handoff's "Run first" block disagreed | fixed (the block wins) |
| zsh `pipestatus` versus `PIPESTATUS` made a status check come back empty | fixed |
| A test-heavy diff cannot be read line by line, and the test count is unreliable from it | fixed |
| `HANDOFF.md` has no machine-readable item list | **tool** |
| Splitting or renaming an item (H-5 into H-5 and H-10) had no rule | fixed in prose; **tool** (new ID, retarget "Blocked by", the order line, the changelog wording) |
| A finished item leaves traces (resume steps, order line, "Blocked by", decisions, known issues) | fixed in prose; **tool** (search and report) |
| "In flight" wording invited review or merge state | fixed (example sentence) |
| The skill's own known-issue bullet had no owner | fixed (the agent updates it) |
| "Platform code not compiled on this host" was missing from the candidates | fixed |
| Where the summary goes (chat or file) | fixed |
| The installed copy can drift from the repository draft, and nothing says which version ran | **open** |

## Why a prose skill is the wrong tool for the mechanical part

Most findings above are mechanical failures of a procedure written in prose: the
order of stamps, retargeting references after a split, finding every trace of a
finished item, and a copy that drifts. A deterministic tool does these without
spending tokens and without room for error. The skill's value is the judgment:
deciding what changed, what is unverified, and what to tell the owner.

## Direction: a thinner skill

Given the measurement, the skill is worth its judgment rules, not its
procedure. Its value so far was not tokens: it found a real lint bug, forces
the "Not exercised" section and honest verification reporting, and keeps one
changelog entry per branch. Its cost was real maintenance (written, corrected
twice, and misdescribed a tool's output once). So:

- Cut `SKILL.md` to the judgment-only checklist: what changed, what is
  unverified, what the owner must decide, and the constraints below. The
  mechanical parts belong to `scripts/handoff.py`, `make docs/check`, and
  `tests/docs.rs`, which enforce them without prose.
- Put the project procedure (the order of the steps, the "Run first" block, the
  tool commands) in the project's own `HANDOFF.md` and `AGENTS.md`, so any
  agent gets it without an installed skill and nothing drifts from the repo.
- Do not build more tooling (the Rust version, H-13) until a longer branch or
  repeated runs show a saving. Re-measure on the next real branch: the thin
  skill against a plain "follow `HANDOFF.md`" prompt.
- Keep the tool for correctness, not cost: item splits and removals
  (retargeting, traces, never reusing an ID) are where agents got it wrong.

## Proposals for the separate session

1. **Make the skill generic.** The skill holds the procedure and the judgment
   rules. The project supplies, in one place (for example a small
   `docs/handoff.toml`, or a section in `AGENTS.md`): the verification
   commands, the document paths, the lint and check commands, the stamp command,
   and any project-specific bans. The skill reads these instead of naming
   `cargo` or `tests/docs.rs`.
2. **Add a small tool for the mechanical operations**, one copy under `~/.agents`
   that serves every project: stamp the three timestamps and the newest
   changelog entry, create an entry from the template, add, remove, and split an
   item (with the retargeting), find the traces of an item, and check the
   documents. It should reuse the rules `tests/docs.rs` enforces, not replace
   them in the project.
3. **Consider structured items.** Keep the outstanding-work items as TOML data
   (ID, title, reason, acceptance criteria, blocked by) and render only that
   table into `HANDOFF.md` between marker comments; everything else stays
   hand-edited prose, and a test regenerates the table and compares. Do not
   generate the whole file: a cold-start agent reads `HANDOFF.md` first, and
   `~/.agents/coding.md` defines it as a Markdown document, so changing that is
   the owner's decision. Free-text editing of the prose and the long table cells
   by a program is awkward, and the agent already does it well.
4. **Version the skill.** Put a version or hash in `SKILL.md` and have the run
   report it, so a drifted installed copy is visible. The installer should
   refuse or warn when the installed copy differs from its source in a way the
   source did not make.
5. **Measure before and after.** The first replay is in "Evidence so far".
   Repeat it on a longer real branch, more than once, before building more.

## Constraints to keep

- The skill writes only inside the project and does not commit or push unless
  asked.
- It never records commit ids, pull request numbers, review state, or merge
  state in `HANDOFF.md` or `CHANGELOG.md`; `make changelog/status` reads them
  from git.
- It reports verification honestly: a command that did not run goes under "Not
  exercised" and is never recorded as passing.
- All stamps are ISO 8601 UTC from a script, never typed by hand.
