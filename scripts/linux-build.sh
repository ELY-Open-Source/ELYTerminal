#!/bin/sh
# One build on Ubuntu 22.04, which every Linux format uses.
set -eu
cd "$(dirname "$0")/.."
. scripts/linux-common.sh
case $(uname -m) in
    x86_64|aarch64|arm64) ;;
    *) echo "linux-build: only native x86_64 and ARM64 builds are supported" >&2; exit 1 ;;
esac
docker build --network "${LINUX_DOCKER_NETWORK:-default}" \
    --build-arg http_proxy --build-arg https_proxy --build-arg no_proxy \
    --build-arg HTTP_PROXY --build-arg HTTPS_PROXY --build-arg NO_PROXY \
    -t elyterminal-release packaging/linux
mkdir -p target/release target/linux-cargo
# huacnlee's cargo always writes target/release; the stamp proves this build wrote it, the receipt what.
LINUX_COMMIT=$(receipt_commit)
export LINUX_COMMIT
linux_run -i -e LINUX_COMMIT \
    -e CARGO_HOME=/src/target/linux-cargo -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    elyterminal-release sh -eu <<'EOF'
version=$(cargo --version)
echo "linux-build: $version"
case $version in *huacnlee*) ;; *) echo "linux-build: cargo is not huacnlee's" >&2; exit 1 ;; esac
stamp=target/linux-build-start
touch "$stamp"
cargo clean --release -p elyterminal
cargo build --release --locked
[ target/release/elyterminal -nt "$stamp" ] || {
    echo "linux-build: target/release/elyterminal is older than this build" >&2; exit 1
}
. scripts/receipt.sh
receipt_write target/release/elyterminal "$LINUX_COMMIT"
EOF
