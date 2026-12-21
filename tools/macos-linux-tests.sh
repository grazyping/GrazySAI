#!/usr/bin/env bash
# Linux runtime checks use their own environment, never the Darwin SDK/linker.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=0
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-7}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export PAINT_SETTINGS="$work/settings.ini"
echo "Linux — shared Rust tests"
cargo test --offline --locked --workspace -- --test-threads=1
cargo clippy --offline --locked --workspace --all-targets -- -D warnings
echo "Linux — GrazySAI self-test"
cargo run --offline --quiet --locked -p paint-app --bin GrazySAI -- --self-test "$work/report.txt"
test -s "$work/report.txt"
