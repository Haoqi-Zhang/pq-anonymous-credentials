#!/bin/sh
# Builds the Rust static library for the app. Xcode runs this before compiling the app.
# Cargo runs in a clean environment, so Xcode's iOS SDK settings cannot leak into the
# host build scripts, and with --locked, so Cargo.lock is never changed.
set -eu
cd "$(dirname "$0")/bench-ffi"
exec env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/usr/bin:/bin" \
    cargo build --release --locked --target aarch64-apple-ios
