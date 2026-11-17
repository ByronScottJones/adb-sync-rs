#!/usr/bin/env bash
# Print the git-derived facts for every CHANGELOG.md entry: the merge commit,
# the pull request, and the merge time in UTC. These facts do not exist when an
# entry is written, so the changelog does not hold them; this reads them from
# the merge commits the hosting service made.
#
# Usage: scripts/changelog-status.sh [REF]
# REF defaults to origin/main when it exists, otherwise main.
set -euo pipefail

cd "$(dirname "$0")/.."
default_ref=main
if git rev-parse --verify --quiet origin/main >/dev/null; then
  default_ref=origin/main
fi
ref="${1:-$default_ref}"

if ! git rev-parse --verify --quiet "$ref" >/dev/null; then
  echo "ERROR: no such ref: $ref" >&2
  exit 1
fi

printf '%-64s %-9s %-4s %-20s %s\n' "ENTRY" "STATUS" "PR" "MERGED (UTC)" "MERGE"

grep -E '^- Branch: ' CHANGELOG.md | while IFS= read -r line; do
  if [[ "$line" == *"committed directly"* ]]; then
    printf '%-64s %-9s\n' "(direct to main)" "direct"
    continue
  fi
  # "- Branch: `name`, base ..." -> name
  branch="${line#- Branch: \`}"
  branch="${branch%%\`*}"

  merge="$(git log "$ref" --merges -F \
    --grep="/${branch}" --format='%H' | head -n 1)"
  status="merged"
  if [[ -z "$merge" ]]; then
    # No merge commit of its own: the branch may have reached the ref inside a
    # later merge (a stacked branch). Find the first merge that brought its tip.
    tip=""
    for candidate in "origin/$branch" "$branch"; do
      if git rev-parse --verify --quiet "$candidate" >/dev/null; then
        tip="$candidate"
        break
      fi
    done
    if [[ -n "$tip" ]] && git merge-base --is-ancestor "$tip" "$ref"; then
      merge="$(git log --merges --ancestry-path --reverse --format='%H' \
        "$tip..$ref" | head -n 1)"
      status="via merge"
    fi
  fi
  if [[ -z "$merge" ]]; then
    printf '%-64s %-9s\n' "$branch" "not merged"
    continue
  fi
  subject="$(git log -1 --format='%s' "$merge")"
  pr="${subject#Merge pull request \#}"
  pr="${pr%% *}"
  merged="$(TZ=UTC git log -1 --date=format-local:'%Y-%m-%dT%H:%M:%SZ' \
    --format='%cd' "$merge")"
  printf '%-64s %-9s %-4s %-20s %s\n' "$branch" "$status" "$pr" "$merged" "${merge:0:7}"
done
