FROM rust:1.100.1-bookworm AS rust
FROM ubuntu:22.04

COPY --from=rust /usr/local/cargo /usr/local/cargo
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
ENV PATH=/usr/local/cargo/bin:$PATH RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo \
    CARGO_FORK_AUTO_UPDATE=0
RUN sed -i 's|http://|https://|g' /etc/apt/sources.list \
 && apt-get update -o APT::Update::Error-Mode=any -o Acquire::Retries=3 \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends -o Acquire::Retries=3 \
    build-essential ca-certificates curl pkg-config libwayland-dev libxkbcommon-dev \
    libxkbcommon-x11-dev libxcb1-dev libx11-xcb-dev libfontconfig-dev libfreetype-dev \
    dpkg-dev git rpm patchelf file xz-utils desktop-file-utils shellcheck lintian xvfb \
 && rm -rf /var/lib/apt/lists/* \
 && rustup component add clippy llvm-tools rustfmt
# huacnlee's cargo replaces rustup's proxy: https://huacnlee.github.io/cargo/
RUN curl -fsSLo /tmp/cargo-install.sh https://huacnlee.github.io/cargo/install.sh \
 && sh /tmp/cargo-install.sh --no-guard \
 && rm /tmp/cargo-install.sh
RUN version=$(cargo --version) && echo "$version" && case $version in *huacnlee*) ;; \
    *) echo "packaging/linux/Dockerfile: cargo is not huacnlee's: $version" >&2; exit 1 ;; esac
WORKDIR /src
