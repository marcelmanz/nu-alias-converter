run: 
    cargo run

build:
    cargo build

test:
    cargo test -- --show-output

wtest:
    cargo watch -x 'test -- --show-output'

check:
    bacon

release version:
    #!/usr/bin/env bash
    set -euo pipefail

    fail() { echo "Error: $1" >&2; exit 1; }

    git fetch --quiet --tags origin
    [ "$(git branch --show-current)" = main ] || fail "not on main"
    git merge-base --is-ancestor origin/main HEAD || fail "main is behind origin, pull first"
    [ -z "$(git status --porcelain | grep -vE '^ M Cargo\.(toml|lock)$')" ] || fail "uncommitted changes"
    [ -z "$(git tag --list 'v{{ version }}')" ] || fail "v{{ version }} already exists"

    cargo set-version '{{ version }}'
    cargo test --locked
    nix build --no-link
    CARGO_TARGET_DIR=target/publish cargo publish --dry-run --locked --allow-dirty

    git --no-pager diff -- Cargo.toml
    read -rp "Publish {{ version }} to crates.io and push it? This cannot be undone. [y/N] " answer
    [ "$answer" = y ] || fail "release cancelled, the version bump is still in the working tree"

    git diff --quiet || git commit --all --message "release version {{ version }}"
    CARGO_TARGET_DIR=target/publish cargo publish --locked --no-verify
    git tag 'v{{ version }}'
    git push origin main 'v{{ version }}'
