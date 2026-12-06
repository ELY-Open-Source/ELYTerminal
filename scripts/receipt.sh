#!/bin/sh
# Release build receipts: a run pins its build's sha256 once; BINARY.receipt serves a later process.

receipt_sha256() {
    case $(uname -s) in
        Darwin) sum=$(shasum -a 256 "$1") || return 1 ;;
        *) sum=$(sha256sum "$1") || return 1 ;;
    esac
    echo "${sum%% *}"
}

# The commit a release build takes; release builds take a committed tree, so changes are refused.
receipt_source() {
    commit=$(git rev-parse --verify HEAD) || return 1
    changes=$(git status --porcelain) || return 1
    [ -z "$changes" ] || {
        echo "receipt: the tree has changes not in $commit; release builds take a committed tree" >&2
        return 1
    }
    echo "$commit"
}

# receipt_match FILE SHA256 WHAT: FILE must hold the pinned build.
receipt_match() {
    have=$(receipt_sha256 "$1") || return 1
    [ "$have" = "$2" ] || { echo "receipt: $3 $1 has sha256 $have, not the build's $2" >&2; return 1; }
    echo "receipt: $3 $1 sha256 $have is the build's"
}

# receipt_write BINARY COMMIT SHA256: the build's result, kept for a consumer started later.
receipt_write() {
    built=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    printf 'commit %s\nbuilt %s\nsha256 %s\n' "$2" "$built" "$3" > "$1.receipt"
    echo "receipt: $1 built $built from $2, sha256 $3"
}

# receipt_time TIME: a UTC time as receipt_write writes it, not in the future.
receipt_time() {
    case $(uname -s) in
        Darwin) again=$(date -j -u -f %Y-%m-%dT%H:%M:%SZ "$1" +%Y-%m-%dT%H:%M:%SZ 2>/dev/null) || again= ;;
        *) again=$(date -u -d "$(echo "$1" | sed 's/T/ /; s/Z$//')" +%Y-%m-%dT%H:%M:%SZ 2>/dev/null) || again= ;;
    esac
    case $1 in
        [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9]Z) ;;
        *) again= ;;
    esac
    [ -n "$again" ] && [ "$again" = "$1" ] || { echo "receipt: build time '$1' does not parse" >&2; return 1; }
    now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    [ "$(expr "$1" \<= "$now")" = 1 ] || { echo "receipt: build time $1 lies after now, $now" >&2; return 1; }
}

# receipt_check COPY RECEIPT: a later process's private COPY against all RECEIPT says; sets receipt_pinned.
receipt_check() {
    [ -f "$2" ] || { echo "receipt: no receipt at $2; build again" >&2; return 1; }
    from=$(sed -n 's/^commit //p' "$2")
    built=$(sed -n 's/^built //p' "$2")
    receipt_pinned=$(sed -n 's/^sha256 //p' "$2")
    source=$(receipt_source) || return 1
    [ "$from" = "$source" ] || { echo "receipt: $2 is the build of '$from', not of $source; build again" >&2; return 1; }
    receipt_time "$built" || return 1
    case $receipt_pinned in
        [0-9a-f]*) [ ${#receipt_pinned} -eq 64 ] || receipt_pinned= ;;
        *) receipt_pinned= ;;
    esac
    [ -n "$receipt_pinned" ] || { echo "receipt: $2 names no sha256" >&2; return 1; }
    echo "receipt: $2 names the build of $from, built $built"
    receipt_match "$1" "$receipt_pinned" "copy of"
}
