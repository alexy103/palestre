#!/usr/bin/env bash
# Démonstration pour le jury (Linux, macOS, Git Bash) : la suite de tests, puis un match entre deux agents .pbc.
# S'arrête à la première erreur.
set -e
cd "$(dirname "$0")"

echo "=== 1. Suite de tests ==="
cargo test --workspace --locked

echo "=== 2. Conformité de la VM sur le corpus ==="
cargo test -p conformance --test vm --locked -- --nocapture

echo "=== 3. Match : harvester.pbc (A) contre idler.pbc (B) ==="
cargo run --locked -p palestre -- match agents/harvester.pbc agents/idler.pbc
