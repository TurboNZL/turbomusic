#!/usr/bin/env bash
# Builds the part of the Rust core the browser app uses into apps/web/src/core/turbomusic.wasm. The result is committed, so building the web app needs no
# Rust. Run it after changing native/core or native/browser; `.github/workflows/native.yml` fails when the committed file is not what the source gives.
set -euo pipefail
cd "$(dirname "$0")/../native"
# no paths of this computer in the file, and the same bytes on every computer
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/native"$'\x1f'"--remap-path-prefix=$(rustc --print sysroot)=/rust"
cargo build --locked -p turbomusic-browser --profile browser --target wasm32-unknown-unknown
mkdir -p ../apps/web/src/core
cp target/wasm32-unknown-unknown/browser/turbomusic_browser.wasm ../apps/web/src/core/turbomusic.wasm
ls -l ../apps/web/src/core/turbomusic.wasm
