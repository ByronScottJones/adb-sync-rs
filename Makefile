# adbsync Makefile. Layout follows agents/makefile.md: twelve sections, in order.
# Compatible with GNU Make 3.81 (the macOS default).

# ----------------------------------------------------------------------
# 1. System Guards & OS Diagnostics
# ----------------------------------------------------------------------
SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DELETE_ON_ERROR:
MAKEFLAGS += --warn-undefined-variables --no-builtin-rules

UNAME_S := $(shell uname -s)
UNAME_M := $(shell uname -m)

## Fail when a command is missing (use as: target: guard/tool-<command>)
guard/tool-%:
	@command -v $* >/dev/null 2>&1 || { echo "ERROR: '$*' is required but not installed."; exit 1; }

## Fail when a variable is empty (use as: target: guard/env-<VARIABLE>)
guard/env-%:
	@test -n "$($*)" || { echo "ERROR: variable '$*' must be set (make <target> $*=...)."; exit 1; }

# ----------------------------------------------------------------------
# 2. Environment & Variable Definitions
# ----------------------------------------------------------------------
# Identity
PROJECT_NAME ?= adbsync
VERSION := $(shell git describe --tags --always --dirty 2>/dev/null || echo unknown)

# Directories
BUILD_DIR ?= target
ARTIFACT_DIR ?= artifacts
BIN_DIR ?= $(BUILD_DIR)
SBOM_DIR ?= $(ARTIFACT_DIR)/sbom
REPORT_DIR ?= $(ARTIFACT_DIR)/reports

# Toolchain
CARGO ?= cargo
# Pinned so every machine builds the same SBOM (see sbom/install).
CARGO_CYCLONEDX_VERSION ?= 0.5.10
# Pinned so the Markdown lint gives the same result everywhere (see docs/check).
MARKDOWNLINT_VERSION ?= 0.24.0

# Build mode: debug or release
BUILD_TYPE ?= debug

# Arguments passed through to the application: make run ARGS="push ./src /sdcard/dst"
ARGS ?=

# Strict-mode switches, set by the ci/* targets
FROZEN ?=
WERROR ?=
CI ?=
CONFIRM ?=

# Derived: evaluated when a recipe runs so target-specific values apply
CARGO_LOCKED = $(if $(FROZEN),--locked,)
CARGO_COLOR = $(if $(CI),--color never,)
WERROR_ENV = $(if $(WERROR),RUSTFLAGS="-D warnings",)
CARGO_RUN = $(WERROR_ENV) $(CARGO)

# ----------------------------------------------------------------------
# 3. Auto-Generated Dependencies
# ----------------------------------------------------------------------
# toolchain-managed: Cargo owns the dependency graph and incremental builds.

# ----------------------------------------------------------------------
# 4. Help Target
# ----------------------------------------------------------------------
.DEFAULT_GOAL := help

## This help screen
help:
	@printf "Available targets:\n\n"
	@awk '/^[a-zA-Z\-_0-9%:\\\/]+/ { \
		helpMessage = match(lastLine, /^## (.*)/); \
		if (helpMessage) { \
			helpCommand = $$1; \
			helpMessage = substr(lastLine, RSTART + 3, RLENGTH); \
			gsub("\\\\", "", helpCommand); \
			gsub(":+$$", "", helpCommand); \
			printf "  \x1b[32;01m%-35s\x1b[0m %s\n", helpCommand, helpMessage; \
		} \
	} \
	{ lastLine = $$0 }' $(MAKEFILE_LIST) | sort -u
	@printf "\n"

# ----------------------------------------------------------------------
# 5. Core Build Pipeline
# ----------------------------------------------------------------------
## Fetch dependencies without building
deps: guard/tool-cargo
	$(CARGO) fetch --locked

## Build in BUILD_TYPE mode (default: debug)
build: build/$(BUILD_TYPE)

## Build the debug binary
build/debug: deps
	$(CARGO_RUN) build $(CARGO_LOCKED) $(CARGO_COLOR)
	@echo "Built $(BIN_DIR)/debug/$(PROJECT_NAME). Run it with: make run/debug ARGS=\"--help\""

## Build the optimized release binary
build/release: deps
	$(CARGO_RUN) build --release $(CARGO_LOCKED) $(CARGO_COLOR)
	@echo "Built $(BIN_DIR)/release/$(PROJECT_NAME). Run it with: make run/release ARGS=\"--help\""

## Install adbsync to CARGO_HOME/bin
install: deps
	$(CARGO) install --path . --locked

## Remove the installed adbsync binary
uninstall: guard/tool-cargo
	$(CARGO) uninstall $(PROJECT_NAME)

## Run the checks and build the debug binary
all: check build/debug

## Run adbsync in BUILD_TYPE mode (pass arguments with ARGS)
run: run/$(BUILD_TYPE)

## Build and run the debug binary
run/debug: build/debug
	@echo "Running $(BIN_DIR)/debug/$(PROJECT_NAME)"
	@$(BIN_DIR)/debug/$(PROJECT_NAME) $(ARGS)

## Build and run the release binary
run/release: build/release
	@echo "Running $(BIN_DIR)/release/$(PROJECT_NAME)"
	@$(BIN_DIR)/release/$(PROJECT_NAME) $(ARGS)

## Build API documentation
doc: guard/tool-cargo
	$(CARGO_RUN) doc --no-deps $(CARGO_LOCKED) $(CARGO_COLOR)

# ----------------------------------------------------------------------
# 6. QA, Linting, & Testing Suite
# ----------------------------------------------------------------------
## Format source with rustfmt
fmt: guard/tool-cargo
	$(CARGO) fmt --all

## Check formatting without writing changes
fmt/check: guard/tool-cargo
	$(CARGO) fmt --all -- --check

## Lint with clippy, warnings as errors
lint: guard/tool-cargo
	$(CARGO_RUN) clippy --workspace --all-targets --all-features $(CARGO_LOCKED) $(CARGO_COLOR) -- -D warnings

## Run all tests (unit, integration, spec, docs)
test: test/unit test/integration test/doc

## Run unit tests only
test/unit: guard/tool-cargo
	$(CARGO_RUN) test --workspace --lib --bins --all-features $(CARGO_LOCKED) $(CARGO_COLOR)

## Run integration tests (need python3 for the fake adb)
test/integration: guard/tool-cargo guard/tool-python3
	$(CARGO_RUN) test --workspace --test '*' --all-features $(CARGO_LOCKED) $(CARGO_COLOR)

## Run documentation tests
test/doc: guard/tool-cargo
	$(CARGO_RUN) test --workspace --doc --all-features $(CARGO_LOCKED) $(CARGO_COLOR)

## Write an HTML coverage report (needs cargo-llvm-cov)
coverage: guard/tool-cargo-llvm-cov
	$(CARGO) llvm-cov --workspace --all-features --html --output-dir "$(REPORT_DIR)/coverage"
	@echo "Coverage report: $(REPORT_DIR)/coverage/html/index.html"

## Check dependencies for advisories, licenses, bans, and sources
deny: guard/tool-cargo-deny
	$(CARGO) deny check

## Run the format, lint, and test checks
check: fmt/check lint test

## Print the merge facts for each changelog entry, read from git in UTC
changelog/status:
	@scripts/changelog-status.sh

## Check the living documents: Markdown lint, the handoff items table and tool tests, then tests/docs.rs and tests/spec.rs
docs/check: guard/tool-npx guard/tool-cargo guard/tool-python3
	@output="$$(npx --yes markdownlint-cli2@$(MARKDOWNLINT_VERSION) 2>&1)" && status=0 || status=$$?; \
		printf '%s\n' "$$output"; \
		[ "$$status" -eq 0 ] || exit "$$status"; \
		printf '%s\n' "$$output" | grep -Eq 'Linting: [1-9]' \
			|| { echo "ERROR: markdownlint checked no files; fix globs in .markdownlint-cli2.jsonc."; exit 1; }
	python3 scripts/handoff.py check
	python3 -m unittest discover -s scripts -p 'test_*.py'
	$(CARGO_RUN) test --workspace --test docs --test spec --all-features $(CARGO_LOCKED) $(CARGO_COLOR)

## Print the current UTC time; with ARGS=--apply, write it into the three document stamps
docs/stamp:
	@scripts/docs-stamp.sh $(ARGS)

# ----------------------------------------------------------------------
# 7. Container & DevOps Commands
# ----------------------------------------------------------------------
# Not applicable: adbsync is a command line tool with no container image.

# ----------------------------------------------------------------------
# 8. Database Management
# ----------------------------------------------------------------------
# Not applicable: adbsync has no database.

# ----------------------------------------------------------------------
# 9. Release & Artifact Packaging
# ----------------------------------------------------------------------
## Build the release binary and copy it to the artifact directory. The binary
## embeds the full SBOM, so ADBSYNC_SBOM=full makes build.rs fail without
## cargo-cyclonedx instead of falling back to the minimal one.
release/package: export ADBSYNC_SBOM := full
release/package: guard/tool-cargo-cyclonedx build/release guard/env-ARTIFACT_DIR
	mkdir -p -- "$(ARTIFACT_DIR)"
	cp -- "$(BIN_DIR)/release/$(PROJECT_NAME)" "$(ARTIFACT_DIR)/$(PROJECT_NAME)-$(VERSION)-$(UNAME_S)-$(UNAME_M)"
	@$(MAKE) --no-print-directory sbom-for-release
	@echo "Packaged $(ARTIFACT_DIR)/$(PROJECT_NAME)-$(VERSION)-$(UNAME_S)-$(UNAME_M)"

## Write SHA-256 checksums next to the packaged artifacts
release/checksums: guard/env-ARTIFACT_DIR
	@scripts/checksums.sh write "$(ARTIFACT_DIR)"
	@echo "Checksums: $(ARTIFACT_DIR)/SHA256SUMS"

## Verify the packaged artifacts against SHA256SUMS
release/verify: guard/env-ARTIFACT_DIR
	@scripts/checksums.sh verify "$(ARTIFACT_DIR)"

## Print every library the shipped binary depends on, as "name  version"
libs-version: deps
	@scripts/libs-version.sh $(CARGO_LOCKED)

## Write a CycloneDX SBOM to artifacts/sbom/bom.json
sbom: deps guard/env-SBOM_DIR
	@scripts/sbom.sh "$(SBOM_DIR)"

## Install the pinned SBOM tool, cargo-cyclonedx
sbom/install: guard/tool-cargo
	$(CARGO) install cargo-cyclonedx --version "$(CARGO_CYCLONEDX_VERSION)" --locked

# Writes the SBOM next to the package; a missing tool only warns here.
sbom-for-release:
	@scripts/sbom.sh "$(ARTIFACT_DIR)" --skip-if-missing

# ----------------------------------------------------------------------
# 10. CI/CD Strict Pipelines
# ----------------------------------------------------------------------
## CI: fetch dependencies from the lock file only
ci/deps: FROZEN=1
ci/deps: deps

## CI: check formatting and lint with warnings as errors
ci/lint: WERROR=1 FROZEN=1
ci/lint: fmt/check lint docs/check

## CI: audit dependencies (needs cargo-deny)
ci/audit: deny

## CI: run all tests with warnings as errors
ci/test: WERROR=1 FROZEN=1
ci/test: test

## CI: build the release binary from the lock file
ci/build: WERROR=1 FROZEN=1
ci/build: build/release

## CI: package the release binary and write checksums
ci/package: FROZEN=1
ci/package: release/package release/checksums

## CI: run every strict check, build, and package step
ci/all: ci/deps ci/lint ci/audit ci/test ci/build ci/package

# ----------------------------------------------------------------------
# 11. Housekeeping
# ----------------------------------------------------------------------
## Remove build outputs, reports, and the SBOM
clean: guard/env-BUILD_DIR guard/env-ARTIFACT_DIR
	rm -rf -- "$(BUILD_DIR)" "$(ARTIFACT_DIR)"
	@echo "Removed $(BUILD_DIR) and $(ARTIFACT_DIR)"

## Remove everything clean removes, plus stray SBOM output in the source tree
distclean: clean
	rm -f -- bom.json
	@echo "Removed generated files"

## Remove everything above and the pinned SBOM tool (CONFIRM=yes)
purge: guard/env-CONFIRM
	@test "$(CONFIRM)" = "yes" || { echo "ERROR: set CONFIRM=yes to purge."; exit 1; }
	@$(MAKE) --no-print-directory distclean
	@if $(CARGO) install --list | grep -q '^cargo-cyclonedx '; then \
		echo "Removing cargo-cyclonedx"; $(CARGO) uninstall cargo-cyclonedx; \
	else echo "cargo-cyclonedx is not installed"; fi

# ----------------------------------------------------------------------
# 12. Phony Declarations
# ----------------------------------------------------------------------
.PHONY: help
.PHONY: deps build build/debug build/release install uninstall all doc
.PHONY: run run/debug run/release
.PHONY: fmt fmt/check lint test test/unit test/integration test/doc coverage deny check changelog/status docs/check docs/stamp
.PHONY: release/package release/checksums release/verify libs-version sbom sbom/install sbom-for-release
.PHONY: ci/deps ci/lint ci/audit ci/test ci/build ci/package ci/all
.PHONY: clean distclean purge
