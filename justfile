check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

run:
    cargo run -p dunlin -- --fake

shot path:
    scripts/shot.sh {{path}}
