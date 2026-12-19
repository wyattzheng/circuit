#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p dist
node apps/am-bench/records.mjs
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" cargo build --locked --release --target wasm32-unknown-unknown -p am-bench --lib
cargo run --locked --quiet -p am-bench --example attributes | node apps/am-bench/build.mjs
wc -c dist/am-bench.html
