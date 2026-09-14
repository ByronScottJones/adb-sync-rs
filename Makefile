CARGO ?= cargo
BIN ?= adbsync

.DEFAULT_GOAL := help

.PHONY: all deps build release run test fmt fmt-check clippy check doc audit install uninstall clean help

## Run the full check suite and build the debug binary
all: check build

## Fetch dependencies without building
deps:
	$(CARGO) fetch --locked

## Build the debug binary
build:
	$(CARGO) build

## Build the optimized release binary
release:
	$(CARGO) build --release

## Run adbsync (pass args with ARGS="push ./src /sdcard/dst")
run:
	$(CARGO) run -- $(ARGS)

## Run the test suite
test:
	$(CARGO) test

## Format source with rustfmt
fmt:
	$(CARGO) fmt

## Check formatting without writing changes
fmt-check:
	$(CARGO) fmt --check

## Lint with clippy, warnings as errors
clippy:
	$(CARGO) clippy --all-targets --all-features -- -D warnings

## Run the full pre-commit check suite (fmt-check, clippy, test)
check: fmt-check clippy test

## Build API documentation
doc:
	$(CARGO) doc --no-deps

## Scan dependencies for known vulnerabilities (requires cargo-audit)
audit:
	$(CARGO) audit

## Install adbsync to CARGO_HOME/bin
install:
	$(CARGO) install --path . --locked

## Remove the installed adbsync binary
uninstall:
	$(CARGO) uninstall $(BIN)

## Remove build artifacts
clean:
	$(CARGO) clean

## This help screen
help:
	@printf "Available targets:\n\n"
	@awk '/^[a-zA-Z\-_0-9%:\\]+/ { \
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
