#!/bin/sh
# Build receipts: a binary's commit, build time and sha256, kept beside it as BINARY.receipt.

receipt_sha256() {
    case $(uname -s) in
        Darwin) sum=$(shasum -a 256 "$1") ;;
        *) sum=$(sha256sum "$1") ;;
    esac
    echo "${sum%% *}"
}

# The commit of the working tree, marked dirty when it differs from that commit.
receipt_commit() {
    commit=$(git rev-parse HEAD)
    changes=$(git status --porcelain)
    [ -z "$changes" ] || commit=$commit-dirty
    echo "$commit"
}

# receipt_write BINARY COMMIT: run by the build right after it wrote BINARY.
receipt_write() {
    sum=$(receipt_sha256 "$1")
    built=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    printf 'commit %s\nbuilt %s\nsha256 %s\n' "$2" "$built" "$sum" > "$1.receipt"
    echo "receipt: $1 built $built from $2, sha256 $sum"
}

# receipt_check COPY RECEIPT COMMIT: the copy a package takes must be the build of COMMIT.
receipt_check() {
    [ -f "$2" ] || { echo "receipt: no receipt at $2; build again" >&2; return 1; }
    want=$(sed -n 's/^sha256 //p' "$2")
    from=$(sed -n 's/^commit //p' "$2")
    built=$(sed -n 's/^built //p' "$2")
    have=$(receipt_sha256 "$1")
    [ "$from" = "$3" ] || {
        echo "receipt: $2 is the build of $from, built $built, not of $3; build again" >&2; return 1
    }
    [ -n "$want" ] && [ "$have" = "$want" ] || {
        echo "receipt: $1 has sha256 $have, not the $want $2 records" >&2; return 1
    }
    echo "receipt: $1 sha256 $have is the build of $from, built $built"
}
