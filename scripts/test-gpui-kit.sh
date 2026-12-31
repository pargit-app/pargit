#!/usr/bin/env bash
# Runs GPUI Kit's tests on the GPUI `main` that Pargit builds (ADR 0011).
#
#   scripts/test-gpui-kit.sh [cargo test options] [-- test harness options and name filters]
#
# vendor/gpui-kit is its own workspace, so this builds it apart from Pargit, in target/kit.
# It resolves GPUI the way Pargit does:
# with the `[patch.crates-io]` section of Pargit's Cargo.toml, and with Pargit's Cargo.lock as the starting lockfile.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

mkdir -p target/kit
# The section runs from its header to the next table header.
awk '/^\[patch\.crates-io\]/ { copying = 1; print; next } /^\[/ { copying = 0 } copying' Cargo.toml > target/kit/patch.toml
# Kept between runs, so that Kit's own dependencies resolve once; refreshed when Pargit's lockfile changes.
if [[ ! -f vendor/gpui-kit/Cargo.lock || Cargo.lock -nt vendor/gpui-kit/Cargo.lock ]]; then
    cp Cargo.lock vendor/gpui-kit/Cargo.lock
fi

cargo_options=()
while (($#)) && [[ $1 != -- ]]; do
    cargo_options+=("$1")
    shift
done
if (($#)); then
    shift
fi

CARGO_TARGET_DIR=target/kit cargo --config target/kit/patch.toml test \
    --manifest-path vendor/gpui-kit/Cargo.toml --workspace \
    --features gpui-kit/test-support,gpui-kit/component \
    "${cargo_options[@]}" -- "$@"
