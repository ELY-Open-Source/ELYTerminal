#!/bin/sh
# Shared metadata and payload for Linux packages.
set -eu
export LC_ALL=C
umask 022

linux_lock=target/linux.lock

# Every container is named from the lock's token, so the lock outlives none of them.
linux_run() {
    [ -n "${LINUX_LOCK:-}" ] || { echo "linux-packaging: a container started without $linux_lock" >&2; exit 1; }
    linux_name=elyterminal-linux-$LINUX_LOCK-$(wc -l < "$linux_lock/containers" | tr -d ' ')
    echo "$linux_name" >> "$linux_lock/containers"
    docker run --rm --init --name "$linux_name" -e LINUX_LOCK --user "$(id -u):$(id -g)" \
        --network "${LINUX_DOCKER_NETWORK:-bridge}" -v "$PWD:/src" -w /src \
        -e http_proxy -e https_proxy -e no_proxy -e HTTP_PROXY -e HTTPS_PROXY -e NO_PROXY "$@"
}

# An entry runs under its caller's lock when LINUX_LOCK is that lock's token, or takes the lock.
linux_lock() {
    if [ -n "${LINUX_LOCK:-}" ]; then
        [ "$(cat "$linux_lock/token" 2>/dev/null)" = "$LINUX_LOCK" ] && return
        echo "linux-packaging: LINUX_LOCK is not the token in $linux_lock; unset it to take the lock" >&2
        exit 1
    fi
    mkdir -p target
    if ! mkdir "$linux_lock"; then
        echo "linux-packaging: $linux_lock is held, its containers: $(cat "$linux_lock/containers" 2>/dev/null | tr '\n' ' '); another Linux build runs in this checkout, or one ended without releasing it: if none runs and docker ps -a shows none of those containers, remove $linux_lock" >&2
        exit 1
    fi
    LINUX_LOCK=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
    export LINUX_LOCK
    echo "$LINUX_LOCK" > "$linux_lock/token"
    : > "$linux_lock/containers"
    linux_holder=1
    trap linux_exit EXIT
    trap 'exit 1' HUP INT TERM
}

# The lock goes only once Docker shows every container started under it gone.
linux_exit() {
    [ -z "${work:-}" ] || rm -rf "$work"
    [ -n "${linux_holder:-}" ] || return 0
    names=$(cat "$linux_lock/containers")
    if [ -n "$names" ]; then
        for name in $names; do docker rm -f "$name" >/dev/null 2>&1 || true; done
        if ! left=$(docker ps -a --filter "name=elyterminal-linux-$LINUX_LOCK" --format '{{.Names}}'); then
            echo "linux-packaging: docker ps failed, so $linux_lock stays; its containers may still run: $(echo "$names" | tr '\n' ' ')" >&2
            exit 1
        fi
        if [ -n "$left" ]; then
            echo "linux-packaging: $linux_lock stays; these containers still exist: $(echo "$left" | tr '\n' ' ')" >&2
            exit 1
        fi
    fi
    rm -rf "$linux_lock"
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
    linux_lock
    if [ -z "${LINUX_BINARY:-}" ]; then
        if [ -n "${1:-}" ] && [ "$(uname -m)" != "$1" ]; then
            echo "linux-packaging: this format supports $1 only; use linux-tar.sh for ARM64" >&2
            exit 1
        fi
        scripts/linux-build.sh
        linux_run \
            -e LINUX_BINARY=/src/target/release/elyterminal \
            -e LINUX_HOST_ARCH="$(uname -m)" \
            "$(cat "$linux_lock/image")" "scripts/$(basename "$0")"
        exit
    fi
    linux_require readelf objdump
    linux_version
    out=${LINUX_OUT_DIR:-"$PWD/target/release"}
    mkdir -p "$out"
    out=$(cd "$out" && pwd)
    binary=${LINUX_BINARY:-"$PWD/target/release/elyterminal"}
    [ -x "$binary" ] || { echo "linux-packaging: no executable at $binary" >&2; exit 1; }
    binary=$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")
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
    work=$(mktemp -d)
    trap linux_exit EXIT
    trap 'exit 1' HUP INT TERM
    echo "linux-packaging: $version $arch, glibc $glibc or later"
}

linux_stage() {
    dest=$1
    install -Dm755 "$binary" "$dest/usr/bin/elyterminal"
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
