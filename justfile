run: 
    cargo run

build:
    cargo build

test:
    cargo test -- --show-output

wtest:
    cargo watch -x 'test -- --show-output'

format:
    cargo fmt

lint:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

check:
    bacon

completions:
    UPDATE_COMPLETIONS=1 cargo test generated_files

release version: (_check version) (_publish version)

_check version:
    test "$(git branch --show-current)" = main
    git fetch -q --tags origin && git merge-base --is-ancestor origin/main HEAD
    ! git status --porcelain | grep -vE '^ M Cargo\.(toml|lock)$'
    ! git rev-parse -q --verify v{{version}}
    cargo set-version {{version}}
    cargo test --locked
    nix build --no-link
    CARGO_TARGET_DIR=target/publish cargo publish --dry-run --locked --allow-dirty

[confirm("Publish to crates.io and push? This cannot be undone. [y/N]")]
_publish version:
    git diff --quiet || git commit -am "release version {{version}}"
    cargo publish --locked --no-verify
    git tag v{{version}}
    git push origin main v{{version}}
