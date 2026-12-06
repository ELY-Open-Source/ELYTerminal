#!/bin/sh
# Shared metadata and payload for Linux packages.
set -eu
export LC_ALL=C
umask 022
. scripts/receipt.sh

linux_run() {
    docker run --rm --user "$(id -u):$(id -g)" \
        --network "${LINUX_DOCKER_NETWORK:-bridge}" -v "$PWD:/src" -w /src \
        -e http_proxy -e https_proxy -e no_proxy -e HTTP_PROXY -e HTTPS_PROXY -e NO_PROXY "$@"
}

# The release image, from packaging/linux/Dockerfile.
linux_image() {
    case $(uname -m) in
        x86_64|aarch64|arm64) ;;
        *) echo "linux-build: only native x86_64 and ARM64 builds are supported" >&2; exit 1 ;;
    esac
    docker build --network "${LINUX_DOCKER_NETWORK:-default}" \
        --build-arg http_proxy --build-arg https_proxy --build-arg no_proxy \
        --build-arg HTTP_PROXY --build-arg HTTPS_PROXY --build-arg NO_PROXY \
        -t elyterminal-release packaging/linux
    mkdir -p target/release target/linux-cargo
}

# Runs a script from stdin in the release image, with the build's cargo home.
linux_run_build() {
    linux_run -i -e CARGO_HOME=/src/target/linux-cargo -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
        "$@" elyterminal-release sh -eu
}

# In the image: one release build, pinned once; sets pinned, a private copy, and pinned_sha256.
linux_build() {
    cargo_version=$(cargo --version)
    echo "linux-build: $cargo_version"
    case $cargo_version in *huacnlee*) ;; *) echo "linux-build: cargo is not huacnlee's" >&2; exit 1 ;; esac
    commit=$(receipt_source)
    stamp=$(mktemp)
    cargo clean --release -p elyterminal
    cargo build --release --locked
    # huacnlee's cargo always writes ./target.
    [ -n "$(find target/release/elyterminal -newer "$stamp")" ] || {
        echo "linux-build: target/release/elyterminal is older than this build" >&2; exit 1
    }
    pinned_sha256=$(receipt_sha256 target/release/elyterminal)
    receipt_write target/release/elyterminal "$commit" "$pinned_sha256"
    pinned=$(mktemp -d)/elyterminal
    install -m755 target/release/elyterminal "$pinned"
    receipt_match "$pinned" "$pinned_sha256" "linux-build: pinned"
}

linux_require() {
    for tool do
        command -v "$tool" >/dev/null 2>&1 || {
            echo "linux-packaging: missing $tool; see packaging/linux/README.md" >&2
            exit 1
        }
    done
}

linux_version() {
    version=$(sed -n '/^\[package\]/,/^\[/s/^version = "\([^"]*\)"$/\1/p' Cargo.toml)
    case $version in
        ''|*[!0-9.]*) echo "linux-packaging: unsupported Cargo version $version" >&2; exit 1 ;;
    esac
}

linux_init() {
    if [ -z "${LINUX_BINARY:-}" ]; then
        if [ -n "${1:-}" ] && [ "$(uname -m)" != "$1" ]; then
            echo "linux-packaging: this format supports $1 only; use linux-tar.sh for ARM64" >&2
            exit 1
        fi
        linux_image
        linux_run_build -e LINUX_SCRIPT="scripts/$(basename "$0")" -e LINUX_HOST_ARCH="$(uname -m)" <<'EOF'
. scripts/linux-common.sh
linux_build
LINUX_BINARY=$pinned LINUX_SHA256=$pinned_sha256 "$LINUX_SCRIPT"
EOF
        exit
    fi
    linux_require readelf objdump
    linux_version
    out=${LINUX_OUT_DIR:-"$PWD/target/release"}
    mkdir -p "$out"
    out=$(cd "$out" && pwd)
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    trap 'exit 1' HUP INT TERM
    format=$(basename "$0" .sh)
    if [ -n "${LINUX_SHA256:-}" ]; then
        # The run that built it pinned LINUX_BINARY, a private copy, to LINUX_SHA256.
        binary=$LINUX_BINARY
        pinned_sha256=$LINUX_SHA256
        receipt_match "$binary" "$pinned_sha256" "$format: the run's"
    else
        binary=$work/elyterminal
        install -m755 "$LINUX_BINARY" "$binary"
        receipt_check "$binary" "$LINUX_BINARY.receipt"
        pinned_sha256=$receipt_pinned
    fi
    machine=$(readelf -h "$binary" | sed -n 's/.*Machine: *//p')
    case $machine in
        *X86-64*) arch=x86_64 ;;
        AArch64) arch=aarch64 ;;
        *) echo "linux-packaging: unsupported ELF machine $machine" >&2; exit 1 ;;
    esac
    if [ -n "${1:-}" ] && [ "$arch" != "$1" ]; then
        echo "linux-packaging: this format requires $1, found $arch" >&2
        exit 1
    fi
    glibc=$(objdump -T "$binary" | sed -n 's/.*GLIBC_\([0-9][0-9.]*\).*/\1/p' | sort -Vu | tail -n 1)
    [ -n "$glibc" ] || { echo "linux-packaging: ELF has no glibc requirements" >&2; exit 1; }
    newest=$(printf '%s\n' 2.35 "$glibc" | sort -V | tail -n 1)
    [ "$newest" = 2.35 ] || {
        echo "linux-packaging: binary requires glibc $glibc, above the 2.35 baseline" >&2; exit 1
    }
    id=com.zacharyzhang.elyterminal
    echo "linux-packaging: $version $arch, glibc $glibc or later"
}

linux_stage() {
    dest=$1
    install -Dm755 "$binary" "$dest/usr/bin/elyterminal"
    receipt_match "$dest/usr/bin/elyterminal" "$pinned_sha256" "$format: staged"
    install -Dm644 "packaging/linux/$id.desktop" "$dest/usr/share/applications/$id.desktop"
    install -Dm644 assets/icons/elyterminal.svg "$dest/usr/share/icons/hicolor/scalable/apps/$id.svg"
    docs=$dest/usr/share/doc/elyterminal
    install -Dm644 LICENSE "$docs/copyright"
    install -m644 LICENSE-GHOSTTY "$docs/"
    install -m644 packaging/linux/FreeType-LICENSE.txt "$docs/"
    install -m644 vendor/xim-ctext/tables/LICENSE "$docs/libX11-lcUniConv"
    install -m644 assets/fonts/*LICENSE.txt "$docs/"
    install -m644 assets/themes/LICENSE "$docs/themes-LICENSE"
    install -d "$dest/usr/share/man/man1"
    gzip -9 -n -c packaging/linux/elyterminal.1 > "$dest/usr/share/man/man1/elyterminal.1.gz"
}
