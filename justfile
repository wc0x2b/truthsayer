build:
    cargo build --release

test: build
    cargo test --release

lint:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
