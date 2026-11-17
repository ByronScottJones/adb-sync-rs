#!/usr/bin/env bash
# Print every library the shipped binary depends on, one "name  version" pair
# per line, aligned in columns and sorted by name. Test and dev-only crates are
# left out (--edges normal). Same format as `adbsync --libs-version`.
#
# Usage: scripts/libs-version.sh [--locked]
set -euo pipefail

cd "$(dirname "$0")/.."

cargo_args=(tree --prefix none --edges normal --format '{p}' --color never)
if [[ "${1:-}" == "--locked" ]]; then
  cargo_args+=(--locked)
fi

# The first line is the project itself. Lines look like
# "name v1.2.3", "name v1.2.3 (proc-macro)", or "name v1.2.3 (*)".
cargo "${cargo_args[@]}" |
  tail -n +2 |
  awk '{ version = $2; sub(/^v/, "", version); print $1 "\t" version }' |
  LC_ALL=C sort -u |
  awk -F'\t' '{ printf "%-40s %s\n", $1, $2 }'
