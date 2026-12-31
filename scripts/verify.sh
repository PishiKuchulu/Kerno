#!/usr/bin/env bash
set -euo pipefail

echo "==> Checking Cargo workspace metadata..."
cargo metadata --no-deps --format-version 1 >/dev/null

echo "==> Checking Rust formatting..."
cargo fmt --all -- --check

echo "==> Running Clippy..."
cargo clippy --workspace --all-targets -- -D warnings

echo "==> Building workspace..."
cargo build --workspace

echo "==> Running workspace tests..."
cargo test --workspace

if [ -d "apps/command-desktop/node_modules" ]; then
  echo "==> Running Desktop Frontend TypeScript check..."
  (cd apps/command-desktop && npm run typecheck)
fi

echo "All verification gates passed."
