#!/bin/sh
set -eu
[ -f /.dockerenv ] && [ -f /opt/unleech-test-sandbox ] && [ "${UNLEECH_TEST_SANDBOX:-}" = 1 ] || exit 99
mkdir -p /tmp/work /tmp/home
cp -R /opt/unleech/. /tmp/work/
cd /tmp/work
mkdir /tmp/target
cargo fmt --check
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
cargo test --offline --locked --all-features
cargo build --offline --locked --release
cargo check --offline --locked --target x86_64-apple-darwin
cargo check --offline --locked --target aarch64-apple-darwin
python3 tests/terminal.py /tmp/target/release/unleech
