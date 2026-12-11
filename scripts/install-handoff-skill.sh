#!/usr/bin/env bash
# Install the handoff skill as a user-level skill, so every project under
# ~/.agents can use it. The agent sandbox cannot write ~/.agents, so the owner
# runs this outside it:
#
#   scripts/install-handoff-skill.sh
#
# Installs, under <skills dir>/handoff/:
#   SKILL.md                              from docs/handoff-skill.md
#   scripts/docs-stamp.sh                 from scripts/docs-stamp.sh
#   scripts/handoff.py                    from scripts/handoff.py
#   templates/changelog-entry-template.md from docs/changelog-entry-template.md
#
# The skills directory is $AGENTS_SKILLS_DIR, or $HOME/.agents/skills. Files it
# installs are replaced; nothing else in the directory is touched.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
skills="${AGENTS_SKILLS_DIR:-$HOME/.agents/skills}"
target="$skills/handoff"

for source in docs/handoff-skill.md scripts/docs-stamp.sh scripts/handoff.py docs/changelog-entry-template.md; do
  [[ -f "$root/$source" ]] || {
    echo "ERROR: missing $root/$source" >&2
    exit 1
  }
done

mkdir -p "$target/scripts" "$target/templates"
install -m 0644 "$root/docs/handoff-skill.md" "$target/SKILL.md"
install -m 0755 "$root/scripts/docs-stamp.sh" "$target/scripts/docs-stamp.sh"
install -m 0755 "$root/scripts/handoff.py" "$target/scripts/handoff.py"
install -m 0644 "$root/docs/changelog-entry-template.md" \
  "$target/templates/changelog-entry-template.md"

echo "Installed the handoff skill in $target"
