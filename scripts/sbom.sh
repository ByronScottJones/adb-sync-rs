#!/usr/bin/env bash
# Write a CycloneDX JSON SBOM for the shipped binary.
#
# Usage: scripts/sbom.sh OUTPUT_DIR [--skip-if-missing]
#
# Writes OUTPUT_DIR/bom.json. With --skip-if-missing, a missing cargo-cyclonedx
# only warns, so packaging is not blocked; the standalone `make sbom` stays
# strict. A tool that is present but fails always fails.
set -euo pipefail

output_dir="${1:?usage: sbom.sh OUTPUT_DIR [--skip-if-missing]}"
skip_if_missing="${2:-}"

cd "$(dirname "$0")/.."

if ! cargo cyclonedx --version >/dev/null 2>&1; then
  if [[ "$skip_if_missing" == "--skip-if-missing" ]]; then
    echo "WARNING: cargo-cyclonedx is not installed; skipping the SBOM." >&2
    exit 0
  fi
  echo "ERROR: cargo-cyclonedx is not installed. Run 'make sbom/install'." >&2
  exit 1
fi

mkdir -p -- "$output_dir"

# cargo-cyclonedx writes the file next to Cargo.toml. --no-build-deps leaves out
# build-only crates, since the SBOM describes what ships.
rm -f -- bom.json
cargo cyclonedx --format json --spec-version 1.5 --no-build-deps \
  --override-filename bom --quiet

if [[ ! -f bom.json ]]; then
  echo "ERROR: cargo-cyclonedx produced no bom.json." >&2
  exit 1
fi

# Move the file out of the source tree so the working tree stays clean.
mv -f -- bom.json "$output_dir/bom.json"
echo "SBOM written to $output_dir/bom.json"
