#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p dist
case "${1:-}" in
  '') set -- --wired; output=dist/am-bench.html ;;
  --compare) set --; output=dist/am-comparison.html; node apps/am-bench/records.mjs ;;
  *) echo 'usage: ./build.sh [--compare]' >&2; exit 2 ;;
esac
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --locked --release --target wasm32-unknown-unknown -p am-bench --lib
cargo run --locked --quiet -p am-bench --example attributes -- "$@" | node apps/am-bench/build.mjs "$@"
wc -c "$output"
