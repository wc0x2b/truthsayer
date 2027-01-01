# `just image` builds this from an unpacked release archive, so the image
# holds the same binary as the GitHub release.
FROM scratch

LABEL org.opencontainers.image.source="https://github.com/wc0x2b/truthsayer"
LABEL org.opencontainers.image.description="Check the numbers in your Markdown docs against the data files they come from"
LABEL org.opencontainers.image.licenses="MIT OR Apache-2.0"

COPY truthsayer /usr/bin/truthsayer
COPY LICENSE-APACHE LICENSE-MIT /usr/share/licenses/truthsayer/

WORKDIR /work
ENTRYPOINT ["/usr/bin/truthsayer"]
