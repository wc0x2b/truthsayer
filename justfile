build:
    cargo build --release

test: build
    cargo test --release

lint:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings

# Build the binary of a release, which takes longer to compile
dist:
    cargo build --profile dist --locked

# Put the archive of a release in target/release-assets/. Give the tag of the
# release, as `v0.1.0`.
release-assets tag: dist
    #!/usr/bin/env bash
    set -euo pipefail
    tag={{quote(tag)}}
    target=x86_64-unknown-linux-musl
    out=target/release-assets
    rm -rf "$out"
    mkdir -p "$out"
    tar -czf "$out/truthsayer-$tag-$target.tar.gz" \
        -C "target/$target/dist" truthsayer \
        -C "{{justfile_directory()}}" README.md LICENSE-APACHE LICENSE-MIT skills/truthsayer
    ls "$out"
