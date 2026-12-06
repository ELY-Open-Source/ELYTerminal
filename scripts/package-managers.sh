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
tab=$(printf '\t')
# Prints tree $1 with tree $3 at path $2, in the bare clone $work; sibling objects need not be fetched.
put() {
  name=${2%%/*}
  rest=${2#"$name"}
  rest=${rest#/}
  inner=$3
  if [ -n "$rest" ]; then
    old=$(git -C "$work" ls-tree --format='%(objecttype) %(objectname)' "$1" "$name" | sed -n 's/^tree //p')
    [ -n "$old" ] || old=$(git -C "$work" mktree </dev/null)
    inner=$(put "$old" "$rest" "$3")
  fi
  {
    git -C "$work" ls-tree "$1" | awk -F "$tab" -v n="$name" '$2 != n'
    printf '040000 tree %s\t%s\n' "$inner" "$name"
  } | git -C "$work" mktree --missing
}
# Prints the tree of this release's commit on $1: its manifests alone in a fresh version folder.
release_tree() {
  for file in "$out"/winget/*.yaml; do
    blob=$(git -C "$work" hash-object -w --stdin --path="$place/$version/${file##*/}" <"$file")
    printf '100644 blob %s\t%s\n' "$blob" "${file##*/}"
  done >"$work/release-files"
  put "$1^{tree}" "$place/$version" "$(git -C "$work" mktree <"$work/release-files")"
}
case "${1:-}" in
  "") exit 0 ;;
  --tap) ;;
  --winget)
    # A pull request from the user's fork of microsoft/winget-pkgs; a rerun reuses a branch only by its commit.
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
    pr=$(gh pr list -R microsoft/winget-pkgs --head "$branch" --state all --json state,url,headRefOid,headRepositoryOwner \
      --jq ".[] | select(.headRepositoryOwner.login == \"$login\") | .state + \" \" + .url + \" \" + .headRefOid")
    [ "$(printf '%s\n' "$pr" | wc -l)" -le 1 ] || fail "several pull requests come from $login:$branch: $(echo $pr)"
    read -r state url head <<EOF
$pr
EOF
    case ${state:-none} in
      none | OPEN) ;;
      MERGED) echo "package-managers: found the merged pull request $url; nothing done"; exit 0 ;;
      *) fail "the pull request $url from $login:$branch is $state; nothing done" ;;
    esac
    sha=$(git -c http.extraHeader="$header" ls-remote --heads "$fork" "refs/heads/$branch" | cut -f1)
    [ -n "$sha" ] || [ -z "$pr" ] || fail "the pull request $url is open but $login/winget-pkgs holds no $branch"
    [ -n "$sha" ] || gh repo sync "$login/winget-pkgs"
    git -c http.extraHeader="$header" clone -q --bare --filter=blob:none --depth 1 --single-branch "$fork" "$work"
    if [ -n "$sha" ]; then
      git -C "$work" -c http.extraHeader="$header" fetch -q --depth 2 origin "$sha"
      parents=$(git -C "$work" rev-list --parents -n 1 "$sha")
      parent=${parents#"$sha "}
      case $parent in "" | *" "* | "$parents") fail "$branch at $sha has no single parent; nothing pushed" ;; esac
      status=$(gh api "repos/microsoft/winget-pkgs/compare/$parent...master" --jq .status)
      case $status in
        identical | ahead) ;;
        *) fail "$parent, the parent of $branch at $sha, is not on microsoft/winget-pkgs master ($status); nothing pushed" ;;
      esac
      [ "$(git -C "$work" rev-parse "$sha^{tree}")" = "$(release_tree "$parent")" ] ||
        fail "$branch on $login/winget-pkgs at $sha is not this release's manifests on $parent; nothing pushed"
      echo "package-managers: found $branch on $login/winget-pkgs at $sha; nothing pushed"
    else
      parent=$(git -C "$work" rev-parse HEAD)
      sha=$(git -C "$work" commit-tree "$(release_tree "$parent")" -p "$parent" -m "$title")
      git -C "$work" -c http.extraHeader="$header" push -q origin "$sha:refs/heads/$branch"
      echo "package-managers: pushed $branch to $login/winget-pkgs at $sha"
    fi
    if [ -n "$pr" ]; then
      echo "package-managers: found the pull request $url; nothing opened"
    else
      url=$(gh pr create -R microsoft/winget-pkgs --head "$login:$branch" --title "$title" \
        --body "ELYTerminal $version, a portable zip from https://github.com/$repo/releases/tag/v$version. Validated with \`winget validate\`.")
      echo "package-managers: opened $url"
      head=$(gh pr view "$url" -R microsoft/winget-pkgs --json headRefOid --jq .headRefOid)
    fi
    [ "$head" = "$sha" ] || fail "the pull request $url holds $head, not the checked $sha"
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
