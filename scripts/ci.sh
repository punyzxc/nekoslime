#!/usr/bin/env bash
# Checks of the crates without the engine: rules, levels, saves, jelly. Runs on any system, no graphics needed.
set -euo pipefail
cd "$(dirname "$0")/.."
pure=(--workspace --exclude neko_app)
cargo fmt --all --check
cargo clippy --locked "${pure[@]}" --all-targets -- -D warnings
cargo test --locked "${pure[@]}"
