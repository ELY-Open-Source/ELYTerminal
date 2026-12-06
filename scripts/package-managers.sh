#!/bin/sh
# Write this version's Homebrew cask and winget manifests; --tap pushes the cask, --winget opens a PR.
set -eu
cd "$(dirname "$0")/.."
version=$(cargo pkgid)
version=${version##*[#@]}
repo=ELY-Open-Source/ELYTerminal
fail() {
  echo "package-managers: $*" >&2
  exit 1
}
digest() {
  sum=$(gh release view "v$version" -R "$repo" --json assets \
    --jq ".assets[] | select(.name == \"$1\") | .digest" | sed 's/^sha256://')
  [ -n "$sum" ] || { echo "package-managers: release v$version holds no $1" >&2; exit 1; }
  echo "$sum"
}
dmg=$(digest "ELYTerminal-$version.dmg")
zip=$(digest "ELYTerminal-$version-windows-x86_64.zip")
zip=$(printf '%s' "$zip" | tr '[:lower:]' '[:upper:]')
out=target/package-managers/$version
rm -rf "$out"
mkdir -p "$out/Casks" "$out/winget"
fill() {
  sed -e "s/@VERSION@/$version/g" -e "s/@DMG_SHA256@/$dmg/g" -e "s/@ZIP_SHA256@/$zip/g" "$1" > "$2"
}
fill packaging/homebrew/elyterminal.rb "$out/Casks/elyterminal.rb"
for file in packaging/winget/*.yaml; do
  fill "$file" "$out/winget/${file##*/}"
done
echo "package-managers: $out holds the cask and winget's manifests for $version"
header="Authorization: Basic $(printf 'x-access-token:%s' "$(gh auth token)" | base64)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "${1:-}" in
  "") exit 0 ;;
  --tap) ;;
  --winget)
    # A pull request from the user's fork of microsoft/winget-pkgs; a rerun reuses its branch and pull request.
    login=$(gh api user --jq .login)
    branch=elyterminal-$version
    fork=https://github.com/$login/winget-pkgs.git
    gh repo fork microsoft/winget-pkgs --clone=false
    place=manifests/e/ELYOpenSource/ELYTerminal
    if gh api "repos/microsoft/winget-pkgs/contents/$place" --silent 2>/dev/null; then
      title="New version: ELYOpenSource.ELYTerminal version $version"
    else
      title="New package: ELYOpenSource.ELYTerminal version $version"
    fi
    pr=$(gh pr list -R microsoft/winget-pkgs --head "$branch" --state all --json state,url,headRepositoryOwner \
      --jq ".[] | select(.headRepositoryOwner.login == \"$login\") | .state + \" \" + .url")
    [ "$(printf '%s\n' "$pr" | wc -l)" -le 1 ] || fail "several pull requests come from $login:$branch: $(echo $pr)"
    case $pr in
      "" | "OPEN "*) ;;
      "MERGED "*) echo "package-managers: found the merged pull request ${pr#* }; nothing done"; exit 0 ;;
      *) fail "the pull request from $login:$branch is $pr; nothing done" ;;
    esac
    found=$(git -c http.extraHeader="$header" ls-remote --heads "$fork" "refs/heads/$branch")
    [ -n "$found" ] || [ -z "$pr" ] || fail "the pull request ${pr#* } is open but $login/winget-pkgs holds no $branch"
    if [ -n "$found" ]; then
      want=$( (echo 1; for file in "$out"/winget/*.yaml; do echo "$place/$version/${file##*/}"; done) | LC_ALL=C sort)
      have=$(gh api "repos/microsoft/winget-pkgs/compare/master...$login:$branch" \
        --jq '.ahead_by, ([.files[].filename] | sort | .[])' | LC_ALL=C sort)
      [ "$have" = "$want" ] ||
        fail "$branch on $login/winget-pkgs is not one commit of this release's manifests: $(echo $have); nothing pushed"
      git -c http.extraHeader="$header" clone -q --filter=blob:none --no-checkout --depth 1 -b "$branch" "$fork" "$work"
    else
      gh repo sync "$login/winget-pkgs"
      git -c http.extraHeader="$header" clone -q --filter=blob:none --no-checkout --depth 1 "$fork" "$work"
    fi
    git -C "$work" sparse-checkout set --no-cone "$place/"
    if [ -n "$found" ]; then
      git -C "$work" checkout -q "$branch"
    else
      git -C "$work" checkout -q -b "$branch"
    fi
    mkdir -p "$work/$place/$version"
    cp "$out"/winget/*.yaml "$work/$place/$version/"
    git -C "$work" add "$place/$version"
    if [ -n "$found" ]; then
      git -C "$work" diff --cached --quiet ||
        fail "$branch on $login/winget-pkgs differs from this release's manifests; nothing pushed"
      echo "package-managers: found the branch $branch on $login/winget-pkgs; nothing pushed"
    else
      git -C "$work" commit -q -m "$title"
      git -C "$work" -c http.extraHeader="$header" push -q origin "$branch"
      echo "package-managers: pushed $branch to $login/winget-pkgs"
    fi
    if [ -n "$pr" ]; then
      echo "package-managers: found the pull request ${pr#* }; nothing opened"
    else
      gh pr create -R microsoft/winget-pkgs --head "$login:$branch" --title "$title" \
        --body "ELYTerminal $version, a portable zip from https://github.com/$repo/releases/tag/v$version. Validated with \`winget validate\`."
    fi
    exit 0
    ;;
  *) echo "package-managers: use no option, --tap or --winget" >&2; exit 1 ;;
esac
tap=$work
git -c http.extraHeader="$header" clone -q https://github.com/ELY-Open-Source/homebrew-tap.git "$tap"
mkdir -p "$tap/Casks"
cp "$out/Casks/elyterminal.rb" "$tap/Casks/elyterminal.rb"
git -C "$tap" add Casks/elyterminal.rb
if git -C "$tap" diff --cached --quiet; then
  echo "package-managers: found $version in the tap, which already holds it; nothing pushed"
  exit 0
fi
if git -C "$tap" cat-file -e HEAD:Casks/elyterminal.rb 2>/dev/null &&
  git -C "$tap" show HEAD:Casks/elyterminal.rb | grep -qx "  version \"$version\""; then
  fail "the tap holds $version with other content; nothing pushed"
fi
git -C "$tap" commit -q -m "elyterminal $version"
git -C "$tap" -c http.extraHeader="$header" push -q origin HEAD
echo "package-managers: the tap holds elyterminal $version"
