#!/bin/sh
# One build on Ubuntu 22.04, which every Linux format uses.
set -eu
cd "$(dirname "$0")/.."
. scripts/linux-common.sh
case $(uname -m) in
    x86_64|aarch64|arm64) ;;
    *) echo "linux-build: only native x86_64 and ARM64 builds are supported" >&2; exit 1 ;;
esac
linux_lock
docker build --network "${LINUX_DOCKER_NETWORK:-default}" \
    --build-arg http_proxy --build-arg https_proxy --build-arg no_proxy \
    --build-arg HTTP_PROXY --build-arg HTTPS_PROXY --build-arg NO_PROXY \
    --iidfile "$linux_lock/image" -t elyterminal-release packaging/linux
image=$(cat "$linux_lock/image")
mkdir -p target/release target/linux-cargo target/linux-build
output=target/linux-build/release/elyterminal
rm -f "$output"
# huacnlee's cargo writes ./target, so the image's own target is mounted there.
linux_run -i \
    -v "$PWD/target/linux-build:/src/target" -v "$PWD/target/linux-cargo:/cargo" -e CARGO_HOME=/cargo \
    -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    "$image" sh -eu <<'EOF'
version=$(cargo --version)
echo "linux-build: $version"
case $version in
    *huacnlee*) ;;
    *) echo "linux-build: the build container's cargo is not huacnlee's: $version" >&2; exit 1 ;;
esac
date -u '+linux-build: cargo build starts %Y-%m-%dT%H:%M:%SZ'
cargo build --release --locked
EOF
[ -f "$output" ] || { echo "linux-build: the build left no binary at $output" >&2; exit 1; }
install -m755 "$output" target/release/elyterminal
echo "linux-build: built $output in image $image, copied to target/release/elyterminal"
