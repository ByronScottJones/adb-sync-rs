#!/usr/bin/env bash
# Write or verify SHA-256 checksums for the packaged artifacts.
#
# Usage: checksums.sh write|verify ARTIFACT_DIR
#
# `write` lists every regular file here except SHA256SUMS itself, in SHA256SUMS.
# Works with `sha256sum` (Linux) or `shasum -a 256` (macOS).
set -euo pipefail

mode="${1:?usage: checksums.sh write|verify ARTIFACT_DIR}"
directory="${2:?usage: checksums.sh write|verify ARTIFACT_DIR}"

cd -- "$directory"

if command -v sha256sum >/dev/null 2>&1; then
  hash_cmd=(sha256sum)
elif command -v shasum >/dev/null 2>&1; then
  hash_cmd=(shasum -a 256)
else
  echo "ERROR: neither sha256sum nor shasum is installed." >&2
  exit 1
fi

case "$mode" in
  write)
    files=()
    while IFS= read -r file; do
      files+=("$file")
    done < <(find . -maxdepth 1 -type f ! -name SHA256SUMS -exec basename {} \; | LC_ALL=C sort)
    if [[ ${#files[@]} -eq 0 ]]; then
      echo "ERROR: no artifacts to checksum. Run 'make release/package' first." >&2
      exit 1
    fi
    "${hash_cmd[@]}" "${files[@]}" >SHA256SUMS
    ;;
  verify)
    "${hash_cmd[@]}" -c SHA256SUMS
    ;;
  *)
    echo "usage: checksums.sh write|verify" >&2
    exit 2
    ;;
esac
