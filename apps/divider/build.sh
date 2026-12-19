#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
cargo build --locked --release --target wasm32-unknown-unknown -p divider
mkdir -p dist
web=apps/divider/web
wasm=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/divider.wasm
tmp=$(mktemp dist/bench.XXXXXX)
trap 'rm -f "$tmp"' EXIT
{
  cat "$web/index.html"
  printf "\n<script>\n'use strict'\nconst binary='"
  base64 < "$wasm" | tr -d '\r\n'
  printf "'\n"
  echo 'const woodShader=`'
  cat packages/view/web/wood.glsl
  echo '`'
  cat packages/view/web/renderer.js "$web/app.js"
  printf '\n</script>\n</body>\n</html>\n'
} > "$tmp"
chmod 644 "$tmp"
mv "$tmp" dist/divider.html
wc -c dist/divider.html
