#!/bin/sh
# Pre-review gate: build rules plus house rules.
set -euf
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --quiet
sh "$(dirname "$0")/lint.sh"
