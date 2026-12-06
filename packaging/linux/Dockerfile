FROM rust:1.100.1-bookworm AS rust
FROM ubuntu:22.04

COPY --from=rust /usr/local/cargo /usr/local/cargo
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
ENV PATH=/usr/local/cargo/bin:$PATH RUSTUP_HOME=/usr/local/rustup CARGO_FORK_AUTO_UPDATE=0
RUN sed -i 's|http://|https://|g' /etc/apt/sources.list \
 && apt-get update -o APT::Update::Error-Mode=any -o Acquire::Retries=3 \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends -o Acquire::Retries=3 \
    build-essential ca-certificates curl pkg-config libwayland-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libxcb1-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev \
    dpkg-dev rpm patchelf file xz-utils desktop-file-utils shellcheck lintian xvfb \
 && rm -rf /var/lib/apt/lists/* \
 && rustup component add clippy llvm-tools rustfmt
# huacnlee's cargo, pinned and checked against its release's SHA256SUMS, replaces rustup's proxy.
RUN set -eu; \
    case $(uname -m) in x86_64) arch=x86_64 ;; aarch64) arch=aarch64 ;; \
        *) echo "packaging/linux/Dockerfile: no huacnlee cargo for $(uname -m)" >&2; exit 1 ;; esac; \
    asset=cargo-0.103.0-2-$arch-unknown-linux-gnu.tar.gz; \
    base=https://github.com/huacnlee/cargo/releases/download/v0.103.0-2; \
    work=$(mktemp -d); \
    curl -fsSL --proto '=https' -o "$work/$asset" "$base/$asset" \
        || { echo "packaging/linux/Dockerfile: download of $asset failed" >&2; exit 1; }; \
    curl -fsSL --proto '=https' -o "$work/SHA256SUMS" "$base/SHA256SUMS" \
        || { echo "packaging/linux/Dockerfile: download of SHA256SUMS failed" >&2; exit 1; }; \
    expected=$(awk -v name="$asset" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS"); \
    actual=$(sha256sum "$work/$asset" | cut -d' ' -f1); \
    echo "packaging/linux/Dockerfile: $asset sha256 $actual"; \
    [ -n "$expected" ] && [ "$actual" = "$expected" ] \
        || { echo "packaging/linux/Dockerfile: $asset sha256 $actual, SHA256SUMS says '$expected'" >&2; exit 1; }; \
    tar -xzf "$work/$asset" -C "$work" cargo; \
    rm -f /usr/local/cargo/bin/cargo; \
    install -m755 "$work/cargo" /usr/local/cargo/bin/cargo; \
    rm -rf "$work"
RUN version=$(cargo --version) && echo "$version" && case $version in *huacnlee*) ;; \
    *) echo "packaging/linux/Dockerfile: cargo is not huacnlee's: $version" >&2; exit 1 ;; esac
WORKDIR /src
