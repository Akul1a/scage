#!/usr/bin/env sh
# Install scage from source into PREFIX (default /usr/local).
set -eu

PREFIX="${PREFIX:-/usr/local}"

command -v cargo >/dev/null 2>&1 || {
    echo "error: cargo not found; install Rust via rustup first" >&2
    exit 1
}

echo "==> building scage (release)"
cargo build --release

echo "==> installing to $PREFIX/bin/scage"
install -Dm755 target/release/scage "$PREFIX/bin/scage"

echo "==> done: $(scage --version 2>/dev/null || "$PREFIX/bin/scage" --version)"
