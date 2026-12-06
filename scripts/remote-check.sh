#!/bin/sh
# Runs ./verify on a rev in a fresh clone on the Mac mini or Omarchy, over ssh with .env's login.
set -euf
cd "$(dirname "$0")/.."

fail() {
  echo "remote-check: $*" >&2
  exit 2
}

[ $# -ge 1 ] && [ $# -le 2 ] || fail "usage: scripts/remote-check.sh mac|linux [rev]"
case $1 in
mac) port_key=ELY_SSH_PORT_MAC ;;
linux) port_key=ELY_SSH_PORT_LINUX ;;
*) fail "usage: scripts/remote-check.sh mac|linux [rev]" ;;
esac
[ -f .env ] || fail ".env is missing at $PWD/.env"
env_file=$PWD/.env

# One key of .env, failing when it is missing or empty.
key() {
  value=$(sed -n "s/^$1=//p" "$env_file" | tr -d '\r')
  [ -n "$value" ] || fail ".env has no $1"
  printf '%s' "$value"
}

user=$(key ELY_SSH_USER)
host=$(key ELY_SSH_HOST)
port=$(key "$port_key")
key ELY_SSH_PASSWORD >/dev/null
commit=$(git rev-parse --verify "${2:-HEAD}^{commit}") || fail "${2:-HEAD} names no commit"

local_tmp=$(mktemp -d)
trap 'rm -rf "$local_tmp"' EXIT
trap 'exit 1' HUP INT TERM
askpass=$(mktemp "$local_tmp/askpass.XXXXXX")
printf '#!/bin/sh\nsed -n "s/^ELY_SSH_PASSWORD=//p" "%s" | tr -d "\\r"\n' "$env_file" >"$askpass"
chmod 700 "$askpass"

remote() {
  SSH_ASKPASS=$askpass SSH_ASKPASS_REQUIRE=force ssh -o PreferredAuthentications=password \
    -o PubkeyAuthentication=no -o ConnectTimeout=15 -o NumberOfPasswordPrompts=1 \
    -p "$port" "$user@$host" "$@"
}

echo "remote-check: $1 is $user@$host port $port; rev $commit"
reached=0
remote true </dev/null || reached=$?
[ "$reached" -eq 0 ] || fail "$1 is unreachable at $host port $port, or refused the login (ssh exit $reached)"

ref=refs/remote-check/$$
git update-ref "$ref" "$commit"
trap 'git update-ref -d "$ref"; rm -rf "$local_tmp"' EXIT
git bundle create -q "$local_tmp/rev.bundle" "$ref"

# Remote: a clone under /var/tmp, outside the folders the app counts as temporary, deleted on any exit.
script='set -eu
folder=$(mktemp -d /var/tmp/elyterminal-check.XXXXXX)
trap "rm -rf \"\$folder\"; echo \"remote-check: removed \$folder\"" EXIT
echo "remote-check: cloning into $folder"
cat >"$folder/rev.bundle"
git init -q "$folder/repo"
cd "$folder/repo"
git fetch -q "$folder/rev.bundle" "$2"
git checkout -q --detach "$1"
version=$(cargo --version)
case $version in *huacnlee*) ;; *)
  echo "remote-check: the remote cargo is not huacnlee'"'"'s: $version" >&2
  exit 2 ;;
esac
case $(uname -s) in
Darwin)
  console=$(stat -f %Su /dev/console)
  [ "$console" = "$(id -un)" ] || {
    echo "remote-check: no Aqua session of $(id -un): the console user is $console" >&2
    exit 2
  } ;;
Linux)
  [ -S "${XDG_RUNTIME_DIR-}/${WAYLAND_DISPLAY-}" ] || {
    echo "remote-check: no Wayland session: ${XDG_RUNTIME_DIR-}/${WAYLAND_DISPLAY-} is no socket" >&2
    exit 2
  } ;;
esac
code=0
./verify || code=$?
exit "$code"'
quoted=$(printf '%s' "$script" | sed "s/'/'\\\\''/g")
code=0
remote "sh -c '$quoted' sh $commit $ref" <"$local_tmp/rev.bundle" || code=$?
echo "remote-check: $1 exited $code"
exit "$code"
