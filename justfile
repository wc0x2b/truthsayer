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

# Build the container image of a release from its archive in
# target/release-assets/, which `release-assets` writes. Give the tag of the
# release, as `v0.1.0`.
image tag:
    #!/usr/bin/env bash
    set -euo pipefail
    tag={{quote(tag)}}
    context=target/image
    rm -rf "$context"
    mkdir -p "$context"
    tar -xzf "target/release-assets/truthsayer-$tag-x86_64-unknown-linux-musl.tar.gz" -C "$context"
    image="ghcr.io/wc0x2b/truthsayer:${tag#v}"
    docker build --platform linux/amd64 --file Dockerfile --tag "$image" "$context"
    docker run --rm "$image" --version
