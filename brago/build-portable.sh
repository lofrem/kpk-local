#!/usr/bin/env bash
set -euo pipefail

# Переносимая сборка под Linux x86_64 с минимальной glibc 2.17.
# Нужны: rustup, cargo-zigbuild и zig в PATH.
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.17

cp target/x86_64-unknown-linux-gnu/release/da-counter ./da-counter
chmod +x ./da-counter

echo "Готово: $(pwd)/da-counter"
