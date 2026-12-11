#!/usr/bin/env python3
"""Mechanical operations on a project's handoff documents.

The outstanding-work items live in a TOML file (default docs/handoff-items.toml)
and the table in HANDOFF.md between two marker comments is generated from it.
Everything else in HANDOFF.md stays hand-written prose. The tool does the parts
that need no judgment: render the table, add, remove, and split items with the
retargeting, find every trace of an item, and write a changelog entry from the
project's template.

Usage: handoff.py [--root DIR] COMMAND ...   (python 3.11 or newer, stdlib only)

  check                          the table in HANDOFF.md matches the items file
  render                         rewrite the table from the items file
  add --title T --reason R --acceptance A [--blocked-by IDS] [--id ID]
  remove ID                      drop an item; retarget "blocked by"; report traces
  split ID --into TITLE ...      replace an item by new ones (two or more)
  traces ID                      where an item is named outside the table
  changelog-entry --branch B --summary S --worked-by W --did TEXT ...
                  --spec-docs T --verification T --not-exercised T [--notes T]
                  [--base main] [--outcome T]

Nothing here writes a commit id, a pull request number, or merge state, and the
timestamp of a changelog entry comes from the clock (HANDOFF_NOW replaces it in
tests). Exit status: 0 success, 1 a check failed or the request was refused,
2 a usage error.
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import sys
import textwrap
import tomllib
from pathlib import Path

BEGIN = "<!-- handoff-items:begin (generated from {items}; edit that file, then run handoff.py render) -->"
END = "<!-- handoff-items:end -->"
BEGIN_RE = re.compile(r"^<!-- handoff-items:begin\b.*-->$", re.M)
END_RE = re.compile(r"^<!-- handoff-items:end -->$", re.M)
ID_RE = re.compile(r"\b([A-Z]+)-(\d+)\b")
HEADER = "| ID | Item | Reason | Acceptance criteria | Blocked by |\n| --- | --- | --- | --- | --- |"
FIELDS = ("id", "title", "reason", "acceptance", "blocked_by")
ENTRY_FIELDS = (
    "- Branch:",
    "- Entry written:",
    "- Outcome:",
    "- Worked on by:",
    "- What it did:",
    "- Spec and docs:",
    "- Verification:",
    "- Not exercised:",
    "- Notes:",
)


class Refused(Exception):
    """The request cannot be done; the message says why."""


# ----------------------------------------------------------------- items file


def toml_string(text: str) -> str:
    """A TOML basic string. JSON escapes are valid TOML escapes."""
    return json.dumps(text, ensure_ascii=False)


def load_items(path: Path) -> list[dict[str, str]]:
    if not path.is_file():
        raise Refused(f"{path} does not exist")
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    items = []
    for number, raw in enumerate(data.get("item", []), start=1):
        unknown = set(raw) - set(FIELDS)
        missing = {"id", "title", "reason", "acceptance"} - set(raw)
        if unknown or missing:
            raise Refused(
                f"{path}: item {number} has unknown fields {sorted(unknown)} "
                f"or lacks {sorted(missing)}"
            )
        items.append({name: str(raw.get(name, "")) for name in FIELDS})
    ids = [item["id"] for item in items]
    if len(ids) != len(set(ids)):
        raise Refused(f"{path}: duplicate item IDs")
    return items


def dump_items(items: list[dict[str, str]]) -> str:
    blocks = []
    for item in items:
        lines = ["[[item]]"]
        lines += [f"{name} = {toml_string(item[name])}" for name in FIELDS]
        blocks.append("\n".join(lines))
    return "\n\n".join(blocks) + "\n" if blocks else ""


def save_items(path: Path, items: list[dict[str, str]]) -> None:
    header = (
        "# Outstanding work. HANDOFF.md section 4 is generated from this file:\n"
        "# edit here, then run `handoff.py render`.\n\n"
    )
    path.write_text(header + dump_items(items), encoding="utf-8")


# ---------------------------------------------------------------------- table


def cell(text: str) -> str:
    return " ".join(text.split()).replace("|", "\\|")


def render_table(items: list[dict[str, str]]) -> str:
    rows = [
        "| "
        + " | ".join(
            cell(item[name]) if name != "blocked_by" else cell(item[name] or "none")
            for name in FIELDS
        )
        + " |"
        for item in items
    ]
    return "\n".join([HEADER, *rows])


def table_block(handoff: str) -> tuple[int, int]:
    """Offsets of the text between the markers."""
    begin, end = BEGIN_RE.search(handoff), END_RE.search(handoff)
    if not begin or not end or end.start() < begin.end():
        raise Refused("HANDOFF.md lacks the handoff-items begin and end markers")
    return begin.end(), end.start()


def rendered_handoff(handoff: str, items: list[dict[str, str]], items_name: str) -> str:
    _start, stop = table_block(handoff)  # refuses when the markers are missing
    begin = BEGIN_RE.search(handoff)
    assert begin is not None
    return (
        handoff[: begin.start()]
        + BEGIN.format(items=items_name)
        + "\n"
        + render_table(items)
        + "\n"
        + handoff[stop:]
    )


# -------------------------------------------------------------------- project


class Project:
    def __init__(self, root: Path, items_path: str):
        self.root = root
        self.items_name = items_path
        self.items_path = root / items_path
        self.handoff_path = root / "HANDOFF.md"
        self.spec_path = root / "ENGINEERING.md"
        self.changelog_path = root / "CHANGELOG.md"

    def items(self) -> list[dict[str, str]]:
        return load_items(self.items_path)

    def write(self, items: list[dict[str, str]]) -> None:
        save_items(self.items_path, items)
        handoff = self.handoff_path.read_text(encoding="utf-8")
        self.handoff_path.write_text(
            rendered_handoff(handoff, items, self.items_name), encoding="utf-8"
        )

    def used_numbers(self, prefix: str) -> set[int]:
        """Every number ever used with `prefix`: an ID is never reused, even a
        finished one, so the documents and the items file are all searched."""
        numbers: set[int] = set()
        for path in (self.handoff_path, self.spec_path, self.changelog_path, self.items_path):
            if path.is_file():
                for match in ID_RE.finditer(path.read_text(encoding="utf-8")):
                    if match.group(1) == prefix:
                        numbers.add(int(match.group(2)))
        return numbers

    def next_ids(self, prefix: str, count: int) -> list[str]:
        start = max(self.used_numbers(prefix), default=0) + 1
        return [f"{prefix}-{start + offset}" for offset in range(count)]

    def prefix(self, items: list[dict[str, str]]) -> str:
        found = {m.group(1) for item in items for m in ID_RE.finditer(item["id"])}
        return found.pop() if len(found) == 1 else "H"

    def traces(self, item_id: str) -> list[str]:
        """Lines naming the item outside the generated table, as `file:line: text`."""
        pattern = re.compile(rf"\b{re.escape(item_id)}\b")
        found = []
        for path in (self.handoff_path, self.spec_path, self.changelog_path):
            if not path.is_file():
                continue
            text = path.read_text(encoding="utf-8")
            skip = range(0)
            if path == self.handoff_path and BEGIN_RE.search(text) and END_RE.search(text):
                start, stop = table_block(text)
                skip = range(start, stop)
            offset = 0
            for number, line in enumerate(text.splitlines(keepends=True), start=1):
                if pattern.search(line) and offset not in skip:
                    found.append(f"{path.name}:{number}: {line.strip()[:110]}")
                offset += len(line)
        return found


def retarget(items: list[dict[str, str]], old: str, new: list[str]) -> list[str]:
    """Replace `old` in every `blocked_by` with `new`; return the IDs changed."""
    changed = []
    pattern = re.compile(rf"\b{re.escape(old)}\b")
    for item in items:
        if pattern.search(item["blocked_by"]):
            item["blocked_by"] = pattern.sub(", ".join(new), item["blocked_by"]).strip(" ,")
            changed.append(item["id"])
    return changed


# ------------------------------------------------------------------- commands


def command_check(project: Project, _args: argparse.Namespace) -> int:
    handoff = project.handoff_path.read_text(encoding="utf-8")
    expected = rendered_handoff(handoff, project.items(), project.items_name)
    if expected != handoff:
        print(
            f"HANDOFF.md section 4 is out of date with {project.items_name}; "
            "run `handoff.py render`",
            file=sys.stderr,
        )
        return 1
    print("handoff items: table is current")
    return 0


def command_render(project: Project, _args: argparse.Namespace) -> int:
    project.write(project.items())
    print("rendered HANDOFF.md section 4")
    return 0


def command_add(project: Project, args: argparse.Namespace) -> int:
    items = project.items()
    new_id = args.id or project.next_ids(project.prefix(items), 1)[0]
    if any(item["id"] == new_id for item in items):
        raise Refused(f"{new_id} already exists")
    if args.id:
        parsed = ID_RE.fullmatch(args.id)
        if not parsed:
            raise Refused(f"{args.id} is not an ID like H-12")
        if int(parsed.group(2)) in project.used_numbers(parsed.group(1)):
            raise Refused(f"{args.id} was used before; IDs are never reused")
    items.append(
        {
            "id": new_id,
            "title": args.title,
            "reason": args.reason,
            "acceptance": args.acceptance,
            "blocked_by": args.blocked_by,
        }
    )
    project.write(items)
    print(new_id)
    return 0


def report_traces(project: Project, item_id: str) -> None:
    found = project.traces(item_id)
    if found:
        print(f"{item_id} is still named outside the table (edit these by hand):")
        for line in found:
            print(f"  {line}")
    else:
        print(f"{item_id} is not named anywhere else")


def command_remove(project: Project, args: argparse.Namespace) -> int:
    items = project.items()
    if not any(item["id"] == args.id for item in items):
        raise Refused(f"{args.id} is not an open item")
    items = [item for item in items if item["id"] != args.id]
    changed = retarget(items, args.id, [])
    project.write(items)
    print(f"removed {args.id}; changelog wording: \"{args.id} removed\"")
    for other in changed:
        print(f"  {other} no longer says it is blocked by {args.id}")
    report_traces(project, args.id)
    return 0


def command_split(project: Project, args: argparse.Namespace) -> int:
    if len(args.into) < 2:
        raise Refused("split needs --into at least twice")
    items = project.items()
    position = next((i for i, item in enumerate(items) if item["id"] == args.id), None)
    if position is None:
        raise Refused(f"{args.id} is not an open item")
    original = items[position]
    new_ids = project.next_ids(project.prefix(items), len(args.into))
    parts = [
        {**original, "id": new_id, "title": title}
        for new_id, title in zip(new_ids, args.into, strict=True)
    ]
    items[position : position + 1] = parts
    changed = retarget(items, args.id, new_ids)
    project.write(items)
    print(f"split {args.id} into {', '.join(new_ids)}")
    print(f"changelog wording: \"{args.id} removed; {', '.join(new_ids)} added\"")
    print("each part copied the reason and acceptance criteria; edit the items file")
    for other in changed:
        print(f"  {other} is now blocked by {', '.join(new_ids)}")
    report_traces(project, args.id)
    return 0


def command_traces(project: Project, args: argparse.Namespace) -> int:
    report_traces(project, args.id)
    return 0


def now() -> str:
    override = os.environ.get("HANDOFF_NOW")
    if override:
        return override
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def wrap(first: str, text: str, indent: str) -> str:
    return textwrap.fill(
        text, width=80, initial_indent=first, subsequent_indent=indent,
        break_long_words=False, break_on_hyphens=False,
    )


def template_fields(project: Project) -> list[str]:
    path = project.root / "docs" / "changelog-entry-template.md"
    if not path.is_file():
        return list(ENTRY_FIELDS)
    text = path.read_text(encoding="utf-8")
    return [f for f in re.findall(r"^- [A-Z][A-Za-z ]+:", text, re.M)]


def command_changelog_entry(project: Project, args: argparse.Namespace) -> int:
    if template_fields(project) != list(ENTRY_FIELDS):
        raise Refused(
            "docs/changelog-entry-template.md has different fields than this "
            "tool writes; update the tool"
        )
    text = project.changelog_path.read_text(encoding="utf-8")
    if re.search(rf"^## {re.escape(args.branch)}:", text, re.M):
        raise Refused(
            f"CHANGELOG.md already has an entry for {args.branch}; correct it by hand"
        )
    lines = [f"## {args.branch}: {args.summary}", ""]
    lines.append(f"- Branch: `{args.branch}`, base `{args.base}`")
    lines.append(f"- Entry written: {now()}")
    if args.outcome:
        lines.append(wrap("- Outcome: ", args.outcome, "  "))
    lines.append(wrap("- Worked on by: ", args.worked_by, "  "))
    lines.append("- What it did:")
    # One bullet per `--did`; a value holding several "- " lines is several.
    bullets = [
        part.strip()[2:] if part.strip().startswith("- ") else part.strip()
        for did in args.did
        for part in re.split(r"\n(?=\s*- )", did)
        if part.strip()
    ]
    lines += [wrap("  - ", bullet, "    ") for bullet in bullets]
    lines.append(wrap("- Spec and docs: ", args.spec_docs, "  "))
    lines.append(wrap("- Verification: ", args.verification, "  "))
    lines.append(wrap("- Not exercised: ", args.not_exercised, "  "))
    if args.notes:
        lines.append(wrap("- Notes: ", args.notes, "  "))
    entry = "\n".join(lines) + "\n\n---\n\n"
    marker = "\n---\n\n"
    first = text.find(marker)
    if first < 0:
        raise Refused("CHANGELOG.md has no `---` rule to insert the entry under")
    insert = first + len(marker)
    project.changelog_path.write_text(text[:insert] + entry + text[insert:], encoding="utf-8")
    print(f"wrote the entry for {args.branch}")
    return 0


# ------------------------------------------------------------------------ main


def parser() -> argparse.ArgumentParser:
    top = argparse.ArgumentParser(description="Mechanical handoff operations.")
    top.add_argument("--root", default=".", type=Path)
    top.add_argument("--items", default="docs/handoff-items.toml")
    commands = top.add_subparsers(dest="command", required=True)

    commands.add_parser("check").set_defaults(run=command_check)
    commands.add_parser("render").set_defaults(run=command_render)

    add = commands.add_parser("add")
    add.add_argument("--id")
    add.add_argument("--title", required=True)
    add.add_argument("--reason", required=True)
    add.add_argument("--acceptance", required=True)
    add.add_argument("--blocked-by", default="")
    add.set_defaults(run=command_add)

    for name, run in (("remove", command_remove), ("traces", command_traces)):
        sub = commands.add_parser(name)
        sub.add_argument("id")
        sub.set_defaults(run=run)

    split = commands.add_parser("split")
    split.add_argument("id")
    split.add_argument("--into", action="append", default=[], metavar="TITLE")
    split.set_defaults(run=command_split)

    entry = commands.add_parser("changelog-entry")
    entry.add_argument("--branch", required=True)
    entry.add_argument("--base", default="main")
    entry.add_argument("--summary", required=True)
    entry.add_argument("--worked-by", required=True)
    entry.add_argument("--did", action="append", required=True)
    entry.add_argument("--spec-docs", required=True)
    entry.add_argument("--verification", required=True)
    entry.add_argument("--not-exercised", required=True)
    entry.add_argument("--notes", default="")
    entry.add_argument("--outcome", default="")
    entry.set_defaults(run=command_changelog_entry)
    return top


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    project = Project(args.root.resolve(), args.items)
    try:
        return args.run(project, args)
    except Refused as refusal:
        print(f"handoff.py: {refusal}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
